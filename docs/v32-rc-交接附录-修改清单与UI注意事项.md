# v32-rc 交接附录：修改清单、首轮 UI 要求对照与接力注意事项

> 适用版本：`v32-rc (M3 Tweak UX + Defender Dual Paths)`  
> 编写时间：2026-12-21（Asia/Shanghai）  
> 给下一个 Agent / 模型：本文是 [HANDOVER.md](HANDOVER.md) 的详版附录。先读 HANDOVER 的红线与状态表，再读本文了解「上一任具体改了什么、为什么改、哪里容易改坏、哪些没有真实验证」。镜像位置：`D:\AI Work\ProcessLasso\WinAtelier-v32-交接附录.md`。  
> 范围：本文只描述工作区 `D:\AI Work\WinAtelier` 的 `v32-rc` 未提交改动；Git HEAD 仍是 `cd2d570`，未 commit / push / 正式 zip。

---

## 1. 30 秒接力摘要

本轮只做了两大功能块和一项被 GUI 验证揪出的底层修复：

1. **44 项系统调优展示重构**：标题中性名词化；单开关全部换成双选项滑动分段；危险选项标准危险色；安全项轻量风险、重启提示入标题行；人话说明两侧；新增跨 44 项搜索；第三/非二元状态显示实际值；读取拒绝如实报错。可逆注册表后端仍是原来的精确原值 + UTF-16 `.reg` + `tweak-rollback.json` + 写后回读 + 失败自动还原 + 最近一次还原，没有改成 Defender 式文件删除。
2. **Defender 从 0 到 1 的独立高风险模块**：新增 `wa-feature-defender` 与 `wa-win/src/defender.rs`。「临时暂停」只读 SCM + MsMpEng 进程 + WMI，只开官方 Windows 安全中心 URI，用户手动关/开，WinAtelier 回读确认并记录/结束暂停，可选择 15/30/60 分钟应用内提醒。「彻底移除」是独立红色高危区、独立清单/备份事务、预检→知情勾选→二次确认→阶段 1 停用策略/任务/服务→手动重启→阶段 2 备份校验后删文件→可一键还原；绝不杀 MsMpEng/NisSrv、不停真实服务来模拟暂停、不绕过篡改防护、不碰 Security App/托盘/UAC/VBS/系统更新。
3. **窄窗 Tick 卡加载修复**：`wa-win::tray::main_window()` 纯按面积取最大窗口，在最小 980px 宽度可能选中不可见的大 helper/swapchain 窗口，`main_window_visible()` 返回 false，导致现有 Tick 不排空 mpsc 事件，页面停在「正在读取…」。现在优先取 `IsWindowVisible` 的顶层窗口，无可见窗口才回退。

**验证边界必须先知道**：本机测试环境 `WinDefend` SCM 1060 不存在、Defender 目录不存在、Defender WMI 提供程序不可用。因此真实 GUI 只验证了「如实显示不存在/未知」、暂停/移除页面渲染、预检入口与只读状态；真实暂停、真实删除/还原在本机没有端到端执行。危险按钮没有在真实主机点击；删除/还原逻辑由临时文件目录 + HKCU 测试注册表 + 模拟服务/任务后端的 8 项集成测试验证。

---

## 2. 按文件列出的实际改动

### 2.1 工作区 / 依赖 / 门面

| 文件 | 本轮改动 | 下一轮注意 |
|---|---|---|
| `Cargo.toml` | `workspace.members` 增加 `crates/wa-feature-defender` | 继续离线构建；不要移除 `[patch.crates-io]` 的 iced vendor 补丁 |
| `crates/wa-app/Cargo.toml` | 增加 `wa-feature-defender = { path = "../wa-feature-defender" }` | `wa-ui` 仍只能依赖 `wa-app`，不要直接加 feature crate 依赖 |
| `crates/wa-app/src/lib.rs` | `pub use wa_feature_defender as defender;`；`AppCtx` 新增 `defender: DefenderService`、新构造、`pub fn defender(&self) -> &DefenderService` | 保持 re-export 门面；新增 Defender 能力先加到 feature crate 再经这里暴露 |

### 2.2 `crates/wa-win`（唯一允许 `unsafe`）

| 文件 | 本轮改动 | 下一轮注意 |
|---|---|---|
| `src/defender.rs`（新） | `pub struct DefenderStatus`：`win_defend_exists/state/start/error`、`engine_running/pid`、`realtime_protection_enabled`、`is_tamper_protected`、`am_running_mode`、`wmi_error`、`checked_at`。`pub fn read_status()` 用 `svc::query_service("WinDefend")` + `snapshot_processes()` 找 `MsMpEng.exe` + 隐藏 `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command` 只读 `Get-CimInstance -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpComputerStatus`；8 秒超时，杀子进程并 join 读取线程。`open_threat_settings()` 只 `shell::open_url("windowsdefender://Threatsettings")`。`system_uptime_ms()`/`boot_time_epoch()` 用 `GetTickCount64`。测试 `parses_wmi_fields_without_guessing_on_bad_output` | WMI 字段不能用注册表值替代；字段缺失/退出非 0/超时必须落到 `None + wmi_error`，不能默认为关闭；不要改成杀进程/停服务；PowerShell 仅只读 CIM，不改机器策略；若换 COM 实现，保持返回语义和超时/句柄回收 |
| `src/lib.rs` | 增加 `pub mod defender;` | 保持 `RTSSHooksCompatibility=0` 导出定义 |
| `src/reg.rs` | `RegData::kind_label()`；`try_read_value()` 区分缺失与访问错误；`single_value_reg_file()` 生成每值 UTF-16LE BOM `.reg`（不存在时写注释，仍带 BOM） | 原 `read_value` 保留供其他旧代码；tweak `read_state` 与 Defender 精确快照用 `try_read_value` 区分错误。改 `.reg` 格式时同步测试 BOM/值行 |
| `src/svc.rs` | 新 `set_delayed_auto_start(name, delayed)`，`ChangeServiceConfig2W(SERVICE_CONFIG_DELAYED_AUTO_START_INFO)`，供还原原 `Auto + delayed` 元数据 | 继续只使用 SCM API；不要引入直接写 Services 注册表替代 SCM 的快捷方式 |
| `src/tray.rs` | `main_window()` 先筛 `IsWindowVisible` 的候选再按面积取最大；无可见候选才回到旧逻辑 | **不要退回纯面积选择**。这是 980px 最小宽度下后台事件不排空的根因；改窗口枚举后至少在 980×760 真实 GUI 验证一次状态能加载 |
| `Cargo.toml` | 本轮没有新增 native 依赖；使用既有 `windows-sys` 特性（SystemInformation/Services） | 第三方/网络/WMI crate 不要联网拉取；离线依赖需 vendor/cache |

