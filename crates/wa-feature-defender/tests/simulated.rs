//! Destructive workflows are exercised ONLY through a simulated backend:
//! real temp files, a real HKCU test key tree (remapped from every hive), and
//! in-memory services/tasks. No real Defender service, driver, task, HKLM key
//! or system directory is touched by these tests.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use wa_feature_defender::backend::{
    PathKind, RemovalBackend, ServiceSnapshot, TaskSnapshot, copy_tree_checked,
};
use wa_feature_defender::model::{RemovalStage, RunState, StartMode, StepStatus};
use wa_feature_defender::removal::{RemovalEngine, latest_manifest, verify_backup_tree};
use wa_win::reg::{RegData, RegKey, RegRoot, RegView};

const VIEW: RegView = RegView::View64;

#[derive(Default)]
struct Faults {
    fail_reg_set_name: Option<String>,
    fail_forward_copy_contains: Option<String>,
    corrupt_forward_copy_contains: Option<String>,
    fail_backward_copy_contains: Option<String>,
    fail_remove_contains: Option<String>,
    fail_service_start_name: Option<String>,
}

struct TestBackend {
    root: PathBuf,
    reg_scope: String,
    files: Vec<PathBuf>,
    services: RefCell<HashMap<String, ServiceSnapshot>>,
    tasks: RefCell<Vec<TaskSnapshot>>,
    engine_running: Cell<bool>,
    elevated: Cell<bool>,
    boot_time: Cell<u64>,
    now_epoch: Cell<u64>,
    faults: RefCell<Faults>,
    manifest_probe: RefCell<Option<PathBuf>>,
    manifest_present_at_delete: Cell<bool>,
    delete_calls: Cell<usize>,
    start_calls: Cell<usize>,
}

impl TestBackend {
    fn new(tag: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "wa-defender-sim-{tag}-{}-{stamp}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let reg_scope = format!(
            r"Software\WinAtelierTest\Defender-{tag}-{}-{stamp}",
            std::process::id()
        );
        let _ = wa_win::reg::delete_key_tree(RegRoot::CurrentUser, &reg_scope, VIEW);
        let root_clone = root.clone();
        let sandbox = root.join("sandbox");
        let engine_dir = sandbox.join("EngineDir");
        fs::create_dir_all(engine_dir.join("en-US")).unwrap();
        fs::write(engine_dir.join("MsMpEng.exe"), b"FAKE-ENGINE-ORIGINAL").unwrap();
        fs::write(engine_dir.join("en-US").join("MpAsDesc.dll"), b"FAKE-DESC").unwrap();
        let driver = sandbox.join("driver.sys");
        fs::write(&driver, b"FAKE-DRIVER-ORIGINAL").unwrap();
        let definitions = sandbox.join("Definitions");
        fs::create_dir_all(definitions.join("Backup")).unwrap();
        fs::write(definitions.join("mpasbase.vdm"), b"FAKE-DEFINITIONS").unwrap();
        fs::write(definitions.join("Backup").join("old.vdm"), b"FAKE-OLD").unwrap();
        let missing = sandbox.join("already_absent.sys");
        let files = vec![engine_dir, driver, definitions, missing];

        // Seed real HKCU values under the remapped scope. The policy subkeys
        // mirror the production target paths, including a non-target sibling
        // to prove we do not wipe unrelated data.
        let key = RegKey::create(
            RegRoot::CurrentUser,
            &format!(r"{reg_scope}\SOFTWARE\Policies\Microsoft\Windows Defender"),
            VIEW,
        )
        .unwrap();
        key.set_u32("DisableAntiSpyware", 0).unwrap();
        key.set_string("ExistingSibling", "keep-me").unwrap();
        let rtp = RegKey::create(
            RegRoot::CurrentUser,
            &format!(
                r"{reg_scope}\SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection"
            ),
            VIEW,
        )
        .unwrap();
        rtp.set_u32("DisableRealtimeMonitoring", 0).unwrap();
        let system = RegKey::create(
            RegRoot::CurrentUser,
            &format!(r"{reg_scope}\SOFTWARE\Policies\Microsoft\Windows\System"),
            VIEW,
        )
        .unwrap();
        system.set_u32("EnableSmartScreen", 1).unwrap();
        let run = RegKey::create(
            RegRoot::CurrentUser,
            &format!(r"{reg_scope}\Software\Microsoft\Windows\CurrentVersion\Run"),
            VIEW,
        )
        .unwrap();
        run.set_string("Windows Defender", r"C:\Fake\MpCmdRun.exe -Restart")
            .unwrap();
        run.set_string(
            "SecurityHealth",
            r"%windir%\system32\SecurityHealthSystray.exe",
        )
        .unwrap();
        let epp = RegKey::create(
            RegRoot::CurrentUser,
            &format!(r"{reg_scope}\*\shellex\ContextMenuHandlers\EPP"),
            VIEW,
        )
        .unwrap();
        epp.set_value("", &RegData::String("{fake-epp-guid}".into()))
            .unwrap();
        let epp_extra = RegKey::create(
            RegRoot::CurrentUser,
            &format!(r"{reg_scope}\*\shellex\ContextMenuHandlers\EPP\Extra"),
            VIEW,
        )
        .unwrap();
        epp_extra.set_u32("Marker", 7).unwrap();

