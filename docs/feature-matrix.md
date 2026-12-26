# Process Lasso 功能总表 vs WinAtelier v9 对照

- 更新：2026-12-19（WinAtelier v9）
- Process Lasso 侧口径：Bitsum 官网 **Process Lasso Free vs Pro** 功能矩阵（<https://bitsum.com/process-lasso-free-vs-pro/>，2026-12-19 检索）与官网功能页（<http://www.bitsum.com>）。
  “Free”= 免费版永久可用；“Trial→Pro”= 免费版仅试用期可用、Pro 解锁；“Pro”= 仅专业版；“—”= 不适用。
- WinAtelier 侧口径：本仓库 `D:\AI Work\WinAtelier` 当前 working tree（v9 构建）。
  状态：**✅ 已实现并实测** / **🟡 部分实现** / **❌ 未做** / **➖ 不适用或定位不同**。仅本机（Win11 26300、16 逻辑核）实测过；未实测会单独标注。
- WinAtelier 全部功能**免费、无付费墙**（MIT OR Apache-2.0），因此下表不区分“免费/付费”，而标注 Process Lasso 原版的授权门槛。

---

## 1. 进程查看与手动控制

| # | Process Lasso 能力 | PL 授权 | WinAtelier v9 状态 | WinAtelier 实现说明 / 证据 |
|---|---|---|---|---|
| 1 | 实时进程列表（名称 / PID / 优先级 / 亲和性 / CPU / 内存） | Free | ✅ | 单 canvas 进程表 + 逐行缓存；固定 1 秒自动刷新（无开关）；滚轮≈11.5–14 ms CPU/帧（v7 为 37 ms） |
| 2 | 搜索/过滤进程 | Free | ✅ | 按名称 / PID / 路径过滤，过滤后列表回顶 |
| 3 | 进程详情（路径、命令行、线程、会话等） | Free | ✅ | 详情面板显示路径、命令行、PID+创建时间、线程数、优先级、亲和性、CPU Sets 等；提权后可读系统进程路径 |
| 4 | 修改优先级（6 档：空闲/低于正常/正常/高于正常/高/实时） | Free | ✅ | `SetPriorityClass` → 读回校验 → 写 `data\rollback.json`；UI 分段按钮（v8 修复半黑半白） |
| 5 | 修改 CPU 亲和性 | Free | ✅ | 16 核芯片（本机）+ 全选/清空 + 应用后读回；回滚核对 PID+创建时间防复用 |
| 6 | 撤销上一次改动 | Free | ✅ | 工具栏「撤销 (N)」逆序回滚并可撤销多条 |
| 7 | 挂起 / 恢复进程 | Free | ✅ | `NtSuspendProcess` / `NtResumeProcess` |
| 8 | 结束进程 / 优雅关闭 | Free | ✅ | 优雅关闭 = `WM_CLOSE` + 等待 + 兜底 `TerminateProcess`；强制结束 = `TerminateProcess` |
| 9 | 整理工作集（Trim） | Free | ✅ | `EmptyWorkingSet`；SmartTrim 见 #27 |
| 10 | 持久化 I/O 优先级 | Free | ✅ | `NtQuery/SetInformationProcess(33)`，默认规则 + 读回 + 回滚 |
| 11 | 持久化内存优先级 | Free（仅当前进程）/ Pro（Always 规则） | ✅ | `Get/SetProcessInformation(0)` + 默认规则（Always 持续维持）；v8 与手动写入均已接线 |
| 12 | 能效模式（Efficiency Mode / EcoQoS） | Free | ✅ | `Get/SetProcessInformation(4)`；本机 VM 不支持时自动探测并提示，引擎跳过（非缺陷） |
| 13 | 线程动态提升（Thread Boost） | Free | ✅ | `Get/SetProcessPriorityBoost` |
| 14 | GPU 优先级 | Free | ✅ | gdi32 `D3DKMT{Get,Set}ProcessSchedulingPriorityClass`，best-effort，失败返回提示 |
| 15 | CPU Sets | Free | ✅ | `Get/SetProcessDefaultCpuSets` + `GetSystemCpuSetInformation` |
| 16 | 保留 CPU Sets（Reserved CPU Sets） | Free | ✅ | `RuleCategory::ReservedCpuSets` + 默认规则；`e2e9_pro.py` 实测排除 CPU 0 后仅保留 `[1..15]` |
| 17 | 按进程禁用超线程 / SMT | Free | ✅ | `disable_smt` + `smt_keep_mask()`；`e2e9_pro.py` 实测 `0xffff → 0x5555`，移除规则恢复 |
| 18 | 处理器组扩展（Processor Group Extender） | Trial→Pro | 🟡 | 代码已实现 `SetThreadGroupAffinity` 跨组轮询分布；本机 16 核单处理器组，`e2e9_pro.py` 已验证优雅降级与单次日志（多组机器未实测） |
| 19 | 多选批量操作（批量结束/降权/改亲和性） | Free | ✅ | 工具栏「多选」切换 + `batch_bar`（批量低于正常 / 正常 / 整理工作集 / 结束进程 / 清空选择） |
| 20 | 系统响应度指标 / 实时 CPU/IO 曲线 | Free | ✅ | `measure_responsiveness()` 探针 + 自动化页 `chart::spark` 双实时折线图（90 样本窗口） |

