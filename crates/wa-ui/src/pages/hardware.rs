//! Dedicated Hardware & System Overview page — Apple macOS "About This Mac"
//! inspired single-frame overview plus 8 individual per-hardware deep detail tabs
//! with custom vector icons and full professional specifications.

use gpui_kit::component::StyledExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use wa_app::tweak::hardware::HardwareOverview;

use crate::i18n::tr;
use crate::icons::{Glyph, icon, sliding_segmented_toned};
use crate::theme::{hex, pal, row_press_bg, with_alpha};
use crate::widgets::{action_button, card, divider, inset_card, pill};
use crate::{GAP, WinAtelierApp};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HardwareTab {
    #[default]
    Overview,
    Cpu,
    Board,
    Gpu,
    Monitor,
    Memory,
    Storage,
    Network,
    Audio,
}

impl HardwareTab {
    pub const ALL: [Self; 9] = [
        Self::Overview,
        Self::Cpu,
        Self::Board,
        Self::Gpu,
        Self::Monitor,
        Self::Memory,
        Self::Storage,
        Self::Network,
        Self::Audio,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::Overview => 0,
            Self::Cpu => 1,
            Self::Board => 2,
            Self::Gpu => 3,
            Self::Monitor => 4,
            Self::Memory => 5,
            Self::Storage => 6,
            Self::Network => 7,
            Self::Audio => 8,
        }
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL.get(i).copied().unwrap_or(Self::Overview)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => tr("硬件概览", "Overview"),
            Self::Cpu => tr("处理器", "CPU"),
            Self::Board => tr("主板", "Board"),
            Self::Gpu => tr("显卡", "GPU"),
            Self::Monitor => tr("显示器", "Display"),
            Self::Memory => tr("内存", "RAM"),
            Self::Storage => tr("硬盘", "Disk"),
            Self::Network => tr("网卡", "NIC"),
            Self::Audio => tr("声卡", "Audio"),
        }
    }
}

fn fmt_gb(gb: f64) -> String {
    if gb >= 1000.0 {
        format!("{:.2} TB", gb / 1000.0)
    } else if (gb - gb.round()).abs() < 0.08 {
        format!("{:.0} GB", gb)
    } else {
        format!("{gb:.1} GB")
    }
}

fn fmt_cache_kb(kb: u32) -> String {
    if kb >= 1024 {
        if kb.is_multiple_of(1024) {
            format!("{} MB", kb / 1024)
        } else {
            format!("{:.1} MB", kb as f64 / 1024.0)
        }
    } else if kb > 0 {
        format!("{kb} KB")
    } else {
        "—".into()
    }
}

fn kv_row(k: &'static str, v: String) -> Div {
    let p = pal();
    div()
        .w_full()
        .py(px(6.))
        .flex()
        .flex_row()
        .items_start()
        .gap(px(14.))
        .child(
            div()
                .w(px(132.))
                .flex_shrink_0()
                .text_size(px(12.5))
                .font_semibold()
                .text_color(p.muted)
                .child(k),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .text_size(px(13.))
                .text_color(p.fg)
                .child(if v.trim().is_empty() {
                    "—".to_string()
                } else {
                    v
                }),
        )
}

fn spec_grid_item(k: &'static str, v: String) -> Div {
    let p = pal();
    inset_card()
        .px(px(12.))
        .py(px(9.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(11.5))
                .font_semibold()
                .text_color(p.muted)
                .child(k),
        )
        .child(
            div()
                .whitespace_normal()
                .text_size(px(13.))
                .font_semibold()
                .text_color(p.fg)
                .child(if v.trim().is_empty() {
                    "—".to_string()
                } else {
                    v
                }),
        )
}

impl WinAtelierApp {
    pub fn render_hardware_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = pal();
        let tw = &self.tweaks;

