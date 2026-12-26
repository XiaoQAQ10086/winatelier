# v33-rc 交接附录：修改清单、验证证据与 UI 注意事项

- 配套主文档：[HANDOVER.md](HANDOVER.md)（v33-rc 版）
- 镜像：`D:\AI Work\ProcessLasso\WinAtelier-v33-交接附录.md`、主文档镜像 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`
- 更新：2026-12-21；工作目录 `D:\AI Work\WinAtelier`；Git HEAD 仍 `cd2d570`，未提交/未 push/未正式 zip
- v32 的逐文件历史与 Defender 后端安全不变量见 [v32 附录](v32-rc-交接附录-修改清单与UI注意事项.md)；v33 **未改** `wa-feature-defender`、`wa-feature-tweak`、`wa-core` 业务逻辑、M2 清理/卸载事务

## 1. 最终构建与交付指纹

| 项目 | 值 |
|---|---|
| 版本 | `v33-rc` |
| `target\release\winatelier.exe` / dist | 11,465,216 字节 |
| SHA-256 | `44e3a5db3099ab44d6eb488a6dfd226898dc0d297f4617c36665c193dcd52b48` |
| 工具链 | rustc 1.103.0-nightly (1e69bab43 2026-12-19) / cargo 1.103.0-nightly (27b02cce6 2026-12-18) |
| fmt | `cargo fmt --all -- --check` PASS |
| clippy | `cargo clippy --workspace --all-targets --offline -- -D warnings` PASS，0 warnings（`.work\clippy-v33.log`） |
| tests | `cargo test --workspace --offline` **154 passed / 0 failed**（v32 152 + wa-app 新增 2；`.work\test-v33-final.log`） |
| release | `cargo build --release --offline --bin winatelier` PASS（`.work\release-v33.log`） |
| PE import | `.work\pe_imports.py target\release\winatelier.exe`：24 imports；无 VCRUNTIME140/VCRUNTIME140_1/MSVCP140/ucrtbase/api-ms-win-crt-*；`IMPORT_CRT_CHECK=PASS` |
| PE export | `.work\pe_exports.py`：1 export `RTSSHooksCompatibility` RVA `0x9D3310` DATA_VALUE=0；`PE_EXPORT_CHECK=PASS` |
| 部署 | `dist\WinAtelier-Portable\winatelier.exe` 同 release，`data\` 清空为 **0 项**，`BUILD-INFO.txt` 为 v33 内容（UTF-8 BOM + CRLF） |

### 测试计数明细（最终日志）

wa-app 12、wa-compat 0、wa-core 17、wa-engine 6、wa-feature-api 0、wa-feature-defender 单元 3 + simulated 8、wa-feature-process 2、wa-feature-tweak 6、wa-feature-uninstall 23、wa-ui 23、wa-win 54；合计 **154**。新增两项在 `wa-app/src/logging.rs`。

## 2. 逐文件/逐域改动清单

### 2.1 可读性与字体/布局

- `crates/wa-ui/src/main.rs`
  - 新增 `pub(crate) fn body_font()`（`Microsoft YaHei UI` Normal）；`semibold()` 改用同 family Semibold；`medium()` 仍返回 semibold（保持 v32 约定）；iced `.default_font(body_font())`。
  - 所有 UI `.size()` 小值全局规范化：9→12.0；10/10.5→12.5；11/11.2/11.3/11.5/11.8→12.5；12.0→13.0；12.5→13.0；12.8→13.2。个别边框/不是文字的数字不受影响（只改 `.size(x)`）。
  - `stats_view()` 改成响应式：`win_w < 1240` 使用 2×2 统计卡，避免 980 最小宽度下磁盘/进程线程详情重叠截断；≥1240 仍 4 连排。
  - `main()` 在启动时 `wa_app::install_panic_hook(&AppCtx::default_data_dir())`。
- `crates/wa-ui/src/theme.rs`
  - 深色：fg `#f8fafc`，body `#dde6f2`，muted `#aebcd0`（原 muted `#94a3b8`、body `#cbd5e1`）。
  - 浅色：fg `#0b1220`，body `#172033`，muted `#3b4a61`（原 muted `#475569`、body `#1e293b`）。
