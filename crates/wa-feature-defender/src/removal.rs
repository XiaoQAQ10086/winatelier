//! Backup-first, staged Defender AV removal and exact restore engine.
//!
//! Every destructive step follows: capture -> verify -> persist manifest ->
//! change -> read back -> persist result. A failed backup or changed source
//! never reaches deletion. All side effects are routed through the injectable
//! [`RemovalBackend`] so tests can run against a temp directory, HKCU test
//! keys, and simulated services/tasks.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use wa_win::crypto::{HashAlg, hash_bytes, hex, hex_file};
use wa_win::reg::{RegData, RegRoot};

use crate::backend::{PathKind, RemovalBackend, TaskSnapshot};
use crate::model::{
    FileBackup, FileKind, Manifest, NamedRegTree, RegTreeNode, RegistryTreeBackup,
    RegistryValueBackup, RemovalProgress, RemovalStage, RemovalSummary, RestoreItem, RestoreReport,
    SavedRegData, SavedRegValue, ServiceBackup, StartMode, StepStatus, StepView, TaskBackup,
};

const DEFENDER_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows Defender";
const DEFENDER_RTP: &str = r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection";
const DEFENDER_SIGNATURE: &str = r"SOFTWARE\Policies\Microsoft\Windows Defender\Signature Updates";
const DEFENDER_SPYNET: &str = r"SOFTWARE\Policies\Microsoft\Windows Defender\Spynet";
const SMARTSCREEN_SYSTEM: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
const SMARTSCREEN_EDGE: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const SMARTSCREEN_LEGACY_EDGE: &str = r"SOFTWARE\Policies\Microsoft\MicrosoftEdge\PhishingFilter";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const DEFENDER_TASK_PREFIX: &str = r"\microsoft\windows\windows defender\";

#[derive(Clone, Debug)]
struct RegSpec {
    root: RegRoot,
    subkey: &'static str,
    name: &'static str,
    desired: Option<RegData>,
}

fn dw(subkey: &'static str, name: &'static str, value: u32) -> RegSpec {
    RegSpec {
        root: RegRoot::LocalMachine,
        subkey,
        name,
        desired: Some(RegData::Dword(value)),
    }
}

fn delete(name: &'static str) -> RegSpec {
    RegSpec {
        root: RegRoot::LocalMachine,
        subkey: RUN_KEY,
        name,
        desired: None,
    }
}

fn defender_policy_targets() -> Vec<RegSpec> {
    let mut specs = vec![
        dw(DEFENDER_POLICY, "DisableAntiSpyware", 1),
        dw(DEFENDER_POLICY, "DisableAntiVirus", 1),
        dw(DEFENDER_POLICY, "DisableRoutinelyTakingAction", 1),
        dw(DEFENDER_RTP, "DisableRealtimeMonitoring", 1),
        dw(DEFENDER_RTP, "DisableBehaviorMonitoring", 1),
        dw(DEFENDER_RTP, "DisableIOAVProtection", 1),
        dw(DEFENDER_RTP, "DisableOnAccessProtection", 1),
        dw(DEFENDER_RTP, "DisableScanOnRealtimeEnable", 1),
        dw(DEFENDER_RTP, "DisableScriptScanning", 1),
        dw(DEFENDER_SIGNATURE, "RealtimeSignatureDelivery", 0),
        dw(
            DEFENDER_SIGNATURE,
            "DisableScheduledSignatureUpdateOnBattery",
            1,
        ),
        dw(DEFENDER_SPYNET, "SpynetReporting", 0),
        dw(DEFENDER_SPYNET, "SubmitSamplesConsent", 2),
        dw(DEFENDER_SPYNET, "DisableBlockAtFirstSeen", 1),
    ];
    // Legacy signature-update policy locations used by older Win10 builds.
    specs.push(RegSpec {
        root: RegRoot::LocalMachine,
        subkey: r"SOFTWARE\Policies\Microsoft\Windows Defender\Signature Updates",
        name: "ForceUpdateFromMU",
        desired: Some(RegData::Dword(0)),
    });
    specs
}

fn smartscreen_targets() -> Vec<RegSpec> {
    vec![
        RegSpec {
            root: RegRoot::LocalMachine,
            subkey: SMARTSCREEN_SYSTEM,
            name: "EnableSmartScreen",
            desired: Some(RegData::Dword(0)),
        },
        RegSpec {
            root: RegRoot::LocalMachine,
            subkey: SMARTSCREEN_EDGE,
            name: "SmartScreenEnabled",
            desired: Some(RegData::Dword(0)),
        },
        RegSpec {
            root: RegRoot::LocalMachine,
            subkey: SMARTSCREEN_LEGACY_EDGE,
            name: "EnabledV9",
            desired: Some(RegData::Dword(0)),
        },
    ]
}

fn startup_run_targets() -> Vec<RegSpec> {
    vec![
        RegSpec {
            root: RegRoot::CurrentUser,
            subkey: RUN_KEY,
            name: "Windows Defender",
            desired: None,
        },
        RegSpec {
            root: RegRoot::CurrentUser,
            subkey: RUN_KEY,
            name: "WindowsDefender",
            desired: None,
        },
        delete("Windows Defender"),
        delete("WindowsDefender"),
    ]
}

fn epp_key_tree_targets() -> Vec<(RegRoot, &'static str)> {
    [
        r"*\shellex\ContextMenuHandlers\EPP",
        r"Directory\shellex\ContextMenuHandlers\EPP",
        r"Drive\shellex\ContextMenuHandlers\EPP",
        r"Folder\shellex\ContextMenuHandlers\EPP",
        r"Directory\Background\shellex\ContextMenuHandlers\EPP",
    ]
    .into_iter()
    .map(|key| (RegRoot::ClassesRoot, key))
    .collect()
}

fn sanitize_name(input: &str) -> String {
    let out: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(56)
        .collect();
    if out.is_empty() {
        "item".to_string()
    } else {
        out
    }
}

fn io_err(context: &str, err: impl std::fmt::Display) -> String {
    format!("{context}：{err}")
}

pub fn backups_root(data_dir: &Path) -> PathBuf {
    data_dir.join("defender-backups")
}

/// Read the newest session manifest. Missing directory is `Ok(None)`; any
/// corrupt manifest is an error and blocks new destructive operations.
pub fn latest_manifest(data_dir: &Path) -> Result<Option<(Manifest, PathBuf)>, String> {
    let root = backups_root(data_dir);
    let entries = match fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(io_err("读取 Defender 备份目录失败", err)),
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.join("Manifest.json").is_file())
        .collect();
    dirs.sort();
    let Some(session_dir) = dirs.pop() else {
        return Ok(None);
    };
    let manifest_path = session_dir.join("Manifest.json");
    let bytes = fs::read(&manifest_path)
        .map_err(|e| io_err(&format!("读取 {} 失败", manifest_path.display()), e))?;
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|e| {
        format!(
            "Defender 移除清单 {} 损坏，已拒绝继续操作：{e}",
            manifest_path.display()
        )
    })?;
    if manifest.version != 1 {
        return Err(format!(
            "不支持的 Defender 移除清单版本 {}（位于 {}）",
            manifest.version,
            manifest_path.display()
        ));
    }
    if manifest.session
        != session_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
    {
        return Err(format!(
            "Defender 移除清单会话标识与目录不一致：{}",
            manifest_path.display()
        ));
    }
    Ok(Some((manifest, session_dir)))
}

