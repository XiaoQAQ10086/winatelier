//! Uninstall command construction (UninstallString / MSI / QuietUninstallString
//! / per-app silent switches) and supervised execution with timeout, cancel and
//! exit-code interpretation.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use wa_core::m2::{InstalledApp, UninstallOutcome, UninstallPlan, UninstallStrategy};
use wa_win::fs::expand_env;
use wa_win::proc_exec::{RunOptions, ShowMode, join_command_line, run_exe, split_command_line};

/// Built-in silent switches (data table; extend/extract-edit at will).
/// Derived from publicly documented installer switches and the RE report §5.3.
pub const SILENT_RULES: &[(&str, &str)] = &[
    ("IrfanView", "/silent"),
    ("Google Chrome", "/silent /norestart"),
    ("Brave", "--force-uninstall"),
    ("Vivaldi", "--force-uninstall"),
    ("Yandex", "--force-uninstall"),
    ("SumatraPDF", "--mode unattended"),
    ("XAMPP", "--mode unattended"),
    ("AIMP", "/AUTO /SILENT"),
    ("Avast Secure Browser", "/SILENT"),
    ("Spotify", "/silent"),
    ("WinRAR", "/S"),
    ("7-Zip", "/S"),
    ("Notepad++", "/S"),
    ("VLC", "/L=1033 /S"),
];

/// Silent switch for a program name (case-insensitive substring match).
pub fn silent_args_for(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    SILENT_RULES
        .iter()
        .find(|(app, _)| lower.contains(&app.to_lowercase()))
        .map(|(_, args)| *args)
}

/// First `{GUID}` found in a command line.
pub fn msi_code_from_string(s: &str) -> Option<String> {
    let start = s.find('{')?;
    let end = s[start..].find('}')? + start;
    let code = &s[start..=end];
    if code.len() > 8 {
        Some(code.to_string())
    } else {
        None
    }
}

fn from_command(cmd: &str, strategy: UninstallStrategy, silent: bool) -> Option<UninstallPlan> {
    let expanded = expand_env(cmd.trim());
    let parts = split_command_line(&expanded);
    let (exe, rest) = parts.split_first()?;
    if exe.is_empty() {
        return None;
    }
    let params = join_command_line(rest);
    Some(UninstallPlan {
        command: if params.is_empty() {
            exe.clone()
        } else {
            format!("{} {}", quote_for_display(exe), params)
        },
        exe: exe.clone(),
        params,
        strategy,
        silent,
    })
}

fn quote_for_display(exe: &str) -> String {
    if exe.contains(' ') && !exe.starts_with('"') {
        format!("\"{exe}\"")
    } else {
        exe.to_string()
    }
}

fn msi_exec(code: &str, silent: bool) -> UninstallPlan {
    let params = if silent {
        format!("/X{code} /qn")
    } else {
        format!("/X{code}")
    };
    UninstallPlan {
        command: format!("MsiExec.exe {params}"),
        exe: "MsiExec.exe".into(),
        params,
        strategy: UninstallStrategy::MsiProduct,
        silent,
    }
}

/// Build the uninstall plan for an installed program.
///
/// * `WindowsInstaller=1` (or `MsiExec.exe` in the command, or a `{ProductCode}`
///   key) → `MsiExec.exe /X{code}` (`/qn` when `silent`).
/// * `silent` + `QuietUninstallString` → that command verbatim.
/// * `silent` + a known app in [`SILENT_RULES`] → original command with the
///   switch appended.
/// * otherwise → `UninstallString` as-is.
pub fn build_uninstall_plan(app: &InstalledApp, silent: bool) -> Option<UninstallPlan> {
    let uninstall_lower = app.uninstall_string.to_lowercase();
    let is_msi = app.windows_installer
        || uninstall_lower.contains("msiexec")
        || app
            .msi_product_code()
            .is_some_and(|_| app.uninstall_string.is_empty());
    let code = app
        .msi_product_code()
        .or_else(|| msi_code_from_string(&app.uninstall_string));
    if is_msi && let Some(code) = code {
        return Some(msi_exec(&code, silent));
    }
    if silent && !app.quiet_uninstall_string.is_empty() {
        return from_command(
            &app.quiet_uninstall_string,
            UninstallStrategy::QuietString,
            true,
        );
    }
    if app.uninstall_string.trim().is_empty() {
        return None;
    }
    if silent && let Some(extra) = silent_args_for(&app.name) {
        let expanded = expand_env(&app.uninstall_string);
        let parts = split_command_line(&expanded);
        let exe = parts.first()?.clone();
        let mut rest: Vec<String> = parts.into_iter().skip(1).collect();
        for token in split_command_line(extra) {
            if !rest.iter().any(|r| r.eq_ignore_ascii_case(&token)) {
                rest.push(token);
            }
        }
        let params = join_command_line(&rest);
        return Some(UninstallPlan {
            command: if params.is_empty() {
                exe.clone()
            } else {
                format!("{} {}", quote_for_display(&exe), params)
            },
            exe,
            params,
            strategy: UninstallStrategy::SilentSwitch,
            silent: true,
        });
    }
    from_command(
        &app.uninstall_string,
        UninstallStrategy::UninstallString,
        silent,
    )
}