- `crates/wa-ui/src/icons.rs`：`sliding_tabs` 字体 height≥32 时 12.5→13.5、否则 12→13；`sliding_segmented` 字体 12→13。
- `crates/wa-ui/src/logview.rs`：`FONT_SIZE 12→13.5`、`LINE_H 22→25`、Canvas Font 改 `crate::medium()`（原独立 Segoe UI Normal）；注释动作日志→会话日志。
- `crates/wa-ui/src/plist.rs`：本地 `semibold` family 改 Microsoft YaHei UI；所有 Canvas 文本 `Font::DEFAULT`→`crate::body_font()`；字号：排序标签/分类标题 11→12.5，分组名/行名 12.5→13.5，PID/CPU/内存 12→13，磁盘/优先级 11.5→12.5，对应 `approx_text_w`/`fit_text` 同步。`ROW_H=34` 未改，放大后行内仍单行不挤。
- `crates/wa-ui/src/detail.rs`：显式 `body_font()`；Canvas 字号 10→11.5、10.5→12、11→12.5、12→13；删未用 Font import。
- `crates/wa-ui/src/m2/list.rs`、`m2/wizard.rs`、`pages/rules.rs`：Canvas/文本字体改 `body_font()`（wizard 修正为 `crate::body_font()`）；list 字号 11→12.5、11.5→12.5、12→13。
- 其他所有 UI 页面（tweaks、defender、logs、settings、automations、m2 等）小 `.size()` 已随全局映射抬高。**无新增字体文件、无改全局 DPI/scale_factor、无换渲染后端。**
- 窄窗修正：`m2/managers_view.rs` 服务卡把状态胶囊移到第二行（不与长标题抢宽），去掉每行重复右键提示；进程统计卡 2×2（见上）。

### 2.2 日志：引擎/应用/原生/UI

- `crates/wa-engine/src/action_log.rs`
  - 删除 `ActionLog::clear`；保留 `append`/`recent`/同会话 `actions.log→actions.old.log` 轮换。
  - 新增 `ActionLog::recent_session(dir, limit)`：按 `actions.old.log` → `actions.log` 顺序取最近 limit 条；`read_session(dir)` 返回两段按时间顺序拼接全文（用于导出）。
  - 测试改名 `append_recent_and_rotate`，去掉 clear 断言，增 `recent_session/read_session` 校验。
- `crates/wa-app/src/logging.rs`（新）
  - `APP_VERSION="v33-rc"`；`logs_root/current_dir/previous_dir`。
  - `prepare_session(data_dir, continue_existing, env_lines)`：新会话轮换 current→previous（如 current 非空），旧平铺 `logs/actions.log|actions.old.log` 迁入 previous（仅 previous 不存在时）；写会话头、环境行。daemon continue 时只确保 current 目录存在。
  - `install_panic_hook(data_dir)`：OnceLock 一次性全局 hook，panic 写 `[PANIC] 负载 @ file:line:col` 到 current actions.log 并 flush；release abort 前执行；main GUI 与 daemon 启动时调用。
  - `log_sizes` 返回 current/previous 总字节数；`recent_current/recent_previous`；`export_logs` 输出带 banner、版本、导出时间、日志目录、previous 段在前 current 段在后、BOM+CRLF、自动建父目录、无 previous 明说。
  - 单测 2 项：会话轮换保留 previous/current 且导出顺序、BOM/CRLF/双语标题；v32 平铺日志迁移到 previous 且与 current 同导。
  - **会话/轮换设计原因**：`current` 代表“本次使用”（包括 GUI 退出后 daemon 续跑），下次 GUI 启动才轮为 previous。不要让 daemon 新起会话直接轮换，否则上次 GUI 会话记录会被 daemon 空会话冲掉。`WINATELIER_CONTINUE_SESSION=1` 是内部环境变量，不是公开 CLI。
- `crates/wa-app/src/lib.rs`
  - `mod logging; pub use logging::{APP_VERSION, install_panic_hook};`
  - `AppCtx::new` 调 `new_inner(data_dir,false)`；新增 `AppCtx::new_continue_session(data_dir)`→`(true)`。
  - `new_inner` 在 spawn EngineHandle 前调用 `logging::prepare_session`，传入应用/PID/exe/OS/ARCH/管理员、设置、引擎配置三组环境行；引擎 log 目录从 `data\logs` 改 `data\logs\current`；构造后把 `rules_error/config_error` 写 `[配置诊断]`。
  - `log_event` 写 current；`recent_log` 读 current 两段；新增 `previous_log`、`log_sizes`、`export_log_to`；删除 `clear_log`。
  - 原生门面：`pick_file_dialog` 已有；新增 `pub fn save_file_dialog(title,suggested_name)`、`export_log_to(data_dir,destination)`、`local_time_string()`。
