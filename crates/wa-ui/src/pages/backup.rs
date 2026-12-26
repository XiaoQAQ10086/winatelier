//! Dedicated "备份与还原" sidebar page — chronological System Tuning history
//! (Core Tweaks + Extended Tweaks + System Switches) allowing users to inspect
//! exact pre-change original values and selectively restore ANY single operation.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::tweak::backup::{
    BackupTarget, TweakBackupEntry, list_all_tweak_backups, restore_tweak_backup,
};

use crate::i18n::tr;
use crate::icons::{Glyph, icon, sliding_segmented_toned};
use crate::theme::{pal, with_alpha};
use crate::widgets::{action_button, card, divider, inset_card, pill};
use crate::{GAP, WinAtelierApp};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackupFilter {
    #[default]
    All,
    Pending,
    Restored,
}

impl BackupFilter {
    pub fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Pending => 1,
            Self::Restored => 2,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Pending,
            2 => Self::Restored,
            _ => Self::All,
        }
    }
}

pub struct BackupUiState {
    pub entries: Vec<TweakBackupEntry>,
    pub loading: bool,
    pub busy: bool,
    pub filter: BackupFilter,
    pub query: String,
    pub expanded: std::collections::HashSet<usize>,
}

impl BackupUiState {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            loading: false,
            busy: false,
            filter: BackupFilter::All,
            query: String::new(),
            expanded: std::collections::HashSet::new(),
        }
    }
}