### 2.3 `crates/wa-feature-tweak`（纯 Rust，零 unsafe）

| 文件 | 本轮改动 | 下一轮注意 |
|---|---|---|
| `src/catalog.rs` | 新 `TweakChoice{First,Second}`（serde snake_case，默认 First）、`TweakReading{choice:Option<TweakChoice>,detail_zh,detail_en}`；`TweakMeta` 新 `option_zh:[&str;2]`、`option_en:[&str;2]`、`danger:Option<TweakChoice>`，44 项标题/说明全部重写。`actions(choice)` 成为对外方案入口，内部 `actions_legacy(enabled)` 保留原 44 项注册表计划；`first_is_legacy_enabled()` 负责把左/右选项映射到旧 `enabled` 分支。新增 `default_choice()`、`plan_matches()`、`read_dwords()`、`custom_reading()`、`read_state()`、`is_first()` | 加/改项必须同时检查：① 标题中性（不要出现「开启/关闭/显示/隐藏/禁用/阻止/移除/延长/启用/禁止/删除」）；② 两个 option 中英文非空且互异；③ 中英文说明都包含两个 option 标签的原文（测试断言）；④ 左/右与 legacy 分支映射 `first_is_legacy_enabled` 是否要对调；⑤ 缺值默认 `default_choice` 是否符合 Windows 实际；⑥ 第三状态是否要进 `custom_reading` 给具体值；⑦ `danger` 用 First 还是 Second |
| `src/lib.rs` | `TweakStatus.enabled: Option<bool>` 改为 `reading: Option<TweakReading>`；`list_status()` 调 `read_state()`；`apply(id, choice: TweakChoice)`；`apply_plan` 接收 `TweakChoice`；`RollbackRecord.requested_enabled: bool` 改为 `#[serde(default)] requested_choice: TweakChoice`（旧记录缺字段回退 First，回滚只依赖快照）；成功文案改成「标题已设为选项标签」；测试新增中性标题/成对选项/说明覆盖两侧，共 6 项 | 不要再引用 `status.enabled` 或 `id.actions(true)`；如果改 `tweak-rollback.json` 版本/字段，必须做兼容或迁移，读取损坏日志要拒绝继续；继续保留所有写入前快照/失败自动还原逻辑 |
| 现有后端 | 精确原值/类型、UTF-16 `.reg`、`tweak-backups/record-NNNNNN`、`tweak-rollback.json`、逆序最近一次还原、`tweak-audit.log` 未换模型 | Defender 不得复用或污染这一事务；普通调优也不得复制 Defender 的文件删除/服务禁用逻辑 |

**已知危险/弱化选项**（通过 `danger: Some(...)` 标红）：Windows 更新暂停期→Second（暂停至2042年）、系统还原→Second（关闭）、受保护的操作系统文件→First（显示）、Windows 功能更新版本→Second（固定当前大版本）、CPU 漏洞缓解→Second（降低防护）、内存完整性→Second（关闭）、智能应用控制→Second（关闭）、UAC 管理员提示与安全桌面→Second（降低提示）。改标签顺序时 `danger` 也要跟着换。

**缺值默认/第三状态特别注意**：`default_choice` 里 First/ Second 列表不是装饰，影响缺失注册表值时的显示。`custom_reading` 对更新暂停自定义到期、传递优化其他 DownloadMode、功能更新非模板 pin、CPU 缓解自定义组合、HVCI Enabled=1、WDAC 1/2、UAC 自定义组合、`Shell Icons\29/77` 自定义路径给具体值；其余给「自定义或策略接管」。如果用户反馈某项状态不对，先现场只读查询其值，再决定改 `default_choice` 或 `custom_reading`，不要用猜默认值掩盖读取错误。

### 2.4 `crates/wa-feature-defender`（新独立 crate，纯 Rust，零 unsafe）

| 文件 | 内容 | 维护要点 |
|---|---|---|
| `Cargo.toml` | 仅依赖 `wa-win`、`serde`、`serde_json` | 不加联网/HTTP/第三方提权库 |
| `src/model.rs` | `StartMode`/`RunState`/`DefenderStatus`/`PauseState`/`SavedRegData`/`RegistryValueBackup`/`RegistryTreeBackup`/`ServiceBackup`/`TaskBackup`/`FileBackup`/`StepStatus`/`RemovalStage`/`RestoreItem`/`RestoreReport`/`Manifest`/`RemovalProgress`/`RemovalSummary`/`PreflightReport`/`DefenderOverview` | 清单 schema 版本当前 `version=1`；改字段先想迁移/旧清单兼容；`DefenderStatus::read()` 调 `wa_win::defender::read_status` |
| `src/backend.rs` | `RemovalBackend` trait（时间、提权、注册表读写/枚举/导出/删值/删树、服务查询/设启动/延迟/启停、任务枚举/设启用、文件存在/类型/复制/删除、引擎运行、写探针、service_names/file_targets）+ 生产 `WinBackend`；`copy_tree_checked` 拒绝符号链接/重解析点，复制到目录/文件，恢复覆盖只读目标前清只读 | 所有测试只能替换模拟后端；不要在测试使用 `WinBackend` 真实服务/目录。`service_names()` 与 `file_targets()` 是唯一目标清单入口；改它会改变实际删除范围，必须同步 UI 说明/验收文档/模拟测试 |
| `src/pause.rs` | `pause_path/load_pause/save_pause`（`data\defender-pause.json` 原子写）；`open_official_settings` 只开官方 URI 并审计；`confirm_pause` 仅 `RTP==Some(false)` 记录，RTP 开/未知拒绝；`reconcile_pause` 仅 RTP 真开启时结束 active；`fire_due_reminder` 一次性到期标记+审计；3 项单元测试 | 不要为了“方便”在确认时停止服务或写策略；未知绝不能当 false；提醒只在现有可见 Tick 调；退出后没有进程，不能承诺后台强制恢复 |
| `src/removal.rs` | 目标定义、Manifest 原子保存、会话目录创建/读取、`verify_backup_tree`（相对路径/类型/大小/每文件 SHA-256 + 树摘要）、`RemovalEngine::execute_stage1/execute_stage2/restore`、还原逐项报告、`summarize`；~2183 行 | 安全不变量见下一节；不要跳过备份校验/Manifest 持久化/重启与服务门禁直接删文件 |
| `src/lib.rs` | `DefenderService`：`read_status`、`open_official_settings`、`confirm_pause`、`refresh_pause`、`fire_due_reminder`、`latest_summary`、`overview`、`preflight`、`execute_stage1/2`、`restore_removal`；`append_audit` 写 `data\logs\defender-audit.log` | UI 只调该门面；`overview()` 会按真实 RTP 校正旧暂停记录（活动→结束），其余为只读 |
| `tests/simulated.rs` | 8 项模拟测试：临时文件 + 真实 HKCU 重映射测试树 + 内存服务/任务 + 注入故障。覆盖完整 roundtrip、未重启拒绝、注册表组失败回滚、坏备份不删、复制失败不删/还原、引擎运行不删、还原失败重试、损坏清单阻止、无会话只读不建目录 | 新增危险分支先在模拟后端加故障测试；不要改成真实 HKLM/SCM/Defender 路径 |

