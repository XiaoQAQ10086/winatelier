//! Native Rust 1:1 implementation of Mem Reduct kernel-level memory cleaning
//! (`NtSetSystemInformation`, `GetPerformanceInfo`, `GlobalMemoryStatusEx`,
//! and fixed-volume `FlushFileBuffers`).
//!
//! All `unsafe` Win32/NT syscalls stay strictly encapsulated inside `wa-win`.

use std::ffi::c_void;
use std::mem::size_of;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LUID,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, FlushFileBuffers, GetDriveTypeW,
    GetLogicalDrives, OPEN_EXISTING,
};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const DRIVE_FIXED: u32 = 3;

const SYSTEM_FILE_CACHE_INFORMATION: u32 = 21;
const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
const SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION: u32 = 130;
const SYSTEM_REGISTRY_RECONCILIATION_INFORMATION: u32 = 155;

const MEMORY_EMPTY_WORKING_SETS: u32 = 2;
const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;
const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: u32 = 5;

/// Mem Reduct compatible region bitmask constants.
pub const REDUCT_WORKING_SET: u32 = 0x01;
pub const REDUCT_SYSTEM_FILE_CACHE: u32 = 0x02;
pub const REDUCT_STANDBY_LIST: u32 = 0x04;
pub const REDUCT_MODIFIED_LIST: u32 = 0x08;
pub const REDUCT_STANDBY_PRIORITY0_LIST: u32 = 0x10;
pub const REDUCT_COMBINE_MEMORY_LISTS: u32 = 0x20;
pub const REDUCT_REGISTRY_CACHE: u32 = 0x40;
pub const REDUCT_MODIFIED_FILE_CACHE: u32 = 0x80;

/// Preset 1: Gaming / Anti-stutter (ISLC-equivalent; never evicts active game working sets).
pub const PRESET_GAMING: u32 =
    REDUCT_STANDBY_PRIORITY0_LIST | REDUCT_STANDBY_LIST | REDUCT_COMBINE_MEMORY_LISTS;

/// Preset 2: Balanced daily clean (safe default).
pub const PRESET_BALANCED: u32 = REDUCT_WORKING_SET
    | REDUCT_SYSTEM_FILE_CACHE
    | REDUCT_STANDBY_PRIORITY0_LIST
    | REDUCT_COMBINE_MEMORY_LISTS;

/// Preset 3: Deep full clean (all 8 kernel regions).
pub const PRESET_DEEP: u32 = REDUCT_WORKING_SET
    | REDUCT_SYSTEM_FILE_CACHE
    | REDUCT_STANDBY_LIST
    | REDUCT_MODIFIED_LIST
    | REDUCT_STANDBY_PRIORITY0_LIST
    | REDUCT_COMBINE_MEMORY_LISTS
    | REDUCT_REGISTRY_CACHE
    | REDUCT_MODIFIED_FILE_CACHE;

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSetSystemInformation(class: u32, info: *const c_void, len: u32) -> i32;
}

/// 64-bit Windows `SYSTEM_FILECACHE_INFORMATION` (64 bytes on x86_64).
#[repr(C)]
#[derive(Default)]
struct SystemFileCacheInformation {
    current_size: usize,
    peak_size: usize,
    page_fault_count: u32,
    minimum_working_set: usize,
    maximum_working_set: usize,
    current_size_including_transition_in_pages: usize,
    peak_size_including_transition_in_pages: usize,
    transition_repurpose_count: u32,
    flags: u32,
}

/// 64-bit Windows `MEMORY_COMBINE_INFORMATION_EX` (24 bytes on x86_64).
#[repr(C)]
#[derive(Default)]
struct MemoryCombineInformationEx {
    handle: usize,
    pages_combined: usize,
    flags: u32,
}

/// Risk classification for UI badges & tooltips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanRisk {
    Low,
    Medium,
    High,
}

impl CleanRisk {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低风险",
            Self::Medium => "中等",
            Self::High => "深度·慎用",
        }
    }
}

