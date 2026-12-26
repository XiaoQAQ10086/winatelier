//! wa-core — OS-free domain model. No Windows dependencies allowed here.

use serde::{Deserialize, Serialize};

mod rules;
pub use rules::*;

pub mod m2;

/// A process identity that survives PID reuse: PID alone is never enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProcessKey {
    pub pid: u32,
    /// Process creation time as a Windows FILETIME (100 ns ticks since 1601).
    pub created: u64,
}

/// The six Windows process priority classes, as raw Win32 values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriorityClass {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
    Realtime,
}

impl PriorityClass {
    /// All six classes, from lowest to highest priority.
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::BelowNormal,
        Self::Normal,
        Self::AboveNormal,
        Self::High,
        Self::Realtime,
    ];

    pub const fn win32_value(self) -> u32 {
        match self {
            Self::Idle => 0x0000_0040,
            Self::BelowNormal => 0x0000_4000,
            Self::Normal => 0x0000_0020,
            Self::AboveNormal => 0x0000_8000,
            Self::High => 0x0000_0080,
            Self::Realtime => 0x0000_0100,
        }
    }

    pub fn from_win32_value(value: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|class| class.win32_value() == value)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::BelowNormal => "below-normal",
            Self::Normal => "normal",
            Self::AboveNormal => "above-normal",
            Self::High => "high",
            Self::Realtime => "realtime",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::BelowNormal => "低于正常",
            Self::Normal => "正常",
            Self::AboveNormal => "高于正常",
            Self::High => "高",
            Self::Realtime => "实时",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::BelowNormal => "Below Normal",
            Self::Normal => "Normal",
            Self::AboveNormal => "Above Normal",
            Self::High => "High",
            Self::Realtime => "Realtime",
        }
    }
}

/// One row of the process list (already joined with the latest CPU sample).
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessRow {
    pub key: ProcessKey,
    pub name: String,
    pub path: Option<String>,
    pub priority: Option<PriorityClass>,
    /// Raw processor affinity mask. `None` means the process could not be queried.
    pub affinity_mask: Option<u64>,
    pub threads: u32,
    /// Percent of total machine CPU used since the previous sample (0..=100).
    pub cpu_percent: f32,
    /// Combined read + write disk I/O throughput in bytes/sec since the previous sample.
    pub disk_bytes_per_sec: u64,
    pub working_set_bytes: u64,
    pub private_bytes: u64,
    /// Extra attributes read on demand for the detail panel / rule engine.
    pub io_priority: Option<IoPriority>,
    pub memory_priority: Option<MemoryPriority>,
    pub efficiency_mode: Option<bool>,
    pub gpu_priority: Option<GpuPriority>,
    pub thread_boost_disabled: Option<bool>,
    /// Logical-CPU mask representing the process's default CPU sets.
    pub cpu_sets: Option<u64>,
    pub session_id: Option<u32>,
}

/// Which per-process setting a change record refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeField {
    PriorityClass,
    AffinityMask,
    IoPriority,
    MemoryPriority,
    EfficiencyMode,
    ThreadBoost,
    CpuSets,
    GpuPriority,
}

impl ChangeField {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PriorityClass => "优先级",
            Self::AffinityMask => "亲和性",
            Self::IoPriority => "I/O 优先级",
            Self::MemoryPriority => "内存优先级",
            Self::EfficiencyMode => "能效模式",
            Self::ThreadBoost => "线程动态提升",
            Self::CpuSets => "CPU Sets",
            Self::GpuPriority => "GPU 优先级",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::PriorityClass => "Priority",
            Self::AffinityMask => "Affinity",
            Self::IoPriority => "I/O Priority",
            Self::MemoryPriority => "Memory Priority",
            Self::EfficiencyMode => "Efficiency Mode",
            Self::ThreadBoost => "Thread Boost",
            Self::CpuSets => "CPU Sets",
            Self::GpuPriority => "GPU Priority",
        }
    }
}

/// One entry in the rollback journal: what was changed, from what to what.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeRecord {
    pub id: u64,
    pub at_unix_ms: u64,
    pub key: ProcessKey,
    pub name: String,
    pub field: ChangeField,
    pub old_value: u64,
    pub new_value: u64,
    pub undone: bool,
}

impl ChangeRecord {
    /// Human-readable value for the field (used in UI and logs).
    pub fn describe_value(field: ChangeField, value: u64) -> String {
        match field {
            ChangeField::PriorityClass => PriorityClass::from_win32_value(value as u32)
                .map(|class| class.label_zh().to_string())
                .unwrap_or_else(|| format!("未知({value:#x})")),
            ChangeField::AffinityMask | ChangeField::CpuSets => format!("{value:#x}"),
            ChangeField::IoPriority => IoPriority::from_win32_value(value as u32)
                .map(|p| p.label_zh().to_string())
                .unwrap_or_else(|| format!("未知({value:#x})")),
            ChangeField::MemoryPriority => MemoryPriority::from_win32_value(value as u32)
                .map(|p| p.label_zh().to_string())
                .unwrap_or_else(|| format!("未知({value:#x})")),
            ChangeField::EfficiencyMode => {
                if value != 0 {
                    "开启".into()
                } else {
                    "关闭".into()
                }
            }
            ChangeField::ThreadBoost => {
                if value != 0 {
                    "禁用".into()
                } else {
                    "启用".into()
                }
            }
            ChangeField::GpuPriority => GpuPriority::from_win32_value(value as i32)
                .map(|p| p.label_zh().to_string())
                .unwrap_or_else(|| format!("未知({value:#x})")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_round_trip() {
        for class in PriorityClass::ALL {
            assert_eq!(
                PriorityClass::from_win32_value(class.win32_value()),
                Some(class)
            );
            assert!(!class.label().is_empty());
            assert!(!class.label_zh().is_empty());
        }
    }

    #[test]
    fn describe_priority_values() {
        assert_eq!(
            ChangeRecord::describe_value(ChangeField::PriorityClass, 0x4000),
            "低于正常"
        );
        assert_eq!(
            ChangeRecord::describe_value(ChangeField::AffinityMask, 0x3),
            "0x3"
        );
    }
}