### 2.5 `crates/wa-ui`（零 unsafe）

| 文件 | 本轮改动 | 维护要点 |
|---|---|---|
| `src/icons.rs` | 新增 `pub fn sliding_segmented_toned(items, height, danger_idx)`，扩展 `SlidingTabsProgram` 的 `danger_idx` 字段：危险选项选中用 `p.danger`/`p.on_danger`，未选危险项文字 `p.danger`。原 `sliding_tabs` 传 None；原 `sliding_segmented` 现委托 `sliding_segmented_toned(items,height,None)` 保持其他页面兼容 | 不要在页面重写 Canvas 分段；改样式只在 icons/widgets/theme 标准层；动画收敛逻辑保持 |
| `src/widgets.rs` | 新增 `paired_choice_control([String;2], selected: Option<usize>, danger_idx: Option<usize>, messages:[Option<Message>;2])`（容器固定 `276px`，调用 `sliding_segmented_toned(...,32.0,danger_idx)`）；新增 `danger_button(label,glyph,message)`（32px、Shrink、padding 14、`center_y(Length::Fill)`、`Wrapping::None`、`theme::danger_button`） | 调优行只用 `paired_choice_control`；不要改回 `switch_button`。`danger_button` 只给红色高危确认/最终删除确认；普通按钮仍 `action_button` |
| `src/theme.rs` | 新增 `danger_button` 样式（hover/pressed/disabled/active），不破坏 `primary_button/secondary_button/segment_button` | 与其他页面兼容；不要改全局 palette 破坏对比度 |
| `src/pages/defender.rs`（新） | `TuneSection{Tweaks,Defender}`、`DefenderMsg`、`DefenderReason`、`DefenderState`、`App::open_defender_section/on_tweaks_shown/start_defender_load/handle_defender_msg/apply_defender_preflight/apply_defender_progress/apply_defender_overview/maybe_defender_reminder/defender_section_view`；全部 Defender 卡片/状态格/警告/确认/进度/步骤结果/还原报告 UI；不直接引用 wa-win | 新 Defender 展示改这里；不要用 `switch_button`/Toggle 表示移除或暂停；不要绕过确认/勾选/预检条件；大事件用 `Box<DefenderOverview>` 避免 clippy large enum；高危路径文字必须与后端真实范围一致 |
| `src/pages/tweaks.rs` | `TweakMsg` 增加 `SetSection(TuneSection)`、`Defender(DefenderMsg)`；`TweakEvent` 增加 `DefenderOverview(DefenderReason,Box<DefenderOverview>,Option<String>)`、`DefenderPreflight(PreflightReport)`、`DefenderProgress(RemovalProgress)`；`TweakState` 增 `section/category/query/defender` 等（`busy` 只作用普通调优，`defender.busy` 独立）；`poll_tweak_events` 排空两类事件；`apply_tweak_demo_filters`；`tweaks_view` 顶部双段切换；`tweak_row` 只用成对控件与轻量风险/重启提示 | 添加调优行只用标准组件；搜索跨 44 项不按当前分类限制；切分类清 query；`list_token` 更新重置滚动标识；状态 `reading` 为 None 时禁用两侧并显示错误 |
| `src/pages/mod.rs` | `mod defender;`，re-export `TweakEvent,TweakMsg,TweakState`（`defender.rs` 用 `super::TweakEvent`） | 保持模块可见性最小化 |
| `src/main.rs` | `WINATELIER_DEMO_PAGE=defender` 调 `open_defender_section()`；App::new 调 `apply_tweak_demo_filters()`；`SetPage(Tweaks)` 改 `on_tweaks_shown()`；可见 Tick 排空后调 `maybe_defender_reminder()` | 不新增订阅/定时器；提醒仅在 visible 分支；demo hooks 只读/不改变危险 backend；保留 `WINATELIER_EXIT_ON_CLOSE` 测试用途 |

### 2.6 文档、截图、部署

