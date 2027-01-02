<div align="center">

# WinAtelier

**All-in-One Open-Source Portable Performance & System Optimization Suite for Windows**

<p>
  <a href="./README.md">简体中文</a> · <b>English</b>
</p>

<p>
  <a href="https://github.com/XiaoQAQ10086/winatelier/releases"><img src="https://img.shields.io/badge/Version-V%200.2.0-007AFF?style=flat-square" alt="Version V 0.2.0"></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-0078D6?style=flat-square&logo=windows" alt="Windows 10/11 x64">
  <img src="https://img.shields.io/badge/Portable-Single%20EXE-16A34A?style=flat-square" alt="Portable">
  <img src="https://img.shields.io/badge/Zero%20Telemetry-No%20AppData%20%2F%20No%20Registry-475569?style=flat-square" alt="No Telemetry">
  <a href="#license"><img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-6366F1?style=flat-square" alt="License"></a>
</p>

<p>
  <a href="https://github.com/XiaoQAQ10086/winatelier/releases"><img src="https://img.shields.io/badge/GitHub%20Releases-Download-181717?style=for-the-badge&logo=github" alt="GitHub Releases"></a>
  &nbsp;
  <a href="https://pan.quark.cn/s/b8e174b5bed7"><img src="https://img.shields.io/badge/Quark%20Drive-Mirror-0066FF?style=for-the-badge" alt="Quark Drive"></a>
  &nbsp;
  <a href="https://pan.baidu.com/s/1e9lt21o_cMXPqo5LqUy1vg?pwd=1234"><img src="https://img.shields.io/badge/Baidu%20Drive-Code%201234-2932E1?style=for-the-badge" alt="Baidu Drive"></a>
</p>

</div>