        let mut services = HashMap::new();
        services.insert(
            "WinDefend".to_string(),
            ServiceSnapshot {
                start: StartMode::Auto,
                state: RunState::Running,
                delayed: false,
            },
        );
        services.insert(
            "WdFilter".to_string(),
            ServiceSnapshot {
                start: StartMode::Boot,
                state: RunState::Running,
                delayed: false,
            },
        );
        services.insert(
            "WdNisSvc".to_string(),
            ServiceSnapshot {
                start: StartMode::Demand,
                state: RunState::Stopped,
                delayed: false,
            },
        );
        let tasks = vec![
            TaskSnapshot {
                path: r"\Microsoft\Windows\Windows Defender\Windows Defender Scheduled Scan".into(),
                enabled: true,
            },
            TaskSnapshot {
                path: r"\Microsoft\Windows\Windows Defender\Windows Defender Cleanup".into(),
                enabled: false,
            },
            TaskSnapshot {
                path: r"\Microsoft\Windows\Other\Unrelated Task".into(),
                enabled: true,
            },
        ];
        Self {
            root: root_clone,
            reg_scope,
            files,
            services: RefCell::new(services),
            tasks: RefCell::new(tasks),
            engine_running: Cell::new(true),
            elevated: Cell::new(true),
            boot_time: Cell::new(1_000),
            now_epoch: Cell::new(1_800_000_000),
            faults: RefCell::new(Faults::default()),
            manifest_probe: RefCell::new(None),
            manifest_present_at_delete: Cell::new(false),
            delete_calls: Cell::new(0),
            start_calls: Cell::new(0),
        }
    }

    fn data_dir(&self) -> PathBuf {
        self.root.join("data")
    }

    fn sandbox(&self) -> PathBuf {
        self.root.join("sandbox")
    }

    fn map(&self, subkey: &str) -> String {
        format!(r"{}\{}", self.reg_scope, subkey.trim_matches('\\'))
    }

    fn set_manifest_probe(&self, path: PathBuf) {
        *self.manifest_probe.borrow_mut() = Some(path);
    }

    fn reg_value(&self, subkey: &str, name: &str) -> Option<RegData> {
        wa_win::reg::try_read_value(RegRoot::CurrentUser, &self.map(subkey), name, VIEW).unwrap()
    }

    fn task_enabled(&self, path: &str) -> bool {
        self.tasks
            .borrow()
            .iter()
            .find(|t| t.path.eq_ignore_ascii_case(path))
            .map(|t| t.enabled)
            .unwrap_or(false)
    }
}

impl Drop for TestBackend {
    fn drop(&mut self) {
        let _ = wa_win::reg::delete_key_tree(RegRoot::CurrentUser, &self.reg_scope, VIEW);
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn corrupt_first(destination: &Path) {
    let meta = fs::symlink_metadata(destination).unwrap();
    if meta.is_file() {
        fs::write(destination, b"CORRUPTED-BACKUP").unwrap();
    } else if let Some(entry) = walk_files(destination).into_iter().next() {
        fs::write(entry, b"CORRUPTED-BACKUP").unwrap();
    }
}

fn walk_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(walk_files(&path));
            } else {
                out.push(path);
            }
        }
    }
    out
}