| 路径 | 本轮变化 |
|---|---|
| `docs/HANDOVER.md` | 重写为 v32-rc 完整交接（状态表/红线/UI/Defender/代码图/命令/历史/接力提示），新增指向本文附录 |
| `docs/v32-rc-交接附录-修改清单与UI注意事项.md`（新） | 本文：逐文件、逐 UI 要求、逐安全不变量、限制与下一轮清单 |
| `docs/M3-系统调优-实现与验收.md` | 重写为 v32-rc 详细实现与验收（44 项对照表、B1/B2 流程/范围/限制、真实测试证据、截图、部署元数据） |
| `docs/UI-规范与设计检查清单.md` | 增补 `paired_choice_control`、`danger_button`、`sliding_segmented_toned`、禁止调优单开关、第三状态规则、Defender Tick 提醒、可见主窗口规则、发布前检查 |
| `docs/ROADMAP-v2.0.md` | 将 M3 标为已在 v32 落地，更新组件表/页面表/步骤 |
| `README.md` | 状态更新为 v32-rc；构建命令带 `--offline`；链接 M3 验收与 ROADMAP-v2 |
| `docs/m3-screenshot-*-v32*.png` | 25 张本轮真实 GUI/布局夹具截图（命名见 §5） |
| `dist\WinAtelier-Portable\winatelier.exe` | 覆盖为 v32-rc release，大小 11,379,712，SHA-256 `3cbc15f634c2730994a2ab5533ac6acaf4ae5ab0b570bac88edfa884d60fddcd` |
| `dist\WinAtelier-Portable\BUILD-INFO.txt` | UTF-8 BOM + CRLF，记录 v32-rc/大小/哈希/改动/152 测试/PE 导出 |
| `dist\WinAtelier-Portable\data\` | 部署前检查旧 data 只有 v31 体验生成的 settings.json 和 m2/apps-cache.json；部署时清空为空目录（0 项），没有旧回滚/Defender 备份 |
| `.work/capture-wait.py`、`.work/pe_exports.py`、`.work/make-defender-ui-fixture.py` | 仅本地调试/截图/PE 校验辅助；不打包进 exe；夹具临时目录 `.work/gui-fixture-defender` 截图后已删除 |

---

## 3. 首轮用户 UI 注意事项逐条对照（不得回退）

| 首轮要求 | v32 落实位置 | 下一轮维护/自检 |
|---|---|---|
| 1. 标题只用中性功能名词，禁止「开启/关闭/显示/隐藏/禁用/阻止/移除/延长」等动作/状态 | `catalog.rs` 44 项 `title_zh/title_en`；`TweakMeta` 注释；测试 `titles_are_neutral_nouns_and_every_entry_has_two_distinct_explicit_options` 检查中英文禁用词 | 新标题先过测试；选项标签可以写动作（是选项不是标题）；不要把英文动词（enable/disable/show/hide/block/remove/extend 等）塞回英文标题 |
| 2. 不使用单个 `switch_button`；右侧始终两个互斥分段，当前状态一眼可见，未选也明确含义；复用 `widgets::segmented_control`/`icons::sliding_segmented`，不在页面手写按钮样式，危险样式扩展标准组件 | `widgets::paired_choice_control` → `icons::sliding_segmented_toned`（由 `sliding_segmented` 扩展）；`theme::danger_button`；`pages/tweaks.rs::tweak_row`；`pages/defender.rs` 高危用 `danger_button` | 调优/Defender 不允许 `switch_button`；不要在页面写 `.style(move ...)` 按钮；加新危险色只在标准组件加 `danger_idx`/style；保留其他页面兼容 |
| 3. 普通二元用「开启/关闭」；方向/安全语义用明确成对标签（显示/隐藏、允许/阻止、保留/降低防护）；非二元不用假开关（更新暂停 正常更新/暂停至2042年、任务栏对齐 居中/靠左、系统决定类显示具体状态） | 44 项 `option_zh/option_en` 见 M3 验收表；`read_state()` 精确匹配两侧；`custom_reading()` 具体第三状态；系统决定项（HVCI/SAC）标签「系统决定/关闭」且说明「不代表强制开启」 | 新增选项先定义两侧实际写入值；第三状态不能硬匹配；缺值默认要保守、注释来源；不要为了好看强行选中一侧 |
| 4. 风险标签不每行大块；安全轻量；进阶/高危明显；重启/建议放标题旁或说明附近，不放右栏上方造成右栏高矮不一 | `pages/tweaks.rs::risk_marker`（安全=绿勾+小文字，进阶/高危胶囊）、`restart_hint`（标题行图标+小文字）、右栏仅 `paired_choice_control`；`tweak_row` 右侧固定组件、左栏说明/当前状态 | 不要把 badges 塞回右栏；不要右栏固定高不同；风险变级需同时看颜色/标签/危险选项 |
| 5. 每项保留一句人话说明「开是什么、关是什么、影响什么」，高危不模糊 | `catalog.rs` 44 项 `description_zh/description_en`；测试断言每个说明包含两侧 option 原文 | 不要只写注册表值/「同上」；高风险写明被削弱的安全属性/重启/原值不恢复等；中英文同步 |
| 6. 保留四类、滑动分类、搜索/刷新/一键还原、回读后端；中英双语、深浅主题、中文 `WordOrGlyph`、Shrink `center_y(Fill)`、不新增条件 root/stack、不新增空闲动画/全局 CursorMoved | `tweaks.rs` 四类 `Category::ALL` + `sliding_tabs` + `search_box` + 顶部刷新/一键还原；`TweakService` 原后端；`main.rs` 可见 Tick 排空；`widgets::action_button`/`danger_button` 都 `center_y`；注意 `pair` 内 `Text` 用 `WordOrGlyph`/`None` | 不要把搜索删成当前分类局部；不要改回条件 stack；不要新增 `window::frames()` 常开或全局 CursorMoved；新回滚逻辑不动旧 `.reg`/原值语义 |
| 7. 改完真实 GUI 浅/深图逐项目视检查标题、选项、重启提示、滚动、窗口宽度，不把未验证布局交付 | 真实 debug GUI 截图 25 张（见 §5），覆盖浅/深、中/英、四类全部条目、搜索、滚动到底、最小宽度 980×760、Defender 上下、夹具结果；实际发现并修复 `main_window()` 窄窗问题 | 每次 UI 改动后至少重拍/重看浅/深 + 最小宽度；启异步读取页面等状态加载完再截图；不要仅凭编译通过交付；夹具结果必须标注是合成非实机 |
| 总约束：独立 crate、`wa-ui→wa-app→feature→wa-win/engine/core`、只 `wa-win` unsafe、修改前备份/回读/还原/审计、本体数据只在 exe 同级 `data\`、复用组件/不重跑 make-icon/不破坏 RTSS 导出、耗时后台线程仅用现有可见 Tick、内存句柄释放 | 本文 §2 全部文件；`wa-feature-defender`；`wa-win/src/defender.rs`；`data\defender-*`；`main.rs` 现有 Tick；`RTSSHooksCompatibility` 保留 | 每次加功能检查依赖方向与 unsafe；不要在 `wa-ui` 直接 `std::process`/Win32；网络请求/第三方下载禁止；删除/修改系统前先备份并测试失败路径；构建后校验 PE 导出与 `BUILD-INFO` |

### 3.1 容易忽略的 UI 细节（本轮实际踩到/验证过）

1. **默认窗口与最小宽度是两种布局**：默认 1440×900 逻辑下说明一行/两行；980×760 逻辑（125% DPI 为 1225×950 物理）时左说明会换行，但右 276px 分段器必须保持两格等宽且不压字。截图文件名 `*-minwidth.png` 是 980 宽验证，不要覆盖成默认大小。
2. **风险色不是越多越好**：安全行只有绿色对勾 + 「安全」小字；不要把安全也做成胶囊，否则视觉噪声回退。
3. **非二元状态既不选左也不选右**：`paired_choice_control` 的 `selected=None` 时没有高亮滑块，靠左侧「当前：…」说明真实值；不要为了“总有选中”硬填一侧。`read_state` 返回 `Err` 时 `reading=None`，两侧按钮消息为 `None` 且显示红色错误。
4. **`DeliveryOptimization` 实际读的是 `HKEY_USERS\S-1-5-20` 服务 SID**，普通/受限令牌或 ACL 可能拒绝；当前真实 debug 截图出现红色「状态读取失败…拒绝访问（错误码 5）」。这比旧版静默读 `None` 猜默认值诚实；如果未来要提升读取率，必须先证明权限模型可靠，不能吞错误猜状态。
5. **Windows Update 暂停的实际值可能是自定义年份**：不要只判断 2042；`custom_reading` 显示 `PauseUpdatesExpiryTime`。`ShortcutArrow` 在真实主机值 `%systemroot%\Blank.ico` 也不等于本工具两个模板，所以显示「自定义外壳图标覆盖：Shell Icons\29 = ...（REG_SZ）」，这是正确行为。
6. **Defender 页面顶部圆点/状态实时来自真实读取**：WMI 查询异步，`capture-win.py` 只等 0.9s 可能拍到「正在后台读取…」；用 `.work/capture-wait.py --wait=3.6` 等加载完成。不要为了截图好看伪造状态。
7. **Defender 高危区不是开关**：禁用阶段按钮在未预检/未勾选时确实显示 disabled，下面必须保留「先运行前置检查并勾选…」提示；只有预检通过 + `ack=true` 才发 Arm 消息，Arm 后还要红色确认框内再点 Run。不要简化成一次点击直接执行。
8. **结果页夹具与真实结果要区分**：`m3-screenshot-defender-v32-fixture-results-*.png` 来自 `.work/gui-fixture-defender` 的合成 Manifest，用于检查步骤/失败/还原报告布局，不是本机实际移除结果；夹具目录已删。真实只读截图 `m3-screenshot-defender-v32-*.png` 只表明本机无 WinDefend/WMI 的真实状态。
9. **中文环境变量通过 `.work/capture-wait.py` 的 UAC 提权重启可能被截成 `??`/替换字符**：截图脚本的 `--wait= --scroll= --resize=` 要用命令行参数（会随 elevation 重传）；`WINATELIER_DEMO_PAGE`/`THEME`/`LANG`/`TUNE_CAT` 等简单 ASCII 曾可传；中文搜索验收用 ASCII `Hide`，不要拿被 helper 搞坏的 `??` 截图当应用 bug。
10. **修改 debug `settings.json` 必须 UTF-8 无 BOM**：Windows PowerShell 5.1 的 `Set-Content -Encoding UTF8` 会写 BOM，`AppSettings::load` 解析失败回默认 1440×900，看起来像最小宽度没生效。用 Python `encoding="utf-8"` 或 .NET `UTF8Encoding(false)`；截图后记得恢复/清理调试数据，不写入 `dist\data`。
11. **不要动 `dist\data` 做测试**：真实 GUI 用 `target\debug\data` 或复制 debug exe 到 `.work` 临时目录；部署清空后的 dist data 必须保持 0 项。
12. **真实主窗口可见性影响的不是新 Defender 专属**：是全部页面共享现有 Tick 的 `poll_tweak_events()`/提醒，所以窄窗修复对普通调优和 Defender 都必要。

---

## 4. Defender 设计与安全不变量（下一轮改这里前必须读）

### 4.1 两条路径必须继续分开

```text
wa-ui pages/defender.rs
   ├─ 临时暂停 ──► DefenderService::confirm_pause / refresh_pause / fire_due_reminder
   │                 └─ data\defender-pause.json + logs\defender-audit.log
   └─ 彻底移除 ──► DefenderService::preflight / execute_stage1/2 / restore_removal
                     └─ data\defender-backups\<session>\...