- `crates/wa-win/src/shell.rs`：新增 `save_file_dialog(title, suggested_name)`，`GetSaveFileNameW`，过滤 `*.txt;*.log`，默认扩展 txt，`OFN_OVERWRITEPROMPT|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR`，UTF-16 建议文件名、最多 32768 u16；取消返回 None。沿用 `OpenFileNameW` 的 ABI 布局。
- `crates/wa-app/src/daemon.rs`：`spawn_daemon` 传环境变量 `WINATELIER_CONTINUE_SESSION=1`；`run_daemon` 有标记则 `new_continue_session` 否则 `new`；安装 panic hook；启动日志注明“继续/新建本次 GUI 会话”；既有启动/停止事件仍写当前日志。
- `crates/wa-feature-process/src/engine.rs`：删除已无调用者的 `EngineRunner::clear_log`（ActionLog clear 已删，防编译失败）。
- `crates/wa-ui/src/main.rs`
  - 删除 `Message::RefreshLog/ClearLog` 及 handlers；新增 `LogShowPrevious(bool)`、`ExportLog`。
  - App 字段新增 `previous_log_lines`、`log_show_previous`、`log_sizes`、`log_exporting`；`reload_log()` 读 current/previous 各 800 条并记 sizes；`refresh_log_if_changed()` 仅当 size 变化再 reload（保留滚动 token）；切换本次/上次才 bump `log_reset_token`。
  - 导出：`start_export_log` 设 exporting，起一次性线程（`wa-log-export`）开原生保存框→`wa_app::export_log_to`；结果经 `OnceLock<(mpsc::Sender<LogExportResult>, Mutex<Receiver<LogExportResult>>)>` 回传，UI 可见 Tick 调 `drain_log_export_results`；成功写 `[日志] 日志已导出…` 事件并 Notice，取消不改日志，失败 Notice 错误；导出结果类型 `Result<Option<String>,String>`（None=取消）。
  - Tick 可见块补 `drain_log_export_results()` 与 Logs 页 `refresh_log_if_changed()`；`TrimNow` reload、文案改“结果写入日志”。
  - `before_exit`：在启用背景引擎时无论 spawn 成功失败都写会话/后台日志（成功写交接，失败写失败原因）；未启用写 `[会话] 应用退出（未启用后台引擎）`。
  - Page title、命令面板条目、侧栏 Nav 改「日志 / Logs」；主页面 `pages/logs.rs` 重写（见下）。命令面板 subtitle 说明本次+上次、环境/动作、可导出。
  - `WINATELIER_DEMO_PAGE=services|components` hooks 调 `m2.open_demo_sys`；`WINATELIER_DEMO_LOG_PREV=1` 直接打开 previous 页签（仅截图用，不影响正常）。
- `crates/wa-ui/src/pages/logs.rs`：重写为 header（标题/说明/导出按钮）、`segmented_control` 本次/上次（含条数）、说明条、空状态（本次/上次不同文案，无清空/刷新按钮）、`logview::view`。导出按钮使用标准 `action_button` + `Glyph::Log`，导出中禁用并显示“正在导出…”。
- `crates/wa-ui/src/pages/automations.rs`：提示文案「动作日志」→「日志」、Action Log→Logs。
- `crates/wa-ui/src/pages/settings.rs`：后台引擎 labels/描述更新（见 §2.3）。
- `crates/wa-ui/src/main.rs` 的 `log_export_channel` 静态类型/导入 `std::sync::{Mutex,OnceLock,mpsc}`。
- `crates/wa-ui/src/logview.rs` 顶部文档注释“action log”→"session log"。

### 2.3 背景引擎说明（无行为更改，除设置文案）

- `crates/wa-ui/src/pages/settings.rs`：label `退出后继续执行规则与自动化（后台引擎）` / `Keep rules & automations running after exit (background engine)`。说明明确：它是无界面 `winatelier.exe --daemon`，按规则中心/自动化配置持续调优先级/亲和性/EcoQoS/ProBalance/SmartTrim/防睡眠并记日志；适用长游戏/渲染/挂机退出后仍生效；只做一次性界面调整保持关闭；关闭界面后不执行规则。未改变 `background_engine` 默认值/开关行为/daemon 协议（除日志继续环境变量）。

### 2.4 Defender UI 简化（后端未改）

