//! Pure user-mode deep hardware telemetry (zero kernel drivers, zero anti-cheat risk):
//! - Native x86_64 `CPUID` (vendor, family/model/stepping, full instruction sets,
//!   exact L1d/L1i/L2/L3 cache sizes & associativity)
//! - Native `powrprof.dll::CallNtPowerInformation(ProcessorInformation)` live per-core CPU MHz
//! - Native `kernel32.dll::GetSystemFirmwareTable('RSMB')` raw SMBIOS table parser
//!   (BIOS, Baseboard, CPU socket/voltage/ext-clock, Memory DIMM voltages & specs)
//! - Native `cfgmgr32.dll` universal PCIe current/max link generation & lane width (any GPU)
//! - Dynamic `nvml.dll` (NVIDIA driver built-in) live GPU clocks, temp, fan, power, VRAM, VBIOS, CUDA CC
//! - Native `DeviceIoControl(IOCTL_STORAGE_QUERY_PROPERTY)` NVMe SMART / Health Log Page 0x02
//!   (live temp, wear %, spare %, TB read/written, power-on hours, unsafe shutdowns)

use std::ffi::{CStr, c_char, c_void};
use std::mem::size_of;
use std::ptr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, FreeLibrary, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

// =============================================================================
// 1. Native x86_64 CPUID + Live Per-Core Frequency
// =============================================================================