impl RemovalBackend for TestBackend {
    fn now_local(&self) -> String {
        "2026-12-21 01:02:03".to_string()
    }

    fn now_epoch(&self) -> u64 {
        self.now_epoch.get()
    }

    fn boot_time_epoch(&self) -> u64 {
        self.boot_time.get()
    }

    fn is_elevated(&self) -> bool {
        self.elevated.get()
    }

    fn reg_read(
        &self,
        _root: RegRoot,
        subkey: &str,
        name: &str,
    ) -> Result<Option<RegData>, String> {
        wa_win::reg::try_read_value(RegRoot::CurrentUser, &self.map(subkey), name, VIEW)
            .map_err(|e| format!("test reg read: {e}"))
    }

    fn reg_key_exists(&self, _root: RegRoot, subkey: &str) -> Result<bool, String> {
        match RegKey::open_read(RegRoot::CurrentUser, &self.map(subkey), VIEW) {
            Ok(_) => Ok(true),
            Err(e) if e.0 == 2 => Ok(false),
            Err(e) => Err(format!("test key exists: {e}")),
        }
    }

    fn reg_enum_values(
        &self,
        _root: RegRoot,
        subkey: &str,
    ) -> Result<Vec<(String, RegData)>, String> {
        let key = RegKey::open_read(RegRoot::CurrentUser, &self.map(subkey), VIEW)
            .map_err(|e| format!("test enum values: {e}"))?;
        key.enum_values()
            .map(|values| values.into_iter().map(|v| (v.name, v.data)).collect())
            .map_err(|e| format!("test enum values: {e}"))
    }

    fn reg_enum_subkeys(&self, _root: RegRoot, subkey: &str) -> Result<Vec<String>, String> {
        let key = RegKey::open_read(RegRoot::CurrentUser, &self.map(subkey), VIEW)
            .map_err(|e| format!("test enum subkeys: {e}"))?;
        key.enum_subkeys()
            .map_err(|e| format!("test enum subkeys: {e}"))
    }

    fn reg_export_key(
        &self,
        _root: RegRoot,
        subkey: &str,
        destination: &Path,
    ) -> Result<(), String> {
        wa_win::reg::export_key_file(RegRoot::CurrentUser, &self.map(subkey), VIEW, destination)
            .map_err(|e| format!("test export: {e}"))
    }

    fn reg_create_key(&self, _root: RegRoot, subkey: &str) -> Result<(), String> {
        let _ = RegKey::create(RegRoot::CurrentUser, &self.map(subkey), VIEW)
            .map_err(|e| format!("test reg create key: {e}"))?;
        Ok(())
    }

    fn reg_set(
        &self,
        _root: RegRoot,
        subkey: &str,
        name: &str,
        data: &RegData,
    ) -> Result<(), String> {
        if self.faults.borrow().fail_reg_set_name.as_deref() == Some(name) {
            return Err("拒绝访问（模拟篡改防护/策略拒绝）".to_string());
        }
        let key = RegKey::create(RegRoot::CurrentUser, &self.map(subkey), VIEW)
            .map_err(|e| format!("test reg create: {e}"))?;
        key.set_value(name, data)
            .map_err(|e| format!("test reg set: {e}"))
    }

    fn reg_delete_value(&self, _root: RegRoot, subkey: &str, name: &str) -> Result<(), String> {
        wa_win::reg::delete_value(RegRoot::CurrentUser, &self.map(subkey), name, VIEW)
            .map_err(|e| format!("test reg delete value: {e}"))
    }

    fn reg_delete_key_tree(&self, _root: RegRoot, subkey: &str) -> Result<(), String> {
        wa_win::reg::delete_key_tree(RegRoot::CurrentUser, &self.map(subkey), VIEW)
            .map_err(|e| format!("test reg delete tree: {e}"))
    }

    fn service_get(&self, name: &str) -> Result<Option<ServiceSnapshot>, String> {
        Ok(self.services.borrow().get(name).cloned())
    }

    fn service_set_start(&self, name: &str, start: StartMode) -> Result<(), String> {
        let mut services = self.services.borrow_mut();
        let Some(service) = services.get_mut(name) else {
            return Err("service missing".into());
        };
        service.start = start;
        Ok(())
    }

