//! Curated, clean-room catalogue of reusable Windows tweaks.
//!
//! This is deliberately *not* a port of the reference utility. Each entry is
//! described as a desired state with reversible registry actions; no code,
//! strings, assets or third-party scripts from the reference are bundled.

use serde::{Deserialize, Serialize};
use wa_win::reg::{RegData, RegRoot};

const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer";
const SEARCH: &str = r"Software\Microsoft\Windows\CurrentVersion\Search";
const SEARCH_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\Windows Search";
const UPDATE_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";
const UPDATE_UX: &str = r"SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
const SYSTEM_POLICY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
const SHELL_ICONS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons";
const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const TERMINAL_SERVER: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakId {
    SearchHighlights,
    Widgets,
    DriverUpdatesBlock,
    CeipOff,
    LongUpdatePause,
    DisableSystemRestore,
    EnableFastStartup,
    ShowFileExtensions,
    ShowFullPathTitle,
    ShowHiddenFiles,
    HideProtectedOsFiles,
    AlwaysShowIcons,
    ShowEmptyDrives,
    ShowRecentFiles,
    ShowFrequentFolders,
    ShowCloudFiles,
    LaunchThisPc,
    ShowTaskViewButton,
    ShowChatButton,
    SecondsInTrayClock,
    HideCopilotButton,
    DisableOneDriveSync,
    RemoveShortcutArrow,
    RemoveShieldOverlay,
    RemoveShortcutSuffix,
    ClassicContextMenu,
    CenterTaskbarIcons,
    DisableCloudSearch,
    DisableBingSearch,
    DisableSearchHistory,
    DisableAdvertisingId,
    OptOutLanguageList,
    DisableAppLaunchTracking,
    DisableSettingsSuggestions,
    DisableDeliveryOptimization,
    BlockFeatureUpdates,
    DisableMrt,
    DisableInkingDictionary,
    KeepCpuMitigations,
    MemoryIntegrity,
    SmartAppControl,
    UacProtection,
    DisableRemoteAssistance,
    DenyRdp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    System,
    Explorer,
    Privacy,
    Security,
}

impl Category {
    pub const ALL: [Self; 4] = [Self::System, Self::Explorer, Self::Privacy, Self::Security];
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::System => "系统与更新",
            Self::Explorer => "资源管理器与任务栏",
            Self::Privacy => "隐私与搜索",
            Self::Security => "安全与远程",
        }
    }
    pub fn label_en(self) -> &'static str {
        match self {
            Self::System => "System & Update",
            Self::Explorer => "Explorer & Taskbar",
            Self::Privacy => "Privacy & Search",
            Self::Security => "Security & Remote",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskLevel {
    Safe,
    Advanced,
    High,
}

impl RiskLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Safe => "安全",
            Self::Advanced => "进阶",
            Self::High => "高危",
        }
    }
    pub fn label_en(self) -> &'static str {
        match self {
            Self::Safe => "Safe",
            Self::Advanced => "Advanced",
            Self::High => "High risk",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartNeed {
    None,
    Explorer,
    Reboot,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakChoice {
    /// The left option shown in the paired segmented control.
    #[default]
    First,
    /// The right option shown in the paired segmented control.
    Second,
}

impl TweakChoice {
    pub const ALL: [Self; 2] = [Self::First, Self::Second];

    pub fn index(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::First),
            1 => Some(Self::Second),
            _ => None,
        }
    }
}

/// A live reading. `choice = None` means the registry contains a concrete
/// third state that neither option describes; `detail_zh/en` then explains
/// that state instead of pretending a boolean switch knows about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TweakReading {
    pub choice: Option<TweakChoice>,
    pub detail_zh: String,
    pub detail_en: String,
}

impl TweakReading {
    fn matched(choice: TweakChoice) -> Self {
        Self {
            choice: Some(choice),
            detail_zh: String::new(),
            detail_en: String::new(),
        }
    }

