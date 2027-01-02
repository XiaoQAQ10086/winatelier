//! Extended registry & multi-choice tweaks covering:
//! - Every non-duplicate modern Dism++ SystemOptimization item (NEW + NEWH),
//!   strictly avoiding the 19 REUSE items already in `catalog.rs`, M2 Services,
//!   M2 Context Menu Manager, `wa-feature-defender`, and M4 Power Plans.
//! - Every remaining Win11EasyConfig registry / multi-choice tweak (Taskbar
//!   search style, Taskbar combine mode, Start Menu recommendation rows,
//!   Auto-hide taskbar, Win10 Explorer style on Win11, Edge Startup Boost).
//!
//! All writes are backed up (JSON rollback journal + best-effort UTF-16 `.reg`
//! snapshot) and verified after writing.

use std::fs;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use wa_win::reg::{RegData, RegKey, RegRoot, RegView};

use crate::SavedRegData;
use crate::catalog::{RestartNeed, RiskLevel};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EXT_JOURNAL_FILE: &str = "tweak-ext-rollback.json";
const EXT_BACKUPS_DIR: &str = "tweak-backups";
const AUDIT_LOG_FILE: &str = "logs/tweak-actions.log";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSource {
    DismPlusPlus,
    Win11EasyConfig,
    Merged,
}

