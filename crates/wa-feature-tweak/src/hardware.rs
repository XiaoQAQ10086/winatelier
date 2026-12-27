//! Comprehensive read-only Windows hardware prober with real brand recognition
//! for mainstream and niche/domestic hardware (PCI AIB GPU SubVendor IDs,
//! 64-bit GPU `qwMemorySize`, SMBIOS DDR generation & JEDEC RAM brand IDs,
//! EDID monitor PNP manufacturer codes & physical dimensions, `MSFT_PhysicalDisk`
//! NVMe/SATA/SSD/HDD & reliability counters, network & audio devices).
//!
//! Every field comes strictly from live OS / WMI / Registry / Storage APIs;
//! unrecognized or niche OEM names are ALWAYS preserved verbatim.

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use wa_win::reg::{RegData, RegRoot, RegView};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default)]
pub struct CpuDetail {
    pub name: String,
    pub brand: String,
    pub vendor: String,
    pub family: u32,
    pub model: u32,
    pub stepping: u32,
    pub cores: u32,
    pub threads: u32,
    pub current_mhz: u32,
    pub core_freqs_mhz: Vec<u32>,
    pub max_clock_mhz: u32,
    pub ext_clock_mhz: u32,
    pub voltage_v: f32,
    pub l1_kb: u32,
    pub l1d_kb: u32,
    pub l1i_kb: u32,
    pub l2_kb: u32,
    pub l3_kb: u32,
    pub l1d_ways: u32,
    pub l2_ways: u32,
    pub l3_ways: u32,
    pub instructions: Vec<String>,
    pub socket: String,
    pub caption: String,
    pub processor_id: String,
    pub virtualization: Option<bool>,
    pub address_width: u32,
    pub data_width: u32,
    pub topology_note: String,
}

#[derive(Clone, Debug, Default)]
pub struct BoardDetail {
    pub brand: String,
    pub manufacturer: String,
    pub model: String,
    pub version: String,
    pub serial: String,
    pub chipset: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub smbios_version: String,
    pub bios_date: String,
    pub boot_mode: String,
    pub secure_boot: String,
    pub tpm_status: String,
}

#[derive(Clone, Debug, Default)]
pub struct MemoryModuleDetail {
    pub slot: String,
    pub bank: String,
    pub brand: String,
    pub raw_manufacturer: String,
    pub part_number: String,
    pub serial: String,
    pub ddr_type: String,
    pub form_factor: String,
    pub capacity_gb: f64,
    pub configured_speed_mhz: u32,
    pub base_speed_mhz: u32,
    pub voltage_mv: u32,
    pub min_voltage_mv: u32,
    pub max_voltage_mv: u32,
    pub data_width: u32,
    pub total_width: u32,
}

#[derive(Clone, Debug, Default)]
pub struct GpuDetail {
    pub brand: String,
    pub name: String,
    pub chip_type: String,
    pub dac_type: String,
    pub vram_gb: f64,
    pub driver_version: String,
    pub driver_date: String,
    pub vbios: String,
    pub inf_name: String,
    pub pnp_id: String,
    pub pci_vendor: String,
    pub pci_device: String,
    pub subsys_vendor: String,
    pub is_virtual: bool,
    pub resolution: String,
    pub refresh_hz: u32,
    pub bits_per_pixel: u32,
    pub status: String,
    pub pcie_link: String,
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
}

#[derive(Clone, Debug, Default)]
pub struct MonitorDetail {
    pub brand: String,
    pub pnp_code: String,
    pub model: String,
    pub product_code: String,
    pub serial: String,
    pub year: u32,
    pub week: u32,
    pub width_cm: u32,
    pub height_cm: u32,
    pub diagonal_inch: f64,
    pub aspect_ratio: String,
    pub interface_type: String,
    pub input_signal: String,
}

