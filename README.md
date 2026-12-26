# WinAtelier · Windows 工坊

> 开源、原生、绿色便携的一体化 Windows 系统调优与硬件管理工具箱（Rust + GPUI）

> [!NOTE]
> **🚧 开发状态说明**：本项目目前仍在**持续完善与积极开发中**（当前内部迭代版本 `v61-rc`），界面细节、功能模块与兼容性仍在不断打磨。本仓库当前仅同步源代码，暂不发布预编译 Release 资产包。

---

## 核心特性

WinAtelier 致力于用 **单一原生 Rust 绿色便携可执行文件** 替代一堆臃肿、常驻广告或依赖重型运行时的系统工具，采用 **Apple macOS Sonoma / Sequoia 视觉与流体动效语言**（GPUI + Windows DirectWrite + D3D11，静态链接 MSVC CRT，无需安装 .NET / VC++ / WebView2 / Python）。

### 1. 性能调度
- **进程管理**：虚拟化高帧率进程列表（支持同名进程分组与扁平视图、真实程序图标、实时 CPU / 内存 / 磁盘吞吐指标），支持实时调整 CPU 优先级、CPU 亲和性（含大小核与超线程区分）、I/O 优先级、内存优先级、GPU 优先级、Win11 效能模式（EcoQoS）、内存工作集整理及同名进程组批量右键操作
- **规则中心**：按进程配置常驻自动化规则（优先级、亲和性、效能模式、CPU 限流、实例数限制、防睡眠、电源计划联动、看门狗重启等），后台引擎轻量运行，最小化托盘时自动压缩自身冷内存

### 2. 清理与管理
- **卸载与清理**：
  - 深度程序卸载器（卸载后自动扫描残留文件与注册表项，支持打开安装目录、注册表与官网）
  - 系统与浏览器垃圾清理（覆盖 Windows 临时文件与主流 Web 浏览器缓存）+ 16 大注册表失效项扫描，清理前自动备份并支持一键恢复
  - 9 大系统管理器：Windows 商店应用管理、启动管理器、系统服务管理、计划任务管理器、上下文菜单管理器、Windows 更新管理器、浏览器扩展管理器、清理备份恢复，以及文件多算法哈希/数字签名校验与安全粉碎工具
- **WebView2 在线下载与精简**：
  - 按需直连微软官方源流式下载原版签名安装包，强制校验 Microsoft Authenticode 数字签名，按核心白名单 1:1 精简部署并写入标准注册表登记
  - 实时探测本机 EdgeUpdate 状态（无状态 / 已停用 / 运行中），提供实时生效的 EdgeCore 清理、阻止系统更新回装 Edge、崩溃报告残留清理、遥测关闭与 WidevineCdm 管理
  - 内置无残留「彻底卸载 WebView2」与「彻底卸载 Microsoft Edge」流程

### 3. 系统调优与安全回滚
- **系统调优**：覆盖界面体验、资源管理器、任务栏、网络性能、隐私安全与系统服务的数十项可逆注册表调优与 14 项系统服务/内核开关（VBS、TCP BBR2、DEP、内存压缩、休眠、保留存储等）、Edge 自启与后台服务管理、Windows 快捷管理工具入口及 Windows Defender 独立备份移除/还原
- **电源计划**：按子组折叠展示全部 Windows 电源设置（含隐藏项，双击直达注册表），默认同时展示 AC（接通电源）与 DC（使用电池）列，支持新建/删除自定义电源计划、锁定当前电源计划防篡改、自动备份撤销，以及**跨设备便携导入/导出电源配置文件（JSON / XML）**
- **备份与还原**：独立时间线页面，按时间倒序精确记录「系统调优」板块下的每一次注册表修改、高级调优与系统开关调整及原始快照，支持展开查看修改前原值，并可**自由指定任意单条记录精准还原**

### 4. 硬件概览与全局体验
- **硬件与系统概览**：单框全览整机真实配置并支持一键复制配置单，同时提供 **处理器 / 主板 / 显卡 / 显示器 / 内存 / 硬盘 / 网卡 / 声卡** 8 个独立专业详情页，支持 64 位真实显存、PCI AIB 板卡品牌、EDID 显示器品牌尺寸与接口、JEDEC 内存品牌与 XMP/EXPO 频率、NVMe/SATA 硬盘与 SMART 指标（完整兼容主流与国产小众硬件）
- **全局快捷搜索（`Ctrl+K`）**：窗口居中苹果毛玻璃液态玻璃搜索面板，支持关键词直达全站所有页面、调优选项、系统开关、快捷入口、硬件详页、已装程序与运行进程
- **完整诊断日志与系统托盘**：记录本次与上次会话操作及环境摘要、支持一键导出；最小化至托盘后提供快速打开、内存整理与电源计划即时切换；内置 `RTSSHooksCompatibility` 导出符号避免微星小飞机（RTSS）OSD 遮挡

---

## 技术架构

采用严格分层的多 Crate Workspace 架构，内置自动化架构守卫测试（`crates/wa-ui/tests/arch_guard.rs`）：

| Crate | 职责 |
| :--- | :--- |
| `wa-core` | 纯领域模型、规则数据结构与策略逻辑（零 Win32 依赖） |
| `wa-win` | **唯一允许包含 `unsafe` Win32 API 调用的底层封装层**（进程、注册表、服务、计划任务、加密签名、电源、托盘等） |
| `wa-engine` | 规则引擎与事件审计日志 |
| `wa-feature-process` | 进程监控、调优与规则自动化执行 |
| `wa-feature-uninstall` | 卸载器、残留扫描、垃圾/注册表清理、9 大系统管理器与文件工具 |
| `wa-feature-tweak` | 系统调优、高级规则、WebView2 精简、硬件直采与统一备份还原引擎 |
| `wa-feature-defender` | Windows Defender 独立只读探针与可还原移除模块 |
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