```

- 普通 44 项：`TweakService` → `data\tweak-rollback.json` + `tweak-backups`，只注册表值，无文件/服务删除。
- 临时暂停：不写策略、不改服务、不杀进程、不写 `defender-backups`；只让用户在官方安全中心手动操作并记录/确认。
- 彻底移除：不写 `tweak-rollback.json`；即使它也叫“移除”也不能做成 `switch_button` 或一键开关。

### 4.2 临时暂停状态机

| 状态/输入 | 真实条件 | 结果 |
|---|---|---|
| 点「开始临时暂停…」 | 任意状态 | 仅进入 UI 确认面板；不清任何系统状态 |
| 点「打开 Windows 安全中心」 | `ShellExecute windowsdefender://Threatsettings` 成功 | UI `pause_uri_opened=true`，只审计打开动作；不能当作已关闭 |
| 点「回读确认并开始计时」 | 新读取 WMI `RTP==Some(false)` | 写 `PauseState{active:true, started_at_epoch/local, reminder_minutes(仅0/15/30/60), due_epoch, fired:false}` 并审计 |
| 同上 | `RTP==Some(true)` | 返回错误，不写暂停记录 |
| 同上 | `RTP==None`（WMI 提供程序失败/缺字段/超时） | 返回错误，不写暂停记录，不把未知当关闭 |
| 现有 active + 再次读取 | `RTP==Some(true)` | `reconcile_pause` 把 active 置 false、写 `ended_at_local` 并审计；UI 不显示暂停中 |
| 现有 active + WMI `None` | 无法确认 | 保留旧文件但不显示“临时暂停中”，不伪造结束；提醒不触发 |
| 到期提醒 | active && RTP 明确 false && now>=due && !fired && 可见 Tick | `fire_due_reminder` 只置 fired 一次并审计，现有 Notice 提醒；无到期不读写盘、无新线程/定时器 |
| 退出应用/重启 | 进程不在 | 无后台线程；只留下 JSON 记录，不能强制恢复，UI/文档明确提醒用户回安全中心 |