/// Verify a backup copy against a source path. Both files and directory trees
/// are compared by relative path, type, size and SHA-256. Reparse points are
/// rejected instead of followed.
pub fn verify_backup_tree(
    source: &Path,
    backup: &Path,
    kind: FileKind,
) -> Result<(String, usize, Option<String>), String> {
    let source_entries = collect_tree(source)?;
    let backup_entries = collect_tree(backup)?;
    let source_is_dir = fs::symlink_metadata(source)
        .map_err(|e| format!("读取源 {} 失败：{e}", source.display()))?
        .is_dir();
    let backup_is_dir = fs::symlink_metadata(backup)
        .map_err(|e| format!("读取备份 {} 失败：{e}", backup.display()))?
        .is_dir();
    if source_is_dir != (kind == FileKind::Directory) || backup_is_dir != source_is_dir {
        return Err("源路径/备份的类型与清单不一致".to_string());
    }
    if source_entries.len() != backup_entries.len() {
        return Err(format!(
            "备份条目数不一致（源 {}，备份 {}）",
            source_entries.len(),
            backup_entries.len()
        ));
    }
    for (left, right) in source_entries.iter().zip(backup_entries.iter()) {
        if left.rel != right.rel || left.size != right.size || left.digest != right.digest {
            return Err(format!("备份校验不一致：{}", left.rel));
        }
    }
    let mut material = String::new();
    for entry in &source_entries {
        material.push_str(&format!(
            "{}|{}|{}|{}\n",
            if entry.is_dir { "D" } else { "F" },
            entry.rel,
            entry.size,
            entry.digest
        ));
    }
    let tree_digest = hex(&hash_bytes(HashAlg::Sha256, material.as_bytes())
        .map_err(|e| format!("计算备份摘要失败：{e}"))?);
    let single = if kind == FileKind::File {
        source_entries
            .first()
            .filter(|entry| entry.rel == "." && !entry.is_dir)
            .map(|entry| entry.digest.clone())
    } else {
        None
    };
    Ok((tree_digest, source_entries.len(), single))
}

struct TreeEntry {
    rel: String,
    is_dir: bool,
    size: u64,
    digest: String,
}

fn collect_tree(root: &Path) -> Result<Vec<TreeEntry>, String> {
    let meta = fs::symlink_metadata(root)
        .map_err(|e| format!("读取 {} 元数据失败：{e}", root.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{} 是重解析点/符号链接，拒绝处理", root.display()));
    }
    if meta.is_file() {
        let digest = hex_file(HashAlg::Sha256, root)
            .map_err(|e| format!("计算 {} 的 SHA-256 失败：{e}", root.display()))?;
        return Ok(vec![TreeEntry {
            rel: ".".to_string(),
            is_dir: false,
            size: meta.len(),
            digest,
        }]);
    }
    if !meta.is_dir() {
        return Err(format!("{} 不是普通文件或目录", root.display()));
    }
    let mut out = Vec::new();
    collect_dir(root, root, &mut out)?;
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

fn collect_dir(root: &Path, dir: &Path, out: &mut Vec<TreeEntry>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("读取目录 {} 失败：{e}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("枚举目录 {} 失败：{e}", dir.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("读取 {} 元数据失败：{e}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("{} 是重解析点/符号链接，拒绝备份", path.display()));
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if meta.is_dir() {
            out.push(TreeEntry {
                rel,
                is_dir: true,
                size: 0,
                digest: "DIR".to_string(),
            });
            collect_dir(root, &path, out)?;
        } else if meta.is_file() {
            let digest = hex_file(HashAlg::Sha256, &path)
                .map_err(|e| format!("计算 {} 的 SHA-256 失败：{e}", path.display()))?;
            out.push(TreeEntry {
                rel,
                is_dir: false,
                size: meta.len(),
                digest,
            });
        } else {
            return Err(format!("{} 不是普通文件或目录", path.display()));
        }
    }
    Ok(())
}

fn file_is_utf16_reg(path: &Path) -> Result<(), String> {
    let bytes =
        fs::read(path).map_err(|e| io_err(&format!("读取备份 {} 失败", path.display()), e))?;
    if bytes.len() < 2 || bytes[0] != 0xFF || bytes[1] != 0xFE {
        return Err(format!("{} 不是 UTF-16LE BOM .reg 快照", path.display()));
    }
    Ok(())
}

pub struct RemovalEngine<'a, B: RemovalBackend> {
    backend: &'a B,
    data_dir: &'a Path,
}

impl<'a, B: RemovalBackend> RemovalEngine<'a, B> {
    pub fn new(backend: &'a B, data_dir: &'a Path) -> Self {
        Self { backend, data_dir }
    }

    fn audit(&self, text: &str) {
        crate::append_audit(self.data_dir, &format!("Defender 移除 | {text}"));
    }

    fn session_dir(&self, session: &str) -> PathBuf {
        backups_root(self.data_dir).join(session)
    }