impl RuleSource {
    pub fn badge(self) -> &'static str {
        match self {
            RuleSource::DismPlusPlus => "系统进阶",
            RuleSource::Win11EasyConfig => "系统选项",
            RuleSource::Merged => "系统推荐",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExtCategory {
    TaskbarTheme,
    ExplorerDesktop,
    StartExperience,
    PrivacyIme,
    SystemUpdate,
    SecurityNetwork,
}

impl ExtCategory {
    pub const ALL: [Self; 6] = [
        Self::TaskbarTheme,
        Self::ExplorerDesktop,
        Self::StartExperience,
        Self::PrivacyIme,
        Self::SystemUpdate,
        Self::SecurityNetwork,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TaskbarTheme => "任务栏与主题",
            Self::ExplorerDesktop => "资源管理器与桌面",
            Self::StartExperience => "开始菜单与体验",
            Self::PrivacyIme => "输入法与组件",
            Self::SystemUpdate => "系统与更新策略",
            Self::SecurityNetwork => "安全与网络策略",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::TaskbarTheme => "Taskbar & Theme",
            Self::ExplorerDesktop => "Explorer & Desktop",
            Self::StartExperience => "Start & Experience",
            Self::PrivacyIme => "IME & Components",
            Self::SystemUpdate => "System & Updates",
            Self::SecurityNetwork => "Security & Network",
        }
    }
}

#[derive(Clone, Debug)]
pub enum ExtOp {
    Write {
        root: RegRoot,
        subkey: &'static str,
        name: &'static str,
        data: RegData,
        wow64_32: bool,
    },
    DeleteValue {
        root: RegRoot,
        subkey: &'static str,
        name: &'static str,
        wow64_32: bool,
    },
    DeleteKeyTree {
        root: RegRoot,
        subkey: &'static str,
    },
    BitwiseOr {
        root: RegRoot,
        subkey: &'static str,
        name: &'static str,
        mask: u32,
        wow64_32: bool,
    },
    BitwiseAnd {
        root: RegRoot,
        subkey: &'static str,
        name: &'static str,
        mask: u32,
        wow64_32: bool,
    },
    RenameKey {
        root: RegRoot,
        old_subkey: &'static str,
        new_leaf: &'static str,
    },
    MoveValue {
        root: RegRoot,
        subkey: &'static str,
        old_name: &'static str,
        new_name: &'static str,
    },
    BinaryBit {
        root: RegRoot,
        subkey: &'static str,
        name: &'static str,
        byte_index: usize,
        bit_mask: u8,
        set: bool,
    },
    NetshWfpNetEvents(bool),
}

#[derive(Clone, Debug)]
pub struct ExtOption {
    pub label_zh: &'static str,
    pub label_en: &'static str,
    pub ops: Vec<ExtOp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyKind {
    None,
    TraySettings,
    AssocChanged,
    RestartExplorerHint,
}

#[derive(Clone, Debug)]
pub struct ExtRule {
    pub id: &'static str,
    pub source: RuleSource,
    pub category: ExtCategory,
    pub risk: RiskLevel,
    pub restart: RestartNeed,
    pub notify: NotifyKind,
    pub title_zh: &'static str,
    pub title_en: &'static str,
    pub summary_zh: &'static str,
    pub summary_en: &'static str,
    pub applies_note: &'static str,
    pub default_option: usize,
    pub options: Vec<ExtOption>,
}

impl ExtRule {
    /// True when any option touches `HKEY_CURRENT_USER`, allowing Dism++-style
    /// optional mirroring into `HKEY_USERS\.DEFAULT` (new user accounts).
    pub fn supports_default_user(&self) -> bool {
        self.options.iter().any(|o| {
            o.ops.iter().any(|op| {
                matches!(
                    op,
                    ExtOp::Write {
                        root: RegRoot::CurrentUser,
                        ..
                    } | ExtOp::DeleteValue {
                        root: RegRoot::CurrentUser,
                        ..
                    } | ExtOp::BitwiseOr {
                        root: RegRoot::CurrentUser,
                        ..
                    } | ExtOp::BitwiseAnd {
                        root: RegRoot::CurrentUser,
                        ..
                    }
                )
            })
        })
    }
}

#[derive(Clone, Debug)]
pub struct ExtRuleStatus {
    pub rule: ExtRule,
    pub active_option: Option<usize>,
    pub detail_zh: String,
    pub detail_en: String,
    pub compat: crate::CompatOutcome,
}

/// Cross-version OS build requirement for extended rules whose registry keys
/// only exist or take effect on Windows 10 or specific Windows 11 builds.
pub fn ext_rule_os_requirement(id: &str) -> crate::OsRequirement {
    use crate::OsRequirement;
    match id {
        "dism_007_lock_taskbar"
        | "dism_008_small_taskbar_icons"
        | "dism_034_disable_cortana"
        | "dism_045_thispc_folders" => OsRequirement::Win10Only,
        "dism_005_auto_tray" | "dism_062_classic_volume" => OsRequirement::MaxBuild {
            max: 22620,
            label_zh: "仅 Win10 / Win11 21H2 生效",
            label_en: "Windows 10 / 11 21H2 only",
        },
        "win10_explorer_style" => OsRequirement::Win11_22H2Plus,
        "start_layout_rows" => OsRequirement::Win11Only,
        _ => OsRequirement::AnyWin10Plus,
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum ExtUndoStep {
    RegValue {
        root: String,
        subkey: String,
        name: String,
        wow64_32: bool,
        existed: bool,
        #[serde(default = "default_true")]
        key_existed: bool,
        data: Option<SavedRegData>,
    },
    ImportRegFile {
        root: String,
        subkey: String,
        rel_path: String,
    },
    RenameKeyBack {
        root: String,
        current_subkey: String,
        original_leaf: String,
    },
    MoveValueBack {
        root: String,
        subkey: String,
        current_name: String,
        original_name: String,
    },
    NetshWfpNetEvents(bool),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ExtRollbackRecord {
    timestamp: String,
    rule_id: String,
    title_zh: String,
    option_label: String,
    #[serde(default)]
    previous_option_idx: Option<usize>,
    backup_dir: String,
    steps: Vec<ExtUndoStep>,
    #[serde(default)]
    restored: bool,
    #[serde(default)]
    restored_at: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ExtRollbackSummary {
    pub index: usize,
    pub timestamp: String,
    pub rule_id: String,
    pub title_zh: String,
    pub option_label: String,
    pub backup_dir: String,
    pub step_details: Vec<String>,
    pub restored: bool,
    pub restored_at: Option<String>,
}

fn describe_ext_step(step: &ExtUndoStep) -> String {
    match step {
        ExtUndoStep::RegValue {
            root,
            subkey,
            name,
            existed,
            ..
        } => {
            let n = if name.is_empty() { "(默认)" } else { name };
            if *existed {
                format!(r"{root}\{subkey}\{n}（恢复原值）")
            } else {
                format!(r"{root}\{subkey}\{n}（原不存在，将删除）")
            }
        }
        ExtUndoStep::ImportRegFile { root, subkey, .. } => {
            format!(r"{root}\{subkey}（从备份 .reg 快照重建已删除注册表键）")
        }
        ExtUndoStep::RenameKeyBack {
            root,
            current_subkey,
            original_leaf,
        } => format!(r"{root}\{current_subkey}（恢复原键名 {original_leaf}）"),
        ExtUndoStep::MoveValueBack {
            root,
            subkey,
            original_name,
            ..
        } => format!(r"{root}\{subkey}\{original_name}（恢复原键名）"),
        ExtUndoStep::NetshWfpNetEvents(prev) => {
            format!(
                "WFP 网络事件（原状态：{}）",
                if *prev { "开启" } else { "关闭" }
            )
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ExtRollbackJournal {
    records: Vec<ExtRollbackRecord>,
}

// --- op constructors --------------------------------------------------------

fn w_dw(root: RegRoot, subkey: &'static str, name: &'static str, val: u32) -> ExtOp {
    ExtOp::Write {
        root,
        subkey,
        name,
        data: RegData::Dword(val),
        wow64_32: false,
    }
}

fn w_sz(root: RegRoot, subkey: &'static str, name: &'static str, val: &str) -> ExtOp {
    ExtOp::Write {
        root,
        subkey,
        name,
        data: RegData::String(val.to_string()),
        wow64_32: false,
    }
}

fn w_sz_both(root: RegRoot, subkey: &'static str, name: &'static str, val: &str) -> Vec<ExtOp> {
    vec![
        ExtOp::Write {
            root,
            subkey,
            name,
            data: RegData::String(val.to_string()),
            wow64_32: false,
        },
        ExtOp::Write {
            root,
            subkey,
            name,
            data: RegData::String(val.to_string()),
            wow64_32: true,
        },
    ]
}

fn del(root: RegRoot, subkey: &'static str, name: &'static str) -> ExtOp {
    ExtOp::DeleteValue {
        root,
        subkey,
        name,
        wow64_32: false,
    }
}

fn opt(label_zh: &'static str, label_en: &'static str, ops: Vec<ExtOp>) -> ExtOption {
    ExtOption {
        label_zh,
        label_en,
        ops,
    }
}

fn desktop_icon_rule(
    id: &'static str,
    zh_name: &'static str,
    en_name: &'static str,
    clsid: &'static str,
) -> ExtRule {
    const KEY: &str =
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
    ExtRule {
        id,
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::AssocChanged,
        title_zh: zh_name,
        title_en: en_name,
        summary_zh: "控制该系统图标在桌面上的显示状态（跟随系统 / 强制显示 / 隐藏）",
        summary_en: "Control desktop visibility of this system icon (Follow / Show / Hide)",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "跟随系统",
                "Follow",
                vec![del(RegRoot::CurrentUser, KEY, clsid)],
            ),
            opt(
                "显示",
                "Show",
                vec![w_dw(RegRoot::CurrentUser, KEY, clsid, 0)],
            ),
            opt(
                "隐藏",
                "Hide",
                vec![w_dw(RegRoot::CurrentUser, KEY, clsid, 1)],
            ),
        ],
    }
}

fn nav_pane_rule(
    id: &'static str,
    title_zh: &'static str,
    title_en: &'static str,
    summary_zh: &'static str,
    subkey: &'static str,
    bit: u32,
    extra_hide_ops: Vec<ExtOp>,
) -> ExtRule {
    let clear_mask = !bit;
    let mut hide_ops = vec![
        ExtOp::BitwiseOr {
            root: RegRoot::ClassesRoot,
            subkey,
            name: "Attributes",
            mask: bit,
            wow64_32: false,
        },
        ExtOp::BitwiseOr {
            root: RegRoot::ClassesRoot,
            subkey,
            name: "Attributes",
            mask: bit,
            wow64_32: true,
        },
    ];
    hide_ops.extend(extra_hide_ops);
    let show_ops = vec![
        ExtOp::BitwiseAnd {
            root: RegRoot::ClassesRoot,
            subkey,
            name: "Attributes",
            mask: clear_mask,
            wow64_32: false,
        },
        ExtOp::BitwiseAnd {
            root: RegRoot::ClassesRoot,
            subkey,
            name: "Attributes",
            mask: clear_mask,
            wow64_32: true,
        },
    ];
    ExtRule {
        id,
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Advanced,
        restart: RestartNeed::Explorer,
        notify: NotifyKind::RestartExplorerHint,
        title_zh,
        title_en,
        summary_zh,
        summary_en: "Show or hide this entry in the Explorer navigation pane",
        applies_note: "Win10 / Win11（需重启资源管理器）",
        default_option: 0,
        options: vec![opt("显示", "Show", show_ops), opt("隐藏", "Hide", hide_ops)],
    }
}

/// Complete deduplicated extended catalog: all non-duplicate Dism++ modern
/// items (NEW + NEWH) + all remaining Win11EasyConfig registry/combo items.
pub fn extended_catalog() -> Vec<ExtRule> {
    const ADV: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    const EXPLORER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer";
    const EXPLORER_POL_CU: &str = r"SOFTWARE\Policies\Microsoft\Windows\Explorer";
    const EXPLORER_POL_LM: &str = r"SOFTWARE\Policies\Microsoft\Windows\Explorer";
    const CDM: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
    const PERSONALIZE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    const DWM: &str = r"SOFTWARE\Microsoft\Windows\DWM";
    const WU_AU: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
    const CHS_IME: &str = r"SOFTWARE\Microsoft\InputMethod\Settings\CHS";
    const CRASH: &str = r"SYSTEM\CurrentControlSet\Control\CrashControl";

    let mut rules = Vec::with_capacity(80);

    // =========================================================================
    // 1. 任务栏与主题 (Taskbar & Theme)
    // =========================================================================

    // Merged: Win11EasyConfig comboBox2 + Dism++ #001
    rules.push(ExtRule {
        id: "taskbar_search_mode",
        source: RuleSource::Merged,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "任务栏搜索栏样式",
        title_en: "Taskbar search box style",
        summary_zh: "调整任务栏搜索按钮显示方式（隐藏 / 仅图标 / 搜索框 / 图标和标签）",
        summary_en: "Choose how Search appears on the taskbar",
        applies_note: "Win10 / Win11",
        default_option: 2,
        options: vec![
            opt(
                "隐藏",
                "Hidden",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Search",
                    "SearchboxTaskbarMode",
                    0,
                )],
            ),
            opt(
                "仅图标",
                "Icon only",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Search",
                    "SearchboxTaskbarMode",
                    1,
                )],
            ),
            opt(
                "搜索框",
                "Search box",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Search",
                    "SearchboxTaskbarMode",
                    2,
                )],
            ),
            opt(
                "图标和标签",
                "Icon & label",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Search",
                    "SearchboxTaskbarMode",
                    3,
                )],
            ),
        ],
    });

    // Merged: Win11EasyConfig comboBox4 + Dism++ #006
    rules.push(ExtRule {
        id: "taskbar_glom_level",
        source: RuleSource::Merged,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "任务栏按钮合并方式",
        title_en: "Combine taskbar buttons",
        summary_zh: "控制任务栏窗口按钮的合并策略（始终合并 / 占满时合并 / 从不合并）",
        summary_en: "Control how taskbar buttons are combined",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "始终合并",
                "Always",
                vec![w_dw(RegRoot::CurrentUser, ADV, "TaskbarGlomLevel", 0)],
            ),
            opt(
                "占满时合并",
                "When full",
                vec![w_dw(RegRoot::CurrentUser, ADV, "TaskbarGlomLevel", 1)],
            ),
            opt(
                "从不合并",
                "Never",
                vec![w_dw(RegRoot::CurrentUser, ADV, "TaskbarGlomLevel", 2)],
            ),
        ],
    });

    // Win11EasyConfig Form2 #13: Auto-hide taskbar (StuckRects3 byte[8] bit 0)
    rules.push(ExtRule {
        id: "taskbar_auto_hide",
        source: RuleSource::Win11EasyConfig,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Explorer,
        notify: NotifyKind::RestartExplorerHint,
        title_zh: "自动隐藏任务栏",
        title_en: "Automatically hide taskbar",
        summary_zh: "按位修改 StuckRects3\\Settings 保留现有布局，切换任务栏自动隐藏",
        summary_en: "Toggle taskbar auto-hide bit in StuckRects3\\Settings",
        applies_note: "Win10 / Win11（需重启资源管理器）",
        default_option: 0,
        options: vec![
            opt(
                "常驻显示",
                "Always show",
                vec![ExtOp::BinaryBit {
                    root: RegRoot::CurrentUser,
                    subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3",
                    name: "Settings",
                    byte_index: 8,
                    bit_mask: 0x01,
                    set: false,
                }],
            ),
            opt(
                "自动隐藏",
                "Auto-hide",
                vec![ExtOp::BinaryBit {
                    root: RegRoot::CurrentUser,
                    subkey: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3",
                    name: "Settings",
                    byte_index: 8,
                    bit_mask: 0x01,
                    set: true,
                }],
            ),
        ],
    });

    // Dism++ #004
    rules.push(ExtRule {
        id: "dism_004_notification_center",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Explorer,
        notify: NotifyKind::RestartExplorerHint,
        title_zh: "操作中心与通知中心托盘",
        title_en: "Action Center / Notification Center",
        summary_zh: "隐藏右下角操作中心托盘图标（注意：平板模式下将无法手势呼出操作中心）",
        summary_en: "Hide the Action Center tray icon (disables tablet edge gesture)",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "显示（默认）",
                "Show",
                vec![del(
                    RegRoot::CurrentUser,
                    EXPLORER_POL_CU,
                    "DisableNotificationCenter",
                )],
            ),
            opt(
                "隐藏",
                "Hide",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    EXPLORER_POL_CU,
                    "DisableNotificationCenter",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #005
    rules.push(ExtRule {
        id: "dism_005_auto_tray",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "任务栏托盘图标折叠策略",
        title_en: "Taskbar notification area icons",
        summary_zh: "设置是否始终在任务栏展开显示所有托盘图标和通知（EnableAutoTray）",
        summary_en: "Always show all icons and notifications on the taskbar",
        applies_note: "Win10（Win11 22H2+ 由系统托盘列表控制）",
        default_option: 0,
        options: vec![
            opt(
                "按系统折叠",
                "Auto-hide",
                vec![w_dw(RegRoot::CurrentUser, EXPLORER, "EnableAutoTray", 1)],
            ),
            opt(
                "始终全部显示",
                "Show all",
                vec![w_dw(RegRoot::CurrentUser, EXPLORER, "EnableAutoTray", 0)],
            ),
        ],
    });

    // Dism++ #007
    rules.push(ExtRule {
        id: "dism_007_lock_taskbar",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "锁定任务栏",
        title_en: "Lock the taskbar",
        summary_zh: "防止误拖动改变任务栏位置或高度（TaskbarSizeMove）",
        summary_en: "Prevent resizing or moving the taskbar",
        applies_note: "Win10",
        default_option: 0,
        options: vec![
            opt(
                "锁定",
                "Locked",
                vec![w_dw(RegRoot::CurrentUser, ADV, "TaskbarSizeMove", 0)],
            ),
            opt(
                "解锁",
                "Unlocked",
                vec![w_dw(RegRoot::CurrentUser, ADV, "TaskbarSizeMove", 1)],
            ),
        ],
    });

    // Dism++ #008
    rules.push(ExtRule {
        id: "dism_008_small_taskbar_icons",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "任务栏使用小图标",
        title_en: "Use small taskbar buttons",
        summary_zh: "在任务栏使用紧凑小图标节省纵向空间（Win10 有效，Win11 忽略）",
        summary_en: "Use compact small buttons on the taskbar (Win10)",
        applies_note: "仅 Win10",
        default_option: 0,
        options: vec![
            opt(
                "默认大小",
                "Default",
                vec![w_dw(RegRoot::CurrentUser, ADV, "TaskbarSmallIcons", 0)],
            ),
            opt(
                "小图标",
                "Small",
                vec![w_dw(RegRoot::CurrentUser, ADV, "TaskbarSmallIcons", 1)],
            ),
        ],
    });

    // Dism++ #012
    rules.push(ExtRule {
        id: "dism_012_color_prevalence",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "开始菜单/任务栏/标题栏显示主题色",
        title_en: "Show accent color on Start, taskbar and title bars",
        summary_zh: "同步设置 Personalize 与 DWM 两处 ColorPrevalence 开关",
        summary_en: "Enable or disable accent color across taskbar, Start and title bars",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "关闭",
                "Off",
                vec![
                    w_dw(RegRoot::CurrentUser, PERSONALIZE, "ColorPrevalence", 0),
                    w_dw(RegRoot::CurrentUser, DWM, "ColorPrevalence", 0),
                ],
            ),
            opt(
                "显示主题色",
                "Show color",
                vec![
                    w_dw(RegRoot::CurrentUser, PERSONALIZE, "ColorPrevalence", 1),
                    w_dw(RegRoot::CurrentUser, DWM, "ColorPrevalence", 1),
                ],
            ),
        ],
    });

    // Dism++ #013
    rules.push(ExtRule {
        id: "dism_013_transparency",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "窗口与任务栏透明效果",
        title_en: "Windows transparency effects",
        summary_zh: "开启或关闭系统亚克力/云母透明效果（关闭可略微降低核显合成开销）",
        summary_en: "Toggle system transparency effects (EnableTransparency)",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启透明",
                "On",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    PERSONALIZE,
                    "EnableTransparency",
                    1,
                )],
            ),
            opt(
                "关闭透明",
                "Off",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    PERSONALIZE,
                    "EnableTransparency",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #015
    rules.push(ExtRule {
        id: "dism_015_inactive_titlebar",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::TraySettings,
        title_zh: "非活动窗口标题栏着色",
        title_en: "Inactive window title bar accent",
        summary_zh: "为非活动窗口标题栏设置柔和着色（AccentColorInactive），或恢复系统默认",
        summary_en: "Customize inactive window title bar color or reset to default",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "系统默认",
                "Default",
                vec![del(RegRoot::CurrentUser, DWM, "AccentColorInactive")],
            ),
            opt(
                "浅灰（推荐）",
                "Soft Gray",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    DWM,
                    "AccentColorInactive",
                    0x00F3_F3F3,
                )],
            ),
            opt(
                "深灰",
                "Slate",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    DWM,
                    "AccentColorInactive",
                    0x0033_3333,
                )],
            ),
            opt(
                "冷蓝灰",
                "Cool Blue",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    DWM,
                    "AccentColorInactive",
                    0x00E6_DCD3,
                )],
            ),
        ],
    });

    // Dism++ #016
    rules.push(ExtRule {
        id: "dism_016_wallpaper_quality",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::TaskbarTheme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "桌面壁纸 JPEG 导入质量",
        title_en: "Desktop wallpaper JPEG quality",
        summary_zh: "控制 Windows 压缩桌面壁纸的品质（默认 85% 有损压缩；高质量无损更清晰）",
        summary_en: "Control JPEG compression quality when setting desktop wallpaper",
        applies_note: "Win10 / Win11（重新应用壁纸后生效）",
        default_option: 1,
        options: vec![
            opt(
                "低质量（60%，更快）",
                "Low (60%)",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Control Panel\Desktop",
                    "JPEGImportQuality",
                    60,
                )],
            ),
            opt(
                "系统默认",
                "Default",
                vec![del(
                    RegRoot::CurrentUser,
                    r"Control Panel\Desktop",
                    "JPEGImportQuality",
                )],
            ),
            opt(
                "高质量（更清晰）",
                "High (100%)",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Control Panel\Desktop",
                    "JPEGImportQuality",
                    100,
                )],
            ),
        ],
    });

    // =========================================================================
    // 2. 资源管理器与桌面 (Explorer & Desktop)
    // =========================================================================

    // Win11EasyConfig Form2 #20: Win10 Explorer Style on Win11
    rules.push(ExtRule {
        id: "win10_explorer_style",
        source: RuleSource::Win11EasyConfig,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Advanced,
        restart: RestartNeed::Explorer,
        notify: NotifyKind::RestartExplorerHint,
        title_zh: "Win11 经典 Win10 资源管理器风格",
        title_en: "Classic Win10 File Explorer style on Win11",
        summary_zh: "在 Win11 上通过当前用户 CLSID 覆写恢复经典功能区工具栏（仅 Win11 > 22000 有效）",
        summary_en: "Restore classic Win10 ribbon Explorer via HKCU CLSID override",
        applies_note: "仅 Win11 22H2+（需重启资源管理器）",
        default_option: 0,
        options: vec![
            opt("Win11 现代风格", "Modern Win11", vec![
                ExtOp::DeleteKeyTree { root: RegRoot::CurrentUser, subkey: r"Software\Classes\CLSID\{2aa9162e-c906-4dd9-ad0b-3d24a8eef5a0}" },
                ExtOp::DeleteKeyTree { root: RegRoot::CurrentUser, subkey: r"Software\Classes\CLSID\{6480100b-5a83-4d1e-9f69-8ae5a88e9a33}" },
            ]),
            opt("Win10 经典风格", "Classic Win10", vec![
                w_sz(RegRoot::CurrentUser, r"Software\Classes\CLSID\{2aa9162e-c906-4dd9-ad0b-3d24a8eef5a0}", "", "CLSID_ItemsViewAdapter"),
                w_sz(RegRoot::CurrentUser, r"Software\Classes\CLSID\{2aa9162e-c906-4dd9-ad0b-3d24a8eef5a0}\InProcServer32", "", r"C:\Windows\System32\Windows.UI.FileExplorer.dll_"),
                w_sz(RegRoot::CurrentUser, r"Software\Classes\CLSID\{2aa9162e-c906-4dd9-ad0b-3d24a8eef5a0}\InProcServer32", "ThreadingModel", "Apartment"),
                w_sz(RegRoot::CurrentUser, r"Software\Classes\CLSID\{6480100b-5a83-4d1e-9f69-8ae5a88e9a33}", "", "File Explorer Xaml Island View Adapter"),
                w_sz(RegRoot::CurrentUser, r"Software\Classes\CLSID\{6480100b-5a83-4d1e-9f69-8ae5a88e9a33}\InProcServer32", "", r"C:\Windows\System32\Windows.UI.FileExplorer.dll_"),
                w_sz(RegRoot::CurrentUser, r"Software\Classes\CLSID\{6480100b-5a83-4d1e-9f69-8ae5a88e9a33}\InProcServer32", "ThreadingModel", "Apartment"),
            ]),
        ],
    });

    // Dism++ #041
    rules.push(ExtRule {
        id: "dism_041_compressed_overlay",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Explorer,
        notify: NotifyKind::AssocChanged,
        title_zh: "NTFS 压缩文件蓝色双箭头角标",
        title_en: "NTFS compressed file double-arrow overlay",
        summary_zh: "隐藏或恢复压缩文件/文件夹图标右上角的蓝色双箭头角标（Shell Icons\\179）",
        summary_en: "Hide or restore blue double-arrow overlay on compressed files",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "显示（默认）",
                "Show",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons",
                    "179",
                )],
            ),
            opt(
                "隐藏角标",
                "Hide",
                vec![w_sz(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons",
                    "179",
                    r"%systemroot%\system32\imageres.dll,197",
                )],
            ),
        ],
    });

    // Dism++ #042
    rules.push(ExtRule {
        id: "dism_042_shift_cmd",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Advanced,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Shift+右键显示「在此处打开命令窗口」",
        title_en: "Shift+Right-Click 'Open command window here'",
        summary_zh: "在文件夹及空白处 Shift+右键菜单中恢复经典 CMD 入口（可逆重命名 VelocityId）",
        summary_en: "Restore classic CMD entry in Shift+right-click folder menu",
        applies_note: "Win10 / Win11（部分系统键需管理员/所有权）",
        default_option: 0,
        options: vec![
            opt(
                "系统默认（隐藏）",
                "Default",
                vec![
                    ExtOp::MoveValue {
                        root: RegRoot::ClassesRoot,
                        subkey: r"Directory\shell\cmd",
                        old_name: "ShowBasedOnVelocityId",
                        new_name: "HideBasedOnVelocityId",
                    },
                    ExtOp::MoveValue {
                        root: RegRoot::ClassesRoot,
                        subkey: r"Directory\Background\shell\cmd",
                        old_name: "ShowBasedOnVelocityId",
                        new_name: "HideBasedOnVelocityId",
                    },
                ],
            ),
            opt(
                "显示 CMD 入口",
                "Show",
                vec![
                    ExtOp::MoveValue {
                        root: RegRoot::ClassesRoot,
                        subkey: r"Directory\shell\cmd",
                        old_name: "HideBasedOnVelocityId",
                        new_name: "ShowBasedOnVelocityId",
                    },
                    ExtOp::MoveValue {
                        root: RegRoot::ClassesRoot,
                        subkey: r"Directory\Background\shell\cmd",
                        old_name: "HideBasedOnVelocityId",
                        new_name: "ShowBasedOnVelocityId",
                    },
                ],
            ),
        ],
    });

    // Dism++ #045 + #046 (Unified 7-folder ThisPC policy)
    {
        let mut hide_ops = Vec::new();
        let mut show_ops = Vec::new();
        for sub in [
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag",
        ] {
            hide_ops.extend(w_sz_both(
                RegRoot::LocalMachine,
                sub,
                "ThisPCPolicy",
                "Hide",
            ));
            show_ops.extend(w_sz_both(
                RegRoot::LocalMachine,
                sub,
                "ThisPCPolicy",
                "Show",
            ));
        }
        rules.push(ExtRule {
            id: "dism_045_thispc_folders",
            source: RuleSource::DismPlusPlus,
            category: ExtCategory::ExplorerDesktop,
            risk: RiskLevel::Safe,
            restart: RestartNeed::None,
            notify: NotifyKind::AssocChanged,
            title_zh: "「此电脑」中的 7 个用户文件夹",
            title_en: "7 user folders inside This PC",
            summary_zh: "一键隐藏或显示「此电脑」里的桌面/文档/下载/图片/音乐/视频/3D对象文件夹（含 32/64 位视图）",
            summary_en: "Hide or show the 7 user folders inside This PC (Win10)",
            applies_note: "主要适用于 Win10",
            default_option: 0,
            options: vec![
                opt("显示（默认）", "Show", show_ops),
                opt("隐藏", "Hide", hide_ops),
            ],
        });
    }

    // Dism++ #047
    rules.push(ExtRule {
        id: "dism_047_desktop_watermark",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Explorer,
        notify: NotifyKind::None,
        title_zh: "桌面右下角系统版本水印",
        title_en: "Desktop version watermark",
        summary_zh: "关闭或显示桌面右下角 Windows 版本号水印（PaintDesktopVersion）",
        summary_en: "Hide or show the Windows build watermark on the desktop",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "隐藏水印",
                "Hide",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Control Panel\Desktop",
                    "PaintDesktopVersion",
                    0,
                )],
            ),
            opt(
                "显示版本号",
                "Show",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Control Panel\Desktop",
                    "PaintDesktopVersion",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #048
    rules.push(ExtRule {
        id: "dism_048_ribbon_minimized",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "资源管理器功能区（Ribbon）默认状态",
        title_en: "Explorer Ribbon default state",
        summary_zh: "设置打开文件资源管理器时顶部 Ribbon 功能区默认折叠或展开",
        summary_en: "Collapse or expand the File Explorer Ribbon by default",
        applies_note: "Win10（及经典模式 Win11）",
        default_option: 0,
        options: vec![
            opt(
                "默认折叠",
                "Minimized",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon",
                    "MinimizedStateTabletModeOff",
                    1,
                )],
            ),
            opt(
                "默认展开",
                "Expanded",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon",
                    "MinimizedStateTabletModeOff",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #049
    rules.push(ExtRule {
        id: "dism_049_disable_autoplay",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "插入 U 盘 / 媒体时自动播放",
        title_en: "AutoPlay for removable media",
        summary_zh: "关闭所有驱动器和可移动媒体的自动播放弹窗（DisableAutoplay）",
        summary_en: "Enable or disable AutoPlay for all drives and media",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "启用（默认）",
                "Enabled",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers",
                    "DisableAutoplay",
                    0,
                )],
            ),
            opt(
                "关闭自动播放",
                "Disabled",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers",
                    "DisableAutoplay",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #050
    rules.push(ExtRule {
        id: "dism_050_separate_process",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "在单独进程中打开文件夹窗口",
        title_en: "Launch folder windows in a separate process",
        summary_zh: "隔离文件夹窗口与桌面/任务栏进程，单个窗口卡死不拖垮任务栏（SeparateProcess）",
        summary_en: "Isolate folder windows from the taskbar shell process",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "共享进程（默认）",
                "Shared",
                vec![w_dw(RegRoot::CurrentUser, ADV, "SeparateProcess", 0)],
            ),
            opt(
                "独立进程",
                "Separate",
                vec![w_dw(RegRoot::CurrentUser, ADV, "SeparateProcess", 1)],
            ),
        ],
    });

    // Dism++ #053: Video thumbnail preview (reversible ShellEx <-> -ShellEx)
    {
        let exts = [
            ".mp4", ".3gp", ".m4v", ".mkv", ".m4a", ".mod", ".avi", ".wmv", ".mpg", ".mpeg",
            ".rmvb", ".mov",
        ];
        let disable_ops = exts
            .iter()
            .map(|e| {
                let old = match *e {
                    ".mp4" => r".mp4\ShellEx",
                    ".3gp" => r".3gp\ShellEx",
                    ".m4v" => r".m4v\ShellEx",
                    ".mkv" => r".mkv\ShellEx",
                    ".m4a" => r".m4a\ShellEx",
                    ".mod" => r".mod\ShellEx",
                    ".avi" => r".avi\ShellEx",
                    ".wmv" => r".wmv\ShellEx",
                    ".mpg" => r".mpg\ShellEx",
                    ".mpeg" => r".mpeg\ShellEx",
                    ".rmvb" => r".rmvb\ShellEx",
                    _ => r".mov\ShellEx",
                };
                ExtOp::RenameKey {
                    root: RegRoot::ClassesRoot,
                    old_subkey: old,
                    new_leaf: "-ShellEx",
                }
            })
            .collect();
        let enable_ops = exts
            .iter()
            .map(|e| {
                let old = match *e {
                    ".mp4" => r".mp4\-ShellEx",
                    ".3gp" => r".3gp\-ShellEx",
                    ".m4v" => r".m4v\-ShellEx",
                    ".mkv" => r".mkv\-ShellEx",
                    ".m4a" => r".m4a\-ShellEx",
                    ".mod" => r".mod\-ShellEx",
                    ".avi" => r".avi\-ShellEx",
                    ".wmv" => r".wmv\-ShellEx",
                    ".mpg" => r".mpg\-ShellEx",
                    ".mpeg" => r".mpeg\-ShellEx",
                    ".rmvb" => r".rmvb\-ShellEx",
                    _ => r".mov\-ShellEx",
                };
                ExtOp::RenameKey {
                    root: RegRoot::ClassesRoot,
                    old_subkey: old,
                    new_leaf: "ShellEx",
                }
            })
            .collect();
        rules.push(ExtRule {
            id: "dism_053_video_preview",
            source: RuleSource::DismPlusPlus,
            category: ExtCategory::ExplorerDesktop,
            risk: RiskLevel::Advanced,
            restart: RestartNeed::Explorer,
            notify: NotifyKind::AssocChanged,
            title_zh: "视频文件缩略图与预览（12 种格式）",
            title_en: "Video thumbnails & preview (12 formats)",
            summary_zh: "通过可逆改名 ShellEx ↔ -ShellEx 关闭视频缩略图解析，避免大视频目录卡死资源管理器",
            summary_en: "Disable or restore video shell preview handlers via reversible key rename",
            applies_note: "Win10 / Win11",
            default_option: 0,
            options: vec![
                opt("启用预览（默认）", "Enabled", enable_ops),
                opt("关闭预览", "Disabled", disable_ops),
            ],
        });
    }

    // Dism++ #054: Audio thumbnail preview
    rules.push(ExtRule {
        id: "dism_054_audio_preview",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Advanced,
        restart: RestartNeed::Explorer,
        notify: NotifyKind::AssocChanged,
        title_zh: "音频文件缩略图与预览（mp3/flac/ape）",
        title_en: "Audio thumbnails & preview (mp3/flac/ape)",
        summary_zh: "通过可逆改名 ShellEx ↔ -ShellEx 关闭音频封面/预览解析",
        summary_en: "Disable or restore audio shell preview handlers via reversible key rename",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "启用预览（默认）",
                "Enabled",
                vec![
                    ExtOp::RenameKey {
                        root: RegRoot::ClassesRoot,
                        old_subkey: r".ape\-ShellEx",
                        new_leaf: "ShellEx",
                    },
                    ExtOp::RenameKey {
                        root: RegRoot::ClassesRoot,
                        old_subkey: r".mp3\-ShellEx",
                        new_leaf: "ShellEx",
                    },
                    ExtOp::RenameKey {
                        root: RegRoot::ClassesRoot,
                        old_subkey: r".flac\-ShellEx",
                        new_leaf: "ShellEx",
                    },
                ],
            ),
            opt(
                "关闭预览",
                "Disabled",
                vec![
                    ExtOp::RenameKey {
                        root: RegRoot::ClassesRoot,
                        old_subkey: r".ape\ShellEx",
                        new_leaf: "-ShellEx",
                    },
                    ExtOp::RenameKey {
                        root: RegRoot::ClassesRoot,
                        old_subkey: r".mp3\ShellEx",
                        new_leaf: "-ShellEx",
                    },
                    ExtOp::RenameKey {
                        root: RegRoot::ClassesRoot,
                        old_subkey: r".flac\ShellEx",
                        new_leaf: "-ShellEx",
                    },
                ],
            ),
        ],
    });

    // Dism++ #057 & #058: Language bar
    rules.push(ExtRule {
        id: "dism_057_lang_bar",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "经典悬浮语言栏",
        title_en: "Floating language bar",
        summary_zh: "隐藏经典悬浮语言栏及最小化附加图标（CTF\\LangBar）",
        summary_en: "Hide classic floating language bar (CTF\\LangBar)",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "默认",
                "Default",
                vec![
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\Microsoft\CTF\LangBar",
                        "ShowStatus",
                        0,
                    ),
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\Microsoft\CTF\LangBar",
                        "ExtraIconsOnMinimized",
                        1,
                    ),
                ],
            ),
            opt(
                "隐藏语言栏",
                "Hidden",
                vec![
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\Microsoft\CTF\LangBar",
                        "ShowStatus",
                        4,
                    ),
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\Microsoft\CTF\LangBar",
                        "ExtraIconsOnMinimized",
                        0,
                    ),
                ],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_058_lang_bar_help",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "语言栏帮助按钮",
        title_en: "Language bar help button",
        summary_zh: "隐藏语言栏右侧多余的帮助按钮（DemoteLevel=3）",
        summary_en: "Hide the help button on the language bar",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt("默认", "Default", vec![del(RegRoot::CurrentUser, r"Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}", "DemoteLevel")]),
            opt("隐藏", "Hidden", vec![w_dw(RegRoot::CurrentUser, r"Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}", "DemoteLevel", 3)]),
        ],
    });

    // Dism++ #062
    rules.push(ExtRule {
        id: "dism_062_classic_volume",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::ExplorerDesktop,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "经典竖向音量控制条（Win7 样式）",
        title_en: "Classic vertical volume flyout",
        summary_zh: "切换托盘音量弹出条为经典竖向滑块（MTCUVC\\EnableMtcUvc=0）",
        summary_en: "Switch taskbar volume flyout to classic vertical style",
        applies_note: "Win10（Win11 22H2+ 部分忽略）",
        default_option: 0,
        options: vec![
            opt(
                "现代样式（默认）",
                "Modern",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\MTCUVC",
                    "EnableMtcUvc",
                )],
            ),
            opt(
                "经典样式",
                "Classic",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\MTCUVC",
                    "EnableMtcUvc",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #064 - #069: Desktop Icons (6 x 3-option combos)
    rules.push(desktop_icon_rule(
        "dism_064_desk_thispc",
        "桌面图标：此电脑",
        "Desktop icon: This PC",
        "{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
    ));
    rules.push(desktop_icon_rule(
        "dism_065_desk_recycle",
        "桌面图标：回收站",
        "Desktop icon: Recycle Bin",
        "{645FF040-5081-101B-9F08-00AA002F954E}",
    ));
    rules.push(desktop_icon_rule(
        "dism_066_desk_control",
        "桌面图标：控制面板",
        "Desktop icon: Control Panel",
        "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}",
    ));
    rules.push(desktop_icon_rule(
        "dism_067_desk_user",
        "桌面图标：用户文件夹",
        "Desktop icon: User's Files",
        "{59031a47-3f72-44a7-89c5-5595fe6b30ee}",
    ));
    rules.push(desktop_icon_rule(
        "dism_068_desk_network",
        "桌面图标：网络",
        "Desktop icon: Network",
        "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}",
    ));
    rules.push(desktop_icon_rule(
        "dism_069_desk_libraries",
        "桌面图标：库",
        "Desktop icon: Libraries",
        "{031E4825-7B94-4dc3-B131-E946B44C8DD5}",
    ));

    // Dism++ #070 - #076: Navigation Pane Icons (7 bitmask rules)
    rules.push(nav_pane_rule(
        "dism_070_nav_libraries",
        "导航窗格：库",
        "Nav pane: Libraries",
        "在资源管理器左侧导航窗格显示或隐藏「库」",
        r"CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder",
        0x0010_0000,
        vec![],
    ));
    rules.push(nav_pane_rule(
        "dism_071_nav_favorites",
        "导航窗格：收藏夹",
        "Nav pane: Favorites",
        "在资源管理器左侧导航窗格显示或隐藏「收藏夹」",
        r"CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder",
        0x0040_0000,
        vec![],
    ));
    rules.push(nav_pane_rule(
        "dism_072_nav_homegroup",
        "导航窗格：家庭组",
        "Nav pane: HomeGroup",
        "在资源管理器左侧导航窗格显示或隐藏「家庭组」（仅存在时有效）",
        r"CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder",
        0x0010_0000,
        vec![],
    ));
    rules.push(nav_pane_rule(
        "dism_073_nav_network",
        "导航窗格：网络",
        "Nav pane: Network",
        "在资源管理器左侧导航窗格显示或隐藏「网络」",
        r"CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder",
        0x0010_0000,
        vec![],
    ));
    rules.push(nav_pane_rule(
        "dism_074_nav_removable",
        "导航窗格：可移动设备",
        "Nav pane: Removable Drives",
        "在资源管理器左侧导航窗格显示或隐藏重复的「可移动设备」顶层节点",
        r"CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder",
        0x0010_0000,
        vec![],
    ));
    rules.push(nav_pane_rule(
        "dism_075_nav_onedrive",
        "导航窗格：OneDrive",
        "Nav pane: OneDrive",
        "在资源管理器左侧导航窗格显示或隐藏「OneDrive」",
        r"CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder",
        0x0010_0000,
        vec![],
    ));
    rules.push(nav_pane_rule(
        "dism_076_nav_quickaccess",
        "导航窗格：快速访问",
        "Nav pane: Quick Access",
        "隐藏左侧导航窗格「快速访问」并默认打开此电脑（注意：可能影响左侧拖拽固定）",
        r"CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder",
        0x0040_0000,
        vec![w_dw(RegRoot::CurrentUser, ADV, "LaunchTo", 1)],
    ));

    // =========================================================================
    // 3. 开始菜单与体验 (Start Menu & Experience)
    // =========================================================================

    // Win11EasyConfig Form5: Start Menu layout rows
    rules.push(ExtRule {
        id: "start_layout_rows",
        source: RuleSource::Win11EasyConfig,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Win11 开始菜单推荐区域布局",
        title_en: "Win11 Start Menu recommendations layout",
        summary_zh: "调整 Win11 开始菜单中「已固定」与「推荐的项目」占比（Start_Layout）",
        summary_en: "Adjust pinned vs recommended rows in Win11 Start Menu",
        applies_note: "仅 Win11",
        default_option: 1,
        options: vec![
            opt(
                "更多固定（少推荐）",
                "More pins",
                vec![w_dw(RegRoot::CurrentUser, ADV, "Start_Layout", 1)],
            ),
            opt(
                "系统默认",
                "Default",
                vec![w_dw(RegRoot::CurrentUser, ADV, "Start_Layout", 0)],
            ),
            opt(
                "更多推荐",
                "More recs",
                vec![w_dw(RegRoot::CurrentUser, ADV, "Start_Layout", 2)],
            ),
        ],
    });

    // Dism++ #024
    rules.push(ExtRule {
        id: "dism_024_start_suggestions",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "开始菜单应用推广与建议",
        title_en: "Start Menu app suggestions",
        summary_zh: "关闭开始菜单偶尔显示的应用商店推广建议（SubscribedContent-338388Enabled）",
        summary_en: "Turn off Start Menu promoted app suggestions",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "允许（默认）",
                "Allow",
                vec![
                    del(RegRoot::CurrentUser, CDM, "SubscribedContent-338388Enabled"),
                    del(RegRoot::CurrentUser, CDM, "SubscribedContent-338389Enabled"),
                ],
            ),
            opt(
                "禁止推广",
                "Disable",
                vec![
                    w_dw(
                        RegRoot::CurrentUser,
                        CDM,
                        "SubscribedContent-338388Enabled",
                        0,
                    ),
                    w_dw(
                        RegRoot::CurrentUser,
                        CDM,
                        "SubscribedContent-338389Enabled",
                        0,
                    ),
                ],
            ),
        ],
    });

    // Dism++ #025
    rules.push(ExtRule {
        id: "dism_025_no_store_openwith",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "「打开方式」中查找 Microsoft Store 应用",
        title_en: "Look for an app in Microsoft Store (Open With)",
        summary_zh: "打开未知文件类型时禁止弹出在 Microsoft Store 中查找应用（NoUseStoreOpenWith）",
        summary_en: "Disable 'Look for an app in the Store' in Open With dialog",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "允许（默认）",
                "Allow",
                vec![del(
                    RegRoot::LocalMachine,
                    EXPLORER_POL_LM,
                    "NoUseStoreOpenWith",
                )],
            ),
            opt(
                "禁止提示",
                "Disable",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    EXPLORER_POL_LM,
                    "NoUseStoreOpenWith",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #026
    rules.push(ExtRule {
        id: "dism_026_preinstalled_apps",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "预装推广应用自动下载",
        title_en: "Pre-installed promotional apps",
        summary_zh: "禁止系统自动下载安装微软预装推广应用（PreInstalledAppsEnabled=0）",
        summary_en: "Stop Windows from auto-installing pre-installed promo apps",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "允许（默认）",
                "Allow",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    CDM,
                    "PreInstalledAppsEnabled",
                    1,
                )],
            ),
            opt(
                "禁止自动安装",
                "Disable",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    CDM,
                    "PreInstalledAppsEnabled",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #027
    rules.push(ExtRule {
        id: "dism_027_lockscreen_spotlight",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "锁屏 Windows 聚焦轮换",
        title_en: "Lock screen Spotlight rotation",
        summary_zh: "开启或关闭锁屏界面 Windows 聚焦壁纸与文案轮换（RotatingLockScreenEnable）",
        summary_en: "Toggle Windows Spotlight rotation on the lock screen",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启",
                "On",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    CDM,
                    "RotatingLockScreenEnable",
                    1,
                )],
            ),
            opt(
                "关闭",
                "Off",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    CDM,
                    "RotatingLockScreenEnable",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #028
    rules.push(ExtRule {
        id: "dism_028_soft_landing",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "使用 Windows 时获取技巧与建议",
        title_en: "Tips, tricks and suggestions",
        summary_zh: "关闭系统通知里的「使用 Windows 时的技巧与建议」（SoftLandingEnabled=0）",
        summary_en: "Turn off Windows tips and suggestions notifications",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![w_dw(RegRoot::CurrentUser, CDM, "SoftLandingEnabled", 1)],
            ),
            opt(
                "关闭",
                "Off",
                vec![w_dw(RegRoot::CurrentUser, CDM, "SoftLandingEnabled", 0)],
            ),
        ],
    });

    // Dism++ #029
    rules.push(ExtRule {
        id: "dism_029_notify_new_apps",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "新安装应用高亮提示",
        title_en: "Highlight newly installed apps",
        summary_zh: "关闭安装新软件后弹出的「你有可打开此类文件的新应用」提示",
        summary_en: "Disable 'You have new apps that can open this type of file' alert",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![w_dw(RegRoot::CurrentUser, ADV, "Start_NotifyNewApps", 1)],
            ),
            opt(
                "关闭",
                "Off",
                vec![w_dw(RegRoot::CurrentUser, ADV, "Start_NotifyNewApps", 0)],
            ),
        ],
    });

    // Dism++ #030
    rules.push(ExtRule {
        id: "dism_030_silent_installed_apps",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "后台静默安装推广应用",
        title_en: "Silent background app installs",
        summary_zh: "禁止 Windows 在后台悄悄安装赞助商/推广 UWP 应用（SilentInstalledAppsEnabled=0）",
        summary_en: "Prevent silent background installation of sponsored apps",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt("允许（默认）", "Allow", vec![w_dw(RegRoot::CurrentUser, CDM, "SilentInstalledAppsEnabled", 1)]),
            opt("禁止静默安装", "Disable", vec![w_dw(RegRoot::CurrentUser, CDM, "SilentInstalledAppsEnabled", 0)]),
        ],
    });

    // Dism++ #031
    rules.push(ExtRule {
        id: "dism_031_gamedvr",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Xbox GameDVR 后台录制",
        title_en: "Xbox GameDVR background capture",
        summary_zh: "关闭 GameDVR 后台视频捕获，减少游戏帧率抖动与显存占用",
        summary_en: "Disable GameDVR capture to reduce gaming overhead",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "系统默认",
                "Default",
                vec![
                    del(
                        RegRoot::CurrentUser,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR",
                        "AppCaptureEnabled",
                    ),
                    del(
                        RegRoot::CurrentUser,
                        r"System\GameConfigStore",
                        "GameDVR_Enabled",
                    ),
                ],
            ),
            opt(
                "关闭 GameDVR",
                "Disable",
                vec![
                    w_dw(
                        RegRoot::CurrentUser,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR",
                        "AppCaptureEnabled",
                        0,
                    ),
                    w_dw(
                        RegRoot::CurrentUser,
                        r"System\GameConfigStore",
                        "GameDVR_Enabled",
                        0,
                    ),
                ],
            ),
        ],
    });

    // Dism++ #032
    rules.push(ExtRule {
        id: "dism_032_numlock_boot",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "登录界面默认开启小键盘 NumLock",
        title_en: "Enable NumLock on sign-in screen",
        summary_zh: "开机进入登录密码界面时自动打开数字小键盘（InitialKeyboardIndicators）",
        summary_en: "Turn on NumLock automatically at the Windows sign-in screen",
        applies_note: "Win10 / Win11（下次重启生效）",
        default_option: 0,
        options: vec![
            opt(
                "系统默认",
                "Default",
                vec![w_sz(
                    RegRoot::Users,
                    r".DEFAULT\Control Panel\Keyboard",
                    "InitialKeyboardIndicators",
                    "2147483648",
                )],
            ),
            opt(
                "默认开启",
                "On",
                vec![w_sz(
                    RegRoot::Users,
                    r".DEFAULT\Control Panel\Keyboard",
                    "InitialKeyboardIndicators",
                    "2147483650",
                )],
            ),
        ],
    });

    // Dism++ #034
    rules.push(ExtRule {
        id: "dism_034_disable_cortana",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "Cortana 语音助手策略",
        title_en: "Cortana policy",
        summary_zh: "通过组策略禁用 Cortana（Win10 有效，Win11 已退役 Cortana）",
        summary_en: "Disable Cortana via policy (Win10)",
        applies_note: "仅 Win10",
        default_option: 0,
        options: vec![
            opt(
                "系统默认",
                "Default",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
                    "AllowCortana",
                )],
            ),
            opt(
                "禁用 Cortana",
                "Disable",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Search",
                    "AllowCortana",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #035
    rules.push(ExtRule {
        id: "dism_035_first_logon_anim",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::StartExperience,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "新账户首次登录动画",
        title_en: "First sign-in animation",
        summary_zh: "关闭新建用户首次登录时的「嗨，我们正在为你准备」漫长全屏动画",
        summary_en: "Disable the first sign-in welcome animation for new accounts",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon",
                        "EnableFirstLogonAnimation",
                        1,
                    ),
                    del(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "EnableFirstLogonAnimation",
                    ),
                ],
            ),
            opt(
                "关闭动画",
                "Off",
                vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon",
                        "EnableFirstLogonAnimation",
                        0,
                    ),
                    del(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "EnableFirstLogonAnimation",
                    ),
                ],
            ),
        ],
    });

    // =========================================================================
    // 4. 输入法与组件 (IME & Components)
    // =========================================================================

    // Win11EasyConfig Form3: Edge Startup Boost
    rules.push(ExtRule {
        id: "edge_startup_boost",
        source: RuleSource::Win11EasyConfig,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Edge 启动增强（开机自启与后台驻留）",
        title_en: "Microsoft Edge Startup Boost",
        summary_zh: "禁止 Microsoft Edge 在开机时预加载并常驻后台占用内存（StartupBoostEnabled=0）",
        summary_en: "Disable Edge Startup Boost background residency via policy",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "允许（默认）",
                "Allow",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Edge",
                    "StartupBoostEnabled",
                )],
            ),
            opt(
                "禁止启动增强",
                "Disable",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Edge",
                    "StartupBoostEnabled",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #118 - #120: Microsoft Pinyin IME
    rules.push(ExtRule {
        id: "dism_118_pinyin_default_en",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "微软拼音默认输入模式",
        title_en: "Microsoft Pinyin default mode",
        summary_zh: "设置切换至微软拼音时默认使用英文还是中文输入（Default Mode）",
        summary_en: "Set Microsoft Pinyin default mode to Chinese or English",
        applies_note: "Win10 / Win11（简体中文输入法）",
        default_option: 0,
        options: vec![
            opt(
                "默认中文",
                "Chinese",
                vec![w_dw(RegRoot::CurrentUser, CHS_IME, "Default Mode", 0)],
            ),
            opt(
                "默认英文",
                "English",
                vec![w_dw(RegRoot::CurrentUser, CHS_IME, "Default Mode", 1)],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_119_pinyin_cloud",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "微软拼音云候选词",
        title_en: "Microsoft Pinyin cloud candidates",
        summary_zh: "关闭微软拼音联网云候选词，减少输入时网络请求与隐私上传",
        summary_en: "Disable Microsoft Pinyin cloud candidate lookup",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    CHS_IME,
                    "Enable Cloud Candidate",
                    1,
                )],
            ),
            opt(
                "关闭云候选",
                "Off",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    CHS_IME,
                    "Enable Cloud Candidate",
                    0,
                )],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_120_pinyin_fuzzy",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "微软拼音模糊音",
        title_en: "Microsoft Pinyin fuzzy input",
        summary_zh: "开启或关闭微软拼音模糊音识别（Enable Fuzzy Input）",
        summary_en: "Enable or disable fuzzy pinyin matching",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "关闭（默认）",
                "Off",
                vec![w_dw(RegRoot::CurrentUser, CHS_IME, "Enable Fuzzy Input", 0)],
            ),
            opt(
                "开启模糊音",
                "On",
                vec![w_dw(RegRoot::CurrentUser, CHS_IME, "Enable Fuzzy Input", 1)],
            ),
        ],
    });

    // Dism++ #121: Microsoft Bopomofo
    rules.push(ExtRule {
        id: "dism_121_bopomofo_mode",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "微软注音默认输入模式",
        title_en: "Microsoft Bopomofo default mode",
        summary_zh: "设置繁体微软注音输入法默认中文或英数模式（仅安装 zh-TW 输入法时有效）",
        summary_en: "Set Microsoft Bopomofo IME default input mode",
        applies_note: "仅安装繁体注音输入法时",
        default_option: 0,
        options: vec![
            opt(
                "中文模式",
                "Chinese",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\IME\15.0\IMETC",
                    "Default Input Mode",
                    0,
                )],
            ),
            opt(
                "英数模式",
                "Alphanumeric",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\IME\15.0\IMETC",
                    "Default Input Mode",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #131 & #132: Classic Notepad
    rules.push(ExtRule {
        id: "dism_131_notepad_wrap",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "经典记事本自动换行",
        title_en: "Classic Notepad word wrap",
        summary_zh: "启用或关闭经典 Win32 记事本默认自动换行（Win11 Store 新版记事本不读此键）",
        summary_en: "Enable word wrap in classic Win32 Notepad",
        applies_note: "Win10 / 经典记事本",
        default_option: 0,
        options: vec![
            opt(
                "关闭",
                "Off",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Notepad",
                    "fWrap",
                    0,
                )],
            ),
            opt(
                "开启自动换行",
                "On",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Notepad",
                    "fWrap",
                    1,
                )],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_132_notepad_statusbar",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "经典记事本显示状态栏",
        title_en: "Classic Notepad status bar",
        summary_zh: "始终显示经典 Win32 记事本底部行号/列号状态栏",
        summary_en: "Show status bar in classic Win32 Notepad",
        applies_note: "Win10 / 经典记事本",
        default_option: 0,
        options: vec![
            opt(
                "隐藏",
                "Hide",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Notepad",
                    "StatusBar",
                    0,
                )],
            ),
            opt(
                "显示状态栏",
                "Show",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Notepad",
                    "StatusBar",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #147 & #148: WinRAR
    rules.push(ExtRule {
        id: "dism_147_winrar_lock_toolbar",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "WinRAR 锁定工具栏",
        title_en: "WinRAR lock toolbar",
        summary_zh: "锁定 WinRAR 顶部工具栏避免误拖动（仅安装了 WinRAR 时生效）",
        summary_en: "Lock WinRAR toolbar layout (if WinRAR is installed)",
        applies_note: "仅安装了 WinRAR 时",
        default_option: 0,
        options: vec![
            opt(
                "未锁定",
                "Unlocked",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\WinRAR\General\Toolbar",
                    "Lock",
                    0,
                )],
            ),
            opt(
                "锁定工具栏",
                "Locked",
                vec![w_dw(
                    RegRoot::CurrentUser,
                    r"Software\WinRAR\General\Toolbar",
                    "Lock",
                    1,
                )],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_148_winrar_hide_email",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "WinRAR 右键「压缩并 E-mail」菜单",
        title_en: "WinRAR 'Compress and email' menu",
        summary_zh: "隐藏 WinRAR 右键菜单中多余的「压缩并 E-mail」选项",
        summary_en: "Hide 'Compress and email' items from WinRAR context menu",
        applies_note: "仅安装了 WinRAR 时",
        default_option: 0,
        options: vec![
            opt(
                "显示",
                "Show",
                vec![
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\WinRAR\Setup\MenuItems",
                        "EmailArc",
                        1,
                    ),
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\WinRAR\Setup\MenuItems",
                        "EmailOpt",
                        1,
                    ),
                ],
            ),
            opt(
                "隐藏",
                "Hide",
                vec![
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\WinRAR\Setup\MenuItems",
                        "EmailArc",
                        0,
                    ),
                    w_dw(
                        RegRoot::CurrentUser,
                        r"Software\WinRAR\Setup\MenuItems",
                        "EmailOpt",
                        0,
                    ),
                ],
            ),
        ],
    });

    // Dism++ #149: WMP
    rules.push(ExtRule {
        id: "dism_149_wmp_privacy",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::PrivacyIme,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Windows Media Player 跳过首次使用向导",
        title_en: "Skip WMP first-run privacy dialog",
        summary_zh: "首次启动旧版 Windows Media Player 时自动跳过隐私设置向导",
        summary_en: "Skip first-run setup dialog in Windows Media Player",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "默认",
                "Default",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\WindowsMediaPlayer",
                    "GroupPrivacyAcceptance",
                )],
            ),
            opt(
                "跳过向导",
                "Skip",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\WindowsMediaPlayer",
                    "GroupPrivacyAcceptance",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #150: Classic Windows Photo Viewer
    {
        const PV_KEY: &str =
            r"SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations";
        let exts = [
            ".jpg", ".png", ".jpeg", ".bmp", ".jpe", ".jfif", ".dib", ".ico", ".gif", ".tga",
        ];
        let enable_ops = exts
            .iter()
            .map(|e| {
                w_sz(
                    RegRoot::LocalMachine,
                    PV_KEY,
                    e,
                    "PhotoViewer.FileAssoc.Tiff",
                )
            })
            .collect();
        let disable_ops = exts
            .iter()
            .map(|e| del(RegRoot::LocalMachine, PV_KEY, e))
            .collect();
        rules.push(ExtRule {
            id: "dism_150_photo_viewer",
            source: RuleSource::DismPlusPlus,
            category: ExtCategory::PrivacyIme,
            risk: RiskLevel::Safe,
            restart: RestartNeed::None,
            notify: NotifyKind::AssocChanged,
            title_zh: "恢复经典 Windows 照片查看器",
            title_en: "Restore classic Windows Photo Viewer",
            summary_zh: "将 jpg/png/bmp/gif/ico 等 10 种图片格式注册到经典 Windows 照片查看器，打开方式即可选用",
            summary_en: "Register 10 common image extensions for classic Windows Photo Viewer",
            applies_note: "Win10 / Win11（强烈推荐）",
            default_option: 0,
            options: vec![
                opt("系统默认", "Default", disable_ops),
                opt("恢复经典照片查看器", "Restore", enable_ops),
            ],
        });
    }

    // =========================================================================
    // 5. 系统与更新策略 (System & Updates)
    // =========================================================================

    // Dism++ #122
    rules.push(ExtRule {
        id: "dism_122_wu_minor",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "自动安装次要 Windows 更新",
        title_en: "Auto-install minor Windows updates",
        summary_zh: "允许 Windows Update 在后台静默安装次要更新（AutoInstallMinorUpdates）",
        summary_en: "Allow automatic installation of minor updates",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "关闭",
                "Off",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    WU_AU,
                    "AutoInstallMinorUpdates",
                    0,
                )],
            ),
            opt(
                "自动安装",
                "On",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    WU_AU,
                    "AutoInstallMinorUpdates",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #123
    rules.push(ExtRule {
        id: "dism_123_wu_no_autoreboot",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "已登录用户时不自动重启更新",
        title_en: "No auto-restart with logged-on users",
        summary_zh: "防止 Windows 更新在用户仍在使用电脑时强行自动重启（NoAutoRebootWithLoggedOnUsers=1）",
        summary_en: "Prevent automatic reboot for updates while a user is signed in",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt("系统默认", "Default", vec![w_dw(RegRoot::LocalMachine, WU_AU, "NoAutoRebootWithLoggedOnUsers", 0)]),
            opt("禁止自动重启", "Block reboot", vec![w_dw(RegRoot::LocalMachine, WU_AU, "NoAutoRebootWithLoggedOnUsers", 1)]),
        ],
    });

    // Dism++ #127 (NEWH: 4-option AU policy)
    rules.push(ExtRule {
        id: "dism_127_wu_au_policy",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Windows 自动更新策略（AUOptions）",
        title_en: "Windows Automatic Updates policy",
        summary_zh: "高危策略：配置自动更新行为（自动安装 / 仅通知下载 / 仅检查 / 从不检查）",
        summary_en: "Configure Windows Update AUOptions policy",
        applies_note: "Win10 / Win11（专业版/企业版策略）",
        default_option: 3,
        options: vec![
            opt(
                "从不检查（高危）",
                "Never",
                vec![
                    w_dw(RegRoot::LocalMachine, WU_AU, "AUOptions", 1),
                    w_dw(RegRoot::LocalMachine, WU_AU, "NoAutoUpdate", 1),
                ],
            ),
            opt(
                "仅检查更新",
                "Notify only",
                vec![
                    w_dw(RegRoot::LocalMachine, WU_AU, "AUOptions", 2),
                    del(RegRoot::LocalMachine, WU_AU, "NoAutoUpdate"),
                ],
            ),
            opt(
                "检查并下载",
                "Download",
                vec![
                    w_dw(RegRoot::LocalMachine, WU_AU, "AUOptions", 3),
                    del(RegRoot::LocalMachine, WU_AU, "NoAutoUpdate"),
                ],
            ),
            opt(
                "自动安装（默认）",
                "Auto (Default)",
                vec![
                    del(RegRoot::LocalMachine, WU_AU, "AUOptions"),
                    del(RegRoot::LocalMachine, WU_AU, "NoAutoUpdate"),
                ],
            ),
        ],
    });

    // Dism++ #146 (NEWH)
    rules.push(ExtRule {
        id: "dism_146_auto_maintenance",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "系统自动维护计划",
        title_en: "Windows Scheduled Diagnostics / Maintenance",
        summary_zh: "高危：禁止系统空闲自动维护（注意：可能影响系统预读优化与磁盘维护）",
        summary_en: "Disable automatic scheduled diagnostics maintenance",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "允许（默认）",
                "Allow",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Windows\ScheduledDiagnostics",
                    "EnabledExecution",
                )],
            ),
            opt(
                "禁止自动维护",
                "Disable",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Windows\ScheduledDiagnostics",
                    "EnabledExecution",
                    0,
                )],
            ),
        ],
    });

    // Dism++ #152
    rules.push(ExtRule {
        id: "dism_152_vhd_expand",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::Advanced,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "动态 VHD 挂载空间分配策略",
        title_en: "VHD dynamic expansion on mount",
        summary_zh: "挂载动态 VHD/VHDX 时不预先占用最大磁盘空间（可能略微影响 VHD 性能）",
        summary_en: "Prevent dynamic VHD from expanding to full size on mount",
        applies_note: "Win10 / Win11（VHD 启动场景）",
        default_option: 0,
        options: vec![
            opt(
                "系统默认（展开）",
                "Default (1)",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SYSTEM\CurrentControlSet\Services\FsDepends\Parameters",
                    "VirtualDiskExpandOnMount",
                    1,
                )],
            ),
            opt(
                "不自动展开（4）",
                "No expand (4)",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SYSTEM\CurrentControlSet\Services\FsDepends\Parameters",
                    "VirtualDiskExpandOnMount",
                    4,
                )],
            ),
        ],
    });

    // Dism++ #153
    rules.push(ExtRule {
        id: "dism_153_bsod_autoreboot",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::Safe,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "蓝屏死机后自动重启",
        title_en: "Automatically restart on BSOD",
        summary_zh: "关闭蓝屏后自动重启以便看清停止代码排错（CrashControl\\AutoReboot）",
        summary_en: "Toggle automatic restart after a blue screen crash",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "自动重启（默认）",
                "Auto reboot",
                vec![w_dw(RegRoot::LocalMachine, CRASH, "AutoReboot", 1)],
            ),
            opt(
                "停留蓝屏排错",
                "Stay on BSOD",
                vec![w_dw(RegRoot::LocalMachine, CRASH, "AutoReboot", 0)],
            ),
        ],
    });

    // Dism++ #160: CrashDumpEnabled (3-option combo)
    rules.push(ExtRule {
        id: "dism_160_crash_dump",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "蓝屏内存转储（Dump）模式",
        title_en: "BSOD crash dump mode",
        summary_zh: "选择系统崩溃时写入的内存转储类型（无 / 小内存 256KB / 核心内存转储）",
        summary_en: "Select crash dump level written on BSOD",
        applies_note: "Win10 / Win11",
        default_option: 1,
        options: vec![
            opt(
                "无转储",
                "None",
                vec![w_dw(RegRoot::LocalMachine, CRASH, "CrashDumpEnabled", 0)],
            ),
            opt(
                "小内存转储（256KB）",
                "Minidump",
                vec![w_dw(RegRoot::LocalMachine, CRASH, "CrashDumpEnabled", 3)],
            ),
            opt(
                "核心内存转储",
                "Kernel dump",
                vec![w_dw(RegRoot::LocalMachine, CRASH, "CrashDumpEnabled", 2)],
            ),
        ],
    });

    // Dism++ #156 - #159 (NEWH: CBS / DPX / WER / WinSxS backups)
    rules.push(ExtRule {
        id: "dism_156_cbs_log",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "CBS 系统更新日志",
        title_en: "CBS servicing log",
        summary_zh: "高危：关闭 Windows\\Logs\\CBS 日志写入（关闭后更新失败将难以排障）",
        summary_en: "Disable CBS.log writing (hinders Windows Update troubleshooting)",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing",
                    "EnableLog",
                    1,
                )],
            ),
            opt(
                "关闭 CBS 日志",
                "Off",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing",
                    "EnableLog",
                    0,
                )],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_157_dpx_log",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "CBS DPX 解压日志",
        title_en: "CBS DPX log",
        summary_zh: "高危：关闭 CBS DPX 增量解压日志写入",
        summary_en: "Disable CBS DPX log writing",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing",
                    "EnableDpxLog",
                    1,
                )],
            ),
            opt(
                "关闭 DPX 日志",
                "Off",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing",
                    "EnableDpxLog",
                    0,
                )],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_158_wer_logging",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Windows 错误报告（WER）日志",
        title_en: "Windows Error Reporting logging",
        summary_zh: "高危：关闭 Windows 错误报告日志收集（LoggingDisabled=1）",
        summary_en: "Disable Windows Error Reporting logging",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "允许（默认）",
                "On",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting",
                    "LoggingDisabled",
                )],
            ),
            opt(
                "关闭 WER 日志",
                "Off",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting",
                    "LoggingDisabled",
                    1,
                )],
            ),
        ],
    });

    rules.push(ExtRule {
        id: "dism_159_sxs_backups",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "WinSxS 更新组件备份",
        title_en: "WinSxS component backups",
        summary_zh: "高危：禁止安装更新时保留旧组件备份（省空间但会导致更新无法卸载/还原）",
        summary_en: "Disable WinSxS component backups (prevents uninstalling updates)",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "保留备份（默认）",
                "Keep",
                vec![del(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\SideBySide\Configuration",
                    "DisableComponentBackups",
                )],
            ),
            opt(
                "禁止备份（高危）",
                "Disable",
                vec![w_dw(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows\CurrentVersion\SideBySide\Configuration",
                    "DisableComponentBackups",
                    1,
                )],
            ),
        ],
    });

    // Dism++ #161
    rules.push(ExtRule {
        id: "dism_161_report_boot_ok",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::Safe,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "系统启动成功报告（ReportBootOk）",
        title_en: "Winlogon ReportBootOk",
        summary_zh: "控制启动后是否向系统报告启动成功（注意值为字符串 \"1\"/\"0\"）",
        summary_en: "Toggle Winlogon ReportBootOk string value (\"1\" / \"0\")",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![w_sz(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon",
                    "ReportBootOk",
                    "1",
                )],
            ),
            opt(
                "关闭",
                "Off",
                vec![w_sz(
                    RegRoot::LocalMachine,
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon",
                    "ReportBootOk",
                    "0",
                )],
            ),
        ],
    });

    // Dism++ #162
    rules.push(ExtRule {
        id: "dism_162_bfe_netevents",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::Advanced,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "WFP / BFE 网络事件日志收集",
        title_en: "BFE / WFP network events collection",
        summary_zh: "关闭基础筛选引擎网络诊断事件收集（CollectNetEvents=0 + netsh wfp）",
        summary_en: "Disable BFE CollectNetEvents and WFP netevents diagnostics",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（默认）",
                "On",
                vec![
                    del(
                        RegRoot::LocalMachine,
                        r"SYSTEM\CurrentControlSet\Services\BFE\Parameters\Policy\Options",
                        "CollectNetEvents",
                    ),
                    ExtOp::NetshWfpNetEvents(true),
                ],
            ),
            opt(
                "关闭收集",
                "Off",
                vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SYSTEM\CurrentControlSet\Services\BFE\Parameters\Policy\Options",
                        "CollectNetEvents",
                        0,
                    ),
                    ExtOp::NetshWfpNetEvents(false),
                ],
            ),
        ],
    });

    // Dism++ #163
    rules.push(ExtRule {
        id: "dism_163_portable_os",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SystemUpdate,
        risk: RiskLevel::High,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "Windows To Go 便携系统标记",
        title_en: "Portable Operating System flag",
        summary_zh: "高危：设置 PortableOperatingSystem=1（会影响系统功能升级，仅便携移动系统使用）",
        summary_en: "Set PortableOperatingSystem flag (blocks feature upgrades)",
        applies_note: "Win10 / Win11（慎用）",
        default_option: 0,
        options: vec![
            opt("常规系统（默认）", "Normal", vec![del(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Control", "PortableOperatingSystem")]),
            opt("便携标记（WTG）", "Portable", vec![w_dw(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Control", "PortableOperatingSystem", 1)]),
        ],
    });

    // =========================================================================
    // 6. 安全与网络策略 (Security & Network)
    // =========================================================================

    // Dism++ #018
    rules.push(ExtRule {
        id: "dism_018_filter_admin_token",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SecurityNetwork,
        risk: RiskLevel::Advanced,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "内置 Administrator 启用 UAC 批准模式",
        title_en: "Admin Approval Mode for built-in Administrator",
        summary_zh: "开启后内置 Administrator 账号也受 UAC 保护且可正常打开微软商店应用（FilterAdministratorToken=1）",
        summary_en: "Enable UAC Admin Approval Mode for built-in Administrator",
        applies_note: "Win10 / Win11（需重启生效）",
        default_option: 0,
        options: vec![
            opt("系统默认", "Default", vec![del(RegRoot::LocalMachine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "FilterAdministratorToken")]),
            opt("开启批准模式", "Enable", vec![w_dw(RegRoot::LocalMachine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "FilterAdministratorToken", 1)]),
        ],
    });

    // Dism++ #020 (NEWH)
    rules.push(ExtRule {
        id: "dism_020_smartscreen",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SecurityNetwork,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Windows SmartScreen 筛选器",
        title_en: "Windows SmartScreen filter",
        summary_zh: "高危：关闭下载程序运行前的 SmartScreen 云端信誉拦截（降低安全性）",
        summary_en: "Disable or require admin for Windows SmartScreen filter",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "开启（推荐）",
                "On",
                vec![
                    del(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Policies\Microsoft\Windows\System",
                        "EnableSmartScreen",
                    ),
                    del(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Policies\Microsoft\Edge",
                        "SmartScreenEnabled",
                    ),
                    w_sz(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer",
                        "SmartScreenEnabled",
                        "Warn",
                    ),
                ],
            ),
            opt(
                "关闭（高危）",
                "Off",
                vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Policies\Microsoft\Windows\System",
                        "EnableSmartScreen",
                        0,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Policies\Microsoft\Edge",
                        "SmartScreenEnabled",
                        0,
                    ),
                    w_sz(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer",
                        "SmartScreenEnabled",
                        "Off",
                    ),
                ],
            ),
        ],
    });

    // Dism++ #021 (NEWH)
    rules.push(ExtRule {
        id: "dism_021_open_file_warning",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SecurityNetwork,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "下载文件「打开文件 - 安全警告」",
        title_en: "'Open File - Security Warning' dialog",
        summary_zh: "高危：将 .exe/.bat/.msi/.reg/.cmd 等加入低风险白名单以关闭运行前安全警告",
        summary_en: "Suppress Open File Security Warning for common executable types",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt(
                "显示警告（推荐）",
                "Warn",
                vec![del(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Policies\Associations",
                    "LowRiskFileTypes",
                )],
            ),
            opt(
                "关闭警告（高危）",
                "Suppress",
                vec![w_sz(
                    RegRoot::CurrentUser,
                    r"Software\Microsoft\Windows\CurrentVersion\Policies\Associations",
                    "LowRiskFileTypes",
                    ".bat;.exe;.reg;.vbs;.chm;.msi;.js;.cmd",
                )],
            ),
        ],
    });

    // Dism++ #133 (NEWH)
    rules.push(ExtRule {
        id: "dism_133_default_shares",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SecurityNetwork,
        risk: RiskLevel::High,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "系统默认管理共享（C$/ADMIN$）",
        title_en: "Administrative default shares (C$/ADMIN$)",
        summary_zh: "关闭局域网默认隐藏管理共享（AutoShareServer/AutoShareWks=0，需重启生效）",
        summary_en: "Disable default administrative SMB shares",
        applies_note: "Win10 / Win11（需重启生效）",
        default_option: 0,
        options: vec![
            opt(
                "系统默认",
                "Default",
                vec![
                    del(
                        RegRoot::LocalMachine,
                        r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters",
                        "AutoShareServer",
                    ),
                    del(
                        RegRoot::LocalMachine,
                        r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters",
                        "AutoShareWks",
                    ),
                ],
            ),
            opt(
                "关闭默认共享",
                "Disable",
                vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters",
                        "AutoShareServer",
                        0,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters",
                        "AutoShareWks",
                        0,
                    ),
                ],
            ),
        ],
    });

    // Dism++ #134 (NEWH)
    rules.push(ExtRule {
        id: "dism_134_firewall",
        source: RuleSource::DismPlusPlus,
        category: ExtCategory::SecurityNetwork,
        risk: RiskLevel::High,
        restart: RestartNeed::None,
        notify: NotifyKind::None,
        title_zh: "Windows 防火墙（域/专用/公用）",
        title_en: "Windows Firewall (all profiles)",
        summary_zh: "高危：同时关闭或开启全部三个网络配置文件的 Windows 防火墙（仅安装第三方防火墙时建议关闭）",
        summary_en: "Enable or disable Windows Firewall across Domain/Standard/Public profiles",
        applies_note: "Win10 / Win11",
        default_option: 0,
        options: vec![
            opt("开启防火墙（推荐）", "On", vec![
                w_dw(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile", "EnableFirewall", 1),
                w_dw(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile", "EnableFirewall", 1),
                w_dw(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile", "EnableFirewall", 1),
            ]),
            opt("关闭防火墙（高危）", "Off", vec![
                w_dw(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile", "EnableFirewall", 0),
                w_dw(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile", "EnableFirewall", 0),
                w_dw(RegRoot::LocalMachine, r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile", "EnableFirewall", 0),
            ]),
        ],
    });

    // Dism++ #17: 4-level UAC (matching Dism++ & Win11EasyConfig semantics)
    rules.push(ExtRule {
        id: "dism_017_uac_level",
        source: RuleSource::Merged,
        category: ExtCategory::SecurityNetwork,
        risk: RiskLevel::High,
        restart: RestartNeed::Reboot,
        notify: NotifyKind::None,
        title_zh: "用户账户控制（UAC）通知级别",
        title_en: "User Account Control (UAC) Level",
        summary_zh: "完整 4 档 UAC 策略：始终通知 / 仅应用更改时通知（默认）/ 不降低桌面亮度 / 从不通知（高危）",
        summary_en: "Full 4-level UAC policy: Always notify / Default / Without dimming / Never notify",
        applies_note: "需管理员权限；重启或注销生效",
        default_option: 1,
        options: vec![
            ExtOption {
                label_zh: "始终通知",
                label_en: "Always",
                ops: vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "EnableLUA",
                        1,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "ConsentPromptBehaviorAdmin",
                        2,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "PromptOnSecureDesktop",
                        1,
                    ),
                ],
            },
            ExtOption {
                label_zh: "默认通知",
                label_en: "Default",
                ops: vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "EnableLUA",
                        1,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "ConsentPromptBehaviorAdmin",
                        5,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "PromptOnSecureDesktop",
                        1,
                    ),
                ],
            },
            ExtOption {
                label_zh: "不降亮度",
                label_en: "No dim",
                ops: vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "EnableLUA",
                        1,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "ConsentPromptBehaviorAdmin",
                        5,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "PromptOnSecureDesktop",
                        0,
                    ),
                ],
            },
            ExtOption {
                label_zh: "从不通知（高危）",
                label_en: "Never (Risk)",
                ops: vec![
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "EnableLUA",
                        1,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "ConsentPromptBehaviorAdmin",
                        0,
                    ),
                    w_dw(
                        RegRoot::LocalMachine,
                        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                        "PromptOnSecureDesktop",
                        0,
                    ),
                ],
            },
        ],
    });

    rules
}

