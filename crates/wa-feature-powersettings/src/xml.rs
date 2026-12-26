//! XML export / import compatible with PowerSettingsExplorer's format:
//!
//! ```xml
//! <?xml version="1.0" encoding="utf-8"?>
//! <root>
//!   <subgroup guid="…">
//!     <setting guid="…" name="…">
//!       <acindex scheme="…" value="1" />
//!       …
//!       <dcindex scheme="…" value="1" />
//!     </setting>
//!   </subgroup>
//! </root>
//! ```
//!
//! Export reproduces the original layout (2-space indent, `acindex` block then
//! `dcindex` block per setting, schemes followed by overlays). Import skips
//! malformed `guid` / `scheme` / `value` attributes with a warning, exactly
//! like `Guid.TryParse` / `uint.TryParse` in the original; strict validation of
//! whether the GUIDs exist on this machine is done by the service.

use wa_win::power::PowerGuid;

use crate::model::Channel;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlSetting {
    pub guid: PowerGuid,
    pub name: String,
    /// `(scheme_or_overlay, AC index)` in display order.
    pub ac: Vec<(PowerGuid, u32)>,
    pub dc: Vec<(PowerGuid, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlGroup {
    pub subgroup: PowerGuid,
    pub settings: Vec<XmlSetting>,
}

/// One write request parsed from an import file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportEntry {
    pub subgroup: PowerGuid,
    pub setting: PowerGuid,
    pub scheme: PowerGuid,
    pub channel: Channel,
    pub value: u32,
}

/// Result of parsing an import document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedImport {
    pub entries: Vec<ImportEntry>,
    pub warnings: Vec<String>,
}

fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0 forbids most C0 control characters even as entities.
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Build the export document text (CRLF line endings, UTF-8, no BOM).
pub fn build_xml(groups: &[XmlGroup]) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n");
    out.push_str("<root>\r\n");
    for group in groups {
        out.push_str(&format!("  <subgroup guid=\"{}\">\r\n", group.subgroup));
        for setting in &group.settings {
            out.push_str(&format!(
                "    <setting guid=\"{}\" name=\"{}\">\r\n",
                setting.guid,
                escape_attr(&setting.name)
            ));
            for (scheme, value) in &setting.ac {
                out.push_str(&format!(
                    "      <acindex scheme=\"{scheme}\" value=\"{value}\" />\r\n"
                ));
            }
            for (scheme, value) in &setting.dc {
                out.push_str(&format!(
                    "      <dcindex scheme=\"{scheme}\" value=\"{value}\" />\r\n"
                ));
            }
            out.push_str("    </setting>\r\n");
        }
        out.push_str("  </subgroup>\r\n");
    }
    out.push_str("</root>\r\n");
    out
}

/// Parse an import document. Never fails on bad entries — they are skipped
/// with a human-readable warning; only malformed XML returns `Err`.
pub fn parse_xml(text: &str) -> Result<ParsedImport, String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("XML 解析失败：{e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "root" {
        return Err(format!(
            "XML 根元素应为 <root>，实际为 <{}>",
            root.tag_name().name()
        ));
    }
    let mut parsed = ParsedImport::default();
    let mut skipped = 0usize;
    for subgroup in root.children().filter(|n| n.is_element()) {
        if subgroup.tag_name().name() != "subgroup" {
            continue;
        }
        let Some(sg_guid) = subgroup.attribute("guid").and_then(PowerGuid::parse) else {
            skipped += 1;
            continue;
        };
        for setting in subgroup.children().filter(|n| n.is_element()) {
            if setting.tag_name().name() != "setting" {
                continue;
            }
            let Some(st_guid) = setting.attribute("guid").and_then(PowerGuid::parse) else {
                skipped += 1;
                continue;
            };
            for element in setting.children().filter(|n| n.is_element()) {
                let (channel, tag) = match element.tag_name().name() {
                    "acindex" => (Channel::Ac, "acindex"),
                    "dcindex" => (Channel::Dc, "dcindex"),
                    _ => continue,
                };
                let scheme = element.attribute("scheme").and_then(PowerGuid::parse);
                let value = element
                    .attribute("value")
                    .and_then(|v| v.trim().parse::<u32>().ok());
                match (scheme, value) {
                    (Some(scheme), Some(value)) => parsed.entries.push(ImportEntry {
                        subgroup: sg_guid,
                        setting: st_guid,
                        scheme,
                        channel,
                        value,
                    }),
                    _ => {
                        skipped += 1;
                        let _ = tag;
                    }
                }
            }
        }
    }
    if skipped > 0 {
        parsed
            .warnings
            .push(format!("已跳过 {skipped} 条无效的 GUID 或数值属性"));
    }
    Ok(parsed)
}