    fn custom(detail_zh: impl Into<String>, detail_en: impl Into<String>) -> Self {
        Self {
            choice: None,
            detail_zh: detail_zh.into(),
            detail_en: detail_en.into(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TweakMeta {
    pub id: TweakId,
    pub category: Category,
    pub risk: RiskLevel,
    pub restart: RestartNeed,
    /// Neutral feature nouns only. No action/state verbs in titles.
    pub title_zh: &'static str,
    pub title_en: &'static str,
    /// Two explicit, mutually exclusive labels. Their order is the same as
    /// [`TweakChoice::First`] and [`TweakChoice::Second`].
    pub option_zh: [&'static str; 2],
    pub option_en: [&'static str; 2],
    /// Plain-language explanation of both states and their impact.
    pub description_zh: &'static str,
    pub description_en: &'static str,
    /// The option that weakens protection or safety; the standard segmented
    /// component paints it as the danger tone when selected.
    pub danger: Option<TweakChoice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegOp {
    pub root: RegRoot,
    pub subkey: &'static str,
    pub name: &'static str,
    /// `None` means delete the value (a missing key/value is already satisfied).
    pub desired: Option<RegData>,
}

fn dw(root: RegRoot, subkey: &'static str, name: &'static str, value: u32) -> RegOp {
    RegOp {
        root,
        subkey,
        name,
        desired: Some(RegData::Dword(value)),
    }
}
fn st(root: RegRoot, subkey: &'static str, name: &'static str, value: &str) -> RegOp {
    RegOp {
        root,
        subkey,
        name,
        desired: Some(RegData::String(value.to_string())),
    }
}
fn ex(root: RegRoot, subkey: &'static str, name: &'static str, value: &str) -> RegOp {
    RegOp {
        root,
        subkey,
        name,
        desired: Some(RegData::ExpandString(value.to_string())),
    }
}
fn dl(root: RegRoot, subkey: &'static str, name: &'static str) -> RegOp {
    RegOp {
        root,
        subkey,
        name,
        desired: None,
    }
}
fn choose_dw(
    enabled: bool,
    root: RegRoot,
    subkey: &'static str,
    name: &'static str,
    on: u32,
    off: u32,
) -> Result<Vec<RegOp>, String> {
    Ok(vec![dw(root, subkey, name, if enabled { on } else { off })])
}

const SEARCH_HIGHLIGHTS: TweakMeta = TweakMeta {
    id: TweakId::SearchHighlights,
    category: Category::System,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "显示搜索热点",
    title_en: "Show Search highlights",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：搜索面板展示节日与新闻热点图文；隐藏：不展示这些图文。只影响搜索首页内容，不影响本地文件搜索。",
    description_en: "Show: Search displays seasonal and news highlights; Hide: those illustrations are omitted. Only the Search home content changes; local file search is unaffected.",
    danger: None,
};
const WIDGETS: TweakMeta = TweakMeta {
    id: TweakId::Widgets,
    category: Category::System,
    risk: RiskLevel::Safe,
    restart: RestartNeed::Explorer,
    title_zh: "任务栏小组件",
    title_en: "Taskbar widgets",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：任务栏保留小组件入口；隐藏：收起该入口。只改显示偏好，不卸载小组件应用或 WebView2。",
    description_en: "Show: keep the widgets entry on the taskbar; Hide: collapse that entry. This is a display preference only; widgets apps and WebView2 are not uninstalled.",
    danger: None,
};
const DRIVER_UPDATES: TweakMeta = TweakMeta {
    id: TweakId::DriverUpdatesBlock,
    category: Category::System,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "Windows 更新自动更新硬件驱动",
    title_en: "Windows Update hardware drivers",
    option_zh: ["允许", "禁止"],
    option_en: ["Allow", "Block"],
    description_zh: "允许：Windows 更新可随质量更新安装硬件驱动；禁止：质量更新不再附带驱动。安全更新仍可安装，新硬件需手动装驱动。",
    description_en: "Allow: Windows Update may deliver hardware drivers with quality updates; Block: quality updates exclude drivers. Security updates remain available, but new hardware may need a manual driver install.",
    danger: None,
};
const CEIP: TweakMeta = TweakMeta {
    id: TweakId::CeipOff,
    category: Category::System,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "微软客户体验改善计划（CEIP）",
    title_en: "Customer Experience Improvement Program",
    option_zh: ["开启", "关闭"],
    option_en: ["On", "Off"],
    description_zh: "开启：允许参与客户体验改善计划并发送使用数据；关闭：停止该计划的数据发送。不等于关闭所有 Windows 诊断数据。",
    description_en: "On: participate in CEIP and send usage data; Off: stop sending data for this program. This does not turn off every Windows diagnostic channel.",
    danger: None,
};
const LONG_PAUSE: TweakMeta = TweakMeta {
    id: TweakId::LongUpdatePause,
    category: Category::System,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "Windows 更新（暂停至 2042）",
    title_en: "Windows Update pause (until 2042)",
    option_zh: ["正常更新", "暂停至2042年"],
    option_en: ["Normal updates", "Pause until 2042"],
    description_zh: "正常更新：清除本工具设置的暂停日期，恢复接收更新；暂停至2042年：写入长期暂停日期。安全更新也会暂停，微软也可能改变暂停策略。",
    description_en: "Normal updates: remove the pause dates written by this tool and resume updates; Pause until 2042: write a long pause window. Security updates pause too, and Microsoft may change how this works.",
    danger: Some(TweakChoice::Second),
};
const SYSTEM_RESTORE: TweakMeta = TweakMeta {
    id: TweakId::DisableSystemRestore,
    category: Category::System,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "系统还原",
    title_en: "System Restore",
    option_zh: ["开启", "关闭"],
    option_en: ["On", "Off"],
    description_zh: "开启：允许系统保护与还原点；关闭：停用系统还原策略。已有还原点不会由此项删除，但关闭后无法再靠系统还原恢复，不能替代备份。",
    description_en: "On: allow System Protection and restore points; Off: turn off the System Restore policy. Existing restore points are not deleted here, but new recovery points cannot be relied on; this is not a backup substitute.",
    danger: Some(TweakChoice::Second),
};
const FAST_STARTUP: TweakMeta = TweakMeta {
    id: TweakId::EnableFastStartup,
    category: Category::System,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "快速启动",
    title_en: "Fast Startup",
    option_zh: ["开启", "关闭"],
    option_en: ["On", "Off"],
    description_zh: "开启：关机时保存内核会话以加快下次开机；关闭：采用完整关机。仅在休眠可用时生效，双系统或外设兼容异常时可关闭。",
    description_en: "On: cache kernel state at shutdown for a faster next boot; Off: use a full shutdown. Effective only when hibernation is available; turn it off if dual-booting or peripherals misbehave.",
    danger: None,
};
const FILE_EXT: TweakMeta = TweakMeta {
    id: TweakId::ShowFileExtensions,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "显示所有文件的文件扩展名",
    title_en: "Show file name extensions",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：文件名后始终带 .exe、.txt 等扩展名；隐藏：使用系统默认的扩展名显示方式。显示后更容易识别真实文件类型和危险后缀。",
    description_en: "Show: file names always include extensions such as .exe and .txt; Hide: use the default extension display. Showing them makes real file types and risky suffixes easier to spot.",
    danger: None,
};
const FULL_PATH: TweakMeta = TweakMeta {
    id: TweakId::ShowFullPathTitle,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "在标题栏中显示完整路径",
    title_en: "Show full path in title bar",
    option_zh: ["完整路径", "仅文件夹名"],
    option_en: ["Full path", "Folder name only"],
    description_zh: "完整路径：资源管理器标题栏显示所在目录的全路径；仅文件夹名：只显示当前文件夹名称。只影响标题栏文字。",
    description_en: "Full path: the Explorer title bar shows the complete folder path; Folder name only: show just the current folder name. Only the title text changes.",
    danger: None,
};
const HIDDEN_FILES: TweakMeta = TweakMeta {
    id: TweakId::ShowHiddenFiles,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "显示隐藏的文件、文件夹和驱动器",
    title_en: "Show hidden files, folders, and drives",
    option_zh: ["显示隐藏项", "不显示"],
    option_en: ["Show hidden", "Do not show"],
    description_zh: "显示隐藏项：列出带“隐藏”属性的文件和文件夹；不显示：采用系统默认，不列出隐藏项目。受保护的系统文件由单独一项控制。",
    description_en: "Show hidden: list files and folders with the hidden attribute; Do not show: keep the default and omit hidden items. Protected system files are controlled by a separate entry.",
    danger: None,
};
const PROTECTED_FILES: TweakMeta = TweakMeta {
    id: TweakId::HideProtectedOsFiles,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "隐藏受保护的操作系统文件（推荐）",
    title_en: "Hide protected operating system files",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：资源管理器会列出系统关键文件；隐藏：不列出这些文件。建议隐藏以避免误删；显示不等于获得删除权限。",
    description_en: "Show: Explorer lists critical system files; Hide: those files stay out of view. Hiding is recommended to prevent accidental deletion; showing them does not grant delete permission.",
    danger: Some(TweakChoice::First),
};
const ICONS_ONLY: TweakMeta = TweakMeta {
    id: TweakId::AlwaysShowIcons,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "始终显示图标，从不显示缩略图",
    title_en: "Always show icons, never thumbnails",
    option_zh: ["仅图标", "缩略图"],
    option_en: ["Icons only", "Thumbnails"],
    description_zh: "仅图标：图片和视频只显示文件类型图标，不生成预览；缩略图：显示内容预览。仅图标更省资源，缩略图更直观。",
    description_en: "Icons only: images and videos show a file-type icon with no preview generation; Thumbnails: show content previews. Icons save resources; thumbnails are more visual.",
    danger: None,
};
const EMPTY_DRIVES: TweakMeta = TweakMeta {
    id: TweakId::ShowEmptyDrives,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "显示空的驱动器",
    title_en: "Show empty drives",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：列出没有插入介质的读卡器、光驱等空驱动器；隐藏：不列出。只影响资源管理器是否展示这些驱动器。",
    description_en: "Show: list empty drives such as card readers and optical drives without media; Hide: omit them. Only whether Explorer lists these drives changes.",
    danger: None,
};
const RECENT_FILES: TweakMeta = TweakMeta {
    id: TweakId::ShowRecentFiles,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "快速访问：最近使用的文件",
    title_en: "Recent files in Quick Access",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：快速访问列出最近打开的文件；隐藏：不列出。隐藏可减少他人看到最近文件的机会，但不会清除已有历史记录。",
    description_en: "Show: Quick Access lists recently opened files; Hide: omit that list. Hiding reduces exposure to other people but does not erase existing history.",
    danger: None,
};
const FREQUENT_FOLDERS: TweakMeta = TweakMeta {
    id: TweakId::ShowFrequentFolders,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "快速访问：常用文件夹",
    title_en: "Frequent folders in Quick Access",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：快速访问列出常用文件夹；隐藏：不列出。只影响资源管理器主页的快捷列表。",
    description_en: "Show: Quick Access lists frequently used folders; Hide: omit them. Only the shortcut list on Explorer Home changes.",
    danger: None,
};
const CLOUD_FILES: TweakMeta = TweakMeta {
    id: TweakId::ShowCloudFiles,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "快速访问：云端文件",
    title_en: "Cloud files in Quick Access",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：快速访问展示 Office.com 等云端推荐文件；隐藏：不展示这些云端条目。不会卸载或删除 OneDrive 里的文件。",
    description_en: "Show: Quick Access displays cloud-backed Office.com recommendations; Hide: omit those entries. OneDrive files are neither uninstalled nor deleted.",
    danger: None,
};
const LAUNCH_THIS_PC: TweakMeta = TweakMeta {
    id: TweakId::LaunchThisPc,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::Explorer,
    title_zh: "资源管理器启动位置",
    title_en: "Explorer startup location",
    option_zh: ["此电脑", "主文件夹"],
    option_en: ["This PC", "Home"],
    description_zh: "此电脑：打开资源管理器先到“此电脑”；主文件夹：恢复系统默认的主文件夹入口。只改变首次打开时的位置，需重启资源管理器。",
    description_en: "This PC: open Explorer at This PC first; Home: restore the default Home entry. Only the initial location changes; restart Explorer.",
    danger: None,
};
const TASK_VIEW: TweakMeta = TweakMeta {
    id: TweakId::ShowTaskViewButton,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "任务栏任务视图按钮",
    title_en: "Task View taskbar button",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：任务栏保留任务视图按钮，可进入虚拟桌面；隐藏：收起该按钮。快捷键仍然可用。",
    description_en: "Show: keep the Task View button for virtual desktops on the taskbar; Hide: collapse it. Keyboard shortcuts still work.",
    danger: None,
};
const CHAT_BUTTON: TweakMeta = TweakMeta {
    id: TweakId::ShowChatButton,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "任务栏聊天按钮",
    title_en: "Chat taskbar button",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：任务栏显示聊天（Teams）入口；隐藏：收起该入口。不卸载 Teams，是否可用还取决于系统版本。",
    description_en: "Show: keep the Chat (Teams) entry on the taskbar; Hide: collapse it. Teams is not uninstalled; availability also depends on the Windows version.",
    danger: None,
};
const SECONDS_CLOCK: TweakMeta = TweakMeta {
    id: TweakId::SecondsInTrayClock,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "任务栏时钟秒数",
    title_en: "Taskbar clock seconds",
    option_zh: ["显示秒数", "仅时分"],
    option_en: ["With seconds", "Hours & minutes"],
    description_zh: "显示秒数：任务栏时钟显示时:分:秒；仅时分：只显示时:分。显示秒数会让任务栏文字刷新更频繁。",
    description_en: "With seconds: the taskbar clock shows hh:mm:ss; Hours & minutes: show hh:mm only. Showing seconds makes the clock text refresh more often.",
    danger: None,
};
const COPILOT: TweakMeta = TweakMeta {
    id: TweakId::HideCopilotButton,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::Explorer,
    title_zh: "任务栏 Copilot 按钮",
    title_en: "Taskbar Copilot button",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：清除隐藏覆盖值，由系统与策略决定是否显示；隐藏：写入隐藏设置。是否出现仍受系统版本和区域策略影响，需重启资源管理器。",
    description_en: "Show: remove the hide override and let Windows policy decide; Hide: write the hide setting. Availability still depends on Windows version and regional policy; restart Explorer.",
    danger: None,
};
const ONEDRIVE: TweakMeta = TweakMeta {
    id: TweakId::DisableOneDriveSync,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "禁止使用 OneDrive",
    title_en: "Disable OneDrive file sync",
    option_zh: ["允许", "禁止"],
    option_en: ["Allow", "Disable"],
    description_zh: "允许：OneDrive 文件同步可正常运行；禁止：禁用 OneDrive 文件同步策略。不会卸载 OneDrive，也不会删除本地或云端已有文件。",
    description_en: "Allow: OneDrive file sync works normally; Disable: disable the OneDrive file-sync policy. OneDrive is not uninstalled and existing local or cloud files are not deleted.",
    danger: None,
};
const SHORTCUT_ARROW: TweakMeta = TweakMeta {
    id: TweakId::RemoveShortcutArrow,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::Explorer,
    title_zh: "去除快捷方式小箭头",
    title_en: "Remove shortcut overlay arrow",
    option_zh: ["保留箭头", "去除箭头"],
    option_en: ["Keep arrow", "Remove arrow"],
    description_zh: "保留箭头：快捷方式显示系统默认的小箭头；去除箭头：改用透明图标隐藏箭头。只改外观，需重启资源管理器。",
    description_en: "Keep arrow: shortcuts show the default small arrow; Remove arrow: use a transparent icon to hide it. Appearance only; restart Explorer.",
    danger: None,
};
const SHIELD_OVERLAY: TweakMeta = TweakMeta {
    id: TweakId::RemoveShieldOverlay,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::Explorer,
    title_zh: "去除程序图标小盾牌",
    title_en: "Remove UAC shield overlay",
    option_zh: ["保留盾牌", "去除盾牌"],
    option_en: ["Keep shield", "Remove shield"],
    description_zh: "保留盾牌：程序和快捷方式保留系统盾牌标记；去除盾牌：隐藏该标记。仅改外观，不会降低 UAC 或程序实际权限，需重启资源管理器。",
    description_en: "Keep shield: programs and shortcuts keep the system shield marker; Remove shield: hide that marker. Cosmetic only; UAC and actual privileges are unchanged. Restart Explorer.",
    danger: None,
};
const SHORTCUT_SUFFIX: TweakMeta = TweakMeta {
    id: TweakId::RemoveShortcutSuffix,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::Explorer,
    title_zh: "创建快捷方式时不加「快捷方式」文字",
    title_en: "Prevent adding Shortcut suffix",
    option_zh: ["保留后缀", "不加后缀"],
    option_en: ["Keep suffix", "Omit suffix"],
    description_zh: "保留后缀：新建快捷方式保留“ - 快捷方式”字样；不加后缀：之后新建的快捷方式不再添加该后缀。只影响新快捷方式，需重启资源管理器。",
    description_en: "Keep suffix: new shortcuts keep the “ - Shortcut” wording; Omit suffix: shortcuts created afterwards no longer add it. Only new shortcuts change; restart Explorer.",
    danger: None,
};
const CLASSIC_MENU: TweakMeta = TweakMeta {
    id: TweakId::ClassicContextMenu,
    category: Category::Explorer,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::Explorer,
    title_zh: "禁用 Win11 新右键菜单（右键菜单风格）",
    title_en: "Classic Windows 10 context menu",
    option_zh: ["Win11 现代", "Win10 经典"],
    option_en: ["Win11 modern", "Win10 classic"],
    description_zh: "Win11 现代：使用 Windows 11 默认的精简右键菜单；Win10 经典：恢复经典完整右键菜单。仅对当前用户生效，需重启资源管理器。",
    description_en: "Win11 modern: keep the compact Windows 11 context menu; Win10 classic: restore the full classic menu. Per-user only; restart Explorer.",
    danger: None,
};
const CENTER_TASKBAR: TweakMeta = TweakMeta {
    id: TweakId::CenterTaskbarIcons,
    category: Category::Explorer,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "任务栏图标对齐",
    title_en: "Taskbar icon alignment",
    option_zh: ["居中", "靠左"],
    option_en: ["Center", "Left"],
    description_zh: "居中：任务栏图标从中间排列；靠左：从左侧排列。只改变对齐方式，不影响已固定的图标。",
    description_en: "Center: arrange taskbar icons from the middle; Left: arrange them from the left. Only alignment changes; pinned icons are unaffected.",
    danger: None,
};
const CLOUD_SEARCH: TweakMeta = TweakMeta {
    id: TweakId::DisableCloudSearch,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "搜索中的云内容",
    title_en: "Cloud content in Search",
    option_zh: ["允许", "阻止"],
    option_en: ["Allow", "Block"],
    description_zh: "允许：搜索可显示云端内容建议；阻止：搜索不返回云端内容。不删除 OneDrive 文件，也不阻断浏览器搜索。",
    description_en: "Allow: Search may show cloud content suggestions; Block: Search omits cloud content. OneDrive files and browser search are unaffected.",
    danger: None,
};
const BING_SEARCH: TweakMeta = TweakMeta {
    id: TweakId::DisableBingSearch,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "搜索框必应 Web 结果",
    title_en: "Bing web results in Search",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：搜索框展示必应网页结果；隐藏：不展示网页结果。只影响搜索界面，不等于在网络层阻断所有搜索流量。",
    description_en: "Show: the Search box displays Bing web results; Hide: omit web results. This changes the Search UI only; it is not a network-layer block.",
    danger: None,
};
const SEARCH_HISTORY: TweakMeta = TweakMeta {
    id: TweakId::DisableSearchHistory,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "本机搜索历史记录",
    title_en: "Local search history",
    option_zh: ["记录", "停止记录"],
    option_en: ["Record", "Stop recording"],
    description_zh: "记录：本机保存搜索历史；停止记录：不再新增本机搜索历史。不会清理已经保存的旧记录。",
    description_en: "Record: save search history on this PC; Stop recording: no new local search history is saved. Existing history is not cleared.",
    danger: None,
};
const ADVERTISING_ID: TweakMeta = TweakMeta {
    id: TweakId::DisableAdvertisingId,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "个性化广告 ID",
    title_en: "Personalized advertising ID",
    option_zh: ["开启", "关闭"],
    option_en: ["On", "Off"],
    description_zh: "开启：应用可使用广告 ID 展示个性化广告；关闭：不允许应用使用该 ID。不会删除已收集的广告数据，也不影响应用正常运行。",
    description_en: "On: apps may use the advertising ID for personalized ads; Off: apps may not use it. Collected ad data is not deleted, and apps keep working.",
    danger: None,
};
const LANGUAGE_LIST: TweakMeta = TweakMeta {
    id: TweakId::OptOutLanguageList,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "网站对语言列表的访问",
    title_en: "Website access to language list",
    option_zh: ["允许", "阻止"],
    option_en: ["Allow", "Block"],
    description_zh: "允许：网站可读取系统语言列表来调整内容；阻止：阻止网页读取该列表。可能让部分本地化网站显示的语言不符合偏好。",
    description_en: "Allow: websites may read the system language list to tailor content; Block: webpages cannot read it. Some localized sites may pick a language you do not prefer.",
    danger: None,
};
const APP_TRACKING: TweakMeta = TweakMeta {
    id: TweakId::DisableAppLaunchTracking,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "应用启动跟踪",
    title_en: "App launch tracking",
    option_zh: ["开启", "关闭"],
    option_en: ["On", "Off"],
    description_zh: "开启：Windows 记录应用启动以改进开始菜单和搜索；关闭：停止记录。不会清理已有使用记录。",
    description_en: "On: Windows records app launches to improve Start and Search; Off: stop recording. Existing usage history is not cleared.",
    danger: None,
};
const SETTINGS_SUGGESTIONS: TweakMeta = TweakMeta {
    id: TweakId::DisableSettingsSuggestions,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "设置应用中的推荐内容",
    title_en: "Suggested content in Settings",
    option_zh: ["显示", "隐藏"],
    option_en: ["Show", "Hide"],
    description_zh: "显示：设置应用可展示推荐内容；隐藏：关闭这些推荐条目。只控制设置应用内的推荐，不影响其他通知。",
    description_en: "Show: the Settings app may display suggested content; Hide: turn those entries off. Only suggestions inside Settings are affected, not other notifications.",
    danger: None,
};
const DELIVERY_OPTIMIZATION: TweakMeta = TweakMeta {
    id: TweakId::DisableDeliveryOptimization,
    category: Category::Privacy,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "禁止 Windows 更新传递优化",
    title_en: "Disable Delivery Optimization P2P",
    option_zh: ["禁止（仅 HTTP）", "允许局域网"],
    option_en: ["Disable (HTTP)", "Allow LAN"],
    description_zh: "禁止（仅 HTTP）：传递优化只用 HTTP 下载，不走局域网对等传输；允许局域网：允许在本地网络共享更新片段。需要管理员权限。",
    description_en: "Disable (HTTP): download updates over HTTP without LAN peer transfers; Allow LAN: allow sharing update pieces on the local network. Administrator rights required.",
    danger: None,
};
const FEATURE_UPDATES: TweakMeta = TweakMeta {
    id: TweakId::BlockFeatureUpdates,
    category: Category::Privacy,
    risk: RiskLevel::High,
    restart: RestartNeed::None,
    title_zh: "禁止 Win 大版本更新（锁定当前版本）",
    title_en: "Block Windows feature updates",
    option_zh: ["跟随系统", "禁止大版本更新"],
    option_en: ["Follow system", "Pin this version"],
    description_zh: "跟随系统：清除版本固定，由 Windows 决定功能更新；禁止大版本更新：锁定当前 DisplayVersion（如 24H2），仅接收质量与安全更新。",
    description_en: "Follow system: clear the version pin and let Windows choose feature updates; Pin this version: keep feature updates on the current release.",
    danger: Some(TweakChoice::Second),
};
const MRT: TweakMeta = TweakMeta {
    id: TweakId::DisableMrt,
    category: Category::Privacy,
    risk: RiskLevel::Safe,
    restart: RestartNeed::None,
    title_zh: "Windows 更新不包括恶意软件删除工具",
    title_en: "Exclude MSRT from Windows Update",
    option_zh: ["包含", "不包括"],
    option_en: ["Include", "Exclude"],
    description_zh: "包含：Windows 更新继续提供恶意软件删除工具（MSRT）；不包括：更新不再推送该工具。不会关闭 Defender 实时防护或安全更新。",
    description_en: "Include: Windows Update continues to offer MSRT; Exclude: stop offering it. Defender real-time protection and security updates are unaffected.",
    danger: None,
};
const INKING_DICTIONARY: TweakMeta = TweakMeta {
    id: TweakId::DisableInkingDictionary,
    category: Category::Privacy,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "自定义墨迹书写和键入词典",
    title_en: "Inking and typing dictionary",
    option_zh: ["开启", "关闭"],
    option_en: ["On", "Off"],
    description_zh: "开启：允许个性化词典学习你的书写和键入用词；关闭：不允许它收集。不会清除已经收集的词典数据。",
    description_en: "On: let the personalization dictionary learn your handwriting and typing; Off: stop collection. Already collected dictionary data is not erased.",
    danger: None,
};
const CPU_MITIGATIONS: TweakMeta = TweakMeta {
    id: TweakId::KeepCpuMitigations,
    category: Category::Security,
    risk: RiskLevel::High,
    restart: RestartNeed::Reboot,
    title_zh: "Meltdown 与 Spectre 保护",
    title_en: "Meltdown & Spectre mitigations",
    option_zh: ["保留保护", "关闭保护"],
    option_en: ["Keep", "Disable"],
    description_zh: "保留保护：清除降级覆盖值，保留 Spectre/Meltdown 等 CPU 漏洞缓解；关闭保护：写入关闭缓解的覆盖值。会降低安全防护，重启生效。",
    description_en: "Keep: clear downgrade overrides and retain CPU mitigations; Disable: write the overrides that turn mitigations off. Reboot required.",
    danger: Some(TweakChoice::Second),
};
const MEMORY_INTEGRITY: TweakMeta = TweakMeta {
    id: TweakId::MemoryIntegrity,
    category: Category::Security,
    risk: RiskLevel::High,
    restart: RestartNeed::Reboot,
    title_zh: "内存完整性（HVCI）",
    title_en: "Memory Integrity (HVCI)",
    option_zh: ["系统决定", "关闭"],
    option_en: ["System managed", "Off"],
    description_zh: "系统决定：不写禁用覆盖值，由 Windows 和驱动兼容性决定是否启用，并不代表已经强制开启；关闭：写入禁用值。会降低内核代码完整性防护，需重启。",
    description_en: "System managed: leave no disable override, so Windows and driver compatibility decide; this does not force protection on. Off: write the disable value. Kernel code-integrity protection is reduced; reboot required.",
    danger: Some(TweakChoice::Second),
};
const SMART_APP_CONTROL: TweakMeta = TweakMeta {
    id: TweakId::SmartAppControl,
    category: Category::Security,
    risk: RiskLevel::High,
    restart: RestartNeed::Reboot,
    title_zh: "智能应用控制（WDAC 状态值）",
    title_en: "Smart App Control (WDAC value)",
    option_zh: ["系统决定", "关闭"],
    option_en: ["System managed", "Off"],
    description_zh: "系统决定：清除应用控制状态覆盖值，由 Windows 决定；关闭：写入策略值 0 停用智能应用控制。只改这个状态值，不等于卸载 WDAC，需重启。",
    description_en: "System managed: remove the policy-state override and let Windows decide; Off: write policy value 0 to turn Smart App Control off. This changes only that state value, not a WDAC uninstall; reboot required.",
    danger: Some(TweakChoice::Second),
};
const UAC: TweakMeta = TweakMeta {
    id: TweakId::UacProtection,
    category: Category::Security,
    risk: RiskLevel::High,
    restart: RestartNeed::Reboot,
    title_zh: "UAC 管理员提示与安全桌面",
    title_en: "UAC admin prompts and secure desktop",
    option_zh: ["标准保护", "降低提示"],
    option_en: ["Standard", "Fewer prompts"],
    description_zh: "标准保护：恢复标准 UAC 管理员审批、安全桌面和安装检测设置；降低提示：减少管理员审批与安全桌面。会明显降低恶意程序提权时的提示保护，不写关闭 UAC 总开关，可能需重启或注销。",
    description_en: "Standard: restore standard UAC admin approval, secure desktop and installer detection; Fewer prompts: weaken admin approval and secure desktop. This clearly reduces warning protection against privilege escalation; it does not disable the master UAC switch. Reboot or sign-out may be required.",
    danger: Some(TweakChoice::Second),
};
const REMOTE_ASSISTANCE: TweakMeta = TweakMeta {
    id: TweakId::DisableRemoteAssistance,
    category: Category::Security,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::None,
    title_zh: "远程协助",
    title_en: "Remote Assistance",
    option_zh: ["允许", "阻止"],
    option_en: ["Allow", "Block"],
    description_zh: "允许：他人可在你接受邀请后提供远程协助；阻止：拒绝远程协助邀请。不关闭远程桌面，也不改防火墙。",
    description_en: "Allow: another person may help remotely after you accept an invitation; Block: refuse Remote Assistance invitations. Remote Desktop and firewall rules are unchanged.",
    danger: None,
};
const REMOTE_DESKTOP: TweakMeta = TweakMeta {
    id: TweakId::DenyRdp,
    category: Category::Security,
    risk: RiskLevel::Advanced,
    restart: RestartNeed::Reboot,
    title_zh: "远程桌面连接",
    title_en: "Remote Desktop connections",
    option_zh: ["允许", "拒绝"],
    option_en: ["Allow", "Deny"],
    description_zh: "允许：本机接受远程桌面连接；拒绝：拒绝新的远程桌面连接。只改连接开关，不自动开放防火墙，也不会中断已有会话；需重启。",
    description_en: "Allow: this PC accepts Remote Desktop connections; Deny: refuse new Remote Desktop connections. Only the connection switch changes; firewall rules are not added and existing sessions are not ended. Reboot required.",
    danger: None,
};

impl TweakId {
    pub const ALL: [TweakId; 44] = [
        Self::SearchHighlights,
        Self::Widgets,
        Self::DriverUpdatesBlock,
        Self::CeipOff,
        Self::LongUpdatePause,
        Self::DisableSystemRestore,
        Self::EnableFastStartup,
        Self::ShowFileExtensions,
        Self::ShowFullPathTitle,
        Self::ShowHiddenFiles,
        Self::HideProtectedOsFiles,
        Self::AlwaysShowIcons,
        Self::ShowEmptyDrives,
        Self::ShowRecentFiles,
        Self::ShowFrequentFolders,
        Self::ShowCloudFiles,
        Self::LaunchThisPc,
        Self::ShowTaskViewButton,
        Self::ShowChatButton,
        Self::SecondsInTrayClock,
        Self::HideCopilotButton,
        Self::DisableOneDriveSync,
        Self::RemoveShortcutArrow,
        Self::RemoveShieldOverlay,
        Self::RemoveShortcutSuffix,
        Self::ClassicContextMenu,
        Self::CenterTaskbarIcons,
        Self::DisableCloudSearch,
        Self::DisableBingSearch,
        Self::DisableSearchHistory,
        Self::DisableAdvertisingId,
        Self::OptOutLanguageList,
        Self::DisableAppLaunchTracking,
        Self::DisableSettingsSuggestions,
        Self::DisableDeliveryOptimization,
        Self::BlockFeatureUpdates,
        Self::DisableMrt,
        Self::DisableInkingDictionary,
        Self::KeepCpuMitigations,
        Self::MemoryIntegrity,
        Self::SmartAppControl,
        Self::UacProtection,
        Self::DisableRemoteAssistance,
        Self::DenyRdp,
    ];

    pub fn meta(self) -> TweakMeta {
        match self {
            Self::SearchHighlights => SEARCH_HIGHLIGHTS,
            Self::Widgets => WIDGETS,
            Self::DriverUpdatesBlock => DRIVER_UPDATES,
            Self::CeipOff => CEIP,
            Self::LongUpdatePause => LONG_PAUSE,
            Self::DisableSystemRestore => SYSTEM_RESTORE,
            Self::EnableFastStartup => FAST_STARTUP,
            Self::ShowFileExtensions => FILE_EXT,
            Self::ShowFullPathTitle => FULL_PATH,
            Self::ShowHiddenFiles => HIDDEN_FILES,
            Self::HideProtectedOsFiles => PROTECTED_FILES,
            Self::AlwaysShowIcons => ICONS_ONLY,
            Self::ShowEmptyDrives => EMPTY_DRIVES,
            Self::ShowRecentFiles => RECENT_FILES,
            Self::ShowFrequentFolders => FREQUENT_FOLDERS,
            Self::ShowCloudFiles => CLOUD_FILES,
            Self::LaunchThisPc => LAUNCH_THIS_PC,
            Self::ShowTaskViewButton => TASK_VIEW,
            Self::ShowChatButton => CHAT_BUTTON,
            Self::SecondsInTrayClock => SECONDS_CLOCK,
            Self::HideCopilotButton => COPILOT,
            Self::DisableOneDriveSync => ONEDRIVE,
            Self::RemoveShortcutArrow => SHORTCUT_ARROW,
            Self::RemoveShieldOverlay => SHIELD_OVERLAY,
            Self::RemoveShortcutSuffix => SHORTCUT_SUFFIX,
            Self::ClassicContextMenu => CLASSIC_MENU,
            Self::CenterTaskbarIcons => CENTER_TASKBAR,
            Self::DisableCloudSearch => CLOUD_SEARCH,
            Self::DisableBingSearch => BING_SEARCH,
            Self::DisableSearchHistory => SEARCH_HISTORY,
            Self::DisableAdvertisingId => ADVERTISING_ID,
            Self::OptOutLanguageList => LANGUAGE_LIST,
            Self::DisableAppLaunchTracking => APP_TRACKING,
            Self::DisableSettingsSuggestions => SETTINGS_SUGGESTIONS,
            Self::DisableDeliveryOptimization => DELIVERY_OPTIMIZATION,
            Self::BlockFeatureUpdates => FEATURE_UPDATES,
            Self::DisableMrt => MRT,
            Self::DisableInkingDictionary => INKING_DICTIONARY,
            Self::KeepCpuMitigations => CPU_MITIGATIONS,
            Self::MemoryIntegrity => MEMORY_INTEGRITY,
            Self::SmartAppControl => SMART_APP_CONTROL,
            Self::UacProtection => UAC,
            Self::DisableRemoteAssistance => REMOTE_ASSISTANCE,
            Self::DenyRdp => REMOTE_DESKTOP,
        }
    }

    /// True when the left segmented option maps to the historical
    /// `enabled=true` branch below. This keeps the tested registry plans
    /// intact while presentation switches to neutral titles + explicit pairs.
    fn first_is_legacy_enabled(self) -> bool {
        !matches!(
            self,
            Self::SearchHighlights
                | Self::Widgets
                | Self::DriverUpdatesBlock
                | Self::CeipOff
                | Self::LongUpdatePause
                | Self::DisableSystemRestore
                | Self::HideProtectedOsFiles
                | Self::HideCopilotButton
                | Self::DisableOneDriveSync
                | Self::RemoveShortcutArrow
                | Self::RemoveShieldOverlay
                | Self::RemoveShortcutSuffix
                | Self::ClassicContextMenu
                | Self::DisableCloudSearch
                | Self::DisableBingSearch
                | Self::DisableSearchHistory
                | Self::DisableAdvertisingId
                | Self::OptOutLanguageList
                | Self::DisableAppLaunchTracking
                | Self::DisableSettingsSuggestions
                | Self::BlockFeatureUpdates
                | Self::DisableMrt
                | Self::DisableInkingDictionary
                | Self::DisableRemoteAssistance
                | Self::DenyRdp
        )
    }

    /// Desired registry state for one of the two explicit UI options.
    pub fn actions(self, choice: TweakChoice) -> Result<Vec<RegOp>, String> {
        let enabled = if self.first_is_legacy_enabled() {
            choice == TweakChoice::First
        } else {
            choice == TweakChoice::Second
        };
        self.actions_legacy(enabled)
    }

    /// Historical boolean plan branch. `enabled=true` names the reference
    /// feature state; every inverse is explicit, never an unrecorded wipe.
    fn actions_legacy(self, enabled: bool) -> Result<Vec<RegOp>, String> {
        use RegRoot::{CurrentUser as CU, LocalMachine as LM};
        let ops = match self {
            Self::SearchHighlights => {
                if enabled {
                    vec![dw(LM, SEARCH_POLICY, "EnableDynamicContentInWSB", 0)]
                } else {
                    vec![dl(LM, SEARCH_POLICY, "EnableDynamicContentInWSB")]
                }
            }
            Self::Widgets => {
                let dsh = r"SOFTWARE\Policies\Microsoft\Dsh";
                if enabled {
                    vec![
                        dw(CU, ADV, "TaskbarDa", 0),
                        dw(LM, dsh, "AllowNewsAndInterests", 0),
                    ]
                } else {
                    vec![
                        dw(CU, ADV, "TaskbarDa", 1),
                        dl(LM, dsh, "AllowNewsAndInterests"),
                    ]
                }
            }
            Self::DriverUpdatesBlock => {
                if enabled {
                    vec![dw(LM, UPDATE_POLICY, "ExcludeWUDriversInQualityUpdate", 1)]
                } else {
                    vec![dl(LM, UPDATE_POLICY, "ExcludeWUDriversInQualityUpdate")]
                }
            }
            Self::CeipOff => {
                let key = r"SOFTWARE\Policies\Microsoft\SQMClient\Windows";
                if enabled {
                    vec![dw(LM, key, "CEIPEnable", 0)]
                } else {
                    vec![dl(LM, key, "CEIPEnable")]
                }
            }
            Self::LongUpdatePause => {
                let names = [
                    "PauseFeatureUpdatesStartTime",
                    "PauseFeatureUpdatesEndTime",
                    "PauseQualityUpdatesStartTime",
                    "PauseQualityUpdatesEndTime",
                    "PauseUpdatesStartTime",
                    "PauseUpdatesExpiryTime",
                    "FlightSettingsMaxPauseDays",
                ];
                if enabled {
                    vec![
                        st(LM, UPDATE_UX, names[0], "2023-05-08T09:59:52Z"),
                        st(LM, UPDATE_UX, names[1], "2042-07-07T09:59:52Z"),
                        st(LM, UPDATE_UX, names[2], "2023-05-08T09:59:52Z"),
                        st(LM, UPDATE_UX, names[3], "2042-07-07T09:59:52Z"),
                        st(LM, UPDATE_UX, names[4], "2023-05-08T09:59:52Z"),
                        st(LM, UPDATE_UX, names[5], "2042-07-07T09:59:52Z"),
                        dw(LM, UPDATE_UX, names[6], 7000),
                    ]
                } else {
                    names.iter().map(|n| dl(LM, UPDATE_UX, n)).collect()
                }
            }
            Self::DisableSystemRestore => {
                let key = r"Software\Policies\Microsoft\Windows NT\SystemRestore";
                if enabled {
                    vec![dw(LM, key, "DisableSR", 1)]
                } else {
                    vec![dl(LM, key, "DisableSR")]
                }
            }
            Self::EnableFastStartup => {
                let key = r"SYSTEM\CurrentControlSet\Control\Session Manager\Power";
                choose_dw(enabled, LM, key, "HiberbootEnabled", 1, 0)?
            }
            Self::ShowFileExtensions => choose_dw(enabled, CU, ADV, "HideFileExt", 0, 1)?,
            Self::ShowFullPathTitle => {
                let key = r"Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState";
                choose_dw(enabled, CU, key, "FullPath", 1, 0)?
            }
            Self::ShowHiddenFiles => choose_dw(enabled, CU, ADV, "Hidden", 1, 2)?,
            Self::HideProtectedOsFiles => choose_dw(enabled, CU, ADV, "ShowSuperHidden", 0, 1)?,
            Self::AlwaysShowIcons => choose_dw(enabled, CU, ADV, "IconsOnly", 1, 0)?,
            Self::ShowEmptyDrives => choose_dw(enabled, CU, ADV, "HideDrivesWithNoMedia", 0, 1)?,
            Self::ShowRecentFiles => choose_dw(enabled, CU, EXPLORER, "ShowRecent", 1, 0)?,
            Self::ShowFrequentFolders => choose_dw(enabled, CU, EXPLORER, "ShowFrequent", 1, 0)?,
            Self::ShowCloudFiles => {
                choose_dw(enabled, CU, EXPLORER, "ShowCloudFilesInQuickAccess", 1, 0)?
            }
            Self::LaunchThisPc => {
                if enabled {
                    vec![dw(CU, ADV, "LaunchTo", 1)]
                } else {
                    vec![dl(CU, ADV, "LaunchTo")]
                }
            }
            Self::ShowTaskViewButton => choose_dw(enabled, CU, ADV, "ShowTaskViewButton", 1, 0)?,
            Self::ShowChatButton => choose_dw(enabled, CU, ADV, "TaskbarMn", 1, 0)?,
            Self::SecondsInTrayClock => {
                choose_dw(enabled, CU, ADV, "ShowSecondsInSystemClock", 1, 0)?
            }
            Self::HideCopilotButton => {
                if enabled {
                    vec![dw(CU, ADV, "ShowCopilotButton", 0)]
                } else {
                    vec![dl(CU, ADV, "ShowCopilotButton")]
                }
            }
            Self::DisableOneDriveSync => {
                let key = r"SOFTWARE\Policies\Microsoft\Windows\OneDrive";
                if enabled {
                    vec![dw(LM, key, "DisableFileSyncNGSC", 1)]
                } else {
                    vec![dl(LM, key, "DisableFileSyncNGSC")]
                }
            }
            Self::RemoveShortcutArrow => {
                if enabled {
                    vec![ex(
                        LM,
                        SHELL_ICONS,
                        "29",
                        r"%systemroot%\system32\imageres.dll,197",
                    )]
                } else {
                    vec![dl(LM, SHELL_ICONS, "29")]
                }
            }
            Self::RemoveShieldOverlay => {
                if enabled {
                    vec![ex(
                        LM,
                        SHELL_ICONS,
                        "77",
                        r"%systemroot%\system32\imageres.dll,197",
                    )]
                } else {
                    vec![dl(LM, SHELL_ICONS, "77")]
                }
            }
            Self::RemoveShortcutSuffix => {
                if enabled {
                    vec![RegOp {
                        root: CU,
                        subkey: EXPLORER,
                        name: "link",
                        desired: Some(RegData::Binary(vec![0; 4])),
                    }]
                } else {
                    vec![dl(CU, EXPLORER, "link")]
                }
            }
            Self::ClassicContextMenu => {
                let ids = [
                    r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
                    r"Software\Classes\CLSID\{51668040-5e31-4023-bbe3-149163bd80f1}\InprocServer32",
                ];
                if enabled {
                    ids.iter().map(|k| st(CU, k, "", "")).collect()
                } else {
                    ids.iter().map(|k| dl(CU, k, "")).collect()
                }
            }
            Self::CenterTaskbarIcons => choose_dw(enabled, CU, ADV, "TaskbarAl", 1, 0)?,
            Self::DisableCloudSearch => {
                if enabled {
                    vec![dw(LM, SEARCH_POLICY, "AllowCloudSearch", 0)]
                } else {
                    vec![dl(LM, SEARCH_POLICY, "AllowCloudSearch")]
                }
            }
            Self::DisableBingSearch => {
                if enabled {
                    vec![dw(CU, SEARCH, "BingSearchEnabled", 0)]
                } else {
                    vec![dl(CU, SEARCH, "BingSearchEnabled")]
                }
            }
            Self::DisableSearchHistory => {
                let key = r"Software\Microsoft\Windows\CurrentVersion\SearchSettings";
                if enabled {
                    vec![dw(CU, key, "IsDeviceSearchHistoryEnabled", 0)]
                } else {
                    vec![dl(CU, key, "IsDeviceSearchHistoryEnabled")]
                }
            }
            Self::DisableAdvertisingId => {
                let key = r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo";
                choose_dw(enabled, CU, key, "Enabled", 0, 1)?
            }
            Self::OptOutLanguageList => {
                let key = r"Control Panel\International\User Profile";
                if enabled {
                    vec![dw(CU, key, "HttpAcceptLanguageOptOut", 1)]
                } else {
                    vec![dl(CU, key, "HttpAcceptLanguageOptOut")]
                }
            }
            Self::DisableAppLaunchTracking => {
                choose_dw(enabled, CU, ADV, "Start_TrackProgs", 0, 1)?
            }
            Self::DisableSettingsSuggestions => {
                let names = [
                    "SubscribedContent-338393Enabled",
                    "SubscribedContent-353694Enabled",
                    "SubscribedContent-353696Enabled",
                ];
                names
                    .iter()
                    .map(|n| dw(CU, CDM, n, if enabled { 0 } else { 1 }))
                    .collect()
            }
            Self::DisableDeliveryOptimization => {
                let key = r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization";
                if enabled {
                    vec![dw(LM, key, "DODownloadMode", 0)]
                } else {
                    vec![dl(LM, key, "DODownloadMode")]
                }
            }
            Self::BlockFeatureUpdates => {
                let version_key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
                if enabled {
                    let version = wa_win::reg::read_string(
                        LM,
                        version_key,
                        "DisplayVersion",
                        wa_win::reg::RegView::View64,
                    )
                    .filter(|v| !v.trim().is_empty())
                    .ok_or_else(|| "无法读取 Windows DisplayVersion，未修改任何设置".to_string())?;
                    vec![
                        dw(LM, UPDATE_POLICY, "TargetReleaseVersion", 1),
                        st(LM, UPDATE_POLICY, "TargetReleaseVersionInfo", &version),
                    ]
                } else {
                    vec![
                        dl(LM, UPDATE_POLICY, "TargetReleaseVersion"),
                        dl(LM, UPDATE_POLICY, "TargetReleaseVersionInfo"),
                    ]
                }
            }
            Self::DisableMrt => {
                let key = r"SOFTWARE\Policies\Microsoft\MRT";
                if enabled {
                    vec![dw(LM, key, "DontOfferThroughWUAU", 1)]
                } else {
                    vec![dl(LM, key, "DontOfferThroughWUAU")]
                }
            }
            Self::DisableInkingDictionary => {
                let key = r"Software\Microsoft\Personalization\Settings";
                choose_dw(enabled, CU, key, "AcceptedPrivacyPolicy", 0, 1)?
            }
            Self::KeepCpuMitigations => {
                let key = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
                if enabled {
                    vec![
                        dl(LM, key, "FeatureSettingsOverride"),
                        dl(LM, key, "FeatureSettingsOverrideMask"),
                        dw(LM, key, "FeatureSettings", 0),
                    ]
                } else {
                    vec![
                        dw(LM, key, "FeatureSettingsOverride", 3),
                        dw(LM, key, "FeatureSettingsOverrideMask", 3),
                        dw(LM, key, "FeatureSettings", 1),
                    ]
                }
            }
            Self::MemoryIntegrity => {
                let key = r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
                if enabled {
                    vec![dl(LM, key, "Enabled")]
                } else {
                    vec![dw(LM, key, "Enabled", 0)]
                }
            }
            Self::SmartAppControl => {
                let key = r"SYSTEM\CurrentControlSet\Control\CI\Policy";
                if enabled {
                    vec![dl(LM, key, "VerifiedAndReputablePolicyState")]
                } else {
                    vec![dw(LM, key, "VerifiedAndReputablePolicyState", 0)]
                }
            }
            Self::UacProtection => {
                if enabled {
                    vec![
                        dw(LM, SYSTEM_POLICY, "EnableLUA", 1),
                        dw(LM, SYSTEM_POLICY, "EnableVirtualization", 1),
                        dw(LM, SYSTEM_POLICY, "EnableInstallerDetection", 1),
                        dw(LM, SYSTEM_POLICY, "PromptOnSecureDesktop", 1),
                        dw(LM, SYSTEM_POLICY, "EnableSecureUIAPaths", 1),
                        dw(LM, SYSTEM_POLICY, "ConsentPromptBehaviorAdmin", 5),
                        dw(LM, SYSTEM_POLICY, "ConsentPromptBehaviorUser", 3),
                    ]
                } else {
                    vec![
                        dw(LM, SYSTEM_POLICY, "EnableLUA", 1),
                        dw(LM, SYSTEM_POLICY, "EnableVirtualization", 0),
                        dw(LM, SYSTEM_POLICY, "EnableInstallerDetection", 0),
                        dw(LM, SYSTEM_POLICY, "PromptOnSecureDesktop", 0),
                        dw(LM, SYSTEM_POLICY, "EnableSecureUIAPaths", 0),
                        dw(LM, SYSTEM_POLICY, "ConsentPromptBehaviorAdmin", 0),
                        dw(LM, SYSTEM_POLICY, "ConsentPromptBehaviorUser", 0),
                    ]
                }
            }
            Self::DisableRemoteAssistance => {
                let key = r"SYSTEM\CurrentControlSet\Control\Remote Assistance";
                choose_dw(enabled, LM, key, "fAllowToGetHelp", 0, 1)?
            }
            Self::DenyRdp => choose_dw(enabled, LM, TERMINAL_SERVER, "fDenyTSConnections", 1, 0)?,
        };
        Ok(ops)
    }

    /// Windows' documented/default state when the relevant value is absent.
    /// This is used only for status interpretation; every write still
    /// captures the real absence before changing anything.
    fn default_choice(self) -> Option<TweakChoice> {
        use TweakChoice::{First, Second};
        match self {
            Self::Widgets
            | Self::EnableFastStartup
            | Self::ShowEmptyDrives
            | Self::ShowRecentFiles
            | Self::ShowFrequentFolders
            | Self::ShowCloudFiles
            | Self::ShowTaskViewButton
            | Self::ShowChatButton
            | Self::CenterTaskbarIcons
            | Self::DisableAdvertisingId
            | Self::DisableAppLaunchTracking
            | Self::DisableSettingsSuggestions
            | Self::DisableInkingDictionary
            | Self::KeepCpuMitigations
            | Self::DisableRemoteAssistance => Some(First),
            Self::ShowFileExtensions
            | Self::ShowFullPathTitle
            | Self::ShowHiddenFiles
            | Self::HideProtectedOsFiles
            | Self::AlwaysShowIcons
            | Self::SecondsInTrayClock
            | Self::DisableDeliveryOptimization
            | Self::DenyRdp => Some(Second),
            _ => None,
        }
    }

    /// Cross-version OS build requirement so Win11-only tweaks are never guessed
    /// or written on Windows 10 (and vice versa).
    pub fn os_requirement(self) -> wa_compat::OsRequirement {
        use wa_compat::OsRequirement;
        match self {
            Self::CenterTaskbarIcons | Self::ClassicContextMenu | Self::Widgets => {
                OsRequirement::Win11Only
            }
            Self::SmartAppControl => OsRequirement::Win11_22H2Plus,
            Self::ShowChatButton => OsRequirement::Win11_21H2_22H2Only,
            Self::HideCopilotButton => OsRequirement::Win11_23H2Plus,
            _ => OsRequirement::AnyWin10Plus,
        }
    }

    fn plan_matches(
        self,
        plan: &[RegOp],
        missing_default: Option<TweakChoice>,
        choice: TweakChoice,
    ) -> Result<bool, String> {
        for op in plan {
            let actual = wa_win::reg::try_read_value(
                op.root,
                op.subkey,
                op.name,
                wa_win::reg::RegView::View64,
            )
            .map_err(|e| format!(r"读取 {}\{} 失败：{e}", op.root.name(), op.subkey))?;
            if actual == op.desired {
                continue;
            }
            let missing_is_default =
                actual.is_none() && op.desired.is_some() && missing_default == Some(choice);
            if !missing_is_default {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Read a tuple of DWORD values, turning missing into `None` while real
    /// access errors remain errors.
    fn read_dwords(
        self,
        root: RegRoot,
        subkey: &str,
        names: &[&str],
    ) -> Result<Vec<Option<u32>>, String> {
        names
            .iter()
            .map(|name| {
                wa_win::reg::try_read_value(root, subkey, name, wa_win::reg::RegView::View64)
                    .map(|value| value.as_ref().and_then(RegData::as_u32))
                    .map_err(|e| format!("读取 {name} 失败：{e}"))
            })
            .collect()
    }

    fn custom_reading(self) -> Result<TweakReading, String> {
        use RegRoot::LocalMachine as LM;
        let reading = match self {
            Self::LongUpdatePause => {
                let expiry = wa_win::reg::try_read_value(
                    LM,
                    UPDATE_UX,
                    "PauseUpdatesExpiryTime",
                    wa_win::reg::RegView::View64,
                )
                .map_err(|e| format!("读取更新暂停到期时间失败：{e}"))?;
                match expiry.as_ref().and_then(RegData::as_str) {
                    Some(value) if !value.trim().is_empty() => TweakReading::custom(
                        format!("自定义暂停到期时间：{}", value.trim()),
                        format!("Custom pause expiry: {}", value.trim()),
                    ),
                    Some(_) => TweakReading::custom(
                        "暂停到期时间为空字符串",
                        "Pause expiry is an empty string",
                    ),
                    None => TweakReading::custom(
                        "只写入了部分暂停值，未达到本工具定义的两种状态",
                        "Some pause values exist, but not the complete state defined by either option",
                    ),
                }
            }
            Self::DisableDeliveryOptimization => {
                let policy_val = wa_win::reg::try_read_value(
                    LM,
                    r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
                    "DODownloadMode",
                    wa_win::reg::RegView::View64,
                )
                .map_err(|e| format!("读取 DODownloadMode 失败：{e}"))?
                .as_ref()
                .and_then(RegData::as_u32);
                match policy_val {
                    Some(99) => TweakReading::custom(
                        "仅 HTTP 简单模式（DODownloadMode=99，已禁用 P2P）",
                        "Simple HTTP-only mode (DODownloadMode=99, P2P off)",
                    ),
                    Some(100) => TweakReading::custom(
                        "绕过模式（DODownloadMode=100，改用 BITS）",
                        "Bypass mode (DODownloadMode=100, BITS)",
                    ),
                    Some(1) => TweakReading::custom(
                        "仅本地网络共享（DODownloadMode=1）",
                        "LAN peering only (DODownloadMode=1)",
                    ),
                    Some(2) => TweakReading::custom(
                        "仅同组本地网络共享（DODownloadMode=2）",
                        "Local group peering (DODownloadMode=2)",
                    ),
                    Some(3) => TweakReading::custom(
                        "本地网络与互联网共享（DODownloadMode=3）",
                        "LAN & Internet peering (DODownloadMode=3)",
                    ),
                    Some(v) => TweakReading::custom(
                        format!("其他策略下载模式（DODownloadMode={v}）"),
                        format!("Other policy download mode (DODownloadMode={v})"),
                    ),
                    None => {
                        let fallback = self
                            .read_dwords(
                                RegRoot::Users,
                                r"S-1-5-20\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings",
                                &["DownloadMode"],
                            )
                            .ok()
                            .and_then(|vals| vals.first().copied().flatten());
                        match fallback {
                            Some(v) => TweakReading::custom(
                                format!("其他下载模式（DownloadMode={v}）"),
                                format!("Other download mode (DownloadMode={v})"),
                            ),
                            None => TweakReading::custom(
                                "策略未设置（由系统管理）",
                                "Policy unset (system managed)",
                            ),
                        }
                    }
                }
            }
            Self::BlockFeatureUpdates => {
                let target = wa_win::reg::try_read_value(
                    LM,
                    UPDATE_POLICY,
                    "TargetReleaseVersion",
                    wa_win::reg::RegView::View64,
                )
                .map_err(|e| format!("读取功能更新固定状态失败：{e}"))?;
                let info = wa_win::reg::try_read_value(
                    LM,
                    UPDATE_POLICY,
                    "TargetReleaseVersionInfo",
                    wa_win::reg::RegView::View64,
                )
                .map_err(|e| format!("读取固定版本号失败：{e}"))?;
                let info_text = info.as_ref().and_then(RegData::as_str).unwrap_or("").trim();
                match (target.as_ref().and_then(RegData::as_u32), info_text) {
                    (Some(1), value) if !value.is_empty() => TweakReading::custom(
                        format!("已固定到版本 {value}（不是当前大版本模板）",),
                        format!(
                            "Pinned to version {value} (not this tool's current-release preset)"
                        ),
                    ),
                    (Some(1), _) => TweakReading::custom(
                        "已写版本固定策略，但缺少版本号",
                        "Version policy is set, but the version string is missing",
                    ),
                    (Some(other), _) => TweakReading::custom(
                        format!("自定义版本策略值 {other}"),
                        format!("Custom version policy value {other}"),
                    ),
                    (None, _) => TweakReading::custom(
                        "版本策略值类型异常或未设置",
                        "Version policy value has an unexpected type or is unset",
                    ),
                }
            }
            Self::KeepCpuMitigations => {
                let key = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
                let values = self.read_dwords(
                    LM,
                    key,
                    &[
                        "FeatureSettings",
                        "FeatureSettingsOverride",
                        "FeatureSettingsOverrideMask",
                    ],
                )?;
                let fmt = |v: Option<u32>| v.map_or_else(|| "未设置".into(), |x| x.to_string());
                let fmt_en = |v: Option<u32>| v.map_or_else(|| "unset".into(), |x| x.to_string());
                TweakReading::custom(
                    format!(
                        "自定义缓解配置（FeatureSettings={}，Override={}，Mask={}）",
                        fmt(values[0]),
                        fmt(values[1]),
                        fmt(values[2])
                    ),
                    format!(
                        "Custom mitigation values (FeatureSettings={}, Override={}, Mask={})",
                        fmt_en(values[0]),
                        fmt_en(values[1]),
                        fmt_en(values[2])
                    ),
                )
            }
            Self::MemoryIntegrity => {
                let key = r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
                let values = self.read_dwords(LM, key, &["Enabled"])?;
                match values[0] {
                    Some(1) => {
                        TweakReading::custom("已强制启用（Enabled=1）", "Forced on (Enabled=1)")
                    }
                    Some(other) => TweakReading::custom(
                        format!("自定义状态值 Enabled={other}"),
                        format!("Custom state value Enabled={other}"),
                    ),
                    None => TweakReading::custom(
                        "值类型异常或未设置",
                        "Value has an unexpected type or is unset",
                    ),
                }
            }
            Self::SmartAppControl => {
                let key = r"SYSTEM\CurrentControlSet\Control\CI\Policy";
                let values = self.read_dwords(LM, key, &["VerifiedAndReputablePolicyState"])?;
                match values[0] {
                    Some(1) => TweakReading::custom(
                        "系统策略值 1（开启/强制）",
                        "System policy value 1 (on/enforced)",
                    ),
                    Some(2) => TweakReading::custom(
                        "系统策略值 2（评估模式）",
                        "System policy value 2 (evaluation mode)",
                    ),
                    Some(other) => TweakReading::custom(
                        format!("自定义策略值 {other}"),
                        format!("Custom policy value {other}"),
                    ),
                    None => TweakReading::custom(
                        "策略值类型异常或未设置",
                        "Policy value has an unexpected type or is unset",
                    ),
                }
            }
            Self::UacProtection => {
                let values = self.read_dwords(
                    LM,
                    SYSTEM_POLICY,
                    &[
                        "ConsentPromptBehaviorAdmin",
                        "PromptOnSecureDesktop",
                        "EnableLUA",
                    ],
                )?;
                TweakReading::custom(
                    format!(
                        "自定义 UAC 组合（管理员提示={}，安全桌面={}，EnableLUA={}）",
                        values[0].map_or_else(|| "未设置".into(), |v| v.to_string()),
                        values[1].map_or_else(|| "未设置".into(), |v| v.to_string()),
                        values[2].map_or_else(|| "未设置".into(), |v| v.to_string())
                    ),
                    format!(
                        "Custom UAC combination (admin prompt={}, secure desktop={}, EnableLUA={})",
                        values[0].map_or_else(|| "unset".into(), |v| v.to_string()),
                        values[1].map_or_else(|| "unset".into(), |v| v.to_string()),
                        values[2].map_or_else(|| "unset".into(), |v| v.to_string())
                    ),
                )
            }
            Self::RemoveShortcutArrow | Self::RemoveShieldOverlay => {
                let name = if self == Self::RemoveShortcutArrow {
                    "29"
                } else {
                    "77"
                };
                let actual = wa_win::reg::try_read_value(
                    LM,
                    SHELL_ICONS,
                    name,
                    wa_win::reg::RegView::View64,
                )
                .map_err(|e| format!("读取 Shell Icons\\{name} 失败：{e}"))?;
                let value = actual
                    .as_ref()
                    .map(|data| format!("{}（{}）", data.display(), data.kind_label()))
                    .unwrap_or_else(|| "未设置".to_string());
                let value_en = actual
                    .as_ref()
                    .map(|data| format!("{} ({})", data.display(), data.kind_label()))
                    .unwrap_or_else(|| "unset".to_string());
                TweakReading::custom(
                    format!("自定义外壳图标覆盖：Shell Icons\\{name} = {value}"),
                    format!("Custom shell icon override: Shell Icons\\{name} = {value_en}"),
                )
            }
            _ => TweakReading::custom(
                "系统当前值不符合两种预设状态（自定义或由策略接管）",
                "The live values match neither preset (customized or policy-managed)",
            ),
        };
        Ok(reading)
    }

    /// Read the live registry without guessing from a single value. A real
    /// access error is returned; a legitimate third state yields
    /// `choice = None` with a concrete explanation.
    pub fn read_state(self) -> Result<TweakReading, String> {
        let first = self.actions(TweakChoice::First)?;
        let second = self.actions(TweakChoice::Second)?;
        let missing_default = self.default_choice();
        if self.plan_matches(&first, missing_default, TweakChoice::First)? {
            return Ok(TweakReading::matched(TweakChoice::First));
        }
        if self.plan_matches(&second, missing_default, TweakChoice::Second)? {
            return Ok(TweakReading::matched(TweakChoice::Second));
        }
        self.custom_reading()
    }

    /// Backwards-readable helper for tests and callers that only need to know
    /// whether the live state is exactly the first option.
    pub fn is_first(self) -> Result<bool, String> {
        Ok(self.read_state()?.choice == Some(TweakChoice::First))
    }
}