// --- reading & matching -----------------------------------------------------

fn view_for(wow64_32: bool) -> RegView {
    if wow64_32 {
        RegView::View32
    } else {
        RegView::View64
    }
}

fn op_matches(op: &ExtOp) -> bool {
    match op {
        ExtOp::Write {
            root,
            subkey,
            name,
            data,
            wow64_32,
        } => {
            let Ok(Some(cur)) =
                wa_win::reg::try_read_value(*root, subkey, name, view_for(*wow64_32))
            else {
                return false;
            };
            match (&cur, data) {
                (RegData::String(a), RegData::String(b)) => a.eq_ignore_ascii_case(b),
                _ => cur == *data,
            }
        }
        ExtOp::DeleteValue {
            root,
            subkey,
            name,
            wow64_32,
        } => matches!(
            wa_win::reg::try_read_value(*root, subkey, name, view_for(*wow64_32)),
            Ok(None)
        ),
        ExtOp::DeleteKeyTree { root, subkey } => {
            !wa_win::reg::key_exists(*root, subkey, RegView::View64)
        }
        ExtOp::BitwiseOr {
            root,
            subkey,
            name,
            mask,
            wow64_32,
        } => match wa_win::reg::try_read_value(*root, subkey, name, view_for(*wow64_32)) {
            Ok(Some(RegData::Dword(v))) => (v & mask) == *mask,
            _ => false,
        },
        ExtOp::BitwiseAnd {
            root,
            subkey,
            name,
            mask,
            wow64_32,
        } => match wa_win::reg::try_read_value(*root, subkey, name, view_for(*wow64_32)) {
            Ok(Some(RegData::Dword(v))) => (v & !mask) == 0,
            _ => false,
        },
        ExtOp::RenameKey {
            root,
            old_subkey,
            new_leaf,
        } => {
            let target = renamed_path(old_subkey, new_leaf);
            let old_exists = wa_win::reg::key_exists(*root, old_subkey, RegView::View64);
            let new_exists = wa_win::reg::key_exists(*root, &target, RegView::View64);
            !old_exists && new_exists
        }
        ExtOp::MoveValue {
            root,
            subkey,
            new_name,
            ..
        } => matches!(
            wa_win::reg::try_read_value(*root, subkey, new_name, RegView::View64),
            Ok(Some(_))
        ),
        ExtOp::BinaryBit {
            root,
            subkey,
            name,
            byte_index,
            bit_mask,
            set,
        } => match wa_win::reg::try_read_value(*root, subkey, name, RegView::View64) {
            Ok(Some(RegData::Binary(bytes))) if *byte_index < bytes.len() => {
                ((bytes[*byte_index] & bit_mask) != 0) == *set
            }
            _ => false,
        },
        ExtOp::NetshWfpNetEvents(_) => true,
    }
}

