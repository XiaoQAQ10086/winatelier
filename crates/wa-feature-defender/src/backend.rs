//! Injectable backend boundary for the high-risk Defender removal engine.
//!
//! Production uses [`WinBackend`] (wa-win wrappers only). Tests substitute a
//! backend whose files live in a temp directory, whose registry is a HKCU test
//! tree, and whose services/tasks are simulated; no test ever touches real
//! Defender services, drivers, tasks or files.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use wa_win::reg::{RegData, RegKey, RegRoot, RegView};

use crate::model::{RunState, StartMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    File,
    Directory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSnapshot {
    pub start: StartMode,
    pub state: RunState,
    pub delayed: bool,
}

impl ServiceSnapshot {
    pub fn running(&self) -> bool {
        self.state.is_running()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskSnapshot {
    pub path: String,
    pub enabled: bool,
}

pub trait RemovalBackend {
    fn now_local(&self) -> String;
    fn now_epoch(&self) -> u64;
    fn boot_time_epoch(&self) -> u64;
    fn is_elevated(&self) -> bool;

    fn reg_read(&self, root: RegRoot, subkey: &str, name: &str) -> Result<Option<RegData>, String>;
    fn reg_key_exists(&self, root: RegRoot, subkey: &str) -> Result<bool, String>;
    fn reg_enum_values(
        &self,
        root: RegRoot,
        subkey: &str,
    ) -> Result<Vec<(String, RegData)>, String>;
    fn reg_enum_subkeys(&self, root: RegRoot, subkey: &str) -> Result<Vec<String>, String>;
    fn reg_export_key(&self, root: RegRoot, subkey: &str, destination: &Path)
    -> Result<(), String>;
    fn reg_create_key(&self, root: RegRoot, subkey: &str) -> Result<(), String>;
    fn reg_set(
        &self,
        root: RegRoot,
        subkey: &str,
        name: &str,
        data: &RegData,
    ) -> Result<(), String>;
    fn reg_delete_value(&self, root: RegRoot, subkey: &str, name: &str) -> Result<(), String>;
    fn reg_delete_key_tree(&self, root: RegRoot, subkey: &str) -> Result<(), String>;

    fn service_get(&self, name: &str) -> Result<Option<ServiceSnapshot>, String>;
    fn service_set_start(&self, name: &str, start: StartMode) -> Result<(), String>;
    fn service_set_delayed(&self, name: &str, delayed: bool) -> Result<(), String>;
    fn service_stop(&self, name: &str, timeout_ms: u32) -> Result<(), String>;
    fn service_start(&self, name: &str, timeout_ms: u32) -> Result<(), String>;

    fn list_tasks(&self) -> Result<Vec<TaskSnapshot>, String>;
    fn task_set_enabled(&self, path: &str, enabled: bool) -> Result<(), String>;

    fn path_exists(&self, path: &Path) -> bool;
    fn path_kind(&self, path: &Path) -> Option<PathKind>;
    fn copy_path(&self, source: &Path, destination: &Path) -> Result<(), String>;
    fn remove_path(&self, path: &Path) -> Result<(), String>;
    fn engine_running(&self) -> Result<bool, String>;
    fn write_probe(&self, dir: &Path) -> Result<(), String>;

    fn service_names(&self) -> Vec<String>;
    fn file_targets(&self) -> Vec<PathBuf>;
}

impl WinBackend {
    fn mapped_open(&self, root: RegRoot, subkey: &str) -> Result<RegKey, String> {
        RegKey::open_read(root, subkey, VIEW)
            .map_err(|e| win_err(&format!("打开注册表 {} 失败", root.name()), e))
    }
}

const VIEW: RegView = RegView::View64;

/// Production backend: all OS access goes through `wa-win`.
pub struct WinBackend;

impl WinBackend {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WinBackend {
    fn default() -> Self {
        Self::new()
    }
}

fn win_err(context: &str, err: impl std::fmt::Display) -> String {
    format!("{context}：{err}")
}

impl RemovalBackend for WinBackend {
    fn now_local(&self) -> String {
        wa_win::local_time_string()
    }

    fn now_epoch(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn boot_time_epoch(&self) -> u64 {
        wa_win::defender::boot_time_epoch()
    }

    fn is_elevated(&self) -> bool {
        wa_win::proc_exec::current_process_elevated()
    }

    fn reg_read(&self, root: RegRoot, subkey: &str, name: &str) -> Result<Option<RegData>, String> {
        wa_win::reg::try_read_value(root, subkey, name, VIEW)
            .map_err(|e| win_err(&format!("读取注册表 {} 失败", root.name()), e))
    }

    fn reg_key_exists(&self, root: RegRoot, subkey: &str) -> Result<bool, String> {
        match RegKey::open_read(root, subkey, VIEW) {
            Ok(_) => Ok(true),
            Err(err) if err.0 == 2 => Ok(false),
            Err(err) => Err(win_err("查询注册表键失败", err)),
        }
    }

    fn reg_export_key(
        &self,
        root: RegRoot,
        subkey: &str,
        destination: &Path,
    ) -> Result<(), String> {
        wa_win::reg::export_key_file(root, subkey, VIEW, destination)
            .map_err(|e| win_err("导出注册表键失败", e))
    }

    fn reg_enum_values(
        &self,
        root: RegRoot,
        subkey: &str,
    ) -> Result<Vec<(String, RegData)>, String> {
        let key = self.mapped_open(root, subkey)?;
        key.enum_values()
            .map(|values| values.into_iter().map(|v| (v.name, v.data)).collect())
            .map_err(|e| win_err("枚举注册表值失败", e))
    }

    fn reg_enum_subkeys(&self, root: RegRoot, subkey: &str) -> Result<Vec<String>, String> {
        let key = self.mapped_open(root, subkey)?;
        key.enum_subkeys()
            .map_err(|e| win_err("枚举注册表子键失败", e))
    }

    fn reg_create_key(&self, root: RegRoot, subkey: &str) -> Result<(), String> {
        let _ = RegKey::create(root, subkey, VIEW).map_err(|e| win_err("创建注册表键失败", e))?;
        Ok(())
    }

    fn reg_set(
        &self,
        root: RegRoot,
        subkey: &str,
        name: &str,
        data: &RegData,
    ) -> Result<(), String> {
        let key =
            RegKey::create(root, subkey, VIEW).map_err(|e| win_err("打开/创建注册表键失败", e))?;
        key.set_value(name, data)
            .map_err(|e| win_err("写入注册表值失败", e))
    }

    fn reg_delete_value(&self, root: RegRoot, subkey: &str, name: &str) -> Result<(), String> {
        wa_win::reg::delete_value(root, subkey, name, VIEW)
            .map_err(|e| win_err("删除注册表值失败", e))
    }

    fn reg_delete_key_tree(&self, root: RegRoot, subkey: &str) -> Result<(), String> {
        wa_win::reg::delete_key_tree(root, subkey, VIEW)
            .map_err(|e| win_err("删除注册表键树失败", e))
    }

    fn service_get(&self, name: &str) -> Result<Option<ServiceSnapshot>, String> {
        match wa_win::svc::query_service(name) {
            Ok(info) => Ok(Some(ServiceSnapshot {
                start: StartMode::from_win(info.start_type),
                state: RunState::from_win(info.state),
                delayed: info.delayed_auto_start,
            })),
            Err(err) if err.0 == 1060 => Ok(None),
            Err(err) => Err(win_err(&format!("查询服务 {name} 失败"), err)),
        }
    }

    fn service_set_start(&self, name: &str, start: StartMode) -> Result<(), String> {
        wa_win::svc::set_start_type(name, start.to_win())
            .map_err(|e| win_err(&format!("修改服务 {name} 启动类型被拒绝"), e))
    }

    fn service_set_delayed(&self, name: &str, delayed: bool) -> Result<(), String> {
        wa_win::svc::set_delayed_auto_start(name, delayed)
            .map_err(|e| win_err(&format!("修改服务 {name} 延迟启动被拒绝"), e))
    }

    fn service_stop(&self, name: &str, timeout_ms: u32) -> Result<(), String> {
        wa_win::svc::stop_service(name, timeout_ms)
            .map_err(|e| win_err(&format!("停止服务 {name} 被拒绝"), e))
    }

    fn service_start(&self, name: &str, timeout_ms: u32) -> Result<(), String> {
        wa_win::svc::start_service(name, timeout_ms)
            .map_err(|e| win_err(&format!("启动服务 {name} 被拒绝"), e))
    }

    fn list_tasks(&self) -> Result<Vec<TaskSnapshot>, String> {
        wa_win::tasks::enumerate_tasks()
            .map(|tasks| {
                tasks
                    .into_iter()
                    .map(|t| TaskSnapshot {
                        path: t.path,
                        enabled: t.enabled,
                    })
                    .collect()
            })
            .map_err(|e| win_err("枚举计划任务失败", e))
    }

    fn task_set_enabled(&self, path: &str, enabled: bool) -> Result<(), String> {
        wa_win::tasks::set_task_enabled(path, enabled)
            .map_err(|e| win_err(&format!("修改计划任务 {path} 被拒绝"), e))
    }

    fn path_exists(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn path_kind(&self, path: &Path) -> Option<PathKind> {
        let meta = fs::symlink_metadata(path).ok()?;
        if meta.file_type().is_symlink() {
            None
        } else if meta.is_dir() {
            Some(PathKind::Directory)
        } else if meta.is_file() {
            Some(PathKind::File)
        } else {
            None
        }
    }

    fn copy_path(&self, source: &Path, destination: &Path) -> Result<(), String> {
        copy_tree_checked(source, destination)
    }

    fn remove_path(&self, path: &Path) -> Result<(), String> {
        wa_win::fs::delete_permanent(path)
            .map_err(|e| win_err(&format!("移除 {} 失败", path.display()), e))
    }

    fn engine_running(&self) -> Result<bool, String> {
        Ok(wa_win::snapshot_processes()
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case("MsMpEng.exe")))
    }

    fn write_probe(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|e| win_err("创建备份根目录失败", e))?;
        let probe = dir.join(format!(
            ".write-probe-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let mut file = fs::File::create(&probe).map_err(|e| win_err("创建备份写入探针失败", e))?;
        file.write_all(b"WinAtelier backup probe")
            .map_err(|e| win_err("写入备份探针失败", e))?;
        drop(file);
        let read = fs::read(&probe).map_err(|e| win_err("回读备份探针失败", e))?;
        let ok = read == b"WinAtelier backup probe";
        let _ = fs::remove_file(&probe);
        if ok {
            Ok(())
        } else {
            Err("备份探针回读内容不一致".to_string())
        }
    }

    fn service_names(&self) -> Vec<String> {
        // Core Defender AV services, drivers and filter driver. Windows
        // Security UI/tray (SecurityHealthService, wscsvc), System Guard
        // attestation (Sgrm*), EDR (Sense), UAC, VBS and Windows Update are
        // intentionally absent.
        let mut svcs: Vec<String> = [
            "WinDefend",
            "WdNisSvc",
            "WdFilter",
            "WdBoot",
            "WdNisDrv",
            "MsSecFlt",
            "webthreatdefsvc",
            "webthreatdefusersvc",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        // Enumerate dynamic per-user instances (`webthreatdefusersvc_<LUID>`) matching upstream.
        if let Ok(key) = wa_win::reg::RegKey::open_read(
            RegRoot::LocalMachine,
            r"SYSTEM\CurrentControlSet\Services",
            RegView::View64,
        ) && let Ok(names) = key.enum_subkeys()
        {
            for name in names {
                let lower = name.to_ascii_lowercase();
                if lower.starts_with("webthreatdefusersvc_")
                    && !svcs.iter().any(|s| s.eq_ignore_ascii_case(&name))
                {
                    svcs.push(name);
                }
            }
        }
        svcs
    }

    fn file_targets(&self) -> Vec<PathBuf> {
        let env_path = |key: &str, fallback: &str| {
            std::env::var_os(key)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(fallback))
        };
        let pf = env_path("ProgramFiles", r"C:\Program Files");
        let pf86 = env_path("ProgramFiles(x86)", r"C:\Program Files (x86)");
        let data = env_path("ProgramData", r"C:\ProgramData");
        let root = env_path("SystemRoot", r"C:\Windows");
        let mut targets = vec![
            pf.join("Windows Defender"),
            pf86.join("Windows Defender"),
            data.join(r"Microsoft\Windows Defender\Platform"),
            data.join(r"Microsoft\Windows Defender\Definition Updates"),
            root.join(r"System32\drivers\WdFilter.sys"),
            root.join(r"System32\drivers\WdBoot.sys"),
            root.join(r"System32\drivers\WdNisDrv.sys"),
            root.join(r"System32\drivers\MsSecFlt.sys"),
        ];
        // Keep the first occurrence if ProgramFiles(x86) aliases ProgramFiles.
        let mut unique = Vec::new();
        for path in targets.drain(..) {
            if !unique.iter().any(|p: &PathBuf| p == &path) {
                unique.push(path);
            }
        }
        unique
    }
}

/// Copy a file or directory tree, refusing reparse points/symlinks instead of
/// following them outside the intended target.
// The project only builds for Windows; clearing FILE_ATTRIBUTE_READONLY here
// is required so restore can overwrite a backed-up read-only system file.
#[allow(clippy::permissions_set_readonly_false)]
pub fn copy_tree_checked(source: &Path, destination: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(source)
        .map_err(|e| format!("读取 {} 元数据失败：{e}", source.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!(
            "{} 是重解析点/符号链接，拒绝跟随复制",
            source.display()
        ));
    }
    if meta.is_file() {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建备份目录 {} 失败：{e}", parent.display()))?;
        }
        if let Ok(existing) = fs::metadata(destination) {
            let mut permissions = existing.permissions();
            if permissions.readonly() {
                permissions.set_readonly(false);
                let _ = fs::set_permissions(destination, permissions);
            }
        }
        fs::copy(source, destination).map_err(|e| {
            format!(
                "复制文件 {} → {} 失败：{e}",
                source.display(),
                destination.display()
            )
        })?;
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(destination)
            .map_err(|e| format!("创建备份目录 {} 失败：{e}", destination.display()))?;
        let mut entries: Vec<_> = fs::read_dir(source)
            .map_err(|e| format!("读取目录 {} 失败：{e}", source.display()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("枚举目录 {} 失败：{e}", source.display()))?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            copy_tree_checked(&entry.path(), &destination.join(entry.file_name()))?;
        }
        return Ok(());
    }
    Err(format!("{} 不是普通文件或目录", source.display()))
}
