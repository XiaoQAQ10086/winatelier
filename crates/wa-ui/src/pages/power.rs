//! Power Plans page (M4 PowerSettingsExplorer port) — faithful 1:1 GPUI layout.
//!
//! - Left virtualised table grouped by collapsible Subgroup header rows
//!   (preserving exact PowerSettingsExplorer enumeration order without repeating
//!   the subgroup name on every single row; double-click opens exact Regedit key)
//! - Right structured Scheme Table matching PowerSettingsExplorer:
//!   - Real editable numeric `Input` fields for ranged settings (validated via
//!     `pending_value_valid` against min/max/increment with live invalid border)
//!   - Clean compact dropdown/picker showing exact `PossibleValue::option_label()`
//!     for enum settings
//!   - Auto-displays AC & DC columns on mobile/laptop with AC/DC explanation +
//!     manual DC override
//!   - Custom plan creation/deletion, active plan locking, classic powercfg
//!     launcher, hidden-attribute toggles, transactional apply, and rollback
//! - No Refresh / XML Import-Export / Save Script buttons per user requirement

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::power::format::pending_value_valid;
use wa_app::power::{
    ChangeKey, Channel, PendingChange, PendingMap, PortableConfigPreview, PowerGuid, PowerService,
    SchemeTab, Setting, SettingKind, Snapshot, read_index,
};

use crate::i18n::tr;
use crate::icons::{Glyph, icon, sliding_segmented_toned};
use crate::theme::{pal, with_alpha};
use crate::widgets::{
    action_button, card, divider, inset_card, pill, small_button, uniform_list_with_scrollbar,
};
use crate::{GAP, SIDEBAR_W, WinAtelierApp};

#[derive(Clone, Debug)]
enum PowerListRow {
    Subgroup {
        guid: String,
        name: String,
        count: usize,
        collapsed: bool,
    },
    Setting {
        flat_idx: usize,
        setting: Setting,
    },
}

pub struct PowerUiState {
    pub tab: SchemeTab,
    pub query: String,
    pub snap: Option<Snapshot>,
    pub loading: bool,
    pub busy: bool,
    pub selected: Option<usize>,
    pub collapsed_groups: HashSet<String>,
    pub pending: PendingMap,
    pub hidden_pending: HashMap<(String, String), bool>,
    pub values: HashMap<ChangeKey, u32>,
    pub invalid: HashSet<ChangeKey>,
    pub detail: String,
    pub scroll: UniformListScrollHandle,
    pub show_create_form: bool,
    pub create_name: String,
    pub create_activate: bool,
    pub show_export_modal: bool,
    pub export_name: String,
    pub pending_import: Option<(PortableConfigPreview, String)>,
    pub confirm_unhide_all: bool,
    /// Currently open enum dropdown `(scheme_guid, channel)`.
    pub open_picker: Option<(String, Channel)>,
    /// Per-(scheme_guid, channel) numeric text inputs for ranged settings.
    pub range_inputs: HashMap<(String, Channel), Entity<InputState>>,
    pub range_subs: Vec<Subscription>,
    /// Set whenever selected setting or snapshot changes so inputs sync to live values.
    pub range_inputs_dirty: bool,
}

impl PowerUiState {
    pub fn new() -> Self {
        Self {
            tab: SchemeTab::Schemes,
            query: String::new(),
            snap: None,
            loading: false,
            busy: false,
            selected: None,
            collapsed_groups: HashSet::new(),
            pending: PendingMap::new(),
            hidden_pending: HashMap::new(),
            values: HashMap::new(),
            invalid: HashSet::new(),
            detail: String::new(),
            scroll: UniformListScrollHandle::new(),
            show_create_form: false,
            create_name: String::new(),
            create_activate: true,
            show_export_modal: false,
            export_name: String::new(),
            pending_import: None,
            confirm_unhide_all: false,
            open_picker: None,
            range_inputs: HashMap::new(),
            range_subs: Vec::new(),
            range_inputs_dirty: true,
        }
    }

    pub fn pending_total(&self) -> usize {
        self.pending.len() + self.hidden_pending.len()
    }
}