    fn service_set_delayed(&self, name: &str, delayed: bool) -> Result<(), String> {
        self.services
            .borrow_mut()
            .get_mut(name)
            .ok_or_else(|| "service missing".to_string())?
            .delayed = delayed;
        Ok(())
    }

    fn service_stop(&self, name: &str, _timeout_ms: u32) -> Result<(), String> {
        let mut services = self.services.borrow_mut();
        let Some(service) = services.get_mut(name) else {
            return Err("service missing".into());
        };
        if name == "WinDefend"
            && self.faults.borrow().fail_service_start_name.as_deref() == Some(name)
        {
            return Err("拒绝访问（模拟篡改防护阻止停止）".into());
        }
        service.state = RunState::Stopped;
        Ok(())
    }

    fn service_start(&self, name: &str, _timeout_ms: u32) -> Result<(), String> {
        self.start_calls.set(self.start_calls.get() + 1);
        if self.faults.borrow().fail_service_start_name.as_deref() == Some(name) {
            return Err("启动被模拟拒绝".into());
        }
        let mut services = self.services.borrow_mut();
        let Some(service) = services.get_mut(name) else {
            return Err("service missing".into());
        };
        if service.start == StartMode::Disabled {
            return Err("service disabled".into());
        }
        service.state = RunState::Running;
        Ok(())
    }

    fn list_tasks(&self) -> Result<Vec<TaskSnapshot>, String> {
        Ok(self.tasks.borrow().clone())
    }

    fn task_set_enabled(&self, path: &str, enabled: bool) -> Result<(), String> {
        let mut tasks = self.tasks.borrow_mut();
        let Some(task) = tasks.iter_mut().find(|t| t.path.eq_ignore_ascii_case(path)) else {
            return Err("task missing".into());
        };
        task.enabled = enabled;
        Ok(())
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
        let source_text = source.to_string_lossy().to_lowercase();
        let destination_text = destination.to_string_lossy().to_lowercase();
        let forward = destination_text.contains("defender-backups");
        let faults = self.faults.borrow();
        if forward {
            if let Some(token) = &faults.fail_forward_copy_contains
                && source_text.contains(&token.to_lowercase())
            {
                return Err("磁盘已满/拒绝复制（模拟）".into());
            }
        } else if let Some(token) = &faults.fail_backward_copy_contains
            && source_text.contains(&token.to_lowercase())
        {
            return Err("恢复复制被模拟拒绝".into());
        }
        let corrupt = forward
            && faults
                .corrupt_forward_copy_contains
                .as_ref()
                .is_some_and(|token| source_text.contains(&token.to_lowercase()));
        drop(faults);
        copy_tree_checked(source, destination)?;
        if corrupt {
            corrupt_first(destination);
        }
        Ok(())
    }

    fn remove_path(&self, path: &Path) -> Result<(), String> {
        self.delete_calls.set(self.delete_calls.get() + 1);
        if let Some(probe) = self.manifest_probe.borrow().as_ref()
            && probe.is_file()
        {
            self.manifest_present_at_delete.set(true);
        }
        if let Some(token) = &self.faults.borrow().fail_remove_contains
            && path.to_string_lossy().contains(token)
        {
            return Err("删除被拒绝（模拟文件占用/ACL）".into());
        }
        wa_win::fs::delete_permanent(path).map_err(|e| format!("test remove: {e}"))
    }

    fn engine_running(&self) -> Result<bool, String> {
        Ok(self.engine_running.get())
    }

    fn write_probe(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|e| format!("probe mkdir: {e}"))?;
        let probe = dir.join(".probe");
        fs::write(&probe, b"probe").map_err(|e| format!("probe write: {e}"))?;
        let ok = fs::read(&probe).map(|b| b == b"probe").unwrap_or(false);
        let _ = fs::remove_file(&probe);
        if ok {
            Ok(())
        } else {
            Err("probe readback mismatch".into())
        }
    }

    fn service_names(&self) -> Vec<String> {
        vec!["WinDefend".into(), "WdFilter".into(), "WdNisSvc".into()]
    }

    fn file_targets(&self) -> Vec<PathBuf> {
        self.files.clone()
    }
}