/// Build the "Modify" command: `ModifyPath`, else `MsiExec.exe /I{code}` for
/// MSI entries, else `None`.
pub fn build_modify_plan(app: &InstalledApp) -> Option<UninstallPlan> {
    if !app.modify_path.trim().is_empty() {
        return from_command(&app.modify_path, UninstallStrategy::Modify, false);
    }
    let code = app
        .msi_product_code()
        .or_else(|| msi_code_from_string(&app.uninstall_string))?;
    if app.windows_installer || app.uninstall_string.to_lowercase().contains("msiexec") {
        let params = format!("/I{code}");
        return Some(UninstallPlan {
            command: format!("MsiExec.exe {params}"),
            exe: "MsiExec.exe".into(),
            params,
            strategy: UninstallStrategy::Modify,
            silent: false,
        });
    }
    None
}

/// Execution options for [`execute_plan`].
#[derive(Clone, Debug, Default)]
pub struct ExecOptions {
    /// Stop waiting after this long (the uninstaller keeps running unless
    /// `kill_on_timeout` is set).
    pub timeout: Option<Duration>,
    /// Terminate the uninstaller when the timeout/cancel stops the wait.
    pub kill_on_timeout: bool,
    /// Run through the `runas` verb (elevation prompt when not already admin).
    pub elevate: bool,
    /// Shared cancel flag polled while waiting.
    pub cancel: Option<Arc<AtomicBool>>,
}

fn is_reboot_exit_code(code: Option<u32>) -> bool {
    matches!(code, Some(3010) | Some(1641) | Some(194))
}

/// Run a plan and wait (bounded by timeout/cancel). Never panics; failures are
/// reported in [`UninstallOutcome::error`].
pub fn execute_plan(plan: &UninstallPlan, opts: &ExecOptions) -> UninstallOutcome {
    let working_dir = {
        let exe = PathBuf::from(&plan.exe);
        exe.parent().filter(|p| p.is_dir()).map(|p| p.to_path_buf())
    };
    let run_opts = RunOptions {
        verb: if opts.elevate {
            Some("runas".into())
        } else {
            None
        },
        working_dir,
        show: ShowMode::Normal,
        timeout: opts.timeout,
        cancel: opts.cancel.clone(),
        kill_on_timeout: opts.kill_on_timeout,
    };
    match run_exe(&plan.exe, &plan.params, &run_opts) {
        Ok(res) => {
            let canceled = res.canceled;
            let timed_out = res.timed_out;
            let waited = res.exit_code.is_some();
            UninstallOutcome {
                started: true,
                waited,
                exit_code: res.exit_code,
                canceled,
                timed_out,
                needs_reboot: is_reboot_exit_code(res.exit_code),
                error: None,
            }
        }
        Err(e) => UninstallOutcome {
            started: false,
            waited: false,
            exit_code: None,
            canceled: e.0 == 1223,
            timed_out: false,
            needs_reboot: false,
            error: Some(e.to_string()),
        },
    }
}

/// Run a plan on a background thread; returns the cancel flag and a channel
/// that yields exactly one outcome.
pub fn execute_plan_async(
    plan: UninstallPlan,
    mut opts: ExecOptions,
) -> (Arc<AtomicBool>, Receiver<UninstallOutcome>) {
    let cancel = opts
        .cancel
        .clone()
        .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
    opts.cancel = Some(cancel.clone());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let outcome = execute_plan(&plan, &opts);
        let _ = tx.send(outcome);
    });
    (cancel, rx)
}

