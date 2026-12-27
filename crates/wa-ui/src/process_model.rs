//! Process classification, same-name grouping, sorting, and cached native
//! exe icon extraction (`Arc<RenderImage>` with BGRA conversion).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::RenderImage;
use wa_core::{ProcessKey, ProcessRow};

use crate::i18n::{self, tr};
use crate::icons::rgba_to_themed_icon_image;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortCol {
    Name,
    Pid,
    Priority,
    Cpu,
    Disk,
    Memory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProcCategory {
    Apps,
    Background,
    System,
}

impl ProcCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Apps => tr("应用", "Apps"),
            Self::Background => tr("后台进程", "Background processes"),
            Self::System => tr("Windows 进程", "Windows processes"),
        }
    }
}

/// Owned flattened display row for GPUI `uniform_list`.
#[derive(Clone, Debug)]
pub enum DisplayItem {
    Section {
        cat: ProcCategory,
        count: usize,
    },
    Group {
        key: String,
        name: String,
        path: Option<String>,
        count: usize,
        expanded: bool,
        total_cpu: f32,
        total_disk: u64,
        total_mem: u64,
        priority_label: Option<&'static str>,
        first_key: ProcessKey,
    },
    Process {
        row: ProcessRow,
        indented: bool,
    },
}

fn process_is_system(row: &ProcessRow) -> bool {
    if row.key.pid <= 4 {
        return true;
    }
    let lower_name = row.name.to_ascii_lowercase();
    if matches!(
        lower_name.as_str(),
        "system"
            | "registry"
            | "idle"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "winlogon.exe"
            | "services.exe"
            | "lsass.exe"
            | "svchost.exe"
            | "dwm.exe"
            | "fontdrvhost.exe"
            | "memory compression"
            | "spoolsv.exe"
            | "lsaiso.exe"
            | "secure system"
            | "msmpeng.exe"
            | "nissrv.exe"
            | "securityhealthservice.exe"
            | "sgrmbroker.exe"
    ) {
        return true;
    }
    if let Some(path) = row.path.as_deref() {
        let lp = path.to_ascii_lowercase();
        if lp.starts_with(r"c:\windows\system32\")
            || lp.starts_with(r"c:\windows\syswow64\")
            || lp.starts_with(r"c:\windows\winsxs\")
        {
            return true;
        }
    }
    false
}

/// Windows UWP/Shell overlay & input hosts that own a persistent top-level
/// `CoreWindow` (often DWM-cloaked, or briefly uncloaked while IME/Start/Search
/// is open). Task Manager never classifies these under "Apps".
fn process_is_shell_overlay_host(row: &ProcessRow) -> bool {
    let lower_name = row.name.to_ascii_lowercase();
    if matches!(
        lower_name.as_str(),
        "textinputhost.exe"
            | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe"
            | "searchhost.exe"
            | "searchapp.exe"
            | "searchui.exe"
            | "lockapp.exe"
            | "shellhost.exe"
            | "peopleexperiencehost.exe"
            | "screenclippinghost.exe"
            | "widgets.exe"
            | "widgetservice.exe"
            | "crossdeviceresume.exe"
            | "systemsettingsbroker.exe"
    ) {
        return true;
    }
    if let Some(path) = row.path.as_deref() {
        let lp = path.to_ascii_lowercase();
        if lp.contains(r"\windows\systemapps\") && lower_name.ends_with("host.exe") {
            return true;
        }
    }
    false
}

pub fn classify_process(row: &ProcessRow, window_pids: &HashSet<u32>) -> ProcCategory {
    if !process_is_shell_overlay_host(row) && window_pids.contains(&row.key.pid) {
        return ProcCategory::Apps;
    }
    if process_is_system(row) {
        return ProcCategory::System;
    }
    ProcCategory::Background
}

fn quant_mb(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

fn group_priority_label(members: &[&ProcessRow]) -> Option<&'static str> {
    let first = members.first()?.priority;
    if members.iter().all(|r| r.priority == first) {
        first.map(i18n::priority_label)
    } else {
        Some(tr("混合", "Mixed"))
    }
}

fn sort_rows(rows: &mut [&ProcessRow], col: SortCol, asc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            SortCol::Name => a
                .name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase()),
            SortCol::Pid => a.key.pid.cmp(&b.key.pid),
            SortCol::Priority => a
                .priority
                .map(|c| c as u8)
                .unwrap_or(255)
                .cmp(&b.priority.map(|c| c as u8).unwrap_or(255)),
            SortCol::Cpu => {
                let ca = (a.cpu_percent * 10.0).round() as i32;
                let cb = (b.cpu_percent * 10.0).round() as i32;
                ca.cmp(&cb)
            }
            SortCol::Disk => (a.disk_bytes_per_sec / 1024).cmp(&(b.disk_bytes_per_sec / 1024)),
            SortCol::Memory => quant_mb(a.private_bytes).cmp(&quant_mb(b.private_bytes)),
        };
        let ord = if asc { ord } else { ord.reverse() };
        ord.then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
        .then_with(|| a.key.pid.cmp(&b.key.pid))
    });
}