/// All 8 Mem Reduct kernel memory cleaning regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemoryRegion {
    WorkingSet,
    SystemFileCache,
    StandbyPriority0,
    StandbyList,
    CombineMemoryLists,
    RegistryCache,
    ModifiedList,
    ModifiedFileCache,
}

impl MemoryRegion {
    pub const ALL: [MemoryRegion; 8] = [
        Self::WorkingSet,
        Self::SystemFileCache,
        Self::StandbyPriority0,
        Self::StandbyList,
        Self::CombineMemoryLists,
        Self::RegistryCache,
        Self::ModifiedList,
        Self::ModifiedFileCache,
    ];

    pub const fn bit(self) -> u32 {
        match self {
            Self::WorkingSet => REDUCT_WORKING_SET,
            Self::SystemFileCache => REDUCT_SYSTEM_FILE_CACHE,
            Self::StandbyPriority0 => REDUCT_STANDBY_PRIORITY0_LIST,
            Self::StandbyList => REDUCT_STANDBY_LIST,
            Self::CombineMemoryLists => REDUCT_COMBINE_MEMORY_LISTS,
            Self::RegistryCache => REDUCT_REGISTRY_CACHE,
            Self::ModifiedList => REDUCT_MODIFIED_LIST,
            Self::ModifiedFileCache => REDUCT_MODIFIED_FILE_CACHE,
        }
    }

    pub const fn title_zh(self) -> &'static str {
        match self {
            Self::WorkingSet => "进程工作集",
            Self::SystemFileCache => "系统文件缓存",
            Self::StandbyPriority0 => "低优先级备用列表",
            Self::StandbyList => "备用内存列表（Standby List）",
            Self::CombineMemoryLists => "合并重复物理内存页",
            Self::RegistryCache => "注册表缓存",
            Self::ModifiedList => "已修改页面列表",
            Self::ModifiedFileCache => "已修改文件缓存刷盘",
        }
    }

    pub const fn title_en(self) -> &'static str {
        match self {
            Self::WorkingSet => "Working Sets",
            Self::SystemFileCache => "System File Cache",
            Self::StandbyPriority0 => "Standby List (Priority 0)",
            Self::StandbyList => "Standby List",
            Self::CombineMemoryLists => "Combine Memory Lists",
            Self::RegistryCache => "Registry Cache",
            Self::ModifiedList => "Modified Page List",
            Self::ModifiedFileCache => "Modified File Cache",
        }
    }

    pub const fn risk(self) -> CleanRisk {
        match self {
            Self::StandbyPriority0 | Self::CombineMemoryLists | Self::RegistryCache => {
                CleanRisk::Low
            }
            Self::WorkingSet | Self::SystemFileCache | Self::StandbyList => CleanRisk::Medium,
            Self::ModifiedList | Self::ModifiedFileCache => CleanRisk::High,
        }
    }

    pub const fn summary_zh(self) -> &'static str {
        match self {
            Self::WorkingSet => {
                "清空全系统进程未锁定的活跃物理页（后台软件立刻释放，前台软件会按需重读）"
            }
            Self::SystemFileCache => {
                "缩减 Windows 内核文件系统缓存工作集，把缓存占用的物理内存归还系统"
            }
            Self::StandbyPriority0 => "仅清理最低优先级的闲置预读备用页，几乎零副作用，日常最推荐",
            Self::StandbyList => {
                "清空全部备用缓存页（等效 ISLC），可显著改善 Win10/11 大型游戏微卡顿与掉帧"
            }
            Self::CombineMemoryLists => {
                "Win10/11 内核扫描并去重多进程相同的物理页（写时复制），零换出、零硬盘写入"
            }
            Self::RegistryCache => "通知内核同步并释放脏注册表 Hive 缓存页（Win8.1+，低开销）",
            Self::ModifiedList => {
                "将内存中的已修改脏页强制刷写到页面文件或磁盘，释放彻底但可能引起 1 秒磁盘波动"
            }
            Self::ModifiedFileCache => {
                "对所有本地固定磁盘卷执行 FlushFileBuffers 落盘同步，游戏进行中不建议勾选"
            }
        }
    }

    pub const fn tooltip_zh(self) -> &'static str {
        match self {
            Self::WorkingSet => {
                "调用 NtSetSystemInformation(SystemMemoryListInformation, MemoryEmptyWorkingSets)。将所有用户与系统进程的非锁定工作集页移出物理内存，降占用最直观；游戏进行中勾选可能让游戏短暂重读热页。"
            }
            Self::SystemFileCache => {
                "调用 NtSetSystemInformation(SystemFileCacheInformation) 重置系统文件缓存上下限为 -1，迫使内核回收文件缓存工作集。"
            }
            Self::StandbyPriority0 => {
                "调用 MemoryPurgeLowPriorityStandbyList，只清空优先级为 0 的最低频备用缓存，保留高频预读页，对前台流畅度几乎无影响。"
            }
            Self::StandbyList => {
                "调用 MemoryPurgeStandbyList 清空全部备用列表。Windows 10/11 长时间运行后备用列表占满剩余内存常引发游戏 1% Low 帧骤降，勾选此项可根治（原理与 ISLC 相同）。"
            }
            Self::CombineMemoryLists => {
                "调用 SystemCombinePhysicalMemoryInformation（Win10+）。内核将内容完全一致的物理页合并为只读共享页（Copy-on-Write），真正无损省内存且不写硬盘。"
            }
            Self::RegistryCache => {
                "调用 SystemRegistryReconciliationInformation（Win8.1+），同步并释放注册表脏映射页，开销极低。"
            }
            Self::ModifiedList => {
                "调用 MemoryFlushModifiedList 将已修改列表中的脏页强制刷写进页面文件/文件后转为可用内存。释放最彻底，但瞬时磁盘 IO 较高。"
            }
            Self::ModifiedFileCache => {
                "遍历所有本地固定磁盘卷并调用 FlushFileBuffers，将文件系统脏缓冲写回磁盘。仅建议在深度整理时使用。"
            }
        }
    }
}

