<div align="center">

# WinAtelier · Windows 工坊

**专为 Windows 性能优化与系统管理打造的一站式开源绿色工具箱**

<p>
  <b>简体中文</b> · <a href="./README_EN.md">English</a>
</p>

<p>
  <a href="https://github.com/XiaoQAQ10086/winatelier/releases"><img src="https://img.shields.io/badge/Version-V%200.2.0-007AFF?style=flat-square" alt="Version V 0.2.0"></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-0078D6?style=flat-square&logo=windows" alt="Windows 10/11 x64">
  <img src="https://img.shields.io/badge/Portable-单文件绿色便携-16A34A?style=flat-square" alt="Portable">
  <img src="https://img.shields.io/badge/Zero%20Telemetry-无遥测%20%2F%20不写注册表-475569?style=flat-square" alt="No Telemetry">
  <a href="#开源协议"><img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-6366F1?style=flat-square" alt="License"></a>
</p>

<p>
  <a href="https://github.com/XiaoQAQ10086/winatelier/releases"><img src="https://img.shields.io/badge/GitHub%20Releases-下载最新版-181717?style=for-the-badge&logo=github" alt="GitHub Releases"></a>
  &nbsp;
  <a href="https://pan.quark.cn/s/b8e174b5bed7"><img src="https://img.shields.io/badge/夸克网盘-高速下载-0066FF?style=for-the-badge" alt="夸克网盘下载"></a>
  &nbsp;
  <a href="https://pan.baidu.com/s/1e9lt21o_cMXPqo5LqUy1vg?pwd=1234"><img src="https://img.shields.io/badge/百度网盘-提取码%201234-2932E1?style=for-the-badge" alt="百度网盘下载"></a>
</p>

</div>