对应函数：`wa-feature-defender/src/pause.rs`（纯函数可单测）、`DefenderService` 的 `confirm_pause/refresh_pause/fire_due_reminder/overview`、`pages/defender.rs::maybe_defender_reminder`。WMI 查询在 `wa-win/src/defender.rs::read_wmi/capture_hidden/parse_wmi_output`，8s 超时，返回 `wmi_error` 给 UI。

### 4.3 彻底移除状态机与硬门禁

```text
无会话
  └─ preflight（只读状态 + write probe data\defender-backups）
       └─ Stage1InProgress
            ├─ 任一步 Failed 且回滚/留证 → Stage1Blocked（不可删文件；可重试 Stage1 或还原）
            └─ 全部 Ok/Skipped
                 ├─ 改过服务/驱动 → AwaitingReboot（禁止直接 Stage2）
                 └─ 无服务改动（服务不存在/原本已禁用）→ Stage1Complete（可直接 Stage2）
Stage2InProgress
  ├─ 必须：当前 boot_time 与创建时差 >5 秒（Stage1Complete 例外）
  ├─ 必须：Stage1 改过的 service.* 步骤（PendingReboot 或 VerifiedAfterReboot）复核仍 Disabled 且未运行
  ├─ 必须：engine_running()==false（MsMpEng 未运行）
  ├─ 每项：copy → verify（相对路径/类型/大小/SHA-256/树摘要）→ 写 Manifest → 删除前再对源/备份校验 → remove_path → 回读不存在
  └─ Stage2Blocked 或 Completed；备份全部保留，可重试/还原
Restore: Restoring → Restored 或 RestoreIncomplete（可重试；备份不删除）
```

**硬门禁实现位置**（不要绕过）：`execute_stage1` 的 `stage1_failed/pending` 阶段赋值；`execute_stage2` 开头 `boot_changed` 检查、`pending_ids` 筛选 `PendingReboot|VerifiedAfterReboot`、`dependency.engine` 检查；`backup_and_remove_file` 的 `pending` Manifest 保存、删除前 backup 存在+verified 复核、`verify_backup_tree` 再校验；`apply_registry_group` 任一步失败逆序回滚所有同组原值；`apply_service` 失败尝试恢复原 start/delayed/start；`restore` 逐项写入 `RestoreReport`，失败不标记 Restored。

### 4.4 实际存储与备份保证