- `crates/wa-ui/src/pages/defender.rs`
  - 删除 `DefenderMsg`：`Preflight`、`Ack`、`ArmStage1/ArmStage2/RunStage1/RunStage2`、`ArmRestore/CancelRestore/RunRestore`；新增 `ArmRemoval/CancelRemoval/ConfirmRemoval/ContinueRemoval/RestoreRemoval`。
  - `DefenderState` 移除 `ack`、`restore_confirming`；保留 `preflight`（仅点击后展示自动结果）、`removal_confirming`、进度等。
  - handlers：`ArmRemoval` 仅当 !busy 且 summary 为 None 或 can_retry_stage1 时显示确认；`ConfirmRemoval` 同样门禁后直接 `spawn_defender_action(Stage1)`；`ContinueRemoval` 仅 !busy 且 can_run_stage2；`RestoreRemoval` 仅 !busy 且 can_restore 直接还原；`CancelRemoval` 关确认。不需要 ack/preflight 按钮。
  - `spawn_defender_action` Stage1：后台先 `svc.preflight()`；把报告经 `TweakEvent::DefenderPreflight` 发出；`ready_stage1` 才执行 `svc.execute_stage1`；否则返回内部哨兵 `__PREFLIGHT_BLOCKED__`，随后仍 `svc.overview()`。`apply_defender_preflight` 只存 report，不再错误地提前清 busy。
  - `apply_defender_overview`：遇到哨兵时用 report 的 `blockers_zh/blockers_en` 组本地化 Notice「前置检查未通过，未执行任何移除操作：…」，关闭确认面板；Stage1/2/Restored 分支移除 ack/preflight恢复等旧状态；AwaitingReboot 提示改“重新打开后点「继续完成移除」”；不自动重启、不绕门禁等逻辑未改。
  - UI 移除整段旧 4 步 plan/preflight 按钮/复选框/阶段勾选/二次确认等；新的 `removal` 为短标题 + 两段人话说明（作用/边界/备份位置）+（仅有点击后且有 blockers/warnings 时）自动预检结果 + 确认面板或主按钮/续跑按钮 + 已有 Progress/Result/Steps 摘要 + 一键还原。删除 `plan_line` 未用函数与 `checkbox` import。
  - 当前按钮状态：初始/Stage1Blocked 重试 → 「彻底移除 Defender… / 重试/继续移除 Defender…」→确认；AwaitingReboot/Stage2Blocked 等可跑阶段2 → 「继续完成移除（重启后点击）… / 重试文件步骤…」直接跑；Completed/Restored 等不可移除→只还原/已还原禁用。`danger_button` 仍用标准组件。
  - 注意：`TweakEvent::DefenderPreflight` 事件/“自动预检结果”面板仍存在，只是触发源是 Stage1 worker，不是 UI 按钮。

### 2.5 系统管理：服务与注册表

- `crates/wa-feature-uninstall/src/lib.rs`：`pub use wa_win::svc::{ServiceStartType, ServiceState};`（原仅 ServiceStartType）。
- `crates/wa-ui/src/m2/mod.rs`
  - 导入 `ServiceState`；`ServiceRowItem` 增 `pub start_type: ServiceStartType`。
  - `start_sys_overview_load` 对 services 做双语映射：`running = matches!(s.state, Running)`；state Running/Stopped/StartPending/StopPending/Paused/PausePending/ContinuePending/Unknown(_) → 中文原 `label_zh` / English “Running, Stopped, Starting, Stopping, Paused, Pausing, Resuming, Unknown”；start_type Boot/System/Auto/Demand/Disabled/Unknown → 英/中文；保存 `start_type` 供 UI 高亮。
  - `M2Msg::SvcStart(name)` 前检查 `svc_list` 中该服务 `start_type == Disabled` → 不启动，Notice 提示先把启动方式设为自动/手动再开运行开关（双语）。
  - 选中程序详情底部「注册表 / Registry」按钮改「打开注册表位置 / Open registry location」；M2 添加 `pub(crate) fn open_demo_sys(view)` 只给截图 hook 用（设 tab Backups/sys_view，首次触发 overview 加载）。
- `crates/wa-ui/src/m2/managers_view.rs`
  - import `pill, segmented_control, switch_button`；全部右键/行内 `在注册表中打开`/`注册表` 文案统一「打开注册表位置 / Open registry location」。
  - Services 行重写（详见主文档 §3.5）：状态胶囊 `pill(svc.state_label, p.ok/with_alpha 或 p.muted/p.surface_2)`；标题 `display_name (name)` size14 medium + 第二行状态胶囊/启动方式：svc.start_label；右侧 `运行` 列 + `switch_button(svc.running, SvcStop/SvcStart)` + `打开注册表位置` 按钮；下方 `启动方式` + `segmented_control([自动/手动/禁用])` 当前 `start_type` 高亮，点击 `SvcSetStart(...)`；右键保留启停/设自动/手动/禁用/打开注册表位置/删除服务。移除行内 `停止/启动`、`禁用`、`删除` 四个旧按钮（删除只留右键危险入口）。启动方式三个点：Boot/System 无可高亮项但标签与第二行原值显示真实，Unknown 也不伪造；Switch 点击禁用服务会被 guard 拦截。
  - M2 系统管理页列表最多取 150 条服务（沿用旧 `take(150)`，有搜索过滤；不是 v33 新增限制）；截图在本机 553 条中显示前 150 搜索范围/首屏，确认真实程序运行后由 worker `list_services` 异步填充。

### 2.6 静态 CRT / 构建

