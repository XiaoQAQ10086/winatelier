//! Serializable data models shared by the Defender pause and removal flows.

use serde::{Deserialize, Serialize};
use wa_win::reg::{RegData, RegRoot};
use wa_win::svc::{ServiceStartType, ServiceState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartMode {
    Boot,
    System,
    Auto,
    Demand,
    Disabled,
    Unknown(u32),
}

impl StartMode {
    pub fn from_win(value: ServiceStartType) -> Self {
        match value {
            ServiceStartType::Boot => Self::Boot,
            ServiceStartType::System => Self::System,
            ServiceStartType::Auto => Self::Auto,
            ServiceStartType::Demand => Self::Demand,
            ServiceStartType::Disabled => Self::Disabled,
            ServiceStartType::Unknown(v) => Self::Unknown(v),
        }
    }

    pub fn to_win(self) -> ServiceStartType {
        match self {
            Self::Boot => ServiceStartType::Boot,
            Self::System => ServiceStartType::System,
            Self::Auto => ServiceStartType::Auto,
            Self::Demand => ServiceStartType::Demand,
            Self::Disabled => ServiceStartType::Disabled,
            Self::Unknown(v) => ServiceStartType::Unknown(v),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Boot => "引导启动",
            Self::System => "系统启动",
            Self::Auto => "自动",
            Self::Demand => "手动",
            Self::Disabled => "已禁用",
            Self::Unknown(_) => "未知",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Boot => "Boot",
            Self::System => "System",
            Self::Auto => "Automatic",
            Self::Demand => "Manual",
            Self::Disabled => "Disabled",
            Self::Unknown(_) => "Unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunState {
    Stopped,
    StartPending,
    StopPending,
    Running,
    Paused,
    PausePending,
    ContinuePending,
    Unknown(u32),
}

impl RunState {
    pub fn from_win(value: ServiceState) -> Self {
        match value {
            ServiceState::Stopped => Self::Stopped,
            ServiceState::StartPending => Self::StartPending,
            ServiceState::StopPending => Self::StopPending,
            ServiceState::Running => Self::Running,
            ServiceState::Paused => Self::Paused,
            ServiceState::PausePending => Self::PausePending,
            ServiceState::ContinuePending => Self::ContinuePending,
            ServiceState::Unknown(v) => Self::Unknown(v),
        }
    }

    pub fn is_running(self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::StartPending => "正在启动",
            Self::StopPending => "正在停止",
            Self::Running => "正在运行",
            Self::Paused => "已暂停",
            Self::PausePending => "正在暂停",
            Self::ContinuePending => "正在恢复",
            Self::Unknown(_) => "未知",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Stopped => "Stopped",
            Self::StartPending => "Starting",
            Self::StopPending => "Stopping",
            Self::Running => "Running",
            Self::Paused => "Paused",
            Self::PausePending => "Pausing",
            Self::ContinuePending => "Continuing",
            Self::Unknown(_) => "Unknown",
        }
    }
}

/// Real status read from SCM + process list + WMI MSFT_MpComputerStatus.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefenderStatus {
    pub win_defend_exists: bool,
    pub win_defend_state: Option<RunState>,
    pub win_defend_start: Option<StartMode>,
    pub win_defend_error: Option<String>,
    pub engine_running: bool,
    pub engine_pid: Option<u32>,
    pub realtime_protection_enabled: Option<bool>,
    pub is_tamper_protected: Option<bool>,
    pub am_running_mode: Option<String>,
    pub wmi_error: Option<String>,
    pub checked_at: String,
}

impl DefenderStatus {
    pub fn from_win(value: wa_win::defender::DefenderStatus) -> Self {
        Self {
            win_defend_exists: value.win_defend_exists,
            win_defend_state: value.win_defend_state.map(RunState::from_win),
            win_defend_start: value.win_defend_start_type.map(StartMode::from_win),
            win_defend_error: value.win_defend_error,
            engine_running: value.engine_running,
            engine_pid: value.engine_pid,
            realtime_protection_enabled: value.realtime_protection_enabled,
            is_tamper_protected: value.is_tamper_protected,
            am_running_mode: value.am_running_mode,
            wmi_error: value.wmi_error,
            checked_at: value.checked_at,
        }
    }

    pub fn read() -> Self {
        Self::from_win(wa_win::defender::read_status())
    }
}

/// Persisted record of the user's manually initiated temporary pause.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PauseState {
    pub version: u32,
    pub active: bool,
    pub started_at_epoch: u64,
    pub started_at_local: String,
    pub reminder_minutes: Option<u64>,
    pub reminder_due_epoch: Option<u64>,
    #[serde(default)]
    pub reminder_fired: bool,
    #[serde(default)]
    pub reminder_fired_at_local: Option<String>,
    #[serde(default)]
    pub ended_at_local: Option<String>,
}

