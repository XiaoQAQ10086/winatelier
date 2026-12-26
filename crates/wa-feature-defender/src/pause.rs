//! Temporary-pause bookkeeping and official Windows Security Center handoff.
//!
//! The only protection-state change is performed by the user inside Microsoft's
//! own UI. This module merely opens `windowsdefender://Threatsettings`, reads
//! the live WMI/SCM/process state back, records the start time in `data\`, and
//! optionally reminds the user while the app is running.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::model::{DefenderStatus, PauseState};

const PAUSE_FILE: &str = "defender-pause.json";

pub fn pause_path(data_dir: &Path) -> PathBuf {
    data_dir.join(PAUSE_FILE)
}

pub fn load_pause(data_dir: &Path) -> Result<PauseState, String> {
    let path = pause_path(data_dir);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(PauseState::default()),
        Err(err) => return Err(format!("读取 {} 失败：{err}", path.display())),
    };
    let state: PauseState = serde_json::from_slice(&bytes)
        .map_err(|err| format!("临时暂停记录 {} 损坏，已拒绝覆盖：{err}", path.display()))?;
    if state.version != 1 {
        return Err(format!("不支持的临时暂停记录版本 {}", state.version));
    }
    Ok(state)
}

pub fn save_pause(data_dir: &Path, state: &PauseState) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("创建 data 目录失败：{e}"))?;
    let path = pause_path(data_dir);
    let json = serde_json::to_vec_pretty(state).map_err(|e| format!("序列化暂停记录失败：{e}"))?;
    let tmp = data_dir.join("defender-pause.json.tmp");
    {
        let mut file =
            fs::File::create(&tmp).map_err(|e| format!("写暂停记录临时文件失败：{e}"))?;
        file.write_all(&json)
            .map_err(|e| format!("写暂停记录临时文件失败：{e}"))?;
        file.sync_all()
            .map_err(|e| format!("刷新暂停记录临时文件失败：{e}"))?;
    }
    if fs::rename(&tmp, &path).is_err() {
        fs::write(&path, &json).map_err(|e| format!("写暂停记录失败：{e}"))?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

/// Open the official Virus & threat protection settings page. Never edits
/// protection state or attempts to bypass tamper protection.
pub fn open_official_settings(data_dir: &Path) -> Result<(), String> {
    match wa_win::defender::open_threat_settings() {
        Ok(()) => {
            crate::append_audit(
                data_dir,
                "临时暂停 | 用户打开 Windows 安全中心病毒和威胁防护（windowsdefender://Threatsettings），WinAtelier 未修改保护状态",
            );
            Ok(())
        }
        Err(err) => {
            let message = format!("无法打开 Windows 安全中心：{err}");
            crate::append_audit(
                data_dir,
                &format!("临时暂停 | {message}；WinAtelier 未修改保护状态"),
            );
            Err(message)
        }
    }
}

/// Record a pause only after WinAtelier has read back an actual
/// `RealTimeProtectionEnabled = false` from WMI. Unknown is never accepted.
pub fn confirm_pause(
    data_dir: &Path,
    status: &DefenderStatus,
    reminder_minutes: Option<u64>,
    now_epoch: u64,
    now_local: String,
) -> Result<PauseState, String> {
    match status.realtime_protection_enabled {
        Some(false) => {}
        Some(true) => {
            return Err(
                "系统仍报告“实时保护已开启”，未记录暂停。请先在 Windows 安全中心手动关闭，再回读确认。"
                    .to_string(),
            );
        }
        None => {
            return Err(format!(
                "无法从 WMI MSFT_MpComputerStatus 回读实时保护状态（{}），不会把未知当作已暂停；未写入暂停记录",
                status
                    .wmi_error
                    .clone()
                    .unwrap_or_else(|| "未返回字段".to_string())
            ));
        }
    }
    let reminder = reminder_minutes.filter(|m| matches!(*m, 15 | 30 | 60));
    let state = PauseState::new(now_epoch, now_local.clone(), reminder);
    save_pause(data_dir, &state)?;
    crate::append_audit(
        data_dir,
        &format!(
            "临时暂停 | 已回读实时保护=关闭、篡改防护={}、服务={:?}、MsMpEng运行={}；记录开始于 {now_local}；提醒={}",
            status
                .is_tamper_protected
                .map_or("未知".to_string(), |v| if v {
                    "开启"
                } else {
                    "关闭"
                }
                .to_string()),
            status.win_defend_state,
            status.engine_running,
            reminder.map_or("不提醒".to_string(), |m| format!("{m} 分钟"))
        ),
    );
    Ok(state)
}

/// End a recorded pause when live WMI shows real-time protection is on again.
/// Never ends the record merely because a UI button was clicked.
pub fn reconcile_pause(
    data_dir: &Path,
    status: &DefenderStatus,
    now_local: String,
) -> Result<PauseState, String> {
    let mut state = load_pause(data_dir)?;
    if state.active && status.realtime_protection_enabled == Some(true) {
        state.active = false;
        state.ended_at_local = Some(now_local.clone());
        save_pause(data_dir, &state)?;
        crate::append_audit(
            data_dir,
            &format!(
                "临时暂停 | 回读显示实时保护已重新开启（服务={:?}，MsMpEng运行={}），结束暂停记录于 {now_local}",
                status.win_defend_state, status.engine_running
            ),
        );
    }
    Ok(state)
}

/// Mark one due reminder as fired. The caller invokes this from the existing
/// visible UI Tick only; no extra timer or background polling thread exists.
pub fn fire_due_reminder(
    data_dir: &Path,
    now_epoch: u64,
    now_local: String,
) -> Result<Option<PauseState>, String> {
    let mut state = load_pause(data_dir)?;
    if !state.is_due(now_epoch) {
        return Ok(None);
    }
    state.reminder_fired = true;
    state.reminder_fired_at_local = Some(now_local.clone());
    save_pause(data_dir, &state)?;
    crate::append_audit(
        data_dir,
        &format!(
            "临时暂停 | 到期提醒已触发于 {now_local}；仅应用内提醒，退出后 WinAtelier 无法强制恢复防护"
        ),
    );
    Ok(Some(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RunState;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wa-defender-pause-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn status(rtp: Option<bool>) -> DefenderStatus {
        DefenderStatus {
            win_defend_exists: true,
            win_defend_state: Some(RunState::Running),
            win_defend_start: Some(crate::model::StartMode::Auto),
            win_defend_error: None,
            engine_running: true,
            engine_pid: Some(1234),
            realtime_protection_enabled: rtp,
            is_tamper_protected: Some(false),
            am_running_mode: Some("Normal".into()),
            wmi_error: if rtp.is_none() {
                Some("provider unavailable".into())
            } else {
                None
            },
            checked_at: "2026-12-21 00:00:00".into(),
        }
    }

    #[test]
    fn pause_requires_readback_off_and_never_treats_unknown_as_paused() {
        let dir = temp_dir("readback");
        assert!(confirm_pause(&dir, &status(Some(true)), Some(15), 1000, "t0".into()).is_err());
        assert!(confirm_pause(&dir, &status(None), Some(15), 1000, "t0".into()).is_err());
        assert!(
            !pause_path(&dir).exists(),
            "rejected confirmation must not write state"
        );
        let state = confirm_pause(&dir, &status(Some(false)), Some(15), 1000, "t0".into()).unwrap();
        assert!(state.active);
        assert_eq!(state.reminder_due_epoch, Some(1000 + 15 * 60));
        let loaded = load_pause(&dir).unwrap();
        assert_eq!(loaded, state);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reminder_fires_once_only_after_due() {
        let dir = temp_dir("reminder");
        confirm_pause(&dir, &status(Some(false)), Some(30), 1000, "t0".into()).unwrap();
        assert!(
            fire_due_reminder(&dir, 1000 + 29 * 60, "t29".into())
                .unwrap()
                .is_none()
        );
        let fired = fire_due_reminder(&dir, 1000 + 30 * 60, "t30".into())
            .unwrap()
            .unwrap();
        assert!(fired.reminder_fired);
        assert!(
            fire_due_reminder(&dir, 1000 + 31 * 60, "t31".into())
                .unwrap()
                .is_none()
        );
        let audit = fs::read_to_string(dir.join("logs").join("defender-audit.log")).unwrap();
        assert!(audit.contains("到期提醒已触发"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reconcile_ends_pause_only_when_live_protection_is_back_on() {
        let dir = temp_dir("reconcile");
        confirm_pause(&dir, &status(Some(false)), Some(15), 1000, "t0".into()).unwrap();
        let still_unknown = reconcile_pause(&dir, &status(None), "t1".into()).unwrap();
        assert!(still_unknown.active);
        let reenabled = reconcile_pause(&dir, &status(Some(true)), "t2".into()).unwrap();
        assert!(!reenabled.active);
        assert_eq!(reenabled.ended_at_local.as_deref(), Some("t2"));
        let _ = fs::remove_dir_all(&dir);
    }
}