impl WinAtelierApp {
    pub fn load_backup_entries(&mut self, cx: &mut Context<Self>) {
        if self.backup.loading {
            return;
        }
        self.backup.loading = true;
        let data_dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let entries = cx
                .background_executor()
                .spawn(async move { list_all_tweak_backups(&data_dir) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.backup.entries = entries;
                app.backup.loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn restore_single_backup(&mut self, target: BackupTarget, cx: &mut Context<Self>) {
        if self.backup.busy {
            return;
        }
        self.backup.busy = true;
        let data_dir = self.ctx.data_dir().to_path_buf();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { restore_tweak_backup(&data_dir, target) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.backup.busy = false;
                match res {
                    Ok(msg) => {
                        app.ctx.log_event("备份还原", &msg);
                        app.set_notice(true, msg);
                        app.load_backup_entries(cx);
                        app.reload_tweaks(cx);
                    }
                    Err(err) => {
                        app.ctx.log_event("备份还原", &format!("还原失败：{err}"));
                        app.set_notice(false, err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_backup_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let bk = &self.backup;

        let total_n = bk.entries.len();
        let pending_n = bk.entries.iter().filter(|e| !e.restored).count();
        let restored_n = total_n.saturating_sub(pending_n);

        let open_dir_btn = action_button(
            "bk-open-dir",
            tr("打开备份目录", "Open Folder"),
            Some(Glyph::Folder),
            false,
            Some({
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        let dir = this.ctx.data_dir().join("tweak-backups");
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = wa_app::m2::open_folder(&dir.to_string_lossy());
                        cx.notify();
                    });
                }
            }),
        );

        let refresh_btn = action_button(
            "bk-refresh",
            if bk.loading {
                tr("读取中…", "Loading…")
            } else {
                tr("刷新记录", "Refresh")
            },
            Some(Glyph::Refresh),
            false,
            (!bk.loading && !bk.busy).then(|| {
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        this.load_backup_entries(cx);
                        cx.notify();
                    });
                }
            }),
        );

        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(20.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(tr("备份与还原", "Backup & Restore")),
                            )
                            .child(pill(
                                format!("{pending_n} {}", tr("项可还原", "Restorable")),
                                p.accent,
                                p.accent_tint,
                            )),
                    )
                    .child(
                        div()
                            .whitespace_normal()
                            .text_size(px(12.5))
                            .text_color(p.muted)
                            .child(tr(
                                "按时间倒序记录系统调优下的每一次修改与原始值，可自由指定任意一条记录精准还原",
                                "Chronological log of every System Tuning change with exact pre-change snapshots for selective restore",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(open_dir_btn)
                    .child(refresh_btn),
            );

        let filter_bar = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(div().w(px(360.)).child(sliding_segmented_toned(
                "bk-filter-seg",
                vec![
                    (format!("{} ({total_n})", tr("全部记录", "All")), true),
                    (format!("{} ({pending_n})", tr("可还原", "Pending")), true),
                    (format!("{} ({restored_n})", tr("已还原", "Restored")), true),
                ],
                Some(bk.filter.index()),
                None,
                28.0,
                cx.listener(|this, idx: &usize, _, cx| {
                    this.backup.filter = BackupFilter::from_index(*idx);
                    cx.notify();
                }),
            )))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .max_w(px(360.))
                    .child(Input::new(&self.backup_query_input)),
            );

        let q = bk.query.trim().to_lowercase();
        let filtered: Vec<(usize, &TweakBackupEntry)> = bk
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| match bk.filter {
                BackupFilter::All => true,
                BackupFilter::Pending => !e.restored,
                BackupFilter::Restored => e.restored,
            })
            .filter(|(_, e)| {
                q.is_empty()
                    || e.title.to_lowercase().contains(&q)
                    || e.applied_label.to_lowercase().contains(&q)
                    || e.category.to_lowercase().contains(&q)
                    || e.timestamp.to_lowercase().contains(&q)
                    || e.details.iter().any(|d| d.to_lowercase().contains(&q))
            })
            .collect();

        let mut list_col = div().w_full().flex().flex_col().gap(px(10.));
        if filtered.is_empty() {
            list_col = list_col.child(
                card()
                    .w_full()
                    .h(px(210.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .child(icon(Glyph::Undo, 28.0, p.muted))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(if total_n == 0 {
                                tr("暂无系统调优历史记录", "No System Tuning history yet")
                            } else {
                                tr("当前筛选条件下没有匹配的记录", "No matching records")
                            }),
                    )
                    .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                        "当你在「系统调优」中修改任意设置或系统开关时，原值快照会自动保存在这里",
                        "Every adjustment made in System Tuning is automatically backed up here",
                    ))),
            );
        } else {
            for (orig_idx, entry) in filtered {
                let target = entry.target;
                let is_expanded = bk.expanded.contains(&orig_idx);
                let has_details = !entry.details.is_empty();
                let cat_color = match entry.category {
                    "系统调优" => p.accent,
                    "高级调优" => p.ok,
                    _ => p.warn,
                };
                let status_pill = if entry.restored {
                    pill(
                        match &entry.restored_at {
                            Some(ts) => format!("已还原 · {ts}"),
                            None => tr("已还原", "Restored").to_string(),
                        },
                        p.muted,
                        p.surface_2,
                    )
                } else {
                    pill(tr("可还原", "Restorable"), p.ok, with_alpha(p.ok, 0.14))
                };

                let restore_btn = (!entry.restored).then(|| {
                    action_button(
                        ElementId::Name(format!("bk-restore-{orig_idx}").into()),
                        if bk.busy {
                            tr("还原中…", "Restoring…")
                        } else {
                            tr("还原此项", "Restore")
                        },
                        Some(Glyph::Undo),
                        true,
                        (!bk.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.restore_single_backup(target, cx);
                                });
                            }
                        }),
                    )
                });

                let toggle_detail = has_details.then(|| {
                    div()
                        .id(ElementId::Name(format!("bk-exp-{orig_idx}").into()))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(6.))
                        .bg(p.surface_2)
                        .cursor_pointer()
                        .text_size(px(11.5))
                        .font_semibold()
                        .text_color(p.body)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.backup.expanded.remove(&orig_idx) {
                                this.backup.expanded.insert(orig_idx);
                            }
                            cx.notify();
                        }))
                        .child(if is_expanded {
                            tr("收起原值详情", "Hide Details").to_string()
                        } else {
                            format!("查看原值详情 ({})", entry.details.len())
                        })
                });

                let mut item_card = card()
                    .w_full()
                    .p(px(15.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(260.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .gap(px(7.))
                                            .child(pill(
                                                entry.timestamp.clone(),
                                                p.body,
                                                p.surface_2,
                                            ))
                                            .child(pill(
                                                entry.category,
                                                cat_color,
                                                with_alpha(cat_color, 0.14),
                                            ))
                                            .child(status_pill),
                                    )
                                    .child(
                                        div()
                                            .whitespace_normal()
                                            .text_size(px(14.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(format!(
                                                "「{}」→ 设为「{}」",
                                                entry.title, entry.applied_label
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .flex_shrink_0()
                                    .when_some(toggle_detail, |el, btn| el.child(btn))
                                    .when_some(restore_btn, |el, btn| el.child(btn)),
                            ),
                    );

                if is_expanded && has_details {
                    let mut det_box = inset_card()
                        .w_full()
                        .p(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(4.));
                    for d in &entry.details {
                        det_box = det_box.child(
                            div()
                                .whitespace_normal()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(p.body)
                                .child(format!("· {d}")),
                        );
                    }
                    if let Some(ref bdir) = entry.backup_dir {
                        det_box = det_box.child(divider()).child(
                            div()
                                .whitespace_normal()
                                .text_size(px(11.5))
                                .text_color(p.muted)
                                .child(format!("备份快照路径：data\\{bdir}")),
                        );
                    }
                    item_card = item_card.child(det_box);
                }

                list_col = list_col.child(item_card);
            }
        }

        div()
            .size_full()
            .overflow_y_scrollbar()
            .pr(px(16.))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .max_w(px(1040.))
                    .mx_auto()
                    .pb(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(header)
                    .child(filter_bar)
                    .child(list_col),
            )
            .into_any_element()
    }
}
