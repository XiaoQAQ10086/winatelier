//! M2 Utility Tools tab: File Hash & Authenticode Signature Inspector +
//! Multi-pass File Shredder (both with native Windows file picker buttons).

use std::path::PathBuf;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use wa_app::m2::tools::{inspect_file, shred_file};

use crate::WinAtelierApp;
use crate::i18n::tr;
use crate::icons::{Glyph, sliding_segmented_toned, sliding_tabs};
use crate::m2::{ToolSubTab, format_bytes};
use crate::theme::pal;
use crate::widgets::{action_button, card, danger_button, divider, inset_card};

impl WinAtelierApp {
    pub fn render_m2_tools(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let active_idx = match self.m2.tool_tab {
            ToolSubTab::Inspect => 0,
            ToolSubTab::Shred => 1,
        };
        let sub_tabs = sliding_tabs(
            "m2-tool-tabs",
            vec![
                tr("哈希与签名", "Hash & Sign").into(),
                tr("安全粉碎", "Shredder").into(),
            ],
            active_idx,
            28.0,
            cx.listener(|this, idx: &usize, _, cx| {
                this.m2.tool_tab = if *idx == 0 {
                    ToolSubTab::Inspect
                } else {
                    ToolSubTab::Shred
                };
                this.m2.shred_confirm = false;
                cx.notify();
            }),
        );

        let body: Div = match self.m2.tool_tab {
            ToolSubTab::Inspect => {
                let browse_btn = action_button(
                    "tool-pick-inspect",
                    tr("选择文件…", "Browse…"),
                    Some(Glyph::Folder),
                    false,
                    (!self.m2.tool_busy).then(|| {
                        let e = cx.entity();
                        move |w: &mut Window, cx: &mut App| {
                            let win_handle = w.window_handle();
                            e.update(cx, |this, cx| {
                                this.m2.tool_busy = true;
                                cx.notify();
                                cx.spawn(async move |this, cx| {
                                    let chosen = cx
                                        .background_executor()
                                        .spawn(async move {
                                            wa_app::pick_file_dialog("选择要校验的文件")
                                        })
                                        .await;
                                    let _ = cx.update_window(win_handle, |_, w, cx| {
                                        let _ = this.update(cx, |app, cx| {
                                            app.m2.tool_busy = false;
                                            if let Some(path) = chosen {
                                                app.m2.inspect_path = path.clone();
                                                app.m2_inspect_input
                                                    .update(cx, |s, cx| s.set_value(path, w, cx));
                                            }
                                            cx.notify();
                                        });
                                    });
                                })
                                .detach();
                            });
                        }
                    }),
                );
                let run_btn = action_button(
                    "tool-run-inspect",
                    if self.m2.tool_busy {
                        tr("计算中…", "Computing…")
                    } else {
                        tr("计算哈希与签名", "Inspect")
                    },
                    Some(Glyph::Search),
                    true,
                    (!self.m2.tool_busy).then(|| {
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                let path = PathBuf::from(this.m2.inspect_path.trim());
                                if path.as_os_str().is_empty() {
                                    this.set_notice(false, "请先选择或输入文件路径");
                                    cx.notify();
                                    return;
                                }
                                this.m2.tool_busy = true;
                                cx.spawn(async move |this, cx| {
                                    let res = cx
                                        .background_executor()
                                        .spawn(async move { inspect_file(&path) })
                                        .await;
                                    let _ = this.update(cx, |app, cx| {
                                        app.m2.tool_busy = false;
                                        match res {
                                            Ok(r) => {
                                                app.m2.inspect_result = Some(r);
                                                app.set_notice(true, "文件哈希与数字签名校验完成");
                                            }
                                            Err(err) => app.set_notice(false, err),
                                        }
                                        cx.notify();
                                    });
                                })
                                .detach();
                                cx.notify();
                            });
                        }
                    }),
                );