fn run_stage1(backend: &TestBackend) -> wa_feature_defender::model::Manifest {
    let data = backend.data_dir();
    let engine = RemovalEngine::new(backend, &data);
    let progress = |_p: wa_feature_defender::model::RemovalProgress| {};
    engine.execute_stage1(&progress).expect("stage1")
}

fn run_stage2_after_reboot(backend: &TestBackend) -> wa_feature_defender::model::Manifest {
    backend.boot_time.set(2_000);
    backend.engine_running.set(false);
    let data = backend.data_dir();
    let engine = RemovalEngine::new(backend, &data);
    let progress = |_p: wa_feature_defender::model::RemovalProgress| {};
    engine.execute_stage2(&progress).expect("stage2")
}

fn restore(backend: &TestBackend) -> wa_feature_defender::model::Manifest {
    let data = backend.data_dir();
    let engine = RemovalEngine::new(backend, &data);
    let progress = |_p: wa_feature_defender::model::RemovalProgress| {};
    engine.restore(&progress).expect("restore")
}

#[test]
fn staged_backup_manifest_and_exact_restore_roundtrip_in_fixture_environment() {
    let b = TestBackend::new("roundtrip");
    let engine_dir = b.sandbox().join("EngineDir");
    let driver = b.sandbox().join("driver.sys");
    let definitions = b.sandbox().join("Definitions");

    let m1 = run_stage1(&b);
    assert_eq!(m1.stage, RemovalStage::AwaitingReboot, "{:?}", m1.steps);
    assert!(
        m1.steps.iter().all(|s| s.status != StepStatus::Failed),
        "{:?}",
        m1.steps
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender",
            "DisableAntiSpyware"
        ),
        Some(RegData::Dword(1))
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection",
            "DisableRealtimeMonitoring"
        ),
        Some(RegData::Dword(1))
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows\System",
            "EnableSmartScreen"
        ),
        Some(RegData::Dword(0))
    );
    assert!(
        b.reg_value(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "Windows Defender"
        )
        .is_none()
    );
    assert_eq!(
        b.reg_value(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "SecurityHealth"
        ),
        Some(RegData::String(
            r"%windir%\system32\SecurityHealthSystray.exe".into()
        )),
        "Security Center tray must not be removed"
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender",
            "ExistingSibling"
        ),
        Some(RegData::String("keep-me".into()))
    );
    assert!(
        b.reg_value(r"*\shellex\ContextMenuHandlers\EPP", "")
            .is_none()
    );
    assert!(
        !b.task_enabled(r"\Microsoft\Windows\Windows Defender\Windows Defender Scheduled Scan")
    );
    assert!(
        b.task_enabled(r"\Microsoft\Windows\Other\Unrelated Task"),
        "unrelated task untouched"
    );
    assert_eq!(b.services.borrow()["WinDefend"].start, StartMode::Disabled);
    assert!(!b.services.borrow()["WinDefend"].running());
    assert_eq!(b.services.borrow()["WdFilter"].start, StartMode::Disabled);
    assert_eq!(b.services.borrow()["WdNisSvc"].start, StartMode::Disabled);
    assert!(
        engine_dir.exists() && driver.exists(),
        "stage1 must not delete engine files"
    );
    assert_eq!(b.delete_calls.get(), 0);

    let session = b.data_dir().join("defender-backups").join(&m1.session);
    assert!(session.join("Manifest.json").is_file());
    assert!(session.join("Files").is_dir());
    assert!(session.join("Registry").join("Keys").is_dir());
    assert!(session.join("Registry").join("Values").is_dir());
    let manifest_text = fs::read_to_string(session.join("Manifest.json")).unwrap();
    assert!(manifest_text.contains("\"stage\": \"awaiting_reboot\""));
    let mut backed_keys = 0;
    let mut backed_values = 0;
    for entry in fs::read_dir(session.join("Registry").join("Keys")).unwrap() {
        let raw = fs::read(entry.unwrap().path()).unwrap();
        assert_eq!(
            &raw[..2],
            &[0xFF, 0xFE],
            "key export .reg must be UTF-16LE BOM"
        );
        backed_keys += 1;
    }
    for entry in fs::read_dir(session.join("Registry").join("Values")).unwrap() {
        let raw = fs::read(entry.unwrap().path()).unwrap();
        assert_eq!(
            &raw[..2],
            &[0xFF, 0xFE],
            "value snapshot .reg must be UTF-16LE BOM"
        );
        backed_values += 1;
    }
    assert!(backed_keys > 0 && backed_values > 0);
    let win_defend = m1.services.iter().find(|s| s.name == "WinDefend").unwrap();
    assert_eq!(win_defend.original_start, Some(StartMode::Auto));
    assert!(win_defend.original_running);
    let scan_task = m1
        .tasks
        .iter()
        .find(|t| t.path.ends_with("Scheduled Scan"))
        .unwrap();
    assert!(scan_task.original_enabled);

    // Stage 2 before reboot is refused without touching files or manifests.
    let before = fs::read(session.join("Manifest.json")).unwrap();
    let err = RemovalEngine::new(&b, &b.data_dir())
        .execute_stage2(&|_p| {})
        .expect_err("must require reboot");
    assert!(err.contains("重启"), "{err}");
    assert_eq!(fs::read(session.join("Manifest.json")).unwrap(), before);
    assert!(engine_dir.exists() && driver.exists());

    // After simulated reboot + engine stopped, files are backed up, verified,
    // manifest persisted (probe confirms it exists at delete time), then removed.
    b.set_manifest_probe(session.join("Manifest.json"));
    let m2 = run_stage2_after_reboot(&b);
    assert_eq!(m2.stage, RemovalStage::Completed, "{:?}", m2.steps);
    assert!(
        b.manifest_present_at_delete.get(),
        "manifest must exist before delete"
    );
    assert!(!engine_dir.exists() && !driver.exists() && !definitions.exists());
    assert_eq!(
        m2.files.len(),
        3,
        "three existing paths backed up; missing path skipped"
    );
    assert!(m2.files.iter().all(|f| f.verified));
    for f in &m2.files {
        let backup = session.join(&f.backup_rel);
        assert!(backup.exists());
        let (digest, count, _) = verify_backup_tree(&backup, &backup, f.kind).unwrap();
        assert_eq!(digest, f.tree_digest);
        assert_eq!(count, f.entry_count);
    }
    assert!(
        b.files
            .iter()
            .last()
            .unwrap()
            .to_string_lossy()
            .contains("already_absent")
    );
    assert!(
        m2.steps
            .iter()
            .any(|s| s.id.starts_with("file.") && s.status == StepStatus::Skipped)
    );

    let restored = restore(&b);
    assert_eq!(
        restored.stage,
        RemovalStage::Restored,
        "{:?}",
        restored.restore
    );
    let report = restored.restore.as_ref().unwrap();
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert!(
        !report.pending_reboot.is_empty(),
        "files/services must be marked pending reboot verification"
    );
    assert_eq!(
        fs::read(engine_dir.join("MsMpEng.exe")).unwrap(),
        b"FAKE-ENGINE-ORIGINAL"
    );
    assert_eq!(
        fs::read(engine_dir.join("en-US").join("MpAsDesc.dll")).unwrap(),
        b"FAKE-DESC"
    );
    assert_eq!(fs::read(&driver).unwrap(), b"FAKE-DRIVER-ORIGINAL");
    assert_eq!(
        fs::read(definitions.join("Backup").join("old.vdm")).unwrap(),
        b"FAKE-OLD"
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender",
            "DisableAntiSpyware"
        ),
        Some(RegData::Dword(0))
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection",
            "DisableRealtimeMonitoring"
        ),
        Some(RegData::Dword(0))
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows\System",
            "EnableSmartScreen"
        ),
        Some(RegData::Dword(1))
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender",
            "ExistingSibling"
        ),
        Some(RegData::String("keep-me".into()))
    );
    assert_eq!(
        b.reg_value(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "Windows Defender"
        ),
        Some(RegData::String(r"C:\Fake\MpCmdRun.exe -Restart".into())),
        "deleted Run value must come back with exact string data"
    );
    assert_eq!(
        b.reg_value(r"*\shellex\ContextMenuHandlers\EPP", ""),
        Some(RegData::String("{fake-epp-guid}".into())),
        "default value in key-tree snapshot restored"
    );
    let extra_key = RegKey::open_read(
        RegRoot::CurrentUser,
        &b.map(r"*\shellex\ContextMenuHandlers\EPP\Extra"),
        VIEW,
    )
    .expect("nested key tree restored");
    assert_eq!(extra_key.get_u32("Marker"), Some(7));
    assert_eq!(b.services.borrow()["WinDefend"].start, StartMode::Auto);
    assert!(b.services.borrow()["WinDefend"].running());
    assert_eq!(b.services.borrow()["WdFilter"].start, StartMode::Boot);
    assert!(b.services.borrow()["WdFilter"].running());
    assert!(b.task_enabled(r"\Microsoft\Windows\Windows Defender\Windows Defender Scheduled Scan"));
    assert!(!b.task_enabled(r"\Microsoft\Windows\Windows Defender\Windows Defender Cleanup"));
    assert!(
        session.join("Manifest.json").is_file(),
        "backup schema retained after restore"
    );
    let audit = fs::read_to_string(b.data_dir().join("logs").join("defender-audit.log")).unwrap();
    assert!(
        audit.contains("阶段 1 结束")
            && audit.contains("阶段 2 结束")
            && audit.contains("还原结束")
    );
}

