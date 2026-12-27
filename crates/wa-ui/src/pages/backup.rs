//! Unified "备份与还原" sidebar page — chronological timeline covering ALL
//! WinAtelier backups in one place:
//! 1. System Tuning history (Core Tweaks + Extended Tweaks + System Switches),
//!    with exact pre-change values and 1-click verified selective rollback.
//! 2. Cleaner & Uninstaller backup packages (`data/m2/backups/`), with 1-click
//!    file + registry restoration, folder reveal, and package deletion.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::m2::backup::{delete_backup, list_backups, restore_backup};
use wa_app::m2::clean::format_datetime;
use wa_app::m2::data::DataPaths;
use wa_app::m2::open_folder;
use wa_app::tweak::backup::{
    BackupTarget, TweakBackupEntry, list_all_tweak_backups, restore_tweak_backup,
};
use wa_core::m2::BackupManifest;

use crate::i18n::tr;
use crate::icons::{Glyph, icon, sliding_segmented_toned, sliding_tabs};
use crate::m2::format_bytes;
use crate::theme::{pal, with_alpha};
use crate::widgets::{action_button, card, divider, inset_card, pill, trash_icon_button};
use crate::{GAP, WinAtelierApp};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackupSection {
    #[default]
    All,
    Tweaks,
    Cleanup,
}

impl BackupSection {
    pub fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Tweaks => 1,
            Self::Cleanup => 2,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Tweaks,
            2 => Self::Cleanup,
            _ => Self::All,
        }
    }
}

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
    pub cleanup_backups: Vec<BackupManifest>,
    pub loading: bool,
    pub busy: bool,
    pub section: BackupSection,
    pub filter: BackupFilter,
    pub query: String,
    pub expanded: std::collections::HashSet<usize>,
}

impl BackupUiState {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            cleanup_backups: Vec::new(),
            loading: false,
            busy: false,
            section: BackupSection::All,
            filter: BackupFilter::All,
            query: String::new(),
            expanded: std::collections::HashSet::new(),
        }
    }
}

enum TimelineRow<'a> {
    Tweak {
        orig_idx: usize,
        timestamp: String,
        entry: &'a TweakBackupEntry,
    },
    Cleanup {
        idx: usize,
        timestamp: String,
        manifest: &'a BackupManifest,
    },
}