fn renamed_path(old_subkey: &str, new_leaf: &str) -> String {
    match old_subkey.rsplit_once('\\') {
        Some((parent, _)) => format!("{parent}\\{new_leaf}"),
        None => new_leaf.to_string(),
    }
}

fn option_matches(option: &ExtOption) -> bool {
    if option.ops.is_empty() {
        return false;
    }
    // For multi-extension RenameKey rules (like video/audio preview), if none of
    // the extensions exist at all, don't falsely match.
    let rename_only = option
        .ops
        .iter()
        .all(|o| matches!(o, ExtOp::RenameKey { .. }));
    if rename_only {
        let mut any_present = false;
        for op in &option.ops {
            if let ExtOp::RenameKey {
                root,
                old_subkey,
                new_leaf,
            } = op
            {
                let old_ex = wa_win::reg::key_exists(*root, old_subkey, RegView::View64);
                let new_ex = wa_win::reg::key_exists(
                    *root,
                    &renamed_path(old_subkey, new_leaf),
                    RegView::View64,
                );
                if old_ex {
                    return false;
                }
                if new_ex {
                    any_present = true;
                }
            }
        }
        return any_present;
    }
    option.ops.iter().all(op_matches)
}

fn detect_rule_active_option(rule: &ExtRule) -> Option<usize> {
    // Explicit real-machine readback for WFP/BFE network events: do not let
    // `NetshWfpNetEvents(_)` blindly claim a match; inspect the live registry.
    if rule.id == "dism_162_bfe_netevents" {
        return match wa_win::reg::try_read_value(
            RegRoot::LocalMachine,
            r"SYSTEM\CurrentControlSet\Services\BFE\Parameters\Policy\Options",
            "CollectNetEvents",
            RegView::View64,
        ) {
            Ok(None) | Ok(Some(RegData::Dword(1))) => Some(0),
            Ok(Some(RegData::Dword(0))) => Some(1),
            _ => None,
        };
    }

    // Check non-default options first so explicit overrides take
    // precedence over "missing value = default".
    for (idx, opt) in rule.options.iter().enumerate() {
        if idx != rule.default_option && option_matches(opt) {
            return Some(idx);
        }
    }
    if let Some(def) = rule.options.get(rule.default_option) {
        if option_matches(def) {
            return Some(rule.default_option);
        }
        // In multi-value rules, Windows often leaves some sibling values unset
        // while writing defaults to others. Treat each `Write` as default-matched
        // when it equals the default OR is genuinely absent (`Ok(None)`), never
        // when a different value exists or access fails (`Err`).
        let default_or_missing = !def.ops.is_empty()
            && def.ops.iter().all(|op| match op {
                ExtOp::Write {
                    root,
                    subkey,
                    name,
                    wow64_32,
                    ..
                } => {
                    op_matches(op)
                        || matches!(
                            wa_win::reg::try_read_value(*root, subkey, name, view_for(*wow64_32)),
                            Ok(None)
                        )
                }
                _ => op_matches(op),
            });
        if default_or_missing {
            return Some(rule.default_option);
        }
    }
    None
}

