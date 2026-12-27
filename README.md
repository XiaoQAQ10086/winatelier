# WinAtelier · Windows 工坊

> 开源、原生、绿色便携的一体化 Windows 系统调优与硬件管理工具箱（Rust + GPUI）

> [!NOTE]
> **🚧 开发状态说明**：本项目目前仍在**持续完善与积极开发中**（当前内部迭代版本 `v68-rc`），界面细节、功能模块与兼容性仍在不断打磨。本仓库当前仅同步源代码，暂不发布预编译 Release 资产包。

---

## 核心特性

WinAtelier 致力于用 **单一原生 Rust 绿色便携可执行文件** 整合常用的 Windows 系统管理、性能调度与硬件诊断工具，采用 **Apple macOS 视觉与流畅动效语言**（GPUI + Windows DirectWrite + D3D11，静态链接 MSVC CRT，无需安装 .NET / VC++ / WebView2 / Python）。

### 1. 性能调度
- **进程管理**：虚拟化高帧率进程列表（带常显可拖拽滚动条、同名进程分组与扁平视图、真实程序图标、实时 CPU / 内存 / 磁盘吞吐指标，DWM 隐身窗口过滤避免 UWP 壳宿主误归类），支持实时调整 CPU 优先级、CPU 亲和性（含大小核与超线程区分）、I/O 优先级、内存优先级、GPU 优先级、Win11 效能模式（EcoQoS）、内存工作集整理及同名进程组批量右键操作；采样在后台线程执行，最小化/托盘或被全屏应用完全遮挡时自动休眠降占用
- **内存整理**：基于原生 Windows NT 内存管理接口实现全部 8 项清理区域（进程工作集、系统文件缓存、低优先级备用列表、备用列表 Standby List、物理内存页合并、注册表缓存、已修改页面列表、已修改文件缓存刷盘），提供「游戏防卡顿 / 日常均衡 / 深度释放 / 自定义」四档预设及阈值/定时自动清理，并与托盘右键「整理内存」实时联动
- **规则中心**：按进程配置常驻自动化规则（优先级、亲和性、效能模式、CPU 限流、实例数限制、防睡眠、电源计划联动、看门狗重启等），存在生效规则时后台自动监听并应用

### 2. 清理与管理
- **卸载与清理**：
  - 深度程序卸载器（卸载后自动扫描残留文件与注册表项，支持打开安装目录、注册表与官网）
  - 系统与浏览器垃圾清理（覆盖 Windows 临时文件与 17 类浏览器缓存）+ 16 类注册表失效项扫描（扫描阶段内置 ACL 权限预检跳过 `TrustedInstaller` 锁定键，扫描结果默认全选），清理前可选自动备份并统一归口至「备份与还原」
  - 内置文件多算法哈希/数字签名校验与多轮安全粉碎工具
- **系统管理**（独立侧边栏一级页面，统一真实软件图标、胶囊开关、固定列宽操作栏与全行右键菜单）：
  - **启动项管理**（覆盖注册表 Run/Policies、`StartupApproved` 启停状态、启动文件夹、UWP `StartupTask` 与第三方登录计划任务）
  - **商店应用管理**（四步深度零残留卸载：结束占用进程 → 移除 Appx 与系统预装包 → 清理用户/系统 Packages 目录与 AppModel 注册表残留）
  - **系统服务**（支持 `全部 / 系统服务 / 驱动程序` 三段分离管理，区分 Win32 服务与内核/文件系统驱动）
  - **计划程序任务管理**（展示程序说明与触发条件，支持一键隐藏 Microsoft 官方条目）
  - 以及 **程序组件**、**右键菜单**、**系统更新（KB）**、**浏览器扩展** 管理
- **WebView2 在线下载与精简**：
  - 直连微软官方源下载原版安装包并强制校验 Microsoft Authenticode 数字签名；若本机已安装则在下载验签后彻底卸载旧版再精简部署并写入标准注册表登记
  - 实时探测本机 EdgeUpdate 状态，提供即时生效的 EdgeCore 清理、阻止系统更新回装 Edge、崩溃报告残留清理、遥测关闭与 WidevineCdm 管理，并内置彻底卸载 WebView2 与 Microsoft Edge 流程