#[test]
fn failed_write_rolls_back_the_entire_registry_group_and_marks_the_exact_step() {
    let b = TestBackend::new("regrollback");
    b.faults.borrow_mut().fail_reg_set_name = Some("DisableIOAVProtection".into());
    let m = run_stage1(&b);
    assert_eq!(m.stage, RemovalStage::Stage1Blocked);
    let step = m.step("reg.defender-policy").expect("policy step");
    assert_eq!(step.status, StepStatus::Failed);
    assert!(
        step.detail.contains("DisableIOAVProtection") && step.detail.contains("已恢复该项原值"),
        "{}",
        step.detail
    );
    // Earlier values in the same group were written, then rolled back exactly.
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender",
            "DisableAntiSpyware"
        ),
        Some(RegData::Dword(0))
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection",
            "DisableRealtimeMonitoring"
        ),
        Some(RegData::Dword(0))
    );
    assert!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection",
            "DisableIOAVProtection"
        )
        .is_none()
    );
    // No file was deleted in stage 1.
    assert!(b.sandbox().join("EngineDir").exists());
    assert_eq!(b.delete_calls.get(), 0);
    let audit = fs::read_to_string(b.data_dir().join("logs").join("defender-audit.log")).unwrap();
    assert!(audit.contains("失败"));
}