pub fn read_extended_statuses() -> Vec<ExtRuleStatus> {
    let build = crate::current_os_build();
    extended_catalog()
        .into_iter()
        .map(|rule| {
            let compat = wa_compat::check_requirement(ext_rule_os_requirement(rule.id), build);
            if !compat.supported {
                let reason_zh = compat
                    .reason_zh
                    .clone()
                    .unwrap_or_else(|| "当前系统版本不适用".to_string());
                let reason_en = compat
                    .reason_en
                    .clone()
                    .unwrap_or_else(|| "Not applicable on this Windows build".to_string());
                return ExtRuleStatus {
                    rule,
                    active_option: None,
                    detail_zh: reason_zh,
                    detail_en: reason_en,
                    compat,
                };
            }
            let active = detect_rule_active_option(&rule);
            let (detail_zh, detail_en) = match active {
                Some(i) => (
                    format!("当前：{}", rule.options[i].label_zh),
                    format!("Current: {}", rule.options[i].label_en),
                ),
                None => (
                    "当前：系统自定义状态".to_string(),
                    "Current: Custom system state".to_string(),
                ),
            };
            ExtRuleStatus {
                rule,
                active_option: active,
                detail_zh,
                detail_en,
                compat,
            }
        })
        .collect()
}

// --- transactional service --------------------------------------------------