/// Real-time system memory breakdown (physical RAM, commit/pagefile, system cache, kernel pools).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemorySnapshot {
    pub phys_total: u64,
    pub phys_avail: u64,
    pub phys_used: u64,
    pub phys_load_pct: u32,
    pub commit_total: u64,
    pub commit_limit: u64,
    pub commit_load_pct: u32,
    pub system_cache: u64,
    pub kernel_paged: u64,
    pub kernel_nonpaged: u64,
    pub page_size: u64,
}

/// Outcome of a single cleaned kernel region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionCleanOutcome {
    pub region: MemoryRegion,
    pub ok: bool,
    pub detail: String,
}

/// Full report of a kernel memory clean pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryCleanReport {
    pub timestamp: String,
    pub mask: u32,
    pub before: MemorySnapshot,
    pub after: MemorySnapshot,
    /// Physical RAM freed (`after.phys_avail.saturating_sub(before.phys_avail)`).
    pub freed_bytes: u64,
    /// Number of 4 KB pages merged by `CombineMemoryLists` (if enabled).
    pub pages_combined: u64,
    pub page_size: u64,
    pub outcomes: Vec<RegionCleanOutcome>,
}

impl MemoryCleanReport {
    pub fn combined_bytes(&self) -> u64 {
        self.pages_combined.saturating_mul(self.page_size.max(4096))
    }

    pub fn succeeded_count(&self) -> usize {
        self.outcomes.iter().filter(|o| o.ok).count()
    }
}