#[test]
fn corrupted_backup_fails_verification_and_never_deletes_the_source() {
    let b = TestBackend::new("corruptbackup");
    run_stage1(&b);
    b.faults.borrow_mut().corrupt_forward_copy_contains = Some("driver.sys".into());
    let m = run_stage2_after_reboot(&b);
    assert_eq!(m.stage, RemovalStage::Stage2Blocked);
    let driver_step = m
        .steps
        .iter()
        .find(|s| s.title_zh.contains("driver.sys"))
        .expect("driver step");
    assert_eq!(driver_step.status, StepStatus::Failed);
    assert!(
        driver_step.detail.contains("校验失败") && driver_step.detail.contains("未删除"),
        "{}",
        driver_step.detail
    );
    assert_eq!(
        fs::read(b.sandbox().join("driver.sys")).unwrap(),
        b"FAKE-DRIVER-ORIGINAL"
    );
    assert!(
        !m.files.iter().any(|f| f.source.contains("driver.sys")),
        "corrupt backup must not be recorded as verified"
    );
}

#[test]
fn failed_copy_does_not_delete_and_restore_recovers_already_removed_files() {
    let b = TestBackend::new("copyfail");
    run_stage1(&b);
    b.faults.borrow_mut().fail_forward_copy_contains = Some("Definitions".into());
    let m = run_stage2_after_reboot(&b);
    assert_eq!(m.stage, RemovalStage::Stage2Blocked);
    let defs_step = m
        .steps
        .iter()
        .find(|s| s.title_zh.contains("Definitions"))
        .unwrap();
    assert_eq!(defs_step.status, StepStatus::Failed);
    assert!(defs_step.detail.contains("备份失败") && defs_step.detail.contains("未删除"));
    assert!(
        b.sandbox()
            .join("Definitions")
            .join("mpasbase.vdm")
            .exists()
    );
    // Engine dir was removed earlier in the same stage, but restore brings it back.
    assert!(!b.sandbox().join("EngineDir").exists());
    let restored = restore(&b);
    assert_eq!(restored.stage, RemovalStage::Restored);
    assert_eq!(
        fs::read(b.sandbox().join("EngineDir").join("MsMpEng.exe")).unwrap(),
        b"FAKE-ENGINE-ORIGINAL"
    );
}

