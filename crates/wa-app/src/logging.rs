//! Session-aware diagnostic logs under `data\logs\`.
//!
//! Layout:
//! - `logs\current\actions.log` (+ `actions.old.log` after in-session rotation)
//!   is the running/last GUI+daemon usage session.
//! - `logs\previous\...` is the immediately preceding usage session.
//! - Starting a new GUI session rotates `current` to `previous` (keeping only
//!   one previous session); a daemon handed off from the GUI continues the same
//!   `current` session so the previous GUI use is not lost between handoff.
//! - Export always concatenates previous then current with a diagnostic banner
//!   (version, timestamps, environment, panic markers and user/engine events).

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use wa_engine::ActionLog;

pub const APP_VERSION: &str = "V 0.2.0";

pub fn logs_root(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

pub fn current_dir(data_dir: &Path) -> PathBuf {
    logs_root(data_dir).join("current")
}

pub fn previous_dir(data_dir: &Path) -> PathBuf {
    logs_root(data_dir).join("previous")
}

fn has_nonempty_log(dir: &Path) -> bool {
    ["actions.log", "actions.old.log"].iter().any(|name| {
        std::fs::metadata(dir.join(name))
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    })
}

/// Prepare the active session before any engine/app event is logged.
///
/// `continue_existing = true` is used only by the daemon handed off from the
/// GUI, so both processes write the same logical session.
pub fn prepare_session(
    data_dir: &Path,
    continue_existing: bool,
    environment_lines: &[String],
) -> Result<(), String> {
    let root = logs_root(data_dir);
    std::fs::create_dir_all(&root).map_err(|e| format!("创建 logs 目录失败：{e}"))?;
    let current = current_dir(data_dir);
    let previous = previous_dir(data_dir);

    if continue_existing {
        std::fs::create_dir_all(&current).map_err(|e| format!("创建当前会话目录失败：{e}"))?;
        return Ok(());
    }

    if has_nonempty_log(&current) {
        if previous.exists() {
            std::fs::remove_dir_all(&previous)
                .map_err(|e| format!("轮换旧会话日志失败（previous）：{e}"))?;
        }
        std::fs::rename(&current, &previous)
            .map_err(|e| format!("轮换当前会话到上次会话失败：{e}"))?;
    } else if current.exists() {
        std::fs::remove_dir_all(&current).map_err(|e| format!("重置空会话日志目录失败：{e}"))?;
    }

    // Migrate v32 and older flat `actions.log` / `actions.old.log` so the
    // previous version's last usage remains visible after upgrading.
    if !previous.exists() {
        let legacy_log = root.join("actions.log");
        let legacy_old = root.join("actions.old.log");
        if legacy_log.exists() || legacy_old.exists() {
            std::fs::create_dir_all(&previous)
                .map_err(|e| format!("创建旧日志迁移目录失败：{e}"))?;
            if legacy_old.exists() {
                std::fs::rename(&legacy_old, previous.join("actions.old.log"))
                    .map_err(|e| format!("迁移旧 actions.old.log 失败：{e}"))?;
            }
            if legacy_log.exists() {
                std::fs::rename(&legacy_log, previous.join("actions.log"))
                    .map_err(|e| format!("迁移旧 actions.log 失败：{e}"))?;
            }
        }
    }

    std::fs::create_dir_all(&current).map_err(|e| format!("创建当前会话目录失败：{e}"))?;
    let now = wa_win::local_time_string();
    let mut text = String::new();
    text.push_str(&format!("===== WinAtelier {APP_VERSION} 会话开始 =====\n"));
    text.push_str(&format!(
        "{now} [会话] 开始使用 WinAtelier（PID {}）\n",
        std::process::id()
    ));
    for line in environment_lines {
        text.push_str(&format!("{now} [环境] {line}\n"));
    }
    let path = current.join("actions.log");
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .map_err(|e| format!("写会话日志头失败：{e}"))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("写会话日志头失败：{e}"))?;
    Ok(())
}