    pub fn save_manifest(&self, manifest: &Manifest) -> Result<(), String> {
        let dir = self.session_dir(&manifest.session);
        fs::create_dir_all(dir.join("Files")).map_err(|e| io_err("创建 Files 备份目录失败", e))?;
        fs::create_dir_all(dir.join("Registry").join("Keys"))
            .map_err(|e| io_err("创建 Registry\\Keys 备份目录失败", e))?;
        fs::create_dir_all(dir.join("Registry").join("Values"))
            .map_err(|e| io_err("创建 Registry\\Values 备份目录失败", e))?;
        let path = dir.join("Manifest.json");
        let json = serde_json::to_vec_pretty(manifest)
            .map_err(|e| format!("序列化 Defender 清单失败：{e}"))?;
        let tmp = dir.join("Manifest.json.tmp");
        {
            let mut file = fs::File::create(&tmp).map_err(|e| io_err("创建清单临时文件失败", e))?;
            file.write_all(&json)
                .map_err(|e| io_err("写入清单临时文件失败", e))?;
            file.sync_all()
                .map_err(|e| io_err("刷新清单临时文件失败", e))?;
        }
        if fs::rename(&tmp, &path).is_err() {
            fs::write(&path, &json).map_err(|e| io_err("写入 Defender 清单失败", e))?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }

    fn new_session(&self) -> Result<Manifest, String> {
        let now_local = self.backend.now_local();
        let digits: String = now_local.chars().filter(|c| c.is_ascii_digit()).collect();
        let base = if digits.len() >= 14 {
            format!(
                "{}-{}-{}-{}-{}-{}",
                &digits[0..4],
                &digits[4..6],
                &digits[6..8],
                &digits[8..10],
                &digits[10..12],
                &digits[12..14]
            )
        } else {
            format!("session-{}", self.backend.now_epoch())
        };
        let mut session = format!("{base}-{:05}", self.backend.now_epoch() % 100_000);
        let root = backups_root(self.data_dir);
        let mut suffix = 1u32;
        while root.join(&session).exists() {
            session = format!("{base}-{:05}-{suffix}", self.backend.now_epoch() % 100_000);
            suffix += 1;
        }
        let dir = self.session_dir(&session);
        fs::create_dir_all(dir.join("Files")).map_err(|e| io_err("创建会话 Files 目录失败", e))?;
        fs::create_dir_all(dir.join("Registry").join("Keys"))
            .map_err(|e| io_err("创建会话 Registry\\Keys 目录失败", e))?;
        fs::create_dir_all(dir.join("Registry").join("Values"))
            .map_err(|e| io_err("创建会话 Registry\\Values 目录失败", e))?;
        let manifest = Manifest::new(session, now_local, self.backend.boot_time_epoch());
        self.save_manifest(&manifest)?;
        Ok(manifest)
    }

    fn load_or_create_session(&self) -> Result<Manifest, String> {
        let Some((manifest, _)) = latest_manifest(self.data_dir)? else {
            return self.new_session();
        };
        match manifest.stage {
            RemovalStage::Restored => self.new_session(),
            RemovalStage::Restoring | RemovalStage::RestoreIncomplete => Err(
                "最近一次 Defender 移除备份尚未完整还原，请先完成“一键还原”，不会新建会话"
                    .to_string(),
            ),
            RemovalStage::Completed => {
                Err("最近一次 Defender 移除已完成，请先一键还原后再考虑新的移除会话".to_string())
            }
            _ => Ok(manifest),
        }
    }

    fn report(
        progress: &dyn Fn(RemovalProgress),
        stage: u8,
        completed: usize,
        total: usize,
        title_zh: &str,
        title_en: &str,
        detail: &str,
    ) {
        progress(RemovalProgress {
            stage,
            completed,
            total,
            title_zh: title_zh.to_string(),
            title_en: title_en.to_string(),
            detail: detail.to_string(),
        });
    }

    /// Stage 1: back up and disable Defender policies, SmartScreen policy,
    /// engine Run values, EPP context-menu handlers, Defender scheduled tasks,
    /// and core AV service/driver start types. Never kills a process.
    pub fn execute_stage1(&self, progress: &dyn Fn(RemovalProgress)) -> Result<Manifest, String> {
        let mut manifest = self.load_or_create_session()?;
        match manifest.stage {
            RemovalStage::AwaitingReboot
            | RemovalStage::Stage1Complete
            | RemovalStage::Stage2InProgress
            | RemovalStage::Stage2Blocked => {
                return Err("阶段 1 已完成并备份；请继续阶段 2、还原，或先重启再继续".to_string());
            }
            _ => {}
        }
        let now = self.backend.now_local();
        manifest.stage = RemovalStage::Stage1InProgress;
        manifest.updated_at = now.clone();
        self.save_manifest(&manifest)?;

        let tasks = self.backend.list_tasks();
        let defender_tasks: Result<Vec<TaskSnapshot>, String> = tasks.map(|all| {
            all.into_iter()
                .filter(|t| {
                    t.path
                        .to_ascii_lowercase()
                        .starts_with(DEFENDER_TASK_PREFIX)
                })
                .collect()
        });
        let task_count = defender_tasks.as_ref().map(|v| v.len()).unwrap_or(1);
        let services = self.backend.service_names();
        let total = 3 + epp_key_tree_targets().len() + task_count + services.len();
        let mut completed = 0usize;

        // 1) Registry values: Defender policy, SmartScreen policy, Run entries.
        for (id, zh, en, specs) in [
            (
                "reg.defender-policy",
                "Defender 防病毒策略",
                "Defender antivirus policy",
                defender_policy_targets(),
            ),
            (
                "reg.smartscreen-policy",
                "SmartScreen 策略",
                "SmartScreen policy",
                smartscreen_targets(),
            ),
            (
                "reg.engine-run",
                "引擎启动项（保留安全中心托盘）",
                "Engine startup entries (Security tray untouched)",
                startup_run_targets(),
            ),
        ] {
            let detail = if matches!(
                manifest.step(id).map(|s| s.status),
                Some(StepStatus::Ok | StepStatus::Skipped)
            ) {
                self.skip_done(&manifest, id)
            } else {
                self.apply_registry_group(&mut manifest, id, zh, en, &specs)?
            };
            completed += 1;
            Self::report(progress, 1, completed, total, zh, en, &detail);
        }

        // 2) Right-click scan EPP handler key trees, one tree per step.
        for (root, subkey) in epp_key_tree_targets() {
            let index = completed + 1;
            let scope = subkey
                .split_once(r"\shellex")
                .map(|(head, _)| head)
                .unwrap_or_else(|| subkey.split('\\').next().unwrap_or(subkey));
            let title_zh = format!("右键扫描入口：{scope}");
            let title_en = format!("Right-click scan entry: {scope}");
            let id = format!("regtree.{:02}", index);
            let detail = if matches!(
                manifest.step(&id).map(|s| s.status),
                Some(StepStatus::Ok | StepStatus::Skipped)
            ) {
                self.skip_done(&manifest, &id)
            } else {
                self.apply_registry_tree(&mut manifest, &id, &title_zh, &title_en, root, subkey)?
            };
            completed += 1;
            Self::report(progress, 1, completed, total, &title_zh, &title_en, &detail);
        }

        // 3) Scheduled tasks under the Defender task folder.
        match defender_tasks {
            Ok(tasks) => {
                for task in &tasks {
                    let name = task.path.rsplit('\\').next().unwrap_or(&task.path);
                    let title_zh = format!("Defender 计划任务：{name}");
                    let title_en = format!("Defender scheduled task: {name}");
                    let id = format!("task.{}", sanitize_name(name));
                    let detail = if matches!(
                        manifest.step(&id).map(|s| s.status),
                        Some(StepStatus::Ok | StepStatus::Skipped)
                    ) {
                        self.skip_done(&manifest, &id)
                    } else {
                        self.apply_task(
                            &mut manifest,
                            &id,
                            &title_zh,
                            &title_en,
                            &task.path,
                            task.enabled,
                        )?
                    };
                    completed += 1;
                    Self::report(progress, 1, completed, total, &title_zh, &title_en, &detail);
                }
            }
            Err(err) => {
                let zh = "Defender 计划任务（枚举）";
                let en = "Defender scheduled tasks (enumeration)";
                manifest.set_step(
                    "tasks.enumerate",
                    zh,
                    en,
                    StepStatus::Failed,
                    format!("无法枚举计划任务，未修改任何任务：{err}"),
                    &self.backend.now_local(),
                );
                self.save_manifest(&manifest)?;
                completed += 1;
                Self::report(progress, 1, completed, total, zh, en, &err);
            }
        }

        // 4) Core AV services / drivers / filter driver, each with backup first.
        for name in &services {
            let title_zh = format!("服务/驱动：{name}");
            let title_en = format!("Service/driver: {name}");
            let id = format!("service.{name}");
            let detail = if matches!(
                manifest.step(&id).map(|s| s.status),
                Some(StepStatus::Ok | StepStatus::Skipped | StepStatus::PendingReboot)
            ) {
                self.skip_done(&manifest, &id)
            } else {
                self.apply_service(&mut manifest, &id, &title_zh, &title_en, name)?
            };
            completed += 1;
            Self::report(progress, 1, completed, total, &title_zh, &title_en, &detail);
        }

        let stage1_failed = manifest
            .steps
            .iter()
            .any(|s| s.status == StepStatus::Failed && !s.id.starts_with("dependency."));
        let pending = manifest
            .steps
            .iter()
            .any(|s| s.status == StepStatus::PendingReboot);
        manifest.stage = if stage1_failed {
            RemovalStage::Stage1Blocked
        } else if pending {
            RemovalStage::AwaitingReboot
        } else {
            RemovalStage::Stage1Complete
        };
        manifest.updated_at = self.backend.now_local();
        self.save_manifest(&manifest)?;
        self.audit(&format!(
            "阶段 1 结束 session={} stage={:?} ok={} failed={} pending_reboot={}",
            manifest.session,
            manifest.stage,
            manifest
                .steps
                .iter()
                .filter(|s| s.status == StepStatus::Ok)
                .count(),
            manifest
                .steps
                .iter()
                .filter(|s| s.status == StepStatus::Failed)
                .count(),
            manifest
                .steps
                .iter()
                .filter(|s| s.status == StepStatus::PendingReboot)
                .count()
        ));
        Ok(manifest)
    }

    fn skip_done(&self, manifest: &Manifest, id: &str) -> String {
        manifest
            .step(id)
            .map(|s| s.detail.clone())
            .unwrap_or_else(|| "此前已完成，保持现状".to_string())
    }

    fn capture_registry_value(
        &self,
        manifest: &mut Manifest,
        spec: &RegSpec,
    ) -> Result<usize, String> {
        if let Some(index) = manifest.registry_values.iter().position(|v| {
            RegRoot::parse(&v.root) == Some(spec.root)
                && v.subkey.eq_ignore_ascii_case(spec.subkey)
                && v.name.eq_ignore_ascii_case(spec.name)
        }) {
            return Ok(index);
        }
        let original = self.backend.reg_read(spec.root, spec.subkey, spec.name)?;
        let existed_key = self.backend.reg_key_exists(spec.root, spec.subkey)?;
        let session_dir = self.session_dir(&manifest.session);
        let index = manifest.registry_values.len() + 1;
        let leaf = spec.subkey.rsplit('\\').next().unwrap_or("key");
        let key_export_rel = if existed_key {
            let rel = format!("Registry/Keys/{:02}-{}.reg", index, sanitize_name(leaf));
            let dest = session_dir.join(&rel);
            self.backend.reg_export_key(spec.root, spec.subkey, &dest)?;
            file_is_utf16_reg(&dest)?;
            Some(rel)
        } else {
            None
        };
        let value_rel = format!(
            "Registry/Values/{:02}-{}-{}.reg",
            index,
            sanitize_name(leaf),
            sanitize_name(if spec.name.is_empty() {
                "default"
            } else {
                spec.name
            })
        );
        let value_dest = session_dir.join(&value_rel);
        let bytes = wa_win::reg::single_value_reg_file(
            spec.root,
            spec.subkey,
            spec.name,
            original.as_ref(),
        );
        fs::write(&value_dest, bytes).map_err(|e| io_err("写原值 .reg 快照失败", e))?;
        file_is_utf16_reg(&value_dest)?;
        manifest.registry_values.push(RegistryValueBackup {
            root: spec.root.name().to_string(),
            subkey: spec.subkey.to_string(),
            name: spec.name.to_string(),
            existed: original.is_some(),
            original: original.as_ref().map(SavedRegData::from),
            key_export: key_export_rel,
            value_export: value_rel,
        });
        Ok(index)
    }

    fn apply_registry_group(
        &self,
        manifest: &mut Manifest,
        id: &str,
        title_zh: &str,
        title_en: &str,
        specs: &[RegSpec],
    ) -> Result<String, String> {
        if specs.is_empty() {
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Skipped,
                "没有目标值",
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok("没有目标值".to_string());
        }
        for spec in specs {
            if let Err(err) = self.capture_registry_value(manifest, spec) {
                let detail = format!("备份未完成，未改任何值：{err}");
                manifest.set_step(
                    id,
                    title_zh,
                    title_en,
                    StepStatus::Failed,
                    &detail,
                    &self.backend.now_local(),
                );
                self.save_manifest(manifest)?;
                return Ok(detail);
            }
        }
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Pending,
            format!("{} 个值已快照，准备写入", specs.len()),
            &self.backend.now_local(),
        );
        // Durable manifest + verified .reg files exist before the first write.
        self.save_manifest(manifest)?;

        let mut failed: Option<String> = None;
        for spec in specs {
            let result = match &spec.desired {
                Some(data) => self
                    .backend
                    .reg_set(spec.root, spec.subkey, spec.name, data)
                    .and_then(|()| {
                        let actual = self.backend.reg_read(spec.root, spec.subkey, spec.name)?;
                        if actual.as_ref() == Some(data) {
                            Ok(())
                        } else {
                            Err("写入后回读值不一致".to_string())
                        }
                    }),
                None => self
                    .backend
                    .reg_delete_value(spec.root, spec.subkey, spec.name)
                    .and_then(|()| {
                        let actual = self.backend.reg_read(spec.root, spec.subkey, spec.name)?;
                        if actual.is_none() {
                            Ok(())
                        } else {
                            Err("删除后回读值仍存在".to_string())
                        }
                    }),
            };
            if let Err(err) = result {
                failed = Some(format!(
                    r"{}\{} :: {} => {err}",
                    spec.root.name(),
                    spec.subkey,
                    spec.name
                ));
                break;
            }
        }
        if let Some(reason) = failed {
            let mut rollback_errors = Vec::new();
            for spec in specs.iter().rev() {
                if let Err(err) =
                    self.restore_registry_value(manifest, spec.root, spec.subkey, spec.name)
                {
                    rollback_errors.push(err);
                }
            }
            let detail = if rollback_errors.is_empty() {
                format!("写入被拒绝或回读失败：{reason}；已恢复该项原值")
            } else {
                format!(
                    "写入被拒绝或回读失败：{reason}；自动恢复不完整：{}",
                    rollback_errors.join("；")
                )
            };
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            self.audit(&format!("{title_zh} 失败：{reason}"));
            return Ok(detail);
        }
        let detail = format!(
            "{} 个注册表值已写入并回读校验，原类型/原值已保存",
            specs.len()
        );
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Ok,
            &detail,
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        Ok(detail)
    }