                let result_box: Div = if let Some(ref res) = self.m2.inspect_result {
                    let sig_txt = match &res.signature.signer {
                        Some(s) => format!("{} · {s}", res.signature.status.label_zh()),
                        None => res.signature.status.label_zh().to_string(),
                    };
                    let row_item = |k: &'static str, v: String| {
                        inset_card()
                            .w_full()
                            .px(px(12.))
                            .py(px(8.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .w(px(96.))
                                    .flex_shrink_0()
                                    .text_size(px(12.5))
                                    .font_semibold()
                                    .text_color(p.muted)
                                    .child(k),
                            )
                            .child(div().flex_1().text_size(px(12.5)).text_color(p.fg).child(v))
                    };
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(row_item("文件路径", res.path.display().to_string()))
                        .child(row_item("文件大小", format_bytes(res.size_bytes)))
                        .child(row_item("数字签名", sig_txt))
                        .child(row_item("SHA-512", res.sha512.clone()))
                        .child(row_item("SHA-256", res.sha256.clone()))
                        .child(row_item("SHA-1", res.sha1.clone()))
                        .child(row_item("MD5", res.md5.clone()))
                        .child(row_item("CRC-32", res.crc32_hex.clone()))
                } else {
                    div()
                        .p(px(20.))
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(tr(
                            "点击「选择文件…」挑选任意可执行文件或安装包，校验 MD5 / SHA-1 / SHA-256 与微软 Authenticode 数字签名",
                            "Pick any file to compute hashes and verify Authenticode signature",
                        ))
                };

                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.m2_inspect_input)),
                            )
                            .child(browse_btn)
                            .child(run_btn),
                    )
                    .child(result_box)
            }

            ToolSubTab::Shred => {
                let passes_opts = [1u8, 3, 7];
                let pass_idx = passes_opts
                    .iter()
                    .position(|&x| x == self.m2.shred_passes)
                    .unwrap_or(1);

                let browse_btn = action_button(
                    "tool-pick-shred",
                    tr("选择文件…", "Browse…"),
                    Some(Glyph::Folder),
                    false,
                    (!self.m2.tool_busy).then(|| {
                        let e = cx.entity();
                        move |w: &mut Window, cx: &mut App| {
                            let win_handle = w.window_handle();
                            e.update(cx, |this, cx| {
                                this.m2.tool_busy = true;
                                cx.notify();
                                cx.spawn(async move |this, cx| {
                                    let chosen = cx
                                        .background_executor()
                                        .spawn(async move {
                                            wa_app::pick_file_dialog("选择要安全粉碎的文件")
                                        })
                                        .await;
                                    let _ = cx.update_window(win_handle, |_, w, cx| {
                                        let _ = this.update(cx, |app, cx| {
                                            app.m2.tool_busy = false;
                                            if let Some(path) = chosen {
                                                app.m2.shred_path = path.clone();
                                                app.m2.shred_confirm = false;
                                                app.m2_shred_input
                                                    .update(cx, |s, cx| s.set_value(path, w, cx));
                                            }
                                            cx.notify();
                                        });
                                    });
                                })
                                .detach();
                            });
                        }
                    }),
                );

                let shred_btn = danger_button(
                    "tool-run-shred",
                    if self.m2.tool_busy {
                        tr("正在粉碎…", "Shredding…")
                    } else if self.m2.shred_confirm {
                        tr("确认永久粉碎（不可恢复）", "Confirm Permanent Shred")
                    } else {
                        tr("安全粉碎文件", "Shred File")
                    },
                    Some(Glyph::Uninstall),
                    (!self.m2.tool_busy && !self.m2.shred_path.trim().is_empty()).then(|| {
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                if !this.m2.shred_confirm {
                                    this.m2.shred_confirm = true;
                                    this.set_notice(
                                        false,
                                        "再次点击「确认永久粉碎」将多轮覆写并彻底删除该文件（无法恢复）",
                                    );
                                    cx.notify();
                                    return;
                                }
                                let path = PathBuf::from(this.m2.shred_path.trim());
                                let passes = this.m2.shred_passes;
                                this.m2.shred_confirm = false;
                                this.m2.tool_busy = true;
                                cx.spawn(async move |this, cx| {
                                    let res = cx
                                        .background_executor()
                                        .spawn(async move { shred_file(&path, passes) })
                                        .await;
                                    let _ = this.update(cx, |app, cx| {
                                        app.m2.tool_busy = false;
                                        match res {
                                            Ok(()) => {
                                                app.m2.shred_path.clear();
                                                app.set_notice(true, "文件已完成多轮覆写并安全粉碎");
                                            }
                                            Err(err) => app.set_notice(false, err),
                                        }
                                        cx.notify();
                                    });
                                })
                                .detach();
                                cx.notify();
                            });
                        }
                    }),
                );

                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(div().flex_1().min_w_0().child(Input::new(&self.m2_shred_input)))
                            .child(browse_btn),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .w(px(340.))
                                    .child(sliding_segmented_toned(
                                        "tool-shred-passes",
                                        vec![
                                            ("1 轮快速覆写".into(), true),
                                            ("3 轮 DoD 标准".into(), true),
                                            ("7 轮高强度".into(), true),
                                        ],
                                        Some(pass_idx),
                                        None,
                                        28.0,
                                        cx.listener(move |this, idx: &usize, _, cx| {
                                            if let Some(&n) = passes_opts.get(*idx) {
                                                this.m2.shred_passes = n;
                                                cx.notify();
                                            }
                                        }),
                                    )),
                            )
                            .child(shred_btn),
                    )
                    .child(
                        inset_card()
                            .w_full()
                            .p(px(12.))
                            .text_size(px(12.5))
                            .text_color(p.muted)
                            .child("内置系统保护路径拦截（禁止粉碎 Windows / System32 / WinSxS 等关键系统文件）；粉碎后无法从回收站恢复"),
                    )
            }
        };

        card()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(sub_tabs)
            .child(divider())
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(body.pr(px(14.))),
            )
    }
}