/// Serialise parsed entries back into the canonical export layout (used by
/// tests and by the "loose import" preview).
pub fn entries_to_groups(entries: &[ImportEntry]) -> Vec<XmlGroup> {
    let mut groups: Vec<XmlGroup> = Vec::new();
    for entry in entries {
        let gi = match groups.iter().position(|g| g.subgroup == entry.subgroup) {
            Some(i) => i,
            None => {
                groups.push(XmlGroup {
                    subgroup: entry.subgroup,
                    settings: Vec::new(),
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[gi];
        let si = match group.settings.iter().position(|s| s.guid == entry.setting) {
            Some(i) => i,
            None => {
                group.settings.push(XmlSetting {
                    guid: entry.setting,
                    name: String::new(),
                    ac: Vec::new(),
                    dc: Vec::new(),
                });
                group.settings.len() - 1
            }
        };
        let setting = &mut group.settings[si];
        let list = match entry.channel {
            Channel::Ac => &mut setting.ac,
            Channel::Dc => &mut setting.dc,
        };
        if let Some(existing) = list.iter_mut().find(|(s, _)| *s == entry.scheme) {
            existing.1 = entry.value;
        } else {
            list.push((entry.scheme, entry.value));
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(s: &str) -> PowerGuid {
        PowerGuid::parse(s).unwrap()
    }

    #[test]
    fn export_has_original_structure_and_indent() {
        let sg = g("7516b95f-f776-4464-8c53-06167f40cc99");
        let st = g("29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        let s1 = g("381b4222-f694-41f0-9685-ff5bb260df2e");
        let s2 = g("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c");
        let xml = build_xml(&[XmlGroup {
            subgroup: sg,
            settings: vec![XmlSetting {
                guid: st,
                name: "显示 & <关闭> \"屏幕\"".into(),
                ac: vec![(s1, 1), (s2, 0)],
                dc: vec![(s1, 2)],
            }],
        }]);
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<root>\r\n"));
        assert!(xml.contains(&format!("  <subgroup guid=\"{sg}\">\r\n")));
        assert!(xml.contains(
            "    <setting guid=\"29f6c1db-86da-48c5-9fdb-f2b67b1f44da\" name=\"显示 &amp; &lt;关闭&gt; &quot;屏幕&quot;\">\r\n"
        ));
        assert!(xml.contains(&format!(
            "      <acindex scheme=\"{s1}\" value=\"1\" />\r\n"
        )));
        // All acindex lines come before the dcindex lines.
        let pos_ac = xml.find("<acindex").unwrap();
        let pos_dc = xml.find("<dcindex").unwrap();
        assert!(pos_ac < pos_dc);
        assert!(xml.ends_with("  </subgroup>\r\n</root>\r\n"));
        // Escaped attribute round-trips through the parser.
        let parsed = parse_xml(&xml).unwrap();
        assert_eq!(parsed.entries.len(), 3);
        assert!(parsed.warnings.is_empty());
    }

    #[test]
    fn parse_skips_invalid_entries_with_warning() {
        let text = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <subgroup guid="not-a-guid">
    <setting guid="b000397d-9b0b-483d-98c9-692a6060cfbf">
      <acindex scheme="381b4222-f694-41f0-9685-ff5bb260df2e" value="1" />
    </setting>
  </subgroup>
  <subgroup guid="7516b95f-f776-4464-8c53-06167f40cc99">
    <setting guid="bad">
      <acindex scheme="381b4222-f694-41f0-9685-ff5bb260df2e" value="1" />
    </setting>
    <setting guid="29f6c1db-86da-48c5-9fdb-f2b67b1f44da">
      <acindex scheme="bad" value="1" />
      <acindex scheme="381b4222-f694-41f0-9685-ff5bb260df2e" value="-3" />
      <acindex scheme="381b4222-f694-41f0-9685-ff5bb260df2e" value="5" />
      <dcindex scheme="8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" value="4294967295" />
    </setting>
  </subgroup>
  <other />
</root>"#;
        let parsed = parse_xml(text).unwrap();
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].channel, Channel::Ac);
        assert_eq!(parsed.entries[0].value, 5);
        assert_eq!(parsed.entries[1].channel, Channel::Dc);
        assert_eq!(parsed.entries[1].value, u32::MAX);
        assert_eq!(parsed.warnings.len(), 1);
        assert!(parsed.warnings[0].contains("4"));
    }

    #[test]
    fn parse_rejects_non_root_document_and_bad_xml() {
        assert!(parse_xml("<settings><a/></settings>").is_err());
        assert!(parse_xml("<root><subgroup>").is_err());
        let empty = parse_xml("<root></root>").unwrap();
        assert!(empty.entries.is_empty());
        assert!(empty.warnings.is_empty());
    }

    #[test]
    fn export_import_roundtrip_preserves_entries() {
        let sg = g("54533251-82be-4824-96c1-47b60b740d00");
        let st = g("893dee8e-2bef-41e0-89c6-b55d0929964c");
        let mut entries = Vec::new();
        for i in 0..10u32 {
            // One distinct scheme per entry so the roundtrip keeps all of them.
            let scheme = g(&format!("{i:08x}-0000-0000-0000-000000000000"));
            entries.push(ImportEntry {
                subgroup: sg,
                setting: st,
                scheme,
                channel: if i % 3 == 0 { Channel::Dc } else { Channel::Ac },
                value: i,
            });
        }
        let groups = entries_to_groups(&entries);
        let xml = build_xml(&groups);
        let back = parse_xml(&xml).unwrap();
        assert_eq!(back.entries.len(), 10);
        // Last write for each (scheme, setting, channel) wins in the model.
        let ac: Vec<u32> = back
            .entries
            .iter()
            .filter(|e| e.channel == Channel::Ac)
            .map(|e| e.value)
            .collect();
        assert!(ac.contains(&8));
    }
}