fn enable_privilege(name: &str) -> bool {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: GetCurrentProcess returns a valid pseudo-handle; token out-ptr is valid.
    let ok = unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
    };
    if ok == 0 {
        return false;
    }
    let mut luid = LUID {
        LowPart: 0,
        HighPart: 0,
    };
    // SAFETY: wide is NUL-terminated.
    let found = unsafe { LookupPrivilegeValueW(std::ptr::null(), wide.as_ptr(), &mut luid) };
    let mut result = false;
    if found != 0 {
        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // SAFETY: tp is valid for 1 privilege entry.
        let adjusted = unsafe {
            AdjustTokenPrivileges(
                token,
                0,
                &tp as *const TOKEN_PRIVILEGES,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        // SAFETY: plain Win32 GetLastError.
        result = adjusted != 0 && unsafe { GetLastError() } == 0;
    }
    // SAFETY: token opened above.
    unsafe { CloseHandle(token) };
    result
}

/// Query comprehensive live physical RAM, commit/pagefile, system file cache,
/// and kernel pool telemetry via `GlobalMemoryStatusEx` + `GetPerformanceInfo`.
pub fn query_memory_snapshot() -> MemorySnapshot {
    let mut ms = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: dwLength initialized as required.
    let ms_ok = unsafe { GlobalMemoryStatusEx(&mut ms) } != 0;

    let mut pi = PERFORMANCE_INFORMATION {
        cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
        ..Default::default()
    };
    // SAFETY: cb initialized as required.
    let pi_ok = unsafe { GetPerformanceInfo(&mut pi, pi.cb) } != 0;

    let page_size = if pi_ok && pi.PageSize > 0 {
        pi.PageSize as u64
    } else {
        4096
    };

    let (phys_total, phys_avail, phys_load_pct) = if ms_ok {
        (ms.ullTotalPhys, ms.ullAvailPhys, ms.dwMemoryLoad)
    } else if pi_ok {
        let tot = (pi.PhysicalTotal as u64).saturating_mul(page_size);
        let av = (pi.PhysicalAvailable as u64).saturating_mul(page_size);
        let pct = if tot > 0 {
            ((tot.saturating_sub(av) as f64 / tot as f64) * 100.0).round() as u32
        } else {
            0
        };
        (tot, av, pct)
    } else {
        (0, 0, 0)
    };
    let phys_used = phys_total.saturating_sub(phys_avail);

    let (commit_total, commit_limit, system_cache, kernel_paged, kernel_nonpaged) = if pi_ok {
        (
            (pi.CommitTotal as u64).saturating_mul(page_size),
            (pi.CommitLimit as u64).saturating_mul(page_size),
            (pi.SystemCache as u64).saturating_mul(page_size),
            (pi.KernelPaged as u64).saturating_mul(page_size),
            (pi.KernelNonpaged as u64).saturating_mul(page_size),
        )
    } else if ms_ok {
        let limit = ms.ullTotalPageFile;
        let used = ms.ullTotalPageFile.saturating_sub(ms.ullAvailPageFile);
        (used, limit, 0, 0, 0)
    } else {
        (0, 0, 0, 0, 0)
    };

    let commit_load_pct = if commit_limit > 0 {
        ((commit_total as f64 / commit_limit as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u32
    } else {
        0
    };

    MemorySnapshot {
        phys_total,
        phys_avail,
        phys_used,
        phys_load_pct,
        commit_total,
        commit_limit,
        commit_load_pct,
        system_cache,
        kernel_paged,
        kernel_nonpaged,
        page_size,
    }
}

fn nt_memory_list_command(cmd: u32) -> Result<(), i32> {
    // SAFETY: SystemMemoryListInformation takes a 4-byte command enum.
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            &cmd as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        )
    };
    if status == 0 { Ok(()) } else { Err(status) }
}

fn flush_system_file_cache() -> Result<(), i32> {
    let info = SystemFileCacheInformation {
        minimum_working_set: usize::MAX,
        maximum_working_set: usize::MAX,
        ..Default::default()
    };
    // SAFETY: valid SYSTEM_FILECACHE_INFORMATION struct sized for this architecture.
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_FILE_CACHE_INFORMATION,
            &info as *const SystemFileCacheInformation as *const c_void,
            size_of::<SystemFileCacheInformation>() as u32,
        )
    };
    if status == 0 { Ok(()) } else { Err(status) }
}