fn sort_groups(groups: &mut [(String, Vec<&ProcessRow>)], col: SortCol, asc: bool) {
    groups.sort_by(|(na, a), (nb, b)| {
        let ord = match col {
            SortCol::Name => na.cmp(nb),
            SortCol::Pid => a[0].key.pid.cmp(&b[0].key.pid),
            SortCol::Priority => a[0]
                .priority
                .map(|c| c as u8)
                .unwrap_or(255)
                .cmp(&b[0].priority.map(|c| c as u8).unwrap_or(255)),
            SortCol::Cpu => {
                let ca = (a.iter().map(|r| r.cpu_percent).sum::<f32>() * 10.0).round() as i32;
                let cb = (b.iter().map(|r| r.cpu_percent).sum::<f32>() * 10.0).round() as i32;
                ca.cmp(&cb)
            }
            SortCol::Disk => {
                let da: u64 = a.iter().map(|r| r.disk_bytes_per_sec).sum::<u64>() / 1024;
                let db: u64 = b.iter().map(|r| r.disk_bytes_per_sec).sum::<u64>() / 1024;
                da.cmp(&db)
            }
            SortCol::Memory => {
                let ma = quant_mb(a.iter().map(|r| r.private_bytes).sum());
                let mb = quant_mb(b.iter().map(|r| r.private_bytes).sum());
                ma.cmp(&mb)
            }
        };
        let ordered = if asc { ord } else { ord.reverse() };
        ordered.then_with(|| na.cmp(nb))
    });
}

fn push_grouped(
    out: &mut Vec<DisplayItem>,
    cat: ProcCategory,
    mut bucket: Vec<&ProcessRow>,
    grouped_view: bool,
    expanded_groups: &HashSet<String>,
    sort_col: SortCol,
    sort_asc: bool,
) {
    if bucket.is_empty() {
        return;
    }
    out.push(DisplayItem::Section {
        cat,
        count: bucket.len(),
    });
    if !grouped_view {
        sort_rows(&mut bucket, sort_col, sort_asc);
        for row in bucket {
            out.push(DisplayItem::Process {
                row: row.clone(),
                indented: false,
            });
        }
        return;
    }
    let mut groups: HashMap<String, Vec<&ProcessRow>> = HashMap::new();
    for row in bucket {
        groups
            .entry(row.name.to_ascii_lowercase())
            .or_default()
            .push(row);
    }
    let mut group_vec: Vec<(String, Vec<&ProcessRow>)> = groups.into_iter().collect();
    sort_groups(&mut group_vec, sort_col, sort_asc);
    for (gkey, mut members) in group_vec {
        if members.len() == 1 {
            out.push(DisplayItem::Process {
                row: members[0].clone(),
                indented: false,
            });
        } else {
            sort_rows(&mut members, sort_col, sort_asc);
            let expanded = expanded_groups.contains(&gkey);
            let total_cpu: f32 = members.iter().map(|r| r.cpu_percent).sum();
            let total_disk: u64 = members.iter().map(|r| r.disk_bytes_per_sec).sum();
            let total_mem: u64 = members.iter().map(|r| r.private_bytes).sum();
            let priority_label = group_priority_label(&members);
            let path = members.iter().find_map(|r| r.path.clone());
            out.push(DisplayItem::Group {
                key: gkey,
                name: members[0].name.clone(),
                path,
                count: members.len(),
                expanded,
                total_cpu,
                total_disk,
                total_mem,
                priority_label,
                first_key: members[0].key,
            });
            if expanded {
                for row in members {
                    out.push(DisplayItem::Process {
                        row: row.clone(),
                        indented: true,
                    });
                }
            }
        }
    }
}

