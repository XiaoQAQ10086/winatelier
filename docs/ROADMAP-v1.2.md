# WinAtelier 长期规划 v1.2

- 日期：2026-12-17
- 更新：v1.2 — 用户 13:56 决定「改用 iced」：UI 框架从 GPUI 0.3 → **iced 0.14 + tiny-skia lean**（ADR-0003）。GPUI 版记录见 ADR-0002（superseded）。
- 状态：经 grill-me 逐轮问答，用户确认收口
- 范围：**只有规划，不写实现代码**
- 工作名：**WinAtelier**（中文：**Windows 工坊**）· 仓库名 `winatelier`

## 1. 一句话

**WinAtelier 是一个开源、免费、绿色便携的 Windows 优化工具箱**：用 Rust 重写并整合好用的 Windows 系统工具，
第一批对标 **Process Lasso** 与 **HiBit Uninstaller**。三条核心标准：**低开销、现代 UI、解耦性强**。

成功标准：① 你自己愿意每天用；② 基准机达到 §4 的性能红线；③ 新用户不看文档也能上手。

## 2. 已锁定的边界

| 项目 | 决定 |
|---|---|
| 名称 | WinAtelier（Windows 工坊），GitHub 仓库 `winatelier` |
| 开源 | 公开、GitHub 开源；**MIT OR Apache-2.0 双许可** |
| 平台 | **Windows 10 1507（10240）→ 22H2（19045）全部 x64；Windows 11 21H2（22000）起全部 x64**（当前基准机 26H2 / 26300）。不做 ARM64、32 位、Win7 |
| 形态 | **绿色免安装**：一个文件夹解压即用；配置/日志/规则放 exe 旁 `data\`；不写注册表、不装 Windows 服务；删文件夹=卸载 |
| 权限 | 主程序 manifest 设 `requireAdministrator`：**默认每次启动 UAC，全程管理员**（用户选择，接受代价） |
| 窗口行为 | 关主窗口→缩到托盘继续跑；托盘可暂停/退出；**退出必须 0 进程残留**；开机自启默认关，设置里可开（当前用户 Startup 文件夹快捷方式，不写注册表） |
| 语言 | **中文 + English**，全部文案走 i18n；默认跟随系统语言，可切换 |
| 视觉风格 | **Windows 11 Fluent 风**：Win11 用 Mica、Win10 回退 Acrylic/纯色；浅/深色跟随系统；中文优先；动效克制 |
| UI 框架 | **iced 0.14.0 + tiny-skia lean**（default-features=false, features=["tiny-skia","crisp","thread-pool"]，ADR-0003）。GPUI 0.3 已退役（ADR-0002 superseded）。 |
| 性能取向 | **性能优先**：UI 在预算内做现代，功能可以后补，开销不能破线 |
| 隐私 | **无遥测、无后台联网、无自动更新**；只有用户点「检查更新」才联网，数据只在本地 |
| 授权 | 用户确认**所有参考软件已获原作者同意**；按用户要求不建授权台账、不要凭证，授权责任由用户承担 |
| 第一模块 | **Process Lasso 19.2 全部功能**（全功能对标） |
| 第二模块 | **HiBit Uninstaller 4.0.10.0 全部功能**（全功能对标） |
| 期限 | 不设硬期限；按里程碑推进，完成一个确认一个 |
| 协作 | 你 = 产品负责人（拍板「要什么」）；我 = 技术负责人（设计、写代码、测试、用普通话讲解）。你不需要会 Rust |

### 安全红线（不可破）

- 每个系统改动必须：**先说明 → 可预览 → 可撤销 → 有日志 → 有备份**。一键优化必须可还原。
- 不做：破解/激活、无备份的「一键优化」、驱动/内核改动、`内存清理/加速球`这类噱头、没有依据的 tweak。
- 系统关键进程/文件设硬白名单。
- 注册表清理的冲突处理：Q6 曾说「第一版不做注册表清理」，但 Q20 指定 HiBit 的注册表清理也要做
  → 结论：**Process Lasso 模块不做；HiBit 模块做**，但必须「快照备份、逐项预览、只清已识别关联项、一键恢复」。
- 明文记录：用户确认已获原作者授权（口头）；授权责任由用户承担。

## 3. 总架构：解耦的硬标准

用户授权技术侧决定，验收按以下五条：

1. **每个功能是一个独立 crate**，只通过 `wa-feature-api` 注册命令/事件；
2. **UI 不得直接调 Win32**，全部走 core 的 trait；
3. **core 与 UI 单向依赖**，core 可脱离 UI 单测；
4. 每个模块**可独立开关**；
5. 第三方插件 SDK 以后再说（v1 不做）。

```
winatelier/                                  Cargo workspace
├─ Cargo.toml
├─ crates/
│  ├─ wa-core/          纯逻辑：模型、规则、配置、事件（无 Windows 依赖）
│  ├─ wa-feature-api/   功能契约：Feature trait、Command/Event、设置 schema
│  ├─ wa-compat/        版本探测、能力矩阵、动态 API 适配（最低层）
│  ├─ wa-win/           唯一 unsafe 层：Win32 包装（进程/注册表/服务/Shell…）
│  ├─ wa-engine/        采样器、规则执行、ProBalance、回滚日志
│  ├─ wa-app/           编排：Feature 注册表、AppCtx、事件总线、IPC
│  ├─ wa-ui/            iced 0.14 界面，仅依赖 wa-app
│  ├─ wa-cli/           命令行（调试/自动化）
│  ├─ wa-feature-process/     进程管理与调度（对标 Process Lasso）
│  ├─ wa-feature-uninstall/   卸载器（对标 HiBit Uninstaller）
│  ├─ wa-feature-startup/     启动项管理
│  ├─ wa-feature-registry/    注册表清理
│  ├─ wa-feature-junk/        垃圾清理
│  └─ …
├─ docs/                ADR、compat-matrix.md、PERF.md、feature-backlog.md
└─ data/                运行时（exe 旁）：config、logs、rules、backup
```

**依赖方向（不可反向）**：
`wa-ui → wa-app → wa-feature-api → wa-feature-* → wa-compat → wa-win → windows-sys/windows`；
`wa-core` 谁都能用，但自己不依赖任何 OS。

其它约定：配置/日志/规则全放 `data\`，配置原子写 + schema 版本 + 备份；结构化日志（JSONL、轮转）；
改动写 `rollback journal`（原值→新值）可一键恢复；事件驱动、禁用忙轮询；后台采样线程独立，不阻塞 UI。

## 4. 性能红线（「必须轻量化」的硬验收）

以基准机（AMD Ryzen 7 7800X3D，8C/16T，15.7 GB，Windows 11 26H2 26300）为准，每次合并都要测：

| 指标 | 红线 |
|---|---|
| 空闲 5 分钟平均 CPU | **< 0.1%** |
| 主进程 + 托盘总工作集 | **≤ 50 MB** |
| 冷启动到可交互 | **≤ 1 秒** |
| 退出后 | **0 进程残留、0 新增句柄/线程** |

- 阶段 0 实测后可微调数字，**只能下调不能上调**。
- 任何功能要让步：**性能优先**，UI 在预算内做现代，功能可以后补，开销不能破线。
- 测量方法写进 `docs/PERF.md`：冷启动取 30 次中位数；内存取任务管理器工作集；CPU 用 `GetProcessTimes` 的 5 分钟均值；
  退出后查进程表与句柄计数。
- 另：空闲时不做高频轮询（定时器最小 1 秒级，优先事件驱动）；关闭窗口进托盘后要暂停一切不必要的刷新。

## 5. 多版本兼容策略

「26H2 上的方法在其他版本可能不一样或不生效」——按**分级兼容承诺**处理：

- 全版本（Win10 1507→22H2，Win11 21H2→26H2）**保证：能启动、能识别能力、不崩、可回滚**；不承诺同一种效果。
- ① 所有版本相关代码收进 `wa-compat` 层，业务只调「能力接口」。
- ② 启动时用 `RtlGetVersion` 读 build + **运行时能力探测**（不硬编码版本号）。
- ③ 每个能力有「**首选 → 回退 → 不可用**」链；新 API 用 `GetProcAddress` **动态加载**，绝不静态导入（老系统会直接起不来）。
- ④ 维护 `docs/compat-matrix.md`：每个「版本 × 能力」格子必须经 VM/实机实测才能标绿；未测 = 未知，不吹。
- ⑤ 每次 apply 前后校验；失败自动回滚并记日志；支持「仅预览/只读检测」。
- 状态标签：`✅ 支持 / ⚠️ 降级 / ❌ 不支持 / ❓ 未测`，界面里直说。
- 测试：本机 Win11 26H2 26300 为基准；其余版本用 Hyper-V 虚拟机（Win10 1507…22H2、Win11 21H2…26H2）。
- 未验证/传闻的方法不进默认一键优化，只列「实验」且需用户显式开启。

## 6. 路线图

### 阶段 0 · 地基验证（2–3 天）

建 GitHub 仓库 + 许可证 + docs；iced 0.14 空窗口 hello；实测 idle 内存、冷启动、中文输入、高 DPI；
Win10 1507 VM 可运行性。**通过则锁定 iced 0.14。**
交付：`docs/ADR-001-ui-stack.md`、`docs/PERF.md`。

### M1 · Process Lasso 竖切片（第一个可用里程碑）

**能启动的 UI 壳 + 进程列表 + 改优先级/亲和性 + 可回滚 + 性能读数**。跑通再扩，不一次铺满。
验收：改自己的测试进程 PriorityClass 为 BelowNormal、Affinity 0x3 能读回；有回滚；有空闲指标读数。

### M2 · HiBit Uninstaller 竖切片

**卸载列表 → 卸载 → 残留扫描**，验证多模块可插拔/解耦。
（再往下：补齐启动项、注册表清理、垃圾清理、文件粉碎、进程/服务/任务管理等）

### 之后

1. 逐项补全 **Process Lasso 全功能**（见 §7）
2. 逐项补全 **HiBit Uninstaller 全功能**（见 §8）
3. 你从候选池圈 3 个新参考（§9）→ 每个先出「参考卡」→ 排期
4. 长期：从「两个大模块」长成「10–20 个工具的模块化平台」；第三方插件 SDK 再议

> 顺序：**M1 → M2 → 补全两个模块 → 新模块**。不要等 Process Lasso 全做完才碰 HiBit。

## 7. Process Lasso 19.2 对标功能清单（第一模块）

- 进程表/搜索/详情：PID、父子、线程、路径、内存、CPU 占用
- CPU 优先级（6 档）；线程优先级/Thread Boost；I/O 优先级；GPU 优先级；内存优先级
- CPU 亲和性；CPU Sets；Reserved CPU Sets；Disable SMT；Processor Group Extender
- Efficiency Mode；Foreground Boosting；IdleSaver；配置切换
- **ProBalance**、**SmartTrim**、**Performance Mode**
- **CPU Limiter、Hard Throttling、Instance Balancer、Application Power Profiles**
- **Prevent sleep、Watchdog、Disallowed processes、Instance count limits、Timer resolution、Keep Running**
- 规则中心：按 名称/路径/命令行/用户 匹配的持久规则、导入/导出
- 日志/图表/通知/托盘等

（详细 API 映射见之前《Rust重写ProcessLasso-方案.md》§2。）

## 8. HiBit Uninstaller 4.0.10.0 对标功能清单（第二模块）

- **卸载器**：已安装程序列表、标准卸载、强制卸载、批量卸载、残留扫描（文件+注册表）、高级扫描、
  安装监视（Installation Monitor）、Microsoft Store 应用
- **启动项管理**（Startup Manager）
- **注册表清理**（Registry Cleaner）+ 备份/恢复
- **垃圾文件清理**（Junk Files Cleaner）
- 工具：进程管理、服务管理、计划任务管理、右键菜单管理、文件粉碎、浏览器扩展管理、Windows Store Apps 等
- 完整清单以黑盒研究 + 界面逐项盘点为准。

## 9. 后续参考候选池（待你圈 3 个）

1. Microsoft PowerToys —— 系统增强小工具集（MIT）
2. System Informer（原 Process Hacker）—— 进程/网络/内核深度查看
3. Autoruns（Sysinternals）—— 全量启动项管理
4. Winaero Tweaker —— 系统/界面调校
5. Everything —— 即时文件搜索
6. BCUninstaller（Bulk Crap Uninstaller）—— 批量卸载
7. Dism++ —— 系统清理/优化/部署
8. DriverStore Explorer（RAPR）—— 驱动仓库管理
9. HWiNFO —— 硬件检测 / 传感器
10. CrystalDiskInfo —— 硬盘健康

先只是候选，未授权核验、未排期。你圈完 3 个，我再按流程做「参考卡」。

## 10. 工作方式（约定）

- 用户 = 产品负责人（说「要什么」）；我 = 技术负责人（设计、实现、测试、讲解）。
- 全流程中文沟通，代码每一步用普通话讲清楚；不要求你会 Rust。
- 不设硬期限：完成一个里程碑 → 你确认 → 下一下。
- 所有重大决定写 `docs/DECISIONS.md`（ADR）；改变要写理由。
- 下一步：用户说「开始阶段 0」后，才动代码。

## 11. 仍待以后定的小项（不阻塞）

- logo、配色细节、图标（阶段 0 前再定）
- 第一版语义化版本号：建议 v0.1.0 起
- 英文文案润色；官网/README 形式
- 是否要便携 exe 外的 CLI 单独发布

---

**本规划的来源**：2026-12-17 的 grill-me 会话，第 1–4 轮问答（Q1–Q33）的结论。
任何改动先改本文件版本号并说明原因。