impl WinAtelierApp {
    pub fn load_power_snapshot(&mut self, cx: &mut Context<Self>) {
        if self.power.loading {
            return;
        }
        self.power.loading = true;
        let dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let snap = cx
                .background_executor()
                .spawn(async move { PowerService::new(dir).snapshot() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.power.snap = Some(snap);
                app.power.loading = false;
                if app.power.selected.is_none() {
                    app.select_power_setting(0);
                } else if let Some(idx) = app.power.selected {
                    app.select_power_setting(idx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn build_power_rows(&self) -> Vec<PowerListRow> {
        let Some(ref snap) = self.power.snap else {
            return Vec::new();
        };
        let q = self.power.query.trim().to_lowercase();
        let searching = !q.is_empty();
        let mut out = Vec::new();
        let mut flat_idx = 0usize;
        for sg in &snap.subgroups {
            let sg_guid = sg.guid.to_string();
            let mut matched = Vec::new();
            for s in &sg.settings {
                let idx = flat_idx;
                flat_idx += 1;
                if !searching
                    || s.name.to_lowercase().contains(&q)
                    || s.subgroup_name.to_lowercase().contains(&q)
                    || s.guid.to_string().to_lowercase().contains(&q)
                    || s.description.to_lowercase().contains(&q)
                {
                    matched.push((idx, s.clone()));
                }
            }
            if matched.is_empty() {
                continue;
            }
            let collapsed = !searching && self.power.collapsed_groups.contains(&sg_guid);
            out.push(PowerListRow::Subgroup {
                guid: sg_guid,
                name: sg.name.clone(),
                count: matched.len(),
                collapsed,
            });
            if !collapsed {
                for (idx, setting) in matched {
                    out.push(PowerListRow::Setting {
                        flat_idx: idx,
                        setting,
                    });
                }
            }
        }
        out
    }

    fn select_power_setting(&mut self, flat_idx: usize) {
        let Some(ref snap) = self.power.snap else {
            return;
        };
        let flat = snap.flat_settings();
        let Some(setting) = flat.get(flat_idx).copied().cloned() else {
            return;
        };
        self.power.selected = Some(flat_idx);
        self.power.open_picker = None;
        self.power.invalid.clear();
        self.power.range_inputs_dirty = true;
        let svc = PowerService::new(self.ctx.data_dir());
        self.power.detail = svc.detail_text(snap, &setting);
        for sch in snap.schemes.iter().chain(snap.overlays.iter()) {
            for ch in [Channel::Ac, Channel::Dc] {
                if let Ok(val) = read_index(&sch.guid, &setting.subgroup, &setting.guid, ch) {
                    let ck = ChangeKey {
                        scheme: sch.guid.to_string(),
                        subgroup: setting.subgroup.to_string(),
                        setting: setting.guid.to_string(),
                        channel: ch,
                    };
                    self.power.values.insert(ck, val);
                }
            }
        }
    }

    fn effective_power_val(&self, scheme: &PowerGuid, s: &Setting, ch: Channel) -> Option<u32> {
        let ck = ChangeKey {
            scheme: scheme.to_string(),
            subgroup: s.subgroup.to_string(),
            setting: s.guid.to_string(),
            channel: ch,
        };
        if let Some(&v) = self.power.pending.get(&ck) {
            return Some(v);
        }
        self.power.values.get(&ck).copied()
    }

    fn is_power_pending(&self, scheme: &PowerGuid, s: &Setting, ch: Channel) -> bool {
        let ck = ChangeKey {
            scheme: scheme.to_string(),
            subgroup: s.subgroup.to_string(),
            setting: s.guid.to_string(),
            channel: ch,
        };
        self.power.pending.contains_key(&ck)
    }

    fn is_power_invalid(&self, scheme: &PowerGuid, s: &Setting, ch: Channel) -> bool {
        let ck = ChangeKey {
            scheme: scheme.to_string(),
            subgroup: s.subgroup.to_string(),
            setting: s.guid.to_string(),
            channel: ch,
        };
        self.power.invalid.contains(&ck)
    }

    fn stage_power_value(&mut self, scheme: PowerGuid, s: &Setting, ch: Channel, value: u32) {
        let ck = ChangeKey {
            scheme: scheme.to_string(),
            subgroup: s.subgroup.to_string(),
            setting: s.guid.to_string(),
            channel: ch,
        };
        self.power.invalid.remove(&ck);
        if self.power.values.get(&ck).copied() == Some(value) {
            self.power.pending.remove(&ck);
        } else {
            self.power.pending.insert(ck, value);
        }
    }

    /// Ensure ranged numeric `InputState` entities exist and mirror current
    /// selected setting's live/pending values (matches PowerSettingsExplorer).
    pub fn sync_power_range_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.power.range_inputs_dirty {
            return;
        }
        let Some(ref snap) = self.power.snap else {
            return;
        };
        let sel = self
            .power
            .selected
            .and_then(|i| snap.flat_settings().get(i).copied().cloned());
        let Some(setting) = sel else {
            self.power.range_inputs_dirty = false;
            return;
        };
        let scheme_guids: Vec<PowerGuid> = snap
            .schemes
            .iter()
            .chain(snap.overlays.iter())
            .map(|s| s.guid)
            .collect();

        for guid in scheme_guids {
            for ch in [Channel::Ac, Channel::Dc] {
                let g_str = guid.to_string();
                let key = (g_str.clone(), ch);
                let val_str = self
                    .effective_power_val(&guid, &setting, ch)
                    .map(|v| v.to_string())
                    .unwrap_or_default();

                if let Some(ent) = self.power.range_inputs.get(&key).cloned() {
                    ent.update(cx, |st, cx| st.set_value(val_str, window, cx));
                } else {
                    let ent = cx.new(|cx| {
                        let mut st = InputState::new(window, cx).placeholder("数值");
                        st.set_value(val_str, window, cx);
                        st
                    });
                    let g_sub = guid;
                    let sub = cx.subscribe_in(&ent, window, move |this, st, ev, _, cx| {
                        if !matches!(ev, InputEvent::Change) {
                            return;
                        }
                        let raw = st.read(cx).value().trim().to_string();
                        let cur_setting = this.power.snap.as_ref().and_then(|sn| {
                            this.power
                                .selected
                                .and_then(|i| sn.flat_settings().get(i).copied().cloned())
                        });
                        let Some(s) = cur_setting else {
                            return;
                        };
                        let ck = ChangeKey {
                            scheme: g_sub.to_string(),
                            subgroup: s.subgroup.to_string(),
                            setting: s.guid.to_string(),
                            channel: ch,
                        };
                        if let Ok(parsed) = raw.parse::<u32>()
                            && pending_value_valid(&s, parsed)
                        {
                            this.stage_power_value(g_sub, &s, ch, parsed);
                        } else {
                            this.power.invalid.insert(ck);
                        }
                        cx.notify();
                    });
                    self.power.range_inputs.insert(key, ent);
                    self.power.range_subs.push(sub);
                }
            }
        }
        self.power.range_inputs_dirty = false;
    }

    fn apply_power_pending(&mut self, cx: &mut Context<Self>) {
        if self.power.busy || self.power.pending_total() == 0 || !self.power.invalid.is_empty() {
            return;
        }
        let changes: Vec<PendingChange> = self
            .power
            .pending
            .iter()
            .filter_map(|(k, &value)| {
                Some(PendingChange {
                    scheme: PowerGuid::parse(&k.scheme)?,
                    subgroup: PowerGuid::parse(&k.subgroup)?,
                    setting: PowerGuid::parse(&k.setting)?,
                    channel: k.channel,
                    value,
                })
            })
            .collect();
        let hidden: Vec<(PowerGuid, PowerGuid, bool)> = self
            .power
            .hidden_pending
            .iter()
            .filter_map(|((sg, st), &h)| Some((PowerGuid::parse(sg)?, PowerGuid::parse(st)?, h)))
            .collect();
        self.power.busy = true;
        let dir = self.ctx.data_dir().to_path_buf();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { PowerService::new(dir).apply_batch(&changes, &hidden) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.power.busy = false;
                match res {
                    Ok(rep) => {
                        app.power.pending.clear();
                        app.power.hidden_pending.clear();
                        app.power.invalid.clear();
                        app.set_notice(true, rep.message);
                        app.load_power_snapshot(cx);
                    }
                    Err(e) => app.set_notice(false, e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_power_page(&self, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let pw = &self.power;
        let pending_n = pw.pending_total();
        let has_invalid = !pw.invalid.is_empty();
        let rollback_avail = pw.snap.as_ref().is_some_and(|s| s.rollback_available);
        let is_mobile = true;

        let header = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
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
                                    .child(tr("电源计划", "Power Plans")),
                            )
                            .when_some(
                                pw.snap.as_ref().and_then(|s| s.locked.as_ref()),
                                |el, lk| {
                                    el.child(pill(
                                        format!("已锁定：{}", lk.name),
                                        p.ok,
                                        with_alpha(p.ok, 0.14),
                                    ))
                                },
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.muted)
                            .child(tr(
                                "按子组折叠展示（双击任意项直接定位注册表）· AC = 接通电源，DC = 使用电池 · 支持导出/导入共享配置",
                                "Grouped by subgroup (double-click opens Regedit) · AC = Plugged in, DC = On battery · Shareable config import/export",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(action_button(
                        "pwr-export-cfg",
                        tr("导出配置", "Export Config"),
                        None,
                        false,
                        (!pw.busy && pw.snap.is_some()).then(|| {
                            let e = cx.entity();
                            move |w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    let default_name = this
                                        .power
                                        .snap
                                        .as_ref()
                                        .and_then(|sn| {
                                            sn.schemes
                                                .iter()
                                                .find(|s| s.guid == sn.active_scheme)
                                                .map(|s| s.name.clone())
                                        })
                                        .unwrap_or_else(|| "自定义电源配置".to_string());
                                    this.power.export_name = default_name.clone();
                                    this.pwr_export_name_input
                                        .update(cx, |st, cx| st.set_value(default_name, w, cx));
                                    this.power.show_export_modal = true;
                                    this.power.open_picker = None;
                                    cx.notify();
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "pwr-import-cfg",
                        tr("导入配置", "Import Config"),
                        None,
                        false,
                        (!pw.busy && pw.snap.is_some()).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    let Some(snap) = this.power.snap.clone() else {
                                        return;
                                    };
                                    let data_dir = this.ctx.data_dir().to_path_buf();
                                    this.power.busy = true;
                                    this.power.open_picker = None;
                                    cx.notify();
                                    cx.spawn(async move |this, cx| {
                                        let res = cx
                                            .background_executor()
                                            .spawn(async move {
                                                let Some(path_str) =
                                                    wa_app::pick_file_dialog_filtered(
                                                        "选择电源配置文件（WinAtelier JSON / XML）",
                                                        &[
                                                            (
                                                                "电源配置文件 (*.json;*.xml)",
                                                                "*.json;*.xml",
                                                            ),
                                                            ("所有文件 (*.*)", "*.*"),
                                                        ],
                                                    )
                                                else {
                                                    return Ok(None);
                                                };
                                                let text = std::fs::read_to_string(&path_str)
                                                    .map_err(|e| format!("读取配置文件失败：{e}"))?;
                                                let fallback_name = std::path::Path::new(&path_str)
                                                    .file_stem()
                                                    .and_then(|s| s.to_str())
                                                    .unwrap_or("导入的电源计划");
                                                let preview = PowerService::new(&data_dir)
                                                    .preview_portable_config(
                                                        &snap,
                                                        &text,
                                                        fallback_name,
                                                    )?;
                                                Ok::<_, String>(Some((preview, text)))
                                            })
                                            .await;
                                        let _ = this.update(cx, |app, cx| {
                                            app.power.busy = false;
                                            match res {
                                                Ok(Some((preview, text))) => {
                                                    app.power.pending_import =
                                                        Some((preview, text));
                                                }
                                                Ok(None) => {}
                                                Err(err) => app.set_notice(false, err),
                                            }
                                            cx.notify();
                                        });
                                    })
                                    .detach();
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "pwr-unhide-all",
                        if pw.confirm_unhide_all {
                            tr("确认取消隐藏全部", "Confirm Unhide All")
                        } else {
                            tr("取消隐藏全部", "Unhide All")
                        },
                        None,
                        false,
                        (!pw.busy && pw.snap.is_some()).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    if !this.power.confirm_unhide_all {
                                        this.power.confirm_unhide_all = true;
                                        this.set_notice(
                                            false,
                                            "再次点击「确认取消隐藏全部」将在 Windows 经典电源选项中显示所有隐藏设置",
                                        );
                                        cx.notify();
                                    } else {
                                        this.power.confirm_unhide_all = false;
                                        if let Some(snap) = this.power.snap.clone() {
                                            this.power.busy = true;
                                            let data_dir = this.ctx.data_dir().to_path_buf();
                                            cx.notify();
                                            cx.spawn(async move |this, cx| {
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        PowerService::new(&data_dir)
                                                            .apply_unhide_all(&snap)
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |app, cx| {
                                                    app.power.busy = false;
                                                    match res {
                                                        Ok(rep) => {
                                                            app.power.hidden_pending.clear();
                                                            app.set_notice(true, rep.message);
                                                            app.load_power_snapshot(cx);
                                                        }
                                                        Err(err) => app.set_notice(false, err),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }
                                    }
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "pwr-rollback",
                        tr("撤销上次应用", "Rollback"),
                        Some(Glyph::Undo),
                        false,
                        (rollback_avail && !pw.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.power.busy = true;
                                    let data_dir = this.ctx.data_dir().to_path_buf();
                                    cx.notify();
                                    cx.spawn(async move |this, cx| {
                                        let res = cx
                                            .background_executor()
                                            .spawn(async move {
                                                PowerService::new(&data_dir).rollback_last()
                                            })
                                            .await;
                                        let _ = this.update(cx, |app, cx| {
                                            app.power.busy = false;
                                            match res {
                                                Ok(m) => {
                                                    app.power.pending.clear();
                                                    app.power.hidden_pending.clear();
                                                    app.power.invalid.clear();
                                                    app.set_notice(true, m);
                                                    app.load_power_snapshot(cx);
                                                }
                                                Err(err) => app.set_notice(false, err),
                                            }
                                            cx.notify();
                                        });
                                    })
                                    .detach();
                                });
                            }
                        }),
                    ))
                    .child(action_button(
                        "pwr-apply",
                        if has_invalid {
                            tr("输入超出范围", "Invalid value").to_string()
                        } else {
                            format!("{} ({pending_n})", tr("应用更改", "Apply"))
                        },
                        Some(Glyph::Check),
                        true,
                        (pending_n > 0 && !has_invalid && !pw.busy).then(|| {
                            let e = cx.entity();
                            move |_w: &mut Window, cx: &mut App| {
                                e.update(cx, |this, cx| {
                                    this.apply_power_pending(cx);
                                    cx.notify();
                                });
                            }
                        }),
                    )),
            );

        // Left: subgroup-grouped virtualized settings table (NO subgroup repeated per row!)
        let page_w = (self.win_w - (SIDEBAR_W + 32.0 + GAP)).max(560.0);
        let right_w = if is_mobile {
            (page_w * 0.54).clamp(430.0, 580.0)
        } else {
            (page_w * 0.48).clamp(390.0, 520.0)
        };
        let left_w = (page_w - right_w - GAP).max(300.0);
        let show_guid = left_w >= 560.0;

        let rows = self.build_power_rows();
        let left_card: Div = if pw.snap.is_some() {
            let count = rows.len();
            let rows_arc = Arc::new(rows);
            let selected = pw.selected;
            let hidden_pend = pw.hidden_pending.clone();

            let table_hdr = div()
                .w_full()
                .h(px(34.))
                .pl(px(12.))
                .pr(px(20.))
                .gap(px(10.))
                .flex()
                .flex_row()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .font_semibold()
                        .text_color(p.muted)
                        .child(tr(
                            "子组 / 电源设置（双击进注册表）",
                            "Subgroup / Setting (dbl-click Regedit)",
                        )),
                )
                .child(
                    div()
                        .w(px(48.))
                        .flex_shrink_0()
                        .text_center()
                        .text_size(px(12.5))
                        .font_semibold()
                        .text_color(p.muted)
                        .child(tr("隐藏", "Hide")),
                )
                .when(show_guid, |el| {
                    el.child(
                        div()
                            .w(px(230.))
                            .flex_shrink_0()
                            .text_size(px(12.5))
                            .font_semibold()
                            .text_color(p.muted)
                            .child("GUID"),
                    )
                });

            let list = uniform_list(
                "wa-power-list",
                count,
                cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                    let p = pal();
                    let hover_bg = with_alpha(p.accent, if p.dark { 0.14 } else { 0.08 });
                    let mut out = Vec::with_capacity(range.len());
                    for row_i in range {
                        let el: AnyElement = match &rows_arc[row_i] {
                            PowerListRow::Subgroup {
                                guid,
                                name,
                                count,
                                collapsed,
                            } => {
                                let g_click = guid.clone();
                                let arrow = if *collapsed { "▸" } else { "▾" };
                                div()
                                    .id(ElementId::Name(format!("pwr-sg-{row_i}").into()))
                                    .w_full()
                                    .h(px(34.))
                                    .pl(px(12.))
                                    .pr(px(20.))
                                    .gap(px(8.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .bg(with_alpha(p.surface_2, 0.85))
                                    .border_b_1()
                                    .border_color(p.separator)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.surface_3))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.power.collapsed_groups.remove(&g_click) {
                                            this.power.collapsed_groups.insert(g_click.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(12.))
                                            .text_size(px(12.))
                                            .text_color(p.accent)
                                            .child(arrow),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(12.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .truncate()
                                            .child(name.clone()),
                                    )
                                    .child(pill(format!("{count}"), p.muted, p.surface))
                                    .into_any_element()
                            }
                            PowerListRow::Setting { flat_idx, setting } => {
                                let idx = *flat_idx;
                                let is_sel = selected == Some(idx);
                                let hk = (setting.subgroup.to_string(), setting.guid.to_string());
                                let is_hidden =
                                    hidden_pend.get(&hk).copied().unwrap_or(setting.hidden);
                                let reg_path = setting.registry_path();
                                div()
                                    .id(ElementId::Name(format!("pwr-row-{idx}").into()))
                                    .w_full()
                                    .h(px(34.))
                                    .pl(px(26.))
                                    .pr(px(20.))
                                    .gap(px(10.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .bg(if is_sel {
                                        p.accent_tint
                                    } else {
                                        with_alpha(p.surface, 0.0)
                                    })
                                    .border_b_1()
                                    .border_color(p.separator)
                                    .cursor_pointer()
                                    .when(!is_sel, |el| el.hover(move |st| st.bg(hover_bg)))
                                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                                        this.select_power_setting(idx);
                                        if ev.click_count() >= 2
                                            && let Err(err) = wa_app::open_regedit_key(&reg_path)
                                        {
                                            this.set_notice(false, err);
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(13.))
                                            .when(is_sel, |el| el.font_semibold())
                                            .text_color(if is_sel { p.accent } else { p.fg })
                                            .truncate()
                                            .child(setting.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .id(ElementId::Name(format!("pwr-hide-{idx}").into()))
                                            .w(px(48.))
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .on_click(cx.listener({
                                                let orig_hidden = setting.hidden;
                                                move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    let next = !is_hidden;
                                                    if next == orig_hidden {
                                                        this.power.hidden_pending.remove(&hk);
                                                    } else {
                                                        this.power
                                                            .hidden_pending
                                                            .insert(hk.clone(), next);
                                                    }
                                                    cx.notify();
                                                }
                                            }))
                                            .child(
                                                div()
                                                    .w(px(16.))
                                                    .h(px(16.))
                                                    .rounded(px(4.))
                                                    .border_1()
                                                    .border_color(if is_hidden {
                                                        p.accent
                                                    } else {
                                                        p.border
                                                    })
                                                    .bg(if is_hidden {
                                                        p.accent
                                                    } else {
                                                        p.surface
                                                    })
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .when(is_hidden, |el| {
                                                        el.child(icon(
                                                            Glyph::Check,
                                                            11.0,
                                                            p.on_accent,
                                                        ))
                                                    }),
                                            ),
                                    )
                                    .when(show_guid, |el| {
                                        el.child(
                                            div()
                                                .w(px(230.))
                                                .flex_shrink_0()
                                                .text_size(px(11.5))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(setting.guid.to_string()),
                                        )
                                    })
                                    .into_any_element()
                            }
                        };
                        out.push(el);
                    }
                    out
                }),
            )
            .track_scroll(&pw.scroll)
            .size_full();

            card()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(div().p(px(10.)).child(Input::new(&self.pwr_query_input)))
                .child(divider())
                .child(table_hdr)
                .child(divider())
                .child(uniform_list_with_scrollbar("wa-power-sb", list, &pw.scroll))
        } else {
            card()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_size(px(13.)).text_color(p.muted).child(tr(
                    "正在读取 Windows 电源计划与全部设置项…",
                    "Loading Windows power settings…",
                )))
        };

        let right_panel = self.render_power_right_panel(right_w, cx);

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
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .gap(px(GAP))
                    .child(left_card)
                    .child(right_panel),
            )
    }

    fn render_power_right_panel(&self, right_w: f32, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let pw = &self.power;
        let Some(ref snap) = pw.snap else {
            return card().w(px(right_w)).h_full().p(px(16.));
        };

        let sel_setting: Option<Setting> = pw
            .selected
            .and_then(|i| snap.flat_settings().get(i).copied().cloned());
        let schemes = match pw.tab {
            SchemeTab::Schemes => &snap.schemes,
            SchemeTab::Overlays => &snap.overlays,
        };
        let show_dc = true;

        // PowerSettingsExplorer structured Scheme Table Header
        let mut table_box = inset_card()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .h(px(32.))
                    .px(px(10.))
                    .gap(px(8.))
                    .bg(with_alpha(p.surface_3, 0.55))
                    .border_b_1()
                    .border_color(p.separator)
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .w(px(146.))
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .font_semibold()
                            .text_color(p.muted)
                            .whitespace_nowrap()
                            .child(tr("电源计划", "Power Scheme")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .font_semibold()
                            .text_color(p.muted)
                            .whitespace_nowrap()
                            .truncate()
                            .child("AC (接通电源)"),
                    )
                    .when(show_dc, |el| {
                        el.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.))
                                .font_semibold()
                                .text_color(p.muted)
                                .whitespace_nowrap()
                                .truncate()
                                .child("DC (使用电池)"),
                        )
                    })
                    .child(
                        div()
                            .w(px(98.))
                            .flex_shrink_0()
                            .text_right()
                            .text_size(px(12.))
                            .font_semibold()
                            .text_color(p.muted)
                            .whitespace_nowrap()
                            .child(tr("操作", "Actions")),
                    ),
            );

        for (si, sch) in schemes.iter().enumerate() {
            let is_active = sch.guid == snap.active_scheme;
            let is_locked = snap
                .locked
                .as_ref()
                .is_some_and(|l| l.guid.eq_ignore_ascii_case(&sch.guid.to_string()));
            let is_builtin = snap.is_builtin_scheme(&sch.guid);
            let guid = sch.guid;
            let g_str = guid.to_string();
            let name = sch.name.clone();

            let render_cell = |ch: Channel| -> AnyElement {
                let Some(ref s) = sel_setting else {
                    return div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child("—")
                        .into_any_element();
                };
                let cur = self.effective_power_val(&guid, s, ch);
                let is_pend = self.is_power_pending(&guid, s, ch);
                let is_inv = self.is_power_invalid(&guid, s, ch);
                match &s.kind {
                    SettingKind::Enum { values } if !values.is_empty() => {
                        let cur_lbl = cur
                            .and_then(|v| values.iter().find(|pv| pv.index == v))
                            .map(|pv| pv.display_label())
                            .or_else(|| cur.map(|v| format!("#{v}")))
                            .unwrap_or_else(|| "—".into());
                        let pk_key = (g_str.clone(), ch);
                        let is_open = pw.open_picker.as_ref() == Some(&pk_key);
                        let pk_toggle = pk_key.clone();
                        div()
                            .id(ElementId::Name(format!("pk-{si}-{ch:?}").into()))
                            .flex_1()
                            .min_w_0()
                            .h(px(30.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .bg(p.surface)
                            .border_1()
                            .border_color(if is_open || is_pend {
                                p.accent
                            } else {
                                p.border
                            })
                            .cursor_pointer()
                            .overflow_hidden()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(4.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.power.open_picker.as_ref() == Some(&pk_toggle) {
                                    this.power.open_picker = None;
                                } else {
                                    this.power.open_picker = Some(pk_toggle.clone());
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.))
                                    .when(is_pend, |el| el.font_semibold())
                                    .text_color(if is_pend { p.accent } else { p.fg })
                                    .whitespace_nowrap()
                                    .truncate()
                                    .child(cur_lbl),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(11.))
                                    .text_color(if is_open { p.accent } else { p.muted })
                                    .child(if is_open { "▴" } else { "▾" }),
                            )
                            .into_any_element()
                    }
                    SettingKind::Ranged { units, .. } => {
                        let unit_s = units.as_deref().unwrap_or("").to_string();
                        let key = (g_str.clone(), ch);
                        let input_el: AnyElement = if let Some(ent) = pw.range_inputs.get(&key) {
                            div()
                                .flex_1()
                                .min_w_0()
                                .rounded(px(7.))
                                .border_1()
                                .border_color(if is_inv {
                                    p.danger
                                } else if is_pend {
                                    p.accent
                                } else {
                                    p.border
                                })
                                .child(Input::new(ent).appearance(false))
                                .into_any_element()
                        } else {
                            div()
                                .text_size(px(12.))
                                .text_color(p.body)
                                .child(cur.map(|v| v.to_string()).unwrap_or_else(|| "—".into()))
                                .into_any_element()
                        };
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.))
                            .child(input_el)
                            .when(!unit_s.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(p.muted)
                                        .flex_shrink_0()
                                        .child(unit_s),
                                )
                            })
                            .into_any_element()
                    }
                    SettingKind::Enum { .. } | SettingKind::Unsupported => div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child(cur.map(|v| v.to_string()).unwrap_or_else(|| "只读".into()))
                        .into_any_element(),
                }
            };

            let n_lk = name.clone();
            table_box = table_box.child(
                div()
                    .w_full()
                    .px(px(10.))
                    .py(px(8.))
                    .gap(px(8.))
                    .bg(if is_active {
                        with_alpha(p.accent_tint, 0.35)
                    } else {
                        with_alpha(p.surface, 0.0)
                    })
                    .border_b_1()
                    .border_color(p.separator)
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .w(px(146.))
                            .flex_shrink_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(12.5))
                                    .font_semibold()
                                    .text_color(if is_active { p.accent } else { p.fg })
                                    .whitespace_nowrap()
                                    .truncate()
                                    .child(name.clone()),
                            )
                            .when(is_active, |el| {
                                el.child(div().flex_shrink_0().child(pill(
                                    tr("当前", "Active"),
                                    p.ok,
                                    with_alpha(p.ok, 0.14),
                                )))
                            })
                            .when(is_locked, |el| {
                                el.child(div().flex_shrink_0().child(pill(
                                    tr("已锁", "Locked"),
                                    p.accent,
                                    p.accent_tint,
                                )))
                            }),
                    )
                    .child(render_cell(Channel::Ac))
                    .when(show_dc, |el| el.child(render_cell(Channel::Dc)))
                    .child(
                        div()
                            .w(px(98.))
                            .flex_shrink_0()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .flex_wrap()
                            .gap(px(4.))
                            .when(pw.tab == SchemeTab::Schemes && !is_active, |el| {
                                el.child(small_button(
                                    ElementId::Name(format!("pwr-act-{si}").into()),
                                    tr("启用", "Use"),
                                    48.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            e.update(cx, |this, cx| {
                                                let svc = PowerService::new(this.ctx.data_dir());
                                                match svc.set_active_scheme(&guid) {
                                                    Ok(()) => {
                                                        this.set_notice(true, "已切换电源计划");
                                                        this.load_power_snapshot(cx);
                                                    }
                                                    Err(err) => this.set_notice(false, err),
                                                }
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                            })
                            .when(pw.tab == SchemeTab::Schemes, |el| {
                                el.child(small_button(
                                    ElementId::Name(format!("pwr-lk-{si}").into()),
                                    if is_locked {
                                        tr("解锁", "Unlock")
                                    } else {
                                        tr("锁定", "Lock")
                                    },
                                    48.0,
                                    Some({
                                        let e = cx.entity();
                                        move |_w: &mut Window, cx: &mut App| {
                                            e.update(cx, |this, cx| {
                                                let svc = PowerService::new(this.ctx.data_dir());
                                                let res = if is_locked {
                                                    svc.unlock_scheme()
                                                        .map(|()| "已解除电源计划锁定")
                                                } else {
                                                    svc.lock_scheme(&guid, &n_lk)
                                                        .map(|()| "已锁定该电源计划")
                                                };
                                                match res {
                                                    Ok(m) => {
                                                        this.set_notice(true, m);
                                                        this.load_power_snapshot(cx);
                                                    }
                                                    Err(err) => this.set_notice(false, err),
                                                }
                                                cx.notify();
                                            });
                                        }
                                    }),
                                ))
                            })
                            .when(
                                pw.tab == SchemeTab::Schemes && !is_builtin && !is_active,
                                |el| {
                                    el.child(small_button(
                                        ElementId::Name(format!("pwr-del-{si}").into()),
                                        tr("删", "Del"),
                                        34.0,
                                        Some({
                                            let e = cx.entity();
                                            move |_w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    if let Some(snap) = this.power.snap.clone() {
                                                        let svc =
                                                            PowerService::new(this.ctx.data_dir());
                                                        match svc.delete_custom_scheme(&snap, &guid)
                                                        {
                                                            Ok(()) => {
                                                                this.set_notice(
                                                                    true,
                                                                    "已删除自定义电源计划",
                                                                );
                                                                this.load_power_snapshot(cx);
                                                            }
                                                            Err(err) => this.set_notice(false, err),
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    ))
                                },
                            ),
                    ),
            );

            // Full-width single-line enum dropdown panel right below this scheme row
            // so long option names never wrap or get squeezed into narrow AC/DC cells.
            if let Some((ref open_g, open_ch)) = pw.open_picker
                && open_g == &g_str
                && let Some(ref s) = sel_setting
                && let SettingKind::Enum { ref values } = s.kind
                && !values.is_empty()
            {
                let cur_val = self.effective_power_val(&guid, s, open_ch);
                let ch_label = if open_ch == Channel::Ac {
                    "AC (接通电源)"
                } else {
                    "DC (使用电池)"
                };
                let mut menu = div()
                    .w_full()
                    .min_w_0()
                    .px(px(10.))
                    .py(px(8.))
                    .bg(p.surface_2)
                    .border_b_1()
                    .border_color(p.accent)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(11.5))
                                    .font_semibold()
                                    .text_color(p.accent)
                                    .whitespace_nowrap()
                                    .truncate()
                                    .child(format!("{name} · {ch_label}")),
                            )
                            .child(
                                div()
                                    .id(ElementId::Name(format!("pk-close-{si}").into()))
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .text_size(px(11.))
                                    .text_color(p.muted)
                                    .hover(|st| st.bg(p.surface_3))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.power.open_picker = None;
                                        cx.notify();
                                    }))
                                    .child(tr("收起", "Close")),
                            ),
                    );
                for (vi, pv) in values.iter().enumerate() {
                    let sel = cur_val == Some(pv.index);
                    let val_idx = pv.index;
                    let s_clone = s.clone();
                    let hover_bg = with_alpha(p.accent, if p.dark { 0.14 } else { 0.08 });
                    menu = menu.child(
                        div()
                            .id(ElementId::Name(format!("pko-{si}-{open_ch:?}-{vi}").into()))
                            .w_full()
                            .min_w_0()
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .bg(if sel { p.accent_tint } else { p.surface })
                            .border_1()
                            .border_color(if sel { p.accent } else { p.separator })
                            .hover(move |st| st.bg(hover_bg))
                            .cursor_pointer()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.stage_power_value(guid, &s_clone, open_ch, val_idx);
                                this.power.open_picker = None;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.))
                                    .when(sel, |el| el.font_semibold())
                                    .text_color(if sel { p.accent } else { p.fg })
                                    .whitespace_nowrap()
                                    .truncate()
                                    .child(pv.display_label()),
                            )
                            .when(sel, |el| {
                                el.child(div().flex_shrink_0().child(icon(
                                    Glyph::Check,
                                    12.0,
                                    p.accent,
                                )))
                            }),
                    );
                }
                table_box = table_box.child(menu);
            }
        }

        // Range hint banner when selected setting is ranged
        let range_hint: Option<String> = sel_setting.as_ref().and_then(|s| match &s.kind {
            SettingKind::Ranged {
                min,
                max,
                increment,
                units,
            } => Some(format!(
                "允许范围：{min} ～ {max}{}（步进 {increment}）；直接输入数字后点击右上角「应用更改」生效",
                units.as_deref().unwrap_or("")
            )),
            _ => None,
        });

        let mut right_col = div().w_full().flex().flex_col().gap(px(10.)).child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(div().w(px(210.)).child(sliding_segmented_toned(
                    "pwr-scheme-tabs",
                    vec![
                        (tr("电源计划", "Schemes").into(), true),
                        (
                            tr("电源模式覆盖", "Overlays").into(),
                            snap.overlay_supported,
                        ),
                    ],
                    Some(if pw.tab == SchemeTab::Schemes { 0 } else { 1 }),
                    None,
                    28.0,
                    cx.listener(|this, idx: &usize, _, cx| {
                        this.power.tab = if *idx == 0 {
                            SchemeTab::Schemes
                        } else {
                            SchemeTab::Overlays
                        };
                        this.power.open_picker = None;
                        cx.notify();
                    }),
                )))
                .child(action_button(
                    "pwr-new-plan",
                    tr("新建计划", "New Plan"),
                    None,
                    false,
                    Some({
                        let e = cx.entity();
                        move |_w: &mut Window, cx: &mut App| {
                            e.update(cx, |this, cx| {
                                this.power.show_create_form = !this.power.show_create_form;
                                cx.notify();
                            });
                        }
                    }),
                )),
        );

        if pw.show_create_form {
            right_col = right_col.child(
                inset_card()
                    .w_full()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr(
                                "基于当前计划创建自定义电源计划",
                                "Create Custom Power Plan",
                            )),
                    )
                    .child(Input::new(&self.pwr_create_name_input))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                Checkbox::new("pwr-create-act")
                                    .label(tr("创建后立即启用", "Activate immediately"))
                                    .checked(pw.create_activate)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.power.create_activate = *v;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(action_button(
                                        "pwr-create-cancel",
                                        tr("取消", "Cancel"),
                                        None,
                                        false,
                                        Some({
                                            let e = cx.entity();
                                            move |w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    this.power.show_create_form = false;
                                                    this.power.create_name.clear();
                                                    this.pwr_create_name_input
                                                        .update(cx, |s, cx| s.set_value("", w, cx));
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    ))
                                    .child(action_button(
                                        "pwr-create-go",
                                        tr("确认创建", "Create"),
                                        None,
                                        true,
                                        Some({
                                            let e = cx.entity();
                                            move |w: &mut Window, cx: &mut App| {
                                                e.update(cx, |this, cx| {
                                                    let name = this.power.create_name.clone();
                                                    let act = this.power.create_activate;
                                                    let svc =
                                                        PowerService::new(this.ctx.data_dir());
                                                    match svc
                                                        .create_custom_scheme(&name, "", None, act)
                                                    {
                                                        Ok(_) => {
                                                            this.power.show_create_form = false;
                                                            this.power.create_name.clear();
                                                            this.pwr_create_name_input
                                                                .update(cx, |s, cx| {
                                                                    s.set_value("", w, cx)
                                                                });
                                                            this.set_notice(
                                                                true,
                                                                format!(
                                                                    "已创建自定义电源计划「{name}」"
                                                                ),
                                                            );
                                                            this.load_power_snapshot(cx);
                                                        }
                                                        Err(err) => this.set_notice(false, err),
                                                    }
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                    )),
                            ),
                    ),
            );
        }

        if let Some(hint) = range_hint {
            right_col = right_col.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(p.accent_tint)
                    .text_size(px(12.))
                    .text_color(p.accent)
                    .child(hint),
            );
        }

        right_col = right_col
            .child(table_box)
            .child(divider())
            .child(
                div()
                    .text_size(px(12.5))
                    .font_semibold()
                    .text_color(p.muted)
                    .child(tr("设置说明与默认值详情", "Setting Description & Defaults")),
            )
            .child(
                inset_card()
                    .w_full()
                    .p(px(10.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(p.body)
                    .child(if pw.detail.is_empty() {
                        tr("点击左侧电源设置查看说明", "Select a setting on the left").to_string()
                    } else {
                        pw.detail.clone()
                    }),
            );

        card()
            .w(px(right_w))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .overflow_hidden()
            .p(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .h_full()
                    .overflow_y_scrollbar()
                    .child(right_col.pr(px(16.))),
            )
    }

    pub fn render_power_export_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let active_name = self
            .power
            .snap
            .as_ref()
            .and_then(|sn| {
                sn.schemes
                    .iter()
                    .find(|s| s.guid == sn.active_scheme)
                    .map(|s| s.name.clone())
            })
            .unwrap_or_else(|| "当前电源计划".to_string());

        div()
            .id("pwr-export-backdrop")
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .absolute()
            .inset_0()
            .bg(with_alpha(p.bg, if p.dark { 0.65 } else { 0.55 }))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.power.show_export_modal = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("pwr-export-dialog")
                    .w(px(460.))
                    .p(px(20.))
                    .rounded(px(16.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("导出电源配置", "Export Power Profile")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(p.muted)
                            .child(format!(
                                "将导出当前活动电源计划「{active_name}」的全部可编辑参数；其他用户导入时会按下方配置名称自动新建独立电源计划，不会覆盖其系统默认计划"
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_semibold()
                                    .text_color(p.body)
                                    .child(tr("配置文件名称", "Profile Name")),
                            )
                            .child(Input::new(&self.pwr_export_name_input)),
                    )
                    .child(
                        div()
                            .w_full()
                            .pt(px(4.))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.))
                            .child(action_button(
                                "pwr-exp-cancel",
                                tr("取消", "Cancel"),
                                None,
                                false,
                                Some({
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        e.update(cx, |this, cx| {
                                            this.power.show_export_modal = false;
                                            cx.notify();
                                        });
                                    }
                                }),
                            ))
                            .child(action_button(
                                "pwr-exp-go",
                                tr("选择位置并导出", "Choose Path & Export"),
                                None,
                                true,
                                (!self.power.busy).then(|| {
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        e.update(cx, |this, cx| {
                                            let Some(snap) = this.power.snap.clone() else {
                                                return;
                                            };
                                            let profile_name = this.power.export_name.trim().to_string();
                                            let pending = this.power.pending.clone();
                                            let hidden_p = this.power.hidden_pending.clone();
                                            let data_dir = this.ctx.data_dir().to_path_buf();
                                            this.power.show_export_modal = false;
                                            this.power.busy = true;
                                            cx.notify();
                                            let safe_fname: String = profile_name
                                                .chars()
                                                .map(|c| {
                                                    if matches!(
                                                        c,
                                                        '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
                                                    ) {
                                                        '_'
                                                    } else {
                                                        c
                                                    }
                                                })
                                                .collect();
                                            let default_file = if safe_fname.is_empty() {
                                                "WinAtelier-电源配置.json".to_string()
                                            } else {
                                                format!("{safe_fname}.json")
                                            };
                                            cx.spawn(async move |this, cx| {
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        let Some(path_str) =
                                                            wa_app::save_file_dialog_filtered(
                                                                "导出 WinAtelier 电源配置",
                                                                &default_file,
                                                                &[
                                                                    (
                                                                        "WinAtelier 电源配置 (*.json)",
                                                                        "*.json",
                                                                    ),
                                                                    ("所有文件 (*.*)", "*.*"),
                                                                ],
                                                                "json",
                                                            )
                                                        else {
                                                            return Ok(None);
                                                        };
                                                        let pbuf = std::path::PathBuf::from(&path_str);
                                                        let n = PowerService::new(&data_dir)
                                                            .export_portable_config(
                                                                &snap,
                                                                &pending,
                                                                &hidden_p,
                                                                &profile_name,
                                                                &pbuf,
                                                            )?;
                                                        Ok::<_, String>(Some((
                                                            n,
                                                            profile_name,
                                                            path_str,
                                                        )))
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |app, cx| {
                                                    app.power.busy = false;
                                                    match res {
                                                        Ok(Some((n, pname, path_str))) => app.set_notice(
                                                            true,
                                                            format!(
                                                                "已导出电源配置「{pname}」（共 {n} 项参数）至 {path_str}"
                                                            ),
                                                        ),
                                                        Ok(None) => {}
                                                        Err(err) => app.set_notice(false, err),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        });
                                    }
                                }),
                            )),
                    ),
            )
            .into_any_element()
    }

    pub fn render_power_import_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let Some((ref preview, _)) = self.power.pending_import else {
            return div().into_any_element();
        };
        let profile_name = preview.profile_name.clone();
        let source_name = preview.source_scheme_name.clone();
        let target_name = preview.target_plan_name.clone();
        let exported_at = preview.exported_at.clone();
        let count = preview.setting_count;
        let is_xml = preview.is_xml;

        div()
            .id("pwr-import-backdrop")
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .absolute()
            .inset_0()
            .bg(with_alpha(p.bg, if p.dark { 0.65 } else { 0.55 }))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.power.pending_import = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("pwr-import-dialog")
                    .w(px(480.))
                    .p(px(20.))
                    .rounded(px(16.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("确认导入并应用电源计划", "Confirm Power Profile Import")),
                    )
                    .child(
                        inset_card()
                            .w_full()
                            .p(px(12.))
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(p.muted)
                                            .child(tr("配置名称", "Profile Name")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_semibold()
                                            .text_color(p.accent)
                                            .child(profile_name),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(p.muted)
                                            .child(tr("原始基础计划", "Source Plan")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(p.fg)
                                            .child(source_name),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(p.muted)
                                            .child(tr("包含参数数量", "Parameters")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(p.fg)
                                            .child(format!("{count} 项")),
                                    ),
                            )
                            .when(!exported_at.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.muted)
                                                .child(tr("导出时间", "Exported At")),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(p.body)
                                                .child(exported_at),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(8.))
                            .rounded(px(8.))
                            .bg(p.accent_tint)
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(p.accent)
                            .child(if is_xml {
                                "确认后将导入此 XML 电源配置并写入对应参数".to_string()
                            } else {
                                format!(
                                    "确认后将自动新建独立电源计划「{target_name}」并设为当前计划，不会修改或覆盖系统原有的平衡 / 高性能 / 节能计划"
                                )
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .pt(px(4.))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.))
                            .child(action_button(
                                "pwr-imp-cancel",
                                tr("取消", "Cancel"),
                                None,
                                false,
                                Some({
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        e.update(cx, |this, cx| {
                                            this.power.pending_import = None;
                                            cx.notify();
                                        });
                                    }
                                }),
                            ))
                            .child(action_button(
                                "pwr-imp-go",
                                tr("确认应用该电源计划", "Confirm & Apply"),
                                None,
                                true,
                                (!self.power.busy).then(|| {
                                    let e = cx.entity();
                                    move |_w: &mut Window, cx: &mut App| {
                                        e.update(cx, |this, cx| {
                                            let Some((_, text)) = this.power.pending_import.take()
                                            else {
                                                return;
                                            };
                                            let Some(snap) = this.power.snap.clone() else {
                                                return;
                                            };
                                            let data_dir = this.ctx.data_dir().to_path_buf();
                                            this.power.busy = true;
                                            cx.notify();
                                            cx.spawn(async move |this, cx| {
                                                let res = cx
                                                    .background_executor()
                                                    .spawn(async move {
                                                        PowerService::new(&data_dir)
                                                            .import_portable_config(&snap, &text)
                                                    })
                                                    .await;
                                                let _ = this.update(cx, |app, cx| {
                                                    app.power.busy = false;
                                                    match res {
                                                        Ok(rep) => {
                                                            app.power.pending.clear();
                                                            app.power.hidden_pending.clear();
                                                            app.power.invalid.clear();
                                                            app.set_notice(true, rep.message);
                                                            app.load_power_snapshot(cx);
                                                        }
                                                        Err(err) => app.set_notice(false, err),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        });
                                    }
                                }),
                            )),
                    ),
            )
            .into_any_element()
    }
}