        let copy_btn = action_button(
            "hw-page-copy",
            tr("复制配置单", "Copy Specs"),
            None,
            false,
            tw.hw_info.as_ref().map(|hw| {
                let text = hw.summary_text();
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    e.update(cx, |this, cx| {
                        this.set_notice(true, tr("已复制完整硬件配置到剪贴板", "Specs copied"));
                        cx.notify();
                    });
                }
            }),
        );

        let refresh_btn = action_button(
            "hw-page-refresh",
            if tw.hw_loading {
                tr("正在检测…", "Scanning…")
            } else {
                tr("重新检测", "Rescan")
            },
            Some(Glyph::Refresh),
            true,
            (!tw.hw_loading).then(|| {
                let e = cx.entity();
                move |_w: &mut Window, cx: &mut App| {
                    e.update(cx, |this, cx| {
                        this.load_hardware_overview(cx);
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
                            .text_size(px(20.))
                            .font_semibold()
                            .text_color(p.fg)
                            .child(tr("硬件与系统概览", "Hardware & System")),
                    )
                    .child(div().whitespace_normal().text_size(px(12.5)).text_color(p.muted).child(tr(
                        "展示本机处理器、主板、内存、显卡、显示器、硬盘、网络及音频设备规格参数",
                        "Hardware specifications for CPU, motherboard, memory, GPU, displays, storage, network, and audio",
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(copy_btn)
                    .child(refresh_btn),
            );

        // 9 individual per-hardware buttons (Overview + 8 dedicated hardware components)
        let tab_bar = div()
            .w_full()
            .max_w(px(820.))
            .child(sliding_segmented_toned(
                "hw-subtabs",
                HardwareTab::ALL
                    .iter()
                    .map(|t| (t.label().into(), true))
                    .collect(),
                Some(self.hw_tab.index()),
                None,
                30.0,
                cx.listener(|this, idx: &usize, _, cx| {
                    this.hw_tab = HardwareTab::from_index(*idx);
                    cx.notify();
                }),
            ));

        let body: Div = if let Some(ref hw) = tw.hw_info {
            match self.hw_tab {
                HardwareTab::Overview => self.render_hw_overview_frame(hw, cx),
                HardwareTab::Cpu => self.render_hw_cpu(hw),
                HardwareTab::Board => self.render_hw_board(hw),
                HardwareTab::Gpu => self.render_hw_gpu(hw),
                HardwareTab::Monitor => self.render_hw_monitor(hw),
                HardwareTab::Memory => self.render_hw_memory(hw),
                HardwareTab::Storage => self.render_hw_storage(hw),
                HardwareTab::Network => self.render_hw_network(hw),
                HardwareTab::Audio => self.render_hw_audio(hw),
            }
        } else {
            card()
                .w_full()
                .h(px(220.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(icon(Glyph::Cpu, 28.0, p.accent))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_semibold()
                        .text_color(p.fg)
                        .child(if tw.hw_loading {
                            tr(
                                "正在读取电脑全部硬件信息…",
                                "Collecting complete hardware inventory…",
                            )
                        } else {
                            tr(
                                "点击右上角「重新检测」读取本机硬件信息",
                                "Click Rescan to collect hardware info",
                            )
                        }),
                )
        };

        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_hidden()
            .overflow_y_scrollbar()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .max_w(px(1060.))
                    .mx_auto()
                    .pr(px(16.))
                    .pb(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(header)
                    .child(tab_bar)
                    .child(body),
            )
            .into_any_element()
    }

    /// Single unified Apple-style hardware overview frame displaying EVERY device
    /// model and core spec at a glance; clicking any hardware row jumps to its dedicated tab.
    fn render_hw_overview_frame(&self, hw: &HardwareOverview, cx: &mut Context<Self>) -> Div {
        let p = pal();
        let hover_bg = if p.dark { p.surface_2 } else { hex(0xf5f5fa) };
        let press_bg = row_press_bg(p);

        let overview_row = |id: &'static str,
                            glyph: Glyph,
                            label: &'static str,
                            lines: Vec<String>,
                            jump_tab: HardwareTab| {
            let mut val_col = div().flex_1().min_w_0().flex().flex_col().gap(px(3.));
            if lines.is_empty() {
                val_col = val_col.child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(tr("未检测到", "Not detected")),
                );
            } else {
                for line in lines {
                    val_col = val_col.child(
                        div()
                            .whitespace_normal()
                            .text_size(px(13.))
                            .font_medium()
                            .text_color(p.fg)
                            .child(line),
                    );
                }
            }
            div()
                .id(id)
                .w_full()
                .px(px(12.))
                .py(px(10.))
                .rounded(px(10.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .active(move |s| s.bg(press_bg))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.hw_tab = jump_tab;
                    cx.notify();
                }))
                .flex()
                .flex_row()
                .items_start()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(118.))
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .pt(px(1.))
                        .child(icon(glyph, 16.0, p.accent))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(label),
                        ),
                )
                .child(val_col)
                .child(
                    div()
                        .flex_shrink_0()
                        .pt(px(1.))
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child("›"),
                )
        };

        let gpu_lines: Vec<String> = hw
            .physical_gpus()
            .into_iter()
            .map(|g| g.one_line())
            .collect();
        let mon_lines: Vec<String> = if hw.monitors.is_empty() {
            if hw.display_text.is_empty() {
                Vec::new()
            } else {
                vec![hw.display_text.clone()]
            }
        } else {
            hw.monitors
                .iter()
                .map(|m| m.one_line(&hw.display_text))
                .collect()
        };
        let mem_lines: Vec<String> = if hw.memories.is_empty() {
            vec![hw.memory_one_line()]
        } else {
            let mut v = vec![hw.memory_one_line()];
            for m in &hw.memories {
                let mut detail = format!(
                    "{} · {} {}",
                    if !m.slot.is_empty() {
                        m.slot.as_str()
                    } else {
                        "插槽"
                    },
                    fmt_gb(m.capacity_gb),
                    m.ddr_type
                );
                let spd = if m.configured_speed_mhz > 0 {
                    m.configured_speed_mhz
                } else {
                    m.base_speed_mhz
                };
                if spd > 0 {
                    detail.push_str(&format!(" {spd} MT/s"));
                }
                let brand = if !m.brand.is_empty() {
                    &m.brand
                } else {
                    &m.raw_manufacturer
                };
                if !brand.is_empty() {
                    detail.push_str(&format!(" · {brand}"));
                }
                if !m.part_number.is_empty() {
                    detail.push_str(&format!(" ({})", m.part_number));
                }
                v.push(detail);
            }
            v
        };
        let disk_lines: Vec<String> = hw.disks.iter().map(|d| d.one_line()).collect();
        let net_lines: Vec<String> = hw
            .physical_networks()
            .into_iter()
            .map(|n| n.one_line())
            .collect();
        let audio_lines: Vec<String> = hw
            .audios
            .iter()
            .map(|a| {
                if !a.manufacturer.is_empty() {
                    format!("{}（{}）", a.name, a.manufacturer)
                } else {
                    a.name.clone()
                }
            })
            .collect();

        let os_line = if hw.uptime_text.is_empty() {
            format!("{} · {}", hw.os_text, hw.os_arch)
        } else {
            format!(
                "{} · {} · 已开机运行 {}",
                hw.os_text, hw.os_arch, hw.uptime_text
            )
        };

        card()
            .w_full()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .w_full()
                    .pb(px(10.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .w(px(50.))
                            .h(px(50.))
                            .rounded(px(14.))
                            .bg(with_alpha(p.accent, 0.12))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(icon(Glyph::Cpu, 26.0, p.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(17.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(hw.computer_name.clone()),
                                    )
                                    .child(pill(
                                        if hw.cpu.cores > 0 {
                                            format!("{}核 {}线程", hw.cpu.cores, hw.cpu.threads)
                                        } else {
                                            format!("{} 线程", hw.cpu.threads)
                                        },
                                        p.accent,
                                        p.accent_tint,
                                    ))
                                    .child(pill(
                                        format!("{} RAM", fmt_gb(hw.total_ram_gb)),
                                        p.ok,
                                        with_alpha(p.ok, 0.14),
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.muted)
                                    .child(tr(
                                        "点击下方硬件条目可切换至对应硬件详情页",
                                        "Click any hardware row below to inspect its full technical details",
                                    )),
                            ),
                    ),
            )
            .child(divider())
            .child(overview_row(
                "ov-os",
                Glyph::Hardware,
                tr("操作系统", "OS"),
                vec![os_line],
                HardwareTab::Board,
            ))
            .child(divider())
            .child(overview_row(
                "ov-cpu",
                Glyph::Cpu,
                tr("处理器", "Processor"),
                vec![hw.cpu_one_line()],
                HardwareTab::Cpu,
            ))
            .child(divider())
            .child(overview_row(
                "ov-board",
                Glyph::Motherboard,
                tr("主板", "Motherboard"),
                vec![hw.board_one_line(), format!("BIOS：{}", hw.bios_one_line())],
                HardwareTab::Board,
            ))
            .child(divider())
            .child(overview_row(
                "ov-mem",
                Glyph::Memory,
                tr("内存", "Memory"),
                mem_lines,
                HardwareTab::Memory,
            ))
            .child(divider())
            .child(overview_row(
                "ov-gpu",
                Glyph::Gpu,
                tr("显卡", "Graphics"),
                gpu_lines,
                HardwareTab::Gpu,
            ))
            .child(divider())
            .child(overview_row(
                "ov-mon",
                Glyph::Monitor,
                tr("显示器", "Display"),
                mon_lines,
                HardwareTab::Monitor,
            ))
            .child(divider())
            .child(overview_row(
                "ov-disk",
                Glyph::Disk,
                tr("硬盘", "Storage"),
                disk_lines,
                HardwareTab::Storage,
            ))
            .child(divider())
            .child(overview_row(
                "ov-net",
                Glyph::Network,
                tr("网卡", "Network"),
                net_lines,
                HardwareTab::Network,
            ))
            .child(divider())
            .child(overview_row(
                "ov-audio",
                Glyph::Audio,
                tr("声卡", "Audio"),
                audio_lines,
                HardwareTab::Audio,
            ))
    }

    fn render_hw_cpu(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let cpu = &hw.cpu;
        let virt_s = match cpu.virtualization {
            Some(true) => "已启用 (VT-x / AMD-V)".to_string(),
            Some(false) => "未启用".to_string(),
            None => "—".to_string(),
        };
        let peak_mhz = cpu
            .core_freqs_mhz
            .iter()
            .copied()
            .max()
            .unwrap_or(cpu.current_mhz);
        let peak_s = if peak_mhz > 0 {
            format!("{:.2} GHz ({} MHz)", peak_mhz as f64 / 1000.0, peak_mhz)
        } else {
            "—".into()
        };
        let width_s = if cpu.address_width > 0 && cpu.data_width > 0 {
            format!("{} 位地址 / {} 位数据", cpu.address_width, cpu.data_width)
        } else {
            hw.os_arch.clone()
        };

        card()
            .w_full()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.))
                            .child(icon(Glyph::Cpu, 20.0, p.accent))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(cpu.name.clone()),
                            ),
                    )
                    .when(!cpu.brand.is_empty(), |el| {
                        el.child(pill(cpu.brand.clone(), p.accent, p.accent_tint))
                    }),
            )
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(3)
                    .gap(px(8.))
                    .child(spec_grid_item(
                        tr("物理核心 / 逻辑线程", "Cores / Threads"),
                        format!("{} 核 / {} 线程", cpu.cores, cpu.threads),
                    ))
                    .child(spec_grid_item(tr("接口插槽", "Socket"), cpu.socket.clone()))
                    .child(spec_grid_item(
                        tr("实时频率", "Current Clock"),
                        if cpu.current_mhz > 0 {
                            format!(
                                "{:.2} GHz ({} MHz)",
                                cpu.current_mhz as f64 / 1000.0,
                                cpu.current_mhz
                            )
                        } else if cpu.max_clock_mhz > 0 {
                            format!(
                                "{:.2} GHz ({} MHz)",
                                cpu.max_clock_mhz as f64 / 1000.0,
                                cpu.max_clock_mhz
                            )
                        } else {
                            "—".into()
                        },
                    ))
                    .child(spec_grid_item(
                        tr("基准 / 标称频率", "Base Clock"),
                        if cpu.max_clock_mhz > 0 {
                            format!(
                                "{:.2} GHz ({} MHz)",
                                cpu.max_clock_mhz as f64 / 1000.0,
                                cpu.max_clock_mhz
                            )
                        } else {
                            "—".into()
                        },
                    ))
                    .child(spec_grid_item(
                        tr("外频 (BCLK)", "Ext Clock"),
                        if cpu.ext_clock_mhz > 0 {
                            format!("{} MHz", cpu.ext_clock_mhz)
                        } else {
                            "—".into()
                        },
                    ))
                    .child(spec_grid_item(
                        tr("实时峰值频率", "Peak Live Clock"),
                        peak_s,
                    ))
                    .child(spec_grid_item(tr("硬件虚拟化", "Virtualization"), virt_s))
                    .child(spec_grid_item(
                        tr("一级缓存 (L1)", "L1 Cache"),
                        if cpu.l1d_kb > 0 || cpu.l1i_kb > 0 {
                            let ways = if cpu.l1d_ways > 0 {
                                format!(" · {}-way", cpu.l1d_ways)
                            } else {
                                String::new()
                            };
                            format!(
                                "{} (单核 D:{}KB / I:{}KB{ways})",
                                fmt_cache_kb(cpu.l1_kb),
                                cpu.l1d_kb,
                                cpu.l1i_kb
                            )
                        } else {
                            fmt_cache_kb(cpu.l1_kb)
                        },
                    ))
                    .child(spec_grid_item(
                        tr("二级缓存 (L2)", "L2 Cache"),
                        if cpu.l2_ways > 0 {
                            format!("{} ({}-way)", fmt_cache_kb(cpu.l2_kb), cpu.l2_ways)
                        } else {
                            fmt_cache_kb(cpu.l2_kb)
                        },
                    ))
                    .child(spec_grid_item(
                        tr("三级缓存 (L3)", "L3 Cache"),
                        if cpu.l3_ways > 0 {
                            format!("{} ({}-way)", fmt_cache_kb(cpu.l3_kb), cpu.l3_ways)
                        } else {
                            fmt_cache_kb(cpu.l3_kb)
                        },
                    )),
            )
            .when(!cpu.instructions.is_empty(), |el| {
                let mut badge_wrap = div().w_full().flex().flex_row().flex_wrap().gap(px(5.));
                for inst in &cpu.instructions {
                    badge_wrap = badge_wrap.child(pill(inst.clone(), p.accent, p.accent_tint));
                }
                el.child(divider()).child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(format!(
                                    "{} ({})",
                                    tr("支持的指令集 (CPUID)", "Instruction Sets (CPUID)"),
                                    cpu.instructions.len()
                                )),
                        )
                        .child(badge_wrap),
                )
            })
            .when(!cpu.core_freqs_mhz.is_empty(), |el| {
                let mut fwrap = div().w_full().flex().flex_row().flex_wrap().gap(px(5.));
                for (ci, &mhz) in cpu.core_freqs_mhz.iter().enumerate() {
                    fwrap = fwrap.child(pill(format!("C{ci}: {mhz} MHz"), p.body, p.surface_2));
                }
                el.child(divider()).child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_semibold()
                                .text_color(p.muted)
                                .child(tr("逻辑核心实时频率", "Per-Core Live Clocks")),
                        )
                        .child(fwrap),
                )
            })
            .child(divider())
            .child(kv_row(
                tr("核心拓扑", "Core Topology"),
                cpu.topology_note.clone(),
            ))
            .child(divider())
            .child(kv_row(
                tr("架构标识 (Family / Model / Stepping)", "CPU Signature"),
                if cpu.family > 0 || !cpu.vendor.is_empty() {
                    format!(
                        "{} · Family {:X}h · Model {:X}h · Stepping {} ({})",
                        cpu.vendor, cpu.family, cpu.model, cpu.stepping, cpu.caption
                    )
                } else {
                    cpu.caption.clone()
                },
            ))
            .child(divider())
            .child(kv_row(tr("处理器指令位宽", "Bit Width"), width_s))
            .child(divider())
            .child(kv_row(
                tr("处理器 ID (CPUID)", "Processor ID"),
                cpu.processor_id.clone(),
            ))
    }

    fn render_hw_board(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let b = &hw.board;

        let board_card = card()
            .w_full()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.))
                            .child(icon(Glyph::Motherboard, 20.0, p.accent))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(hw.board_one_line()),
                            ),
                    )
                    .when(!b.brand.is_empty(), |el| {
                        el.child(pill(b.brand.clone(), p.accent, p.accent_tint))
                    }),
            )
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(3)
                    .gap(px(8.))
                    .child(spec_grid_item(tr("主板品牌", "Brand"), b.brand.clone()))
                    .child(spec_grid_item(
                        tr("芯片组平台", "Chipset"),
                        b.chipset.clone(),
                    ))
                    .child(spec_grid_item(tr("主板型号", "Model"), b.model.clone()))
                    .child(spec_grid_item(
                        tr("引导模式", "Boot Mode"),
                        b.boot_mode.clone(),
                    ))
                    .child(spec_grid_item(
                        tr("安全启动 (Secure Boot)", "Secure Boot"),
                        b.secure_boot.clone(),
                    ))
                    .child(spec_grid_item(
                        tr("安全芯片 (TPM)", "TPM"),
                        b.tpm_status.clone(),
                    )),
            )
            .child(divider())
            .child(kv_row(
                tr("原始 OEM 厂商", "OEM Manufacturer"),
                b.manufacturer.clone(),
            ))
            .child(divider())
            .child(kv_row(
                tr("主板硬件版本", "Board Revision"),
                b.version.clone(),
            ))
            .child(divider())
            .child(kv_row(tr("主板序列号", "Serial Number"), b.serial.clone()))
            .child(divider())
            .child(kv_row(
                tr("BIOS 固件厂商", "BIOS Vendor"),
                b.bios_vendor.clone(),
            ))
            .child(divider())
            .child(kv_row(
                tr("BIOS 固件版本", "BIOS Version"),
                b.bios_version.clone(),
            ))
            .child(divider())
            .child(kv_row(
                tr("SMBIOS 规范版本", "SMBIOS Version"),
                b.smbios_version.clone(),
            ))
            .child(divider())
            .child(kv_row(
                tr("BIOS 发布日期", "BIOS Release Date"),
                b.bios_date.clone(),
            ));

        let os_card = card()
            .w_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .pb(px(6.))
                    .text_size(px(14.5))
                    .font_semibold()
                    .text_color(p.fg)
                    .child(tr("操作系统与运行环境", "Operating System")),
            )
            .child(kv_row(
                tr("计算机名", "Computer Name"),
                hw.computer_name.clone(),
            ))
            .child(divider())
            .child(kv_row(tr("系统版本", "OS Version"), hw.os_text.clone()))
            .child(divider())
            .child(kv_row(tr("系统架构", "Architecture"), hw.os_arch.clone()))
            .child(divider())
            .child(kv_row(
                tr("本次开机已运行", "System Uptime"),
                hw.uptime_text.clone(),
            ));

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(board_card)
            .child(os_card)
    }

    fn render_hw_gpu(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let mut col = div().w_full().flex().flex_col().gap(px(GAP));

        if hw.gpus.is_empty() {
            return col.child(
                card().w_full().p(px(16.)).child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(tr("未检测到显卡设备", "No graphics adapters detected")),
                ),
            );
        }

        for (i, g) in hw.gpus.iter().enumerate() {
            let vram_str = if g.vram_gb >= 0.5 {
                fmt_gb(g.vram_gb)
            } else {
                "—".to_string()
            };
            let title = if !g.brand.is_empty()
                && !g
                    .name
                    .to_ascii_lowercase()
                    .contains(&g.brand.to_ascii_lowercase())
            {
                format!("{} · {}", g.brand, g.name)
            } else {
                g.name.clone()
            };
            let bpp_s = if g.bits_per_pixel > 0 {
                format!("{} 位真彩色", g.bits_per_pixel)
            } else {
                "—".into()
            };
            let pci_ids = match (
                g.pci_vendor.is_empty(),
                g.pci_device.is_empty(),
                g.subsys_vendor.is_empty(),
            ) {
                (false, false, false) => format!(
                    "VEN_{} · DEV_{} · SUBSYS_VENDOR_{}",
                    g.pci_vendor, g.pci_device, g.subsys_vendor
                ),
                (false, false, true) => format!("VEN_{} · DEV_{}", g.pci_vendor, g.pci_device),
                _ => "—".into(),
            };

            col = col.child(
                card()
                    .w_full()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(Glyph::Gpu, 18.0, p.accent))
                                    .child(pill(format!("GPU #{}", i + 1), p.accent, p.accent_tint))
                                    .child(
                                        div()
                                            .text_size(px(15.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(title),
                                    ),
                            )
                            .child(if g.is_virtual {
                                pill(tr("虚拟显示适配器", "Virtual"), p.muted, p.surface_2)
                            } else {
                                pill(
                                    if !g.brand.is_empty() {
                                        g.brand.clone()
                                    } else {
                                        tr("物理显卡", "Physical GPU").into()
                                    },
                                    p.ok,
                                    with_alpha(p.ok, 0.14),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(3)
                            .gap(px(8.))
                            .child(spec_grid_item(
                                tr("板卡 / AIB 品牌", "Board Partner"),
                                g.brand.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("显存容量 / 实时占用", "VRAM / Usage"),
                                if g.vram_total_mb > 0 {
                                    format!(
                                        "{vram_str} (已用 {} MB / {} MB)",
                                        g.vram_used_mb, g.vram_total_mb
                                    )
                                } else {
                                    vram_str
                                },
                            ))
                            .child(spec_grid_item(
                                tr("PCIe 总线接口", "Bus Interface"),
                                if !g.pcie_link.is_empty() {
                                    g.pcie_link.clone()
                                } else {
                                    "—".into()
                                },
                            ))
                            .child(spec_grid_item(
                                tr("核心频率（实时 / 最大）", "GPU Clock"),
                                if g.graphics_clock_mhz > 0 || g.max_graphics_clock_mhz > 0 {
                                    format!(
                                        "{} MHz / 最大 {} MHz",
                                        g.graphics_clock_mhz, g.max_graphics_clock_mhz
                                    )
                                } else {
                                    "—".into()
                                },
                            ))
                            .child(spec_grid_item(
                                tr("显存频率（实时 / 最大）", "Memory Clock"),
                                if g.mem_clock_mhz > 0 || g.max_mem_clock_mhz > 0 {
                                    format!(
                                        "{} MHz / 最大 {} MHz",
                                        g.mem_clock_mhz, g.max_mem_clock_mhz
                                    )
                                } else {
                                    "—".into()
                                },
                            ))
                            .child(spec_grid_item(
                                tr("温度 / 风扇 / 负载", "Temp / Fan / Load"),
                                {
                                    let mut segs = Vec::new();
                                    if let Some(t) = g.temp_c {
                                        segs.push(format!("{t}°C"));
                                    }
                                    if let Some(f) = g.fan_pct {
                                        segs.push(format!("风扇 {f}%"));
                                    }
                                    if let Some(u) = g.gpu_util_pct {
                                        segs.push(format!("负载 {u}%"));
                                    }
                                    if segs.is_empty() {
                                        "—".into()
                                    } else {
                                        segs.join(" · ")
                                    }
                                },
                            ))
                            .child(spec_grid_item(
                                tr("实时功耗 / 功耗上限", "Power Draw / Limit"),
                                match (g.power_w, g.power_limit_w) {
                                    (Some(pw), Some(pl)) => format!("{pw:.1} W / {pl:.0} W"),
                                    (Some(pw), None) => format!("{pw:.1} W"),
                                    _ => "—".into(),
                                },
                            ))
                            .child(spec_grid_item(
                                tr("当前输出模式", "Display Mode"),
                                g.resolution.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("驱动版本", "Driver Version"),
                                g.driver_version.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("驱动发布日期", "Driver Date"),
                                g.driver_date.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("VBIOS 固件版本", "VBIOS"),
                                g.vbios.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("芯片类型 / 计算能力", "Chip / Compute"),
                                if !g.cuda_cc.is_empty() {
                                    format!("{} · CUDA {}", g.chip_type, g.cuda_cc)
                                } else {
                                    g.chip_type.clone()
                                },
                            ))
                            .child(spec_grid_item(tr("色彩位深", "Color Depth"), bpp_s))
                            .child(spec_grid_item(tr("DAC 类型 / 状态", "DAC / Status"), {
                                match (g.dac_type.is_empty(), g.status.is_empty()) {
                                    (false, false) => format!("{} · {}", g.dac_type, g.status),
                                    (false, true) => g.dac_type.clone(),
                                    (true, false) => g.status.clone(),
                                    (true, true) => "—".into(),
                                }
                            })),
                    )
                    .child(divider())
                    .child(kv_row(tr("PCI 硬件识别码", "PCI IDs"), pci_ids))
                    .child(divider())
                    .child(kv_row(tr("驱动配置文件", "Driver INF"), g.inf_name.clone()))
                    .child(divider())
                    .child(kv_row(
                        tr("完整 PnP 设备 ID", "PnP Device ID"),
                        g.pnp_id.clone(),
                    )),
            );
        }

        col
    }

    fn render_hw_monitor(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let mut col = div().w_full().flex().flex_col().gap(px(GAP));

        if hw.monitors.is_empty() {
            return col.child(
                card()
                    .w_full()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .child(icon(Glyph::Monitor, 18.0, p.accent))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_semibold()
                                    .text_color(p.fg)
                                    .child(tr("当前显示输出", "Active Display")),
                            ),
                    )
                    .child(kv_row(
                        tr("分辨率与刷新率", "Resolution"),
                        hw.display_text.clone(),
                    )),
            );
        }

        for (i, m) in hw.monitors.iter().enumerate() {
            let title = if !m.brand.is_empty() && !m.model.is_empty() {
                format!("{} {}", m.brand, m.model)
            } else if !m.model.is_empty() {
                m.model.clone()
            } else {
                format!("{} ({})", m.pnp_code, m.product_code)
            };
            let size_str = if m.diagonal_inch >= 5.0 {
                format!(
                    "{:.1} 英寸（{} × {} cm）",
                    m.diagonal_inch, m.width_cm, m.height_cm
                )
            } else {
                "—".into()
            };
            let date_str = if m.year >= 2000 {
                if m.week > 0 {
                    format!("{} 年第 {} 周", m.year, m.week)
                } else {
                    format!("{} 年", m.year)
                }
            } else {
                "—".into()
            };

            col = col.child(
                card()
                    .w_full()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(Glyph::Monitor, 18.0, p.accent))
                                    .child(pill(
                                        format!("显示器 #{}", i + 1),
                                        p.accent,
                                        p.accent_tint,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(15.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(title),
                                    ),
                            )
                            .child(pill(format!("EDID {}", m.pnp_code), p.muted, p.surface_2)),
                    )
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(3)
                            .gap(px(8.))
                            .child(spec_grid_item(tr("识别品牌", "Brand"), m.brand.clone()))
                            .child(spec_grid_item(tr("面板型号", "Model"), m.model.clone()))
                            .child(spec_grid_item(tr("物理尺寸", "Panel Size"), size_str))
                            .child(spec_grid_item(
                                tr("当前分辨率与刷新率", "Resolution & Hz"),
                                hw.display_text.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("屏幕比例", "Aspect Ratio"),
                                m.aspect_ratio.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("视频接口类型", "Video Interface"),
                                m.interface_type.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("信号输入模式", "Signal Input"),
                                m.input_signal.clone(),
                            ))
                            .child(spec_grid_item(tr("出厂周期", "Manufactured"), date_str))
                            .child(spec_grid_item(
                                tr("产品代码", "Product Code"),
                                m.product_code.clone(),
                            )),
                    )
                    .child(divider())
                    .child(kv_row(
                        tr("EDID 厂商识别码", "EDID PNP ID"),
                        m.pnp_code.clone(),
                    ))
                    .child(divider())
                    .child(kv_row(
                        tr("显示器序列号", "Serial Number"),
                        m.serial.clone(),
                    )),
            );
        }

        col
    }

    fn render_hw_memory(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let mut col = div().w_full().flex().flex_col().gap(px(GAP));

        let slot_summary = if hw.mem_total_slots > 0 {
            format!(
                "已插 {} / 共 {} 条主板插槽{}",
                hw.memories.len(),
                hw.mem_total_slots,
                if hw.mem_max_capacity_gb > 0 {
                    format!(" · 主板最高支持 {} GB", hw.mem_max_capacity_gb)
                } else {
                    String::new()
                }
            )
        } else {
            format!("已检测到 {} 条物理内存", hw.memories.len())
        };

        col = col.child(
            card()
                .w_full()
                .p(px(16.))
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(10.))
                        .child(icon(Glyph::Memory, 20.0, p.accent))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_semibold()
                                        .text_color(p.fg)
                                        .child(hw.memory_one_line()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(p.muted)
                                        .child(slot_summary),
                                ),
                        ),
                )
                .child(pill(
                    format!("总容量 {}", fmt_gb(hw.total_ram_gb)),
                    p.ok,
                    with_alpha(p.ok, 0.14),
                )),
        );

        for (i, m) in hw.memories.iter().enumerate() {
            let brand = if !m.brand.is_empty() {
                m.brand.clone()
            } else if !m.raw_manufacturer.is_empty() {
                m.raw_manufacturer.clone()
            } else {
                "未知品牌".to_string()
            };
            let title = format!(
                "{} · {} {}",
                brand,
                fmt_gb(m.capacity_gb),
                if m.ddr_type.is_empty() {
                    "内存"
                } else {
                    m.ddr_type.as_str()
                }
            );
            let run_spd = if m.configured_speed_mhz > 0 {
                format!("{} MT/s", m.configured_speed_mhz)
            } else {
                "—".into()
            };
            let base_spd = if m.base_speed_mhz > 0 {
                format!("{} MT/s", m.base_speed_mhz)
            } else {
                "—".into()
            };
            let volt = if m.voltage_mv > 0 {
                let mut s = format!(
                    "{:.2} V ({} mV)",
                    m.voltage_mv as f64 / 1000.0,
                    m.voltage_mv
                );
                if m.min_voltage_mv > 0 && m.max_voltage_mv > 0 {
                    s.push_str(&format!(
                        " · 范围 {:.2}–{:.2} V",
                        m.min_voltage_mv as f64 / 1000.0,
                        m.max_voltage_mv as f64 / 1000.0
                    ));
                }
                s
            } else {
                "—".into()
            };
            let width_ecc = if m.data_width > 0 {
                if m.total_width > m.data_width {
                    format!(
                        "{} 位数据 / {} 位总宽（支持 ECC）",
                        m.data_width, m.total_width
                    )
                } else {
                    format!("{} 位（非 ECC）", m.data_width)
                }
            } else {
                "—".into()
            };
            let slot_str = match (m.slot.is_empty(), m.bank.is_empty()) {
                (false, false) => format!("{} / {}", m.slot, m.bank),
                (false, true) => m.slot.clone(),
                (true, false) => m.bank.clone(),
                (true, true) => format!("插槽 #{}", i + 1),
            };

            col = col.child(
                card()
                    .w_full()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(Glyph::Memory, 18.0, p.accent))
                                    .child(pill(
                                        format!("插槽 #{}", i + 1),
                                        p.accent,
                                        p.accent_tint,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(15.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(title),
                                    ),
                            )
                            .when(!m.ddr_type.is_empty(), |el| {
                                el.child(pill(m.ddr_type.clone(), p.ok, with_alpha(p.ok, 0.14)))
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(3)
                            .gap(px(8.))
                            .child(spec_grid_item(tr("识别品牌", "Brand"), brand))
                            .child(spec_grid_item(
                                tr("具体料号 (PartNumber)", "Part Number"),
                                m.part_number.clone(),
                            ))
                            .child(spec_grid_item(tr("插槽与通道", "Slot / Bank"), slot_str))
                            .child(spec_grid_item(
                                tr("实际运行频率 (XMP/EXPO)", "Configured Speed"),
                                run_spd,
                            ))
                            .child(spec_grid_item(
                                tr("JEDEC 基准频率", "JEDEC Base Speed"),
                                base_spd,
                            ))
                            .child(spec_grid_item(tr("工作电压", "Voltage"), volt))
                            .child(spec_grid_item(
                                tr("内存封装形态", "Form Factor"),
                                m.form_factor.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("位宽与 ECC", "Data Width / ECC"),
                                width_ecc,
                            ))
                            .child(spec_grid_item(
                                tr("单条容量", "Capacity"),
                                fmt_gb(m.capacity_gb),
                            )),
                    )
                    .child(divider())
                    .child(kv_row(
                        tr("SMBIOS 原始厂商", "Raw Manufacturer"),
                        m.raw_manufacturer.clone(),
                    ))
                    .child(divider())
                    .child(kv_row(tr("内存序列号", "Serial Number"), m.serial.clone())),
            );
        }

        col
    }

    fn render_hw_storage(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let mut col = div().w_full().flex().flex_col().gap(px(GAP));

        if hw.disks.is_empty() {
            return col.child(
                card().w_full().p(px(16.)).child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(tr("未检测到物理磁盘", "No physical disks detected")),
                ),
            );
        }

        for (i, d) in hw.disks.iter().enumerate() {
            let health_color = match d.health.as_str() {
                "健康" => p.ok,
                "警告" => p.warn,
                "异常" => p.danger,
                _ => p.muted,
            };
            let title = if !d.brand.is_empty()
                && !d
                    .model
                    .to_ascii_lowercase()
                    .contains(&d.brand.to_ascii_lowercase())
            {
                format!("{} · {}", d.brand, d.model)
            } else {
                d.model.clone()
            };
            let sector_s = if d.logical_sector > 0 && d.physical_sector > 0 {
                format!("逻辑 {} B / 物理 {} B", d.logical_sector, d.physical_sector)
            } else if d.logical_sector > 0 {
                format!("{} B", d.logical_sector)
            } else {
                "—".into()
            };

            let mut extra_stats = Vec::new();
            if let Some(t) = d.temp_c {
                extra_stats.push(format!("实时温度 {t}°C"));
            }
            if let Some(w) = d.wear_pct {
                extra_stats.push(format!(
                    "已磨损 {w}%（剩余寿命 {}%）",
                    100u32.saturating_sub(w)
                ));
            }
            if let Some(sp) = d.avail_spare_pct {
                extra_stats.push(format!("可用备用块 {sp}%"));
            }
            if let Some(rd) = d.data_read_gb {
                extra_stats.push(if rd >= 1000.0 {
                    format!("累计读取 {:.2} TB", rd / 1000.0)
                } else {
                    format!("累计读取 {:.1} GB", rd)
                });
            }
            if let Some(wr) = d.data_written_gb {
                extra_stats.push(if wr >= 1000.0 {
                    format!("累计写入 {:.2} TB", wr / 1000.0)
                } else {
                    format!("累计写入 {:.1} GB", wr)
                });
            }
            if let Some(h) = d.power_on_hours {
                extra_stats.push(format!("累计通电 {h} 小时"));
            }
            if let Some(pc) = d.power_cycles {
                extra_stats.push(format!("通电次数 {pc}"));
            }
            if let Some(us) = d.unsafe_shutdowns {
                extra_stats.push(format!("异常断电 {us}"));
            }
            if let Some(r) = d.read_errors {
                extra_stats.push(format!("媒体/读错误 {r}"));
            }
            if let Some(w) = d.write_errors {
                extra_stats.push(format!("写错误 {w}"));
            }
            if d.spindle_rpm > 0 {
                extra_stats.push(format!("转速 {} RPM", d.spindle_rpm));
            }

            col = col.child(
                card()
                    .w_full()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(Glyph::Disk, 18.0, p.accent))
                                    .child(pill(
                                        format!("硬盘 #{}", i + 1),
                                        p.accent,
                                        p.accent_tint,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(15.5))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(title),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(!d.bus_type.is_empty(), |el| {
                                        el.child(pill(d.bus_type.clone(), p.accent, p.accent_tint))
                                    })
                                    .when(!d.health.is_empty(), |el| {
                                        el.child(pill(
                                            d.health.clone(),
                                            health_color,
                                            with_alpha(health_color, 0.14),
                                        ))
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(3)
                            .gap(px(8.))
                            .child(spec_grid_item(
                                tr("识别品牌", "Brand"),
                                if d.brand.is_empty() {
                                    "通用 / 固件未写入品牌".to_string()
                                } else {
                                    d.brand.clone()
                                },
                            ))
                            .child(spec_grid_item(tr("硬件型号", "Model"), d.model.clone()))
                            .child(spec_grid_item(
                                tr("物理容量", "Capacity"),
                                fmt_gb(d.size_gb),
                            ))
                            .child(spec_grid_item(
                                tr("接口与介质", "Interface / Media"),
                                match (d.bus_type.is_empty(), d.media_type.is_empty()) {
                                    (false, false) => format!("{} · {}", d.bus_type, d.media_type),
                                    (false, true) => d.bus_type.clone(),
                                    (true, false) => d.media_type.clone(),
                                    (true, true) => "—".into(),
                                },
                            ))
                            .child(spec_grid_item(
                                tr("分区表格式", "Partition Style"),
                                d.partition_style.clone(),
                            ))
                            .child(spec_grid_item(tr("扇区大小", "Sector Size"), sector_s))
                            .child(spec_grid_item(
                                tr("固件版本", "Firmware"),
                                d.firmware.clone(),
                            ))
                            .child(spec_grid_item(tr("健康状态", "Health"), d.health.clone()))
                            .child(spec_grid_item(
                                tr("关联盘符", "Drive Letters"),
                                d.partitions.clone(),
                            )),
                    )
                    .child(divider())
                    .child(kv_row(tr("硬盘序列号", "Serial Number"), d.serial.clone()))
                    .when(!extra_stats.is_empty(), |el| {
                        el.child(divider()).child(kv_row(
                            tr("SMART 可靠性指标", "SMART Telemetry"),
                            extra_stats.join(" · "),
                        ))
                    }),
            );
        }

        col
    }

    fn render_hw_network(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let mut col = div().w_full().flex().flex_col().gap(px(GAP));

        if hw.networks.is_empty() {
            return col.child(
                card().w_full().p(px(16.)).child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(tr("未检测到网络适配器", "No network adapters detected")),
                ),
            );
        }

        for (i, n) in hw.networks.iter().enumerate() {
            let speed_s = if n.speed_mbps >= 1000 {
                format!(
                    "{:.2} Gbps ({} Mbps)",
                    n.speed_mbps as f64 / 1000.0,
                    n.speed_mbps
                )
            } else if n.speed_mbps > 0 {
                format!("{} Mbps", n.speed_mbps)
            } else {
                "—".into()
            };
            let dhcp_s = match n.dhcp_enabled {
                Some(true) => "自动获取 (DHCP)".to_string(),
                Some(false) => "静态配置".to_string(),
                None => "—".to_string(),
            };

            col = col.child(
                card()
                    .w_full()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(Glyph::Network, 18.0, p.accent))
                                    .child(pill(
                                        format!("网卡 #{}", i + 1),
                                        p.accent,
                                        p.accent_tint,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(n.name.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.))
                                    .when(n.is_virtual, |el| {
                                        el.child(pill("虚拟网卡", p.muted, p.surface_2))
                                    })
                                    .child(if n.connected {
                                        pill("已连接", p.ok, with_alpha(p.ok, 0.14))
                                    } else {
                                        pill("未连接", p.muted, p.surface_2)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(3)
                            .gap(px(8.))
                            .child(spec_grid_item(tr("厂商", "Manufacturer"), n.brand.clone()))
                            .child(spec_grid_item(tr("协商链路速率", "Link Speed"), speed_s))
                            .child(spec_grid_item(
                                tr("物理 MAC 地址", "MAC Address"),
                                n.mac.clone(),
                            ))
                            .child(spec_grid_item(tr("IPv4 地址", "IPv4"), n.ipv4.clone()))
                            .child(spec_grid_item(
                                tr("子网掩码", "Subnet Mask"),
                                n.subnet.clone(),
                            ))
                            .child(spec_grid_item(tr("默认网关", "Gateway"), n.gateway.clone()))
                            .child(spec_grid_item(tr("DNS 服务器", "DNS"), n.dns.clone()))
                            .child(spec_grid_item(tr("地址分配方式", "DHCP"), dhcp_s))
                            .child(spec_grid_item(
                                tr("驱动版本", "Driver Version"),
                                n.driver_version.clone(),
                            )),
                    )
                    .when(!n.ipv6.is_empty(), |el| {
                        el.child(divider())
                            .child(kv_row(tr("IPv6 地址", "IPv6"), n.ipv6.clone()))
                    })
                    .when(!n.pnp_id.is_empty(), |el| {
                        el.child(divider())
                            .child(kv_row(tr("硬件 PnP ID", "PnP Device ID"), n.pnp_id.clone()))
                    }),
            );
        }

        col
    }

    fn render_hw_audio(&self, hw: &HardwareOverview) -> Div {
        let p = pal();
        let mut col = div().w_full().flex().flex_col().gap(px(GAP));

        if hw.audios.is_empty() {
            return col.child(
                card().w_full().p(px(16.)).child(
                    div()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(tr("未检测到音频设备", "No audio devices detected")),
                ),
            );
        }

        for (i, a) in hw.audios.iter().enumerate() {
            col = col.child(
                card()
                    .w_full()
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(Glyph::Audio, 18.0, p.accent))
                                    .child(pill(
                                        format!("声卡 #{}", i + 1),
                                        p.accent,
                                        p.accent_tint,
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .font_semibold()
                                            .text_color(p.fg)
                                            .child(a.name.clone()),
                                    ),
                            )
                            .when(!a.status.is_empty(), |el| {
                                el.child(pill(a.status.clone(), p.ok, with_alpha(p.ok, 0.14)))
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .grid()
                            .grid_cols(3)
                            .gap(px(8.))
                            .child(spec_grid_item(
                                tr("设备厂商", "Manufacturer"),
                                a.manufacturer.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("驱动版本", "Driver Version"),
                                a.driver_version.clone(),
                            ))
                            .child(spec_grid_item(
                                tr("驱动日期", "Driver Date"),
                                a.driver_date.clone(),
                            )),
                    )
                    .when(!a.pnp_id.is_empty(), |el| {
                        el.child(divider())
                            .child(kv_row(tr("硬件 PnP ID", "PnP Device ID"), a.pnp_id.clone()))
                    }),
            );
        }

        col
    }
}