    fn restore_registry_value(
        &self,
        manifest: &Manifest,
        root: RegRoot,
        subkey: &str,
        name: &str,
    ) -> Result<(), String> {
        let backup = manifest
            .registry_values
            .iter()
            .find(|v| {
                RegRoot::parse(&v.root) == Some(root)
                    && v.subkey.eq_ignore_ascii_case(subkey)
                    && v.name.eq_ignore_ascii_case(name)
            })
            .ok_or_else(|| format!("缺少 {} {} 的原值快照", root.name(), subkey))?;
        if backup.existed {
            let original = backup
                .original
                .as_ref()
                .ok_or_else(|| "原值快照存在标记与原数据不一致".to_string())?;
            let data = original.to_reg_data();
            self.backend.reg_set(root, subkey, name, &data)?;
            let actual = self.backend.reg_read(root, subkey, name)?;
            if actual.as_ref() != Some(&data) {
                return Err(format!("写回原值后回读不一致：{}", backup.full_path()));
            }
        } else {
            self.backend.reg_delete_value(root, subkey, name)?;
            if self.backend.reg_read(root, subkey, name)?.is_some() {
                return Err(format!("删除新增值后回读仍存在：{}", backup.full_path()));
            }
        }
        Ok(())
    }

    fn capture_tree_recursive(&self, root: RegRoot, subkey: &str) -> Result<RegTreeNode, String> {
        let values = self
            .backend
            .reg_enum_values(root, subkey)?
            .into_iter()
            .map(|(name, data)| SavedRegValue {
                name,
                data: SavedRegData::from(&data),
            })
            .collect();
        let mut subkeys = Vec::new();
        for name in self.backend.reg_enum_subkeys(root, subkey)? {
            let child_path = format!(r"{subkey}\{name}");
            let tree = self.capture_tree_recursive(root, &child_path)?;
            subkeys.push(NamedRegTree { name, tree });
        }
        Ok(RegTreeNode { values, subkeys })
    }

