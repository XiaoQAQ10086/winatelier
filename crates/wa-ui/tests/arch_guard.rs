//! Automated architectural guardrail tests for WinAtelier.
//!
//! These tests enforce hard crate-boundary, safety, UI-hygiene, and
//! anti-regression invariants so future changes cannot silently re-introduce
//! removed subsystems or break layering.

use std::fs;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("wa-ui sits under <root>/crates/wa-ui")
        .to_path_buf()
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn strip_line_comment(line: &str) -> &str {
    line.split("//").next().unwrap_or("")
}

#[test]
fn only_wa_win_may_use_unsafe() {
    let crates_dir = workspace_root().join("crates");
    let mut violations = Vec::new();

    for entry in fs::read_dir(&crates_dir)
        .expect("read crates dir")
        .flatten()
    {
        let crate_path = entry.path();
        if !crate_path.is_dir() {
            continue;
        }
        let crate_name = crate_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if crate_name == "wa-win" {
            continue;
        }
        let mut files = Vec::new();
        collect_rs_files(&crate_path.join("src"), &mut files);
        for file in files {
            let content = fs::read_to_string(&file).expect("read rs file");
            for (idx, line) in content.lines().enumerate() {
                let code = strip_line_comment(line);
                if code.contains("unsafe {")
                    || code.contains("unsafe fn ")
                    || code.contains("unsafe impl ")
                {
                    violations.push(format!("{}:{}: {}", file.display(), idx + 1, line.trim()));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Unsafe code is restricted to crates/wa-win only:\n{}",
        violations.join("\n")
    );
}

#[test]
fn ui_layer_isolation_and_no_regressions() {
    let ui_src = workspace_root().join("crates/wa-ui/src");
    let mut files = Vec::new();
    collect_rs_files(&ui_src, &mut files);
    assert!(!files.is_empty());

    let forbidden = [
        (
            "wa_win::",
            "UI must never call wa-win directly; route via wa-app",
        ),
        (
            "use wa_win",
            "UI must never import wa-win directly; route via wa-app",
        ),
        (
            "window::icon::from_rgba",
            "Window icon must come from native PE resource 1 (avoids Task Manager speckles)",
        ),
        (
            "ForceUninstall",
            "ForceUninstall tab was intentionally removed in v38",
        ),
        (
            "DAEMON_ARG",
            "Headless --daemon background engine was intentionally removed in v38",
        ),
        (
            "--daemon",
            "Headless --daemon background engine was intentionally removed in v38",
        ),
        (
            "global_scheduler_modal",
            "Global Scheduler modal was intentionally removed in v47 (rules run automatically)",
        ),
        (
            "eco_fallback_banner",
            "Top-of-page EcoQoS fallback banner was intentionally removed in v47",
        ),
    ];

    let mut violations = Vec::new();
    for file in files {
        let content = fs::read_to_string(&file).expect("read ui rs");
        for (idx, line) in content.lines().enumerate() {
            let code = strip_line_comment(line);
            for (needle, reason) in forbidden {
                if code.contains(needle) {
                    violations.push(format!(
                        "{}:{}: found `{needle}` ({reason})",
                        file.display(),
                        idx + 1
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "UI architectural guardrail violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn no_daemon_or_bloated_tray_regressions() {
    let app_src = workspace_root().join("crates/wa-app/src");
    let mut files = Vec::new();
    collect_rs_files(&app_src, &mut files);
    for file in files {
        let content = fs::read_to_string(&file).expect("read app rs");
        for (idx, line) in content.lines().enumerate() {
            let code = strip_line_comment(line);
            assert!(
                !code.contains("DAEMON_ARG") && !code.contains("spawn_daemon"),
                "{}:{}: --daemon engine must stay removed",
                file.display(),
                idx + 1
            );
        }
    }

    let tray_rs = workspace_root().join("crates/wa-win/src/tray.rs");
    let tray_src = fs::read_to_string(&tray_rs).expect("read tray.rs");
    for forbidden in ["TogglePerfMode", "ToggleKeepAwake", "ToggleEngine"] {
        assert!(
            !tray_src.contains(forbidden),
            "tray.rs must stay minimal (Open / Trim Memory / Power Plans / Quit); found `{forbidden}`"
        );
    }
}

#[test]
fn modal_file_dialogs_must_run_on_background_thread() {
    let ui_src = workspace_root().join("crates/wa-ui/src");
    let mut files = Vec::new();
    collect_rs_files(&ui_src, &mut files);
    let mut violations = Vec::new();

    for file in files {
        let content = fs::read_to_string(&file).expect("read ui rs");
        let lines: Vec<&str> = content.lines().collect();
        for (idx, line) in lines.iter().enumerate() {
            let code = strip_line_comment(line);
            if code.contains("save_file_dialog") || code.contains("pick_file_dialog") {
                // Every Win32 modal file dialog in wa-ui MUST be wrapped inside
                // `background_executor().spawn(...)` (never on the GPUI UI thread,
                // otherwise its nested Win32 message pump triggers `RefCell already borrowed`).
                let start = idx.saturating_sub(10);
                let window_ctx = lines[start..=idx].join("\n");
                if !window_ctx.contains("background_executor") {
                    violations.push(format!(
                        "{}:{}: modal file dialog called without `background_executor()` ({})",
                        file.display(),
                        idx + 1,
                        line.trim()
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Modal Win32 file dialogs MUST run on background_executor to prevent GPUI RefCell re-entrancy crashes:\n{}",
        violations.join("\n")
    );
}

#[test]
fn source_file_size_ceilings() {
    let main_rs = workspace_root().join("crates/wa-ui/src/main.rs");
    let main_lines = fs::read_to_string(&main_rs)
        .expect("read main.rs")
        .lines()
        .count();
    assert!(
        main_lines <= 5200,
        "crates/wa-ui/src/main.rs grew to {main_lines} lines (ceiling 5200); extract modules instead of bloating main.rs"
    );

    let pages_dir = workspace_root().join("crates/wa-ui/src/pages");
    let mut page_files = Vec::new();
    collect_rs_files(&pages_dir, &mut page_files);
    for file in page_files {
        let lines = fs::read_to_string(&file)
            .expect("read page rs")
            .lines()
            .count();
        assert!(
            lines <= 2500,
            "{} grew to {lines} lines (ceiling 2500); split into submodules",
            file.display()
        );
    }
}
