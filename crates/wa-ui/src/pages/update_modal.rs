//! Upstream GitHub Releases update notification modal with full GitHub
//! Markdown block & inline rendering (notification-only, no auto-download).

use std::ops::Range;

use gpui_kit::component::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::{
    BAIDU_PAN_URL, GITHUB_RELEASES_URL, QUARK_PAN_URL, UpdateCheckOutcome, UpdateRelease,
    check_for_updates,
};

use crate::WinAtelierApp;
use crate::i18n::tr;
use crate::icons::{Glyph, brand_mark, icon, spring_sheet};
use crate::theme::{Palette, modal_scrim, modal_shadows, pal, subtle_press_bg, with_alpha};
use crate::widgets::{action_button, divider, pill};

pub struct UpdateUiState {
    pub checking: bool,
    pub status_text: Option<String>,
    pub release: Option<UpdateRelease>,
    pub modal_open: bool,
    pub modal_gen: u64,
    pub scroll: ScrollHandle,
}

impl UpdateUiState {
    pub fn new() -> Self {
        Self {
            checking: false,
            status_text: None,
            release: None,
            modal_open: false,
            modal_gen: 0,
            scroll: ScrollHandle::new(),
        }
    }
}

/// Parse inline Markdown (`**bold**`, `__bold__`, `*italic*`, `~~strike~~`,
/// `` `code` ``, `[label](url)`) into plain UTF-8 text plus GPUI byte-range
/// `HighlightStyle` runs so `StyledText` wraps naturally across the modal width
/// without breaking CJK lines.
fn parse_inline_markdown_parts(
    src: &str,
    p: &Palette,
) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let mut out = String::with_capacity(src.len());
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        // Inline code: `...`
        if bytes[i] == b'`'
            && let Some(rel_end) = src[i + 1..].find('`')
        {
            let code = &src[i + 1..i + 1 + rel_end];
            if !code.is_empty() {
                let start = out.len();
                out.push(' ');
                out.push_str(code);
                out.push(' ');
                let end = out.len();
                highlights.push((
                    start..end,
                    HighlightStyle {
                        color: Some(p.accent),
                        background_color: Some(p.accent_tint),
                        ..Default::default()
                    },
                ));
                i += rel_end + 2;
                continue;
            }
        }

        // Strikethrough: ~~...~~
        if i + 1 < bytes.len()
            && bytes[i] == b'~'
            && bytes[i + 1] == b'~'
            && let Some(rel_end) = src[i + 2..].find("~~")
        {
            let inner = &src[i + 2..i + 2 + rel_end];
            if !inner.is_empty() {
                let start = out.len();
                out.push_str(inner);
                let end = out.len();
                highlights.push((
                    start..end,
                    HighlightStyle {
                        color: Some(p.muted),
                        strikethrough: Some(StrikethroughStyle {
                            thickness: px(1.),
                            color: Some(p.muted),
                        }),
                        ..Default::default()
                    },
                ));
                i += rel_end + 4;
                continue;
            }
        }

        // Bold: **...** or __...__
        if i + 1 < bytes.len()
            && ((bytes[i] == b'*' && bytes[i + 1] == b'*')
                || (bytes[i] == b'_' && bytes[i + 1] == b'_'))
        {
            let delim = &src[i..i + 2];
            if let Some(rel_end) = src[i + 2..].find(delim) {
                let inner = &src[i + 2..i + 2 + rel_end];
                if !inner.is_empty() {
                    let start = out.len();
                    out.push_str(inner);
                    let end = out.len();
                    highlights.push((
                        start..end,
                        HighlightStyle {
                            font_weight: Some(FontWeight::SEMIBOLD),
                            color: Some(p.fg),
                            ..Default::default()
                        },
                    ));
                    i += rel_end + 4;
                    continue;
                }
            }
        }

        // Italic: *...* (single asterisk with non-space inner bounds)
        if bytes[i] == b'*'
            && bytes.get(i + 1).copied() != Some(b'*')
            && let Some(rel_end) = src[i + 1..].find('*')
        {
            let inner = &src[i + 1..i + 1 + rel_end];
            if !inner.is_empty() && !inner.starts_with(' ') && !inner.ends_with(' ') {
                let start = out.len();
                out.push_str(inner);
                let end = out.len();
                highlights.push((
                    start..end,
                    HighlightStyle {
                        font_style: Some(FontStyle::Italic),
                        color: Some(p.fg),
                        ..Default::default()
                    },
                ));
                i += rel_end + 2;
                continue;
            }
        }

        // Markdown link: [label](url)
        if bytes[i] == b'['
            && let Some(close_br) = src[i + 1..].find("](")
        {
            let label = &src[i + 1..i + 1 + close_br];
            let after = i + 1 + close_br + 2;
            if let Some(close_par) = src[after..].find(')') {
                let start = out.len();
                out.push_str(label);
                let end = out.len();
                highlights.push((
                    start..end,
                    HighlightStyle {
                        color: Some(p.accent),
                        underline: Some(UnderlineStyle {
                            thickness: px(1.),
                            color: Some(with_alpha(p.accent, 0.7)),
                            wavy: false,
                        }),
                        ..Default::default()
                    },
                ));
                i = after + close_par + 1;
                continue;
            }
        }

        // Escaped punctuation: \* \` \[ \] \~ \|
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if matches!(
                next,
                b'*' | b'_' | b'`' | b'[' | b']' | b'\\' | b'#' | b'~' | b'|'
            ) {
                out.push(next as char);
                i += 2;
                continue;
            }
        }

        if let Some(ch) = src[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    (out, highlights)
}