pub struct ExtTweakService {
    data_dir: PathBuf,
}

impl ExtTweakService {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    fn journal_path(&self) -> PathBuf {
        self.data_dir.join(EXT_JOURNAL_FILE)
    }

    fn backups_dir(&self) -> PathBuf {
        self.data_dir.join(EXT_BACKUPS_DIR)
    }

    fn audit(&self, line: &str) {
        let path = self.data_dir.join(AUDIT_LOG_FILE);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{} [扩展调优] {line}", wa_win::local_time_string());
        }
    }

    fn read_journal(&self) -> ExtRollbackJournal {
        let path = self.journal_path();
        fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn save_journal(&self, j: &ExtRollbackJournal) -> Result<(), String> {
        let path = self.journal_path();
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let data = serde_json::to_vec_pretty(j).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, &data).map_err(|e| e.to_string())?;
        if fs::rename(&tmp, &path).is_err() {
            fs::write(&path, &data).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }

    pub fn pending_count(&self) -> usize {
        self.read_journal()
            .records
            .iter()
            .filter(|r| !r.restored)
            .count()
    }

    pub fn latest_timestamp(&self) -> Option<String> {
        self.read_journal()
            .records
            .into_iter()
            .rev()
            .find(|r| !r.restored)
            .map(|r| r.timestamp)
    }

    pub fn list_records(&self) -> Vec<ExtRollbackSummary> {
        self.read_journal()
            .records
            .into_iter()
            .enumerate()
            .map(|(index, r)| ExtRollbackSummary {
                index,
                timestamp: r.timestamp,
                rule_id: r.rule_id,
                title_zh: r.title_zh,
                option_label: r.option_label,
                backup_dir: r.backup_dir,
                step_details: r.steps.iter().map(describe_ext_step).collect(),
                restored: r.restored,
                restored_at: r.restored_at,
            })
            .collect()
    }

    pub fn apply(&self, rule_id: &str, option_idx: usize) -> Result<String, String> {
        self.apply_with_scope(rule_id, option_idx, false)
    }

    /// Apply a rule option; when `sync_default_user` is true, any `HKCU` registry
    /// op is also mirrored to `HKEY_USERS\.DEFAULT` (Dism++ New User scope) and
    /// recorded in the same atomic rollback journal entry.
    pub fn apply_with_scope(
        &self,
        rule_id: &str,
        option_idx: usize,
        sync_default_user: bool,
    ) -> Result<String, String> {
        let rule = extended_catalog()
            .into_iter()
            .find(|r| r.id == rule_id)
            .ok_or_else(|| format!("未找到调优项：{rule_id}"))?;
        let compat = wa_compat::check_requirement(
            ext_rule_os_requirement(rule.id),
            crate::current_os_build(),
        );
        if !compat.supported {
            return Err(format!(
                "当前系统不适用「{}」：{}",
                rule.title_zh,
                compat.reason_zh.as_deref().unwrap_or("版本不兼容")
            ));
        }
        let option = rule
            .options
            .get(option_idx)
            .ok_or_else(|| "选项索引越界".to_string())?;
        let previous_option_idx = detect_rule_active_option(&rule);

        let stamp: String = wa_win::local_time_string()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let backup_rel = format!("{EXT_BACKUPS_DIR}/{stamp}-{rule_id}");
        let backup_dir = self.backups_dir().join(format!("{stamp}-{rule_id}"));
        let _ = fs::create_dir_all(&backup_dir);

        let mut undo_steps = Vec::new();
        let mut exported_keys = Vec::new();
        let mut synced_default = false;

        for (op_idx, op) in option.ops.iter().enumerate() {
            if let Some((root, subkey, view)) = op_export_target(op) {
                let tag = format!("{}:{subkey}:{view:?}", root.name());
                if !exported_keys.contains(&tag) && wa_win::reg::key_exists(root, subkey, view) {
                    let fname = format!("key-{:02}.reg", exported_keys.len() + 1);
                    let _ =
                        wa_win::reg::export_key_file(root, subkey, view, &backup_dir.join(fname));
                    exported_keys.push(tag);
                }
            }
            match execute_op(op, &backup_dir, &backup_rel, op_idx) {
                Ok(step) => {
                    if let Some(u) = step {
                        undo_steps.push(u);
                    }
                    if sync_default_user {
                        match execute_default_user_mirror(op) {
                            Ok(Some(u_def)) => {
                                synced_default = true;
                                undo_steps.push(u_def);
                            }
                            Ok(None) => {}
                            Err(err) => {
                                for s in undo_steps.iter().rev() {
                                    let _ = restore_step(s, &self.data_dir);
                                }
                                return Err(format!("{err}（已自动回滚本项已改步骤）"));
                            }
                        }
                    }
                }
                Err(err) => {
                    for s in undo_steps.iter().rev() {
                        let _ = restore_step(s, &self.data_dir);
                    }
                    return Err(format!("{err}（已自动回滚本项已改步骤）"));
                }
            }
        }

        match rule.notify {
            NotifyKind::TraySettings => wa_win::shell::notify_tray_settings(),
            NotifyKind::AssocChanged => wa_win::shell::refresh_icon_cache(),
            NotifyKind::None | NotifyKind::RestartExplorerHint => {}
        }

        let mut journal = self.read_journal();
        let scope_note = if synced_default {
            "（已同步写入新用户 .DEFAULT）"
        } else {
            ""
        };

        if let Some(orig_pos) = journal
            .records
            .iter()
            .position(|r| r.rule_id == rule.id && !r.restored)
        {
            let orig = journal.records[orig_pos].clone();
            let reverted = orig.previous_option_idx == Some(option_idx)
                || (orig.previous_option_idx.is_none()
                    && rule.options.len() == 2
                    && orig.option_label != option.label_zh);

            if reverted {
                let old_dirs: Vec<String> = journal
                    .records
                    .iter()
                    .filter(|r| r.rule_id == rule.id && !r.restored && !r.backup_dir.is_empty())
                    .map(|r| r.backup_dir.clone())
                    .collect();
                journal
                    .records
                    .retain(|r| !(r.rule_id == rule.id && !r.restored));
                self.save_journal(&journal)?;
                let _ = fs::remove_dir_all(&backup_dir);
                for rel in old_dirs {
                    let _ = fs::remove_dir_all(self.data_dir.join(rel));
                }
                let msg = format!(
                    "已将「{}」恢复为修改前状态「{}」{scope_note}，已自动移除对应备份记录",
                    rule.title_zh, option.label_zh
                );
                self.audit(&msg);
                return Ok(msg);
            }

            // Still modified -> keep original baseline steps/backup_dir and collapse duplicates.
            let keep_ts = wa_win::local_time_string();
            let keep_bdir = orig.backup_dir.clone();
            journal.records[orig_pos].option_label = option.label_zh.to_string();
            journal.records[orig_pos].timestamp = keep_ts;
            let mut idx_cur = 0usize;
            journal.records.retain(|r| {
                let keep = idx_cur == orig_pos || !(r.rule_id == rule.id && !r.restored);
                idx_cur += 1;
                keep
            });
            self.save_journal(&journal)?;
            let _ = fs::remove_dir_all(&backup_dir);
            let msg = format!(
                "已将「{}」更新为「{}」{scope_note}（沿用原始备份 data\\{}）",
                rule.title_zh,
                option.label_zh,
                keep_bdir.replace('/', "\\")
            );
            self.audit(&msg);
            return Ok(msg);
        }

        journal.records.push(ExtRollbackRecord {
            timestamp: wa_win::local_time_string(),
            rule_id: rule.id.to_string(),
            title_zh: rule.title_zh.to_string(),
            option_label: option.label_zh.to_string(),
            previous_option_idx,
            backup_dir: backup_rel.clone(),
            steps: undo_steps,
            restored: false,
            restored_at: None,
        });
        self.save_journal(&journal)?;
        let msg = format!(
            "已将「{}」设为「{}」{scope_note}；备份目录 data\\{}",
            rule.title_zh,
            option.label_zh,
            backup_rel.replace('/', "\\")
        );
        self.audit(&msg);
        Ok(msg)
    }

    pub fn rollback_by_index(&self, index: usize) -> Result<String, String> {
        let mut journal = self.read_journal();
        let Some(rec) = journal.records.get(index).cloned() else {
            return Err("未找到指定的高级调优备份记录".to_string());
        };
        if rec.restored {
            return Err(format!("「{}」已经还原过", rec.title_zh));
        }
        for step in rec.steps.iter().rev() {
            restore_step(step, &self.data_dir)?;
        }
        wa_win::shell::notify_tray_settings();
        wa_win::shell::refresh_icon_cache();
        journal.records[index].restored = true;
        journal.records[index].restored_at = Some(wa_win::local_time_string());
        self.save_journal(&journal)?;
        let msg = format!("已还原「{}」（恢复修改前状态）", rec.title_zh);
        self.audit(&msg);
        Ok(msg)
    }

    pub fn rollback_last(&self) -> Result<String, String> {
        let journal = self.read_journal();
        let Some(idx) = journal.records.iter().rposition(|r| !r.restored) else {
            return Err("扩展调优没有可撤销的记录".to_string());
        };
        self.rollback_by_index(idx)
    }
}

