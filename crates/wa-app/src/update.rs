//! Upstream GitHub Releases update checker (notification-only, no auto-download).
//!
//! Uses GitHub's public Atom web feed (`https://github.com/.../releases.atom`)
//! instead of `api.github.com` to completely avoid GitHub REST API IP rate limits
//! (60 req/hr) and 403 failures, while preserving the exact GitHub release notes
//! content rendered as GitHub-flavored Markdown.
//!
//! Strictly compares `MAJOR.MINOR.PATCH` semantic versions (e.g. `V 0.2.0`,
//! `v0.2.1`, `v0.3.0-preview`) and safely ignores legacy single-number RC tags
//! such as `v70-rc-preview`.

use std::cmp::Ordering;

pub const GITHUB_RELEASES_URL: &str = "https://github.com/XiaoQAQ10086/winatelier/releases";
pub const QUARK_PAN_URL: &str = "https://pan.quark.cn/s/b8e174b5bed7";
pub const BAIDU_PAN_URL: &str = "https://pan.baidu.com/s/1e9lt21o_cMXPqo5LqUy1vg?pwd=1234";
pub const BAIDU_PAN_PWD: &str = "1234";

const GITHUB_WEB_HOST: &str = "github.com";
const GITHUB_RELEASES_ATOM_PATH: &str = "/XiaoQAQ10086/winatelier/releases.atom";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub prerelease: bool,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            // Stable release outranks prerelease with the same MAJOR.MINOR.PATCH.
            .then_with(|| (!self.prerelease).cmp(&(!other.prerelease)))
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl SemVer {
    pub fn display_label(self) -> String {
        if self.prerelease {
            format!("V {}.{}.{} Preview", self.major, self.minor, self.patch)
        } else {
            format!("V {}.{}.{}", self.major, self.minor, self.patch)
        }
    }
}

/// Strictly parse semantic versions like `"V 0.2.0"`, `"v0.2.1-preview"`,
/// `"0.3.0"`. Returns `None` for non-semver legacy tags like `"v70-rc-preview"`.
pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix('V').or_else(|| s.strip_prefix('v')) {
        s = rest.trim_start();
    }
    // Extract leading token before whitespace (e.g. "0.2.0 Preview" -> "0.2.0", prerelease=true).
    let (core_token, trailing) = match s.find(char::is_whitespace) {
        Some(idx) => (&s[..idx], s[idx..].trim()),
        None => (s, ""),
    };
    let (num_part, dash_suffix) = match core_token.split_once('-') {
        Some((n, suf)) => (n, suf),
        None => (core_token, ""),
    };
    let mut parts = num_part.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let trailing_low = trailing.to_ascii_lowercase();
    let prerelease = !dash_suffix.is_empty()
        || trailing_low.contains("preview")
        || trailing_low.contains("beta")
        || trailing_low.contains("alpha")
        || trailing_low.contains("rc")
        || trailing.contains("预览")
        || trailing.contains("测试");
    Some(SemVer {
        major,
        minor,
        patch,
        prerelease,
    })
}

#[derive(Clone, Debug)]
pub struct UpdateRelease {
    pub tag_name: String,
    pub version_label: String,
    pub title: String,
    pub body_markdown: String,
    pub html_url: String,
    pub published_at: String,
    pub prerelease: bool,
}

#[derive(Clone, Debug)]
pub enum UpdateCheckOutcome {
    UpToDate { current: String },
    UpdateAvailable(UpdateRelease),
}