## 2. 规则与自动化

| # | Process Lasso 能力 | PL 授权 | WinAtelier v9 状态 | WinAtelier 实现说明 / 证据 |
|---|---|---|---|---|
| 21 | 默认规则（持久化优先级 / 亲和性 / CPU Sets / 能效 / I/O / GPU / 内存 / 线程提升，Always 或一次性） | Free | ✅ | 规则中心 8 族默认规则；通配符 `*`/`?` 匹配进程名 / 完整路径 / 可选命令行；`data\rules.json` 原子写并即时推给引擎；v7 E2E 实测 |
| 22 | 禁止进程（Disallowed Processes） | Trial→Pro | ✅ | 命中即结束；含「允许例外」名单；v7 E2E 实测（notepad 被结束） |
| 23 | 实例数量限制 | Trial→Pro | ✅ | 保留最早实例，结束多余；v7 E2E 实测（3 ping → 1 个） |
| 24 | 保持运行（Keep Running） | Pro（免费版无） | ✅ | 带可选启动命令行；稳定运行 ≥3 s 的进程退出后下一 tick 复活，3 s 内崩溃按 20 s 节流；v7 E2E 实测 |
| 25 | CPU 限制器（CPU Limiter，超阈值临时硬限流） | Trial→Pro | ✅ | Job Object `HARD_CAP`（阈值/持续时间/限制整机百分比/持续秒数）；v7 E2E：8 线程燃烧 1.5 s 墙钟 11.97 → 1.86 CPU 秒 |
| 26 | 硬节流（Hard Throttling，多档 CPU 上限） | Trial→Pro | ✅ | 多档 ThrottleLevel → Job 上限；v7 E2E：12.11 → 3.36 CPU 秒 |
| 27 | 实例均衡（Instance Balancer） | Trial→Pro | ✅ | 多实例按核分组轮流绑亲和性；v7 E2E：3 ping → 0x3 / 0xc / 0x30 |
| 28 | SmartTrim（内存整理） | Free | ✅ | 间隔（≥1 分钟）+ 内存负载阈值 + 最小工作集 + 可选清空待机列表 + 排除名单 + 「立即整理工作集」按钮；v8 E2E：启动即整理 24 个进程回收 5731.5 MB、60 s 后第二次触发、按钮整理 55 个进程回收 2791.3 MB |
| 29 | 启动加速（Startup Boost） | Free（官网矩阵未列为付费项） | ✅ | 启动后临时提升优先级，到秒数自动还原；v7 E2E：ping 启动 `AboveNormal` → 4 s 后 `Normal` |
| 30 | 看门狗（Watchdog：阈值 + 动作 + 自动撤销） | Trial→Pro | ✅ | 指标 CPU% / 工作集 MB / 线程数；动作：设优先级 / 设亲和性 / 结束 / 重启；条件解除 N 秒后撤销；v7 E2E：高 CPU python 1 s 后被结束 |
| 31 | 防睡眠（Prevent Sleep，按进程规则） | Trial→Pro | ✅ | `SetThreadExecutionState(ES_SYSTEM_REQUIRED[+DISPLAY_REQUIRED])` 独立线程；命中进程运行即阻止睡眠、退出即取消；v8 E2E：日志 + `powercfg /requests` 出现 winatelier.exe + 退出取消 |
| 32 | 定时防睡眠 / Keep Awake（手动 N 分钟） | Free（定时）/ Trial（规则） | ✅ | 自动化页「定时保持唤醒」（30 分钟 / 1 小时 / 2 小时 / 取消定时），独立于引擎总开关；`test_keepawake_ui.py` 实测 `powercfg /requests` |
| 33 | 性能模式（Performance Mode，手动/自动 + 切电源计划） | Free | ✅ | 手动开关 + 按进程自动检测（`perf_mode_processes` / 排除名单）+ 切到配置的高性能电源 GUID + 关闭时恢复；v8 E2E：winver 启动自动开 → 电源计划切到 `8c5e7fda…`；退出恢复 `381b4222…` |
| 34 | 应用电源配置（按程序切电源计划 / 多档配置集） | Trial→Pro | ✅ | `PowerProfileRule`（规则中心「应用电源配置」，支持 GUID 或 `high`/`balanced`/`saver`）；`e2e9_pro.py` 实测切高性能并退出恢复 |
| 35 | IdleSaver（空闲切节能电源计划） | Free | ✅ | 空闲分钟数 + 整机 CPU 阈值 + 节能电源 GUID + 性能模式时禁用 + 排除进程 + 用户活动后恢复；v8 E2E：空闲 1 分钟切 `a1841308…`，模拟鼠标活动后 8 s 内恢复 `381b4222…` |
| 36 | 前台加速（Foreground Boosting） | Free | ✅ | 前台进程（可选仅 Normal）提升到目标优先级，可选同时提升 GPU 优先级，失焦还原，支持排除名单；v8 E2E：`winver.exe` 0x20 → 0x8000，切走后回 0x20 |
| 37 | 计时器精度（Timer Resolution，0.5 ms 常驻/释放） | Trial→Pro | ✅ | `NtSetTimerResolution` 请求 0.5 ms、关闭释放；引擎每 tick 同步状态；v8 E2E：外部 `NtQueryTimerResolution` 读 5000（0.5 ms），进程退出后恢复 10000 |
| 38 | 配置档案切换（Configuration Profiles） | Free | ✅ | `data\profiles\<名称>.json` 完整快照（config + rules）；设置页保存/应用/删除并即时推送引擎（单测全过） |
| 39 | 规则导入 / 导出 | Free（无直接对应，PL 用配置档案） | ✅ | v8 新增：`导出规则` 写 `data\rules-export.json`（全部规则族），`导入规则` 校验后替换并推送引擎；E2E：导出 7 条 → 清空 → 导入恢复 7 条、坏文件不覆盖现有规则（单测） |
| 40 | 规则文件损坏保护 / 校验提示 | Free | ✅ | 损坏 `rules.json` / `config.json` 先另存 `*.json.bad` 再回退默认；`rules_error`（规则中心页头）与 `config_error`（自动化页头，v9 补齐）均以红字提示并含行列号，单测覆盖 |
| 41 | 流程审计 / 动作日志（Audit） | Free | ✅ | `data\logs\actions.log` 追加 + >1 MB 轮转 `actions.old.log`；动作日志页刷新/清空；引擎所有动作与手动改动均记录；v8 截图见 `docs/m1-screenshot-logs.png` |
| 42 | 手动动作日志（每次改动的原值→新值） | Free | ✅ | `data\rollback.json` + 动作日志「手动」分类 |