fn parse_root(s: &str) -> Result<RegRoot, String> {
    match s {
        "HKEY_LOCAL_MACHINE" => Ok(RegRoot::LocalMachine),
        "HKEY_CURRENT_USER" => Ok(RegRoot::CurrentUser),
        "HKEY_CLASSES_ROOT" => Ok(RegRoot::ClassesRoot),
        "HKEY_USERS" => Ok(RegRoot::Users),
        other => Err(format!("未知注册表根键：{other}")),
    }
}

fn op_export_target(op: &ExtOp) -> Option<(RegRoot, &str, RegView)> {
    match op {
        ExtOp::Write {
            root,
            subkey,
            wow64_32,
            ..
        }
        | ExtOp::DeleteValue {
            root,
            subkey,
            wow64_32,
            ..
        }
        | ExtOp::BitwiseOr {
            root,
            subkey,
            wow64_32,
            ..
        }
        | ExtOp::BitwiseAnd {
            root,
            subkey,
            wow64_32,
            ..
        } => Some((*root, subkey, view_for(*wow64_32))),
        ExtOp::DeleteKeyTree { root, subkey }
        | ExtOp::MoveValue { root, subkey, .. }
        | ExtOp::BinaryBit { root, subkey, .. } => Some((*root, subkey, RegView::View64)),
        ExtOp::RenameKey {
            root, old_subkey, ..
        } => Some((*root, old_subkey, RegView::View64)),
        ExtOp::NetshWfpNetEvents(_) => None,
    }
}

fn execute_default_user_mirror(op: &ExtOp) -> Result<Option<ExtUndoStep>, String> {
    match op {
        ExtOp::Write {
            root: RegRoot::CurrentUser,
            subkey,
            name,
            data,
            wow64_32,
        } => {
            let def_sub = format!(r".DEFAULT\{subkey}");
            let view = view_for(*wow64_32);
            let key_existed = wa_win::reg::key_exists(RegRoot::Users, &def_sub, view);
            let prev = wa_win::reg::try_read_value(RegRoot::Users, &def_sub, name, view)
                .map_err(|e| format!("读取 .DEFAULT 原值失败：{e}"))?;
            let key = RegKey::create(RegRoot::Users, &def_sub, view)
                .map_err(|e| format!("写入 .DEFAULT 失败（需管理员）：{e}"))?;
            key.set_value(name, data)
                .map_err(|e| format!("写入 .DEFAULT 失败：{e}"))?;
            Ok(Some(ExtUndoStep::RegValue {
                root: RegRoot::Users.name().to_string(),
                subkey: def_sub,
                name: (*name).to_string(),
                wow64_32: *wow64_32,
                existed: prev.is_some(),
                key_existed,
                data: prev.as_ref().map(SavedRegData::from),
            }))
        }
        ExtOp::DeleteValue {
            root: RegRoot::CurrentUser,
            subkey,
            name,
            wow64_32,
        } => {
            let def_sub = format!(r".DEFAULT\{subkey}");
            let view = view_for(*wow64_32);
            let key_existed = wa_win::reg::key_exists(RegRoot::Users, &def_sub, view);
            let prev = wa_win::reg::try_read_value(RegRoot::Users, &def_sub, name, view)
                .map_err(|e| format!("读取 .DEFAULT 原值失败：{e}"))?;
            let _ = wa_win::reg::delete_value(RegRoot::Users, &def_sub, name, view);
            Ok(Some(ExtUndoStep::RegValue {
                root: RegRoot::Users.name().to_string(),
                subkey: def_sub,
                name: (*name).to_string(),
                wow64_32: *wow64_32,
                existed: prev.is_some(),
                key_existed,
                data: prev.as_ref().map(SavedRegData::from),
            }))
        }
        _ => Ok(None),
    }
}