pub fn build_display_items(
    rows: &[&ProcessRow],
    window_pids: &HashSet<u32>,
    grouped_view: bool,
    expanded_groups: &HashSet<String>,
    sort_col: SortCol,
    sort_asc: bool,
) -> Vec<DisplayItem> {
    let mut buckets: [Vec<&ProcessRow>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for row in rows {
        let idx = match classify_process(row, window_pids) {
            ProcCategory::Apps => 0,
            ProcCategory::Background => 1,
            ProcCategory::System => 2,
        };
        buckets[idx].push(*row);
    }
    let mut out = Vec::with_capacity(rows.len() + 6);
    for (cat, bucket) in [
        (ProcCategory::Apps, std::mem::take(&mut buckets[0])),
        (ProcCategory::Background, std::mem::take(&mut buckets[1])),
        (ProcCategory::System, std::mem::take(&mut buckets[2])),
    ] {
        push_grouped(
            &mut out,
            cat,
            bucket,
            grouped_view,
            expanded_groups,
            sort_col,
            sort_asc,
        );
    }
    out
}

pub fn format_mem_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 100.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}

pub fn format_disk_rate(bps: u64) -> String {
    if bps >= 1024 * 1024 {
        format!("{:.1} MB/s", bps as f64 / (1024.0 * 1024.0))
    } else if bps >= 1024 {
        format!("{:.0} KB/s", bps as f64 / 1024.0)
    } else {
        "0 KB/s".to_string()
    }
}

type ExeIconCache = HashMap<(String, bool), Option<Arc<RenderImage>>>;

thread_local! {
    static EXE_ICON_CACHE: RefCell<ExeIconCache> = RefCell::new(HashMap::new());
}

const MAX_EXE_ICON_CACHE: usize = 256;

/// Bounded process icon cache (evicts when exceeding 256 entries; cleared on
/// minimize/tray hibernation to keep idle RAM flat over long sessions).
pub fn cached_exe_icon(path: &str, _size: u32) -> Option<Arc<RenderImage>> {
    if path.is_empty() {
        return None;
    }
    let dark = crate::theme::pal().dark;
    let key = (path.to_ascii_lowercase(), dark);
    EXE_ICON_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if let Some(cached) = map.get(&key) {
            return cached.clone();
        }
        if map.len() >= MAX_EXE_ICON_CACHE {
            map.clear();
        }
        let img = wa_app::extract_process_icon_rgba(path)
            .and_then(|(w, h, rgba)| rgba_to_themed_icon_image(w, h, rgba, 32, dark));
        map.insert(key, img.clone());
        img
    })
}

/// Release cached process icon textures when minimizing/hiding into tray.
pub fn clear_exe_icon_cache() {
    EXE_ICON_CACHE.with(|c| c.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_row(pid: u32, name: &str, path: Option<&str>) -> ProcessRow {
        ProcessRow {
            key: ProcessKey { pid, created: 1 },
            name: name.to_string(),
            path: path.map(|s| s.to_string()),
            priority: None,
            affinity_mask: None,
            cpu_percent: 0.0,
            disk_bytes_per_sec: 0,
            private_bytes: 0,
            working_set_bytes: 0,
            threads: 1,
            io_priority: None,
            memory_priority: None,
            efficiency_mode: None,
            gpu_priority: None,
            thread_boost_disabled: None,
            cpu_sets: None,
            session_id: Some(1),
        }
    }

    #[test]
    fn shell_overlay_hosts_are_never_classified_as_apps() {
        let mut window_pids = HashSet::new();
        window_pids.insert(8900);
        window_pids.insert(11664);

        let tih = fake_row(
            8900,
            "TextInputHost.exe",
            Some(
                r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\TextInputHost.exe",
            ),
        );
        assert_eq!(
            classify_process(&tih, &window_pids),
            ProcCategory::Background
        );

        let chrome = fake_row(
            11664,
            "chrome.exe",
            Some(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
        );
        assert_eq!(classify_process(&chrome, &window_pids), ProcCategory::Apps);
    }
}