fn combine_physical_memory() -> Result<u64, i32> {
    let mut info = MemoryCombineInformationEx::default();
    // SAFETY: valid zero-initialized MEMORY_COMBINE_INFORMATION_EX struct.
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION,
            &mut info as *mut MemoryCombineInformationEx as *const c_void,
            size_of::<MemoryCombineInformationEx>() as u32,
        )
    };
    if status == 0 {
        Ok(info.pages_combined as u64)
    } else {
        Err(status)
    }
}

fn reconcile_registry_cache() -> Result<(), i32> {
    // SAFETY: SystemRegistryReconciliationInformation takes NULL, 0.
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_REGISTRY_RECONCILIATION_INFORMATION,
            std::ptr::null(),
            0,
        )
    };
    if status == 0 { Ok(()) } else { Err(status) }
}

fn flush_fixed_volumes() -> (usize, usize) {
    // SAFETY: plain kernel32 bitmask query.
    let mask = unsafe { GetLogicalDrives() };
    let mut flushed = 0usize;
    let mut total = 0usize;
    for bit in 0..26u8 {
        if (mask & (1u32 << bit)) == 0 {
            continue;
        }
        let letter = (b'A' + bit) as char;
        let root_w: Vec<u16> = format!("{letter}:\\\0").encode_utf16().collect();
        // SAFETY: NUL-terminated root path.
        if unsafe { GetDriveTypeW(root_w.as_ptr()) } != DRIVE_FIXED {
            continue;
        }
        total += 1;
        let vol_w: Vec<u16> = format!("\\\\.\\{letter}:\0").encode_utf16().collect();
        // SAFETY: valid NUL-terminated volume device path.
        let handle = unsafe {
            CreateFileW(
                vol_w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE && !handle.is_null() {
            // SAFETY: valid volume handle opened above.
            let ok = unsafe { FlushFileBuffers(handle) } != 0;
            // SAFETY: close opened handle.
            unsafe { CloseHandle(handle) };
            if ok {
                flushed += 1;
            }
        }
    }
    (flushed, total)
}

fn fmt_ntstatus(st: i32) -> String {
    format!("NTSTATUS 0x{:08X}", st as u32)
}

/// Execute Mem Reduct kernel memory cleaning for all selected bitmask regions.
///
/// Follows Mem Reduct's exact optimal execution order:
/// 1. Working Set (`MemoryEmptyWorkingSets`)
/// 2. System File Cache (`SystemFileCacheInformation`)
/// 3. Modified File Cache (`FlushFileBuffers` on fixed volumes)
/// 4. Modified Page List (`MemoryFlushModifiedList`)
/// 5. Standby List Priority 0 (`MemoryPurgeLowPriorityStandbyList`)
/// 6. Standby List (`MemoryPurgeStandbyList`)
/// 7. Registry Cache (`SystemRegistryReconciliationInformation`)
/// 8. Combine Memory Lists (`SystemCombinePhysicalMemoryInformation`)
pub fn clean_memory(mask: u32) -> MemoryCleanReport {
    let _ = enable_privilege("SeProfileSingleProcessPrivilege");
    let _ = enable_privilege("SeIncreaseQuotaPrivilege");

    let before = query_memory_snapshot();
    let mut outcomes = Vec::new();
    let mut pages_combined = 0u64;

    if (mask & REDUCT_WORKING_SET) != 0 {
        match nt_memory_list_command(MEMORY_EMPTY_WORKING_SETS) {
            Ok(()) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::WorkingSet,
                ok: true,
                detail: "已完成".into(),
            }),
            Err(st) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::WorkingSet,
                ok: false,
                detail: fmt_ntstatus(st),
            }),
        }
    }

    if (mask & REDUCT_SYSTEM_FILE_CACHE) != 0 {
        match flush_system_file_cache() {
            Ok(()) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::SystemFileCache,
                ok: true,
                detail: "已完成".into(),
            }),
            Err(st) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::SystemFileCache,
                ok: false,
                detail: fmt_ntstatus(st),
            }),
        }
    }

    if (mask & REDUCT_MODIFIED_FILE_CACHE) != 0 {
        let (flushed, total) = flush_fixed_volumes();
        outcomes.push(RegionCleanOutcome {
            region: MemoryRegion::ModifiedFileCache,
            ok: flushed > 0 || total == 0,
            detail: format!("已刷盘 {flushed}/{total} 卷"),
        });
    }

    if (mask & REDUCT_MODIFIED_LIST) != 0 {
        match nt_memory_list_command(MEMORY_FLUSH_MODIFIED_LIST) {
            Ok(()) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::ModifiedList,
                ok: true,
                detail: "已完成".into(),
            }),
            Err(st) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::ModifiedList,
                ok: false,
                detail: fmt_ntstatus(st),
            }),
        }
    }

    if (mask & REDUCT_STANDBY_PRIORITY0_LIST) != 0 {
        match nt_memory_list_command(MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST) {
            Ok(()) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::StandbyPriority0,
                ok: true,
                detail: "已完成".into(),
            }),
            Err(st) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::StandbyPriority0,
                ok: false,
                detail: fmt_ntstatus(st),
            }),
        }
    }

    if (mask & REDUCT_STANDBY_LIST) != 0 {
        match nt_memory_list_command(MEMORY_PURGE_STANDBY_LIST) {
            Ok(()) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::StandbyList,
                ok: true,
                detail: "已完成".into(),
            }),
            Err(st) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::StandbyList,
                ok: false,
                detail: fmt_ntstatus(st),
            }),
        }
    }

    if (mask & REDUCT_REGISTRY_CACHE) != 0 {
        match reconcile_registry_cache() {
            Ok(()) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::RegistryCache,
                ok: true,
                detail: "已完成".into(),
            }),
            Err(st) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::RegistryCache,
                ok: false,
                detail: fmt_ntstatus(st),
            }),
        }
    }

    if (mask & REDUCT_COMBINE_MEMORY_LISTS) != 0 {
        match combine_physical_memory() {
            Ok(pages) => {
                pages_combined = pages;
                let mb =
                    (pages.saturating_mul(before.page_size.max(4096))) as f64 / (1024.0 * 1024.0);
                outcomes.push(RegionCleanOutcome {
                    region: MemoryRegion::CombineMemoryLists,
                    ok: true,
                    detail: format!("合并 {pages} 页（{mb:.1} MB）"),
                });
            }
            Err(st) => outcomes.push(RegionCleanOutcome {
                region: MemoryRegion::CombineMemoryLists,
                ok: false,
                detail: fmt_ntstatus(st),
            }),
        }
    }

    let after = query_memory_snapshot();
    let freed_bytes = after.phys_avail.saturating_sub(before.phys_avail);

    MemoryCleanReport {
        timestamp: crate::local_time_string(),
        mask,
        before,
        after,
        freed_bytes,
        pages_combined,
        page_size: after.page_size.max(4096),
        outcomes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nt_struct_layouts_match_x64_abi() {
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(size_of::<SystemFileCacheInformation>(), 64);
            assert_eq!(size_of::<MemoryCombineInformationEx>(), 24);
        }
    }

    #[test]
    fn memory_snapshot_reads_live_system_counters() {
        let snap = query_memory_snapshot();
        assert!(snap.phys_total > 0);
        assert!(snap.commit_limit >= snap.phys_total);
        assert!(snap.page_size >= 4096);
        assert!(snap.phys_load_pct <= 100);
    }

    #[test]
    fn preset_masks_are_distinct_and_complete() {
        assert_eq!(PRESET_DEEP, 0xFF);
        assert_eq!(PRESET_GAMING & REDUCT_WORKING_SET, 0);
        assert_ne!(PRESET_GAMING & REDUCT_STANDBY_LIST, 0);
        assert_ne!(PRESET_BALANCED & REDUCT_COMBINE_MEMORY_LISTS, 0);
        let union = MemoryRegion::ALL.iter().fold(0u32, |acc, r| acc | r.bit());
        assert_eq!(union, 0xFF);
    }
}