impl<'a> TimelineRow<'a> {
    fn timestamp(&self) -> &str {
        match self {
            Self::Tweak { timestamp, .. } | Self::Cleanup { timestamp, .. } => timestamp,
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
            let (entries, cleanup_backups) = cx
                .background_executor()
                .spawn(async move {
                    let tweaks = list_all_tweak_backups(&data_dir);
                    let paths = DataPaths::new(&data_dir);
                    let cleanups = list_backups(&paths.backups());
                    (tweaks, cleanups)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.backup.entries = entries;
                app.backup.cleanup_backups = cleanup_backups;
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

    fn restore_cleanup_backup(&mut self, backup_id: String, cx: &mut Context<Self>) {
        if self.backup.busy {
            return;
        }
        self.backup.busy = true;
        let dir = DataPaths::new(self.ctx.data_dir())
            .backups()
            .join(&backup_id);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { restore_backup(&dir) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.backup.busy = false;
                match res {
                    Ok(sum) => {
                        let msg = format!(
                            "已恢复清理备份 {backup_id}：{} 个文件、{} 个目录、{} 份注册表",
                            sum.files, sum.dirs, sum.registry_files
                        );
                        app.ctx.log_event("备份还原", &msg);
                        app.set_notice(true, msg);
                    }
                    Err(err) => {
                        app.ctx
                            .log_event("备份还原", &format!("恢复清理备份失败：{err}"));
                        app.set_notice(false, err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_cleanup_backup(&mut self, backup_id: String, cx: &mut Context<Self>) {
        if self.backup.busy {
            return;
        }
        self.backup.busy = true;
        let dir = DataPaths::new(self.ctx.data_dir())
            .backups()
            .join(&backup_id);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { delete_backup(&dir) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.backup.busy = false;
                match res {
                    Ok(()) => {
                        app.set_notice(true, format!("已删除清理备份 {backup_id}"));
                        app.load_backup_entries(cx);
                    }
                    Err(err) => app.set_notice(false, err),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_backup_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let bk = &self.backup;

        let tweak_n = bk.entries.len();
        let cleanup_n = bk.cleanup_backups.len();
        let all_n = tweak_n + cleanup_n;
        let pending_n = bk.entries.iter().filter(|e| !e.restored).count();
        let restored_n = tweak_n.saturating_sub(pending_n);

        let open_dir_btn = action_button(
            "bk-open-dir",
            tr("打开备份目录", "Open Folder"),
            Some(Glyph::Folder),
            false,
            Some({
                let e = cx.entity();
                let section = bk.section;
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        let dir = match section {
                            BackupSection::Cleanup => DataPaths::new(this.ctx.data_dir()).backups(),
                            BackupSection::Tweaks => this.ctx.data_dir().join("tweak-backups"),
                            BackupSection::All => this.ctx.data_dir().to_path_buf(),
                        };
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = open_folder(&dir.to_string_lossy());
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
            .min_w_0()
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
                                format!(
                                    "{} {}",
                                    pending_n + cleanup_n,
                                    tr("项可还原", "Restorable")
                                ),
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
                                "按时间倒序管理「系统调优」修改记录与「系统清理 / 卸载」备份，支持单条还原",
                                "Chronological timeline of System Tuning snapshots and Cleaner/Uninstaller backups for selective restore",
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

        let section_tabs = sliding_tabs(
            "bk-section-tabs",
            vec![
                format!("{} ({all_n})", tr("全部备份", "All")),
                format!("{} ({tweak_n})", tr("系统调优", "System Tuning")),
                format!("{} ({cleanup_n})", tr("清理备份", "Cleanup Backups")),
            ],
            bk.section.index(),
            30.0,
            cx.listener(|this, idx: &usize, _, cx| {
                this.backup.section = BackupSection::from_index(*idx);
                cx.notify();
            }),
        );

        let filter_bar = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(section_tabs)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .when(bk.section != BackupSection::Cleanup, |el| {
                        el.child(div().w(px(300.)).child(sliding_segmented_toned(
                            "bk-filter-seg",
                            vec![
                                (format!("{} ({tweak_n})", tr("全部", "All")), true),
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
                    })
                    .child(
                        div()
                            .w(px(240.))
                            .min_w(px(180.))
                            .child(Input::new(&self.backup_query_input)),
                    ),
            );

        let q = bk.query.trim().to_lowercase();
        let mut timeline: Vec<TimelineRow<'_>> = Vec::new();

        if bk.section != BackupSection::Cleanup {
            for (orig_idx, e) in bk.entries.iter().enumerate() {
                let status_ok = match bk.filter {
                    BackupFilter::All => true,
                    BackupFilter::Pending => !e.restored,
                    BackupFilter::Restored => e.restored,
                };
                if !status_ok {
                    continue;
                }
                let q_ok = q.is_empty()
                    || e.title.to_lowercase().contains(&q)
                    || e.applied_label.to_lowercase().contains(&q)
                    || e.category.to_lowercase().contains(&q)
                    || e.timestamp.to_lowercase().contains(&q)
                    || e.details.iter().any(|d| d.to_lowercase().contains(&q));
                if q_ok {
                    timeline.push(TimelineRow::Tweak {
                        orig_idx,
                        timestamp: e.timestamp.clone(),
                        entry: e,
                    });
                }
            }
        }

        if bk.section != BackupSection::Tweaks
            && (bk.section == BackupSection::Cleanup || bk.filter != BackupFilter::Restored)
        {
            for (idx, m) in bk.cleanup_backups.iter().enumerate() {
                let ts = format_datetime(m.created_at);
                let q_ok = q.is_empty()
                    || m.label.to_lowercase().contains(&q)
                    || m.id.to_lowercase().contains(&q)
                    || ts.to_lowercase().contains(&q)
                    || "清理备份".contains(&q);
                if q_ok {
                    timeline.push(TimelineRow::Cleanup {
                        idx,
                        timestamp: ts,
                        manifest: m,
                    });
                }
            }
        }

        timeline.sort_by(|a, b| b.timestamp().cmp(a.timestamp()));

        let auto_bk_enabled = self.ctx.settings().m2_backup_before_clean;
        let mut list_col = div().w_full().min_w_0().flex().flex_col().gap(px(10.));

        if bk.section == BackupSection::Cleanup && !auto_bk_enabled {
            list_col = list_col.child(
                inset_card()
                    .w_full()
                    .min_w_0()
                    .px(px(14.))
                    .py(px(10.))
                    .border_color(with_alpha(p.warn, 0.45))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .text_size(px(12.5))
                            .text_color(p.body)
                            .child(tr(
                                "提示：「系统清理 → 清理前自动备份」当前处于关闭状态，因此垃圾/注册表清理不会自动生成清理备份包",
                                "Auto-backup before clean is currently OFF in System Cleaners",
                            )),
                    )
                    .child(action_button(
                        "bk-enable-auto",
                        tr("立即开启清理前自动备份", "Enable Auto-Backup"),
                        None,
                        false,
                        Some({
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.ctx.settings_mut().m2_backup_before_clean = true;
                                    let _ = this.ctx.save_settings();
                                    this.set_notice(true, "已开启「清理前自动备份」，后续清理将自动在此生成可恢复备份");
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            );
        }

        if timeline.is_empty() {
            list_col = list_col.child(
                card()
                    .w_full()
                    .min_w_0()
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
                            .child(if all_n == 0 {
                                tr("暂无备份与还原记录", "No backup records yet")
                            } else if bk.section == BackupSection::Cleanup && cleanup_n == 0 {
                                tr("暂无清理与卸载备份包", "No cleanup backups yet")
                            } else {
                                tr("当前筛选条件下没有匹配的记录", "No matching records")
                            }),
                    )
                    .child(div().text_size(px(12.5)).text_color(p.muted).child(tr(
                        "在「系统调优」修改设置，或在开启自动备份后执行「系统清理 / 卸载残留清理」，备份都会自动保存在这里",
                        "System Tuning changes and Cleaner/Uninstaller backups appear here automatically",
                    ))),
            );
        } else {
            for row in timeline {
                match row {
                    TimelineRow::Tweak {
                        orig_idx, entry, ..
                    } => {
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
                            .min_w_0()
                            .p(px(15.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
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
                                .min_w_0()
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
                    TimelineRow::Cleanup {
                        idx,
                        timestamp,
                        manifest,
                    } => {
                        let id1 = manifest.id.clone();
                        let id2 = manifest.id.clone();
                        let bk_dir = DataPaths::new(self.ctx.data_dir())
                            .backups()
                            .join(&manifest.id)
                            .to_string_lossy()
                            .to_string();
                        let size_note = if manifest.total_bytes > 0 {
                            format!(" · {}", format_bytes(manifest.total_bytes))
                        } else {
                            String::new()
                        };
                        list_col = list_col.child(
                            card()
                                .w_full()
                                .min_w_0()
                                .p(px(15.))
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
                                                .child(pill(timestamp, p.body, p.surface_2))
                                                .child(pill(
                                                    tr("清理备份", "Cleanup"),
                                                    p.accent,
                                                    p.accent_tint,
                                                ))
                                                .child(pill(
                                                    tr("可恢复", "Restorable"),
                                                    p.ok,
                                                    with_alpha(p.ok, 0.14),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .whitespace_normal()
                                                .text_size(px(14.))
                                                .font_semibold()
                                                .text_color(p.fg)
                                                .child(format!(
                                                    "{} · {}",
                                                    manifest.label, manifest.id
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .child(format!(
                                                    "包含 {} 个文件 + {} 份注册表备份（{} 条键值）{size_note}",
                                                    manifest.files.len(),
                                                    manifest.registry_files.len(),
                                                    manifest.registry_entries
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
                                        .child(action_button(
                                            ElementId::Name(format!("bk-cln-dir-{idx}").into()),
                                            tr("打开文件位置", "Open Folder"),
                                            Some(Glyph::Folder),
                                            false,
                                            Some({
                                                let e = cx.entity();
                                                move |_w: &mut Window, cx: &mut App| {
                                                    let d = bk_dir.clone();
                                                    e.update(cx, |this, cx| {
                                                        if let Err(err) = open_folder(&d) {
                                                            this.set_notice(false, err);
                                                        }
                                                        cx.notify();
                                                    });
                                                }
                                            }),
                                        ))
                                        .child(action_button(
                                            ElementId::Name(format!("bk-cln-rst-{idx}").into()),
                                            if bk.busy {
                                                tr("恢复中…", "Restoring…")
                                            } else {
                                                tr("一键恢复", "Restore")
                                            },
                                            Some(Glyph::Undo),
                                            true,
                                            (!bk.busy).then(|| {
                                                let e = cx.entity();
                                                move |_w: &mut Window, cx: &mut App| {
                                                    let id = id1.clone();
                                                    e.update(cx, |this, cx| {
                                                        this.restore_cleanup_backup(id, cx);
                                                    });
                                                }
                                            }),
                                        ))
                                        .child(trash_icon_button(
                                            ElementId::Name(format!("bk-cln-del-{idx}").into()),
                                            "删除清理备份",
                                            (!bk.busy).then(|| {
                                                let e = cx.entity();
                                                move |_w: &mut Window, cx: &mut App| {
                                                    let id = id2.clone();
                                                    e.update(cx, |this, cx| {
                                                        this.delete_cleanup_backup(id, cx);
                                                    });
                                                }
                                            }),
                                        )),
                                ),
                        );
                    }
                }
            }
        }

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .max_w(px(1080.))
                    .mx_auto()
                    .pr(px(16.))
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