fn execute_op(
    op: &ExtOp,
    backup_dir: &Path,
    backup_rel: &str,
    op_idx: usize,
) -> Result<Option<ExtUndoStep>, String> {
    match op {
        ExtOp::Write {
            root,
            subkey,
            name,
            data,
            wow64_32,
        } => {
            let view = view_for(*wow64_32);
            let key_existed = wa_win::reg::key_exists(*root, subkey, view);
            let prev = wa_win::reg::try_read_value(*root, subkey, name, view)
                .map_err(|e| format!("读取原值失败（{subkey}\\{name}）：{e}"))?;
            let key = RegKey::create(*root, subkey, view)
                .map_err(|e| format!("打开/创建键失败（{subkey}）：{e}"))?;
            key.set_value(name, data)
                .map_err(|e| format!("写入失败（{subkey}\\{name}）：{e}"))?;
            Ok(Some(ExtUndoStep::RegValue {
                root: root.name().to_string(),
                subkey: (*subkey).to_string(),
                name: (*name).to_string(),
                wow64_32: *wow64_32,
                existed: prev.is_some(),
                key_existed,
                data: prev.as_ref().map(SavedRegData::from),
            }))
        }
        ExtOp::DeleteValue {
            root,
            subkey,
            name,
            wow64_32,
        } => {
            let view = view_for(*wow64_32);
            let key_existed = wa_win::reg::key_exists(*root, subkey, view);
            let prev = wa_win::reg::try_read_value(*root, subkey, name, view)
                .map_err(|e| format!("读取原值失败（{subkey}\\{name}）：{e}"))?;
            wa_win::reg::delete_value(*root, subkey, name, view)
                .map_err(|e| format!("删除值失败（{subkey}\\{name}）：{e}"))?;
            Ok(Some(ExtUndoStep::RegValue {
                root: root.name().to_string(),
                subkey: (*subkey).to_string(),
                name: (*name).to_string(),
                wow64_32: *wow64_32,
                existed: prev.is_some(),
                key_existed,
                data: prev.as_ref().map(SavedRegData::from),
            }))
        }
        ExtOp::DeleteKeyTree { root, subkey } => {
            if !wa_win::reg::key_exists(*root, subkey, RegView::View64) {
                return Ok(None);
            }
            let fname = format!("deleted-{op_idx:02}.reg");
            let reg_path = backup_dir.join(&fname);
            wa_win::reg::export_key_file(*root, subkey, RegView::View64, &reg_path)
                .map_err(|e| format!("删除键前导出备份失败（{subkey}）：{e}"))?;
            wa_win::reg::delete_key_tree(*root, subkey, RegView::View64)
                .map_err(|e| format!("删除键树失败（{subkey}）：{e}"))?;
            Ok(Some(ExtUndoStep::ImportRegFile {
                root: root.name().to_string(),
                subkey: (*subkey).to_string(),
                rel_path: format!("{backup_rel}/{fname}"),
            }))
        }
        ExtOp::BitwiseOr {
            root,
            subkey,
            name,
            mask,
            wow64_32,
        } => {
            let view = view_for(*wow64_32);
            let prev = wa_win::reg::try_read_value(*root, subkey, name, view)
                .map_err(|e| format!("读取位标志失败（{subkey}\\{name}）：{e}"))?;
            let Some(RegData::Dword(cur)) = prev else {
                return Ok(None);
            };
            let next = cur | mask;
            let key = RegKey::create(*root, subkey, view)
                .map_err(|e| format!("写入位标志失败（{subkey}）：{e}"))?;
            key.set_value(name, &RegData::Dword(next))
                .map_err(|e| format!("写入位标志失败（{subkey}\\{name}）：{e}"))?;
            Ok(Some(ExtUndoStep::RegValue {
                root: root.name().to_string(),
                subkey: (*subkey).to_string(),
                name: (*name).to_string(),
                wow64_32: *wow64_32,
                existed: true,
                key_existed: true,
                data: Some(SavedRegData::Dword(cur)),
            }))
        }
        ExtOp::BitwiseAnd {
            root,
            subkey,
            name,
            mask,
            wow64_32,
        } => {
            let view = view_for(*wow64_32);
            let prev = wa_win::reg::try_read_value(*root, subkey, name, view)
                .map_err(|e| format!("读取位标志失败（{subkey}\\{name}）：{e}"))?;
            let Some(RegData::Dword(cur)) = prev else {
                return Ok(None);
            };
            let next = cur & mask;
            let key = RegKey::create(*root, subkey, view)
                .map_err(|e| format!("写入位标志失败（{subkey}）：{e}"))?;
            key.set_value(name, &RegData::Dword(next))
                .map_err(|e| format!("写入位标志失败（{subkey}\\{name}）：{e}"))?;
            Ok(Some(ExtUndoStep::RegValue {
                root: root.name().to_string(),
                subkey: (*subkey).to_string(),
                name: (*name).to_string(),
                wow64_32: *wow64_32,
                existed: true,
                key_existed: true,
                data: Some(SavedRegData::Dword(cur)),
            }))
        }
        ExtOp::RenameKey {
            root,
            old_subkey,
            new_leaf,
        } => {
            if !wa_win::reg::key_exists(*root, old_subkey, RegView::View64) {
                return Ok(None);
            }
            let orig_leaf = old_subkey
                .rsplit('\\')
                .next()
                .unwrap_or(old_subkey)
                .to_string();
            wa_win::reg::rename_key(*root, old_subkey, new_leaf, RegView::View64)
                .map_err(|e| format!("重命名键失败（{old_subkey} -> {new_leaf}）：{e}"))?;
            Ok(Some(ExtUndoStep::RenameKeyBack {
                root: root.name().to_string(),
                current_subkey: renamed_path(old_subkey, new_leaf),
                original_leaf: orig_leaf,
            }))
        }
        ExtOp::MoveValue {
            root,
            subkey,
            old_name,
            new_name,
        } => {
            if matches!(
                wa_win::reg::try_read_value(*root, subkey, old_name, RegView::View64),
                Ok(None)
            ) {
                return Ok(None);
            }
            wa_win::reg::move_value(*root, subkey, old_name, new_name, RegView::View64)
                .map_err(|e| format!("移动值失败（{subkey}\\{old_name} -> {new_name}）：{e}"))?;
            Ok(Some(ExtUndoStep::MoveValueBack {
                root: root.name().to_string(),
                subkey: (*subkey).to_string(),
                current_name: (*new_name).to_string(),
                original_name: (*old_name).to_string(),
            }))
        }
        ExtOp::BinaryBit {
            root,
            subkey,
            name,
            byte_index,
            bit_mask,
            set,
        } => {
            let prev = wa_win::reg::try_read_value(*root, subkey, name, RegView::View64)
                .map_err(|e| format!("读取二进制值失败（{subkey}\\{name}）：{e}"))?;
            let Some(RegData::Binary(orig_bytes)) = prev else {
                return Err(format!("目标二进制键 {subkey}\\{name} 不存在"));
            };
            if *byte_index >= orig_bytes.len() {
                return Err("目标二进制值长度不足".to_string());
            }
            let mut next = orig_bytes.clone();
            if *set {
                next[*byte_index] |= bit_mask;
            } else {
                next[*byte_index] &= !bit_mask;
            }
            let key = RegKey::create(*root, subkey, RegView::View64)
                .map_err(|e| format!("写入失败（{subkey}）：{e}"))?;
            key.set_value(name, &RegData::Binary(next))
                .map_err(|e| format!("写入失败（{subkey}\\{name}）：{e}"))?;
            Ok(Some(ExtUndoStep::RegValue {
                root: root.name().to_string(),
                subkey: (*subkey).to_string(),
                name: (*name).to_string(),
                wow64_32: false,
                existed: true,
                key_existed: true,
                data: Some(SavedRegData::Binary(orig_bytes)),
            }))
        }
        ExtOp::NetshWfpNetEvents(enable) => {
            let arg = if *enable {
                "NETEVENTS=ON"
            } else {
                "NETEVENTS=OFF"
            };
            let st = Command::new("netsh.exe")
                .args(["wfp", "set", "options", arg])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("执行 netsh wfp 失败：{e}"))?;
            if !st.success() {
                return Err(format!(
                    "netsh wfp set options {arg} 失败（退出码 {:?}）",
                    st.code()
                ));
            }
            Ok(Some(ExtUndoStep::NetshWfpNetEvents(!*enable)))
        }
    }
}

fn restore_step(step: &ExtUndoStep, data_dir: &Path) -> Result<(), String> {
    match step {
        ExtUndoStep::RegValue {
            root,
            subkey,
            name,
            wow64_32,
            existed,
            key_existed,
            data,
        } => {
            let root = parse_root(root)?;
            let view = view_for(*wow64_32);
            if *existed {
                if let Some(saved) = data {
                    let reg = saved.to_reg_data();
                    let key = RegKey::create(root, subkey, view).map_err(|e| e.to_string())?;
                    key.set_value(name, &reg).map_err(|e| e.to_string())?;
                    let actual = wa_win::reg::read_value(root, subkey, name, view);
                    if actual != Some(reg) {
                        return Err(format!("写回 {subkey}\\{name} 后回读校验不一致"));
                    }
                }
            } else {
                wa_win::reg::delete_value(root, subkey, name, view).map_err(|e| e.to_string())?;
                if wa_win::reg::read_value(root, subkey, name, view).is_some() {
                    return Err(format!("删除新增值 {subkey}\\{name} 后回读仍存在"));
                }
                if !*key_existed
                    || subkey
                        .to_lowercase()
                        .starts_with(r"software\classes\clsid\{")
                {
                    let is_empty = RegKey::open_read(root, subkey, view).ok().is_some_and(|k| {
                        k.enum_subkeys().map(|s| s.is_empty()).unwrap_or(false)
                            && k.enum_values().map(|v| v.is_empty()).unwrap_or(false)
                    });
                    if is_empty {
                        let _ = wa_win::reg::delete_key_tree(root, subkey, view);
                        if subkey
                            .to_lowercase()
                            .starts_with(r"software\classes\clsid\{")
                            && let Some((parent, _)) = subkey.rsplit_once('\\')
                            && parent
                                .to_lowercase()
                                .starts_with(r"software\classes\clsid\{")
                        {
                            let p_empty =
                                RegKey::open_read(root, parent, view).ok().is_some_and(|k| {
                                    k.enum_subkeys().map(|s| s.is_empty()).unwrap_or(false)
                                        && k.enum_values().map(|v| v.is_empty()).unwrap_or(false)
                                });
                            if p_empty {
                                let _ = wa_win::reg::delete_key_tree(root, parent, view);
                            }
                        }
                    }
                }
            }
            Ok(())
        }
        ExtUndoStep::ImportRegFile {
            root,
            subkey,
            rel_path,
        } => {
            let reg_file = data_dir.join(rel_path.replace('/', "\\"));
            if !reg_file.is_file() {
                return Err(format!(
                    "缺少删除键的 .reg 备份文件：{}",
                    reg_file.display()
                ));
            }
            let st = Command::new("reg.exe")
                .args(["import", &reg_file.to_string_lossy()])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("运行 reg.exe import 失败：{e}"))?;
            if !st.success() {
                return Err(format!("导入注册表备份失败（退出码 {:?}）", st.code()));
            }
            let r = parse_root(root)?;
            if !wa_win::reg::key_exists(r, subkey, RegView::View64) {
                return Err(format!("导入后未能回读注册表键 {root}\\{subkey}"));
            }
            Ok(())
        }
        ExtUndoStep::RenameKeyBack {
            root,
            current_subkey,
            original_leaf,
        } => {
            let root = parse_root(root)?;
            if wa_win::reg::key_exists(root, current_subkey, RegView::View64) {
                wa_win::reg::rename_key(root, current_subkey, original_leaf, RegView::View64)
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        ExtUndoStep::MoveValueBack {
            root,
            subkey,
            current_name,
            original_name,
        } => {
            let root = parse_root(root)?;
            if wa_win::reg::read_value(root, subkey, current_name, RegView::View64).is_some() {
                wa_win::reg::move_value(root, subkey, current_name, original_name, RegView::View64)
                    .map_err(|e| format!("还原键名 {current_name} -> {original_name} 失败：{e}"))?;
            }
            Ok(())
        }
        ExtUndoStep::NetshWfpNetEvents(enable) => {
            let arg = if *enable {
                "NETEVENTS=ON"
            } else {
                "NETEVENTS=OFF"
            };
            let st = Command::new("netsh.exe")
                .args(["wfp", "set", "options", arg])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("还原 WFP 网络事件失败：{e}"))?;
            if !st.success() {
                return Err(format!(
                    "netsh wfp set options {arg} 还原失败（退出码 {:?}）",
                    st.code()
                ));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod rollback_roundtrip_tests {
    use super::*;

    #[test]
    fn ext_write_and_delete_key_tree_truly_rollback() {
        let pid = std::process::id();
        let dir = std::env::temp_dir().join(format!(
            "wa-ext-rb-{pid}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let bdir = dir.join("tweak-backups").join("test");
        fs::create_dir_all(&bdir).unwrap();

        let base = format!(r"Software\WinAtelierTest\ext-rb-{pid}");
        let child = format!(r"{base}\Sub");
        let _ = wa_win::reg::delete_key_tree(RegRoot::CurrentUser, &base, RegView::View64);

        // 1. Write into a brand-new key -> rollback must delete both value AND newly created empty key.
        let op_write = ExtOp::Write {
            root: RegRoot::CurrentUser,
            subkey: Box::leak(child.clone().into_boxed_str()),
            name: "Flag",
            data: RegData::Dword(42),
            wow64_32: false,
        };
        let step = execute_op(&op_write, &bdir, "tweak-backups/test", 0)
            .unwrap()
            .expect("write must emit undo step");
        assert_eq!(
            wa_win::reg::read_u32(RegRoot::CurrentUser, &child, "Flag", RegView::View64),
            Some(42)
        );
        restore_step(&step, &dir).unwrap();
        assert!(!wa_win::reg::key_exists(
            RegRoot::CurrentUser,
            &child,
            RegView::View64
        ));

        // 2. DeleteKeyTree on an existing key -> rollback must import .reg and restore values.
        let k = RegKey::create(RegRoot::CurrentUser, &child, RegView::View64).unwrap();
        k.set_string("Keep", "Original").unwrap();
        drop(k);
        let op_del = ExtOp::DeleteKeyTree {
            root: RegRoot::CurrentUser,
            subkey: Box::leak(child.clone().into_boxed_str()),
        };
        let del_step = execute_op(&op_del, &bdir, "tweak-backups/test", 1)
            .unwrap()
            .expect("delete_key_tree must emit ImportRegFile undo step");
        assert!(!wa_win::reg::key_exists(
            RegRoot::CurrentUser,
            &child,
            RegView::View64
        ));
        restore_step(&del_step, &dir).unwrap();
        assert_eq!(
            wa_win::reg::read_string(RegRoot::CurrentUser, &child, "Keep", RegView::View64)
                .as_deref(),
            Some("Original")
        );

        let _ = wa_win::reg::delete_key_tree(RegRoot::CurrentUser, &base, RegView::View64);
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn extended_catalog_ids_are_unique_and_non_empty() {
        let rules = extended_catalog();
        assert!(
            rules.len() >= 60,
            "expected >=60 extended rules, got {}",
            rules.len()
        );
        let mut ids = HashSet::new();
        for r in &rules {
            assert!(ids.insert(r.id), "duplicate rule id: {}", r.id);
            assert!(r.options.len() >= 2, "rule {} must have >=2 options", r.id);
            assert!(
                r.default_option < r.options.len(),
                "rule {} default out of range",
                r.id
            );
        }
    }
}