#[derive(Clone, Debug, Default)]
pub struct DiskDetail {
    pub brand: String,
    pub model: String,
    pub size_gb: f64,
    pub media_type: String,
    pub bus_type: String,
    pub firmware: String,
    pub serial: String,
    pub health: String,
    pub partition_style: String,
    pub logical_sector: u32,
    pub physical_sector: u32,
    pub spindle_rpm: u32,
    pub partitions: String,
    pub temp_c: Option<u32>,
    pub wear_pct: Option<u32>,
    pub avail_spare_pct: Option<u32>,
    pub data_read_gb: Option<f64>,
    pub data_written_gb: Option<f64>,
    pub power_cycles: Option<u64>,
    pub power_on_hours: Option<u32>,
    pub unsafe_shutdowns: Option<u64>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct NetAdapterDetail {
    pub brand: String,
    pub name: String,
    pub is_virtual: bool,
    pub connected: bool,
    pub speed_mbps: u64,
    pub mac: String,
    pub ipv4: String,
    pub ipv6: String,
    pub subnet: String,
    pub gateway: String,
    pub dns: String,
    pub dhcp_enabled: Option<bool>,
    pub driver_version: String,
    pub pnp_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct AudioDetail {
    pub name: String,
    pub manufacturer: String,
    pub status: String,
    pub driver_version: String,
    pub driver_date: String,
    pub pnp_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct HardwareOverview {
    pub computer_name: String,
    pub os_text: String,
    pub os_arch: String,
    pub uptime_text: String,
    pub total_ram_gb: f64,
    pub mem_total_slots: u32,
    pub mem_max_capacity_gb: u64,
    pub display_text: String,
    pub cpu: CpuDetail,
    pub board: BoardDetail,
    pub memories: Vec<MemoryModuleDetail>,
    pub gpus: Vec<GpuDetail>,
    pub monitors: Vec<MonitorDetail>,
    pub disks: Vec<DiskDetail>,
    pub networks: Vec<NetAdapterDetail>,
    pub audios: Vec<AudioDetail>,
}

impl HardwareOverview {
    /// Clean plain-text hardware specification sheet for clipboard export.
    pub fn summary_text(&self) -> String {
        let mut out = Vec::new();
        out.push(format!("计算机名称：{}", self.computer_name));
        out.push(format!("操作系统：{} ({})", self.os_text, self.os_arch));
        if !self.uptime_text.is_empty() {
            out.push(format!("系统已运行：{}", self.uptime_text));
        }
        out.push(format!("处理器：{}", self.cpu_one_line()));
        out.push(format!("主板：{}", self.board_one_line()));
        if !self.board.bios_version.is_empty() {
            out.push(format!("BIOS：{}", self.bios_one_line()));
        }
        out.push(format!("内存：{}", self.memory_one_line()));
        for (i, g) in self.physical_gpus().iter().enumerate() {
            let lbl = if i == 0 {
                "显卡".to_string()
            } else {
                format!("显卡 #{}", i + 1)
            };
            out.push(format!("{lbl}：{}", g.one_line()));
        }
        for (i, m) in self.monitors.iter().enumerate() {
            let lbl = if i == 0 {
                "显示器".to_string()
            } else {
                format!("显示器 #{}", i + 1)
            };
            out.push(format!("{lbl}：{}", m.one_line(&self.display_text)));
        }
        for (i, d) in self.disks.iter().enumerate() {
            out.push(format!("硬盘 #{}：{}", i + 1, d.one_line()));
        }
        for n in self.physical_networks() {
            out.push(format!("网卡：{}", n.one_line()));
        }
        if !self.audios.is_empty() {
            let names: Vec<&str> = self.audios.iter().map(|a| a.name.as_str()).collect();
            out.push(format!("声卡：{}", names.join(" / ")));
        }
        out.join("\r\n")
    }

    pub fn cpu_one_line(&self) -> String {
        let mut s = self.cpu.name.clone();
        let mut meta = Vec::new();
        if self.cpu.cores > 0 {
            meta.push(format!("{}核{}线程", self.cpu.cores, self.cpu.threads));
        } else if self.cpu.threads > 0 {
            meta.push(format!("{}线程", self.cpu.threads));
        }
        if !self.cpu.socket.is_empty() {
            meta.push(self.cpu.socket.clone());
        }
        if self.cpu.l3_kb >= 1024 {
            meta.push(format!("L3 {} MB", self.cpu.l3_kb / 1024));
        }
        if !meta.is_empty() {
            s.push_str(&format!("（{}）", meta.join(" · ")));
        }
        s
    }

    pub fn board_one_line(&self) -> String {
        let mut parts = Vec::new();
        if !self.board.brand.is_empty() {
            parts.push(self.board.brand.clone());
        } else if !self.board.manufacturer.is_empty() {
            parts.push(self.board.manufacturer.clone());
        }
        if !self.board.model.is_empty() {
            parts.push(self.board.model.clone());
        }
        if !self.board.version.is_empty()
            && !self.board.version.eq_ignore_ascii_case("default string")
            && !self
                .board
                .version
                .eq_ignore_ascii_case("to be filled by o.e.m.")
        {
            parts.push(self.board.version.clone());
        }
        if parts.is_empty() {
            "未知主板".to_string()
        } else {
            parts.join(" ")
        }
    }

    pub fn bios_one_line(&self) -> String {
        let mut s = if !self.board.bios_vendor.is_empty() {
            format!("{} {}", self.board.bios_vendor, self.board.bios_version)
        } else {
            self.board.bios_version.clone()
        };
        if !self.board.bios_date.is_empty() {
            s.push_str(&format!("（{}）", self.board.bios_date));
        }
        s.trim().to_string()
    }

    pub fn memory_one_line(&self) -> String {
        if self.memories.is_empty() {
            return format!("{:.1} GB", self.total_ram_gb);
        }
        let sum_gb: f64 = self.memories.iter().map(|m| m.capacity_gb).sum();
        let cap_str = if (sum_gb - sum_gb.round()).abs() < 0.05 {
            format!("{:.0} GB", sum_gb)
        } else {
            format!("{sum_gb:.1} GB")
        };
        let first = &self.memories[0];
        let mut segs = vec![cap_str];
        if !first.ddr_type.is_empty() {
            segs.push(first.ddr_type.clone());
        }
        let eff_spd = if first.configured_speed_mhz > 0 {
            first.configured_speed_mhz
        } else {
            first.base_speed_mhz
        };
        if eff_spd > 0 {
            segs.push(format!("{eff_spd} MHz"));
        }
        let mut brands: Vec<String> = Vec::new();
        for m in &self.memories {
            let b = if !m.brand.is_empty() {
                m.brand.clone()
            } else {
                m.raw_manufacturer.clone()
            };
            if !b.is_empty() && !brands.contains(&b) {
                brands.push(b);
            }
        }
        if !brands.is_empty() {
            segs.push(brands.join(" / "));
        }
        segs.push(format!("{} 条插槽已用", self.memories.len()));
        segs.join(" · ")
    }

    pub fn physical_gpus(&self) -> Vec<&GpuDetail> {
        let phys: Vec<&GpuDetail> = self.gpus.iter().filter(|g| !g.is_virtual).collect();
        if phys.is_empty() {
            self.gpus.iter().collect()
        } else {
            phys
        }
    }

    pub fn physical_networks(&self) -> Vec<&NetAdapterDetail> {
        let phys: Vec<&NetAdapterDetail> = self.networks.iter().filter(|n| !n.is_virtual).collect();
        if phys.is_empty() {
            self.networks.iter().collect()
        } else {
            phys
        }
    }
}

impl GpuDetail {
    pub fn one_line(&self) -> String {
        let mut title = if !self.brand.is_empty()
            && !self
                .name
                .to_ascii_lowercase()
                .contains(&self.brand.to_ascii_lowercase())
        {
            format!("{} {}", self.brand, self.name)
        } else {
            self.name.clone()
        };
        let mut extra = Vec::new();
        if self.vram_gb >= 0.5 {
            if (self.vram_gb - self.vram_gb.round()).abs() < 0.1 {
                extra.push(format!("{:.0} GB 显存", self.vram_gb));
            } else {
                extra.push(format!("{:.1} GB 显存", self.vram_gb));
            }
        }
        if !self.driver_version.is_empty() {
            extra.push(format!("驱动 {}", self.driver_version));
        }
        if !extra.is_empty() {
            title.push_str(&format!("（{}）", extra.join(" · ")));
        }
        title
    }
}

impl MonitorDetail {
    pub fn one_line(&self, fallback_disp: &str) -> String {
        let mut title = if !self.brand.is_empty() {
            if self.model.is_empty() {
                format!("{} ({})", self.brand, self.product_code)
            } else {
                format!("{} {}", self.brand, self.model)
            }
        } else if !self.model.is_empty() {
            format!("[{}] {}", self.pnp_code, self.model)
        } else {
            format!("显示器 {}", self.pnp_code)
        };
        let mut extra = Vec::new();
        if self.diagonal_inch >= 5.0 {
            extra.push(format!("{:.1} 英寸", self.diagonal_inch));
        }
        if !fallback_disp.is_empty() {
            extra.push(fallback_disp.to_string());
        }
        if self.year >= 2000 {
            if self.week > 0 {
                extra.push(format!("{} 年第 {} 周", self.year, self.week));
            } else {
                extra.push(format!("{} 年产", self.year));
            }
        }
        if !extra.is_empty() {
            title.push_str(&format!("（{}）", extra.join(" · ")));
        }
        title
    }
}

impl DiskDetail {
    pub fn one_line(&self) -> String {
        let mut title = if !self.brand.is_empty()
            && !self
                .model
                .to_ascii_lowercase()
                .contains(&self.brand.to_ascii_lowercase())
        {
            format!("{} {}", self.brand, self.model)
        } else {
            self.model.clone()
        };
        let mut extra = Vec::new();
        if self.size_gb >= 1.0 {
            if self.size_gb >= 1000.0 {
                extra.push(format!("{:.2} TB", self.size_gb / 1000.0));
            } else {
                extra.push(format!("{:.0} GB", self.size_gb));
            }
        }
        if !self.bus_type.is_empty() && !self.media_type.is_empty() {
            extra.push(format!("{} {}", self.bus_type, self.media_type));
        } else if !self.bus_type.is_empty() {
            extra.push(self.bus_type.clone());
        } else if !self.media_type.is_empty() {
            extra.push(self.media_type.clone());
        }
        if !self.health.is_empty() {
            extra.push(self.health.clone());
        }
        if !extra.is_empty() {
            title.push_str(&format!("（{}）", extra.join(" · ")));
        }
        title
    }
}

impl NetAdapterDetail {
    pub fn one_line(&self) -> String {
        let mut s = self.name.clone();
        let mut extra = Vec::new();
        if self.connected {
            if self.speed_mbps >= 1000 {
                extra.push(format!("{:.1} Gbps", self.speed_mbps as f64 / 1000.0));
            } else if self.speed_mbps > 0 {
                extra.push(format!("{} Mbps", self.speed_mbps));
            } else {
                extra.push("已连接".to_string());
            }
        } else {
            extra.push("未连接".to_string());
        }
        if !self.ipv4.is_empty() {
            extra.push(self.ipv4.clone());
        }
        if !extra.is_empty() {
            s.push_str(&format!("（{}）", extra.join(" · ")));
        }
        s
    }
}

fn clean_hw_field(s: &str) -> String {
    s.chars()
        .filter(|&c| !c.is_control() && c != '\u{FFFD}')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_placeholder_oem(s: &str) -> bool {
    let low = s.trim().to_ascii_lowercase();
    low.is_empty()
        || low == "unknown"
        || low == "none"
        || low == "n/a"
        || low == "undefined"
        || low == "default string"
        || low.contains("to be filled by o.e.m")
        || low == "0000"
        || low == "00000000"
}

fn read_str(root: RegRoot, subkey: &str, name: &str) -> Option<String> {
    match wa_win::reg::try_read_value(root, subkey, name, RegView::View64) {
        Ok(Some(RegData::String(s))) | Ok(Some(RegData::ExpandString(s)))
            if !s.trim().is_empty() =>
        {
            Some(s.trim().to_string())
        }
        _ => None,
    }
}

fn run_ps(script: &str) -> Result<(i32, String, String), String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let ps = format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe");
    let exe = if Path::new(&ps).is_file() {
        ps.as_str()
    } else {
        "powershell.exe"
    };
    let utf8_script = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {script}"
    );
    let out = Command::new(exe)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &utf8_script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

/// Extract 4-hex-char PCI Subsystem Vendor ID from `PCI\VEN_10DE&DEV_2484&SUBSYS_14017377...`.
pub fn parse_pci_subsys_vendor(pnp_id: &str) -> Option<String> {
    let up = pnp_id.to_ascii_uppercase();
    let idx = up.find("SUBSYS_")?;
    let rest = &up[idx + 7..];
    if rest
        .as_bytes()
        .get(..8)
        .is_some_and(|b| b.iter().all(u8::is_ascii_hexdigit))
    {
        // In Windows PCI PnP IDs, SUBSYS_XXXXYYYY encodes Device=XXXX, SubVendor=YYYY.
        Some(rest[4..8].to_string())
    } else {
        None
    }
}

/// Resolve PCI AIB GPU board partner brand (covering global + domestic/niche brands).
pub fn resolve_gpu_aib_brand(subsys_vendor: &str, adapter_compat: &str) -> String {
    let mapped = match subsys_vendor.to_ascii_uppercase().as_str() {
        "7377" => Some("七彩虹 Colorful"),
        "1043" => Some("华硕 ASUS"),
        "1462" => Some("微星 MSI"),
        "1458" => Some("技嘉 GIGABYTE"),
        "1B4C" => Some("影驰 GALAX"),
        "19DA" => Some("索泰 ZOTAC"),
        "10B0" => Some("耕升 Gainward"),
        "1569" => Some("同德 Palit"),
        "1771" | "1B8F" => Some("映众 Inno3D"),
        "1DA2" => Some("蓝宝石 Sapphire"),
        "148C" => Some("撼讯 PowerColor"),
        "1682" => Some("讯景 XFX"),
        "1849" => Some("华擎 ASRock"),
        "1EAE" | "1F96" => Some("盈通 Yeston"),
        "1CC1" | "1F75" => Some("铭瑄 Maxsun"),
        "1F8E" => Some("瀚铠 Vastarmor"),
        "1F42" => Some("昂达 Onda"),
        "1F56" => Some("磐镭 Peladn"),
        "1D0F" | "1F4B" => Some("翔升 ASL"),
        "196E" | "1B0A" => Some("必恩威 PNY"),
        "3842" => Some("EVGA"),
        "17AA" => Some("联想 Lenovo"),
        "1028" => Some("戴尔 Dell"),
        "103C" => Some("惠普 HP"),
        "1ED5" => Some("摩尔线程 Moore Threads"),
        "10DE" => Some("NVIDIA 原厂"),
        "1002" => Some("AMD 原厂"),
        "8086" => Some("Intel 原厂"),
        _ => None,
    };
    if let Some(m) = mapped {
        m.to_string()
    } else if !is_placeholder_oem(adapter_compat) {
        adapter_compat.to_string()
    } else if !subsys_vendor.is_empty() {
        format!("厂商 ID {subsys_vendor}")
    } else {
        String::new()
    }
}

/// Normalize motherboard OEM strings while preserving unknown/niche OEMs verbatim.
pub fn resolve_board_brand(raw_mfr: &str) -> String {
    if is_placeholder_oem(raw_mfr) {
        return String::new();
    }
    let low = raw_mfr.to_ascii_lowercase();
    let alias = if low.contains("asustek") || low == "asus" {
        Some("华硕 ASUS")
    } else if low.contains("micro-star") || low == "msi" {
        Some("微星 MSI")
    } else if low.contains("gigabyte") {
        Some("技嘉 GIGABYTE")
    } else if low.contains("asrock") {
        Some("华擎 ASRock")
    } else if low.contains("colorful") || low.contains("colorfire") {
        Some("七彩虹 Colorful")
    } else if low.contains("maxsun") {
        Some("铭瑄 Maxsun")
    } else if low.contains("onda") {
        Some("昂达 Onda")
    } else if low.contains("soyo") {
        Some("梅捷 Soyo")
    } else if low.contains("huananzhi") {
        Some("华南金牌 HUANANZHI")
    } else if low.contains("jingyue") {
        Some("精粤 JINGYUE")
    } else if low.contains("machinist") {
        Some("机械师 MACHINIST")
    } else if low.contains("biostar") {
        Some("映泰 BIOSTAR")
    } else if low.contains("lenovo") {
        Some("联想 Lenovo")
    } else if low.contains("dell") {
        Some("戴尔 Dell")
    } else if low.contains("hewlett-packard") || low == "hp" {
        Some("惠普 HP")
    } else if low.contains("huawei") {
        Some("华为 HUAWEI")
    } else if low.contains("xiaomi") || low.contains("timi") {
        Some("小米 Xiaomi")
    } else if low.contains("mechrevo") {
        Some("机械革命 MECHREVO")
    } else if low.contains("thunderobot") {
        Some("雷神 ThundeRobot")
    } else if low.contains("hasee") {
        Some("神舟 Hasee")
    } else if low.contains("evga") {
        Some("EVGA")
    } else if low.contains("nzxt") {
        Some("恩杰 NZXT")
    } else {
        None
    };
    alias
        .map(String::from)
        .unwrap_or_else(|| raw_mfr.to_string())
}

/// Resolve memory brand from manufacturer string OR JEDEC hex manufacturer ID,
/// preserving unknown/niche brands verbatim.
pub fn resolve_ram_brand(raw_mfr: &str, part_number: &str) -> String {
    let raw = clean_hw_field(raw_mfr);
    let low = raw.to_ascii_lowercase();
    let hex_up = raw
        .trim_start_matches("0x")
        .trim_start_matches("0X")
        .to_ascii_uppercase();

    let by_name = if low.contains("gloway") {
        Some("光威 Gloway")
    } else if low.contains("asgard") {
        Some("阿斯加特 Asgard")
    } else if low.contains("kingbank") {
        Some("金百达 KingBank")
    } else if low.contains("kingston") || low.contains("hyperx") || low.contains("fury") {
        Some("金士顿 Kingston")
    } else if low.contains("corsair") {
        Some("海盗船 Corsair")
    } else if low.contains("g.skill") || low.contains("gskill") {
        Some("芝奇 G.SKILL")
    } else if low.contains("crucial") {
        Some("英睿达 Crucial")
    } else if low.contains("micron") {
        Some("美光 Micron")
    } else if low.contains("samsung") {
        Some("三星 Samsung")
    } else if low.contains("hynix") {
        Some("SK 海力士")
    } else if low.contains("adata") || low.contains("xpg") {
        Some("威刚 ADATA")
    } else if low.contains("team") {
        Some("十铨 TeamGroup")
    } else if low.contains("klevv") || low.contains("essencore") {
        Some("科赋 KLEVV")
    } else if low.contains("lexar") {
        Some("雷克沙 Lexar")
    } else if low.contains("biwin") || low.contains("predator") || low.contains("acer") {
        Some("佰维 / 宏碁掠夺者")
    } else if low.contains("netac") {
        Some("朗科 Netac")
    } else if low.contains("kimtigo") || low.contains("tigo") {
        Some("金泰克 Kimtigo")
    } else if low.contains("colorful") {
        Some("七彩虹 Colorful")
    } else if low.contains("cxmt") || low.contains("changxin") {
        Some("长鑫存储 CXMT")
    } else if low.contains("jazer") {
        Some("玖合 Jazer")
    } else if low.contains("geil") {
        Some("金邦 GeIL")
    } else if low.contains("patriot") {
        Some("博帝 Patriot")
    } else if low.contains("apacer") {
        Some("宇瞻 Apacer")
    } else if low.contains("transcend") {
        Some("创见 Transcend")
    } else if low.contains("v-color") || low.contains("vcolor") {
        Some("全何 V-Color")
    } else if low.contains("kllisre") {
        Some("酷兽 / 克里斯雷")
    } else if low.contains("aigo") {
        Some("爱国者 aigo")
    } else if low.contains("pny") {
        Some("必恩威 PNY")
    } else {
        None
    };
    if let Some(b) = by_name {
        return b.to_string();
    }

    let by_jedec = match hex_up.as_str() {
        "80CE" | "CE00" | "00CE" => Some("三星 Samsung"),
        "80AD" | "AD00" | "00AD" => Some("SK 海力士"),
        "802C" | "2C00" | "002C" => Some("美光 Micron"),
        "059B" | "859B" => Some("英睿达 Crucial"),
        "0198" | "9801" => Some("金士顿 Kingston"),
        "029E" | "9E02" => Some("海盗船 Corsair"),
        "04CD" => Some("芝奇 G.SKILL"),
        "04CB" => Some("威刚 ADATA"),
        "04EF" => Some("十铨 TeamGroup"),
        "014F" => Some("创见 Transcend"),
        "8502" | "0910" => Some("长鑫存储 CXMT"),
        "0707" | "0A29" => Some("金百达 KingBank"),
        "06C1" | "08F7" => Some("阿斯加特 / 光威"),
        "0B9B" => Some("佰维 / 宏碁掠夺者"),
        _ => None,
    };
    if let Some(b) = by_jedec {
        return b.to_string();
    }

    if !is_placeholder_oem(&raw) {
        return raw;
    }

    // Fallback: check PartNumber prefix for niche domestic sticks
    let pn = part_number.to_ascii_uppercase();
    if pn.starts_with("VGM") || pn.starts_with("GLOWAY") {
        "光威 Gloway".to_string()
    } else if pn.starts_with("KF") || pn.starts_with("KVR") || pn.starts_with("HX") {
        "金士顿 Kingston".to_string()
    } else if pn.starts_with("CM") {
        "海盗船 Corsair".to_string()
    } else if pn.starts_with("F4-") || pn.starts_with("F5-") {
        "芝奇 G.SKILL".to_string()
    } else if pn.starts_with("CT") || pn.starts_with("BL") {
        "英睿达 Crucial".to_string()
    } else if pn.starts_with("M3") || pn.starts_with("M4") {
        "三星 Samsung".to_string()
    } else if pn.starts_with("HMA") || pn.starts_with("HMC") {
        "SK 海力士".to_string()
    } else {
        String::new()
    }
}

/// Decode SMBIOS `SMBIOSMemoryType` code into DDR generation label.
pub fn decode_ddr_type(code: u32) -> &'static str {
    match code {
        20 => "DDR",
        21 => "DDR2",
        24 => "DDR3",
        26 => "DDR4",
        27 => "LPDDR",
        28 => "LPDDR2",
        29 => "LPDDR3",
        30 => "LPDDR4",
        34 => "DDR5",
        35 => "LPDDR5",
        _ => "",
    }
}

/// Resolve 3-letter EDID PNP Monitor Manufacturer ID (including domestic gaming brands).
pub fn resolve_monitor_brand(pnp: &str) -> String {
    let up = pnp.trim().to_ascii_uppercase();
    match up.as_str() {
        "SAC" | "SNC" => "盛色 SANC".to_string(),
        "HKC" => "惠科 HKC".to_string(),
        "KTC" => "康冠 KTC".to_string(),
        "TIT" => "泰坦军团 TITAN ARMY".to_string(),
        "INZ" | "INC" => "联合创新 INNOCN".to_string(),
        "KOA" | "KOO" => "科睿 KOORUI".to_string(),
        "MJI" => "蚂蚁电竞 ANTGAMER".to_string(),
        "XMI" => "小米 Xiaomi".to_string(),
        "RMI" => "红米 Redmi".to_string(),
        "HUA" | "HWV" => "华为 HUAWEI".to_string(),
        "BOE" => "京东方 BOE".to_string(),
        "DEL" => "戴尔 Dell".to_string(),
        "SAM" => "三星 Samsung".to_string(),
        "GSM" => "LG".to_string(),
        "AOC" => "冠捷 AOC".to_string(),
        "AUS" | "ACI" => "华硕 ASUS".to_string(),
        "MSI" => "微星 MSI".to_string(),
        "GBT" => "技嘉 GIGABYTE".to_string(),
        "BNQ" => "明基 BenQ".to_string(),
        "PHL" => "飞利浦 Philips".to_string(),
        "VSC" => "优派 ViewSonic".to_string(),
        "ACR" => "宏碁 Acer".to_string(),
        "LEN" | "LNV" => "联想 Lenovo".to_string(),
        "HWP" => "惠普 HP".to_string(),
        "EIZ" => "艺卓 EIZO".to_string(),
        "SNY" => "索尼 Sony".to_string(),
        "APP" => "苹果 Apple".to_string(),
        "GWN" => "长城 GreatWall".to_string(),
        "HIS" => "海信 Hisense".to_string(),
        "TCL" => "TCL 华星".to_string(),
        "SKY" => "创维 Skyworth".to_string(),
        "SGT" | "SGW" => "松人 / 泰坦".to_string(),
        "DYX" => "达尔优".to_string(),
        "IVM" => "饭山 iiyama".to_string(),
        "NEC" => "NEC".to_string(),
        "" => String::new(),
        other => other.to_string(),
    }
}

/// Infer SSD/HDD brand from manufacturer or model string (preserving raw model always).
pub fn resolve_disk_brand(raw_mfr: &str, model: &str) -> String {
    if !is_placeholder_oem(raw_mfr) && !raw_mfr.contains("标准磁盘驱动器") {
        return clean_hw_field(raw_mfr);
    }
    let low = model.to_ascii_lowercase();
    let pairs: &[(&str, &str)] = &[
        ("lexar", "雷克沙 Lexar"),
        ("zhitai", "致态 ZhiTai"),
        ("ymtc", "长江存储 YMTC"),
        ("samsung", "三星 Samsung"),
        ("wd ", "西部数据 WD"),
        ("wdc ", "西部数据 WD"),
        ("wd_black", "西部数据 WD_BLACK"),
        ("wd blue", "西部数据 WD Blue"),
        ("kioxia", "铠侠 KIOXIA"),
        ("crucial", "英睿达 Crucial"),
        ("micron", "美光 Micron"),
        ("kingston", "金士顿 Kingston"),
        ("sk hynix", "SK 海力士"),
        ("hynix", "SK 海力士"),
        ("solidigm", "Solidigm"),
        ("intel", "英特尔 Intel"),
        ("seagate", "希捷 Seagate"),
        ("st1000", "希捷 Seagate"),
        ("st2000", "希捷 Seagate"),
        ("st4000", "希捷 Seagate"),
        ("toshiba", "东芝 Toshiba"),
        ("predator", "宏碁掠夺者 Predator"),
        ("acer", "宏碁 Acer"),
        ("gloway", "光威 Gloway"),
        ("asgard", "阿斯加特 Asgard"),
        ("fanxiang", "梵想 Fanxiang"),
        ("netac", "朗科 Netac"),
        ("colorful", "七彩虹 Colorful"),
        ("aigo", "爱国者 aigo"),
        ("kimtigo", "金泰克 Kimtigo"),
        ("biwin", "佰维 Biwin"),
        ("hiksemi", "海康存储 HIKSEMI"),
        ("hikvision", "海康威视"),
        ("adata", "威刚 ADATA"),
        ("xpg", "威刚 XPG"),
        ("team", "十铨 TeamGroup"),
        ("klevv", "科赋 KLEVV"),
        ("patriot", "博帝 Patriot"),
        ("corsair", "海盗船 Corsair"),
        ("pny", "必恩威 PNY"),
        ("sandisk", "闪迪 SanDisk"),
        ("kingspec", "金胜维 KingSpec"),
        ("kingdian", "金典 KingDian"),
        ("movespeed", "移速 MoveSpeed"),
        ("orico", "奥睿科 ORICO"),
        ("teclast", "台电 Teclast"),
        ("reletech", "雷力通 Reletech"),
        ("phison", "群联 Phison"),
        ("msi", "微星 MSI"),
        ("gigabyte", "技嘉 GIGABYTE"),
        ("asus", "华硕 ASUS"),
        ("lenovo", "联想 Lenovo"),
        ("hp ", "惠普 HP"),
    ];
    for (needle, brand) in pairs {
        if low.contains(needle) {
            return (*brand).to_string();
        }
    }
    String::new()
}

fn decode_bus_type(code: u32) -> &'static str {
    match code {
        1 => "SCSI",
        2 => "ATAPI",
        3 => "ATA",
        7 => "USB",
        8 => "RAID",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        14 => "虚拟",
        17 => "NVMe",
        _ => "",
    }
}

fn decode_media_type(code: u32) -> &'static str {
    match code {
        3 => "HDD 机械硬盘",
        4 => "SSD 固态硬盘",
        5 => "SCM",
        _ => "",
    }
}

