//! `powercfg` batch-script generation — byte-compatible with the original
//! `SaveSettingsAsSctipt` output (UTF-8, no BOM, CRLF, `rem` headers, AC then
//! DC per scheme, fixed two-line footer).

use crate::model::{ChangeKey, Channel, PendingMap, Snapshot};

/// Build the script for all pending edits (schemes followed by overlays).
/// Returns `(text, line_count)` where `line_count` counts `powercfg` commands.
pub fn build_script(snapshot: &Snapshot, pending: &PendingMap) -> (String, usize) {
    let mut out = String::new();
    let mut commands = 0usize;
    let all_schemes: Vec<_> = snapshot
        .schemes
        .iter()
        .chain(snapshot.overlays.iter())
        .collect();

    for group in &snapshot.subgroups {
        for setting in &group.settings {
            let mut body = String::new();
            for scheme in &all_schemes {
                for channel in [Channel::Ac, Channel::Dc] {
                    if channel == Channel::Dc && !snapshot.is_mobile {
                        continue;
                    }
                    let key = ChangeKey::new(scheme.guid, setting.subgroup, setting.guid, channel);
                    if let Some(value) = pending.get(&key) {
                        let flag = match channel {
                            Channel::Ac => "setacvalueindex",
                            Channel::Dc => "setdcvalueindex",
                        };
                        body.push_str(&format!(
                            "powercfg /{flag} {} {} {} {value}\r\n",
                            scheme.guid, setting.subgroup, setting.guid
                        ));
                        commands += 1;
                    }
                }
            }
            if !body.is_empty() {
                out.push_str(&format!("rem {}\\{}\r\n", group.name, setting.name));
                out.push_str(&body);
            }
        }
    }

    out.push_str("rem To apply changes\r\npowercfg /setactive SCHEME_CURRENT\r\n");
    (out, commands)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SchemeInfo, Setting, SettingKind, Subgroup};
    use wa_win::power::PowerGuid;

    fn g(s: &str) -> PowerGuid {
        PowerGuid::parse(s).unwrap()
    }

    fn snapshot(is_mobile: bool) -> Snapshot {
        let sg = g("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = g("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let s1 = g("381b4222-f694-41f0-9685-ff5bb260df2e");
        let ov = g("00000000-0000-0000-0000-000000000001");
        Snapshot {
            active_scheme: s1,
            schemes: vec![SchemeInfo {
                guid: s1,
                name: "平衡".into(),
                description: String::new(),
            }],
            overlays: vec![SchemeInfo {
                guid: ov,
                name: "Better Performance".into(),
                description: String::new(),
            }],
            overlay_supported: true,
            is_mobile,
            hardware_mobile: is_mobile,
            subgroups: vec![Subgroup {
                guid: sg,
                name: "显示器".into(),
                settings: vec![Setting {
                    subgroup: sg,
                    subgroup_name: "显示器".into(),
                    guid: st,
                    name: "关闭显示器后".into(),
                    description: String::new(),
                    hidden: false,
                    kind: SettingKind::Ranged {
                        min: 0,
                        max: 3600,
                        increment: 60,
                        units: None,
                    },
                    initialized: true,
                }],
            }],
            locked: None,
            rollback_available: false,
            errors: Vec::new(),
        }
    }

    #[test]
    fn script_matches_original_layout_on_desktop() {
        let snap = snapshot(false);
        let sg = g("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = g("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let s1 = g("381b4222-f694-41f0-9685-ff5bb260df2e");
        let ov = g("00000000-0000-0000-0000-000000000001");
        let mut pending = PendingMap::new();
        pending.insert(ChangeKey::new(s1, sg, st, Channel::Ac), 300);
        pending.insert(ChangeKey::new(ov, sg, st, Channel::Ac), 600);
        // DC pending is ignored on desktop (is_mobile == false).
        pending.insert(ChangeKey::new(s1, sg, st, Channel::Dc), 120);
        let (text, commands) = build_script(&snap, &pending);
        assert_eq!(commands, 2);
        assert_eq!(
            text,
            format!(
                "rem 显示器\\关闭显示器后\r\npowercfg /setacvalueindex {s1} {sg} {st} 300\r\npowercfg /setacvalueindex {ov} {sg} {st} 600\r\nrem To apply changes\r\npowercfg /setactive SCHEME_CURRENT\r\n"
            )
        );
    }

    #[test]
    fn script_includes_dc_lines_on_mobile() {
        let snap = snapshot(true);
        let sg = g("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = g("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let s1 = g("381b4222-f694-41f0-9685-ff5bb260df2e");
        let mut pending = PendingMap::new();
        pending.insert(ChangeKey::new(s1, sg, st, Channel::Dc), 120);
        let (text, commands) = build_script(&snap, &pending);
        assert_eq!(commands, 1);
        assert!(text.contains(&format!("powercfg /setdcvalueindex {s1} {sg} {st} 120\r\n")));
        assert!(!text.contains("setacvalueindex"));
    }

    #[test]
    fn empty_pending_still_emits_footer_only() {
        let snap = snapshot(false);
        let (text, commands) = build_script(&snap, &PendingMap::new());
        assert_eq!(commands, 0);
        assert_eq!(
            text,
            "rem To apply changes\r\npowercfg /setactive SCHEME_CURRENT\r\n"
        );
        assert!(!text.starts_with('\u{feff}'));
    }
}
