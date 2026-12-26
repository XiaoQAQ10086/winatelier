//! M3 Defender high-risk module (pure Rust orchestration; zero unsafe).
//!
//! Two deliberately separate paths:
//! 1. **Temporary pause** — read-only status probes, opening the official
//!    Windows Security Center URI, read-back confirmation, optional in-app
//!    reminder. Never stops services/processes or bypasses tamper protection.
//! 2. **Thorough removal** — a red high-risk staged workflow with verified,
//!    manifest-first backups and an explicit restore. Nothing here is routed
//!    through the normal reversible tweak registry switch/journal.

pub mod backend;
pub mod model;
pub mod pause;
pub mod removal;

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use backend::{RemovalBackend, WinBackend};
use removal::{RemovalEngine, backups_root, latest_manifest, summarize};

pub use model::{
    DefenderOverview, DefenderStatus, FileKind, Manifest, PauseState, PreflightReport,
    RemovalProgress, RemovalStage, RemovalSummary, RestoreItem, RunState, StartMode, StepStatus,
    StepView,
};
pub use pause::load_pause;

pub(crate) fn append_audit(data_dir: &Path, text: &str) {
    let path = data_dir.join("logs").join("defender-audit.log");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} | {}", wa_win::local_time_string(), text);
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Debug)]
pub struct DefenderService {
    data_dir: PathBuf,
}

impl DefenderService {
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            data_dir: data_dir.as_ref().to_path_buf(),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Strictly read-only real status (SCM + process list + WMI).
    pub fn read_status(&self) -> DefenderStatus {
        DefenderStatus::read()
    }

    /// Open Microsoft's official Virus & threat protection settings page.
    pub fn open_official_settings(&self) -> Result<(), String> {
        pause::open_official_settings(&self.data_dir)
    }

    /// Confirm a pause only after live WMI reports real-time protection off.
    pub fn confirm_pause(
        &self,
        status: &DefenderStatus,
        reminder_minutes: Option<u64>,
    ) -> Result<PauseState, String> {
        pause::confirm_pause(
            &self.data_dir,
            status,
            reminder_minutes,
            unix_now(),
            wa_win::local_time_string(),
        )
    }

    /// Read live status, then reconcile a stale pause record if protection is
    /// truly back on. Returns `(status, state)`.
    pub fn refresh_pause(&self) -> (DefenderStatus, Result<PauseState, String>) {
        let status = self.read_status();
        let state = pause::reconcile_pause(&self.data_dir, &status, wa_win::local_time_string());
        (status, state)
    }

    /// Persist/fire at most one due reminder. Called only from the existing
    /// visible UI Tick; when no reminder is due it performs no write.
    pub fn fire_due_reminder(&self, now_epoch: u64) -> Result<Option<PauseState>, String> {
        pause::fire_due_reminder(&self.data_dir, now_epoch, wa_win::local_time_string())
    }

    /// Read-only summary of the newest removal session.
    pub fn latest_summary(&self) -> Result<Option<RemovalSummary>, String> {
        let Some((manifest, _session_dir)) = latest_manifest(&self.data_dir)? else {
            return Ok(None);
        };
        let boot = WinBackend::new().boot_time_epoch();
        Ok(Some(summarize(
            &manifest,
            format!("data\\defender-backups\\{}", manifest.session),
            boot,
        )))
    }

    /// Combined snapshot used by the UI worker. Reconciles an active pause
    /// record against live WMI; all other parts are read-only.
    pub fn overview(&self) -> DefenderOverview {
        let status = self.read_status();
        let (pause, pause_error) =
            match pause::reconcile_pause(&self.data_dir, &status, wa_win::local_time_string()) {
                Ok(state) => (state, None),
                Err(err) => (PauseState::default(), Some(err)),
            };
        let (removal, removal_error) = match self.latest_summary() {
            Ok(summary) => (summary, None),
            Err(err) => (None, Some(err)),
        };
        DefenderOverview {
            status: Some(status),
            pause,
            pause_error,
            removal,
            removal_error,
        }
    }