- 新增 `.cargo/config.toml`（见主文档 §5/§3.6），对 `x86_64-pc-windows-msvc` 应用 `+crt-static`。
- `.work/pe_imports.py`（新，工作区证据脚本）：PE32+ 数据目录 import index 1，按节表映射 RVA→offset，遍历 IMAGE_IMPORT_DESCRIPTOR 取 Name RVA；输出 `IMPORT_DLL_COUNT=24` 及列表，断言无 `vcruntime140.dll`/`vcruntime140_1.dll`/`msvcp140.dll`/`ucrtbase.dll` 与 `api-ms-win-crt-*`，打印 `IMPORT_CRT_CHECK=PASS`。
- 导入名单（大写原样）：advapi32.dll、api-ms-win-core-synch-l1-2-0.dll、bcrypt.dll、bcryptprimitives.dll、COMDLG32.dll、crypt32.dll、dwmapi.dll、gdi32.dll、GDI32.dll、imm32.dll、kernel32.dll、KERNEL32.dll、ntdll.dll、ole32.dll、oleaut32.dll、opengl32.dll、pdh.dll、powrprof.dll、psapi.dll、shell32.dll、user32.dll、USER32.dll、uxtheme.dll、wintrust.dll。所有都是 OS 自带组件/API set（Win10 22H2 包含 `api-ms-win-core-synch-l1-2-0.dll`，Win8+ 引入），无外部 VC DLL。
- 新 `.cargo/config.toml` 会触发所有依赖重编，离线构建耗时约 55 秒（release），属正常。

### 2.7 文档/截图

- 重写 `docs/HANDOVER.md`；新增本附录；`README.md` 状态改 v33-rc，Platform 表述改 Win10 22H2 x64（静态 CRT）/Win11 21H2+ x64；`docs/ROADMAP-v2.0.md`、`docs/UI-规范与设计检查清单.md`、`docs/M3-系统调优-实现与验收.md` 头部加 v33 当前指引（保留历史 v32 细节）。
- 新增 10 张 v33 证据截图（见 §3）；v32 截图/附录保留为历史；`dist\...\BUILD-INFO.txt` 更新为 v33（BOM+CRLF）；ProcessLasso 镜像主文档+新 v33 附录同步。

## 3. 真实 GUI 验证记录（v33，只读/不点危险动作）

截图位于 `docs\`，调试工具为 `.work\capture-wait.py`（环境变量经命令行/进程环境传入；UAC 提权环境不可靠的变量已避开）。最终 release 截图来自 `target\release\winatelier.exe`（真正的静态 CRT release，管理员 manifest），debug 最小宽度/上次日志页来自 `target\debug\winatelier.exe`；数据各自独立。

| 截图 | 环境 | 看什么 |
|---|---|---|
| `v33-screenshot-tweaks-light.png` | release, light, zh, 默认 1440 逻辑→1800×1125 物理 | 全局字号/颜色/行高、44 项正常渲染、侧栏出现「日志」；发布版 |
| `v33-screenshot-tweaks-min.png` | debug, light, zh, `target\debug\data\settings.json` 设 980×760（无 BOM）→物理 1225×950 | 最小宽度调优卡无标题/说明重叠，四分类/搜索/成对控件正常，可滚动 |
| `v33-screenshot-processes-dark.png` | release, dark, zh, 默认 | 深色色板、进程表 Canvas 字号/内存列、无溢出 |
| `v33-screenshot-processes-min.png` | debug, light, zh, 最小 | **2×2 统计卡**修复后无字卡重叠；进程表列宽可读；详情提示 |
| `v33-screenshot-settings-light.png` | release, light, zh, 默认 | 后台引擎新标签+长说明完整换行、开关正常、无溢出 |
| `v33-screenshot-logs-light.png` | release, light, zh, 默认 | 标题/侧栏「日志」；无刷新/清空；导出按钮；本次/上次分段含条数；环境头/真实 engine 日志多行、13.5 粗体、滚动条；release 旧日志迁移后 previous 有 10 条 |
| `v33-screenshot-logs-previous-min.png` | debug, light, zh, 980×760, `WINATELIER_DEMO_LOG_PREV=1` | 上次会话页签高亮；窄窗说明/分段正常；长环境行窄窗省略号（导出保留全文） |
| `v33-screenshot-services-light.png` | release, light, zh, 默认 | 服务行状态胶囊、运行开关、启动方式三项高亮、打开注册表位置按钮、无旧停止/禁用/删除堆叠 |
| `v33-screenshot-services-min.png` | debug, light, zh, 980×760 | 最小宽度服务行：长标题换行但状态胶囊不竖断，开关和按钮不重叠；旧提示已从每行移除 |
| `v33-screenshot-defender-light.png` | release, light, zh, 默认 | Defender 页变短：暂停区保留真实只读结果（本机 SCM1060/WMI不可用）；移除区短说明+唯一红色按钮；无预检/勾选/阶段按钮 |

其他人工观察（未全部入库）：debug light/dark tweaks（`typo-light.png`、`typo-dark.png`、`tweaks-v33-dark.png`；注意 `typo-*` 拍于日志重命名前，最终截图以 `v33-*` 为准）、settings 最小/默认、rules/automations light、processes 默认；release 运行日志/Defender/服务/tweaks/settings/processes 均无启动崩溃或明显排版回归。release 对旧 `data\logs\actions.log` 的迁移实际生效：启动后 `current\actions.log` 新会话，`previous\actions.log` 保留旧 1573 字节，日志页显示上次 10 条。

### 未执行 / 不能声称的验证

- 没有点击真实「确认移除」「开始临时暂停」「重启并继续」；没有执行真实启用/禁用服务、改启动类型、打开 regedit、写调优、卸载/清理等破坏/改机操作。Defender 截图仅证明只读状态与布局。
- 没有 Win10 22H2 VM 可直接启动新 exe；只做了 PE 导入/字节校验 + Win11 release 启动截图。请用户 VM 复验（如果仍缺 DLL，要具体 DLL 名）。
- 没有人工听/测字体渲染到每个显示器；截图肉眼检查 + 自动布局测试，用户主观可读性仍待确认。
- native `GetSaveFileNameW` 对话框没有自动化点击保存（会阻塞截图），但代码路径已编译；导出后端由单测覆盖。若用户实测保存对话框有问题，优先查 `wa-win::shell::save_file_dialog` 的 `OPENFILENAMEW` 字段/过滤串（当前沿用 pick 的 ABI）。
- Defender 后端模拟测试是 v32 已有的；v33 未改其代码。测试数从 152→154 仅日志两项。

## 4. 关键 API/数据契约（给下一任改代码前）

### 4.1 日志路径与状态机

```text
data/logs/
  current/actions.log       # 本次会话活动段（含 header+环境+事件）
  current/actions.old.log   # 本次会话超限后轮换的上一段（可选）
  previous/actions.log      # 上一次使用会话活动段（含其 header/exit）
  previous/actions.old.log  # 上次的上一段（可选）
  actions.log / actions.old.log  # 仅 v32 旧布局；新会话迁移后应不再写入