fn parse_inline_markdown(src: &str, p: &Palette) -> StyledText {
    let (out, highlights) = parse_inline_markdown_parts(src, p);
    StyledText::new(out).with_highlights(highlights)
}

fn parse_table_cells(line: &str) -> Option<Vec<String>> {
    let t = line.trim();
    if !t.contains('|') {
        return None;
    }
    let inner = t.strip_prefix('|').unwrap_or(t);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut escape = false;
    for ch in inner.chars() {
        if escape {
            cur.push(ch);
            escape = false;
        } else if ch == '\\' {
            escape = true;
        } else if ch == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    cells.push(cur.trim().to_string());
    if cells.len() >= 2 { Some(cells) } else { None }
}

fn is_table_sep_line(line: &str) -> bool {
    let Some(cells) = parse_table_cells(line) else {
        return false;
    };
    cells.iter().all(|c| {
        let s = c.trim();
        !s.is_empty() && s.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ') && s.contains('-')
    })
}

fn is_hr_line(s: &str) -> bool {
    let t = s.trim();
    t.len() >= 3
        && (t.chars().all(|c| c == '-' || c == ' ')
            || t.chars().all(|c| c == '*' || c == ' ')
            || t.chars().all(|c| c == '_' || c == ' '))
        && t.chars().filter(|c| !c.is_whitespace()).count() >= 3
}

fn parse_ordered_item(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1] == b' ' {
        Some((&s[..i + 1], s[i + 2..].trim()))
    } else {
        None
    }
}