    /// High-risk preflight: elevation, writable backup destination, real
    /// tamper/real-time status, and any blocking session state. Writes only a
    /// temporary probe file under WinAtelier's own `data\defender-backups`.
    pub fn preflight(&self) -> PreflightReport {
        let backend = WinBackend::new();
        let root = backups_root(&self.data_dir);
        let admin = backend.is_elevated();
        let probe = backend.write_probe(&root);
        let backup_writable = probe.is_ok();
        let status = DefenderStatus::read();
        let mut blockers_zh = Vec::new();
        let mut blockers_en = Vec::new();
        let mut warnings_zh = Vec::new();
        let mut warnings_en = Vec::new();
        if !admin {
            blockers_zh
                .push("当前进程未以管理员身份运行；无法写入 HKLM 策略或修改 SCM 配置".into());
            blockers_en.push(
                "WinAtelier is not elevated; HKLM policy and SCM changes would be rejected".into(),
            );
        }
        if !backup_writable {
            let reason = probe.err().unwrap_or_else(|| "无法写入备份目录".into());
            blockers_zh.push(format!("备份目录写入探针失败：{reason}"));
            blockers_en.push(format!("Backup destination probe failed: {reason}"));
        }
        let active = latest_manifest(&self.data_dir)
            .ok()
            .flatten()
            .map(|(m, _)| m);
        let mut pending_session = None;
        let blocking_session = match &active {
            Some(m) => {
                pending_session = Some(m.session.clone());
                matches!(
                    m.stage,
                    RemovalStage::AwaitingReboot
                        | RemovalStage::Stage1Complete
                        | RemovalStage::Stage2InProgress
                        | RemovalStage::Stage2Blocked
                        | RemovalStage::Completed
                        | RemovalStage::Restoring
                        | RemovalStage::RestoreIncomplete
                )
            }
            None => false,
        };
        if blocking_session {
            blockers_zh.push(
                "已有进行中或已完成但尚未还原的移除会话；请先继续阶段 2、重试还原，或一键还原"
                    .into(),
            );
            blockers_en.push("A removal session is already awaiting reboot/continuation or restore; finish or restore it first".into());
        }
        if status.is_tamper_protected == Some(true) {
            warnings_zh.push("篡改防护当前为开启：Windows 可能拒绝停用服务/驱动或修改策略。请自行在安全中心按官方流程处理；WinAtelier 不会绕过".into());
            warnings_en.push("Tamper Protection is on: Windows may reject service/driver/policy changes. Handle it yourself in Windows Security; WinAtelier never bypasses it".into());
        }
        if status.realtime_protection_enabled == Some(true) {
            warnings_zh.push(
                "实时保护仍在运行；阶段 1 可能被拒绝，阶段 2 会复核 MsMpEng 并拒绝删文件".into(),
            );
            warnings_en.push("Real-time protection is still running; stage 1 may be rejected and stage 2 will refuse file deletion while MsMpEng runs".into());
        }
        if status.engine_running {
            warnings_zh.push(format!(
                "检测到 MsMpEng 正在运行（PID {}）；阶段 1 不会强杀它，阶段 2 重启后若仍在运行会中止文件删除",
                status.engine_pid.unwrap_or(0)
            ));
            warnings_en.push(format!(
                "MsMpEng is running (PID {}); stage 1 never kills it, and stage 2 refuses deletion if it still runs after reboot",
                status.engine_pid.unwrap_or(0)
            ));
        }
        if !status.win_defend_exists {
            warnings_zh.push("SCM 中不存在 WinDefend 服务：阶段 1 会把该服务记为“不存在，未修改”，阶段 2 仍会检查残留文件/策略/任务".into());
            warnings_en.push("WinDefend is absent from SCM: stage 1 records it as absent without changes; stage 2 still checks leftover files/policies/tasks".into());
        }
        if status.wmi_error.is_some() {
            warnings_zh.push("WMI MSFT_MpComputerStatus 不可用：临时暂停不会记录，阶段 2 仍以 SCM + MsMpEng 进程为硬门槛".into());
            warnings_en.push("WMI MSFT_MpComputerStatus is unavailable: pause cannot be confirmed; stage 2 still gates on SCM + MsMpEng process".into());
        }
        if status.win_defend_exists && !status.engine_running {
            warnings_zh.push(
                "WinDefend 服务存在但 MsMpEng 未运行；请以实际 SCM 状态和后续复核为准".into(),
            );
            warnings_en.push("WinDefend exists but MsMpEng is not running; rely on live SCM state and post-change readback".into());
        }
        let ready_stage1 = admin && backup_writable && !blocking_session;
        PreflightReport {
            admin,
            backup_dir: "data\\defender-backups".to_string(),
            backup_writable,
            win_defend_exists: status.win_defend_exists,
            engine_running: status.engine_running,
            realtime_protection_enabled: status.realtime_protection_enabled,
            tamper_protected: status.is_tamper_protected,
            ready_stage1,
            blockers_zh,
            blockers_en,
            warnings_zh,
            warnings_en,
            pending_session,
        }
    }

    pub fn execute_stage1(&self, progress: &dyn Fn(RemovalProgress)) -> Result<Manifest, String> {
        let backend = WinBackend::new();
        RemovalEngine::new(&backend, &self.data_dir).execute_stage1(progress)
    }

    pub fn execute_stage2(&self, progress: &dyn Fn(RemovalProgress)) -> Result<Manifest, String> {
        let backend = WinBackend::new();
        RemovalEngine::new(&backend, &self.data_dir).execute_stage2(progress)
    }

    pub fn restore_removal(&self, progress: &dyn Fn(RemovalProgress)) -> Result<Manifest, String> {
        let backend = WinBackend::new();
        RemovalEngine::new(&backend, &self.data_dir).restore(progress)
    }
}