> [!NOTE]
> **Development Status**: WinAtelier is actively developed and continuously refined (current version **`V 0.2.0`**). If you encounter an issue on a specific Windows build, please export the diagnostic log from the **Logs** page and report it via [Issues](https://github.com/XiaoQAQ10086/winatelier/issues).

---

## 🎬 Showcase Video

<div align="center">

<!--
  [How to embed the promo video on GitHub in 2 steps]
  1. Open README_EN.md (or any GitHub Issue editor) on github.com and drag-and-drop:
     promo-video/out/WinAtelier-Promo-GitHub.mp4 (4.96 MB, 1080p — well under GitHub's 10 MB limit)
  2. Replace the line below with the generated https://github.com/user-attachments/assets/... URL to render the native HD video player.
-->

<!-- Replace this line with the GitHub user-attachments URL after dragging promo-video/out/WinAtelier-Promo-GitHub.mp4 -->
> 🎥 **60s 1080p Product Showcase**: Upload `promo-video/out/WinAtelier-Promo-GitHub.mp4` via GitHub's editor to embed the native player right here.

</div>

---

## 📥 Download

| Channel | Link | Notes |
| :--- | :--- | :--- |
| **GitHub Releases** | [Open Releases](https://github.com/XiaoQAQ10086/winatelier/releases) | Official releases with full changelogs and SHA-256 checksums |
| **Quark Drive** | [Open Quark Drive](https://pan.quark.cn/s/b8e174b5bed7) | Fast direct mirror for Mainland China |
| **Baidu Netdisk** | [Open Baidu Drive](https://pan.baidu.com/s/1e9lt21o_cMXPqo5LqUy1vg?pwd=1234) | Access code: **`1234`** |

**Portable Design:**
- **Zero Runtime Dependencies**: Single native executable with statically linked MSVC CRT — no .NET, VC++ Redistributable, WebView2, or Python required
- **Strict Local Data Isolation**: All settings, rules, backups, and diagnostic logs stay strictly inside the `data\` folder next to `winatelier.exe`, never in `C:\Users\...\AppData` or the Windows Registry; copy the folder to migrate
- **Zero-Residue Uninstall**: Built-in uninstaller cleans all startup launchers, shortcuts, registry autostart entries, and the entire portable directory
- **Ultra-Low Idle Footprint**: Automatically pauses UI polling and trims its working set memory when minimized to the system tray or occluded by fullscreen games/apps (~`0%` idle CPU)

---

## ✨ Core Features

| Area | Module | Highlights |
| :--- | :--- | :--- |
| **Performance** | **Process Manager** | Real-time CPU / RAM / Disk throughput, grouped & flat views, live CPU priority & affinity (P/E-core & SMT aware), I/O / Memory / GPU priority, Windows 11 Efficiency Mode (EcoQoS), and working-set trimming |
| **Performance** | **Rules Center** | Per-process persistent automation rules (priority, affinity, EcoQoS, CPU limiter, instance cap, keep-awake, power plan binding, watchdog restart) enforced automatically in the background |
| **Performance** | **Memory Cleaner** | Native Windows NT memory APIs covering all 8 kernel regions with Gaming / Balanced / Deep / Custom presets, threshold/scheduled auto-clean, and tray quick-clean integration |
| **Maintenance** | **Uninstaller & Cleaner** | Deep app uninstaller with post-uninstall leftover scanning; Windows & 17 browser junk categories + 16 registry cleaner categories (with pre-scan ACL checks); multi-hash/signature verifier & secure file shredder |
| **Maintenance** | **System Manager** | 8 unified managers: Startup Items, Store Apps (4-step clean removal), Services & Kernel Drivers (separated), Scheduled Tasks, Installed Components, Context Menu, Windows Updates (KB), and Browser Extensions |
| **Maintenance** | **WebView2 Lite** | Downloads official Microsoft installers with mandatory Authenticode signature verification, cleanly replaces existing installs with a trimmed runtime, manages EdgeUpdate & telemetry, and provides full Edge/WebView2 removal |
| **Tuning & Power** | **System Tuning** | Categorized reversible registry tweaks, 14 system/kernel switches (VBS, TCP BBR2, DEP, Memory Compression, Hibernation, Reserved Storage, etc.), Edge startup/service controls, and Defender management — with real host state readback and automatic Win10/Win11 build compatibility guards |
| **Tuning & Power** | **Power Plans** | Full tree of Windows power settings (including hidden settings, double-click to jump to Registry) and Power Mode Overlays, simultaneous AC/DC columns, plan lock watchdog, and portable JSON/XML import & export |
| **Tuning & Power** | **Backup & Restore** | Chronological management of all System Tuning snapshots (selective per-item restore; automatically pruned when manually reverted) and Cleaner/Uninstaller backups |
| **Hardware & UX** | **Hardware Overview & Tools** | Pure user-mode, driver-free hardware inspection across 8 dedicated detail pages (`CPUID` instruction sets, live PDH per-core frequencies, `CfgMgr32` PCIe link width/gen, `NVML` GPU telemetry, `SMBIOS` firmware tables, `NVMe` SMART health); `Ctrl+K` global command search, full diagnostic log export, and rate-limit-free update checks |

<details>
<summary><b>Expand Detailed Capabilities</b></summary>

### 1. Performance Scheduling & Memory Management
- **Process Manager**: Virtualized table with always-visible scrollbar, real app icons, DWM cloaked-window filtering (prevents hidden UWP shell hosts from polluting Apps), and batch group context actions.
- **Memory Cleaner**: Supports Working Sets, System File Cache, Priority-0 Standby List, Standby List, Combine Memory Lists, Registry Cache, Modified Page List, and Modified File Cache Flush.

### 2. Deep Uninstaller & System Management
- **Uninstaller & Cleaner**: Invokes each app's native uninstaller first, then scans for leftover files and registry keys; optional pre-clean backups are centralized under **Backup & Restore**.
- **System Manager**: Consistent app icons, toggle switches, aligned action columns (Open Location / Open Registry / Uninstall), full context menus, and one-click "Hide Microsoft Entries" filtering.

### 3. System Tuning, Power Plans & Safe Rollback
- **Honest Live Readback & OS Compatibility Guard**: Every tweak reads live registry/OS values directly without guessing. OS build detection automatically identifies Windows 10 vs Windows 11-only items and disables inapplicable options cleanly.
- **Transactional Backups**: Every change exports original registry values and UTF-16 `.reg` snapshots before writing and verifies readback afterward.
- **Power Plans**: Exposes all hidden power settings; importing shared plans creates a new independent plan without overwriting system defaults (Balanced / High Performance / Power Saver)

### 4. Driver-Free Hardware Inspection & Diagnostics
- 100% user-mode hardware probes with zero kernel drivers and zero anti-cheat conflicts; exports `RTSSHooksCompatibility` to prevent RivaTuner/Afterburner OSD overlays from obstructing the window.
- Built-in session logging captures previous + current sessions, Windows Build/EditionID, hardware summary, all System Tuning operations, and panic traces into a one-click UTF-8 diagnostic export.

</details>

---

## 🏗️ Architecture

Strictly layered multi-crate Rust workspace enforced by automated architecture guardrail tests (`crates/wa-ui/tests/arch_guard.rs`):

| Crate | Responsibility |
| :--- | :--- |
| `wa-compat` | Windows build detection & cross-version capability matrix (pure Rust, zero Win32) |
| `wa-core` | Pure domain models, rule schemas, and policy logic (zero Win32) |
| `wa-win` | Sole crate permitted to contain `unsafe` Win32 API bindings (processes, registry, services, tasks, memory, hardware, power, WinHTTP, etc.) |
| `wa-engine` | Background rule enforcement engine & session audit log |
| `wa-feature-process` | Process monitoring, live tuning, and rule execution |
| `wa-feature-uninstall` | Uninstaller, leftover scanner, junk/registry cleaners, 8 system managers, and file tools |
| `wa-feature-tweak` | System tuning, extended rules, WebView2 Lite, hardware probes, and unified rollback engine |
| `wa-feature-defender` | Read-only Windows Defender status probe & complete removal module |
| `wa-feature-powersettings` | Full Windows power schemes/overlays read-write, plan locking, and config import/export |
| `wa-app` | Application composition root, settings, rate-limit-free Atom update checker, and unified facade |
| `wa-ui` | Native GPU-accelerated UI layer (strictly isolated from `wa-win`; routes all OS calls through `wa-app`) |

---

## 🛠️ Build from Source

### Prerequisites
- **OS**: Windows 10 22H2 x64 or Windows 11 x64
- **Toolchain**: Rust (Edition 2024, `x86_64-pc-windows-msvc`) & Windows 10/11 SDK (`mt.exe` for manifest embedding)

### Build & Verify

```powershell
# 1. Format, lint, and run all unit & architectural guard tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 2. Build portable Release executable
cargo build --release --bin winatelier

# 3. Embed application manifest (requireAdministrator / Common-Controls v6 / SegmentHeap)
$mt = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\mt.exe' | Sort-Object FullName -Descending | Select-Object -First 1
& $mt.FullName -nologo -manifest .\crates\wa-ui\assets\winatelier.manifest "-outputresource:.\target\release\winatelier.exe;#1"
```

---

## 📄 License

Dual-licensed under **MIT OR Apache-2.0**.