## 3. 后台运行、系统集成与交付形态

| # | Process Lasso 能力 | PL 授权 | WinAtelier v9 状态 | WinAtelier 实现说明 / 证据 |
|---|---|---|---|---|
| 43 | 独立后台服务 Process Governor（关 GUI 仍生效、SYSTEM 权限） | Free | 🟡 | 为守「绿色便携、不装 Windows 服务、不写注册表」，实现 `winatelier.exe --daemon` 无界面后台引擎进程（设置页开关，退出自动接管/重开停止）；`e2e9_pro.py` 实测 16/16（非 SCM 系统服务） |
| 44 | 系统托盘（关闭到托盘、托盘打开/退出） | Free | ✅ | 独立托盘线程 + 隐藏宿主窗口 + 右键菜单；`ui-tray-smoke.py` 通过（× 隐藏→托盘打开→WM_CLOSE 隐藏→托盘退出码 0） |
| 45 | 开机自启 | Free | ✅ | v8 新增：设置页开关在当前用户「启动」文件夹写入 `WinAtelier.vbs`（不写注册表）；E2E：开启后文件生成，`os.startfile` 模拟登录启动 → 进程运行且主窗口/托盘窗口均隐藏（最小化到托盘）；关闭后脚本删除 |
| 46 | 管理员权限（requireAdministrator manifest） | Free（安装时提权/服务） | ✅ | v8 新增：release 构建嵌入 `requireAdministrator` + PerMonitorV2 DPI + longPathAware 清单；debug/test 构建不嵌（保证普通终端 `cargo test` 可跑）；工具脚本 `tools/_elevate.py` 自动提权 |
| 47 | 界面语言 | 16 种语言 | ✅ | v9 新增：简体中文 + English 双语（`crates/wa-ui/src/i18n.rs` + `wa-core` 枚举 `label_en`/`describe_en` + `GetUserDefaultUILanguage` 默认跟随系统）；设置页可即时切换并持久化；中英文启动冒烟与单测通过（截图待补） |
| 48 | 安装器 / 卸载器 | Free / 自带卸载 | 🟡 | 设置页已提供当前用户安装（`%LOCALAPPDATA%\Programs\WinAtelier` + 开始菜单快捷方式）与二次确认自卸载；M2 第三方软件卸载器仍为后续里程碑 |
| 49 | 绿色便携（不写注册表、不装服务、删文件夹即卸载） | —（PL 走安装+服务） | ✅ | 全部状态在 exe 旁 `data\`；`settings.json` / `rules.json` / `config.json` / `rollback.json` / `logs\actions.log`；开机自启也用启动文件夹脚本而非注册表 |
| 50 | 价格 / 授权 | 免费版有试用期限制与启动提醒；Pro 付费买断 | ➖ | WinAtelier 全部功能免费开源（MIT OR Apache-2.0），无付费墙、无提醒、无遥测、无联网、无自动更新 |

---

## 4. 结论

- **Process Lasso 免费版受限的能力**（官网矩阵：Trial-only 10 项 + Keep Running 仅 Pro + 内存优先级“Always 规则”需 Pro）共 12 项：
  CPU Limiter、Hard Throttling、Instance Balancer、处理器组扩展、应用电源配置、按进程防睡眠、Watchdog、禁止进程、实例数量限制、计时器精度（Trial-only 10 项）
  + 保持运行（Pro）+ 持久化内存优先级（Always 规则，Pro）。WinAtelier v9 **11 项已实现并实测通过，仅「处理器组扩展（Processor Group Extender）」受限于本机单处理器组（≤64 核）仅完成代码实现与单组降级验证**。
- **当前剩余差异 / 后续事项**：
  1. 处理器组扩展需在 >64 核多处理器组机器上补做实测；
  2. 独立后台引擎采用绿色便携 `--daemon` 进程而非 SCM `SYSTEM` 服务（受无服务/无注册表约定）；
  3. M2 第三方软件卸载器（HiBit Uninstaller 对标）按路线图排在 M1 验收通过后推进；
  4. 本轮因环境无 Pillow 未重拍 v9 截图（`docs/m1-screenshot*.png` 仍为 v8），且需在安静桌面决定 1s 自动刷新的默认策略（见 `docs/M1.md §0.7`）。
- 数字统计（共 50 行）：**✅ 已实现并实测 46 项；🟡 受环境/定位约束或部分覆盖 3 项（#18 处理器组扩展、#43 `--daemon` 非 SCM 服务、#48 自身安装/卸载而非 M2 卸载器）；❌ 未做 0 项；➖ 定位不同 1 项（#50 定价开源免费）**。