fn decode_form_factor(code: u32) -> &'static str {
    match code {
        8 => "DIMM（台式机标准条）",
        12 => "SODIMM（笔记本短条）",
        13 => "RIMM",
        15 => "FB-DIMM",
        _ => "",
    }
}

fn decode_video_output(code: i64) -> &'static str {
    match code {
        0 => "VGA (HD15)",
        4 => "DVI",
        5 => "HDMI",
        6 => "LVDS 内置屏",
        10 => "DisplayPort",
        11 => "eDP 嵌入式 DisplayPort",
        12 => "UDI 外部",
        13 => "UDI 内置",
        14 => "SDTV",
        15 => "Miracast 无线显示",
        16 => "间接/虚拟显示",
        _ => "",
    }
}

fn compute_aspect_ratio(w_cm: u32, h_cm: u32) -> String {
    if w_cm == 0 || h_cm == 0 {
        return String::new();
    }
    let r = w_cm as f64 / h_cm as f64;
    if (r - 16.0 / 9.0).abs() < 0.08 {
        "16:9".to_string()
    } else if (r - 16.0 / 10.0).abs() < 0.07 {
        "16:10".to_string()
    } else if (r - 21.0 / 9.0).abs() < 0.14 {
        "21:9 带鱼屏".to_string()
    } else if (r - 32.0 / 9.0).abs() < 0.18 {
        "32:9 超宽屏".to_string()
    } else if (r - 4.0 / 3.0).abs() < 0.06 {
        "4:3".to_string()
    } else if (r - 3.0 / 2.0).abs() < 0.06 {
        "3:2".to_string()
    } else {
        format!("{r:.2}:1")
    }
}