```

- 触发点：`AppCtx::new`（GUI）→ `prepare_session(false)`；`AppCtx::new_continue_session`（daemon 交接，带 env）→ `(true)`；每个 `AppCtx::new`（含测试/临时数据）也执行轮换，测试隔离目录无碍。`AppCtx::new` 成功后 `EngineHandle::spawn(logging::current_dir(...))`，所以引擎每行和 UI 事件都在同一会话。
- `AppCtx::log_event` 需 `config.log_enabled`；关闭日志不创建事件但 prepare_session 仍写 header（如果用户关闭日志可能在 UI 仍看到环境头 5 行，这是有意；若要“完全无日志”需另设计，但 v33 没改）。
- `log_sizes` 只统计 current/previous 的 actions.old.log+actions.log；不包含其它文件；Tick 懒重读。
- 导出必须同步读两目录全部现有段；`export_logs` 不做大小限制（每会话最多两段×`log_max_bytes`，默认约 4MB 总量，导出文本 UTF-8 BOM+CRLF）。
- `ActionLog::append` 仍通过 `max_bytes`（默认 config `log_max_bytes`，1 MiB）触发 rename；Windows `std::fs::rename` 覆盖旧 `actions.old.log` 行为需保持；若改多段轮换，必须同步 `recent_session/read_session/log_sizes/export_logs`。
- `prepare_session` 错误只 eprintln 警告不 panic；生产静默降级但不影响启动；新增测试应覆盖当前非空/仅 old 存在/空 current 不覆盖 previous/迁移。

### 4.2 保存对话框

- `wa-win::shell::save_file_dialog(title, suggested_name) -> Option<String>` 仅 Windows 原生；调用线程由 UI 启动的 `wa-log-export` 持有，不在 UI 主线程阻塞。返回路径 UTF-16 lossy；无扩展时 common dialog 默认补 txt。`AppCtx::export_log_to` 的 destination 可能已有同文件，`std::fs::write` 覆盖（对话框已提示覆盖）。
- 任何改动 `OpenFileNameW` 布局需保持 `l_struct_size` 64-bit Windows 的绝对对齐（和现有 pick 相同字段顺序）；新增字段前先看 `wa-win/src/shell.rs` 的既有 struct。

### 4.3 服务模型/刷新

- `M2State.svc_list` 由 `start_sys_overview_load` 一次性填充（系统管理页加载/任务动作完成后重拉；v33 服务操作仍走 `TaskActionDone`，成功/失败会走原逻辑；本次未改失败分支是否 refresh）。`SvcSetStart`/`SvcStart`/`SvcStop` 都是 `M2Msg` → 后台线程 `wa_app::m2::*` → `TaskActionDone`；UI 禁用按钮/状态回读不是假本地切换。
- 现在行内删除入口移除，但右键菜单仍有 `SvcDelete`；若将来加回行内按钮必须用 `danger_button` 或确认，不能恢复旧的普通“删除”直点样式（避免危险与歧义）。
- `ServiceRowItem.start_type` 是 `wa_app::m2::ServiceStartType`；UI 只比较 Auto/Demand/Disabled 三值高亮，Boot/System 显示无高亮但真实 label；不要用 `start_label` 字符串比较判断状态（不同语言/措辞会错），要用枚举。

### 4.4 字体/尺寸约定

- 新增 UI 文本不用再写 `<12.5` 的 `.size`（小型风险标记最低 12.0，图标除外）；中文含混排默认 `tr(...)` + `WordOrGlyph`（多行）或单行 `None`。
- Canvas 新文本传 `crate::body_font()`（普通）或本地 semibold（标题）；要保持 `Shaping::Advanced`（`text_smart/text_basic` 已封装）。`logview.rs` 用 `crate::medium()`。
- 窄窗最小逻辑 980×640（截图为 980×760），新增横排可见元素请在 980 下实测或做响应式（进程统计卡 2×2 是范例）。`win_w <1240` 时统计卡两行，若改阈值需重新截图。
- `.size()` 全局替换脚本是一次性绕过；以后不要盲跑替换整个目录（可能命中 `Pixels`/非文本数字/字符串），目前最终结果已 fmt/clippy/test。

## 5. 复验清单（下一任改完后照跑）

1. `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --offline -- -D warnings`（stderr 重定向到文件后看 `$LASTEXITCODE`，PowerShell 表面红色 native stderr 不等于失败）。
2. `cargo test --workspace --offline` 总计应为 154（若新增测试按新增数；不能降）。重点看 `wa-app logging::tests` 两项、`wa-engine action_log`、`wa-ui` 23 项布局/规则/Defender 元数据、Defender simulated 8。
3. `cargo build --release --offline --bin winatelier`；`pe_imports.py`/`pe_exports.py` 两项 PASS；确认 exe 大小/SHA 后更新文档。
4. GUI 只读：release `WINATELIER_DEMO_PAGE=logs|tweaks|defender|settings|...`、`services`/`components`（需等约 3–5 秒异步服务读取）；debug 最小宽度需先把 `target\debug\data\settings.json` 设 `window_width:980,window_height:760`（UTF-8 无 BOM），或 `--resize=980,760` CLI 参数（`.work/capture-wait.py` 支持；命令行参数经 elevation 更稳）。确认日志旧迁移、本次/上次页签、导出按钮存在且无刷新/清空；Defender 初页只有唯一确认按钮；服务状态/开关/启动方式高亮；tweaks/processes/settings 无重叠。
5. 部署：检查进程无 `winatelier.exe` → copy → 清空 dist data 为 0 项 → 写 BUILD-INFO BOM+CRLF → 同步镜像。**不要用 dist data 运行测试**；如有用户进程在跑，不要强杀。
6. 完成检查：`git status` working tree 仍含大量未跟踪 M1/M2/M3/v33 文件，HEAD 仍旧 `cd2d570`；没有 commit/push/zip。文档镜像与主文件逐字节比对。

## 6. 已知坑/容易改回退的点

- **最大坑**：日志轮换不要放在 `run_daemon` 的新进程 default `AppCtx::new` 上；必须让 daemon 用 `WINATELIER_CONTINUE_SESSION=1` → `new_continue_session`。如果用户关 GUI 后又看日志发现 previous 被空 daemon 覆盖，就是这个环境变量/分支丢了或 `spawn_daemon` 没设置。
- `prepare_session` 先检查 current 非空再 rename；仅检查目录存在会把空目录当上次会话，清掉 previous。
- `export_logs` 的 BOM 写在读入后输出；用无 BOM 读回测试会失败；CRLF 转换先 normalize `\r\n→\n` 再 `\n→\r\n`，不要重复 CR。
- `ActionLog::recent` 只读活动段，旧调用者不要误以为它含 archive；UI/AppCtx 用 `recent_session`。清空相关 API 已删，不要再加回来当“方便”。
- `DefenderState.preflight` 现在可能在点击后显示；`apply_defender_preflight` 不应清 `busy`；Stage1 worker 的 sentinel 必须保持与 UI 匹配，若改字符串同时改两端。不要恢复独立 Preflight 按钮/ack 字段（已删除会编译失败）。
- 服务行的 `pill`/segmented 标准控件在最小宽度下占用增加，已用分行解决；改回 title_row 内放 pill+长标题会在 980 下把“已停止”竖排断字。
- 全局字号放大后进程统计卡 4 连排会在 <1240 重叠；响应式判断用 `self.win_w`，不要删。
- `+crt-static` 影响整个 workspace（debug/test/release），若在 `.cargo/config.toml` 改成 target-only 别的 triple 或删除，Win10 会重新依赖 VCRUNTIME；`wa-ui` 的 `build.rs` 资源设置不负责 CRT。
- 字体使用了 `Microsoft YaHei UI` 显式 family；如果某些机器没有这个 family，iced/fontdb 会回退，可能视觉不同——若用户 Win10 上中文字体差异大，优先让用户截图并提供 system fonts，别随意换回 Segoe UI（那是这次可读性差的主因之一）。`medium()` 仍映射 semibold，不要为了“更细”改回 Normal，用户已多次抱怨细笔画。
- 文档与代码数字：v33 release 11,465,216 / SHA `b0ce...74c4`；如果下一轮改代码后未重新构建就写文档会导致指纹过期。当前 BUILD-INFO 应在部署后核对与 dist 哈希一致。

## 7. 给下任的初始行动建议

1. 先读主文档 + 本附录 + v32 附录 §4（Defender 不变量）；不要重跑 make-icon/不要提交。
2. 若用户反馈 Win10 VM 仍缺 DLL：先让其确认拿的是 v33 新包（11,465,216 bytes / SHA b0ce…），再让其报准确缺失 DLL 名；导入表已证明无 VC 运行库，若是其它名称（如 `api-ms-win-core-path-l1-1-0.dll` 等）另查 target/API 兼容，不要猜。
3. 若用户反馈“字还是糊”：让用户指出页面/控件并给其屏幕分辨率/DPI；当前已经是 13–13.5 主体/Min YaHei UI/更高对比，下一步应是定点（某页面控件线框、某些字仍太小/太粗过重）而不是再次全局膨胀。检查 `docs/v33-screenshot-*` 与其机器是否一致。
4. 若用户反馈日志导出：优先让其打开导出的 txt 是否含“上次会话/本次会话”两段、中文/BOM 是否正常；如保存框异常看 `save_file_dialog`，如内容缺 previous 看轮换/daemon env 分支/迁移。
5. 若用户要求继续改代码：先更新 todo/计划，改完重跑 §5 全量门禁和 GUI 最小宽度，再重写/更新 HANDOVER 与本附录/镜像和 BUILD-INFO；用户未说「通过」前继续只覆盖 dist 便携目录。

## 8. 本次所有相关文件清单（相对 `D:\AI Work\WinAtelier`）

新增：`.cargo/config.toml`、`crates/wa-app/src/logging.rs`、`docs/v33-rc-交接附录-修改清单与验收.md`、`docs/v33-screenshot-*.png`（10 张）、`.work/pe_imports.py`（测试脚本，不部署；`.work` 还有临时截图/夹具/测试日志）。
修改（v33 相关）：`crates/wa-engine/src/action_log.rs`、`crates/wa-app/src/lib.rs`、`crates/wa-app/src/daemon.rs`、`crates/wa-win/src/shell.rs`、`crates/wa-feature-process/src/engine.rs`、`crates/wa-feature-uninstall/src/lib.rs`、`crates/wa-ui/src/main.rs`、`crates/wa-ui/src/theme.rs`、`crates/wa-ui/src/icons.rs`、`crates/wa-ui/src/logview.rs`、`crates/wa-ui/src/plist.rs`、`crates/wa-ui/src/detail.rs`、`crates/wa-ui/src/m2/mod.rs`、`crates/wa-ui/src/m2/list.rs`、`crates/wa-ui/src/m2/managers_view.rs`、`crates/wa-ui/src/m2/wizard.rs`、`crates/wa-ui/src/pages/logs.rs`、`crates/wa-ui/src/pages/defender.rs`、`crates/wa-ui/src/pages/settings.rs`、`crates/wa-ui/src/pages/automations.rs`、`crates/wa-ui/src/pages/rules.rs` 及其他 wa-ui 页面（小字号全局规范化）、`README.md`、`docs/HANDOVER.md`、`docs/ROADMAP-v2.0.md`、`docs/UI-规范与设计检查清单.md`、`docs/M3-系统调优-实现与验收.md`；镜像 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`、`...\WinAtelier-v33-交接附录.md`。既有 M1/M2/M3 未提交文件仍在 working tree，不要误当本轮新增删除。