- `pause_path = data\defender-pause.json`；审计 `data\logs\defender-audit.log`。
- 会话目录 `data\defender-backups\<session>\`，保存 `Manifest.json`、`Files\`、`Registry\Keys\`、`Registry\Values\`。
- 文件/目录：`copy_tree_checked` 递归复制，遇 symlink/reparse point 返回错误而不是跟随；`verify_backup_tree` 比对相对路径、类型（目录标记 `D`/文件 `F`）、大小、SHA-256，树摘要为条目摘要的 SHA-256；文件记录 `sha256`，目录记录 `entry_count/tree_digest`。先写 `FileBackup{verified:true}` 与 Manifest，再做删除；删除前重新比对源与备份，源在备份后被更新时拒绝删除。
- 注册表值：`RegistryValueBackup{root,subkey,name,existed,original:SavedRegData,key_export,value_export}`；`key_export` 仅在父键存在时 `.reg` 导出；`value_export` 每值 UTF-16LE BOM `.reg`，原值不存在也写带注释的文件并记录 `existed:false`。
- 键树：`RegistryTreeBackup{root,subkey,existed,export_file,tree}`，`tree` 递归保存全部值/子键精确原数据；删除键树失败会尝试用原树恢复；原本不存在的目标只记录缺失并跳过。
- 服务：`ServiceBackup{name,existed,original_start,original_running,original_delayed}`；SCM `Disabled` + 回读；只对运行服务调 `stop_service`（`ControlService`），无 `TerminateProcess`/强杀；原本不存在跳过。
- 任务：`TaskBackup{path,existed,original_enabled}`；只对 `\Microsoft\Windows\Windows Defender\` 开头任务停用并回读，恢复原启用状态。
- 还原顺序：文件→键树→注册表值（逆序）→服务/驱动（逆序）→任务（逆序）；每项后 `add_restore_item` 持久化；成功/失败/待重启分别列表。成功也保留备份目录，`restored_at` 写入。

### 4.5 范围与不支持项（不要因为参考程序有就顺手加）

**纳入**：
- `defender_policy_targets()`：Defender 顶层策略、`Real-Time Protection`、`Signature Updates`、`Spynet`（具体值见 M3 验收 §5.2）。
- `smartscreen_targets()`：Windows System `EnableSmartScreen=0`、Edge `SmartScreenEnabled=0`、legacy Edge `PhishingFilter\EnabledV9=0`。
- `startup_run_targets()`：HKCU/HKLM `Run` 的 `Windows Defender`/`WindowsDefender`；**不包含 `SecurityHealth`**。
- `epp_key_tree_targets()`：5 个右键扫描 EPP handler 键树。
- 计划任务：`\Microsoft\Windows\Windows Defender\` 路径前缀动态枚举（不只按固定英文任务名）。
- 服务：`WinDefend`, `WdNisSvc`, `WdFilter`, `WdBoot`, `WdNisDrv`, `MsSecFlt`, `webthreatdefsvc`, `webthreatdefusersvc`。
- 文件：`%ProgramFiles%\Windows Defender`、`%ProgramFiles(x86)%\Windows Defender`、`%ProgramData%\Microsoft\Windows Defender\Platform`、`...\Definition Updates`、`%SystemRoot%\System32\drivers\{WdFilter,WdBoot,WdNisDrv,MsSecFlt}.sys`。

**明确不支持/不纳入**（已在 `pages/defender.rs` 与 M3 验收 §5.5 展示）：
- 删除 Windows 安全中心 App（SecHealthUI）、`SecurityHealthService`、`wscsvc`、托盘或删通知/隐藏设置页；无法可靠原样恢复。
- `Sense`（EDR）、`SgrmAgent/SgrmBroker`、UAC、VBS/HVCI 总开关、System Mitigations、驱动阻止列表、Exploit Guard/ASR/Network Protection 大范围策略、Pluton。
- 删除 SCM 服务注册键（仅禁用并备份原配置；删除涉及 SCM marked-for-delete 重启和完整依赖元数据，不用不可靠删除冒充可恢复）。
- 删除计划任务本体（仅停用并记原启用状态）。
- SmartScreen COM 注册表整树、附件/文件风险评估白名单等共享系统安全改动。
- 上游 DefenderRemover 的脚本/PowerRun/MinSudo/批处理/EXE、UCPD/mshta 强制写入、ISO Maker、策略绕过、联网下载。
- 不承诺 Windows 更新/安全智能/企业策略永远不恢复配置；不做“永久免疫”保证。真实机器上的篡改防护/ACL/WRP/系统更新拒绝会表现为具体失败步骤，不硬绕过。

### 4.6 如何安全扩展 Defender

1. **先更新 `model.rs`**：如果影响持久化数据结构，加字段用 `#[serde(default)]` 或升 `version` 并在 `latest_manifest` 做迁移；`version !=1` 当前直接拒绝。
2. **改范围只在 `backend.rs::service_names/file_targets` 与 `removal.rs` 的目标函数**，同时更新 M3 验收与 UI 的范围/不支持文案、`preflight` 警告；不要在 `wa-ui` 加另一个删除列表。
3. **新破坏性步骤必须走 `RemovalBackend`**，先备份/校验/持久化再修改，失败回滚并记录具体步骤；在 `tests/simulated.rs` 加故障注入测试（copy 失败、verify 损坏、remove 被拒绝、注册表拒绝、引擎运行、清单损坏、还原失败可重试）。测试只可用临时目录/HKCU 测试键/模拟状态，不可用真实 Defender 路径/服务。
4. **不要移除 Stage2 的三个门禁**：boot changed（除 `Stage1Complete`）、service recheck、engine running；不要将 `PendingReboot/VerifiedAfterReboot` 步骤从复核中漏掉；不要在复制/校验/Manifest 持久化前删除。
5. **不要改实时暂停为自动停服务**：用户明确要求临时暂停低副作用、只通过官方 UI；如果未来要自动暂停，那是新需求、新风险设计、不能偷偷替换 B1。
6. **真实 GUI 只读验证**：可点预检（只读 + data 探针，前提你愿意让它写 `data\defender-backups\.write-probe-*` 后删）、刷新、切换页；危险阶段/还原按钮不要在本机点，除非用户明确要求实机验收并接受风险。Debug 非提权预检会显示管理员阻止项，这是正确结果；release 才 `requireAdministrator`。

---

## 5. 验证证据索引与复现

### 5.1 最终自动门禁（文档更新前实际运行）

| 命令 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy --workspace --all-targets --offline -- -D warnings` | 通过，0 警告 |
| `cargo test --workspace --offline` | **152 passed / 0 failed**：wa-app 10、wa-core 17、wa-engine 6、wa-feature-defender lib 3、wa-feature-defender simulated 8、wa-feature-process 2、wa-feature-tweak 6、wa-feature-uninstall 23、wa-ui 23、wa-win 54（另有 0 测试的 doc/兼容 crate） |
| `cargo build --release --offline --bin winatelier` | 通过，11,379,712 字节 |
| `.work/pe_exports.py target\release\winatelier.exe` 与已部署 exe | `PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0x9D4CE0`，DATA_VALUE=0 |

> 如果下一轮加测试/文件，更新本表和 HANDOVER 状态表；不要把“通过”数量硬写死在不相关测试中。

### 5.2 真实 GUI 与夹具截图

所有截图位于 `docs/`，文件名含 `v32` 均为本轮生成：

- 常规调优系统页：`m3-screenshot-tweaks-v32-light.png`、`-dark.png`、`-en.png`
- 资源管理器/隐私/安全三分类：`m3-screenshot-tweaks-v32-{explorer,privacy,security}-{light,dark}.png` 与对应 `-bottom.png`
- 搜索：`m3-screenshot-tweaks-v32-search.png`（英文 UI + `Hide` 查询）
- 最小宽度：`m3-screenshot-tweaks-v32-light-minwidth.png`、`m3-screenshot-defender-v32-light-minwidth.png`
- Defender 真实只读：`m3-screenshot-defender-v32-light.png`、`-dark.png`、`-light-bottom.png`、`-en.png`
- Defender 合成布局夹具（非本机实际移除结果）：`m3-screenshot-defender-v32-fixture-results-summary.png`、`m3-screenshot-defender-v32-fixture-results-top.png`

截图环境：
- `target\debug\winatelier.exe` + `target\debug\data\settings.json`（仅调试用，不部署）
- `WINATELIER_DEMO_PAGE=tweaks` 或 `defender`；`WINATELIER_THEME=light|dark`；`WINATELIER_LANG=zh|en`；分类用 `WINATELIER_DEMO_TUNE_CAT=explorer|privacy|security`；查询用 `WINATELIER_DEMO_TUNE_QUERY=...`
- `.work/capture-wait.py <exe> <out> --wait=3.6 --scroll=-N --resize=W,H KEY=VALUE...` 可等异步读取和滚轮；`tools/capture-win.py` 只等约 0.9 秒，适合同步页面/首屏，不适合慢 WMI 状态。
- 真实测试机：Win11 Pro Build 26300；`sc query WinDefend` 1060、Defender 目录不存在、WMI 提供程序加载失败。因此这只证明「未知不伪装」和页面布局，不证明真实主机 Defender 交互。

### 5.3 部署核对

- 覆盖前 `Get-Process winatelier` 无进程，未强杀用户窗口。
- 复制 `target\release\winatelier.exe` 到 `dist\WinAtelier-Portable\winatelier.exe`，哈希一致。
- 部署后 `data\` 0 项；`BUILD-INFO.txt` 首字节 `EF BB BF`、CRLF；版本 `v32-rc (M3 Tweak UX + Defender Dual Paths)`。
- Git HEAD `cd2d570`；未 commit/push/zip。

---

## 6. 下一轮开工 / 收尾清单（给下一个 Agent / 模型）

### 开工前
- [ ] 读 `docs\HANDOVER.md`、本文、`docs\UI-规范与设计检查清单.md`、`docs\ROADMAP-v2.0.md`；涉及 M3 改动再读 `docs\M3-系统调优-实现与验收.md`。
- [ ] `git -C "D:\AI Work\WinAtelier" rev-parse --short HEAD` 应为 `cd2d570`；`git status --short` 应看到大量未提交改动，不要误以为干净仓库。
- [ ] `Get-Process winatelier` 检查；若用户正在体验，不覆盖 dist exe、不强杀。
- [ ] 查看 `dist\WinAtelier-Portable\data` 是否仍空；不要把调试文件写进去。
- [ ] 确认工具链/命令带 `--offline`，不要联网更新依赖。

### 修改时
- [ ] UI 改动只用标准组件；调优行 `paired_choice_control`，高危只用 `danger_button`；不写页面按钮样式；不增加条件 root/stack、空闲动画、全局 CursorMoved。
- [ ] 改 `catalog.rs` 后逐项核对中性标题、两侧标签、双语说明、`first_is_legacy_enabled`、`default_choice`、`custom_reading`、`danger`；搜索占位/“44 项”标签同步。
- [ ] 改 Defender 范围/阶段先改模拟测试；不碰真实 Defender/服务/驱动/任务/目录做自动化测试；不杀 MsMpEng/NisSrv；不绕篡改防护/WRP/ACL；不关闭 UAC/VBS/更新；不删 Security App/托盘。
- [ ] 写入新交接/验收事实；不要把合成结果截屏说成真实主机结果。
- [ ] 若改文档结构/镜像同步路径，确保 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md` 和 `WinAtelier-v32-交接附录.md` 与工作区一致。