#[test]
fn stage2_refuses_deletion_while_engine_process_is_running_after_reboot() {
    let b = TestBackend::new("enginegate");
    run_stage1(&b);
    b.boot_time.set(2_000);
    // engine_running stays true
    let m = RemovalEngine::new(&b, &b.data_dir())
        .execute_stage2(&|_p| {})
        .expect("returns blocked manifest");
    assert_eq!(m.stage, RemovalStage::Stage1Blocked);
    assert_eq!(
        m.step("dependency.engine").unwrap().status,
        StepStatus::Failed
    );
    assert!(m.files.is_empty());
    assert_eq!(b.delete_calls.get(), 0);
    assert!(b.sandbox().join("EngineDir").exists());
    let text = fs::read_to_string(
        b.data_dir()
            .join("defender-backups")
            .join(&m.session)
            .join("Manifest.json"),
    )
    .unwrap();
    assert!(text.contains("MsMpEng"));
}

#[test]
fn restore_failure_is_reported_and_retryable_without_losing_backups() {
    let b = TestBackend::new("restorefail");
    run_stage1(&b);
    let m = run_stage2_after_reboot(&b);
    let session = b.data_dir().join("defender-backups").join(&m.session);
    b.faults.borrow_mut().fail_backward_copy_contains = Some("driver".into());
    b.faults.borrow_mut().fail_reg_set_name = Some("EnableSmartScreen".into());
    let partial = restore(&b);
    assert_eq!(partial.stage, RemovalStage::RestoreIncomplete);
    let report = partial.restore.as_ref().unwrap();
    assert!(
        report.failures.iter().any(|f| f.contains("driver.sys")),
        "{:?}",
        report.failures
    );
    assert!(
        report
            .failures
            .iter()
            .any(|f| f.contains("EnableSmartScreen")),
        "{:?}",
        report.failures
    );
    assert!(report.items.iter().any(|i| !i.ok));
    assert!(
        session.join("Files").exists(),
        "backups retained after failed restore"
    );
    assert!(
        fs::read_dir(session.join("Files"))
            .unwrap()
            .next()
            .is_some()
    );

    *b.faults.borrow_mut() = Faults::default();
    let retried = restore(&b);
    assert_eq!(
        retried.stage,
        RemovalStage::Restored,
        "{:?}",
        retried.restore
    );
    assert!(retried.restore.as_ref().unwrap().failures.is_empty());
    assert_eq!(
        fs::read(b.sandbox().join("driver.sys")).unwrap(),
        b"FAKE-DRIVER-ORIGINAL"
    );
    assert_eq!(
        b.reg_value(
            r"SOFTWARE\Policies\Microsoft\Windows\System",
            "EnableSmartScreen"
        ),
        Some(RegData::Dword(1))
    );
}

#[test]
fn corrupt_manifest_blocks_stage2_and_deletion() {
    let b = TestBackend::new("corruptmanifest");
    let m = run_stage1(&b);
    let session_dir = b.data_dir().join("defender-backups").join(&m.session);
    fs::write(session_dir.join("Manifest.json"), b"{ not json").unwrap();
    let err = RemovalEngine::new(&b, &b.data_dir())
        .execute_stage2(&|_p| {})
        .expect_err("corrupt manifest must block");
    assert!(err.contains("损坏") || err.contains("清单"), "{err}");
    assert!(latest_manifest(&b.data_dir()).is_err());
    assert_eq!(b.delete_calls.get(), 0);
    assert!(b.sandbox().join("EngineDir").exists());
}

#[test]
fn manifest_listing_is_read_only_when_no_session_exists() {
    let b = TestBackend::new("readonly");
    assert!(latest_manifest(&b.data_dir()).unwrap().is_none());
    assert!(
        !b.data_dir().exists(),
        "read-only listing must not create data dirs"
    );
}