/// Decode standard XML/HTML character references (`&amp;`, `&lt;`, `&gt;`,
/// `&quot;`, `&apos;`, `&#39;`, `&nbsp;`, `&#NNN;`, `&#xHHH;`) safely.
pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';')
            && semi > 0
            && semi <= 12
        {
            let entity = &after[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn percent_decode_utf8(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push(((h << 4) | l) as u8);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn extract_tag_inner<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open_prefix = format!("<{tag}");
    let mut search = xml;
    let mut offset = 0usize;
    while let Some(pos) = search.find(&open_prefix) {
        let abs = offset + pos;
        let after_name = abs + open_prefix.len();
        let next_byte = xml.as_bytes().get(after_name).copied();
        if matches!(next_byte, Some(b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/')) {
            let gt_rel = xml[after_name..].find('>')?;
            let open_end = after_name + gt_rel;
            // Self-closing tag `<tag .../>` has no inner content.
            if open_end > 0 && xml.as_bytes()[open_end - 1] == b'/' {
                return Some("");
            }
            let body_start = open_end + 1;
            let close_pat = format!("</{tag}>");
            let body_end_rel = xml[body_start..].find(&close_pat)?;
            return Some(&xml[body_start..body_start + body_end_rel]);
        }
        offset = after_name;
        search = &xml[offset..];
    }
    None
}

fn extract_attr(tag_text: &str, attr_name: &str) -> Option<String> {
    let bytes = tag_text.as_bytes();
    let needle = format!("{attr_name}=");
    let mut i = 0usize;
    while i < bytes.len() {
        let rem = &tag_text[i..];
        let Some(pos) = rem.find(&needle) else {
            break;
        };
        let abs = i + pos;
        let boundary_ok = abs == 0 || matches!(bytes[abs - 1], b' ' | b'\t' | b'\r' | b'\n' | b'<');
        let val_start = abs + needle.len();
        if boundary_ok && val_start < bytes.len() {
            let quote = bytes[val_start];
            if quote == b'"' || quote == b'\'' {
                let rest = &tag_text[val_start + 1..];
                if let Some(end) = rest.find(quote as char) {
                    return Some(decode_html_entities(&rest[..end]));
                }
            }
        }
        i = val_start;
    }
    None
}

fn extract_link_href(entry_xml: &str) -> Option<String> {
    let mut rest = entry_xml;
    while let Some(pos) = rest.find("<link") {
        let after = &rest[pos..];
        let end = after.find('>')?;
        let tag = &after[..=end];
        if let Some(href) = extract_attr(tag, "href")
            && !href.is_empty()
        {
            return Some(href);
        }
        rest = &after[end + 1..];
    }
    None
}

fn parse_tag_name_and_attrs(raw_tag: &str) -> (String, &str, bool) {
    let trimmed = raw_tag.trim();
    let self_closing = trimmed.ends_with('/');
    let inner = trimmed.trim_end_matches('/').trim();
    let mut end = 0usize;
    for (idx, ch) in inner.char_indices() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == ':' {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    let name = inner[..end].to_ascii_lowercase();
    let attrs = inner[end..].trim();
    (name, attrs, self_closing)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListKind {
    Unordered,
    Ordered(usize),
}

/// Convert GitHub's server-rendered `<content type="html">` fragment back into
/// clean GitHub-flavored Markdown so `update_modal.rs` renders headings, nested
/// lists, task checkboxes, blockquotes/alerts, fenced/inline code, bold/italic/
/// strikethrough, links, and GFM tables identically to GitHub Releases.
pub fn github_html_to_markdown(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;

    let mut in_pre = false;
    let mut in_code = false;
    let mut quote_depth: usize = 0;
    let mut alert_div_stack: Vec<bool> = Vec::new();
    let mut skip_alert_title = false;
    let mut list_stack: Vec<ListKind> = Vec::new();
    let mut anchor_stack: Vec<(String, usize)> = Vec::new();

    // Table buffering state
    let mut in_table = false;
    let mut table_rows: Vec<(bool, Vec<String>)> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_row_is_header = false;
    let mut in_cell = false;
    let mut cell_buf = String::new();

    let push_target = |in_cell: bool, cell_buf: &mut String, out: &mut String, s: &str| {
        if in_cell {
            cell_buf.push_str(s);
        } else {
            out.push_str(s);
        }
    };

    let ensure_line_start = |out: &mut String, quote_depth: usize, blank: bool| {
        if out.is_empty() {
            for _ in 0..quote_depth {
                out.push_str("> ");
            }
            return;
        }
        if !out.ends_with('\n') {
            out.push('\n');
        }
        if blank && !out.ends_with("\n\n") && quote_depth == 0 {
            out.push('\n');
        }
        for _ in 0..quote_depth {
            out.push_str("> ");
        }
    };

    while !rest.is_empty() {
        if let Some(lt) = rest.find('<') {
            if lt > 0 && !skip_alert_title {
                let text = decode_html_entities(&rest[..lt]);
                if in_pre {
                    push_target(in_cell, &mut cell_buf, &mut out, &text);
                } else {
                    let collapsed = collapse_inline_ws(&text);
                    let to_push = if !in_cell
                        && (out.ends_with('\n') || out.ends_with(' ') || out.is_empty())
                    {
                        collapsed.strip_prefix(' ').unwrap_or(&collapsed)
                    } else {
                        collapsed.as_str()
                    };
                    if !to_push.is_empty() {
                        push_target(in_cell, &mut cell_buf, &mut out, to_push);
                    }
                }
            }
            let after_lt = &rest[lt + 1..];
            // HTML comment `<!-- ... -->`
            if let Some(c_rest) = after_lt.strip_prefix("!--") {
                if let Some(end) = c_rest.find("-->") {
                    rest = &c_rest[end + 3..];
                } else {
                    break;
                }
                continue;
            }
            let Some(gt) = after_lt.find('>') else {
                break;
            };
            let raw_tag = &after_lt[..gt];
            rest = &after_lt[gt + 1..];

            let is_close = raw_tag.trim_start().starts_with('/');
            let tag_body = raw_tag.trim_start().trim_start_matches('/');
            let (tag, attrs, _self_closing) = parse_tag_name_and_attrs(tag_body);

            if is_close {
                match tag.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        if !in_cell {
                            out.push_str("\n\n");
                        }
                    }
                    "p" => {
                        if skip_alert_title {
                            skip_alert_title = false;
                        } else if !in_cell {
                            if list_stack.is_empty() {
                                out.push('\n');
                                if quote_depth == 0 {
                                    out.push('\n');
                                }
                            } else if !out.ends_with('\n') {
                                out.push('\n');
                            }
                        }
                    }
                    "div" => {
                        if let Some(was_alert) = alert_div_stack.pop()
                            && was_alert
                        {
                            quote_depth = quote_depth.saturating_sub(1);
                            if !out.ends_with('\n') {
                                out.push('\n');
                            }
                            out.push('\n');
                        }
                    }
                    "blockquote" => {
                        quote_depth = quote_depth.saturating_sub(1);
                        if !out.ends_with('\n') {
                            out.push('\n');
                        }
                        out.push('\n');
                    }
                    "ul" | "ol" => {
                        list_stack.pop();
                        if list_stack.is_empty() && !out.ends_with("\n\n") {
                            if !out.ends_with('\n') {
                                out.push('\n');
                            }
                            out.push('\n');
                        }
                    }
                    "li" => {
                        if !out.ends_with('\n') {
                            out.push('\n');
                        }
                    }
                    "pre" => {
                        in_pre = false;
                        if !out.ends_with('\n') {
                            out.push('\n');
                        }
                        out.push_str("```\n\n");
                    }
                    "code" => {
                        if in_code && !in_pre {
                            push_target(in_cell, &mut cell_buf, &mut out, "`");
                        }
                        in_code = false;
                    }
                    "strong" | "b" => {
                        push_target(in_cell, &mut cell_buf, &mut out, "**");
                    }
                    "em" | "i" => {
                        push_target(in_cell, &mut cell_buf, &mut out, "*");
                    }
                    "del" | "s" => {
                        push_target(in_cell, &mut cell_buf, &mut out, "~~");
                    }
                    "a" => {
                        if let Some((href, start_len)) = anchor_stack.pop()
                            && !href.is_empty()
                        {
                            let buf = if in_cell { &mut cell_buf } else { &mut out };
                            if buf.len() >= start_len {
                                let label = buf[start_len..].trim().to_string();
                                if !label.is_empty() && label != href {
                                    buf.truncate(start_len);
                                    buf.push('[');
                                    buf.push_str(&label);
                                    buf.push_str("](");
                                    buf.push_str(&href);
                                    buf.push(')');
                                }
                            }
                        }
                    }
                    "th" | "td" if in_table && in_cell => {
                        in_cell = false;
                        let cleaned = cell_buf.trim().replace('\n', " ").replace('|', "\\|");
                        current_row.push(cleaned);
                        cell_buf.clear();
                    }
                    "tr" if in_table && !current_row.is_empty() => {
                        table_rows.push((current_row_is_header, std::mem::take(&mut current_row)));
                        current_row_is_header = false;
                    }
                    "table" if in_table => {
                        in_table = false;
                        emit_markdown_table(&mut out, &table_rows);
                        table_rows.clear();
                    }
                    _ => {}
                }
            } else {
                match tag.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        let level = tag.as_bytes()[1].saturating_sub(b'0').clamp(1, 6) as usize;
                        ensure_line_start(&mut out, quote_depth, true);
                        for _ in 0..level {
                            out.push('#');
                        }
                        out.push(' ');
                    }
                    "p" => {
                        let class_attr = extract_attr(attrs, "class").unwrap_or_default();
                        if class_attr.contains("markdown-alert-title") {
                            skip_alert_title = true;
                        } else if !in_cell && list_stack.is_empty() {
                            ensure_line_start(&mut out, quote_depth, false);
                        }
                    }
                    "div" => {
                        let class_attr = extract_attr(attrs, "class").unwrap_or_default();
                        let alert_marker = if class_attr.contains("markdown-alert-warning") {
                            Some("[!WARNING]")
                        } else if class_attr.contains("markdown-alert-caution") {
                            Some("[!CAUTION]")
                        } else if class_attr.contains("markdown-alert-important") {
                            Some("[!IMPORTANT]")
                        } else if class_attr.contains("markdown-alert-tip") {
                            Some("[!TIP]")
                        } else if class_attr.contains("markdown-alert-note") {
                            Some("[!NOTE]")
                        } else {
                            None
                        };
                        if let Some(marker) = alert_marker {
                            alert_div_stack.push(true);
                            quote_depth += 1;
                            ensure_line_start(&mut out, quote_depth, true);
                            out.push_str(marker);
                            out.push('\n');
                        } else {
                            alert_div_stack.push(false);
                        }
                    }
                    "blockquote" => {
                        quote_depth += 1;
                        ensure_line_start(&mut out, quote_depth, true);
                    }
                    "hr" => {
                        ensure_line_start(&mut out, quote_depth, true);
                        out.push_str("---\n\n");
                    }
                    "br" => {
                        if in_cell {
                            cell_buf.push(' ');
                        } else {
                            out.push('\n');
                            for _ in 0..quote_depth {
                                out.push_str("> ");
                            }
                        }
                    }
                    "ul" => {
                        if !list_stack.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        list_stack.push(ListKind::Unordered);
                    }
                    "ol" => {
                        if !list_stack.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        let start = extract_attr(attrs, "start")
                            .and_then(|s| s.parse::<usize>().ok())
                            .unwrap_or(1);
                        list_stack.push(ListKind::Ordered(start));
                    }
                    "li" => {
                        let depth = list_stack.len().saturating_sub(1);
                        if !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        for _ in 0..quote_depth {
                            out.push_str("> ");
                        }
                        for _ in 0..(depth * 2) {
                            out.push(' ');
                        }
                        match list_stack.last_mut() {
                            Some(ListKind::Ordered(n)) => {
                                out.push_str(&format!("{n}. "));
                                *n += 1;
                            }
                            _ => {
                                out.push_str("- ");
                            }
                        }
                    }
                    "input" => {
                        let ty = extract_attr(attrs, "type").unwrap_or_default();
                        if ty.eq_ignore_ascii_case("checkbox") {
                            let low = attrs.to_ascii_lowercase();
                            let checked = low.contains("checked");
                            let mark = if checked { "[x] " } else { "[ ] " };
                            push_target(in_cell, &mut cell_buf, &mut out, mark);
                        }
                    }
                    "pre" => {
                        in_pre = true;
                        ensure_line_start(&mut out, quote_depth, true);
                        out.push_str("```\n");
                    }
                    "code" => {
                        in_code = true;
                        if !in_pre {
                            push_target(in_cell, &mut cell_buf, &mut out, "`");
                        }
                    }
                    "strong" | "b" => {
                        push_target(in_cell, &mut cell_buf, &mut out, "**");
                    }
                    "em" | "i" => {
                        push_target(in_cell, &mut cell_buf, &mut out, "*");
                    }
                    "del" | "s" => {
                        push_target(in_cell, &mut cell_buf, &mut out, "~~");
                    }
                    "a" => {
                        let href = extract_attr(attrs, "href").unwrap_or_default();
                        let start_len = if in_cell { cell_buf.len() } else { out.len() };
                        anchor_stack.push((href, start_len));
                    }
                    "table" => {
                        in_table = true;
                        table_rows.clear();
                        current_row.clear();
                        current_row_is_header = false;
                    }
                    "tr" if in_table => {
                        current_row.clear();
                        current_row_is_header = false;
                    }
                    "th" if in_table => {
                        current_row_is_header = true;
                        in_cell = true;
                        cell_buf.clear();
                    }
                    "td" if in_table => {
                        in_cell = true;
                        cell_buf.clear();
                    }
                    _ => {}
                }
            }
        } else {
            if !skip_alert_title {
                let text = decode_html_entities(rest);
                if in_pre {
                    push_target(in_cell, &mut cell_buf, &mut out, &text);
                } else {
                    let collapsed = collapse_inline_ws(&text);
                    push_target(in_cell, &mut cell_buf, &mut out, &collapsed);
                }
            }
            break;
        }
    }

    normalize_markdown_spacing(&out)
}

fn collapse_inline_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

fn emit_markdown_table(out: &mut String, rows: &[(bool, Vec<String>)]) {
    if rows.is_empty() {
        return;
    }
    let cols = rows.iter().map(|(_, r)| r.len()).max().unwrap_or(0);
    if cols == 0 {
        return;
    }
    if !out.is_empty() && !out.ends_with("\n\n") {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    for (idx, (_, cells)) in rows.iter().enumerate() {
        out.push('|');
        for c in 0..cols {
            let text = cells.get(c).map(String::as_str).unwrap_or("");
            out.push(' ');
            out.push_str(text);
            out.push_str(" |");
        }
        out.push('\n');
        if idx == 0 {
            out.push('|');
            for _ in 0..cols {
                out.push_str(" --- |");
            }
            out.push('\n');
        }
    }
    out.push('\n');
}

fn normalize_markdown_spacing(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut in_fence = false;
    let mut blank_run = 0usize;
    for line in raw.replace("\r\n", "\n").lines() {
        let trimmed = line.trim_end();
        if trimmed.trim_start().starts_with("```") {
            in_fence = !in_fence;
            blank_run = 0;
            lines.push(trimmed.to_string());
            continue;
        }
        if in_fence {
            lines.push(line.to_string());
            continue;
        }
        if trimmed.is_empty() || trimmed == ">" {
            blank_run += 1;
            if blank_run <= 1 && !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            blank_run = 0;
            lines.push(trimmed.to_string());
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines.join("\n")
}

struct AtomReleaseEntry {
    tag_name: String,
    title: String,
    body_markdown: String,
    html_url: String,
    published_at: String,
    prerelease: bool,
}

fn parse_atom_entries(atom_xml: &str) -> Vec<AtomReleaseEntry> {
    let mut entries = Vec::new();
    let mut rest = atom_xml;
    while let Some(start) = rest.find("<entry>") {
        let after_start = &rest[start + 7..];
        let Some(end) = after_start.find("</entry>") else {
            break;
        };
        let block = &after_start[..end];
        rest = &after_start[end + 8..];

        let html_url = extract_link_href(block).unwrap_or_else(|| GITHUB_RELEASES_URL.to_string());
        let id_raw = extract_tag_inner(block, "id")
            .map(decode_html_entities)
            .unwrap_or_default();

        let tag_name = if let Some((_, tail)) = html_url.split_once("/releases/tag/") {
            let clean = tail.split(['?', '#']).next().unwrap_or(tail);
            percent_decode_utf8(clean)
        } else if let Some((_, tail)) = id_raw.rsplit_once('/') {
            tail.trim().to_string()
        } else {
            String::new()
        };

        let title = extract_tag_inner(block, "title")
            .map(|s| decode_html_entities(s.trim()))
            .unwrap_or_default();

        let updated_raw = extract_tag_inner(block, "updated")
            .map(str::trim)
            .unwrap_or("");
        let published_at = if updated_raw.len() >= 10 && updated_raw.is_char_boundary(10) {
            updated_raw[..10].to_string()
        } else {
            updated_raw.to_string()
        };

        let content_raw = extract_tag_inner(block, "content").unwrap_or("").trim();
        let content_html = if let Some(inner) = content_raw
            .strip_prefix("<![CDATA[")
            .and_then(|s| s.strip_suffix("]]>"))
        {
            inner.to_string()
        } else {
            decode_html_entities(content_raw)
        };
        let body_markdown = github_html_to_markdown(&content_html);

        let tag_low = tag_name.to_ascii_lowercase();
        let title_low = title.to_ascii_lowercase();
        let prerelease = tag_low.contains("preview")
            || tag_low.contains("beta")
            || tag_low.contains("alpha")
            || tag_low.contains("rc")
            || title_low.contains("preview")
            || title_low.contains("beta")
            || title_low.contains("alpha")
            || title_low.contains("rc")
            || title.contains("预览")
            || title.contains("测试");

        entries.push(AtomReleaseEntry {
            tag_name,
            title,
            body_markdown,
            html_url,
            published_at,
            prerelease,
        });
    }
    entries
}

pub fn evaluate_releases_atom(
    current_version: &str,
    atom_xml: &str,
) -> Result<UpdateCheckOutcome, String> {
    let current = parse_semver(current_version)
        .ok_or_else(|| format!("当前版本号格式无效：{current_version}"))?;
    if !atom_xml.contains("<feed") {
        return Err("上游更新源返回格式无效（非 Atom 订阅文档）".to_string());
    }

    let entries = parse_atom_entries(atom_xml);
    let mut best: Option<(SemVer, AtomReleaseEntry)> = None;
    for entry in entries {
        let Some(mut sv) = parse_semver(&entry.tag_name).or_else(|| parse_semver(&entry.title))
        else {
            continue;
        };
        if entry.prerelease {
            sv.prerelease = true;
        }
        if best.as_ref().is_none_or(|(b, _)| sv > *b) {
            best = Some((sv, entry));
        }
    }

    if let Some((sv, rel)) = best
        && sv > current
    {
        let title = if rel.title.trim().is_empty() {
            sv.display_label()
        } else {
            rel.title.trim().to_string()
        };
        let html_url = if rel.html_url.trim().is_empty() {
            GITHUB_RELEASES_URL.to_string()
        } else {
            rel.html_url
        };
        return Ok(UpdateCheckOutcome::UpdateAvailable(UpdateRelease {
            tag_name: rel.tag_name,
            version_label: sv.display_label(),
            title,
            body_markdown: rel.body_markdown,
            html_url,
            published_at: rel.published_at,
            prerelease: rel.prerelease || sv.prerelease,
        }));
    }

    Ok(UpdateCheckOutcome::UpToDate {
        current: current_version.to_string(),
    })
}

/// Query GitHub's public `releases.atom` feed (zero GitHub API rate limit) for
/// a newer semantic version than [`crate::APP_VERSION`].
pub fn check_for_updates() -> Result<UpdateCheckOutcome, String> {
    let ua = format!("WinAtelier/{}", crate::APP_VERSION.replace(' ', ""));
    let headers = "Accept: application/atom+xml, application/xml;q=0.9, */*;q=0.8\r\n";
    let body = wa_win::http::https_get_utf8(
        GITHUB_WEB_HOST,
        GITHUB_RELEASES_ATOM_PATH,
        &ua,
        headers,
        8000,
    )?;
    evaluate_releases_atom(crate::APP_VERSION, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parses_v_space_and_ignores_legacy_rc_tags() {
        let cur = parse_semver("V 0.2.0").unwrap();
        assert_eq!(cur.major, 0);
        assert_eq!(cur.minor, 2);
        assert_eq!(cur.patch, 0);
        assert!(!cur.prerelease);

        let next_pre = parse_semver("v0.2.1-preview").unwrap();
        let next_stable = parse_semver("V 0.2.1").unwrap();
        assert!(cur < next_pre);
        assert!(next_pre < next_stable);

        // Legacy tag must be ignored rather than parsed as 70.0.0.
        assert!(parse_semver("v70-rc-preview").is_none());
    }

    #[test]
    fn evaluates_github_releases_atom_and_converts_html_to_markdown() {
        let sample = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Release notes from winatelier</title>
  <entry>
    <id>tag:github.com,2008:Repository/1500185952/v70-rc-preview</id>
    <updated>2026-12-27T03:34:01Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/XiaoQAQ10086/winatelier/releases/tag/v70-rc-preview"/>
    <title>WinAtelier v70-rc Preview（预览测试版）</title>
    <content type="html">&lt;p&gt;legacy&lt;/p&gt;</content>
  </entry>
  <entry>
    <id>tag:github.com,2008:Repository/1500185952/v0.3.0</id>
    <updated>2027-01-03T10:20:30Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/XiaoQAQ10086/winatelier/releases/tag/v0.3.0"/>
    <title>WinAtelier V 0.3.0</title>
    <content type="html">&lt;div class=&quot;markdown-alert markdown-alert-warning&quot;&gt;&lt;p class=&quot;markdown-alert-title&quot;&gt;Warning&lt;/p&gt;&lt;p&gt;注意备份配置&lt;/p&gt;&lt;/div&gt;
&lt;h2&gt;&lt;g-emoji alias=&quot;sparkles&quot;&gt;✨&lt;/g-emoji&gt; 核心更新&lt;/h2&gt;
&lt;ul&gt;
&lt;li&gt;&lt;strong&gt;检查更新&lt;/strong&gt;：切换到 &lt;code&gt;releases.atom&lt;/code&gt;，彻底告别 &lt;del&gt;API 限流&lt;/del&gt;，支持 &lt;em&gt;完整&lt;/em&gt; &lt;a href=&quot;https://github.com/XiaoQAQ10086/winatelier&quot;&gt;GitHub 仓库&lt;/a&gt;
&lt;ul&gt;
&lt;li&gt;&lt;input type=&quot;checkbox&quot; checked=&quot;&quot; disabled=&quot;&quot;&gt; 支持嵌套列表与复选框&lt;/li&gt;
&lt;/ul&gt;
&lt;/li&gt;
&lt;/ul&gt;
&lt;table&gt;&lt;thead&gt;&lt;tr&gt;&lt;th&gt;渠道&lt;/th&gt;&lt;th&gt;提取码&lt;/th&gt;&lt;/tr&gt;&lt;/thead&gt;&lt;tbody&gt;&lt;tr&gt;&lt;td&gt;百度网盘&lt;/td&gt;&lt;td&gt;1234&lt;/td&gt;&lt;/tr&gt;&lt;/tbody&gt;&lt;/table&gt;
&lt;pre&gt;&lt;code&gt;winatelier.exe --minimized&lt;/code&gt;&lt;/pre&gt;</content>
  </entry>
</feed>"#;

        let out = evaluate_releases_atom("V 0.2.0", sample).unwrap();
        match out {
            UpdateCheckOutcome::UpdateAvailable(r) => {
                assert_eq!(r.tag_name, "v0.3.0");
                assert_eq!(r.version_label, "V 0.3.0");
                assert_eq!(r.published_at, "2027-01-03");
                assert!(!r.prerelease);
                assert!(
                    r.body_markdown.contains("> [!WARNING]"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("注意备份配置"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("## ✨ 核心更新"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("**检查更新**"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("`releases.atom`"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("~~API 限流~~"),
                    "{}",
                    r.body_markdown
                );
                assert!(r.body_markdown.contains("*完整*"), "{}", r.body_markdown);
                assert!(
                    r.body_markdown
                        .contains("[GitHub 仓库](https://github.com/XiaoQAQ10086/winatelier)"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("  - [x] 支持嵌套列表与复选框"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("| 渠道 | 提取码 |"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown.contains("| 百度网盘 | 1234 |"),
                    "{}",
                    r.body_markdown
                );
                assert!(
                    r.body_markdown
                        .contains("```\nwinatelier.exe --minimized\n```"),
                    "{}",
                    r.body_markdown
                );
            }
            UpdateCheckOutcome::UpToDate { .. } => panic!("expected update available"),
        }

        let legacy_only = r#"<feed><entry><id>tag:github.com,2008:Repository/1/v70-rc-preview</id><link href="https://github.com/x/y/releases/tag/v70-rc-preview"/><title>Legacy</title></entry></feed>"#;
        assert!(matches!(
            evaluate_releases_atom("V 0.2.0", legacy_only).unwrap(),
            UpdateCheckOutcome::UpToDate { .. }
        ));
    }

    #[test]
    fn prerelease_ranks_below_stable_of_same_version() {
        let atom = r#"<feed>
            <entry><link href="https://github.com/a/b/releases/tag/v0.3.0-preview"/><title>V 0.3.0 Preview</title></entry>
            <entry><link href="https://github.com/a/b/releases/tag/v0.3.0"/><title>V 0.3.0</title></entry>
        </feed>"#;
        let out = evaluate_releases_atom("V 0.2.0", atom).unwrap();
        match out {
            UpdateCheckOutcome::UpdateAvailable(r) => {
                assert_eq!(r.version_label, "V 0.3.0");
                assert!(!r.prerelease);
            }
            _ => panic!("expected stable 0.3.0"),
        }
    }
}
