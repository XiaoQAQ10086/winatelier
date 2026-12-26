//! Static metadata and grouping for the 13 Advanced Rule categories.

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvRuleCat {
    CpuLimiter,
    HardThrottle,
    Balancer,
    InstanceLimit,
    StartupBoost,
    Watchdog,
    KeepRunning,
    PreventSleep,
    PowerProfile,
    DisableSmt,
    GroupExtender,
    Disallowed,
    Allowed,
}

impl AdvRuleCat {
    pub fn label(self) -> &'static str {
        match self {
            Self::CpuLimiter => tr("CPU 限制器", "CPU Limiter"),
            Self::HardThrottle => tr("硬节流", "Hard Throttle"),
            Self::Balancer => tr("实例均衡", "Instance Balancer"),
            Self::InstanceLimit => tr("实例数量限制", "Instance Limit"),
            Self::StartupBoost => tr("启动加速", "Startup Boost"),
            Self::Watchdog => tr("看门狗", "Watchdog"),
            Self::KeepRunning => tr("保持运行", "Keep Running"),
            Self::PreventSleep => tr("防睡眠", "Prevent Sleep"),
            Self::PowerProfile => tr("自动电源计划", "Auto Power Plan"),
            Self::DisableSmt => tr("禁用超线程", "Disable SMT"),
            Self::GroupExtender => tr("处理器组扩展", "Group Extender"),
            Self::Disallowed => tr("禁止进程", "Disallowed"),
            Self::Allowed => tr("禁止进程例外", "Allowed Exceptions"),
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::CpuLimiter => tr("过高时临时限制 CPU 上限", "Temporarily cap CPU use"),
            Self::HardThrottle => tr("精确进程名持续 CPU 硬上限", "Persistent CPU hard cap"),
            Self::Balancer => tr("多实例分配互补 CPU 核", "Spread instances across cores"),
            Self::InstanceLimit => tr("限制同时运行的最大实例数", "Cap concurrent instances"),
            Self::StartupBoost => tr("新启动时临时提升优先级", "Temporary boost on launch"),
            Self::Watchdog => tr("指标过高时自动处理", "Act when a metric stays high"),
            Self::KeepRunning => tr("未运行时自动拉起", "Auto-launch when missing"),
            Self::PreventSleep => tr("运行时阻止系统睡眠", "Prevent sleep while running"),
            Self::PowerProfile => tr(
                "运行时切换电源计划，退出恢复",
                "Switch power plan while running",
            ),
            Self::DisableSmt => tr("每物理核只留一个逻辑线程", "One thread per physical core"),
            Self::GroupExtender => tr("线程分布到全部处理器组", "Spread threads across CPU groups"),
            Self::Disallowed => tr("命中即结束进程", "Terminate matching processes"),
            Self::Allowed => tr("禁止进程列表的放行例外", "Exceptions to Disallowed"),
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Self::CpuLimiter => tr(
                "自定义触发 CPU 阈值、触发持续时间、限制后 CPU 上限与限流时长，防止单个程序长期吃满 CPU",
                "Customize CPU trigger %, trigger duration, cap %, and throttle duration",
            ),
            Self::HardThrottle => tr(
                "对精确进程名（如 game.exe，不支持通配符）持续施加 Job Object CPU 硬上限",
                "Applies a persistent Job Object CPU hard cap to an exact process name",
            ),
            Self::Balancer => tr(
                "多开同名进程时自动分配互补核心，可自定义每实例分配核心数与系统保留核心数",
                "Assign disjoint cores per instance; customize cores per instance and reserved cores",
            ),
            Self::InstanceLimit => tr(
                "限制同时运行的最大实例数（至少 1），超出时自动结束最新启动的多余实例",
                "Cap concurrent copies; newest extras are terminated",
            ),
            Self::StartupBoost => tr(
                "新进程启动时临时提升优先级，可自定义目标优先级、持续秒数与是否临时关闭效能模式",
                "Temporarily boost newly launched processes; customize priority, duration, and EcoQoS",
            ),
            Self::Watchdog => tr(
                "自定义监控指标（CPU%/内存MB/线程数）、触发阈值、持续时长、执行动作与恢复撤销时长",
                "Customize metric, threshold, duration, action, and auto-undo wait time",
            ),
            Self::KeepRunning => tr(
                "匹配进程未运行时自动拉起；启动命令行留空则直接启动匹配路径",
                "Auto-launch when missing; leave cmdline blank to launch matched exe",
            ),
            Self::PreventSleep => tr(
                "进程运行期间阻止系统自动睡眠；开启下方开关可同时保持屏幕常亮",
                "Prevent system sleep while running; optionally keep display on",
            ),
            Self::PowerProfile => tr(
                "进程运行时自动切换电源计划（high / balanced / saver 或 GUID），退出后恢复原计划",
                "Switch power plan while running and restore on exit",
            ),
            Self::DisableSmt => tr(
                "从进程亲和性中移除同物理核的兄弟超线程，减少超线程争用",
                "Keep only one logical thread per physical core",
            ),
            Self::GroupExtender => tr(
                "面向 >64 核多处理器组机器，将线程轮询分布到全部处理器组",
                "Spread threads across all processor groups (>64 logical CPUs)",
            ),
            Self::Disallowed => tr(
                "命中模式的进程一出现即结束；如需例外请添加到「禁止进程例外」",
                "Terminate matching processes immediately",
            ),
            Self::Allowed => tr(
                "配合「禁止进程」使用：同时匹配此处模式时放行不结束",
                "Override Disallowed matches for specific paths or names",
            ),
        }
    }
}

pub struct AdvGroup {
    pub zh: &'static str,
    pub en: &'static str,
    pub cats: &'static [AdvRuleCat],
}

pub const ADV_GROUPS: [AdvGroup; 3] = [
    AdvGroup {
        zh: "资源限制与调度",
        en: "Resource Limits & Scheduling",
        cats: &[
            AdvRuleCat::CpuLimiter,
            AdvRuleCat::HardThrottle,
            AdvRuleCat::Balancer,
            AdvRuleCat::InstanceLimit,
            AdvRuleCat::StartupBoost,
            AdvRuleCat::Watchdog,
        ],
    },
    AdvGroup {
        zh: "运行与系统联动",
        en: "Run & System Links",
        cats: &[
            AdvRuleCat::KeepRunning,
            AdvRuleCat::PreventSleep,
            AdvRuleCat::PowerProfile,
            AdvRuleCat::DisableSmt,
            AdvRuleCat::GroupExtender,
        ],
    },
    AdvGroup {
        zh: "拦截与放行",
        en: "Block & Allow",
        cats: &[AdvRuleCat::Disallowed, AdvRuleCat::Allowed],
    },
];