/// Install a once-only panic hook that records panics in the active session
/// log before the process aborts/exits. Called by the GUI/daemon entrypoint
/// only (not in unit tests).
pub fn install_panic_hook(data_dir: &Path) {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    if INSTALLED.set(()).is_err() {
        return;
    }
    let path = current_dir(data_dir).join("actions.log");
    std::fs::create_dir_all(current_dir(data_dir)).ok();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "未知 panic 负载".to_string());
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let line = format!(
            "{} [PANIC] {} @ {}\n",
            wa_win::local_time_string(),
            payload.replace(['\r', '\n'], " "),
            location
        );
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
        }
    }));
}

/// Total bytes for current and previous session files (cheap UI change probe).
pub fn log_sizes(data_dir: &Path) -> (u64, u64) {
    let total = |dir: &Path| {
        ["actions.old.log", "actions.log"]
            .iter()
            .filter_map(|name| std::fs::metadata(dir.join(name)).ok())
            .map(|m| m.len())
            .sum::<u64>()
    };
    (
        total(&current_dir(data_dir)),
        total(&previous_dir(data_dir)),
    )
}

/// Best-effort append for UI state that does not hold an `AppCtx` (the M2
/// workbench). Reads the same `config.json` switches as `AppCtx::log_event`
/// so disabling logs or changing the rotation limit applies consistently.
pub fn log_session_event(data_dir: &Path, category: &str, message: &str) {
    let config: serde_json::Value = std::fs::read_to_string(data_dir.join("config.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let enabled = config
        .get("log_enabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    if !enabled {
        return;
    }
    let max_bytes = config
        .get("log_max_bytes")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(1_048_576)
        .max(4096);
    let log = ActionLog::new(&current_dir(data_dir), max_bytes);
    let _ = log.append(
        &wa_win::local_time_string(),
        category,
        &message.replace(['\r', '\n'], " "),
    );
}

pub fn recent_current(data_dir: &Path, limit: usize) -> Vec<String> {
    ActionLog::recent_session(&current_dir(data_dir), limit)
}

pub fn recent_previous(data_dir: &Path, limit: usize) -> Vec<String> {
    ActionLog::recent_session(&previous_dir(data_dir), limit)
}

/// Write a complete support export: previous session first, then current,
/// wrapped with version/time/context banners and UTF-8 BOM + CRLF.
pub fn export_logs(data_dir: &Path, destination: &Path) -> Result<String, String> {
    let previous = ActionLog::read_session(&previous_dir(data_dir));
    let current = ActionLog::read_session(&current_dir(data_dir));
    let now = wa_win::local_time_string();
    let mut text = String::new();
    text.push_str("WinAtelier 日志导出 / Diagnostic Log Export\r\n");
    text.push_str(&format!("应用版本 / Version: {APP_VERSION}\r\n"));
    text.push_str(&format!("导出时间 / Exported: {now}\r\n"));
    text.push_str(&format!(
        "日志目录 / Log directory: {}\r\n",
        logs_root(data_dir).display()
    ));
    text.push_str("说明：上次会话在前、本次会话在后；包含环境头、用户动作、引擎动作、警告/错误与 PANIC 标记。\r\n");
    text.push_str("Note: previous session first, current session second; includes environment header, user/engine actions, warnings/errors and PANIC markers.\r\n\r\n");
    text.push_str("================ 上次会话 / PREVIOUS SESSION ================\r\n");
    if previous.trim().is_empty() {
        text.push_str("(无上次会话记录 / no previous session log)\r\n");
    } else {
        text.push_str(&previous);
        if !text.ends_with("\r\n") {
            text.push_str("\r\n");
        }
    }
    text.push_str("\r\n================ 本次会话 / CURRENT SESSION ================\r\n");
    if current.trim().is_empty() {
        text.push_str("(本次会话暂无日志 / no current session log)\r\n");
    } else {
        text.push_str(&current);
        if !text.ends_with("\r\n") {
            text.push_str("\r\n");
        }
    }
    let audit_sections = [
        ("tweak-audit.log", "核心调优审计 / CORE TWEAK AUDIT"),
        ("tweak-actions.log", "扩展调优审计 / EXTENDED TWEAK AUDIT"),
    ];
    let mut audit_out = String::new();
    for (fname, label) in audit_sections {
        let path = logs_root(data_dir).join(fname);
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
            if !lines.is_empty() {
                let start = lines.len().saturating_sub(200);
                audit_out.push_str(&format!(
                    "--- {label} (last {} lines) ---\r\n",
                    lines.len() - start
                ));
                for line in &lines[start..] {
                    audit_out.push_str(line);
                    audit_out.push_str("\r\n");
                }
            }
        }
    }
    if !audit_out.is_empty() {
        text.push_str("\r\n================ 系统调优审计日志 / TWEAK AUDIT ================\r\n");
        text.push_str(&audit_out);
    }
    let normalized = text.replace("\r\n", "\n").replace('\n', "\r\n");
    if let Some(parent) = destination.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建导出目录失败：{e}"))?;
    }
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(normalized.as_bytes());
    std::fs::write(destination, bytes).map_err(|e| format!("写入导出日志失败：{e}"))?;
    Ok(format!(
        "日志已导出（含上次与本次会话）：{}",
        destination.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wa-logs-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn append(data_dir: &Path, category: &str, message: &str) {
        let log = ActionLog::new(&current_dir(data_dir), 1024 * 1024);
        log.append("2026-12-21 12:00:00", category, message)
            .unwrap();
    }

    #[test]
    fn session_rotation_preserves_previous_and_current_for_export() {
        let dir = temp_dir("rotate");
        prepare_session(&dir, false, &["版本=v33-rc".to_string()]).unwrap();
        append(&dir, "用户", "上一次会话的事件");
        // A daemon handoff appends to the same logical session.
        prepare_session(&dir, true, &[]).unwrap();
        append(&dir, "引擎", "上一次会话的后台事件");

        prepare_session(&dir, false, &["版本=v33-rc".to_string()]).unwrap();
        append(&dir, "用户", "本次会话的事件");
        assert!(
            recent_previous(&dir, 50)
                .iter()
                .any(|l| l.contains("上一次会话的事件"))
        );
        assert!(
            recent_previous(&dir, 50)
                .iter()
                .any(|l| l.contains("上一次会话的后台事件"))
        );
        assert!(
            recent_current(&dir, 50)
                .iter()
                .any(|l| l.contains("本次会话的事件"))
        );
        assert!(
            !recent_current(&dir, 50)
                .iter()
                .any(|l| l.contains("上一次会话的事件"))
        );

        let out = dir.join("export.txt");
        export_logs(&dir, &out).unwrap();
        let raw = std::fs::read(&out).unwrap();
        assert_eq!(&raw[..3], &[0xEF, 0xBB, 0xBF]);
        let text = String::from_utf8(raw[3..].to_vec()).unwrap();
        let p = text.find("上一次会话的事件").unwrap();
        let c = text.find("本次会话的事件").unwrap();
        assert!(p < c, "previous section must precede current");
        assert!(text.contains("上次会话 / PREVIOUS SESSION"));
        assert!(text.contains("本次会话 / CURRENT SESSION"));
        assert!(text.contains("\r\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_flat_actions_log_migrates_to_previous() {
        let dir = temp_dir("legacy");
        let root = logs_root(&dir);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("actions.log"), "legacy v32 log line\n").unwrap();
        prepare_session(&dir, false, &[]).unwrap();
        assert!(
            recent_previous(&dir, 20)
                .iter()
                .any(|l| l.contains("legacy v32 log line"))
        );
        append(&dir, "用户", "v33 current line");
        let out = dir.join("export.txt");
        export_logs(&dir, &out).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("legacy v32 log line") && text.contains("v33 current line"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