impl Default for PauseState {
    fn default() -> Self {
        Self {
            version: 1,
            active: false,
            started_at_epoch: 0,
            started_at_local: String::new(),
            reminder_minutes: None,
            reminder_due_epoch: None,
            reminder_fired: false,
            reminder_fired_at_local: None,
            ended_at_local: None,
        }
    }
}

impl PauseState {
    pub fn new(now_epoch: u64, now_local: String, reminder_minutes: Option<u64>) -> Self {
        let reminder = reminder_minutes.filter(|m| *m > 0);
        Self {
            version: 1,
            active: true,
            started_at_epoch: now_epoch,
            started_at_local: now_local,
            reminder_minutes: reminder,
            reminder_due_epoch: reminder.map(|m| now_epoch.saturating_add(m.saturating_mul(60))),
            reminder_fired: false,
            reminder_fired_at_local: None,
            ended_at_local: None,
        }
    }

    pub fn is_due(&self, now_epoch: u64) -> bool {
        self.active
            && !self.reminder_fired
            && self.reminder_due_epoch.is_some_and(|due| now_epoch >= due)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedRegData {
    String(String),
    ExpandString(String),
    MultiString(Vec<String>),
    Dword(u32),
    Qword(u64),
    Binary(Vec<u8>),
    Other(u32, Vec<u8>),
}

impl From<&RegData> for SavedRegData {
    fn from(value: &RegData) -> Self {
        match value {
            RegData::String(s) => Self::String(s.clone()),
            RegData::ExpandString(s) => Self::ExpandString(s.clone()),
            RegData::MultiString(v) => Self::MultiString(v.clone()),
            RegData::Dword(v) => Self::Dword(*v),
            RegData::Qword(v) => Self::Qword(*v),
            RegData::Binary(v) => Self::Binary(v.clone()),
            RegData::Other(ty, v) => Self::Other(*ty, v.clone()),
        }
    }
}

impl SavedRegData {
    pub fn to_reg_data(&self) -> RegData {
        match self {
            Self::String(s) => RegData::String(s.clone()),
            Self::ExpandString(s) => RegData::ExpandString(s.clone()),
            Self::MultiString(v) => RegData::MultiString(v.clone()),
            Self::Dword(v) => RegData::Dword(*v),
            Self::Qword(v) => RegData::Qword(*v),
            Self::Binary(v) => RegData::Binary(v.clone()),
            Self::Other(ty, v) => RegData::Other(*ty, v.clone()),
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::String(_) => "REG_SZ",
            Self::ExpandString(_) => "REG_EXPAND_SZ",
            Self::MultiString(_) => "REG_MULTI_SZ",
            Self::Dword(_) => "REG_DWORD",
            Self::Qword(_) => "REG_QWORD",
            Self::Binary(_) => "REG_BINARY",
            Self::Other(_, _) => "REG_OTHER",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryValueBackup {
    pub root: String,
    pub subkey: String,
    pub name: String,
    pub existed: bool,
    pub original: Option<SavedRegData>,
    /// Path relative to the session directory.
    pub key_export: Option<String>,
    pub value_export: String,
}

impl RegistryValueBackup {
    pub fn full_path(&self) -> String {
        format!(
            r"{}\{}\{}",
            self.root,
            self.subkey,
            if self.name.is_empty() {
                "(default)"
            } else {
                &self.name
            }
        )
    }

    pub fn reg_root(&self) -> Option<RegRoot> {
        RegRoot::parse(&self.root)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRegValue {
    pub name: String,
    pub data: SavedRegData,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedRegTree {
    pub name: String,
    pub tree: RegTreeNode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegTreeNode {
    pub values: Vec<SavedRegValue>,
    pub subkeys: Vec<NamedRegTree>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryTreeBackup {
    pub root: String,
    pub subkey: String,
    pub existed: bool,
    pub export_file: Option<String>,
    pub tree: Option<RegTreeNode>,
}

impl RegistryTreeBackup {
    pub fn full_path(&self) -> String {
        format!(r"{}\{}", self.root, self.subkey)
    }

    pub fn reg_root(&self) -> Option<RegRoot> {
        RegRoot::parse(&self.root)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceBackup {
    pub name: String,
    pub existed: bool,
    pub original_start: Option<StartMode>,
    pub original_running: bool,
    pub original_delayed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskBackup {
    pub path: String,
    pub existed: bool,
    pub original_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileKind {
    File,
    Directory,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileBackup {
    pub source: String,
    /// Path relative to the session directory, e.g. `Files/01-name`.
    pub backup_rel: String,
    pub kind: FileKind,
    pub verified: bool,
    /// SHA-256 for a single file; `None` for a directory.
    pub sha256: Option<String>,
    pub entry_count: usize,
    /// Deterministic digest over relative paths + file SHA-256 values.
    pub tree_digest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Ok,
    Skipped,
    Failed,
    PendingReboot,
    VerifiedAfterReboot,
    Restored,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRecord {
    pub id: String,
    pub title_zh: String,
    pub title_en: String,
    pub status: StepStatus,
    pub detail: String,
    pub updated_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemovalStage {
    Stage1InProgress,
    Stage1Blocked,
    AwaitingReboot,
    Stage1Complete,
    Stage2InProgress,
    Stage2Blocked,
    Completed,
    Restoring,
    Restored,
    RestoreIncomplete,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreItem {
    pub kind: String,
    pub target: String,
    pub ok: bool,
    pub pending_reboot: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RestoreReport {
    pub items: Vec<RestoreItem>,
    pub pending_reboot: Vec<String>,
    pub failures: Vec<String>,
    pub finished_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub session: String,
    pub created_at: String,
    pub updated_at: String,
    pub boot_time_unix: u64,
    pub stage: RemovalStage,
    pub steps: Vec<StepRecord>,
    pub registry_values: Vec<RegistryValueBackup>,
    pub registry_trees: Vec<RegistryTreeBackup>,
    pub services: Vec<ServiceBackup>,
    pub tasks: Vec<TaskBackup>,
    pub files: Vec<FileBackup>,
    pub restore: Option<RestoreReport>,
    pub restored_at: Option<String>,
}

impl Manifest {
    pub fn new(session: String, now_local: String, boot_time_unix: u64) -> Self {
        Self {
            version: 1,
            session,
            created_at: now_local.clone(),
            updated_at: now_local,
            boot_time_unix,
            stage: RemovalStage::Stage1InProgress,
            steps: Vec::new(),
            registry_values: Vec::new(),
            registry_trees: Vec::new(),
            services: Vec::new(),
            tasks: Vec::new(),
            files: Vec::new(),
            restore: None,
            restored_at: None,
        }
    }

    pub fn step(&self, id: &str) -> Option<&StepRecord> {
        self.steps.iter().find(|s| s.id == id)
    }

    pub fn set_step(
        &mut self,
        id: &str,
        title_zh: &str,
        title_en: &str,
        status: StepStatus,
        detail: impl Into<String>,
        now_local: &str,
    ) {
        let detail = detail.into();
        if let Some(step) = self.steps.iter_mut().find(|s| s.id == id) {
            step.status = status;
            step.detail = detail;
            step.updated_at = now_local.to_string();
        } else {
            self.steps.push(StepRecord {
                id: id.to_string(),
                title_zh: title_zh.to_string(),
                title_en: title_en.to_string(),
                status,
                detail,
                updated_at: now_local.to_string(),
            });
        }
        self.updated_at = now_local.to_string();
    }
}

#[derive(Clone, Debug)]
pub struct RemovalProgress {
    pub stage: u8,
    pub completed: usize,
    pub total: usize,
    pub title_zh: String,
    pub title_en: String,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct StepView {
    pub title_zh: String,
    pub title_en: String,
    pub status: StepStatus,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct RestoreView {
    pub items: Vec<RestoreItem>,
    pub pending_reboot: Vec<String>,
    pub failures: Vec<String>,
}

/// UI-friendly immutable snapshot derived from the latest manifest.
#[derive(Clone, Debug)]
pub struct RemovalSummary {
    pub session: String,
    pub stage: RemovalStage,
    pub created_at: String,
    pub updated_at: String,
    pub backup_dir: String,
    pub steps: Vec<StepView>,
    pub ok_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub pending_reboot_count: usize,
    pub can_retry_stage1: bool,
    pub can_run_stage2: bool,
    pub can_restore: bool,
    pub restore_pending_reboot: Vec<String>,
    pub restore_failures: Vec<String>,
    pub restore_items: Vec<RestoreItem>,
    pub final_reboot_recommended: bool,
}

impl RemovalSummary {
    pub fn total(&self) -> usize {
        self.steps.len()
    }

    pub fn progress_ratio(&self) -> f32 {
        if self.steps.is_empty() {
            0.0
        } else {
            let done = self
                .steps
                .iter()
                .filter(|s| !matches!(s.status, StepStatus::Pending | StepStatus::Failed))
                .count();
            done as f32 / self.steps.len() as f32
        }
    }
}

#[derive(Clone, Debug)]
pub struct PreflightReport {
    pub admin: bool,
    pub backup_dir: String,
    pub backup_writable: bool,
    pub win_defend_exists: bool,
    pub engine_running: bool,
    pub realtime_protection_enabled: Option<bool>,
    pub tamper_protected: Option<bool>,
    pub ready_stage1: bool,
    pub blockers_zh: Vec<String>,
    pub blockers_en: Vec<String>,
    pub warnings_zh: Vec<String>,
    pub warnings_en: Vec<String>,
    pub pending_session: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct DefenderOverview {
    pub status: Option<DefenderStatus>,
    pub pause: PauseState,
    pub pause_error: Option<String>,
    pub removal: Option<RemovalSummary>,
    pub removal_error: Option<String>,
}