    fn apply_registry_tree(
        &self,
        manifest: &mut Manifest,
        id: &str,
        title_zh: &str,
        title_en: &str,
        root: RegRoot,
        subkey: &'static str,
    ) -> Result<String, String> {
        let index = if let Some(index) = manifest.registry_trees.iter().position(|t| {
            RegRoot::parse(&t.root) == Some(root) && t.subkey.eq_ignore_ascii_case(subkey)
        }) {
            index
        } else {
            let existed = self.backend.reg_key_exists(root, subkey)?;
            let session_dir = self.session_dir(&manifest.session);
            let export_rel = if existed {
                let rel = format!(
                    "Registry/Keys/{:02}-tree-{}.reg",
                    manifest.registry_trees.len() + 1,
                    sanitize_name(subkey.rsplit('\\').next().unwrap_or("key"))
                );
                let dest = session_dir.join(&rel);
                self.backend.reg_export_key(root, subkey, &dest)?;
                file_is_utf16_reg(&dest)?;
                Some(rel)
            } else {
                None
            };
            let tree = if existed {
                Some(self.capture_tree_recursive(root, subkey)?)
            } else {
                None
            };
            manifest.registry_trees.push(RegistryTreeBackup {
                root: root.name().to_string(),
                subkey: subkey.to_string(),
                existed,
                export_file: export_rel,
                tree,
            });
            manifest.registry_trees.len() - 1
        };
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Pending,
            "键树快照已校验，准备移除右键扫描入口",
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        let existed = manifest.registry_trees[index].existed;
        if !existed {
            let detail = "注册表键不存在，无需修改（已记录缺失状态）".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Skipped,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        let result = self
            .backend
            .reg_delete_key_tree(root, subkey)
            .and_then(|()| {
                if self.backend.reg_key_exists(root, subkey)? {
                    Err("删除键树后回读仍然存在".to_string())
                } else {
                    Ok(())
                }
            });
        if let Err(err) = result {
            let rollback = self.restore_registry_tree(&manifest.registry_trees[index]);
            let detail = match rollback {
                Ok(()) => format!("移除被拒绝：{err}；已按快照恢复键树"),
                Err(rb) => format!("移除被拒绝：{err}；键树自动恢复失败：{rb}"),
            };
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        let detail = "右键扫描入口键树已备份（UTF-16 .reg + 精确树快照）并移除".to_string();
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Ok,
            &detail,
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        Ok(detail)
    }

    fn write_tree(&self, root: RegRoot, subkey: &str, node: &RegTreeNode) -> Result<(), String> {
        // Ensure empty keys and subkeys are recreated faithfully during restore.
        self.backend.reg_create_key(root, subkey)?;
        for value in &node.values {
            self.backend
                .reg_set(root, subkey, &value.name, &value.data.to_reg_data())?;
        }
        for child in &node.subkeys {
            let child_key = format!(r"{subkey}\{}", child.name);
            self.write_tree(root, &child_key, &child.tree)?;
        }
        Ok(())
    }

    fn restore_registry_tree(&self, backup: &RegistryTreeBackup) -> Result<(), String> {
        let root = backup
            .reg_root()
            .ok_or_else(|| format!("未知注册表根 {}", backup.root))?;
        if !backup.existed {
            self.backend.reg_delete_key_tree(root, &backup.subkey)?;
            if self.backend.reg_key_exists(root, &backup.subkey)? {
                return Err(format!("删除新增键树后回读仍存在：{}", backup.full_path()));
            }
            return Ok(());
        }
        let tree = backup
            .tree
            .as_ref()
            .ok_or_else(|| format!("键树快照缺少原数据：{}", backup.full_path()))?;
        self.backend.reg_delete_key_tree(root, &backup.subkey)?;
        if self.backend.reg_key_exists(root, &backup.subkey)? {
            return Err(format!("重建前无法清空现有键树：{}", backup.full_path()));
        }
        self.write_tree(root, &backup.subkey, tree)?;
        let actual = self.capture_tree_recursive(root, &backup.subkey)?;
        if &actual != tree {
            return Err(format!(
                "重建后回读键树与快照不一致：{}",
                backup.full_path()
            ));
        }
        Ok(())
    }

    fn apply_task(
        &self,
        manifest: &mut Manifest,
        id: &str,
        title_zh: &str,
        title_en: &str,
        path: &str,
        enabled: bool,
    ) -> Result<String, String> {
        let backup_index = if let Some(index) = manifest
            .tasks
            .iter()
            .position(|t| t.path.eq_ignore_ascii_case(path))
        {
            index
        } else {
            manifest.tasks.push(TaskBackup {
                path: path.to_string(),
                existed: true,
                original_enabled: enabled,
            });
            manifest.tasks.len() - 1
        };
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Pending,
            "原启用状态已记录，准备停用",
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        let original_enabled = manifest.tasks[backup_index].original_enabled;
        if !enabled || !original_enabled {
            let detail = "任务原本已停用，保持现状（原状态已记录）".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Skipped,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        let result = self.backend.task_set_enabled(path, false).and_then(|()| {
            let now = self
                .backend
                .list_tasks()?
                .into_iter()
                .find(|t| t.path.eq_ignore_ascii_case(path))
                .ok_or_else(|| "停用后任务不存在，无法回读".to_string())?;
            if now.enabled {
                Err("停用后回读任务仍处于启用状态".to_string())
            } else {
                Ok(())
            }
        });
        if let Err(err) = result {
            let rollback = self.backend.task_set_enabled(path, original_enabled);
            let detail = match rollback {
                Ok(()) => format!("任务停用被拒绝或回读失败：{err}；已恢复原启用状态"),
                Err(rb) => format!("任务停用失败：{err}；恢复原状态失败：{rb}"),
            };
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        let detail = "计划任务已停用并回读确认（原启用状态已记录）".to_string();
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Ok,
            &detail,
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        Ok(detail)
    }

    fn apply_service(
        &self,
        manifest: &mut Manifest,
        id: &str,
        title_zh: &str,
        title_en: &str,
        name: &str,
    ) -> Result<String, String> {
        let backup_index = if let Some(index) = manifest
            .services
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(name))
        {
            index
        } else {
            let snapshot = self.backend.service_get(name)?;
            manifest.services.push(ServiceBackup {
                name: name.to_string(),
                existed: snapshot.is_some(),
                original_start: snapshot.as_ref().map(|s| s.start),
                original_running: snapshot.as_ref().is_some_and(|s| s.running()),
                original_delayed: snapshot.as_ref().is_some_and(|s| s.delayed),
            });
            manifest.services.len() - 1
        };
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Pending,
            "SCM 原启动类型/运行状态已记录，准备停用",
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        let backup = manifest.services[backup_index].clone();
        if !backup.existed {
            let detail = "服务不存在（可能已由系统精简/移除），未做修改".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Skipped,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        let Some(original_start) = backup.original_start else {
            let detail = "原启动类型缺失，已中止该项且未修改".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        };
        let current = self.backend.service_get(name)?;
        if original_start == StartMode::Disabled
            && !backup.original_running
            && current
                .as_ref()
                .is_some_and(|s| s.start == StartMode::Disabled && !s.running())
        {
            let detail = "服务原本已禁用且未运行，保持现状（原配置已记录）".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Ok,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }

        let mut changed_start = false;
        let mut changed_running = false;
        let result = (|| -> Result<(), String> {
            let now = self.backend.service_get(name)?;
            if now.as_ref().is_some_and(|s| s.start != StartMode::Disabled) {
                self.backend.service_set_start(name, StartMode::Disabled)?;
                changed_start = true;
            }
            let after_start = self
                .backend
                .service_get(name)?
                .ok_or_else(|| "服务在修改后消失".to_string())?;
            if after_start.start != StartMode::Disabled {
                return Err(format!(
                    "启动类型回读为 {}，不是 Disabled",
                    after_start.start.label_zh()
                ));
            }
            if after_start.running() {
                changed_running = true;
                self.backend.service_stop(name, 15_000)?;
                let after_stop = self
                    .backend
                    .service_get(name)?
                    .ok_or_else(|| "服务在停止后消失".to_string())?;
                if after_stop.running() {
                    return Err("SCM 停止服务后回读仍在运行".to_string());
                }
            }
            Ok(())
        })();

        if let Err(err) = result {
            let mut rollback_errors = Vec::new();
            let current_after = self.backend.service_get(name).ok().flatten();
            let need_restore_start = current_after
                .as_ref()
                .is_none_or(|snapshot| snapshot.start != original_start);
            if changed_start || need_restore_start {
                if let Err(e) = self.backend.service_set_start(name, original_start) {
                    rollback_errors.push(e);
                }
                if original_start == StartMode::Auto
                    && let Err(e) = self
                        .backend
                        .service_set_delayed(name, backup.original_delayed)
                {
                    rollback_errors.push(e);
                }
            }
            let currently_running = current_after.as_ref().is_some_and(|s| s.running());
            if (changed_running || !currently_running)
                && backup.original_running
                && let Err(e) = self.backend.service_start(name, 15_000)
            {
                rollback_errors.push(e);
            }
            let detail = if rollback_errors.is_empty() {
                format!("SCM 拒绝或回读失败：{err}；已恢复该项原启动配置")
            } else {
                format!(
                    "SCM 拒绝或回读失败：{err}；自动恢复不完整：{}",
                    rollback_errors.join("；")
                )
            };
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            self.audit(&format!("{title_zh} 失败：{err}"));
            return Ok(detail);
        }

        let detail = if backup.original_running {
            format!(
                "原启动={}，原状态=运行；已设为 Disabled 且已停止，重启后复核（原配置/延迟启动标记已保存）",
                original_start.label_zh()
            )
        } else {
            format!(
                "原启动={}，原状态=未运行；已设为 Disabled（原本未运行），重启后复核（原配置/延迟启动标记已保存）",
                original_start.label_zh()
            )
        };
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::PendingReboot,
            &detail,
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        Ok(detail)
    }

    /// Stage 2: only after reboot (unless no service changed). Refuses to
    /// delete anything while MsMpEng is running or a core service is active.
    /// Each file/directory is backed up + verified + manifested before delete.
    pub fn execute_stage2(&self, progress: &dyn Fn(RemovalProgress)) -> Result<Manifest, String> {
        let Some((mut manifest, _)) = latest_manifest(self.data_dir)? else {
            return Err("没有 Defender 移除会话，请先执行阶段 1 的预检与备份".to_string());
        };
        if matches!(
            manifest.stage,
            RemovalStage::Completed
                | RemovalStage::Restored
                | RemovalStage::Restoring
                | RemovalStage::RestoreIncomplete
        ) {
            return Err(format!(
                "当前会话状态为 {:?}，不能继续阶段 2",
                manifest.stage
            ));
        }
        if matches!(
            manifest.stage,
            RemovalStage::Stage1InProgress | RemovalStage::Stage1Blocked
        ) {
            return Err("阶段 1 尚未全部成功或仍有失败项；请先重试阶段 1 或一键还原".to_string());
        }
        let boot_now = self.backend.boot_time_epoch();
        let boot_changed = boot_now.abs_diff(manifest.boot_time_unix) > 5;
        if manifest.stage != RemovalStage::Stage1Complete && !boot_changed {
            return Err(
                "阶段 2 需要先手动重启 Windows 并重新打开 WinAtelier；本次未删除任何文件，也未修改任何状态"
                    .to_string(),
            );
        }

        // After the reboot, verify every changed service/driver really stayed
        // disabled and is not running before touching engine files.
        let pending_ids: Vec<String> = manifest
            .steps
            .iter()
            .filter(|s| {
                matches!(
                    s.status,
                    StepStatus::PendingReboot | StepStatus::VerifiedAfterReboot
                ) && s.id.starts_with("service.")
            })
            .map(|s| s.id.clone())
            .collect();
        let mut dependency_failed = Vec::new();
        for id in pending_ids {
            let name = id.trim_start_matches("service.").to_string();
            let title_zh = format!("重启后复核：{name}");
            let title_en = format!("Post-reboot check: {name}");
            let now = self.backend.now_local();
            match self.backend.service_get(&name) {
                Ok(Some(snapshot))
                    if snapshot.start == StartMode::Disabled && !snapshot.running() =>
                {
                    manifest.set_step(
                        &id,
                        title_zh.as_str(),
                        title_en.as_str(),
                        StepStatus::VerifiedAfterReboot,
                        format!("重启后复核：{} 启动类型为 Disabled，服务/驱动未运行", name),
                        &now,
                    );
                }
                Ok(Some(snapshot)) => {
                    let detail = format!(
                        "重启后复核失败：启动类型={}，运行={}；系统或篡改防护可能恢复了配置",
                        snapshot.start.label_zh(),
                        if snapshot.running() { "是" } else { "否" }
                    );
                    manifest.set_step(
                        &id,
                        title_zh.as_str(),
                        title_en.as_str(),
                        StepStatus::Failed,
                        &detail,
                        &now,
                    );
                    dependency_failed.push(detail);
                }
                Ok(None) => {
                    let detail = "重启后复核：服务不存在（已移除或系统精简）".to_string();
                    manifest.set_step(
                        &id,
                        title_zh.as_str(),
                        title_en.as_str(),
                        StepStatus::VerifiedAfterReboot,
                        &detail,
                        &now,
                    );
                }
                Err(err) => {
                    let detail = format!("重启后复核失败：{err}");
                    manifest.set_step(
                        &id,
                        title_zh.as_str(),
                        title_en.as_str(),
                        StepStatus::Failed,
                        &detail,
                        &now,
                    );
                    dependency_failed.push(detail);
                }
            }
        }
        let engine_running = match self.backend.engine_running() {
            Ok(running) => running,
            Err(err) => {
                let detail = format!("无法确认 MsMpEng 是否运行，已中止：{err}");
                manifest.set_step(
                    "dependency.engine",
                    "引擎进程复核",
                    "Engine process check",
                    StepStatus::Failed,
                    &detail,
                    &self.backend.now_local(),
                );
                manifest.stage = RemovalStage::Stage1Blocked;
                self.save_manifest(&manifest)?;
                return Ok(manifest);
            }
        };
        if engine_running {
            let detail =
                "MsMpEng 仍在运行，拒绝删除任何引擎/驱动/定义文件；请确认阶段 1 成功并重启后再试"
                    .to_string();
            manifest.set_step(
                "dependency.engine",
                "引擎进程复核",
                "Engine process check",
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            manifest.stage = RemovalStage::Stage1Blocked;
            self.save_manifest(&manifest)?;
            self.audit("阶段 2 被阻止：MsMpEng 仍在运行，未删除任何文件");
            return Ok(manifest);
        }
        manifest.set_step(
            "dependency.engine",
            "引擎进程复核",
            "Engine process check",
            StepStatus::Ok,
            "MsMpEng 未运行；核心服务已禁用",
            &self.backend.now_local(),
        );
        if !dependency_failed.is_empty() {
            manifest.stage = RemovalStage::Stage1Blocked;
            self.save_manifest(&manifest)?;
            return Ok(manifest);
        }

        let now = self.backend.now_local();
        manifest.stage = RemovalStage::Stage2InProgress;
        manifest.updated_at = now.clone();
        self.save_manifest(&manifest)?;
        let targets = self.backend.file_targets();
        let total = targets.len().max(1);
        let mut completed = 0usize;
        for (idx, target) in targets.iter().enumerate() {
            let leaf = target
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string)
                .unwrap_or_else(|| target.display().to_string());
            let title_zh = format!("引擎/驱动/定义：{leaf}");
            let title_en = format!("Engine/driver/definitions: {leaf}");
            let id = format!("file.{:03}", idx + 1);
            let detail = if matches!(
                manifest.step(&id).map(|s| s.status),
                Some(StepStatus::Ok | StepStatus::Skipped)
            ) {
                self.skip_done(&manifest, &id)
            } else {
                self.backup_and_remove_file(
                    &mut manifest,
                    &id,
                    &title_zh,
                    &title_en,
                    idx + 1,
                    target,
                )?
            };
            completed += 1;
            Self::report(progress, 2, completed, total, &title_zh, &title_en, &detail);
        }

        let stage2_failed = manifest
            .steps
            .iter()
            .any(|s| s.id.starts_with("file.") && s.status == StepStatus::Failed)
            || manifest
                .steps
                .iter()
                .any(|s| s.id.starts_with("dependency.") && s.status == StepStatus::Failed);
        manifest.stage = if stage2_failed {
            RemovalStage::Stage2Blocked
        } else {
            RemovalStage::Completed
        };
        manifest.updated_at = self.backend.now_local();
        self.save_manifest(&manifest)?;
        self.audit(&format!(
            "阶段 2 结束 session={} stage={:?} files={}",
            manifest.session,
            manifest.stage,
            manifest.files.len()
        ));
        Ok(manifest)
    }

    fn backup_and_remove_file(
        &self,
        manifest: &mut Manifest,
        id: &str,
        title_zh: &str,
        title_en: &str,
        ordinal: usize,
        source: &Path,
    ) -> Result<String, String> {
        if !self.backend.path_exists(source) {
            let detail = "路径不存在，无需备份或删除".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Skipped,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        let source_text = source.to_string_lossy().to_string();
        let existing_index = manifest
            .files
            .iter()
            .position(|f| f.source.eq_ignore_ascii_case(&source_text));
        let file_backup = if let Some(index) = existing_index {
            let existing = manifest.files[index].clone();
            if !existing.verified {
                let detail = "已有文件备份未标记为已校验，拒绝删除".to_string();
                manifest.set_step(
                    id,
                    title_zh,
                    title_en,
                    StepStatus::Failed,
                    &detail,
                    &self.backend.now_local(),
                );
                self.save_manifest(manifest)?;
                return Ok(detail);
            }
            let backup_path = self
                .session_dir(&manifest.session)
                .join(&existing.backup_rel);
            match verify_backup_tree(source, &backup_path, existing.kind) {
                Ok((digest, count, _sha))
                    if digest == existing.tree_digest && count == existing.entry_count =>
                {
                    existing
                }
                Ok(_) => {
                    let detail =
                        "源文件在首次备份后发生变化，旧备份不再匹配；已拒绝删除，未覆盖原始备份"
                            .to_string();
                    manifest.set_step(
                        id,
                        title_zh,
                        title_en,
                        StepStatus::Failed,
                        &detail,
                        &self.backend.now_local(),
                    );
                    self.save_manifest(manifest)?;
                    return Ok(detail);
                }
                Err(err) => {
                    let detail = format!("已有备份校验失败，未删除：{err}");
                    manifest.set_step(
                        id,
                        title_zh,
                        title_en,
                        StepStatus::Failed,
                        &detail,
                        &self.backend.now_local(),
                    );
                    self.save_manifest(manifest)?;
                    return Ok(detail);
                }
            }
        } else {
            let Some(kind) = self.backend.path_kind(source) else {
                let detail =
                    "路径是重解析点、符号链接或特殊文件，不支持安全备份；未删除".to_string();
                manifest.set_step(
                    id,
                    title_zh,
                    title_en,
                    StepStatus::Failed,
                    &detail,
                    &self.backend.now_local(),
                );
                self.save_manifest(manifest)?;
                return Ok(detail);
            };
            let file_kind = match kind {
                PathKind::File => FileKind::File,
                PathKind::Directory => FileKind::Directory,
            };
            let leaf = source
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("item");
            let backup_rel = format!("Files/{ordinal:02}-{}", sanitize_name(leaf));
            let backup_path = self.session_dir(&manifest.session).join(&backup_rel);
            if backup_path.exists() {
                let _ = wa_win::fs::delete_permanent(&backup_path);
            }
            if let Err(err) = self.backend.copy_path(source, &backup_path) {
                let detail = format!("备份失败，未删除任何文件：{err}");
                manifest.set_step(
                    id,
                    title_zh,
                    title_en,
                    StepStatus::Failed,
                    &detail,
                    &self.backend.now_local(),
                );
                self.save_manifest(manifest)?;
                self.audit(&format!("{title_zh} 备份失败，未删除：{err}"));
                return Ok(detail);
            }
            match verify_backup_tree(source, &backup_path, file_kind) {
                Ok((tree_digest, entry_count, sha256)) => {
                    let record = FileBackup {
                        source: source_text.clone(),
                        backup_rel,
                        kind: file_kind,
                        verified: true,
                        sha256,
                        entry_count,
                        tree_digest,
                    };
                    manifest.files.push(record.clone());
                    record
                }
                Err(err) => {
                    let detail = format!("备份校验失败，未删除：{err}");
                    manifest.set_step(
                        id,
                        title_zh,
                        title_en,
                        StepStatus::Failed,
                        &detail,
                        &self.backend.now_local(),
                    );
                    self.save_manifest(manifest)?;
                    self.audit(&format!("{title_zh} 备份校验失败，未删除：{err}"));
                    return Ok(detail);
                }
            }
        };

        // Verify the backup persisted in the manifest before destructive call.
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Pending,
            format!(
                "备份已校验（{} 项，SHA/树摘要 {}…），准备移除原路径",
                file_backup.entry_count,
                &file_backup.tree_digest[..12.min(file_backup.tree_digest.len())]
            ),
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        let backup_path = self
            .session_dir(&manifest.session)
            .join(&file_backup.backup_rel);
        if !backup_path.exists() || !file_backup.verified {
            let detail = "删除前复核发现备份不可用，已中止且未删除".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        // Re-check the source against the backup immediately before deletion:
        // if Windows Update changed a file while the manifest was syncing, do
        // not delete the newer content under an older backup.
        if let Err(err) = verify_backup_tree(source, &backup_path, file_backup.kind).and_then(
            |(digest, count, _)| {
                if digest == file_backup.tree_digest && count == file_backup.entry_count {
                    Ok(())
                } else {
                    Err("删除前复核发现源已变化或备份摘要不一致".to_string())
                }
            },
        ) {
            let detail = format!("{err}；已中止该项，未删除，备份保留");
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        if let Err(err) = self.backend.remove_path(source) {
            let detail = format!("删除被拒绝：{err}；备份已保留，可用一键还原恢复");
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            self.audit(&format!("{title_zh} 删除失败：{err}；备份保留"));
            return Ok(detail);
        }
        if self.backend.path_exists(source) {
            let detail = "删除调用返回成功，但原路径仍存在；备份已保留".to_string();
            manifest.set_step(
                id,
                title_zh,
                title_en,
                StepStatus::Failed,
                &detail,
                &self.backend.now_local(),
            );
            self.save_manifest(manifest)?;
            return Ok(detail);
        }
        let detail = format!(
            "已先备份并校验（{} 项，摘要 {}…），再移除原路径并回读确认不存在",
            file_backup.entry_count,
            &file_backup.tree_digest[..12.min(file_backup.tree_digest.len())]
        );
        manifest.set_step(
            id,
            title_zh,
            title_en,
            StepStatus::Ok,
            &detail,
            &self.backend.now_local(),
        );
        self.save_manifest(manifest)?;
        Ok(detail)
    }

    /// Restore the latest session in reverse dependency order. Backups are
    /// retained even after a successful restore. Failures are listed and leave
    /// the stage retryable instead of claiming success.
    pub fn restore(&self, progress: &dyn Fn(RemovalProgress)) -> Result<Manifest, String> {
        let Some((mut manifest, _)) = latest_manifest(self.data_dir)? else {
            return Err("没有可还原的 Defender 移除会话".to_string());
        };
        if manifest.stage == RemovalStage::Restored {
            return Err("最近一次 Defender 移除会话已经还原".to_string());
        }
        manifest.stage = RemovalStage::Restoring;
        manifest.restore = Some(RestoreReport::default());
        manifest.updated_at = self.backend.now_local();
        self.save_manifest(&manifest)?;
        let total = manifest.files.len()
            + manifest.registry_trees.len()
            + manifest.registry_values.len()
            + manifest.services.iter().filter(|s| s.existed).count()
            + manifest.tasks.len();
        let total = total.max(1);
        let mut done = 0usize;

        // 1) Files/drivers/definitions.
        let files = manifest.files.clone();
        for file in files.iter().rev() {
            if !file.verified {
                let item = RestoreItem {
                    kind: "file".into(),
                    target: file.source.clone(),
                    ok: false,
                    pending_reboot: false,
                    detail: "备份未通过校验，拒绝用于恢复".into(),
                };
                self.add_restore_item(&mut manifest, item)?;
                done += 1;
                Self::report(
                    progress,
                    3,
                    done,
                    total,
                    "还原文件",
                    "Restore files",
                    &file.source,
                );
                continue;
            }
            let backup_path = self.session_dir(&manifest.session).join(&file.backup_rel);
            let dest = PathBuf::from(&file.source);
            let result = (|| -> Result<(), String> {
                if !backup_path.exists() {
                    return Err("备份文件/目录不存在".to_string());
                }
                self.backend.copy_path(&backup_path, &dest)?;
                let (digest, count, _) = verify_backup_tree(&dest, &backup_path, file.kind)?;
                if digest != file.tree_digest || count != file.entry_count {
                    return Err("恢复后校验与清单摘要不一致".to_string());
                }
                Ok(())
            })();
            let pending = result.is_ok();
            let item = RestoreItem {
                kind: "file".into(),
                target: file.source.clone(),
                ok: result.is_ok(),
                pending_reboot: pending,
                detail: match result {
                    Ok(()) => format!(
                        "已从备份复制并校验 {} 项（SHA/树摘要 {}…）；待重启验证系统可正常加载",
                        file.entry_count,
                        &file.tree_digest[..12.min(file.tree_digest.len())]
                    ),
                    Err(err) => format!("恢复失败：{err}"),
                },
            };
            self.add_restore_item(&mut manifest, item)?;
            done += 1;
            Self::report(
                progress,
                3,
                done,
                total,
                "还原文件",
                "Restore files",
                &file.source,
            );
        }

        // 2) Registry key trees (EPP context handlers).
        let trees = manifest.registry_trees.clone();
        for backup in trees.iter().rev() {
            let result = self.restore_registry_tree(backup);
            let item = RestoreItem {
                kind: "registry_tree".into(),
                target: backup.full_path(),
                ok: result.is_ok(),
                pending_reboot: false,
                detail: match result {
                    Ok(()) => "已按原键树快照重建并回读校验".into(),
                    Err(err) => format!("恢复失败：{err}"),
                },
            };
            self.add_restore_item(&mut manifest, item)?;
            done += 1;
            Self::report(
                progress,
                3,
                done,
                total,
                "还原注册表键树",
                "Restore registry trees",
                &backup.full_path(),
            );
        }

        // 3) Registry values (reverse order, exact type/data or absence).
        let values = manifest.registry_values.clone();
        for backup in values.iter().rev() {
            let result = (|| -> Result<(), String> {
                let root = backup
                    .reg_root()
                    .ok_or_else(|| format!("未知注册表根 {}", backup.root))?;
                self.restore_registry_value(&manifest, root, &backup.subkey, &backup.name)
            })();
            let item = RestoreItem {
                kind: "registry_value".into(),
                target: backup.full_path(),
                ok: result.is_ok(),
                pending_reboot: false,
                detail: match result {
                    Ok(()) => {
                        if backup.existed {
                            format!(
                                "已写回原类型 {} / 原数据并回读一致",
                                backup
                                    .original
                                    .as_ref()
                                    .map(SavedRegData::kind_label)
                                    .unwrap_or("未知")
                            )
                        } else {
                            "原值不存在，已删除本工具新增值并回读确认".to_string()
                        }
                    }
                    Err(err) => format!("恢复失败：{err}"),
                },
            };
            self.add_restore_item(&mut manifest, item)?;
            done += 1;
            Self::report(
                progress,
                3,
                done,
                total,
                "还原注册表值",
                "Restore registry values",
                &backup.full_path(),
            );
        }

        // 4) Services/drivers: start type + delayed flag, best-effort start.
        let services = manifest.services.clone();
        for backup in services.iter().rev() {
            if !backup.existed {
                continue;
            }
            let result = (|| -> Result<(bool, String), String> {
                let original_start = backup
                    .original_start
                    .ok_or_else(|| "缺少原启动类型".to_string())?;
                self.backend
                    .service_set_start(&backup.name, original_start)?;
                if original_start == StartMode::Auto {
                    self.backend
                        .service_set_delayed(&backup.name, backup.original_delayed)?;
                }
                let snapshot = self
                    .backend
                    .service_get(&backup.name)?
                    .ok_or_else(|| "恢复后服务查询不到".to_string())?;
                if snapshot.start != original_start
                    || (original_start == StartMode::Auto
                        && snapshot.delayed != backup.original_delayed)
                {
                    return Err("恢复后启动类型/延迟标记回读不一致".to_string());
                }
                let mut pending_note = String::new();
                if backup.original_running && !snapshot.running() {
                    match self.backend.service_start(&backup.name, 15_000) {
                        Ok(()) => match self.backend.service_get(&backup.name)? {
                            Some(after) if after.running() => {}
                            _ => {
                                pending_note =
                                    "；原为运行状态，但重启前未能重新启动，待重启验证".into()
                            }
                        },
                        Err(err) => {
                            pending_note = format!(
                                "；原为运行状态，启动暂被系统延迟/拒绝（{err}），待重启验证"
                            );
                        }
                    }
                }
                Ok((true, pending_note))
            })();
            let item = match result {
                Ok((_, note)) => RestoreItem {
                    kind: "service".into(),
                    target: backup.name.clone(),
                    ok: true,
                    pending_reboot: true,
                    detail: format!("已恢复原启动类型/延迟标记并回读一致{note}；待重启验证"),
                },
                Err(err) => RestoreItem {
                    kind: "service".into(),
                    target: backup.name.clone(),
                    ok: false,
                    pending_reboot: false,
                    detail: format!("恢复失败：{err}"),
                },
            };
            self.add_restore_item(&mut manifest, item)?;
            done += 1;
            Self::report(
                progress,
                3,
                done,
                total,
                "还原服务/驱动",
                "Restore services/drivers",
                &backup.name,
            );
        }

        // 5) Scheduled tasks original enabled state.
        let tasks = manifest.tasks.clone();
        for backup in tasks.iter().rev() {
            let result = (|| -> Result<(), String> {
                self.backend
                    .task_set_enabled(&backup.path, backup.original_enabled)?;
                let now = self
                    .backend
                    .list_tasks()?
                    .into_iter()
                    .find(|t| t.path.eq_ignore_ascii_case(&backup.path))
                    .ok_or_else(|| "恢复后任务查询不到".to_string())?;
                if now.enabled == backup.original_enabled {
                    Ok(())
                } else {
                    Err("恢复后任务启用状态回读不一致".to_string())
                }
            })();
            let item = RestoreItem {
                kind: "task".into(),
                target: backup.path.clone(),
                ok: result.is_ok(),
                pending_reboot: false,
                detail: match result {
                    Ok(()) => format!(
                        "已恢复为原状态（{}）并回读确认",
                        if backup.original_enabled {
                            "启用"
                        } else {
                            "停用"
                        }
                    ),
                    Err(err) => format!("恢复失败：{err}"),
                },
            };
            self.add_restore_item(&mut manifest, item)?;
            done += 1;
            Self::report(
                progress,
                3,
                done,
                total,
                "还原计划任务",
                "Restore tasks",
                &backup.path,
            );
        }

        let (ok_restore, failed_restore, pending_restore) = {
            let report_ref = manifest
                .restore
                .as_mut()
                .expect("restore report initialized");
            report_ref.finished_at = Some(self.backend.now_local());
            (
                report_ref.items.iter().filter(|i| i.ok).count(),
                report_ref.failures.len(),
                report_ref.pending_reboot.len(),
            )
        };
        let failed = failed_restore > 0;
        if failed {
            manifest.stage = RemovalStage::RestoreIncomplete;
        } else {
            manifest.stage = RemovalStage::Restored;
            manifest.restored_at = Some(self.backend.now_local());
        }
        manifest.updated_at = self.backend.now_local();
        self.save_manifest(&manifest)?;
        self.audit(&format!(
            "还原结束 session={} stage={:?} ok={} failed={} pending_reboot={}",
            manifest.session, manifest.stage, ok_restore, failed_restore, pending_restore
        ));
        Ok(manifest)
    }

    fn add_restore_item(&self, manifest: &mut Manifest, item: RestoreItem) -> Result<(), String> {
        let report = manifest.restore.get_or_insert_with(RestoreReport::default);
        if !item.ok {
            report
                .failures
                .push(format!("{}：{}", item.target, item.detail));
        }
        if item.pending_reboot {
            report.pending_reboot.push(item.target.clone());
        }
        report.items.push(item);
        manifest.updated_at = self.backend.now_local();
        self.save_manifest(manifest)
    }
}

/// Convert a manifest into an immutable view for the UI. Uses the current
/// backend boot time only for cosmetic reboot-needed hints.
pub fn summarize(
    manifest: &Manifest,
    backup_dir_display: String,
    _current_boot_time: u64,
) -> RemovalSummary {
    let ok_count = manifest
        .steps
        .iter()
        .filter(|s| matches!(s.status, StepStatus::Ok | StepStatus::VerifiedAfterReboot))
        .count();
    let skipped_count = manifest
        .steps
        .iter()
        .filter(|s| s.status == StepStatus::Skipped)
        .count();
    let failed_count = manifest
        .steps
        .iter()
        .filter(|s| s.status == StepStatus::Failed)
        .count();
    let pending_reboot_count = manifest
        .steps
        .iter()
        .filter(|s| s.status == StepStatus::PendingReboot)
        .count();
    let restore = manifest.restore.clone().unwrap_or_default();
    let final_reboot_recommended = manifest.stage == RemovalStage::Completed
        && (!manifest.files.is_empty() || manifest.services.iter().any(|s| s.existed));
    RemovalSummary {
        session: manifest.session.clone(),
        stage: manifest.stage,
        created_at: manifest.created_at.clone(),
        updated_at: manifest.updated_at.clone(),
        backup_dir: backup_dir_display,
        steps: manifest
            .steps
            .iter()
            .map(|s| StepView {
                title_zh: s.title_zh.clone(),
                title_en: s.title_en.clone(),
                status: s.status,
                detail: s.detail.clone(),
            })
            .collect(),
        ok_count,
        skipped_count,
        failed_count,
        pending_reboot_count,
        can_retry_stage1: matches!(
            manifest.stage,
            RemovalStage::Stage1InProgress | RemovalStage::Stage1Blocked
        ),
        can_run_stage2: matches!(
            manifest.stage,
            RemovalStage::AwaitingReboot
                | RemovalStage::Stage1Complete
                | RemovalStage::Stage2InProgress
                | RemovalStage::Stage2Blocked
        ),
        can_restore: manifest.stage != RemovalStage::Restored,
        restore_pending_reboot: restore.pending_reboot,
        restore_failures: restore.failures,
        restore_items: restore.items,
        final_reboot_recommended,
    }
}