fn parse_pci_field(pnp_id: &str, key: &str) -> String {
    let up = pnp_id.to_ascii_uppercase();
    let Some(idx) = up.find(key) else {
        return String::new();
    };
    let rest = &up[idx + key.len()..];
    if rest
        .as_bytes()
        .get(..4)
        .is_some_and(|b| b.iter().all(u8::is_ascii_hexdigit))
    {
        rest[..4].to_string()
    } else {
        String::new()
    }
}

fn decode_health(code: u32) -> &'static str {
    match code {
        0 => "健康",
        1 => "警告",
        2 => "异常",
        _ => "",
    }
}

fn fmt_date_yyyy_mm_dd(raw: &str) -> String {
    let s = clean_hw_field(raw);
    if s.is_empty() {
        return String::new();
    }
    // Take date part before space (e.g. "2026/11/21 8:00:00" -> "2026-11-21")
    s.split_whitespace().next().unwrap_or("").replace('/', "-")
}

pub fn read_hardware_overview() -> HardwareOverview {
    let prod = read_str(
        RegRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "ProductName",
    )
    .unwrap_or_else(|| "Windows".to_string());
    let disp_ver = read_str(
        RegRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "DisplayVersion",
    )
    .unwrap_or_default();
    let build = read_str(
        RegRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuildNumber",
    )
    .unwrap_or_default();
    let ubr = wa_win::reg::read_u32(
        RegRoot::LocalMachine,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "UBR",
        RegView::View64,
    )
    .map(|u| format!(".{u}"))
    .unwrap_or_default();
    let os_name = if build.parse::<u32>().unwrap_or(0) >= 22000 && prod.contains("Windows 10") {
        prod.replace("Windows 10", "Windows 11")
    } else {
        prod
    };
    let os_text = clean_hw_field(&format!("{os_name} {disp_ver} (Build {build}{ubr})"));
    let os_arch = std::env::var("PROCESSOR_ARCHITECTURE").unwrap_or_else(|_| "AMD64".to_string());
    let computer_name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".to_string());

    let reg_cpu_name = clean_hw_field(
        &read_str(
            RegRoot::LocalMachine,
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
        .unwrap_or_else(|| "未知处理器".to_string()),
    );
    let fallback_threads = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);
    let mem = wa_win::memory_status();
    let total_ram_gb = mem.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let topology_note = {
        let (p_mask, e_mask, is_hybrid) = wa_win::cpu_hybrid_masks();
        if is_hybrid && e_mask != 0 {
            format!(
                "大小核混合架构（{} 大核线程 · {} 小核线程）",
                p_mask.count_ones(),
                e_mask.count_ones()
            )
        } else {
            let smt = wa_win::smt_keep_mask();
            if smt != 0 && smt.count_ones() < fallback_threads {
                format!("全大核架构 · 已开启超线程（{} 物理核心）", smt.count_ones())
            } else {
                "全大核架构".to_string()
            }
        }
    };
    let boot_mode = match wa_win::reg::read_u32(
        RegRoot::LocalMachine,
        r"SYSTEM\CurrentControlSet\Control",
        "PEFirmwareType",
        RegView::View64,
    ) {
        Some(2) => "UEFI".to_string(),
        Some(1) => "Legacy BIOS".to_string(),
        _ => String::new(),
    };
    let secure_boot = match wa_win::reg::read_u32(
        RegRoot::LocalMachine,
        r"SYSTEM\CurrentControlSet\Control\SecureBoot\State",
        "UEFISecureBootEnabled",
        RegView::View64,
    ) {
        Some(1) => "已开启".to_string(),
        Some(0) => "已关闭".to_string(),
        _ => String::new(),
    };

    let mut hw = HardwareOverview {
        computer_name,
        os_text,
        os_arch,
        total_ram_gb,
        cpu: CpuDetail {
            name: reg_cpu_name,
            threads: fallback_threads,
            topology_note,
            ..Default::default()
        },
        board: BoardDetail {
            boot_mode,
            secure_boot,
            ..Default::default()
        },
        ..Default::default()
    };

    // Single fast read-only PowerShell/CIM pass (~1.2s) returning pure ASCII pipe records.
    let ps_script = r#"
$ErrorActionPreference='SilentlyContinue'
$os = Get-CimInstance Win32_OperatingSystem | Select-Object -First 1
if ($os -and $os.LastBootUpTime) {
    $up = (Get-Date) - $os.LastBootUpTime
    Write-Output ("UPTIME|" + [int]$up.TotalDays + "|" + $up.Hours + "|" + $up.Minutes)
}
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
if ($cpu) {
    $l1 = (Get-CimInstance Win32_CacheMemory | Where-Object { $_.Level -eq 3 } | Measure-Object -Property MaxCacheSize -Sum).Sum
    Write-Output ("CPU|" + $cpu.Name + "|" + $cpu.Manufacturer + "|" + $cpu.NumberOfCores + "|" + $cpu.NumberOfLogicalProcessors + "|" + $cpu.MaxClockSpeed + "|" + $cpu.ExtClock + "|" + $cpu.CurrentVoltage + "|" + $l1 + "|" + $cpu.L2CacheSize + "|" + $cpu.L3CacheSize + "|" + $cpu.SocketDesignation + "|" + $cpu.Caption + "|" + $cpu.ProcessorId + "|" + $cpu.VirtualizationFirmwareEnabled + "|" + $cpu.AddressWidth + "|" + $cpu.DataWidth)
}
$b = Get-CimInstance Win32_BaseBoard | Select-Object -First 1
if ($b) { Write-Output ("BOARD|" + $b.Manufacturer + "|" + $b.Product + "|" + $b.Version + "|" + $b.SerialNumber) }
$bio = Get-CimInstance Win32_BIOS | Select-Object -First 1
if ($bio) { Write-Output ("BIOS|" + $bio.Manufacturer + "|" + $bio.SMBIOSBIOSVersion + "|" + $bio.SMBIOSMajorVersion + "." + $bio.SMBIOSMinorVersion + "|" + $bio.ReleaseDate) }
$tpm = Get-CimInstance -Namespace root\CIMV2\Security\MicrosoftTpm Win32_Tpm | Select-Object -First 1
if ($tpm) {
    $tv = ($tpm.SpecVersion -split ',')[0]
    Write-Output ("TPM|" + $tpm.IsEnabled_InitialValue + "|" + $tpm.IsActivated_InitialValue + "|" + $tv)
}
$ma = Get-CimInstance Win32_PhysicalMemoryArray | Select-Object -First 1
if ($ma) {
    $maxgb = if ($ma.MaxCapacityEx -gt 0) { [math]::Round($ma.MaxCapacityEx / 1MB, 0) } elseif ($ma.MaxCapacity -gt 0) { [math]::Round($ma.MaxCapacity / 1MB, 0) } else { 0 }
    Write-Output ("MEMARR|" + $ma.MemoryDevices + "|" + $maxgb)
}
Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
    $gb = [math]::Round($_.Capacity / 1GB, 2)
    Write-Output ("MEM|" + $_.DeviceLocator + "|" + $_.BankLabel + "|" + $_.Manufacturer + "|" + $_.PartNumber + "|" + $_.SerialNumber + "|" + $_.SMBIOSMemoryType + "|" + $_.FormFactor + "|" + $gb + "|" + $_.ConfiguredClockSpeed + "|" + $_.Speed + "|" + $_.ConfiguredVoltage + "|" + $_.MinVoltage + "|" + $_.MaxVoltage + "|" + $_.DataWidth + "|" + $_.TotalWidth)
}
Get-ItemProperty 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*' | ForEach-Object {
    $desc = $_.DriverDesc
    if ($desc) {
        $q = $_.'HardwareInformation.qwMemorySize'
        if ($q -is [byte[]]) {
            if ($q.Length -ge 8) { $q = [BitConverter]::ToUInt64($q, 0) }
            elseif ($q.Length -ge 4) { $q = [BitConverter]::ToUInt32($q, 0) }
        }
        $bios = $_.'HardwareInformation.BiosString'
        if ($bios -is [byte[]]) { $bios = [System.Text.Encoding]::Unicode.GetString($bios).Trim([char]0) }
        $chip = $_.'HardwareInformation.ChipType'
        if ($chip -is [byte[]]) { $chip = [System.Text.Encoding]::Unicode.GetString($chip).Trim([char]0) }
        Write-Output ("GPUREG|" + $desc + "|" + $q + "|" + $bios + "|" + $chip + "|" + $_.InfPath)
    }
}
Get-CimInstance Win32_VideoController | ForEach-Object {
    Write-Output ("GPU|" + $_.Name + "|" + $_.AdapterCompatibility + "|" + $_.PNPDeviceID + "|" + $_.DriverVersion + "|" + $_.DriverDate + "|" + $_.AdapterRAM + "|" + $_.CurrentHorizontalResolution + "|" + $_.CurrentVerticalResolution + "|" + $_.CurrentRefreshRate + "|" + $_.CurrentBitsPerPixel + "|" + $_.AdapterDACType + "|" + $_.Status)
}
Get-CimInstance -Namespace root\wmi WmiMonitorBasicDisplayParams | ForEach-Object {
    Write-Output ("MSZ|" + $_.InstanceName + "|" + $_.MaxHorizontalImageSize + "|" + $_.MaxVerticalImageSize + "|" + $_.VideoInputType)
}
Get-CimInstance -Namespace root\wmi WmiMonitorConnectionParams | ForEach-Object {
    Write-Output ("MCON|" + $_.InstanceName + "|" + $_.VideoOutputTechnology)
}
Get-CimInstance -Namespace root\wmi WmiMonitorID | ForEach-Object {
    $m = ([char[]]$_.ManufacturerName -join '').Trim([char]0)
    $n = ([char[]]$_.UserFriendlyName -join '').Trim([char]0)
    $p = ([char[]]$_.ProductCodeID -join '').Trim([char]0)
    $s = ([char[]]$_.SerialNumberID -join '').Trim([char]0)
    Write-Output ("MON|" + $_.InstanceName + "|" + $m + "|" + $n + "|" + $p + "|" + $s + "|" + $_.YearOfManufacture + "|" + $_.WeekOfManufacture)
}
$partMap = @{}
Get-CimInstance -Namespace root\Microsoft\Windows\Storage MSFT_Disk | ForEach-Object {
    $num = [string]$_.Number
    $dnum = [int]$_.Number
    $ps = switch ($_.PartitionStyle) { 1 { 'MBR' } 2 { 'GPT' } default { '' } }
    $vols = @()
    $parts = Get-CimInstance -Namespace root\Microsoft\Windows\Storage MSFT_Partition | Where-Object { $_.DiskNumber -eq $dnum -and $_.DriveLetter }
    foreach ($pt in $parts) {
        $pgb = [math]::Round($pt.Size / 1GB, 0)
        $vols += ($pt.DriveLetter + ': ' + $pgb + 'GB')
    }
    $partMap[$num] = ($ps + '^' + ($vols -join ' · '))
}
$pdisks = Get-CimInstance -Namespace root\Microsoft\Windows\Storage MSFT_PhysicalDisk
if ($pdisks) {
    $pdisks | ForEach-Object {
        $rc = $_ | Get-StorageReliabilityCounter
        $temp = if ($rc -and $rc.Temperature) { $rc.Temperature } else { 0 }
        $wear = if ($rc -and $null -ne $rc.Wear) { $rc.Wear } else { -1 }
        $hrs = if ($rc -and $rc.PowerOnHours) { $rc.PowerOnHours } else { 0 }
        $rerr = if ($rc -and $null -ne $rc.ReadErrorsTotal) { $rc.ReadErrorsTotal } else { -1 }
        $werr = if ($rc -and $null -ne $rc.WriteErrorsTotal) { $rc.WriteErrorsTotal } else { -1 }
        $gb = [math]::Round($_.Size / 1GB, 1)
        $pm = $partMap[[string]$_.DeviceId]
        Write-Output ("DISK|" + $_.Manufacturer + "|" + $_.FriendlyName + "|" + $gb + "|" + $_.MediaType + "|" + $_.BusType + "|" + $_.FirmwareVersion + "|" + $_.SerialNumber + "|" + $_.HealthStatus + "|" + $_.LogicalSectorSize + "|" + $_.PhysicalSectorSize + "|" + $_.SpindleSpeed + "|" + $pm + "|" + $temp + "|" + $wear + "|" + $hrs + "|" + $rerr + "|" + $werr)
    }
} else {
    Get-CimInstance Win32_DiskDrive | ForEach-Object {
        $gb = [math]::Round($_.Size / 1GB, 1)
        Write-Output ("DISK_FB|" + $_.Manufacturer + "|" + $_.Model + "|" + $gb + "|" + $_.InterfaceType + "|" + $_.FirmwareRevision + "|" + $_.SerialNumber)
    }
}
$drvMap = @{}
Get-CimInstance Win32_PnPSignedDriver -Filter "DeviceClass='NET' OR DeviceClass='MEDIA'" | ForEach-Object {
    if ($_.DeviceID) {
        $drvMap[$_.DeviceID.ToUpper()] = ($_.DriverVersion + '^' + $_.DriverDate)
    }
}
$ipMap = @{}
Get-CimInstance Win32_NetworkAdapterConfiguration -Filter 'IPEnabled = True' | ForEach-Object {
    $v4 = ($_.IPAddress | Where-Object { $_ -match '^\d+\.\d+\.\d+\.\d+$' } | Select-Object -First 1)
    $v6 = ($_.IPAddress | Where-Object { $_ -match ':' } | Select-Object -First 1)
    $sub = ($_.IPSubnet | Where-Object { $_ -match '^\d+\.\d+\.\d+\.\d+$' } | Select-Object -First 1)
    $gw = ($_.DefaultIPGateway | Select-Object -First 1)
    $dns = ($_.DNSServerSearchOrder -join ', ')
    $ipMap[[string]$_.Index] = ($v4 + '^' + $v6 + '^' + $sub + '^' + $gw + '^' + $dns + '^' + $_.DHCPEnabled)
}
Get-CimInstance Win32_NetworkAdapter -Filter 'PhysicalAdapter = True' | ForEach-Object {
    $mbps = if ($_.Speed -gt 0 -and $_.Speed -lt 1000000000000) { [math]::Round($_.Speed / 1000000, 0) } else { 0 }
    $ipinfo = $ipMap[[string]$_.Index]
    $dv = if ($_.PNPDeviceID) { ($drvMap[$_.PNPDeviceID.ToUpper()] -split '\^')[0] } else { '' }
    Write-Output ("NET|" + $_.Manufacturer + "|" + $_.Name + "|" + $_.NetEnabled + "|" + $mbps + "|" + $_.MACAddress + "|" + $ipinfo + "|" + $dv + "|" + $_.PNPDeviceID)
}
Get-CimInstance Win32_SoundDevice | ForEach-Object {
    $di = if ($_.PNPDeviceID) { $drvMap[$_.PNPDeviceID.ToUpper()] } else { '' }
    Write-Output ("AUDIO|" + $_.Name + "|" + $_.Manufacturer + "|" + $_.Status + "|" + $di + "|" + $_.PNPDeviceID)
}
"#;

    let mut gpu_reg_info: HashMap<String, (u64, String, String, String)> = HashMap::new();
    let mut mon_sizes: HashMap<String, (u32, u32, u32)> = HashMap::new();
    let mut mon_conns: HashMap<String, i64> = HashMap::new();

    if let Ok((0, out, _)) = run_ps(ps_script) {
        for line in out.lines() {
            let parts: Vec<&str> = line.split('|').collect();
            match parts.first().copied() {
                Some("UPTIME") if parts.len() >= 4 => {
                    let d = parts[1].trim().parse::<u32>().unwrap_or(0);
                    let h = parts[2].trim().parse::<u32>().unwrap_or(0);
                    let m = parts[3].trim().parse::<u32>().unwrap_or(0);
                    hw.uptime_text = if d > 0 {
                        format!("{d} 天 {h} 小时 {m} 分钟")
                    } else if h > 0 {
                        format!("{h} 小时 {m} 分钟")
                    } else {
                        format!("{m} 分钟")
                    };
                }
                Some("CPU") if parts.len() >= 17 => {
                    let name = clean_hw_field(parts[1]);
                    if !name.is_empty() {
                        hw.cpu.name = name;
                    }
                    let mfr = clean_hw_field(parts[2]);
                    hw.cpu.brand = if mfr.contains("AMD") {
                        "AMD".to_string()
                    } else if mfr.contains("Intel") {
                        "Intel".to_string()
                    } else {
                        mfr
                    };
                    hw.cpu.cores = parts[3].trim().parse().unwrap_or(0);
                    let t = parts[4].trim().parse().unwrap_or(0);
                    if t > 0 {
                        hw.cpu.threads = t;
                    }
                    hw.cpu.max_clock_mhz = parts[5].trim().parse().unwrap_or(0);
                    hw.cpu.ext_clock_mhz = parts[6].trim().parse().unwrap_or(0);
                    let v10: u32 = parts[7].trim().parse().unwrap_or(0);
                    if v10 > 0 {
                        hw.cpu.voltage_v = v10 as f32 / 10.0;
                    }
                    hw.cpu.l1_kb = parts[8].trim().parse().unwrap_or(0);
                    hw.cpu.l2_kb = parts[9].trim().parse().unwrap_or(0);
                    hw.cpu.l3_kb = parts[10].trim().parse().unwrap_or(0);
                    hw.cpu.socket = clean_hw_field(parts[11]);
                    hw.cpu.caption = clean_hw_field(parts[12]);
                    hw.cpu.processor_id = clean_hw_field(parts[13]);
                    let virt = parts[14].trim();
                    hw.cpu.virtualization = if virt.eq_ignore_ascii_case("true") {
                        Some(true)
                    } else if virt.eq_ignore_ascii_case("false") {
                        Some(false)
                    } else {
                        None
                    };
                    hw.cpu.address_width = parts[15].trim().parse().unwrap_or(0);
                    hw.cpu.data_width = parts[16].trim().parse().unwrap_or(0);
                }
                Some("BOARD") if parts.len() >= 5 => {
                    let mfr = clean_hw_field(parts[1]);
                    hw.board.brand = resolve_board_brand(&mfr);
                    hw.board.manufacturer = mfr;
                    hw.board.model = clean_hw_field(parts[2]);
                    hw.board.version = clean_hw_field(parts[3]);
                    let sn = clean_hw_field(parts[4]);
                    if !is_placeholder_oem(&sn) {
                        hw.board.serial = sn;
                    }
                    // Infer chipset family cleanly from authentic board model name when present
                    let up_m = hw.board.model.to_ascii_uppercase();
                    for cs in [
                        "X870E", "X870", "B850", "B840", "X670E", "X670", "B650E", "B650", "A620",
                        "X570", "B550", "A520", "X470", "B450", "Z890", "B860", "H810", "Z790",
                        "B760", "H770", "Z690", "B660", "H670", "H610", "Z590", "B560", "H510",
                        "Z490", "B460", "H410", "Z390", "B365", "B360", "H310", "X299", "TRX50",
                        "TRX40",
                    ] {
                        if up_m.contains(cs) {
                            let prefix = if cs.starts_with(['X', 'A'])
                                || cs.starts_with("B65")
                                || cs.starts_with("B85")
                                || cs.starts_with("B84")
                                || cs.starts_with("B55")
                                || cs.starts_with("B45")
                                || cs.starts_with("TR")
                            {
                                "AMD"
                            } else {
                                "Intel"
                            };
                            hw.board.chipset = format!("{prefix} {cs}");
                            break;
                        }
                    }
                }
                Some("BIOS") if parts.len() >= 5 => {
                    hw.board.bios_vendor = clean_hw_field(parts[1]);
                    hw.board.bios_version = clean_hw_field(parts[2]);
                    let smv = clean_hw_field(parts[3]);
                    if smv != "." && !smv.is_empty() {
                        hw.board.smbios_version = smv;
                    }
                    hw.board.bios_date = fmt_date_yyyy_mm_dd(parts[4]);
                }
                Some("TPM") if parts.len() >= 4 => {
                    let en = parts[1].trim().eq_ignore_ascii_case("true");
                    let act = parts[2].trim().eq_ignore_ascii_case("true");
                    let ver = clean_hw_field(parts[3]);
                    hw.board.tpm_status = if en && act {
                        if ver.is_empty() {
                            "已启用并就绪".to_string()
                        } else {
                            format!("TPM {ver}（已启用）")
                        }
                    } else if !ver.is_empty() {
                        format!("TPM {ver}（未激活）")
                    } else {
                        "未启用".to_string()
                    };
                }
                Some("MEMARR") if parts.len() >= 3 => {
                    hw.mem_total_slots = parts[1].trim().parse().unwrap_or(0);
                    hw.mem_max_capacity_gb = parts[2].trim().parse().unwrap_or(0);
                }
                Some("MEM") if parts.len() >= 16 => {
                    let slot = clean_hw_field(parts[1]);
                    let bank = clean_hw_field(parts[2]);
                    let raw_mfr = clean_hw_field(parts[3]);
                    let part = clean_hw_field(parts[4]);
                    let serial = clean_hw_field(parts[5]);
                    let ddr_code: u32 = parts[6].trim().parse().unwrap_or(0);
                    let ff_code: u32 = parts[7].trim().parse().unwrap_or(0);
                    let cap_gb: f64 = parts[8].trim().parse().unwrap_or(0.0);
                    let cfg_spd: u32 = parts[9].trim().parse().unwrap_or(0);
                    let base_spd: u32 = parts[10].trim().parse().unwrap_or(0);
                    let volt: u32 = parts[11].trim().parse().unwrap_or(0);
                    let min_v: u32 = parts[12].trim().parse().unwrap_or(0);
                    let max_v: u32 = parts[13].trim().parse().unwrap_or(0);
                    let dw: u32 = parts[14].trim().parse().unwrap_or(0);
                    let tw: u32 = parts[15].trim().parse().unwrap_or(0);
                    if cap_gb > 0.0 {
                        hw.memories.push(MemoryModuleDetail {
                            slot,
                            bank,
                            brand: resolve_ram_brand(&raw_mfr, &part),
                            raw_manufacturer: raw_mfr,
                            part_number: if is_placeholder_oem(&part) {
                                String::new()
                            } else {
                                part
                            },
                            serial: if is_placeholder_oem(&serial) {
                                String::new()
                            } else {
                                serial
                            },
                            ddr_type: decode_ddr_type(ddr_code).to_string(),
                            form_factor: decode_form_factor(ff_code).to_string(),
                            capacity_gb: cap_gb,
                            configured_speed_mhz: cfg_spd,
                            base_speed_mhz: base_spd,
                            voltage_mv: volt,
                            min_voltage_mv: min_v,
                            max_voltage_mv: max_v,
                            data_width: dw,
                            total_width: tw,
                        });
                    }
                }
                Some("GPUREG") if parts.len() >= 6 => {
                    let desc = clean_hw_field(parts[1]).to_ascii_lowercase();
                    let q: u64 = parts[2].trim().parse().unwrap_or(0);
                    let bios = clean_hw_field(parts[3]);
                    let chip = clean_hw_field(parts[4]);
                    let inf = clean_hw_field(parts[5]);
                    if !desc.is_empty() {
                        gpu_reg_info.insert(desc, (q, bios, chip, inf));
                    }
                }
                Some("GPU") if parts.len() >= 13 => {
                    let name = clean_hw_field(parts[1]);
                    if name.is_empty() {
                        continue;
                    }
                    let compat = clean_hw_field(parts[2]);
                    let pnp = clean_hw_field(parts[3]);
                    let drv = clean_hw_field(parts[4]);
                    let drv_date = fmt_date_yyyy_mm_dd(parts[5]);
                    let wmi_ram: u64 = parts[6].trim().parse().unwrap_or(0);
                    let rw = clean_hw_field(parts[7]);
                    let rh = clean_hw_field(parts[8]);
                    let hz: u32 = parts[9].trim().parse().unwrap_or(0);
                    let bpp: u32 = parts[10].trim().parse().unwrap_or(0);
                    let dac = clean_hw_field(parts[11]);
                    let status = clean_hw_field(parts[12]);

                    let (reg_ram, vbios, chip_type, inf_name) = gpu_reg_info
                        .get(&name.to_ascii_lowercase())
                        .cloned()
                        .unwrap_or((0, String::new(), String::new(), String::new()));
                    let best_ram = if reg_ram > 0 { reg_ram } else { wmi_ram };
                    let vram_gb = best_ram as f64 / (1024.0 * 1024.0 * 1024.0);

                    let pci_vendor = parse_pci_field(&pnp, "VEN_");
                    let pci_device = parse_pci_field(&pnp, "DEV_");
                    let subsys_vendor = parse_pci_subsys_vendor(&pnp).unwrap_or_default();
                    let is_virtual = pnp.to_ascii_uppercase().starts_with("ROOT\\")
                        || name.to_ascii_lowercase().contains("virtual")
                        || name.to_ascii_lowercase().contains("parsec")
                        || name.to_ascii_lowercase().contains("idd")
                        || name.to_ascii_lowercase().contains("basic display");
                    let brand = if is_virtual {
                        if !is_placeholder_oem(&compat) {
                            format!("{compat}（虚拟显示）")
                        } else {
                            "虚拟显示适配器".to_string()
                        }
                    } else {
                        resolve_gpu_aib_brand(&subsys_vendor, &compat)
                    };

                    let resolution = if !rw.is_empty() && !rh.is_empty() {
                        let s = if hz > 0 {
                            format!("{rw} × {rh} @ {hz} Hz")
                        } else {
                            format!("{rw} × {rh}")
                        };
                        if hw.display_text.is_empty() {
                            hw.display_text = s.clone();
                        }
                        s
                    } else {
                        String::new()
                    };

                    hw.gpus.push(GpuDetail {
                        brand,
                        name,
                        chip_type,
                        dac_type: dac,
                        vram_gb,
                        driver_version: drv,
                        driver_date: drv_date,
                        vbios,
                        inf_name,
                        pnp_id: pnp,
                        pci_vendor,
                        pci_device,
                        subsys_vendor,
                        is_virtual,
                        resolution,
                        refresh_hz: hz,
                        bits_per_pixel: bpp,
                        status,
                        ..Default::default()
                    });
                }
                Some("MSZ") if parts.len() >= 5 => {
                    let inst = clean_hw_field(parts[1]).to_ascii_uppercase();
                    let w: u32 = parts[2].trim().parse().unwrap_or(0);
                    let h: u32 = parts[3].trim().parse().unwrap_or(0);
                    let sig: u32 = parts[4].trim().parse().unwrap_or(0);
                    if !inst.is_empty() {
                        mon_sizes.insert(inst, (w, h, sig));
                    }
                }
                Some("MCON") if parts.len() >= 3 => {
                    let inst = clean_hw_field(parts[1]).to_ascii_uppercase();
                    let tech: i64 = parts[2].trim().parse().unwrap_or(-1);
                    if !inst.is_empty() {
                        mon_conns.insert(inst, tech);
                    }
                }
                Some("MON") if parts.len() >= 8 => {
                    let inst = clean_hw_field(parts[1]).to_ascii_uppercase();
                    let pnp = clean_hw_field(parts[2]);
                    let model = clean_hw_field(parts[3]);
                    let prod = clean_hw_field(parts[4]);
                    let serial = clean_hw_field(parts[5]);
                    let year: u32 = parts[6].trim().parse().unwrap_or(0);
                    let week: u32 = parts[7].trim().parse().unwrap_or(0);
                    let (w_cm, h_cm, sig) = mon_sizes.get(&inst).copied().unwrap_or((0, 0, 0));
                    let diag = if w_cm > 0 && h_cm > 0 {
                        (((w_cm * w_cm + h_cm * h_cm) as f64).sqrt()) / 2.54
                    } else {
                        0.0
                    };
                    let iface = mon_conns
                        .get(&inst)
                        .map(|&c| decode_video_output(c).to_string())
                        .unwrap_or_default();
                    let input_signal = if sig == 1 {
                        "数字信号输入".to_string()
                    } else {
                        "模拟信号输入".to_string()
                    };
                    hw.monitors.push(MonitorDetail {
                        brand: resolve_monitor_brand(&pnp),
                        pnp_code: pnp,
                        model,
                        product_code: prod,
                        serial: if is_placeholder_oem(&serial) {
                            String::new()
                        } else {
                            serial
                        },
                        year,
                        week,
                        width_cm: w_cm,
                        height_cm: h_cm,
                        diagonal_inch: diag,
                        aspect_ratio: compute_aspect_ratio(w_cm, h_cm),
                        interface_type: iface,
                        input_signal,
                    });
                }
                Some("DISK") if parts.len() >= 18 => {
                    let raw_mfr = clean_hw_field(parts[1]);
                    let model = clean_hw_field(parts[2]);
                    if model.is_empty() {
                        continue;
                    }
                    let size_gb: f64 = parts[3].trim().parse().unwrap_or(0.0);
                    let media_code: u32 = parts[4].trim().parse().unwrap_or(0);
                    let bus_code: u32 = parts[5].trim().parse().unwrap_or(0);
                    let fw = clean_hw_field(parts[6]);
                    let sn = clean_hw_field(parts[7]);
                    let health_code: u32 = parts[8].trim().parse().unwrap_or(99);
                    let log_sec: u32 = parts[9].trim().parse().unwrap_or(0);
                    let phy_sec: u32 = parts[10].trim().parse().unwrap_or(0);
                    let rpm: u32 = parts[11].trim().parse().unwrap_or(0);
                    let mut pstyle = String::new();
                    let mut pvols = String::new();
                    if let Some((ps, pv)) = parts[12].split_once('^') {
                        pstyle = clean_hw_field(ps);
                        pvols = clean_hw_field(pv);
                    }
                    let temp: u32 = parts[13].trim().parse().unwrap_or(0);
                    let wear: i32 = parts[14].trim().parse().unwrap_or(-1);
                    let hrs: u32 = parts[15].trim().parse().unwrap_or(0);
                    let rerr: i64 = parts[16].trim().parse().unwrap_or(-1);
                    let werr: i64 = parts[17].trim().parse().unwrap_or(-1);

                    hw.disks.push(DiskDetail {
                        brand: resolve_disk_brand(&raw_mfr, &model),
                        model,
                        size_gb,
                        media_type: decode_media_type(media_code).to_string(),
                        bus_type: decode_bus_type(bus_code).to_string(),
                        firmware: fw,
                        serial: sn,
                        health: decode_health(health_code).to_string(),
                        partition_style: pstyle,
                        logical_sector: log_sec,
                        physical_sector: phy_sec,
                        spindle_rpm: rpm,
                        partitions: pvols,
                        temp_c: (temp > 0 && temp < 150).then_some(temp),
                        wear_pct: (0..=100).contains(&wear).then_some(wear as u32),
                        power_on_hours: (hrs > 0).then_some(hrs),
                        read_errors: (rerr >= 0).then_some(rerr as u64),
                        write_errors: (werr >= 0).then_some(werr as u64),
                        ..Default::default()
                    });
                }
                Some("DISK_FB") if parts.len() >= 7 => {
                    let raw_mfr = clean_hw_field(parts[1]);
                    let model = clean_hw_field(parts[2]);
                    if model.is_empty() {
                        continue;
                    }
                    let size_gb: f64 = parts[3].trim().parse().unwrap_or(0.0);
                    let bus = clean_hw_field(parts[4]);
                    let fw = clean_hw_field(parts[5]);
                    let sn = clean_hw_field(parts[6]);
                    hw.disks.push(DiskDetail {
                        brand: resolve_disk_brand(&raw_mfr, &model),
                        model,
                        size_gb,
                        bus_type: bus,
                        firmware: fw,
                        serial: sn,
                        ..Default::default()
                    });
                }
                Some("NET") if parts.len() >= 9 => {
                    let mfr = clean_hw_field(parts[1]);
                    let name = clean_hw_field(parts[2]);
                    if name.is_empty() {
                        continue;
                    }
                    let connected = parts[3].trim().eq_ignore_ascii_case("true");
                    let mbps: u64 = parts[4].trim().parse().unwrap_or(0);
                    let mac = clean_hw_field(parts[5]);
                    let ip_segs: Vec<&str> = parts[6].split('^').collect();
                    let ipv4 = ip_segs
                        .first()
                        .map(|s| clean_hw_field(s))
                        .unwrap_or_default();
                    let ipv6 = ip_segs
                        .get(1)
                        .map(|s| clean_hw_field(s))
                        .unwrap_or_default();
                    let subnet = ip_segs
                        .get(2)
                        .map(|s| clean_hw_field(s))
                        .unwrap_or_default();
                    let gateway = ip_segs
                        .get(3)
                        .map(|s| clean_hw_field(s))
                        .unwrap_or_default();
                    let dns = ip_segs
                        .get(4)
                        .map(|s| clean_hw_field(s))
                        .unwrap_or_default();
                    let dhcp_enabled = ip_segs.get(5).and_then(|s| {
                        let t = s.trim();
                        if t.eq_ignore_ascii_case("true") {
                            Some(true)
                        } else if t.eq_ignore_ascii_case("false") {
                            Some(false)
                        } else {
                            None
                        }
                    });
                    let driver_version = clean_hw_field(parts[7]);
                    let pnp_id = clean_hw_field(parts[8]);
                    let low = name.to_ascii_lowercase();
                    let is_virtual = low.contains("vmware")
                        || low.contains("virtual")
                        || low.contains("hyper-v")
                        || low.contains("vbox")
                        || low.contains("tap-")
                        || low.contains("wintun")
                        || low.contains("zerotier")
                        || low.contains("tailscale")
                        || low.contains("loopback")
                        || low.contains("bluetooth device");
                    hw.networks.push(NetAdapterDetail {
                        brand: mfr,
                        name,
                        is_virtual,
                        connected,
                        speed_mbps: mbps,
                        mac,
                        ipv4,
                        ipv6,
                        subnet,
                        gateway,
                        dns,
                        dhcp_enabled,
                        driver_version,
                        pnp_id,
                    });
                }
                Some("AUDIO") if parts.len() >= 6 => {
                    let name = clean_hw_field(parts[1]);
                    if name.is_empty() {
                        continue;
                    }
                    let mfr = clean_hw_field(parts[2]);
                    let status = clean_hw_field(parts[3]);
                    let mut dv = String::new();
                    let mut dd = String::new();
                    if let Some((v, d)) = parts[4].split_once('^') {
                        dv = clean_hw_field(v);
                        dd = fmt_date_yyyy_mm_dd(d);
                    }
                    let pnp_id = clean_hw_field(parts[5]);
                    if !hw
                        .audios
                        .iter()
                        .any(|a| a.name.eq_ignore_ascii_case(&name) && a.pnp_id == pnp_id)
                    {
                        hw.audios.push(AudioDetail {
                            name,
                            manufacturer: mfr,
                            status,
                            driver_version: dv,
                            driver_date: dd,
                            pnp_id,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    // Merge native pure user-mode CPUID, SMBIOS, CfgMgr32 PCIe, NVML & NVMe SMART probes.
    enrich_with_native_probes(&mut hw);

    // Sort physical GPUs before virtual adapters, and physical NICs before virtual NICs.
    hw.gpus.sort_by_key(|g| g.is_virtual);
    hw.networks.sort_by_key(|n| (n.is_virtual, !n.connected));

    hw
}

fn enrich_with_native_probes(hw: &mut HardwareOverview) {
    // 1. Native x86_64 CPUID + live per-core frequency
    let ncpu = wa_win::hardware_native::probe_cpu_native();
    if hw.cpu.name.is_empty() && !ncpu.brand_string.is_empty() {
        hw.cpu.name = ncpu.brand_string.clone();
    }
    hw.cpu.vendor = ncpu.vendor;
    hw.cpu.family = ncpu.family;
    hw.cpu.model = ncpu.model;
    hw.cpu.stepping = ncpu.stepping;
    hw.cpu.instructions = ncpu.instructions;
    hw.cpu.l1d_kb = ncpu.l1d_kb;
    hw.cpu.l1i_kb = ncpu.l1i_kb;
    hw.cpu.l1d_ways = ncpu.l1d_ways;
    hw.cpu.l2_ways = ncpu.l2_ways;
    hw.cpu.l3_ways = ncpu.l3_ways;
    if hw.cpu.l1_kb == 0 && (ncpu.l1d_kb > 0 || ncpu.l1i_kb > 0) {
        hw.cpu.l1_kb = (ncpu.l1d_kb + ncpu.l1i_kb) * hw.cpu.cores.max(1);
    }
    if hw.cpu.l2_kb == 0 && ncpu.l2_kb > 0 {
        hw.cpu.l2_kb = ncpu.l2_kb * hw.cpu.cores.max(1);
    }
    if hw.cpu.l3_kb == 0 && ncpu.l3_kb > 0 {
        hw.cpu.l3_kb = ncpu.l3_kb;
    }
    hw.cpu.current_mhz = ncpu.current_mhz;
    hw.cpu.core_freqs_mhz = ncpu.core_freqs_mhz;
    if hw.cpu.max_clock_mhz == 0 && ncpu.max_mhz > 0 {
        hw.cpu.max_clock_mhz = ncpu.max_mhz;
    }

    // 2. Native raw SMBIOS fallback (BIOS / Board / CPU Voltage & Socket / Memory DIMMs)
    let smbios = wa_win::hardware_native::probe_smbios_native();
    if hw.board.smbios_version.is_empty() && !smbios.smbios_version.is_empty() {
        hw.board.smbios_version = smbios.smbios_version;
    }
    if hw.board.bios_vendor.is_empty() && !smbios.bios_vendor.is_empty() {
        hw.board.bios_vendor = smbios.bios_vendor;
    }
    if hw.board.bios_version.is_empty() && !smbios.bios_version.is_empty() {
        hw.board.bios_version = smbios.bios_version;
    }
    if hw.board.bios_date.is_empty() && !smbios.bios_date.is_empty() {
        hw.board.bios_date = smbios.bios_date;
    }
    if hw.board.manufacturer.is_empty() && !smbios.board_manufacturer.is_empty() {
        hw.board.manufacturer = smbios.board_manufacturer.clone();
        hw.board.brand = resolve_board_brand(&smbios.board_manufacturer);
    }
    if hw.board.model.is_empty() && !smbios.board_product.is_empty() {
        hw.board.model = smbios.board_product;
    }
    if hw.cpu.socket.is_empty() && !smbios.cpu_socket.is_empty() {
        hw.cpu.socket = smbios.cpu_socket;
    }
    if hw.cpu.ext_clock_mhz == 0 && smbios.cpu_ext_clock_mhz > 0 {
        hw.cpu.ext_clock_mhz = smbios.cpu_ext_clock_mhz;
    }
    if hw.cpu.voltage_v <= 0.0 && smbios.cpu_voltage_v > 0.0 {
        hw.cpu.voltage_v = smbios.cpu_voltage_v;
    }
    if hw.mem_total_slots == 0 && smbios.total_mem_slots > 0 {
        hw.mem_total_slots = smbios.total_mem_slots;
    }
    if hw.mem_max_capacity_gb == 0 && smbios.max_mem_capacity_gb > 0 {
        hw.mem_max_capacity_gb = smbios.max_mem_capacity_gb;
    }
    if hw.memories.is_empty() && !smbios.dimms.is_empty() {
        for d in smbios.dimms {
            let cap_gb = d.size_mb as f64 / 1024.0;
            hw.memories.push(MemoryModuleDetail {
                slot: d.slot,
                bank: d.bank,
                brand: resolve_ram_brand(&d.manufacturer, &d.part_number),
                raw_manufacturer: d.manufacturer,
                part_number: d.part_number,
                serial: d.serial,
                ddr_type: decode_ddr_type(d.smbios_mem_type).to_string(),
                form_factor: decode_form_factor(d.form_factor).to_string(),
                capacity_gb: cap_gb,
                configured_speed_mhz: d.configured_speed_mhz,
                base_speed_mhz: d.base_speed_mhz,
                voltage_mv: d.configured_voltage_mv,
                min_voltage_mv: d.min_voltage_mv,
                max_voltage_mv: d.max_voltage_mv,
                data_width: d.data_width,
                total_width: d.total_width,
            });
        }
    }

    // 3. Universal PCIe link (CfgMgr32) + NVIDIA NVML live GPU telemetry
    for g in &mut hw.gpus {
        if !g.is_virtual
            && let Some(link) = wa_win::hardware_native::probe_gpu_pcie_link(&g.pnp_id)
        {
            g.pcie_link = link.format_label();
        }
    }
    let nv_live = wa_win::hardware_native::probe_nvidia_live();
    apply_nvidia_telemetry(&mut hw.gpus, &nv_live);

    // 4. Native NVMe SMART / Health Log Page 0x02
    let nvme_list = wa_win::hardware_native::probe_nvme_health_all();
    for nv in nvme_list {
        let nv_ser = nv.serial.trim().to_ascii_lowercase();
        let nv_mod = nv.model.trim().to_ascii_lowercase();
        let matched = hw.disks.iter_mut().find(|d| {
            let ds = d.serial.trim().to_ascii_lowercase();
            let dm = d.model.trim().to_ascii_lowercase();
            (!nv_ser.is_empty() && !ds.is_empty() && (ds.contains(&nv_ser) || nv_ser.contains(&ds)))
                || (!nv_mod.is_empty()
                    && !dm.is_empty()
                    && (dm.contains(&nv_mod) || nv_mod.contains(&dm)))
        });
        if let Some(d) = matched {
            if nv.temp_c.is_some() {
                d.temp_c = nv.temp_c;
            }
            if nv.wear_pct.is_some() {
                d.wear_pct = nv.wear_pct;
            }
            if nv.avail_spare_pct.is_some() {
                d.avail_spare_pct = nv.avail_spare_pct;
            }
            if nv.data_read_gb.is_some() {
                d.data_read_gb = nv.data_read_gb;
            }
            if nv.data_written_gb.is_some() {
                d.data_written_gb = nv.data_written_gb;
            }
            if nv.power_cycles.is_some() {
                d.power_cycles = nv.power_cycles;
            }
            if let Some(h) = nv.power_on_hours
                && h > 0
            {
                d.power_on_hours = Some(h.min(u32::MAX as u64) as u32);
            }
            if nv.unsafe_shutdowns.is_some() {
                d.unsafe_shutdowns = nv.unsafe_shutdowns;
            }
            if let Some(err) = nv.media_errors
                && d.read_errors.is_none()
            {
                d.read_errors = Some(err);
            }
        }
    }
}

fn apply_nvidia_telemetry(
    gpus: &mut [GpuDetail],
    nv_list: &[wa_win::hardware_native::GpuLiveTelemetry],
) {
    for nv in nv_list {
        let target = gpus.iter_mut().find(|g| {
            !g.is_virtual
                && ((!nv.pci_device.is_empty()
                    && g.pci_vendor.eq_ignore_ascii_case("10DE")
                    && g.pci_device.eq_ignore_ascii_case(&nv.pci_device))
                    || (!nv.name.is_empty()
                        && g.name
                            .to_ascii_lowercase()
                            .contains(&nv.name.to_ascii_lowercase())))
        });
        if let Some(g) = target {
            if !nv.vbios.is_empty() {
                g.vbios = nv.vbios.clone();
            }
            if !nv.cuda_cc.is_empty() {
                g.cuda_cc = nv.cuda_cc.clone();
            }
            g.graphics_clock_mhz = nv.graphics_clock_mhz;
            g.max_graphics_clock_mhz = nv.max_graphics_clock_mhz;
            g.mem_clock_mhz = nv.mem_clock_mhz;
            g.max_mem_clock_mhz = nv.max_mem_clock_mhz;
            g.temp_c = nv.temp_c;
            g.fan_pct = nv.fan_pct;
            g.power_w = nv.power_w;
            g.power_limit_w = nv.power_limit_w;
            g.gpu_util_pct = nv.gpu_util_pct;
            g.mem_util_pct = nv.mem_util_pct;
            g.vram_used_mb = nv.vram_used_mb;
            g.vram_total_mb = nv.vram_total_mb;
            let pcie_s = nv.pcie.format_label();
            if !pcie_s.is_empty() {
                g.pcie_link = pcie_s;
            }
        }
    }
}

/// Fast (<2ms) live sensor update for CPU per-core frequencies & GPU clocks/temps/power/PCIe.
pub fn apply_live_hw_sensors(
    hw: &mut HardwareOverview,
    cpu_cur: u32,
    cpu_freqs: Vec<u32>,
    nv_live: &[wa_win::hardware_native::GpuLiveTelemetry],
) {
    if cpu_cur > 0 {
        hw.cpu.current_mhz = cpu_cur;
    }
    if !cpu_freqs.is_empty() {
        hw.cpu.core_freqs_mhz = cpu_freqs;
    }
    apply_nvidia_telemetry(&mut hw.gpus, nv_live);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_pci_aib_gpu_brands_including_domestic_vendors() {
        let pnp = r"PCI\VEN_10DE&DEV_2484&SUBSYS_14017377&REV_A1\4&1BABDF5B&0&0009";
        let sub = parse_pci_subsys_vendor(pnp).unwrap();
        assert_eq!(sub, "7377");
        assert_eq!(resolve_gpu_aib_brand(&sub, "NVIDIA"), "七彩虹 Colorful");
        assert_eq!(resolve_gpu_aib_brand("1EAE", "AMD"), "盈通 Yeston");
        assert_eq!(resolve_gpu_aib_brand("1B4C", "NVIDIA"), "影驰 GALAX");
        assert_eq!(resolve_gpu_aib_brand("FFFF", "CustomOEM"), "CustomOEM");
    }

    #[test]
    fn resolves_niche_ram_monitor_and_disk_brands_and_preserves_unknown() {
        assert_eq!(
            resolve_ram_brand("Gloway", "VGM5UX52C40AG-DTACW"),
            "光威 Gloway"
        );
        assert_eq!(resolve_ram_brand("0707", ""), "金百达 KingBank");
        assert_eq!(resolve_ram_brand("RareBrandMem", ""), "RareBrandMem");
        assert_eq!(decode_ddr_type(34), "DDR5");
        assert_eq!(decode_ddr_type(26), "DDR4");

        assert_eq!(resolve_monitor_brand("SAC"), "盛色 SANC");
        assert_eq!(resolve_monitor_brand("TIT"), "泰坦军团 TITAN ARMY");
        assert_eq!(resolve_monitor_brand("XYZ"), "XYZ");

        assert_eq!(
            resolve_disk_brand("", "Lexar SSD NM610PRO 500GB"),
            "雷克沙 Lexar"
        );
        assert_eq!(
            resolve_disk_brand("", "ZhiTai TiPlus7100 2TB"),
            "致态 ZhiTai"
        );
        assert_eq!(resolve_disk_brand("", "SSD 410GB"), "");
    }
}