/// Render GitHub-flavored Markdown release notes into native GPUI elements.
fn render_markdown_body(md: &str, p: &Palette) -> Div {
    let mut root = div().w_full().min_w_0().flex().flex_col().gap(px(6.));
    let lines: Vec<&str> = md.lines().collect();
    let mut idx = 0usize;

    while idx < lines.len() {
        let raw = lines[idx];
        let trimmed = raw.trim();

        if trimmed.is_empty() {
            idx += 1;
            continue;
        }

        // Fenced code block: ``` ... ```
        if trimmed.starts_with("```") {
            idx += 1;
            let mut code_lines = Vec::new();
            while idx < lines.len() && !lines[idx].trim().starts_with("```") {
                code_lines.push(lines[idx]);
                idx += 1;
            }
            if idx < lines.len() {
                idx += 1;
            }
            root = root.child(
                div()
                    .w_full()
                    .min_w_0()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(p.surface_2)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(p.body)
                    .child(code_lines.join("\n")),
            );
            continue;
        }

        // Horizontal rule
        if is_hr_line(trimmed) {
            root = root.child(div().py(px(4.)).child(divider()));
            idx += 1;
            continue;
        }

        // GFM Table: header row + `| --- | --- |` separator + body rows
        if idx + 1 < lines.len()
            && is_table_sep_line(lines[idx + 1])
            && let Some(headers) = parse_table_cells(trimmed)
        {
            let cols = headers.len();
            idx += 2;
            let mut body_rows: Vec<Vec<String>> = Vec::new();
            while idx < lines.len() {
                let row_t = lines[idx].trim();
                if row_t.is_empty() {
                    break;
                }
                if let Some(cells) = parse_table_cells(row_t) {
                    body_rows.push(cells);
                    idx += 1;
                } else {
                    break;
                }
            }
            let mut table = div()
                .w_full()
                .min_w_0()
                .rounded(px(8.))
                .border_1()
                .border_color(p.border)
                .overflow_hidden()
                .flex()
                .flex_col();
            let mut hrow = div()
                .w_full()
                .bg(p.surface_2)
                .px(px(10.))
                .py(px(7.))
                .flex()
                .flex_row()
                .gap(px(8.));
            for h in &headers {
                hrow = hrow.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.))
                        .font_semibold()
                        .text_color(p.fg)
                        .child(parse_inline_markdown(h, p)),
                );
            }
            table = table.child(hrow);
            for brow in &body_rows {
                let mut rdiv = div()
                    .w_full()
                    .border_t_1()
                    .border_color(p.separator)
                    .px(px(10.))
                    .py(px(6.))
                    .flex()
                    .flex_row()
                    .gap(px(8.));
                for c in 0..cols {
                    let cell_txt = brow.get(c).map(String::as_str).unwrap_or("");
                    rdiv = rdiv.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(p.body)
                            .child(parse_inline_markdown(cell_txt, p)),
                    );
                }
                table = table.child(rdiv);
            }
            root = root.child(table);
            continue;
        }

        // Blockquote (merges consecutive `>` lines into one GitHub-style callout)
        if trimmed.starts_with('>') {
            let mut quote_lines: Vec<String> = Vec::new();
            while idx < lines.len() && lines[idx].trim().starts_with('>') {
                let q = lines[idx].trim().trim_start_matches('>').trim();
                if !q.is_empty() {
                    quote_lines.push(q.to_string());
                }
                idx += 1;
            }
            let is_warn = quote_lines.iter().any(|l| {
                l.contains("[!WARNING]")
                    || l.contains("[!CAUTION]")
                    || l.contains("⚠")
                    || l.contains("重要提示")
            });
            let bar_col = if is_warn { p.warn } else { p.accent };
            let bg_col = with_alpha(bar_col, if p.dark { 0.14 } else { 0.08 });
            let mut qbox = div()
                .w_full()
                .min_w_0()
                .px(px(12.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(bg_col)
                .border_l_4()
                .border_color(bar_col)
                .flex()
                .flex_col()
                .gap(px(4.));
            for ql in quote_lines {
                let clean = ql
                    .replace("[!WARNING]", "")
                    .replace("[!CAUTION]", "")
                    .replace("[!NOTE]", "")
                    .replace("[!IMPORTANT]", "")
                    .replace("[!TIP]", "");
                let clean = clean.trim();
                if clean.is_empty() {
                    continue;
                }
                qbox = qbox.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_size(px(12.5))
                        .line_height(px(19.))
                        .text_color(p.body)
                        .child(parse_inline_markdown(clean, p)),
                );
            }
            root = root.child(qbox);
            continue;
        }

        // Headings: # / ## / ### / ####
        let hash_n = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hash_n) && trimmed.as_bytes().get(hash_n).copied() == Some(b' ') {
            let heading = trimmed[hash_n + 1..].trim();
            let (sz, pt_val) = match hash_n {
                1 => (16.5, 6.0),
                2 => (15.0, 6.0),
                3 => (13.5, 4.0),
                _ => (13.0, 2.0),
            };
            root = root.child(
                div()
                    .w_full()
                    .min_w_0()
                    .pt(px(pt_val))
                    .text_size(px(sz))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(parse_inline_markdown(heading, p)),
            );
            idx += 1;
            continue;
        }

        // Unordered list item (- / * / +), preserving nested indent & GFM task checkboxes
        let leading_spaces = raw.bytes().take_while(|&b| b == b' ' || b == b'\t').count();
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
        {
            let indent_px = ((leading_spaces / 2) as f32 * 14.0).min(42.0);
            let rest_t = rest.trim();
            let (bullet, bullet_col, item_text) = if let Some(after) = rest_t
                .strip_prefix("[x] ")
                .or_else(|| rest_t.strip_prefix("[X] "))
            {
                ("☑", p.ok, after.trim())
            } else if let Some(after) = rest_t.strip_prefix("[ ] ") {
                ("☐", p.muted, after.trim())
            } else {
                (
                    if leading_spaces >= 2 { "◦" } else { "•" },
                    p.accent,
                    rest_t,
                )
            };
            root = root.child(
                div()
                    .w_full()
                    .min_w_0()
                    .pl(px(indent_px))
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(7.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(bullet_col)
                            .child(bullet),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(19.))
                            .text_color(p.body)
                            .child(parse_inline_markdown(item_text, p)),
                    ),
            );
            idx += 1;
            continue;
        }

        // Ordered list item (1. / 2. / ...)
        if let Some((num_lbl, rest)) = parse_ordered_item(trimmed) {
            let indent_px = ((leading_spaces / 2) as f32 * 14.0).min(42.0);
            root = root.child(
                div()
                    .w_full()
                    .min_w_0()
                    .pl(px(indent_px))
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(12.5))
                            .font_semibold()
                            .line_height(px(19.))
                            .text_color(p.accent)
                            .child(num_lbl.to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.5))
                            .line_height(px(19.))
                            .text_color(p.body)
                            .child(parse_inline_markdown(rest, p)),
                    ),
            );
            idx += 1;
            continue;
        }

        // Regular paragraph
        root = root.child(
            div()
                .w_full()
                .min_w_0()
                .text_size(px(12.5))
                .line_height(px(19.))
                .text_color(p.body)
                .child(parse_inline_markdown(trimmed, p)),
        );
        idx += 1;
    }

    root
}

