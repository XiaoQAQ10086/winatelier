//! Session Logs page — 100% parity with `crates/wa-ui/src/pages/logs.rs` + `logview.rs`.

use std::sync::Arc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::tr;
use crate::icons::{Glyph, icon, sliding_segmented_toned};
use crate::theme::{pal, with_alpha};
use crate::widgets::{action_button, card};
use crate::{GAP, WinAtelierApp};

impl WinAtelierApp {
    pub fn refresh_logs(&mut self) {
        self.log_lines = Arc::new(self.ctx.recent_log(1500));
        self.previous_log_lines = Arc::new(self.ctx.previous_log(1500));
        self.last_log_sizes = self.ctx.log_sizes();
    }

    pub fn export_logs(&mut self, cx: &mut Context<Self>) {
        if self.log_exporting {
            return;
        }
        self.log_exporting = true;
        let data_dir = self.ctx.data_dir().to_path_buf();
        let suggested = format!(
            "WinAtelier-log-{}.txt",
            wa_app::local_time_string()
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>()
        );
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let Some(dest) =
                        wa_app::save_file_dialog("导出 WinAtelier 会话日志", &suggested)
                    else {
                        return Ok(None);
                    };
                    wa_app::export_log_to(&data_dir, std::path::Path::new(&dest)).map(Some)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.log_exporting = false;
                match res {
                    Ok(Some(msg)) => app.set_notice(true, msg),
                    Ok(None) => {}
                    Err(e) => app.set_notice(false, e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_logs_page(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let showing_previous = self.log_show_previous;

        let export_btn = action_button(
            "logs-export",
            if self.log_exporting {
                tr("正在导出…", "Exporting…")
            } else {
                tr("导出日志", "Export logs")
            },
            Some(Glyph::Log),
            true,
            (!self.log_exporting).then(|| {
                let entity = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.export_logs(cx);
                        cx.notify();
                    });
                }
            }),
        );

        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("日志", "Logs")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.muted)
                            .child(tr(
                                "记录当前与上次会话的运行日志，保存于 data\\logs\\current 与 data\\logs\\previous",
                                "Records current and previous session logs under data\\logs\\current and previous",
                            )),
                    ),
            )
            .child(export_btn);

        let session_seg = sliding_segmented_toned(
            "logs-session-seg",
            vec![
                (
                    format!(
                        "{} · {} {}",
                        tr("本次会话", "This session"),
                        self.log_lines.len(),
                        tr("条", "lines")
                    ),
                    true,
                ),
                (
                    format!(
                        "{} · {} {}",
                        tr("上次会话", "Previous session"),
                        self.previous_log_lines.len(),
                        tr("条", "lines")
                    ),
                    true,
                ),
            ],
            Some(if showing_previous { 1 } else { 0 }),
            None,
            30.0,
            cx.listener(|this, idx: &usize, _, cx| {
                this.log_show_previous = *idx == 1;
                this.refresh_logs();
                cx.notify();
            }),
        );

        let info_text = if showing_previous {
            tr(
                "正在查看上次使用会话；本次会话同样保留，点击「导出日志」会同时导出两次会话",
                "Viewing previous session; Export logs includes both sessions",
            )
        } else {
            tr(
                "正在查看本次使用会话；上次会话同样保留，点击「导出日志」会同时导出两次会话",
                "Viewing this session; Export logs includes both sessions",
            )
        };

        let session_bar = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.))
            .child(div().w(px(410.)).flex_shrink_0().child(session_seg))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child(info_text),
            );

        let (lines, empty_title, empty_hint) = if showing_previous {
            (
                &self.previous_log_lines,
                tr("上次会话暂无日志", "No previous-session logs"),
                tr(
                    "首次运行或尚未产生上一次会话记录；本次会话会在下次启动时保留为上次会话",
                    "First run or no previous session recorded yet",
                ),
            )
        } else {
            (
                &self.log_lines,
                tr("本次会话暂无日志", "No current-session logs"),
                tr(
                    "启动后会自动写入版本、系统环境与会话事件；执行规则或操作后新日志会自动出现在这里",
                    "Version, environment and events appear here automatically",
                ),
            )
        };

        let body: AnyElement = if lines.is_empty() {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(icon(Glyph::Log, 24.0, p.muted))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_semibold()
                        .text_color(p.body)
                        .child(empty_title),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.muted)
                        .child(empty_hint),
                )
                .into_any_element()
        } else {
            // Render wrapped full lines (no right-edge truncation!) in reverse-capped
            // chronological order so the most recent 600 diagnostic lines stay crisp and readable.
            let total = lines.len();
            let start = total.saturating_sub(600);
            let mut col = div().w_full().flex().flex_col();
            if start > 0 {
                col = col.child(
                    div()
                        .w_full()
                        .px(px(12.))
                        .py(px(6.))
                        .bg(p.accent_tint)
                        .text_size(px(12.))
                        .font_semibold()
                        .text_color(p.accent)
                        .child(format!(
                            "当前展示最新 600 条（共 {total} 条）；点击右上角「导出日志」可查看完整全文"
                        )),
                );
            }
            for (idx, line) in lines[start..].iter().enumerate() {
                let color = if line.contains("PANIC")
                    || line.contains("[错误]")
                    || line.contains("失败")
                    || line.contains("ERROR")
                {
                    p.danger
                } else if line.contains("[警告]") || line.contains("WARN") {
                    p.warn
                } else if line.contains("[引擎]")
                    || line.contains("[环境]")
                    || line.contains("[导航]")
                {
                    p.accent
                } else {
                    p.body
                };
                let zebra_bg = with_alpha(p.fg, if p.dark { 0.03 } else { 0.024 });
                col = col.child(
                    div()
                        .w_full()
                        .px(px(12.))
                        .py(px(5.))
                        .when(idx % 2 == 1, |el| el.bg(zebra_bg))
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .whitespace_normal()
                                .text_size(px(12.5))
                                .line_height(px(19.))
                                .text_color(color)
                                .child(line.clone()),
                        ),
                );
            }
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .overflow_y_scrollbar()
                .child(col.pr(px(16.)))
                .into_any_element()
        };

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(header)
            .child(session_bar)
            .child(
                card()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .p(px(4.))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(body),
            )
    }
}
