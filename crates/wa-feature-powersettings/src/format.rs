//! Pure formatting helpers mirroring the original `PwrPossibleValue.UpdateValue`
//! and `PwrSetting.ToString` text output.
//!
//! All functions are deterministic and operate on plain data, so they are unit
//! tested without touching the registry.

use crate::model::{SchemeInfo, Setting, SettingKind};

/// Can this setting accept user-created possible values? (The four
/// heterogeneous-CPU threshold settings.)
pub fn can_add_possible_values(guid: &wa_win::power::PowerGuid) -> bool {
    wa_win::power::hetero_threshold_guids().contains(guid)
}

/// Name shown for a heterogeneous threshold value: raw bytes joined by commas.
pub fn hetero_display_name(raw: &[u8]) -> String {
    raw.iter()
        .map(|b| b.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Default bytes offered when adding a new heterogeneous threshold value
/// (the original tool's static array `{50, 60, 70, 80}`).
pub const HETERO_DEFAULT_BYTES: [u8; 4] = [50, 60, 70, 80];

fn hex_spaced(raw: &[u8]) -> String {
    raw.iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn hex_concat(raw: &[u8]) -> String {
    raw.iter().map(|b| format!("{b:02X}")).collect()
}

fn decode_utf16_z(raw: &[u8]) -> String {
    let units: Vec<u16> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Format a possible value according to its registry type.
///
/// * 1/2/6 — UTF-16LE string
/// * 3 — `01 00 00 00` (space separated)
/// * 4 — little-endian `u32` as `X8`
/// * 5 — bytes in stored (big-endian) order, hex concatenated
/// * 7 — multi-string joined with `+`
/// * 11 — little-endian `u64` as `X16`
/// * anything else — empty string (caller keeps the previous text)
pub fn format_value(reg_type: u32, raw: &[u8]) -> String {
    match reg_type {
        1 | 2 | 6 => decode_utf16_z(raw),
        3 => hex_spaced(raw),
        4 => {
            let mut b = [0u8; 4];
            let n = raw.len().min(4);
            b[..n].copy_from_slice(&raw[..n]);
            format!("{:08X}", u32::from_le_bytes(b))
        }
        5 => hex_concat(raw),
        7 => {
            let mut parts: Vec<String> = Vec::new();
            let mut cur: Vec<u16> = Vec::new();
            for unit in raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
            {
                if unit == 0 {
                    if cur.is_empty() {
                        break;
                    }
                    parts.push(String::from_utf16_lossy(&cur));
                    cur.clear();
                } else {
                    cur.push(unit);
                }
            }
            if !cur.is_empty() {
                parts.push(String::from_utf16_lossy(&cur));
            }
            parts.join("+")
        }
        11 => {
            let mut b = [0u8; 8];
            let n = raw.len().min(8);
            b[..n].copy_from_slice(&raw[..n]);
            format!("{:016X}", u64::from_le_bytes(b))
        }
        _ => String::new(),
    }
}

/// One scheme row inside the detail pane's "Default value for schemes" table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeDefaultRow {
    pub name: String,
    pub ac: String,
    pub dc: Option<String>,
}

/// The `lblDescriptions` text (`PwrSetting.ToString`), reproduced structurally:
/// setting / description / subgroup, range or possible values, GUID line,
/// per-scheme defaults and (for `PowerPlanType`) the overlay explanation.
///
/// Unknown indices never panic: they render as `#index（未知）`.
pub fn build_detail_text(
    setting: &Setting,
    schemes: &[SchemeInfo],
    defaults: &[SchemeDefaultRow],
    is_mobile: bool,
    overlays_exist: bool,
) -> String {
    let mut out = String::new();
    out.push_str("Setting:\r\n  ");
    out.push_str(&setting.name);
    out.push_str("\r\n\r\nDescription:\r\n  ");
    out.push_str(&setting.description);
    out.push_str("\r\n\r\nSubgroup:\r\n  ");
    out.push_str(&setting.subgroup_name);
    out.push_str("\r\n\r\n");

    match &setting.kind {
        SettingKind::Ranged {
            min,
            max,
            units,
            increment,
        } => {
            out.push_str("Range, Units:\r\n  ");
            out.push_str(&format!("{min} .. {max} "));
            if let Some(units) = units {
                out.push_str(units);
            }
            if *increment > 0 {
                out.push_str(&format!(" (step {increment})"));
            }
            out.push_str("\r\n");
        }
        SettingKind::Enum { values } => {
            out.push_str(
                "Possible values (index - hexadecimal or string value - friendly name - descr):\r\n  ",
            );
            let lines: Vec<String> = values.iter().map(|v| v.display_line()).collect();
            out.push_str(&lines.join("\r\n  "));
            if lines.is_empty() {
                out.push_str("(none)");
            }
            out.push_str("\r\n");
        }
        SettingKind::Unsupported => {
            out.push_str("Range, Units:\r\n  (unavailable — this setting could not be read)\r\n");
        }
    }

    out.push_str(&format!(
        "\r\nSubgroup / Setting GUIDs:\r\n  {} / {}\r\n\r\n",
        setting.subgroup, setting.guid
    ));

    if !defaults.is_empty() {
        let name_w = defaults
            .iter()
            .map(|r| r.name.chars().count())
            .max()
            .unwrap_or(0);
        let ac_w = defaults
            .iter()
            .map(|r| r.ac.chars().count())
            .max()
            .unwrap_or(0);
        out.push_str("Default value for schemes:\r\n");
        for row in defaults {
            let name_pad = " ".repeat(name_w.saturating_sub(row.name.chars().count()));
            let ac_pad = " ".repeat(ac_w.saturating_sub(row.ac.chars().count()));
            out.push_str(&format!("  {name_pad}{}:  AC={ac_pad}{}", row.name, row.ac));
            if is_mobile && let Some(dc) = &row.dc {
                out.push_str(&format!("  |  DC={dc}"));
            }
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
    }

    if setting.guid == wa_win::power::power_plan_type_guid() && overlays_exist {
        out.push_str(
            "-------------- This setting can toggle on/off the power slider UI (power overlays) for power schemes. --------------\r\n",
        );
        out.push_str(
            "Power overlays let Windows apply customized power settings only while the slider sits at a particular position.\r\n",
        );
        out.push_str(
            "The slider appears only when the Balanced plan (or a plan derived from it) is active; other schemes are not changed.\r\n",
        );
        out.push_str(
            "Four slider modes exist: Battery Saver (DC only), Better Battery, Better Performance (default) and Best Performance.\r\n",
        );
    }

    let _ = schemes;
    out
}

/// Locale-free validation summary for one pending edit against the setting.
pub fn pending_value_valid(setting: &Setting, value: u32) -> bool {
    match &setting.kind {
        SettingKind::Ranged {
            min,
            max,
            increment,
            ..
        } => {
            value >= *min
                && value <= *max
                && (*increment == 0 || (value - min).is_multiple_of(*increment))
        }
        SettingKind::Enum { values } => values.iter().any(|v| v.index == value),
        SettingKind::Unsupported => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PossibleValue;
    use wa_win::power::PowerGuid;

    #[test]
    fn formats_string_and_multistring_types() {
        let raw: Vec<u8> = "高性能\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(format_value(1, &raw), "高性能");
        assert_eq!(format_value(2, &raw), "高性能");
        assert_eq!(format_value(6, &raw), "高性能");
        // Without a terminator too.
        let bare: Vec<u8> = "abc".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(format_value(1, &bare), "abc");
        let multi: Vec<u8> = "one\0two\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(format_value(7, &multi), "one+two");
        let single: Vec<u8> = "solo\0\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(format_value(7, &single), "solo");
    }

    #[test]
    fn formats_binary_dword_big_endian_and_qword() {
        assert_eq!(format_value(3, &[1, 0, 255]), "01 00 FF");
        assert_eq!(format_value(4, &1u32.to_le_bytes()), "00000001");
        assert_eq!(format_value(4, &0x0000_0BB8u32.to_le_bytes()), "00000BB8");
        // Type 5 prints the stored bytes in order, concatenated without spaces.
        assert_eq!(format_value(5, &[0x00, 0x00, 0x01, 0x00]), "00000100");
        assert_eq!(
            format_value(11, &0x1122_3344_5566_7788u64.to_le_bytes()),
            "1122334455667788"
        );
        assert_eq!(format_value(4, &[1]), "00000001"); // short buffer padded
        assert_eq!(format_value(8, &[1, 2]), "");
        assert_eq!(format_value(0, &[]), "");
    }

    #[test]
    fn hetero_helpers_match_original_rules() {
        let guids = wa_win::power::hetero_threshold_guids();
        assert_eq!(guids.len(), 4);
        assert!(guids.iter().all(can_add_possible_values));
        assert!(!can_add_possible_values(
            &PowerGuid::parse("245d8541-3943-4422-b025-13a784f679b7").unwrap()
        ));
        assert_eq!(
            hetero_display_name(&[0x32, 0x3c, 0x46, 0x50]),
            "50,60,70,80"
        );
        assert_eq!(HETERO_DEFAULT_BYTES, [50, 60, 70, 80]);
    }

    #[test]
    fn possible_value_display_line_quotes_strings_only() {
        let s = PossibleValue {
            index: 0,
            name: "节能".into(),
            description: "desc".into(),
            reg_type: 1,
            raw: "低".encode_utf16().flat_map(u16::to_le_bytes).collect(),
        };
        assert_eq!(s.display_line(), "0 - '低' - 节能 - desc");
        let d = PossibleValue {
            index: 1,
            name: "100".into(),
            description: String::new(),
            reg_type: 4,
            raw: 100u32.to_le_bytes().to_vec(),
        };
        assert_eq!(d.display_line(), "1 - 00000064 - 100 - ");
        assert_eq!(d.option_label(), "00000064 · 100");
    }

    #[test]
    fn detail_text_ranged_matches_structure_and_aligns_defaults() {
        let setting = Setting {
            subgroup: PowerGuid::parse("7516b95f-f776-4464-8c53-06167f40cc99").unwrap(),
            subgroup_name: "显示器".into(),
            guid: PowerGuid::parse("3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e").unwrap(),
            name: "关闭显示器后".into(),
            description: "指定空闲多久后关闭显示器".into(),
            hidden: false,
            kind: SettingKind::Ranged {
                min: 0,
                max: 3600,
                increment: 60,
                units: Some("秒".into()),
            },
            initialized: true,
        };
        let schemes = vec![SchemeInfo {
            guid: PowerGuid::nil(),
            name: "平衡".into(),
            description: String::new(),
        }];
        let defaults = vec![SchemeDefaultRow {
            name: "平衡".into(),
            ac: "600".into(),
            dc: Some("300".into()),
        }];
        let text = build_detail_text(&setting, &schemes, &defaults, true, false);
        assert!(text.contains("Setting:\r\n  关闭显示器后\r\n"));
        assert!(text.contains("Range, Units:\r\n  0 .. 3600 秒 (step 60)\r\n"));
        assert!(text.contains("Subgroup / Setting GUIDs:\r\n  7516b95f-f776-4464-8c53-06167f40cc99 / 3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e\r\n"));
        assert!(text.contains("Default value for schemes:\r\n  平衡:  AC=600  |  DC=300\r\n"));
        // Without mobile, the DC suffix disappears.
        let desktop = build_detail_text(&setting, &schemes, &defaults, false, false);
        assert!(desktop.contains("平衡:  AC=600\r\n"));
        assert!(!desktop.contains("DC="));
        // Right alignment pads shorter names on the left.
        let rows = vec![
            SchemeDefaultRow {
                name: "平衡".into(),
                ac: "5".into(),
                dc: None,
            },
            SchemeDefaultRow {
                name: "高性能模式".into(),
                ac: "120".into(),
                dc: None,
            },
        ];
        let aligned = build_detail_text(&setting, &schemes, &rows, false, false);
        assert!(aligned.contains("     平衡:  AC=  5\r\n"));
        assert!(aligned.contains("  高性能模式:  AC=120\r\n"));
    }

    #[test]
    fn detail_text_enum_handles_unknown_index_and_overlay_note() {
        let setting = Setting {
            subgroup: PowerGuid::nil(),
            subgroup_name: "none".into(),
            guid: wa_win::power::power_plan_type_guid(),
            name: "电源计划类型".into(),
            description: "d".into(),
            hidden: false,
            kind: SettingKind::Enum {
                values: vec![PossibleValue {
                    index: 0,
                    name: "50,60,70,80".into(),
                    description: String::new(),
                    reg_type: 4,
                    raw: vec![50, 60, 70, 80],
                }],
            },
            initialized: true,
        };
        assert_eq!(setting.display_index(0), "50,60,70,80");
        assert_eq!(setting.display_index(5), "#5（未知）");
        let text = build_detail_text(&setting, &[], &[], false, true);
        assert!(text.contains(
            "Possible values (index - hexadecimal or string value - friendly name - descr):"
        ));
        assert!(text.contains("0 - 50463C32 - 50,60,70,80 - "));
        assert!(text.contains("power slider UI (power overlays)"));
        let no_overlay = build_detail_text(&setting, &[], &[], false, false);
        assert!(!no_overlay.contains("power slider UI"));
    }

    #[test]
    fn pending_value_valid_checks_all_kinds() {
        let ranged = Setting {
            subgroup: PowerGuid::nil(),
            subgroup_name: String::new(),
            guid: PowerGuid::nil(),
            name: String::new(),
            description: String::new(),
            hidden: false,
            kind: SettingKind::Ranged {
                min: 10,
                max: 30,
                increment: 10,
                units: None,
            },
            initialized: true,
        };
        assert!(pending_value_valid(&ranged, 10));
        assert!(pending_value_valid(&ranged, 30));
        assert!(!pending_value_valid(&ranged, 25));
        assert!(!pending_value_valid(&ranged, 0));
        let en = Setting {
            kind: SettingKind::Enum {
                values: vec![PossibleValue {
                    index: 3,
                    name: "x".into(),
                    description: String::new(),
                    reg_type: 4,
                    raw: vec![0, 0, 0, 0],
                }],
            },
            ..ranged.clone()
        };
        assert!(pending_value_valid(&en, 3));
        assert!(!pending_value_valid(&en, 4));
        let none = Setting {
            kind: SettingKind::Unsupported,
            ..ranged
        };
        assert!(!pending_value_valid(&none, 10));
    }
}