/// Convenience: was the cancel flag set?
pub fn is_canceled(flag: &AtomicBool) -> bool {
    flag.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn app_with(name: &str, uninstall: &str) -> InstalledApp {
        InstalledApp {
            name: name.into(),
            uninstall_string: uninstall.into(),
            ..Default::default()
        }
    }

    #[test]
    fn plan_for_quoted_path_with_spaces_and_chinese() {
        let app = app_with(
            "测试 应用",
            r#""C:\Program Files\测试 应用\unins000.exe" /SILENT"#,
        );
        let plan = build_uninstall_plan(&app, false).unwrap();
        assert_eq!(plan.exe, r"C:\Program Files\测试 应用\unins000.exe");
        assert_eq!(plan.params, "/SILENT");
        assert_eq!(plan.strategy, UninstallStrategy::UninstallString);
        assert!(!plan.silent);
        assert!(plan.command.contains("unins000.exe"));
    }

    #[test]
    fn plan_for_msi_entries() {
        let mut app = app_with("MSI 应用", "MsiExec.exe /I{ABC-123}");
        app.subkey = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{ABC-123}".into();
        app.windows_installer = true;
        let plan = build_uninstall_plan(&app, false).unwrap();
        assert_eq!(plan.exe, "MsiExec.exe");
        assert_eq!(plan.params, "/X{ABC-123}");
        assert_eq!(plan.strategy, UninstallStrategy::MsiProduct);
        assert_eq!(plan.command, "MsiExec.exe /X{ABC-123}");

        let silent = build_uninstall_plan(&app, true).unwrap();
        assert_eq!(silent.params, "/X{ABC-123} /qn");
        assert!(silent.silent);

        // MSI without a GUID in the subkey still extracts the code from the
        // command string.
        let mut app2 = app.clone();
        app2.subkey = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Office".into();
        let plan2 = build_uninstall_plan(&app2, false).unwrap();
        assert_eq!(plan2.strategy, UninstallStrategy::MsiProduct);
        assert_eq!(plan2.params, "/X{ABC-123}");

        // Modify plan falls back to MsiExec /I{code}.
        let mut mod_app = app.clone();
        mod_app.modify_path = String::new();
        let modify = build_modify_plan(&mod_app).unwrap();
        assert_eq!(modify.command, "MsiExec.exe /I{ABC-123}");
        assert_eq!(modify.strategy, UninstallStrategy::Modify);
    }

    #[test]
    fn plan_for_quiet_and_silent_switches() {
        let mut chrome = app_with(
            "Google Chrome",
            r#""C:\Program Files\Google\Chrome\Application\1.0\Installer\setup.exe" --uninstall"#,
        );
        chrome.quiet_uninstall_string =
            r#""C:\Program Files\Chrome\setup.exe" --uninstall --force-uninstall"#.into();
        // QuietUninstallString wins over silent switch table.
        let q = build_uninstall_plan(&chrome, true).unwrap();
        assert_eq!(q.strategy, UninstallStrategy::QuietString);
        assert!(q.params.contains("--force-uninstall"));

        // Without quiet string, the rule appends the silent switch.
        chrome.quiet_uninstall_string.clear();
        let s = build_uninstall_plan(&chrome, true).unwrap();
        assert_eq!(s.strategy, UninstallStrategy::SilentSwitch);
        assert!(s.params.contains("--uninstall"));
        assert!(s.params.ends_with("/silent /norestart"));
        assert_eq!(silent_args_for("irfanview x64"), Some("/silent"));
        assert_eq!(silent_args_for("Unknown App"), None);

        // Non-silent leaves the command untouched.
        let n = build_uninstall_plan(&chrome, false).unwrap();
        assert_eq!(n.strategy, UninstallStrategy::UninstallString);
        assert_eq!(n.params, "--uninstall");
    }

    #[test]
    fn plan_for_rundll32_and_missing() {
        let app = app_with(
            "驱动工具",
            r"rundll32.exe C:\Windows\System32\shell32.dll,Control_RunDLL app.cpl",
        );
        let plan = build_uninstall_plan(&app, false).unwrap();
        assert_eq!(plan.exe, "rundll32.exe");
        assert_eq!(
            plan.params,
            r"C:\Windows\System32\shell32.dll,Control_RunDLL app.cpl"
        );

        let empty = app_with("无卸载器", "");
        assert!(build_uninstall_plan(&empty, false).is_none());
        assert!(build_uninstall_plan(&empty, true).is_none());
        assert!(build_modify_plan(&empty).is_none());
        // ModifyPath is used when present.
        let mut with_mod = app_with("有修改", "unins.exe");
        with_mod.modify_path = r#""C:\X\mod.exe" /mod"#.into();
        let m = build_modify_plan(&with_mod).unwrap();
        assert_eq!(m.exe, r"C:\X\mod.exe");
        assert_eq!(m.params, "/mod");
    }

    fn write_cmd(dir: &std::path::Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        let mut f = std::fs::File::create(&path).unwrap();
        write!(f, "@echo off\r\n{body}\r\n").unwrap();
        path
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wa-uninst-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn execute_fixture_cmd_reports_exit_code_and_marker() {
        let dir = temp_dir("exec");
        let cmd = write_cmd(
            &dir,
            "fake_uninstall.cmd",
            "echo ok>marker.txt\r\nexit /b 7",
        );
        let app = app_with("夹具", &format!("\"{}\"", cmd.display()));
        let plan = build_uninstall_plan(&app, false).unwrap();
        let outcome = execute_plan(
            &plan,
            &ExecOptions {
                timeout: Some(Duration::from_secs(20)),
                ..Default::default()
            },
        );
        assert!(outcome.started, "outcome: {outcome:?}");
        assert!(outcome.waited);
        assert_eq!(outcome.exit_code, Some(7), "outcome: {outcome:?}");
        assert!(!outcome.canceled && !outcome.timed_out && !outcome.needs_reboot);
        assert!(outcome.error.is_none());
        assert!(dir.join("marker.txt").exists());

        // Missing executable → error, never started.
        let missing = app_with("不存在", r#""C:\__no_such_dir__\uninstall.exe""#);
        let plan = build_uninstall_plan(&missing, false).unwrap();
        let err = execute_plan(&plan, &ExecOptions::default());
        assert!(!err.started);
        assert!(err.error.is_some());
        assert!(!err.waited);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timeout_and_cancel_stop_waiting() {
        let dir = temp_dir("wait");
        let slow = write_cmd(&dir, "slow.cmd", "ping -n 20 127.0.0.1 > nul\r\nexit /b 0");
        let app = app_with("慢卸载", &format!("\"{}\"", slow.display()));
        let plan = build_uninstall_plan(&app, false).unwrap();

        let started = std::time::Instant::now();
        let outcome = execute_plan(
            &plan,
            &ExecOptions {
                timeout: Some(Duration::from_millis(300)),
                kill_on_timeout: true,
                ..Default::default()
            },
        );
        assert!(outcome.started && outcome.timed_out, "outcome: {outcome:?}");
        assert_eq!(outcome.exit_code, None);
        assert!(started.elapsed() < Duration::from_secs(5));

        // Cancel through the shared flag.
        let cancel = Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(250));
            c2.store(true, Ordering::Relaxed);
        });
        let outcome = execute_plan(
            &plan,
            &ExecOptions {
                timeout: Some(Duration::from_secs(20)),
                kill_on_timeout: true,
                cancel: Some(cancel),
                ..Default::default()
            },
        );
        assert!(
            outcome.started && outcome.canceled && !outcome.timed_out,
            "outcome: {outcome:?}"
        );
        assert_eq!(outcome.exit_code, None);

        // Async wrapper delivers the outcome on the channel.
        let (flag, rx) = execute_plan_async(
            plan.clone(),
            ExecOptions {
                timeout: Some(Duration::from_millis(200)),
                kill_on_timeout: true,
                ..Default::default()
            },
        );
        let outcome = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("async outcome");
        assert!(outcome.timed_out);
        assert!(!is_canceled(&flag));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reboot_exit_codes_are_flagged() {
        assert!(is_reboot_exit_code(Some(3010)));
        assert!(is_reboot_exit_code(Some(1641)));
        assert!(!is_reboot_exit_code(Some(0)));
        assert!(!is_reboot_exit_code(None));
        assert_eq!(
            msi_code_from_string("msiexec /X{12345678-AAAA}"),
            Some("{12345678-AAAA}".into())
        );
        assert_eq!(msi_code_from_string("no guid"), None);
    }
}