### 3. 系统调优与安全回滚
- **系统调优**：覆盖界面体验、资源管理器、任务栏、网络性能、隐私安全与系统服务的数十项可逆注册表调优与 14 项系统服务/内核开关（VBS、TCP BBR2、DEP、内存压缩、休眠、保留存储等）、Edge 自启与后台服务管理、Windows 快捷管理工具入口及 Windows Defender 实时状态与彻底卸载（不可逆，不提供还原）
- **电源计划**：按子组折叠展示全部 Windows 电源设置（含隐藏项，双击直达注册表），默认同时展示 AC（接通电源）与 DC（使用电池）列，支持新建/删除自定义电源计划、锁定当前电源计划防篡改、自动备份撤销，以及**跨设备便携导入/导出电源配置文件（JSON / XML）**
- **备份与还原**：统一按时间倒序管理「系统调优」历史快照（核心调优 / 高级调优 / 系统开关，含 CLSID 键树与 `.reg` 真实回滚校验）以及「系统清理 / 卸载残留」备份包，支持按类别筛选、查看原值详情与单条精准恢复

### 4. 硬件概览与全局体验
- **硬件与系统概览**：单框全览整机真实配置并支持一键复制配置单，同时提供 **处理器 / 主板 / 显卡 / 显示器 / 内存 / 硬盘 / 网卡 / 声卡** 8 个独立专业详情页，采用纯用户态底层接口（零内核驱动、零反作弊冲突）：
  - 原生 x86_64 `CPUID`（Family/Model/Stepping、完整指令集徽章、L1/L2/L3 缓存与路数）+ 逻辑核心实时频率刷新
  - 通用 `CfgMgr32` PCIe 总线接口（如 `PCIe 4.0 x16 @ 4.0 x16`）+ 动态 `NVML` 实时核心/显存频率、温度、风扇、功耗、负载、显存占用与 VBIOS/CUDA 信息
  - 原生 `GetSystemFirmwareTable('RSMB')` SMBIOS 固件解析与 `DeviceIoControl` NVMe SMART/Health（实时温度、磨损与剩余寿命、备用块、累计读写 TB、通电小时与异常断电）
- **全局快捷搜索（`Ctrl+K`）**：窗口居中毛玻璃液态玻璃搜索面板，支持关键词直达全站所有页面、调优选项、系统开关、内存清理区域、硬件详页、已装程序与运行进程
- **完整诊断日志与系统托盘**：记录本次与上次会话操作及环境摘要、支持一键导出；最小化/托盘或被其他窗口完全遮挡时自动暂停轮询并压缩工作集内存；内置 `RTSSHooksCompatibility` 导出符号避免微星小飞机（RTSS）OSD 遮挡

---

## 技术架构

采用严格分层的多 Crate Workspace 架构，内置自动化架构守卫测试（`crates/wa-ui/tests/arch_guard.rs`）：

| Crate | 职责 |
| :--- | :--- |
| `wa-core` | 纯领域模型、规则数据结构与策略逻辑（零 Win32 依赖） |
| `wa-win` | **唯一允许包含 `unsafe` Win32 API 调用的底层封装层**（进程、注册表、服务、计划任务、内存清理、原生硬件探测、加密签名、电源、托盘等） |
| `wa-engine` | 规则引擎与事件审计日志 |
| `wa-feature-process` | 进程监控、调优与规则自动化执行 |
| `wa-feature-uninstall` | 卸载器、残留扫描、垃圾/注册表清理、8 大系统管理器与文件工具 |
| `wa-feature-tweak` | 系统调优、高级规则、WebView2 精简、硬件直采与统一备份还原引擎 |
| `wa-feature-defender` | Windows Defender 独立只读探针与彻底卸载模块 |
| `wa-feature-powersettings` | 电源计划全量读写、锁定、回滚与跨设备配置导入导出 |
| `wa-app` | 应用组合根（配置、会话日志、单实例唤醒与统一 Facade） |
| `wa-ui` | GPUI 原生界面层（严禁直连 `wa-win`，全部经 `wa-app` 调度） |

---

## 构建与运行

### 环境要求
- **操作系统**：Windows 10 22H2 x64 或 Windows 11 x64
- **工具链**：Rust（Edition 2024，`x86_64-pc-windows-msvc`）与 Windows 10/11 SDK（用于 `mt.exe` 合并清单）

### 本地编译

```powershell
# 格式化、静态检查与全部单元测试
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 编译 Release 可执行文件
cargo build --release --bin winatelier

# 合并应用清单（requireAdministrator / Common-Controls v6 / SegmentHeap）
$mt = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\mt.exe' | Sort-Object FullName -Descending | Select-Object -First 1
& $mt.FullName -nologo -manifest .\crates\wa-ui\assets\winatelier.manifest "-outputresource:.\target\release\winatelier.exe;#1"
```

运行后所有配置、备份与会话日志均保存在程序同级 `data\` 目录下，绿色便携不污染系统。

---

## 开源协议

本项目采用 **MIT OR Apache-2.0** 双许可协议。