impl WinAtelierApp {
    /// Query GitHub Releases asynchronously on `background_executor`.
    /// When `manual == false` (startup check), network errors and "already latest"
    /// stay silent; when `manual == true`, clear feedback is shown in the notice bar
    /// and Settings -> About card.
    pub fn check_updates_async(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.update.checking {
            return;
        }
        self.update.checking = true;
        if manual {
            self.update.status_text =
                Some(tr("正在检查上游更新…", "Checking for updates…").to_string());
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { check_for_updates() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.update.checking = false;
                match res {
                    Ok(UpdateCheckOutcome::UpdateAvailable(rel)) => {
                        let msg = format!("发现新版本 {}", rel.version_label);
                        app.update.status_text = Some(msg.clone());
                        app.update.release = Some(rel);
                        app.update.scroll.set_offset(point(px(0.), px(0.)));
                        app.update.modal_gen = app.update.modal_gen.wrapping_add(1);
                        app.update.modal_open = true;
                        app.ctx.log_event("检查更新", &msg);
                    }
                    Ok(UpdateCheckOutcome::UpToDate { current }) => {
                        let msg = format!("当前已是最新版本（{current}）");
                        app.update.status_text = Some(msg.clone());
                        if manual {
                            app.set_notice(true, msg);
                        }
                    }
                    Err(err) => {
                        app.update.status_text = Some(format!("检查更新失败：{err}"));
                        if manual {
                            app.set_notice(false, format!("检查更新失败：{err}"));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_update_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some(ref rel) = self.update.release else {
            return div().into_any_element();
        };

        let ver_badge = rel.version_label.clone();
        let title = rel.title.clone();
        let pub_date = rel.published_at.clone();
        let is_pre = rel.prerelease;
        let url = if rel.html_url.is_empty() {
            GITHUB_RELEASES_URL.to_string()
        } else {
            rel.html_url.clone()
        };
        let body_md = if rel.body_markdown.trim().is_empty() {
            "该版本未附带详细更新说明，可点击下方按钮前往 GitHub 发布页查看完整信息".to_string()
        } else {
            rel.body_markdown.clone()
        };

        let md_view = render_markdown_body(&body_md, &p).pr(px(14.));
        let ugen = self.update.modal_gen;
        let close_press = subtle_press_bg(p);

        let dialog = div()
            .id("wa-update-dialog")
            .relative()
            .w(px(700.))
            .max_h(px(640.))
            .p(px(20.))
            .rounded(px(18.))
            .bg(crate::theme::floating_surface(p))
            .border_1()
            .border_color(crate::theme::hairline_border(p))
            .shadow(modal_shadows(p))
            .flex()
            .flex_col()
            .gap(px(12.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.))
                    .child(brand_mark(36.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(16.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(tr("发现新版本", "Update Available")),
                                    )
                                    .child(pill(
                                        format!("{} → {}", wa_app::APP_VERSION, ver_badge),
                                        p.accent,
                                        p.accent_tint,
                                    ))
                                    .when(is_pre, |el| {
                                        el.child(pill(
                                            tr("预览版", "Preview"),
                                            p.warn,
                                            with_alpha(p.warn, 0.14),
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .truncate()
                                    .child(if pub_date.is_empty() {
                                        title
                                    } else {
                                        format!("{title} · 发布于 {pub_date}")
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("wa-upd-x")
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.surface_2))
                            .active(move |s| s.bg(close_press))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update.modal_open = false;
                                cx.notify();
                            }))
                            .child(icon(Glyph::Close, 12.0, p.muted)),
                    ),
            )
            .child(divider())
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(380.))
                    .rounded(px(10.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.separator)
                    .overflow_hidden()
                    .child(
                        div()
                            .id("wa-upd-md-scroll")
                            .size_full()
                            .p(px(14.))
                            .overflow_y_scroll()
                            .track_scroll(&self.update.scroll)
                            .child(md_view),
                    )
                    .child(
                        div().absolute().inset_0().child(
                            gpui_kit::component::scroll::Scrollbar::vertical(&self.update.scroll)
                                .id("wa-upd-md-sb")
                                .mode(gpui_kit::component::scroll::ScrollbarMode::Always)
                                .viewport_from_layout(),
                        ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(div().text_size(px(12.)).text_color(p.muted).child(tr(
                        "仅提醒更新，可前往 GitHub 或网盘下载最新版",
                        "Notification only — download from GitHub or cloud mirrors",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(action_button(
                                "wa-upd-later",
                                tr("稍后提醒", "Later"),
                                None,
                                false,
                                Some({
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        e.update(cx, |this, cx| {
                                            this.update.modal_open = false;
                                            cx.notify();
                                        });
                                    }
                                }),
                            ))
                            .child(action_button(
                                "wa-upd-quark",
                                tr("夸克网盘", "Quark"),
                                Some(Glyph::Browser),
                                false,
                                Some({
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        e.update(cx, |this, cx| {
                                            if let Err(err) = wa_app::open_url(QUARK_PAN_URL) {
                                                this.set_notice(false, err);
                                            }
                                            cx.notify();
                                        });
                                    }
                                }),
                            ))
                            .child(action_button(
                                "wa-upd-baidu",
                                tr("百度网盘", "Baidu"),
                                Some(Glyph::Browser),
                                false,
                                Some({
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        e.update(cx, |this, cx| {
                                            if let Err(err) = wa_app::open_url(BAIDU_PAN_URL) {
                                                this.set_notice(false, err);
                                            }
                                            cx.notify();
                                        });
                                    }
                                }),
                            ))
                            .child(action_button(
                                "wa-upd-open",
                                tr("前往 GitHub", "GitHub"),
                                Some(Glyph::Browser),
                                true,
                                Some({
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        let target_url = url.clone();
                                        e.update(cx, |this, cx| {
                                            if let Err(err) = wa_app::open_url(&target_url) {
                                                this.set_notice(false, err);
                                            } else {
                                                this.update.modal_open = false;
                                            }
                                            cx.notify();
                                        });
                                    }
                                }),
                            )),
                    ),
            )
            .with_spring(
                ElementId::Name(format!("wa-upd-dlg-{ugen}").into()),
                SpringAnimation::new(spring_sheet())
                    .to(1.0_f32)
                    .from(0.0_f32)
                    .with_epsilon(0.002),
                |el, v| el.opacity(v.clamp(0.0, 1.0)).top(px((1.0 - v) * 12.0)),
            );

        div()
            .id("wa-update-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .bg(modal_scrim(p))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.update.modal_open = false;
                    cx.notify();
                }),
            )
            .child(dialog)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn parses_gfm_tables_and_separators() {
        assert_eq!(
            parse_table_cells("| 渠道 | 提取码 |"),
            Some(vec!["渠道".to_string(), "提取码".to_string()])
        );
        assert!(is_table_sep_line("| --- | :---: |"));
        assert!(!is_table_sep_line("| 渠道 | 提取码 |"));
        assert!(is_hr_line("---"));
        assert_eq!(parse_ordered_item("12. 第一项"), Some(("12.", "第一项")));
    }

    #[::core::prelude::v1::test]
    fn inline_markdown_handles_bold_italic_strike_code_and_links() {
        let p = pal();
        let (text, runs) = parse_inline_markdown_parts(
            "**粗体** *斜体* ~~删除~~ `代码` [链接](https://example.com)",
            &p,
        );
        assert!(text.contains("粗体"));
        assert!(text.contains("斜体"));
        assert!(text.contains("删除"));
        assert!(text.contains("代码"));
        assert!(text.contains("链接"));
        assert!(!text.contains("**"));
        assert!(!text.contains("~~"));
        assert!(!text.contains("https://example.com"));
        assert_eq!(runs.len(), 5);
    }
}