### 收尾前
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --offline -- -D warnings`
- [ ] `cargo test --workspace --offline`（记录实际通过数）
- [ ] `cargo build --release --offline --bin winatelier`
- [ ] PE 导出校验唯一 `RTSSHooksCompatibility` 数据值 0
- [ ] 真实 GUI 截图检查（浅/深、中/英、滚动/最小宽度、M3 新状态）
- [ ] 查进程→覆盖 dist exe→清空 data 保留空目录→写 UTF-8 BOM+CRLF `BUILD-INFO.txt`→核对哈希/大小
- [ ] 更新 HANDOVER 状态表/历史/待办、M3 验收、UI 清单、镜像文档
- [ ] 未获用户明确「通过」前不 commit/push/正式 zip

---

## 7. 给下一个 Agent / 模型的接力提示词（可直接复制）

> 你接手 WinAtelier（`D:\AI Work\WinAtelier`，Git HEAD `cd2d570`，working tree 全部未提交，当前部署 `v32-rc` 等待用户验收）。先读 `docs\HANDOVER.md`、`docs\v32-rc-交接附录-修改清单与UI注意事项.md`、`docs\UI-规范与设计检查清单.md`、`docs\ROADMAP-v2.0.md`、`docs\M3-系统调优-实现与验收.md`。
>
> 上一轮已完成：44 项系统调优中性标题+成对分段选项+危险色+轻量风险/重启提示+双语人话说明+搜索；独立 `wa-feature-defender` 的只读真实状态/官方 URI 临时暂停（回读确认、可选提醒、真实重开校正）与红色高危彻底移除（预检/知情确认/清单先行校验备份/阶段 1 停用→手动重启→阶段 2 复核后删除/一键精确还原/待重启标记）；修复窄窗主窗口选择导致 Tick 不排空后台事件。不要重做需求访谈、不要退回单开关或任何旧 UI。
>
> 必须保持：用户未说「通过」前严禁 commit/push/正式 zip；覆盖 dist exe 前查进程、绝不强杀用户窗口；`data\` 部署后为空目录；`BUILD-INFO.txt` UTF-8 BOM+CRLF；只有 `wa-win` 可 unsafe；`wa-ui → wa-app → feature → wa-win/engine/core`；不重跑 `tools/make-icon.py`；保留 `RTSSHooksCompatibility=0` PE 导出；所有 Cargo 命令 `--offline`。
>
> UI：只用 `widgets.rs`/`icons.rs`/`theme.rs` 标准组件；调优行只用 `paired_choice_control`，不用单开关；高危确认只用 `danger_button`；Shrink 按钮内部必须 `center_y(Length::Fill)`；中文多行说明 `WordOrGlyph`；非二元/第三状态不硬选一侧、显示具体值，读取拒绝如实报错；浮层树稳定，收敛停帧，无全局 CursorMoved/空闲动画/新轮询线程；改动后真实 GUI 浅/深/中英/滚到底/980 宽度验证。
>
> Defender：临时暂停绝不自动停服务/杀进程/改驱动/绕篡改防护，只开官方 URI、回读 WMI 明确关闭才记录，未知绝不记录；彻底移除是独立红色高风险区，不是普通开关；先备份校验+持久化 Manifest 再删除，失败不删；阶段 2 必须已重启、服务仍禁用、MsMpEng 未运行；不删 Security App/SecurityHealthService/wscsvc/Sgrm/Sense/托盘，不关 UAC/VBS/系统更新，不调用上游脚本/PowerRun/MinSudo/EXE；真实主机只读 GUI，自动化破坏性只用临时目录/HKCU 测试树/模拟后端；本测试机无 WinDefend/WMI，真实暂停/移除/还原端到端仍待用户在带 Defender 的实机验收。
>
> 改完同步更新 HANDOVER、M3 验收、UI 清单、本附录及 ProcessLasso 镜像，并记录真实测试数/哈希/截图证据。