> [!NOTE]
> **开发状态说明**：本项目目前处于持续迭代与积极完善阶段（当前版本 **`V 0.2.0`**）。部分功能在不同 Windows 版本下仍在持续验证与打磨，欢迎通过 [Issues](https://github.com/XiaoQAQ10086/winatelier/issues) 附带导出日志反馈问题或建议

---

## 🎬 功能演示视频

<div align="center">

<!--
  【上传视频到 GitHub README 的 2 步方法】
  1. 在 GitHub 网页端打开本 README.md（或任意 Issue 输入框），直接拖入本地文件：
     promo-video/out/WinAtelier-Promo-GitHub.mp4（4.96 MB，1080p，低于 GitHub 10 MB 限额）
  2. 将 GitHub 自动生成的 https://github.com/user-attachments/assets/xxxxxxxx 链接替换下方占位行即可直接内嵌高清播放器！
-->

<!-- 请将下一行替换为拖入 WinAtelier-Promo-GitHub.mp4 后 GitHub 生成的视频附件链接 -->
> 🎥 **宣传演示视频（60s · 1080p）**：上传 `promo-video/out/WinAtelier-Promo-GitHub.mp4` 至 GitHub 后将自动在此内嵌播放。

</div>

---

## 📥 下载与使用

| 下载渠道 | 地址 | 说明 |
| :--- | :--- | :--- |
| **GitHub Releases** | [前往发布页](https://github.com/XiaoQAQ10086/winatelier/releases) | 官方源码同步发布，含完整更新日志与 SHA-256 校验值 |
| **夸克网盘** | [点击直达夸克网盘](https://pan.quark.cn/s/b8e174b5bed7) | 国内高速直连镜像 |
| **百度网盘** | [点击直达百度网盘](https://pan.baidu.com/s/1e9lt21o_cMXPqo5LqUy1vg?pwd=1234) | 提取码：**`1234`** |

**绿色便携设计：**
- **零运行库依赖**：单文件原生编译，静态链接 MSVC CRT，无需安装 .NET / VC++ / WebView2 / Python
- **数据严格隔离**：所有配置、规则、备份与会话日志默认且仅存放在程序所在目录的 `data\` 文件夹内，绝不写入 C 盘 `AppData` 用户目录或注册表；整个文件夹拷贝即迁移
- **彻底卸载无残留**：内置一键卸载入口，自动清理开机自启、快捷方式、自启注册表项及全部程序与数据目录
- **极低后台占用**：最小化到系统托盘或窗口被全屏游戏/应用遮挡时自动休眠暂停界面轮询并压缩工作集内存，常驻 CPU 占用趋近 `0%`

---

## ✨ 核心功能一览

| 领域 | 模块 | 核心能力 |
| :--- | :--- | :--- |
| **性能调度** | **进程管理** | 实时 CPU / 内存 / 磁盘吞吐监测，进程分组与扁平视图，实时调整 CPU 优先级、亲和性（区分大小核与超线程）、I/O / 内存 / GPU 优先级、Win11 效能模式（EcoQoS）与工作集整理 |
| **性能调度** | **规则中心** | 按进程配置常驻自动化规则（优先级、亲和性、效能模式、CPU 限流、实例数限制、防睡眠、电源计划联动、看门狗重启），存在启用规则时后台自动监听并生效 |
| **性能调度** | **内存整理** | 原生 NT 内存管理接口覆盖全部 8 项内核清理区域，提供「游戏防卡顿 / 日常均衡 / 深度释放 / 自定义」预设及阈值/定时自动清理，并与托盘右键联动 |
| **清理与管理** | **卸载与清理** | 深度程序卸载 + 卸载后残留扫描；Windows 与 17 类浏览器垃圾清理 + 16 类注册表失效项清理（内置 ACL 权限预检跳过锁定键）；内置多算法哈希/签名校验与文件粉碎 |
| **清理与管理** | **系统管理** | 8 大统一管理器：启动项管理、商店应用深度卸载、系统服务与驱动程序分离管理、计划程序任务管理、程序组件、右键菜单、系统更新（KB）、浏览器扩展 |
| **清理与管理** | **WebView2 精简** | 直连微软官方源下载并强制验签，支持先彻底卸载旧版再精简部署、EdgeUpdate 策略控制、崩溃报告/遥测清理及彻底卸载 Edge / WebView2 |
| **调优与电源** | **系统调优** | 按分类管理核心/扩展注册表调优、14 项系统服务与内核开关（VBS、BBR2、DEP、内存压缩、休眠、保留存储等）、Edge 自启服务与 Defender 彻底卸载；自动识别 Win10/Win11 版本并实读真机状态 |
| **调优与电源** | **电源计划** | 折叠展示全部 Windows 电源设置（含隐藏项，双击直达注册表）及电源模式覆盖，支持 AC/DC 同屏编辑、计划锁定防篡改与跨设备配置文件导入/导出 |
| **调优与电源** | **备份与还原** | 按时间倒序集中管理全部系统调优快照（支持精确单条回滚，手动改回原值自动清理记录）与清理/卸载备份 |
| **硬件与体验** | **硬件概览 & 全局工具** | 纯用户态零驱动读取整机配置与 8 大硬件详页（CPUID 指令集、PDH 实时核心频率、CfgMgr32 PCIe 通道、NVML 显卡传感器、SMBIOS 固件、NVMe SMART 健康度）；`Ctrl+K` 全局快捷搜索、完整诊断日志导出、无 API 限流自动检查更新 |

<details>
<summary><b>展开查看全部模块详细说明</b></summary>

### 1. 性能调度与内存管理
- **进程管理**：虚拟化进程表格配备常显可拖拽滚动条、真实程序图标与 DWM 隐身窗口过滤（避免 UWP 壳宿主误归类），支持同名进程组批量右键操作与实时指标排序
- **内存整理**：覆盖进程工作集、系统文件缓存、低优先级备用列表、备用列表（Standby List）、物理内存页合并、注册表缓存、已修改页面列表与已修改文件缓存刷盘 8 项内核区域
- **规则中心**：灵活按进程配置启动即生效的常驻规则，最小化常驻托盘即可自动守护游戏与生产力应用

### 2. 深度清理与系统管理
- **卸载与清理**：先调用程序自带卸载程序，随后自动深度扫描残留文件与注册表项；清理结果默认全选，清理前可选自动备份并统一归口至「备份与还原」
- **系统管理**：每行统一软件图标、胶囊开关、固定列宽操作栏（打开文件位置 / 打开注册表条目 / 卸载）与全行右键菜单；支持一键隐藏 Microsoft 官方条目

### 3. 系统调优、电源计划与安全回滚
- **真机状态如实回读与跨版本门控**：每一项系统调优均直接读取本机注册表与系统命令真实状态，绝不猜测；基于 Windows Build 号自动识别 Win10 与 Win11 专属项，对当前系统不适用的选项自动置灰标注，避免跨版本误写
- **完整可回滚保障**：每次调优写入前自动备份原始注册表值与 UTF-16 `.reg` 快照并在写入后回读校验；若用户手动改回原始值，对应备份记录会自动清理保持列表整洁
- **电源计划**：完整展示所有隐藏电源参数，导入第三方配置时自动新建独立电源计划，不破坏系统默认「平衡 / 高性能 / 节能」方案

### 4. 纯用户态硬件探测与诊断支持
- 全程零内核驱动、零反作弊冲突，不触发游戏保护系统拦截；内置 `RTSSHooksCompatibility` 导出符号防止微星小飞机（RTSS）OSD 遮挡软件界面
- 日志页面完整记录上次与本次会话、Windows Build / EditionID、硬件摘要、全量系统调优操作及异常堆栈，支持一键导出 UTF-8 日志用于快速定位问题

</details>

---

## 🏗️ 技术架构

采用严格分层的多 Crate Workspace 架构，并通过自动化架构门禁测试（`crates/wa-ui/tests/arch_guard.rs`）持续约束边界：

| Crate | 职责 |
| :--- | :--- |
| `wa-compat` | Windows Build 版本检测与跨版本兼容能力规则（纯 Rust，零 Win32 依赖） |
| `wa-core` | 领域模型、规则数据结构与策略逻辑（零 Win32 依赖） |
| `wa-win` | 唯一允许包含 `unsafe` Win32 API 的底层封装层（进程、注册表、服务、任务计划、内存、硬件、电源、WinHTTP 等） |
| `wa-engine` | 后台规则引擎与会话审计日志 |
| `wa-feature-process` | 进程监控、调优控制与规则自动化执行 |
| `wa-feature-uninstall` | 卸载器、残留扫描、垃圾/注册表清理、8 大系统管理器与文件工具 |
| `wa-feature-tweak` | 系统调优、扩展规则、WebView2 精简、硬件探测与统一备份还原引擎 |
| `wa-feature-defender` | Windows Defender 只读状态探测与彻底移除模块 |
| `wa-feature-powersettings` | 电源计划全量读写、覆盖层管理、计划锁定与配置导入导出 |
| `wa-app` | 应用组合根、配置管理、无频控 Atom 更新检查与统一门面 |
| `wa-ui` | 原生 GPU 渲染界面层（严禁直连 `wa-win`，所有系统能力经 `wa-app` 调度） |

---

## 🛠️ 本地构建

### 环境要求
- **操作系统**：Windows 10 22H2 x64 或 Windows 11 x64
- **工具链**：Rust（Edition 2024，`x86_64-pc-windows-msvc`）与 Windows 10/11 SDK（用于 `mt.exe` 合并清单）

### 编译与验证

```powershell
# 1. 代码格式化、静态检查与全量测试（含架构守卫）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 2. 编译 Release 单文件可执行程序
cargo build --release --bin winatelier

# 3. 合并应用清单（requireAdministrator / Common-Controls v6 / SegmentHeap）
$mt = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\mt.exe' | Sort-Object FullName -Descending | Select-Object -First 1
& $mt.FullName -nologo -manifest .\crates\wa-ui\assets\winatelier.manifest "-outputresource:.\target\release\winatelier.exe;#1"
```

---

## 📄 开源协议

本项目基于 **MIT OR Apache-2.0** 双许可协议开源