#[derive(Clone, Debug, Default)]
pub struct NativeCpuInfo {
    pub vendor: String,
    pub brand_string: String,
    pub family: u32,
    pub model: u32,
    pub stepping: u32,
    pub instructions: Vec<String>,
    pub l1d_kb: u32,
    pub l1i_kb: u32,
    pub l2_kb: u32,
    pub l3_kb: u32,
    pub l1d_ways: u32,
    pub l2_ways: u32,
    pub l3_ways: u32,
    pub core_freqs_mhz: Vec<u32>,
    pub current_mhz: u32,
    pub max_mhz: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessorPowerInfo {
    number: u32,
    max_mhz: u32,
    current_mhz: u32,
    mhz_limit: u32,
    max_idle_state: u32,
    current_idle_state: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PdhFmtCounterValue {
    c_status: u32,
    _pad: u32,
    double_value: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PdhFmtCounterValueItemW {
    sz_name: *const u16,
    fmt_value: PdhFmtCounterValue,
}

type PdhOpenQueryFn = unsafe extern "system" fn(*const u16, usize, *mut *mut c_void) -> u32;
type PdhAddEnglishCounterFn =
    unsafe extern "system" fn(*mut c_void, *const u16, usize, *mut *mut c_void) -> u32;
type PdhCollectQueryDataFn = unsafe extern "system" fn(*mut c_void) -> u32;
type PdhGetFormattedCounterArrayFn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *mut u32,
    *mut u32,
    *mut PdhFmtCounterValueItemW,
) -> u32;
type PdhCloseQueryFn = unsafe extern "system" fn(*mut c_void) -> u32;

struct PdhCpuSampler {
    query: *mut c_void,
    perf_counter: *mut c_void,
    collect: PdhCollectQueryDataFn,
    get_array: PdhGetFormattedCounterArrayFn,
    last_collect: Instant,
}

// SAFETY: `PdhCpuSampler` is exclusively stored inside a global `Mutex`, so all
// PDH query/collect calls are strictly serialized across threads.
unsafe impl Send for PdhCpuSampler {}

impl PdhCpuSampler {
    fn open() -> Option<Self> {
        let dll: Vec<u16> = "pdh.dll\0".encode_utf16().collect();
        // SAFETY: `pdh.dll` is a standard Windows inbox DLL kept loaded for process lifetime.
        let hmod = unsafe { LoadLibraryW(dll.as_ptr()) };
        if hmod.is_null() {
            return None;
        }
        unsafe {
            let p_open = GetProcAddress(hmod, c"PdhOpenQueryW".as_ptr().cast::<u8>())?;
            let p_add = GetProcAddress(hmod, c"PdhAddEnglishCounterW".as_ptr().cast::<u8>())?;
            let p_collect = GetProcAddress(hmod, c"PdhCollectQueryData".as_ptr().cast::<u8>())?;
            let p_arr =
                GetProcAddress(hmod, c"PdhGetFormattedCounterArrayW".as_ptr().cast::<u8>())?;
            let p_close = GetProcAddress(hmod, c"PdhCloseQuery".as_ptr().cast::<u8>())?;

            let open_query: PdhOpenQueryFn = std::mem::transmute(p_open);
            let add_counter: PdhAddEnglishCounterFn = std::mem::transmute(p_add);
            let collect: PdhCollectQueryDataFn = std::mem::transmute(p_collect);
            let get_array: PdhGetFormattedCounterArrayFn = std::mem::transmute(p_arr);
            let close_query: PdhCloseQueryFn = std::mem::transmute(p_close);

            let mut query: *mut c_void = ptr::null_mut();
            if open_query(ptr::null(), 0, &mut query) != 0 || query.is_null() {
                return None;
            }
            let path: Vec<u16> = "\\Processor Information(*)\\% Processor Performance\0"
                .encode_utf16()
                .collect();
            let mut counter: *mut c_void = ptr::null_mut();
            if add_counter(query, path.as_ptr(), 0, &mut counter) != 0 || counter.is_null() {
                close_query(query);
                return None;
            }
            // Rate counters need two samples; prime once on first init so initial UI shows live Turbo MHz.
            if collect(query) != 0 {
                close_query(query);
                return None;
            }
            std::thread::sleep(Duration::from_millis(80));
            let _ = collect(query);
            Some(Self {
                query,
                perf_counter: counter,
                collect,
                get_array,
                last_collect: Instant::now(),
            })
        }
    }

    fn sample(&mut self, base_freqs: &[u32], nominal_max_mhz: u32) -> Option<(u32, Vec<u32>)> {
        const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
        const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
        const PDH_MORE_DATA: u32 = 0x8000_07D2;
        const PDH_CSTATUS_VALID_DATA: u32 = 0;
        const PDH_CSTATUS_NEW_DATA: u32 = 1;

        if self.last_collect.elapsed() >= Duration::from_millis(200) {
            // SAFETY: serialized by mutex; valid query handle.
            let st = unsafe { (self.collect)(self.query) };
            if st != 0 {
                return None;
            }
            self.last_collect = Instant::now();
        }

        let fmt = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
        let mut buf_size: u32 = 0;
        let mut item_count: u32 = 0;
        // SAFETY: probe buffer size with null output pointer.
        let st = unsafe {
            (self.get_array)(
                self.perf_counter,
                fmt,
                &mut buf_size,
                &mut item_count,
                ptr::null_mut(),
            )
        };
        if (st != PDH_MORE_DATA && st != 0) || buf_size == 0 || item_count == 0 {
            return None;
        }
        // Align buffer to 8 bytes for `PdhFmtCounterValueItemW`.
        let mut aligned = vec![0u64; (buf_size as usize).div_ceil(8)];
        let mut actual_sz = (aligned.len() * 8) as u32;
        let mut actual_cnt: u32 = 0;
        // SAFETY: properly aligned buffer of `actual_sz` bytes.
        let st2 = unsafe {
            (self.get_array)(
                self.perf_counter,
                fmt,
                &mut actual_sz,
                &mut actual_cnt,
                aligned.as_mut_ptr().cast::<PdhFmtCounterValueItemW>(),
            )
        };
        if st2 != 0 || actual_cnt == 0 {
            return None;
        }

        let items = unsafe {
            std::slice::from_raw_parts(
                aligned.as_ptr().cast::<PdhFmtCounterValueItemW>(),
                actual_cnt as usize,
            )
        };
        let mut total_pct: Option<f64> = None;
        let mut per_core: Vec<((u32, u32), f64)> = Vec::new();
        for item in items {
            let cs = item.fmt_value.c_status;
            if cs != PDH_CSTATUS_VALID_DATA && cs != PDH_CSTATUS_NEW_DATA {
                continue;
            }
            let pct = item.fmt_value.double_value;
            if !pct.is_finite() || pct <= 0.0 || item.sz_name.is_null() {
                continue;
            }
            let name = unsafe {
                let mut len = 0usize;
                while len < 128 && *item.sz_name.add(len) != 0 {
                    len += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(item.sz_name, len))
            };
            if name.eq_ignore_ascii_case("_Total") {
                total_pct = Some(pct);
            } else if let Some((g_str, c_str)) = name.split_once(',')
                && let (Ok(g), Ok(c)) = (g_str.trim().parse::<u32>(), c_str.trim().parse::<u32>())
            {
                per_core.push(((g, c), pct));
            }
        }
        if per_core.is_empty() {
            return None;
        }
        per_core.sort_by_key(|&(gc, _)| gc);
        let freqs: Vec<u32> = per_core
            .iter()
            .enumerate()
            .map(|(idx, &(_, pct))| {
                let base = base_freqs
                    .get(idx)
                    .copied()
                    .filter(|&m| m > 0)
                    .unwrap_or(nominal_max_mhz);
                ((base as f64) * (pct / 100.0))
                    .round()
                    .clamp(100.0, 12000.0) as u32
            })
            .collect();
        let cur_mhz = if let Some(tp) = total_pct {
            ((nominal_max_mhz as f64) * (tp / 100.0))
                .round()
                .clamp(100.0, 12000.0) as u32
        } else {
            let sum: u64 = freqs.iter().map(|&v| v as u64).sum();
            (sum / freqs.len().max(1) as u64) as u32
        };
        Some((cur_mhz, freqs))
    }
}

/// Live per-core and aggregate CPU frequency via Windows PDH hardware
/// APERF/MPERF (`\Processor Information(*)\% Processor Performance`) combined
/// with nominal base clocks from `powrprof.dll::CallNtPowerInformation`.
pub fn query_cpu_live_freqs() -> (u32, u32, Vec<u32>) {
    #[link(name = "powrprof")]
    unsafe extern "system" {
        fn CallNtPowerInformation(
            information_level: i32,
            input_buffer: *const c_void,
            input_buffer_length: u32,
            output_buffer: *mut c_void,
            output_buffer_length: u32,
        ) -> i32;
    }
    const PROCESSOR_INFORMATION: i32 = 11;
    let count = crate::active_processor_count().clamp(1, 256) as usize;
    let mut infos = vec![ProcessorPowerInfo::default(); count];
    let bytes = (count * size_of::<ProcessorPowerInfo>()) as u32;
    // SAFETY: valid mutable output buffer sized for `count` ProcessorPowerInfo structs.
    let status = unsafe {
        CallNtPowerInformation(
            PROCESSOR_INFORMATION,
            ptr::null(),
            0,
            infos.as_mut_ptr().cast::<c_void>(),
            bytes,
        )
    };
    if status != 0 {
        return (0, 0, Vec::new());
    }
    let base_freqs: Vec<u32> = infos.iter().map(|i| i.max_mhz).collect();
    let max_mhz = base_freqs.iter().copied().max().unwrap_or(0);

    static PDH_SAMPLER: OnceLock<Mutex<Option<PdhCpuSampler>>> = OnceLock::new();
    let cell = PDH_SAMPLER.get_or_init(|| Mutex::new(PdhCpuSampler::open()));
    if max_mhz > 0
        && let Ok(mut guard) = cell.lock()
        && let Some(sampler) = guard.as_mut()
        && let Some((live_cur, live_cores)) = sampler.sample(&base_freqs, max_mhz)
    {
        return (live_cur, max_mhz, live_cores);
    }

    let freqs: Vec<u32> = infos.iter().map(|i| i.current_mhz).collect();
    let cur_max = freqs.iter().copied().max().unwrap_or(0);
    (cur_max, max_mhz, freqs)
}

#[cfg(target_arch = "x86_64")]
pub fn probe_cpu_native() -> NativeCpuInfo {
    use core::arch::x86_64::__cpuid_count;

    let mut info = NativeCpuInfo::default();
    let leaf0 = __cpuid_count(0, 0);
    let max_std = leaf0.eax;
    let mut vendor_bytes = [0u8; 12];
    vendor_bytes[0..4].copy_from_slice(&leaf0.ebx.to_le_bytes());
    vendor_bytes[4..8].copy_from_slice(&leaf0.edx.to_le_bytes());
    vendor_bytes[8..12].copy_from_slice(&leaf0.ecx.to_le_bytes());
    info.vendor = String::from_utf8_lossy(&vendor_bytes).trim().to_string();

    // Extended brand string (0x8000_0002..=0x8000_0004)
    let ext0 = __cpuid_count(0x8000_0000, 0);
    let max_ext = ext0.eax;
    if max_ext >= 0x8000_0004 {
        let mut brand = [0u8; 48];
        for (i, leaf) in [0x8000_0002u32, 0x8000_0003, 0x8000_0004]
            .iter()
            .enumerate()
        {
            let r = __cpuid_count(*leaf, 0);
            let off = i * 16;
            brand[off..off + 4].copy_from_slice(&r.eax.to_le_bytes());
            brand[off + 4..off + 8].copy_from_slice(&r.ebx.to_le_bytes());
            brand[off + 8..off + 12].copy_from_slice(&r.ecx.to_le_bytes());
            brand[off + 12..off + 16].copy_from_slice(&r.edx.to_le_bytes());
        }
        let nul = brand.iter().position(|&b| b == 0).unwrap_or(brand.len());
        info.brand_string = String::from_utf8_lossy(&brand[..nul]).trim().to_string();
    }

    // Leaf 1: Family / Model / Stepping & baseline instruction sets
    if max_std >= 1 {
        let l1 = __cpuid_count(1, 0);
        let stepping = l1.eax & 0xF;
        let base_model = (l1.eax >> 4) & 0xF;
        let base_family = (l1.eax >> 8) & 0xF;
        let ext_model = (l1.eax >> 16) & 0xF;
        let ext_family = (l1.eax >> 20) & 0xFF;
        info.stepping = stepping;
        info.family = if base_family == 0xF {
            base_family + ext_family
        } else {
            base_family
        };
        info.model = if base_family == 0x6 || base_family == 0xF {
            (ext_model << 4) | base_model
        } else {
            base_model
        };

        let mut add = |cond: bool, name: &str| {
            if cond {
                info.instructions.push(name.to_string());
            }
        };
        add((l1.edx & (1 << 23)) != 0, "MMX");
        add((l1.edx & (1 << 25)) != 0, "SSE");
        add((l1.edx & (1 << 26)) != 0, "SSE2");
        add((l1.ecx & (1 << 0)) != 0, "SSE3");
        add((l1.ecx & (1 << 9)) != 0, "SSSE3");
        add((l1.ecx & (1 << 19)) != 0, "SSE4.1");
        add((l1.ecx & (1 << 20)) != 0, "SSE4.2");
        add((l1.ecx & (1 << 23)) != 0, "POPCNT");
        add((l1.ecx & (1 << 25)) != 0, "AES-NI");
        add((l1.ecx & (1 << 28)) != 0, "AVX");
        add((l1.ecx & (1 << 12)) != 0, "FMA3");
        add((l1.ecx & (1 << 29)) != 0, "F16C");
        add((l1.ecx & (1 << 30)) != 0, "RDRAND");
        add((l1.ecx & (1 << 5)) != 0, "VT-x");
    }

    // Leaf 7, subleaf 0: Extended features (AVX2, AVX-512, BMI, SHA, RDSEED)
    if max_std >= 7 {
        let l7 = __cpuid_count(7, 0);
        let mut add = |cond: bool, name: &str| {
            if cond {
                info.instructions.push(name.to_string());
            }
        };
        add((l7.ebx & (1 << 3)) != 0, "BMI1");
        add((l7.ebx & (1 << 5)) != 0, "AVX2");
        add((l7.ebx & (1 << 8)) != 0, "BMI2");
        add((l7.ebx & (1 << 16)) != 0, "AVX-512F");
        add((l7.ebx & (1 << 17)) != 0, "AVX-512DQ");
        add((l7.ebx & (1 << 30)) != 0, "AVX-512BW");
        add((l7.ebx & (1 << 31)) != 0, "AVX-512VL");
        add((l7.ebx & (1 << 18)) != 0, "RDSEED");
        add((l7.ebx & (1 << 29)) != 0, "SHA");
        add((l7.ecx & (1 << 1)) != 0, "AVX-512VBMI");
        add((l7.ecx & (1 << 11)) != 0, "AVX-512VNNI");
    }

    // Extended leaf 0x8000_0001: x86-64 / AMD-V / SSE4A
    if max_ext >= 0x8000_0001 {
        let le1 = __cpuid_count(0x8000_0001, 0);
        if (le1.edx & (1 << 29)) != 0 {
            info.instructions.push("x86-64".to_string());
        }
        if (le1.ecx & (1 << 2)) != 0 {
            info.instructions.push("AMD-V".to_string());
        }
        if (le1.ecx & (1 << 6)) != 0 {
            info.instructions.push("SSE4A".to_string());
        }
    }

    // Deterministic Cache Parameters: Intel leaf 0x04 / AMD leaf 0x8000_001D
    let cache_leaf = if info.vendor == "AuthenticAMD" && max_ext >= 0x8000_001D {
        Some(0x8000_001Du32)
    } else if max_std >= 4 {
        Some(4u32)
    } else {
        None
    };
    if let Some(leaf) = cache_leaf {
        for sub in 0..16u32 {
            let r = __cpuid_count(leaf, sub);
            let cache_type = r.eax & 0x1F;
            if cache_type == 0 {
                break;
            }
            let level = (r.eax >> 5) & 0x7;
            let ways = ((r.ebx >> 22) & 0x3FF) + 1;
            let partitions = ((r.ebx >> 12) & 0x3FF) + 1;
            let line_size = (r.ebx & 0xFFF) + 1;
            let sets = r.ecx + 1;
            let kb =
                (ways as u64 * partitions as u64 * line_size as u64 * sets as u64 / 1024) as u32;
            match (level, cache_type) {
                (1, 1) => {
                    info.l1d_kb = kb;
                    info.l1d_ways = ways;
                }
                (1, 2) => {
                    info.l1i_kb = kb;
                }
                (2, _) => {
                    info.l2_kb = kb;
                    info.l2_ways = ways;
                }
                (3, _) => {
                    info.l3_kb = kb;
                    info.l3_ways = ways;
                }
                _ => {}
            }
        }
    }

    let (cur, max_f, freqs) = query_cpu_live_freqs();
    info.current_mhz = cur;
    info.max_mhz = max_f;
    info.core_freqs_mhz = freqs;
    info
}

#[cfg(not(target_arch = "x86_64"))]
pub fn probe_cpu_native() -> NativeCpuInfo {
    let mut info = NativeCpuInfo::default();
    let (cur, max_f, freqs) = query_cpu_live_freqs();
    info.current_mhz = cur;
    info.max_mhz = max_f;
    info.core_freqs_mhz = freqs;
    info
}

// =============================================================================
// 2. Native Raw SMBIOS Parser (`GetSystemFirmwareTable('RSMB')`)
// =============================================================================

#[derive(Clone, Debug, Default)]
pub struct NativeSmbiosDimm {
    pub slot: String,
    pub bank: String,
    pub manufacturer: String,
    pub part_number: String,
    pub serial: String,
    pub size_mb: u64,
    pub smbios_mem_type: u32,
    pub form_factor: u32,
    pub base_speed_mhz: u32,
    pub configured_speed_mhz: u32,
    pub min_voltage_mv: u32,
    pub max_voltage_mv: u32,
    pub configured_voltage_mv: u32,
    pub data_width: u32,
    pub total_width: u32,
}

#[derive(Clone, Debug, Default)]
pub struct NativeSmbiosInfo {
    pub smbios_version: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub board_manufacturer: String,
    pub board_product: String,
    pub board_version: String,
    pub board_serial: String,
    pub cpu_socket: String,
    pub cpu_ext_clock_mhz: u32,
    pub cpu_max_speed_mhz: u32,
    pub cpu_voltage_v: f32,
    pub total_mem_slots: u32,
    pub max_mem_capacity_gb: u64,
    pub dimms: Vec<NativeSmbiosDimm>,
}

fn smbios_str(strings: &[&str], idx: u8) -> String {
    if idx == 0 {
        return String::new();
    }
    strings
        .get((idx - 1) as usize)
        .copied()
        .unwrap_or("")
        .trim()
        .to_string()
}

fn rd_u16(b: &[u8], off: usize) -> u16 {
    b.get(off..off + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .unwrap_or(0)
}

fn rd_u32(b: &[u8], off: usize) -> u32 {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .unwrap_or(0)
}

fn rd_u64(b: &[u8], off: usize) -> u64 {
    b.get(off..off + 8)
        .map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
        .unwrap_or(0)
}

pub fn probe_smbios_native() -> NativeSmbiosInfo {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemFirmwareTable(
            firmware_table_provider_signature: u32,
            firmware_table_id: u32,
            p_firmware_table_buffer: *mut c_void,
            buffer_size: u32,
        ) -> u32;
    }
    const RSMB: u32 = u32::from_be_bytes(*b"RSMB");
    let mut out = NativeSmbiosInfo::default();
    // SAFETY: size query with null buffer and 0 length is documented Win32 usage.
    let needed = unsafe { GetSystemFirmwareTable(RSMB, 0, ptr::null_mut(), 0) };
    if !(8..=4 * 1024 * 1024).contains(&needed) {
        return out;
    }
    let mut raw = vec![0u8; needed as usize];
    // SAFETY: `raw` is sized to `needed`.
    let got = unsafe { GetSystemFirmwareTable(RSMB, 0, raw.as_mut_ptr().cast::<c_void>(), needed) };
    if got < 8 {
        return out;
    }
    let major = raw[1];
    let minor = raw[2];
    if major > 0 {
        out.smbios_version = format!("{major}.{minor}");
    }
    let table_len = rd_u32(&raw, 4) as usize;
    let table = match raw.get(8..8 + table_len.min(raw.len().saturating_sub(8))) {
        Some(t) => t,
        None => return out,
    };

    let mut pos = 0usize;
    while pos + 4 <= table.len() {
        let stype = table[pos];
        let slen = table[pos + 1] as usize;
        if slen < 4 || pos + slen > table.len() {
            break;
        }
        let body = &table[pos..pos + slen];
        // Parse NUL-terminated string table terminated by `\0\0`
        let mut s_pos = pos + slen;
        let mut strings: Vec<&str> = Vec::new();
        while s_pos < table.len() {
            if table[s_pos] == 0 {
                if strings.is_empty() && s_pos + 1 < table.len() && table[s_pos + 1] == 0 {
                    s_pos += 2;
                } else {
                    s_pos += 1;
                }
                break;
            }
            let start = s_pos;
            while s_pos < table.len() && table[s_pos] != 0 {
                s_pos += 1;
            }
            if let Ok(s) = std::str::from_utf8(&table[start..s_pos]) {
                strings.push(s);
            }
            if s_pos < table.len() {
                s_pos += 1; // skip single NUL
            }
        }
        pos = s_pos;
        if stype == 127 {
            break;
        }

        match stype {
            0 if slen >= 10 => {
                out.bios_vendor = smbios_str(&strings, body[4]);
                out.bios_version = smbios_str(&strings, body[5]);
                out.bios_date = smbios_str(&strings, body[8]);
            }
            2 if slen >= 8 => {
                out.board_manufacturer = smbios_str(&strings, body[4]);
                out.board_product = smbios_str(&strings, body[5]);
                out.board_version = smbios_str(&strings, body[6]);
                out.board_serial = smbios_str(&strings, body[7]);
            }
            4 if slen >= 26 => {
                let sock = smbios_str(&strings, body[4]);
                if out.cpu_socket.is_empty() && !sock.is_empty() {
                    out.cpu_socket = sock;
                }
                let volt_byte = body[0x11];
                if (volt_byte & 0x80) != 0 {
                    let v = (volt_byte & 0x7F) as f32 / 10.0;
                    if v > 0.2 && v < 3.0 {
                        out.cpu_voltage_v = v;
                    }
                }
                let ext_clk = rd_u16(body, 0x12) as u32;
                if ext_clk > 0 && out.cpu_ext_clock_mhz == 0 {
                    out.cpu_ext_clock_mhz = ext_clk;
                }
                let max_spd = rd_u16(body, 0x14) as u32;
                if max_spd > 0 && out.cpu_max_speed_mhz == 0 {
                    out.cpu_max_speed_mhz = max_spd;
                }
            }
            16 if slen >= 15 => {
                // Physical Memory Array
                if body[4] == 0x03 {
                    // System memory
                    let max_kb = rd_u32(body, 7) as u64;
                    let ext_bytes = if slen >= 23 { rd_u64(body, 15) } else { 0 };
                    let cap_gb = if max_kb == 0x8000_0000 && ext_bytes > 0 {
                        ext_bytes / (1024 * 1024 * 1024)
                    } else {
                        max_kb / (1024 * 1024)
                    };
                    out.max_mem_capacity_gb = out.max_mem_capacity_gb.saturating_add(cap_gb);
                    out.total_mem_slots =
                        out.total_mem_slots.saturating_add(rd_u16(body, 13) as u32);
                }
            }
            17 if slen >= 27 => {
                // Memory Device
                let raw_size = rd_u16(body, 12);
                if raw_size == 0 || raw_size == 0xFFFF {
                    continue;
                }
                let size_mb: u64 = if raw_size == 0x7FFF && slen >= 32 {
                    (rd_u32(body, 28) & 0x7FFF_FFFF) as u64
                } else if (raw_size & 0x8000) != 0 {
                    // Size in KB
                    ((raw_size & 0x7FFF) as u64) / 1024
                } else {
                    raw_size as u64
                };
                if size_mb == 0 {
                    continue;
                }
                let total_width = rd_u16(body, 8) as u32;
                let data_width = rd_u16(body, 10) as u32;
                let form_factor = body[14] as u32;
                let slot = smbios_str(&strings, body[16]);
                let bank = smbios_str(&strings, body[17]);
                let mem_type = body[18] as u32;
                let base_speed = rd_u16(body, 21) as u32;
                let manufacturer = smbios_str(&strings, body[23]);
                let serial = smbios_str(&strings, body[24]);
                let part_number = smbios_str(&strings, body[26]);
                let configured_speed = if slen >= 34 {
                    rd_u16(body, 32) as u32
                } else {
                    0
                };
                let min_v = if slen >= 36 {
                    rd_u16(body, 34) as u32
                } else {
                    0
                };
                let max_v = if slen >= 38 {
                    rd_u16(body, 36) as u32
                } else {
                    0
                };
                let cfg_v = if slen >= 40 {
                    rd_u16(body, 38) as u32
                } else {
                    0
                };
                out.dimms.push(NativeSmbiosDimm {
                    slot,
                    bank,
                    manufacturer,
                    part_number,
                    serial,
                    size_mb,
                    smbios_mem_type: mem_type,
                    form_factor,
                    base_speed_mhz: if base_speed == 0xFFFF { 0 } else { base_speed },
                    configured_speed_mhz: if configured_speed == 0xFFFF {
                        0
                    } else {
                        configured_speed
                    },
                    min_voltage_mv: if min_v == 0xFFFF { 0 } else { min_v },
                    max_voltage_mv: if max_v == 0xFFFF { 0 } else { max_v },
                    configured_voltage_mv: if cfg_v == 0xFFFF { 0 } else { cfg_v },
                    data_width: if data_width == 0xFFFF { 0 } else { data_width },
                    total_width: if total_width == 0xFFFF {
                        0
                    } else {
                        total_width
                    },
                });
            }
            _ => {}
        }
    }
    out
}

// =============================================================================
// 3. Universal PCIe Link Speed & Width (`cfgmgr32.dll` — works on ANY GPU!)
// =============================================================================

#[derive(Clone, Debug, Default)]
pub struct GpuPcieLink {
    pub current_gen: u32,
    pub current_width: u32,
    pub max_gen: u32,
    pub max_width: u32,
}

impl GpuPcieLink {
    pub fn format_label(&self) -> String {
        let gen_str = |g: u32| match g {
            1 => "1.1",
            2 => "2.0",
            3 => "3.0",
            4 => "4.0",
            5 => "5.0",
            6 => "6.0",
            _ => "?",
        };
        if self.max_gen > 0 && self.max_width > 0 && self.current_gen > 0 && self.current_width > 0
        {
            format!(
                "PCIe {} x{} @ {} x{}",
                gen_str(self.max_gen),
                self.max_width,
                gen_str(self.current_gen),
                self.current_width
            )
        } else if self.current_gen > 0 && self.current_width > 0 {
            format!("PCIe {} x{}", gen_str(self.current_gen), self.current_width)
        } else if self.max_gen > 0 && self.max_width > 0 {
            format!("PCIe {} x{}", gen_str(self.max_gen), self.max_width)
        } else {
            String::new()
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DevPropKey {
    fmtid: [u8; 16],
    pid: u32,
}

/// Query PCIe current/max link generation & lane width for any PCI device instance ID
/// (e.g. `PCI\VEN_10DE&DEV_2684&SUBSYS_...`) via `cfgmgr32.dll`.
pub fn probe_gpu_pcie_link(pnp_instance_id: &str) -> Option<GpuPcieLink> {
    #[link(name = "cfgmgr32")]
    unsafe extern "system" {
        fn CM_Locate_DevNodeW(
            pdn_dev_inst: *mut u32,
            p_device_id: *const u16,
            ul_flags: u32,
        ) -> u32;
        fn CM_Get_DevNode_PropertyW(
            dn_dev_inst: u32,
            property_key: *const DevPropKey,
            property_type: *mut u32,
            property_buffer: *mut u8,
            property_buffer_size: *mut u32,
            ul_flags: u32,
        ) -> u32;
    }
    // DEVPKEY_PciDevice_* GUID: {3ab22e31-8264-4b4e-9af5-a8d2d8e33e62}
    const PCI_DEV_GUID: [u8; 16] = [
        0x31, 0x2e, 0xb2, 0x3a, 0x64, 0x82, 0x4e, 0x4b, 0x9a, 0xf5, 0xa8, 0xd2, 0xd8, 0xe3, 0x3e,
        0x62,
    ];
    const DEVPKEY_CURRENT_SPEED: DevPropKey = DevPropKey {
        fmtid: PCI_DEV_GUID,
        pid: 9,
    };
    const DEVPKEY_CURRENT_WIDTH: DevPropKey = DevPropKey {
        fmtid: PCI_DEV_GUID,
        pid: 10,
    };
    const DEVPKEY_MAX_SPEED: DevPropKey = DevPropKey {
        fmtid: PCI_DEV_GUID,
        pid: 11,
    };
    const DEVPKEY_MAX_WIDTH: DevPropKey = DevPropKey {
        fmtid: PCI_DEV_GUID,
        pid: 12,
    };

    let trimmed = pnp_instance_id.trim();
    if !trimmed.to_ascii_uppercase().starts_with("PCI\\") {
        return None;
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
    let mut dev_inst: u32 = 0;
    // SAFETY: valid NUL-terminated UTF-16 device ID and out pointer.
    let cr = unsafe { CM_Locate_DevNodeW(&mut dev_inst, wide.as_ptr(), 0) };
    if cr != 0 || dev_inst == 0 {
        return None;
    }
    let read_u32_prop = |key: &DevPropKey| -> u32 {
        let mut ptype: u32 = 0;
        let mut val: u32 = 0;
        let mut sz: u32 = size_of::<u32>() as u32;
        // SAFETY: valid dev_inst, key, and 4-byte output buffer.
        let r = unsafe {
            CM_Get_DevNode_PropertyW(
                dev_inst,
                key,
                &mut ptype,
                (&mut val as *mut u32).cast::<u8>(),
                &mut sz,
                0,
            )
        };
        if r == 0 { val } else { 0 }
    };
    let link = GpuPcieLink {
        current_gen: read_u32_prop(&DEVPKEY_CURRENT_SPEED),
        current_width: read_u32_prop(&DEVPKEY_CURRENT_WIDTH),
        max_gen: read_u32_prop(&DEVPKEY_MAX_SPEED),
        max_width: read_u32_prop(&DEVPKEY_MAX_WIDTH),
    };
    if link.current_gen > 0 || link.max_gen > 0 || link.current_width > 0 || link.max_width > 0 {
        Some(link)
    } else {
        None
    }
}

// =============================================================================
// 4. Dynamic NVIDIA NVML Live GPU Telemetry (`nvml.dll` — zero external deps)
// =============================================================================

#[derive(Clone, Debug, Default)]
pub struct GpuLiveTelemetry {
    pub name: String,
    pub pci_vendor: String,
    pub pci_device: String,
    pub vbios: String,
    pub cuda_cc: String,
    pub graphics_clock_mhz: u32,
    pub max_graphics_clock_mhz: u32,
    pub mem_clock_mhz: u32,
    pub max_mem_clock_mhz: u32,
    pub temp_c: Option<u32>,
    pub fan_pct: Option<u32>,
    pub power_w: Option<f32>,
    pub power_limit_w: Option<f32>,
    pub gpu_util_pct: Option<u32>,
    pub mem_util_pct: Option<u32>,
    pub vram_used_mb: u64,
    pub vram_total_mb: u64,
    pub pcie: GpuPcieLink,
}

#[repr(C)]
struct NvmlPciInfo {
    bus_id_legacy: [u8; 16],
    domain: u32,
    bus: u32,
    device: u32,
    pci_device_id: u32,
    pci_sub_system_id: u32,
    bus_id: [u8; 32],
}

#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

unsafe fn load_nvml_module() -> *mut c_void {
    let candidates = [
        "nvml.dll".to_string(),
        format!(
            "{}\\NVIDIA Corporation\\NVSMI\\nvml.dll",
            std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())
        ),
    ];
    for c in candidates {
        let w: Vec<u16> = c.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: valid NUL-terminated UTF-16 path.
        let h = unsafe { LoadLibraryW(w.as_ptr()) };
        if !h.is_null() {
            return h;
        }
    }
    ptr::null_mut()
}

pub fn probe_nvidia_live() -> Vec<GpuLiveTelemetry> {
    let mut out = Vec::new();
    // SAFETY: dynamically loads NVIDIA's system `nvml.dll` if present and releases it before return.
    let hmod = unsafe { load_nvml_module() };
    if hmod.is_null() {
        return out;
    }

    macro_rules! sym {
        ($name:literal, $ty:ty) => {{
            let p = unsafe { GetProcAddress(hmod, concat!($name, "\0").as_ptr()) };
            p.map(|f| unsafe { std::mem::transmute::<_, $ty>(f) })
        }};
    }

    type FnInit = unsafe extern "C" fn() -> u32;
    type FnShutdown = unsafe extern "C" fn() -> u32;
    type FnCount = unsafe extern "C" fn(*mut u32) -> u32;
    type FnByIdx = unsafe extern "C" fn(u32, *mut *mut c_void) -> u32;
    type FnGetStr = unsafe extern "C" fn(*mut c_void, *mut c_char, u32) -> u32;
    type FnGetPci = unsafe extern "C" fn(*mut c_void, *mut NvmlPciInfo) -> u32;
    type FnGetClock = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> u32;
    type FnGetTemp = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> u32;
    type FnGetU32 = unsafe extern "C" fn(*mut c_void, *mut u32) -> u32;
    type FnGetUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> u32;
    type FnGetMem = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> u32;
    type FnGetCc = unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> u32;

    let init = sym!("nvmlInit_v2", FnInit).or_else(|| sym!("nvmlInit", FnInit));
    let shutdown = sym!("nvmlShutdown", FnShutdown);
    let get_count = sym!("nvmlDeviceGetCount_v2", FnCount);
    let get_handle = sym!("nvmlDeviceGetHandleByIndex_v2", FnByIdx);

    if let (Some(init), Some(shutdown), Some(get_count), Some(get_handle)) =
        (init, shutdown, get_count, get_handle)
        && unsafe { init() } == 0
    {
        let get_name = sym!("nvmlDeviceGetName", FnGetStr);
        let get_vbios = sym!("nvmlDeviceGetVbiosVersion", FnGetStr);
        let get_pci = sym!("nvmlDeviceGetPciInfo_v3", FnGetPci)
            .or_else(|| sym!("nvmlDeviceGetPciInfo_v2", FnGetPci));
        let get_clock = sym!("nvmlDeviceGetClockInfo", FnGetClock);
        let get_max_clock = sym!("nvmlDeviceGetMaxClockInfo", FnGetClock);
        let get_temp = sym!("nvmlDeviceGetTemperature", FnGetTemp);
        let get_fan = sym!("nvmlDeviceGetFanSpeed", FnGetU32);
        let get_power = sym!("nvmlDeviceGetPowerUsage", FnGetU32);
        let get_power_lim = sym!("nvmlDeviceGetEnforcedPowerLimit", FnGetU32)
            .or_else(|| sym!("nvmlDeviceGetPowerManagementLimit", FnGetU32));
        let get_util = sym!("nvmlDeviceGetUtilizationRates", FnGetUtil);
        let get_mem = sym!("nvmlDeviceGetMemoryInfo", FnGetMem);
        let get_pcie_gen = sym!("nvmlDeviceGetCurrPcieLinkGeneration", FnGetU32);
        let get_pcie_max_gen = sym!("nvmlDeviceGetMaxPcieLinkGeneration", FnGetU32);
        let get_pcie_w = sym!("nvmlDeviceGetCurrPcieLinkWidth", FnGetU32);
        let get_pcie_max_w = sym!("nvmlDeviceGetMaxPcieLinkWidth", FnGetU32);
        let get_cc = sym!("nvmlDeviceGetCudaComputeCapability", FnGetCc);

        let mut count = 0u32;
        if unsafe { get_count(&mut count) } == 0 {
            for idx in 0..count.min(8) {
                let mut dev: *mut c_void = ptr::null_mut();
                if unsafe { get_handle(idx, &mut dev) } != 0 || dev.is_null() {
                    continue;
                }
                let mut t = GpuLiveTelemetry::default();
                if let Some(f) = get_name {
                    let mut buf = [0 as c_char; 96];
                    if unsafe { f(dev, buf.as_mut_ptr(), buf.len() as u32) } == 0 {
                        t.name = unsafe { CStr::from_ptr(buf.as_ptr()) }
                            .to_string_lossy()
                            .trim()
                            .to_string();
                    }
                }
                if let Some(f) = get_vbios {
                    let mut buf = [0 as c_char; 64];
                    if unsafe { f(dev, buf.as_mut_ptr(), buf.len() as u32) } == 0 {
                        t.vbios = unsafe { CStr::from_ptr(buf.as_ptr()) }
                            .to_string_lossy()
                            .trim()
                            .to_string();
                    }
                }
                if let Some(f) = get_pci {
                    let mut pi: NvmlPciInfo = unsafe { std::mem::zeroed() };
                    if unsafe { f(dev, &mut pi) } == 0 {
                        let ven = pi.pci_device_id & 0xFFFF;
                        let dev_id = (pi.pci_device_id >> 16) & 0xFFFF;
                        t.pci_vendor = format!("{ven:04X}");
                        t.pci_device = format!("{dev_id:04X}");
                    }
                }
                if let Some(f) = get_clock {
                    let mut v = 0u32;
                    if unsafe { f(dev, 0, &mut v) } == 0 {
                        t.graphics_clock_mhz = v;
                    }
                    let mut m = 0u32;
                    if unsafe { f(dev, 2, &mut m) } == 0 {
                        t.mem_clock_mhz = m;
                    }
                }
                if let Some(f) = get_max_clock {
                    let mut v = 0u32;
                    if unsafe { f(dev, 0, &mut v) } == 0 {
                        t.max_graphics_clock_mhz = v;
                    }
                    let mut m = 0u32;
                    if unsafe { f(dev, 2, &mut m) } == 0 {
                        t.max_mem_clock_mhz = m;
                    }
                }
                if let Some(f) = get_temp {
                    let mut v = 0u32;
                    if unsafe { f(dev, 0, &mut v) } == 0 {
                        t.temp_c = Some(v);
                    }
                }
                if let Some(f) = get_fan {
                    let mut v = 0u32;
                    if unsafe { f(dev, &mut v) } == 0 {
                        t.fan_pct = Some(v);
                    }
                }
                if let Some(f) = get_power {
                    let mut mw = 0u32;
                    if unsafe { f(dev, &mut mw) } == 0 {
                        t.power_w = Some(mw as f32 / 1000.0);
                    }
                }
                if let Some(f) = get_power_lim {
                    let mut mw = 0u32;
                    if unsafe { f(dev, &mut mw) } == 0 {
                        t.power_limit_w = Some(mw as f32 / 1000.0);
                    }
                }
                if let Some(f) = get_util {
                    let mut u = NvmlUtilization::default();
                    if unsafe { f(dev, &mut u) } == 0 {
                        t.gpu_util_pct = Some(u.gpu);
                        t.mem_util_pct = Some(u.memory);
                    }
                }
                if let Some(f) = get_mem {
                    let mut m = NvmlMemory::default();
                    if unsafe { f(dev, &mut m) } == 0 {
                        t.vram_used_mb = m.used / (1024 * 1024);
                        t.vram_total_mb = m.total / (1024 * 1024);
                    }
                }
                if let Some(f) = get_pcie_gen {
                    let mut v = 0u32;
                    if unsafe { f(dev, &mut v) } == 0 {
                        t.pcie.current_gen = v;
                    }
                }
                if let Some(f) = get_pcie_max_gen {
                    let mut v = 0u32;
                    if unsafe { f(dev, &mut v) } == 0 {
                        t.pcie.max_gen = v;
                    }
                }
                if let Some(f) = get_pcie_w {
                    let mut v = 0u32;
                    if unsafe { f(dev, &mut v) } == 0 {
                        t.pcie.current_width = v;
                    }
                }
                if let Some(f) = get_pcie_max_w {
                    let mut v = 0u32;
                    if unsafe { f(dev, &mut v) } == 0 {
                        t.pcie.max_width = v;
                    }
                }
                if let Some(f) = get_cc {
                    let (mut maj, mut min) = (0i32, 0i32);
                    if unsafe { f(dev, &mut maj, &mut min) } == 0 && maj > 0 {
                        t.cuda_cc = format!("{maj}.{min}");
                    }
                }
                out.push(t);
            }
        }
        unsafe {
            let _ = shutdown();
        }
    }
    unsafe {
        FreeLibrary(hmod);
    }
    out
}

// =============================================================================
// 5. Native NVMe SMART / Health Log Page 0x02 (`IOCTL_STORAGE_QUERY_PROPERTY`)
// =============================================================================

#[derive(Clone, Debug, Default)]
pub struct NvmeHealthInfo {
    pub drive_index: u32,
    pub serial: String,
    pub model: String,
    pub temp_c: Option<u32>,
    pub avail_spare_pct: Option<u32>,
    pub wear_pct: Option<u32>,
    pub data_read_gb: Option<f64>,
    pub data_written_gb: Option<f64>,
    pub power_cycles: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub unsafe_shutdowns: Option<u64>,
    pub media_errors: Option<u64>,
}

const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;

#[repr(C)]
struct StoragePropertyQuery {
    property_id: u32,
    query_type: u32,
    additional: [u8; 4],
}

#[repr(C)]
struct StorageProtocolSpecificData {
    protocol_type: u32,
    data_type: u32,
    protocol_data_request_value: u32,
    protocol_data_request_sub_value: u32,
    protocol_data_offset: u32,
    protocol_data_length: u32,
    fixed_protocol_return_data: u32,
    protocol_data_request_sub_value2: u32,
    protocol_data_request_sub_value3: u32,
    protocol_data_request_sub_value4: u32,
}

#[repr(C)]
struct NvmeLogQueryBuf {
    property_id: u32,
    query_type: u32,
    proto: StorageProtocolSpecificData,
    payload: [u8; 512],
}

fn read_le_u128_low64(slice: &[u8]) -> u64 {
    if slice.len() < 8 {
        return 0;
    }
    u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ])
}

fn cstr_at(buf: &[u8], off: usize) -> String {
    if off == 0 || off >= buf.len() {
        return String::new();
    }
    let slice = &buf[off..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn probe_drive_descriptor(h: HANDLE) -> (String, String) {
    let query = StoragePropertyQuery {
        property_id: 0, // StorageDeviceProperty
        query_type: 0,  // PropertyStandardQuery
        additional: [0; 4],
    };
    let mut out = [0u8; 1024];
    let mut returned = 0u32;
    // SAFETY: valid device handle and aligned input/output buffers.
    let ok = unsafe {
        DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&query as *const StoragePropertyQuery).cast::<c_void>(),
            size_of::<StoragePropertyQuery>() as u32,
            out.as_mut_ptr().cast::<c_void>(),
            out.len() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 32 {
        return (String::new(), String::new());
    }
    let prod_off = rd_u32(&out, 16) as usize;
    let ser_off = rd_u32(&out, 24) as usize;
    (cstr_at(&out, prod_off), cstr_at(&out, ser_off))
}

/// Probe NVMe SMART / Health Log Page 0x02 across PhysicalDrive0..15 (pure user-mode).
pub fn probe_nvme_health_all() -> Vec<NvmeHealthInfo> {
    let mut results = Vec::new();
    for idx in 0..16u32 {
        let path = format!(r"\\.\PhysicalDrive{idx}");
        let w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: read-only metadata query handle (`desired_access = 0` or `GENERIC_READ`).
        let h = unsafe {
            CreateFileW(
                w.as_ptr(),
                0x8000_0000, // GENERIC_READ
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            continue;
        }
        let (model, serial) = probe_drive_descriptor(h);

        let mut req = NvmeLogQueryBuf {
            property_id: 49, // StorageAdapterProtocolSpecificProperty
            query_type: 0,   // PropertyStandardQuery
            proto: StorageProtocolSpecificData {
                protocol_type: 3,                  // ProtocolTypeNvme
                data_type: 2,                      // NVMeDataTypeLogPage
                protocol_data_request_value: 0x02, // SMART / Health Information Log
                protocol_data_request_sub_value: 0,
                protocol_data_offset: size_of::<StorageProtocolSpecificData>() as u32,
                protocol_data_length: 512,
                fixed_protocol_return_data: 0,
                protocol_data_request_sub_value2: 0,
                protocol_data_request_sub_value3: 0,
                protocol_data_request_sub_value4: 0,
            },
            payload: [0u8; 512],
        };
        let mut returned = 0u32;
        let buf_sz = size_of::<NvmeLogQueryBuf>() as u32;
        // SAFETY: valid device handle and properly sized NVMe query buffer.
        let ok = unsafe {
            DeviceIoControl(
                h,
                IOCTL_STORAGE_QUERY_PROPERTY,
                (&req as *const NvmeLogQueryBuf).cast::<c_void>(),
                buf_sz,
                (&mut req as *mut NvmeLogQueryBuf).cast::<c_void>(),
                buf_sz,
                &mut returned,
                ptr::null_mut(),
            )
        };
        unsafe {
            CloseHandle(h);
        }
        if ok == 0 {
            continue;
        }
        let log = &req.payload;
        let temp_k = u16::from_le_bytes([log[1], log[2]]);
        let temp_c = (273..=423).contains(&temp_k).then(|| (temp_k - 273) as u32);
        let avail_spare = (log[3] <= 100).then_some(log[3] as u32);
        let wear = Some(log[5] as u32);
        // Each data unit = 1000 * 512 bytes = 512,000 bytes
        let du_read = read_le_u128_low64(&log[32..48]);
        let du_written = read_le_u128_low64(&log[48..64]);
        let read_gb = (du_read > 0).then_some(du_read as f64 * 512_000.0 / 1_000_000_000.0);
        let written_gb =
            (du_written > 0).then_some(du_written as f64 * 512_000.0 / 1_000_000_000.0);
        let power_cycles = Some(read_le_u128_low64(&log[112..128]));
        let power_on_hours = Some(read_le_u128_low64(&log[128..144]));
        let unsafe_shutdowns = Some(read_le_u128_low64(&log[144..160]));
        let media_errors = Some(read_le_u128_low64(&log[160..176]));

        results.push(NvmeHealthInfo {
            drive_index: idx,
            serial,
            model,
            temp_c,
            avail_spare_pct: avail_spare,
            wear_pct: wear,
            data_read_gb: read_gb,
            data_written_gb: written_gb,
            power_cycles,
            power_on_hours,
            unsafe_shutdowns,
            media_errors,
        });
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_cpuid_and_smbios_smoke() {
        let cpu = probe_cpu_native();
        assert!(!cpu.vendor.is_empty(), "CPUID vendor should not be empty");
        assert!(
            !cpu.instructions.is_empty(),
            "CPUID should detect x86-64 instruction sets"
        );
        let smbios = probe_smbios_native();
        assert!(
            !smbios.bios_vendor.is_empty() || !smbios.smbios_version.is_empty(),
            "SMBIOS should return firmware metadata"
        );
        let (cur_mhz, max_mhz, cores) = query_cpu_live_freqs();
        assert!(max_mhz > 0, "nominal max_mhz should be positive");
        assert!(cur_mhz > 0, "live PDH current_mhz should be positive");
        assert!(
            !cores.is_empty(),
            "per-core live clocks should be populated"
        );
    }
}
