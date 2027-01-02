# WinAtelier 完整交接文档（V 0.2.0 · 无频控 Atom 更新源 + 夸克/百度网盘镜像 + 彻底零残留卸载 + 严格便携 data 目录 + Win10/11 跨版本调优门控与真机回读修复 + 中英双语 README）

> **接力第一句话**：动手前请通读仓库根目录 [AGENTS.md](../AGENTS.md)、本文、[UI-规范与设计检查清单.md](UI-规范与设计检查清单.md)、[ROADMAP-v2.0.md](ROADMAP-v2.0.md)，以及历史附录 [v46-rc 工作台去 M 标识/卸载详情/系统清理重排](v46-rc-交接附录-工作台改名与卸载详情及系统清理重排.md)、[v45-rc 规则中心高级规则分组/说明/预览](v45-rc-交接附录-高级规则分组帮助说明与预览.md)、[v44-rc 回退 v43 分组恢复 v42 排版](v44-rc-交接附录-回退v43分组恢复v42排版.md)、[v42-rc 高级调优分段标签修复](v42-rc-交接附录-高级调优分段标签截断修复.md)、[v41-rc 右侧详情溢出与文案精简](v41-rc-交接附录-右侧详情溢出与文案精简.md)、[v40-rc 能效模式探测修正](v40-rc-交接附录-能效模式探测修正.md)、[v39-rc 能效模式与后台进程修复](v39-rc-交接附录-能效模式与后台进程修复.md)、[v35-rc 修复清单与验收](v35-rc-交接附录-修复清单与验收.md) 与 [M3-系统调优-实现与验收.md](M3-系统调优-实现与验收.md)。

- **文档更新时间**：2027-01-02 22:58（Asia/Shanghai）
- **项目根目录**：`D:\AI Work\WinAtelier`
- **仓库级永久规范**：`D:\AI Work\WinAtelier\AGENTS.md`（已建立，供后续所有 Agent/模型自动加载遵守）
- **镜像交接文档**：`D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`（与本文件逐字节同步）
- **GitHub 仓库**：<https://github.com/XiaoQAQ10086/winatelier>
- **官方网站（免费 Cloudflare Pages + 自动追新版本号）**：<https://winatelier.pages.dev>（源码 `website/`，自动同步脚本 `tools/website/sync_version.py` + `tools/website/deploy_pages.py`，工作流 `.github/workflows/deploy-website.yml`；下载渠道仅保留夸克网盘与百度网盘 + GitHub 开源地址，发版即触发 + 每 30 分钟巡检 `releases.atom` 自动更新版本号/包大小/SHA-256 并免人工重新部署，零 `api.github.com` 限流）
- **当前版本与状态**：
  - **`V 0.2.0`（无频控 Atom 更新检查 + 夸克/百度网盘按钮 + 彻底零残留卸载 + 严格便携目录 + Win10/11 跨版本调优门控与真机回读修复 + 中英双语 README + 开机自启 `.lnk` 带软件图标）已构建、验证、部署至 `dist\WinAtelier-Portable\winatelier.exe`，并已打包本地唯一 `dist\WinAtelier-V0.2.0-x64.zip`**（`24,102,400` 字节、SHA-256 `00EE435A8D79F5C1406CEE736C6900F528D3E3F889565DC7B8DE54B41B754312`，与 `target\release\winatelier.exe` 逐字节一致，`RTSSHooksCompatibility=True`，`requireAdministrator=True`，`CommonControlsV6=True`，`SegmentHeap=True`，PE 导入表 `VCRUNTIME140=False`，`BUILD-INFO.txt` UTF-8 BOM + CRLF 已更新）。
  - **工具链**：Rustup `1.29.4`、Rust Nightly **`rustc 1.103.0-nightly (6f5af70d5 2026-12-25)`** / `cargo 1.103.0-nightly (09f5d233d 2026-12-22)` / `clippy 0.1.103` / `rustfmt 1.13.0-nightly`。
  - **侧边栏结构**：4 组完美对称 `3 / 3 / 3 / 3`——`性能调度`（进程管理 / 内存整理 / 规则中心）、`清理与管理`（卸载与清理 / 系统管理 / WebView2在线下载与精简）、`系统调优`（系统调优 / 电源计划 / 备份与还原）、`系统与设置`（硬件概览 / 日志 / 设置）。

---

## 0. 最新进展：V 0.2.0 开机自启改用 `.lnk` 快捷方式带软件真实图标 + 无频控更新源 + 网盘下载渠道 + 零残留卸载 + Win10/Win11 跨版本调优门控 + 中英双语 README（2027-01-02 22:33）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **24,102,400 字节**，SHA-256 `00EE435A8D79F5C1406CEE736C6900F528D3E3F889565DC7B8DE54B41B754312`（`EXE_MATCH=True`）；`dist\WinAtelier-V0.2.0-x64.zip` = **9,886,240 字节**，SHA-256 `82EB4EF74A5FE728F3F66885305634986489895FED422634036DE4CE5B43EC6F`（`dist\` 唯一 ZIP）；5 项 PE 校验全绿（`HAS_CC6=True`、`HAS_ADMIN=True`、`HAS_SEGHEAP=True`、`HAS_RTSS=True`、PE 导入表 `HAS_VCRUNTIME=False`）。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **200/200 全通过（0 失败，含 `arch_guard` 5/5、`.lnk` 自启图标往返单测与真机只读回读自检）**、`cargo build --release --offline --bin winatelier` PASS。
- **0 开机自启切换为带内嵌图标的 `.lnk` 快捷方式（`wa-app/src/startup.rs` + `pages/settings.rs`）**：
  - 将开机自启由 `WinAtelier.vbs`（Windows 任务管理器仅显示通用脚本图标）改为调用 `wa_win::shell::create_shortcut` 在 `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\WinAtelier.lnk` 创建原生快捷方式（指向 `winatelier.exe --minimized` 并显式绑定 `IconLocation = winatelier.exe,0`），开启时自动清理旧版 `WinAtelier.vbs` 及 `StartupApproved\StartupFolder` 残留，使任务管理器与系统管理均正常显示 WinAtelier 软件图标。
- **1 彻底移除 GitHub REST API 改用公开 Atom Feed + 新增夸克/百度网盘按钮 + 完整 GFM 更新弹窗（`wa-win/src/http.rs` + `wa-app/src/update.rs` + `pages/settings.rs` + `pages/update_modal.rs` + `main.rs`）**：
  - 将更新源从 `api.github.com` 切换为 `https://github.com/XiaoQAQ10086/winatelier/releases.atom`（走 GitHub Web CDN，**零 60 次/小时 API 限流**，同时覆盖正式版与预览版）；内建零依赖 Atom XML 解析器与 `github_html_to_markdown` 还原器，忠实保留标题、粗/斜体、删除线、行内/围栏代码、引用告警（`[!WARNING]`/`[!NOTE]` 等）、嵌套列表、任务复选框与 GFM 表格；
  - `update_modal.rs` 补齐 GFM 表格、`*斜体*`、`~~删除线~~`、任务复选框渲染，并在弹窗底部与「设置 → 数据与关于」卡片及 `Ctrl+K` 快捷搜索中统一接入**夸克网盘**（`https://pan.quark.cn/s/b8e174b5bed7`）、**百度网盘**（`https://pan.baidu.com/s/1e9lt21o_cMXPqo5LqUy1vg?pwd=1234`，提取码 `1234`）与 GitHub 发布页入口。
- **2 卸载 WinAtelier 彻底零残留 + 数据目录严格锁定程序目录（`wa-app/src/lib.rs` + `wa-feature-tweak/src/webview2_lite.rs` + `pages/settings.rs`）**：
  - 删除历史死代码 `install_to_user_profile()`；将 `webview2_lite.rs` 下载暂存目录从 `%TEMP%` 迁入 `<exe_dir>\data\cache\wv2-stage-*`，新增单测锁定 `default_data_dir()` 永不落入 `APPDATA`/`LOCALAPPDATA`；
  - 重写 `uninstall_prepare()`：清理用户与公共启动目录 `.vbs`/`.lnk`、开始菜单与桌面快捷方式、历史用户/临时目录、注册表 `Run` / `StartupApproved\StartupFolder` / `StartupApproved\Run` / `Software\WinAtelier` 及历史计划任务，并通过隐藏 PowerShell（`CREATE_NO_WINDOW` + 环境变量传参免疫中文/空格路径）精确 `Wait-Process -Id` 后循环重试删除程序与 `data\` 目录；卸载确认前自动关闭 `close_to_tray` 避免拦截退出。
- **3 移除「备份与还原」刷新按钮 & 移除「系统调优」一键还原按钮（`pages/backup.rs` + `pages/tweaks.rs`）**：
  - 「备份与还原」顶栏移除 `bk-refresh`，仅保留「打开备份目录」；「系统调优」顶栏移除 `tw-undo` 与 `pending_rollback` 字段，保留「备份与还原」页按记录精准恢复。
- **4 系统调优真机回读实查修复 + `wa-compat` 跨版本 Win10/Win11 自动门控 + 完整日志诊断链路（`wa-compat/src/lib.rs` + `wa-feature-tweak/{catalog.rs,ext_rules.rs,sys_actions.rs,lib.rs}` + `wa-app/src/logging.rs` + `pages/tweaks.rs`）**：
  - 修复多项真机状态误判：① `DenyRdp` 默认态由 `First(允许)` 更正为 `Second(拒绝)`；② `DisableDeliveryOptimization` 真机自定义态（如本机 `DODownloadMode=99` 简单模式）改为直读策略键 `HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization\DODownloadMode`，彻底消除原先读取 `HKU\S-1-5-20` 触发 `ERROR_ACCESS_DENIED (5)` 的隐蔽 Bug；③ 修复 `ext_rules::detect_rule_active_option` 多值部分缺失误判自定义与 `dism_162_bfe_netevents` 盲返 `true`；④ 修复 `bcdedit` 输出行未 `trim_start()`；⑤ `tweaks.rs` 不再丢弃 `detail_zh`/`error`，真实展示第三态（如 `MemoryIntegrity Enabled=1`、`SmartAppControl` 评估模式）与缺失组件（如无 `UCPD` 时置灰禁用）；
  - 升级 `wa-compat` 实现纯 Rust 跨版本 Build 能力判定，核心调优/扩展调优/系统开关全面接入 Win10/Win11/22H2/23H2 门控，不适用项自动置灰标注原因、绝不瞎猜且后端拦截误写；
  - 系统调优全部操作接入 `ctx.log_event("系统调优", ...)`，环境头补充 `EditionID`，`export_logs()` 自动附带 `tweak-audit.log` 与 `tweak-actions.log` 最近 200 行，用户反馈日志可直接定位跨版本与权限问题。
- **5 中英双语 GitHub README 重写并配宣传视频板块（`README.md` + `README_EN.md`）**：
  - 重写 `README.md` 并新建 `README_EN.md`（去除所有 Mac/Apple 风格宣传语），集成版本与平台徽章、夸克/百度网盘与 GitHub 下载表、核心功能矩阵及 60s 1080p 宣传视频嵌入区（指引拖入 `promo-video/out/WinAtelier-Promo-GitHub.mp4`）。

---

## 0.0 历史进展：V 0.2.0 全站 UI 精修——4 级 Apple 视觉层级 + 12 页细节对齐审计 + 全量即时物理按压反馈 + 速度保持弹簧物理引擎（2027-01-02 13:45）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **24,012,288 字节**，SHA-256 `5833D37373ED52C4E4D30A825CED0711647C885DB3C1A291A2A1F38722ED34A0`（`EXE_MATCH=True`）；`dist\WinAtelier-V0.2.0-x64.zip` = **9,853,565 字节**，SHA-256 `0C3C9E18D867AB1F3C5EBB1864C0F008D50B4B4B9991E95D3D85EA31C9B4AFB5`（`dist\` 唯一 ZIP）；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "V 0.2.0"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **196/196 全通过（0 失败，1 ignored，含 `arch_guard` 5/5）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 视觉层级升级（`theme.rs` + `widgets.rs` + `main.rs` + 全站弹窗/开关）**：
  - 建立 4 级材质与投影令牌：`bg` 窗口画布 → `sidebar_surface` 侧边栏结构层（与主内容卡片拉开柔和明度差） → `card()` 双层柔和接触/环境投影（`card_shadows`） → `inset_card()` 内嵌分组层 → `floating_surface` + `popover_shadows` / `modal_shadows` + `modal_scrim` 统一浮层与弹窗层级（覆盖更新弹窗、卸载向导、电源导入/导出弹窗、浮动下拉菜单、右键菜单与悬浮提示框）；
  - 新增统一高对比度开关关闭轨道色 `switch_track_off(p)`，彻底修复深色主题下「内存整理」与「系统管理」页内嵌卡片中关闭态开关与底色融合的问题；设置页二次确认卸载按钮升级为红色 `danger_button`；日志页斑马纹调柔。
- **2 全 12 页细节对齐与防贴边审计（`main.rs` + 全部 12 页）**：
  - 修复全部 9 处残余的外层 `.overflow_y_scrollbar().pr(...)` 与裸 `.size_full()` 违规（快捷搜索、进程管理、详情面板、内存整理、规则中心、硬件概览、WebView2、设置、卸载向导、系统清理类别网格），统一将 `pr(px(16.))` 内移至滚动子内容并遵守 `flex_1().min_h_0().min_w_0().w_full().overflow_hidden()`；
  - 统一进程页搜索框圆角（`9px`）与边框高度对齐工具栏按钮；统一进程详情页 4 张卡片内边距（`p(12.)`）；卸载向导遮罩补齐 `.occlude().on_scroll(...)` 滚轮锁定；修复内存整理页「托盘右键整理内存 → 清理内存」陈旧文案与仪表条高度统一（`5px`）。
- **3 全站即时物理按压反馈（`widgets.rs` + `icons.rs` + `main.rs` + 全 12 页）**：
  - 所有共享按钮（`action_button` / `danger_button` / `small_button` / `toolbar_button` / `trash_*_button` / `help_badge`）新增 `.relative()` + 指针按下瞬间（0ms 延迟）`1px` 键帽下沉 + 投影塌陷（`.shadow(Vec::new()).top(px(1.))`）+ 深色按压底色，且零布局重排；
  - 补全全站每一处可点击行、标题栏按钮、侧边栏分组头与导航项、表头排序列、CPU 核心格、规则分类卡、垃圾/注册表类别卡、系统管理页签与列表行、硬件概览行、电源子组/下拉触发框与选项、备份详情切换胶囊、弹窗关闭按钮的 `.hover(...)` 与 `.active(...)` 即时反馈，消除所有无反馈点击点。
- **4 跟手的弹簧物理动效引擎（`icons.rs` + `main.rs` + `pages/power.rs` + `pages/update_modal.rs` + `m2/programs.rs`）**：
  - 基于 GPUI 0.3 原生速度保持解析弹簧（自动响应系统减弱动态效果、落定后 0% 空闲 CPU）建立 5 档统一弹簧参数家族：`spring_tactile`（`k=620, c=40`）、`spring_popover`（`k=560, c=46`）、`spring_spotlight`（`k=720, c=54`）、`spring_sheet`（`k=420, c=41`）、`spring_meter`（`k=240, c=31`）；
  - `switch_toggle` 升级为单弹簧相位锁定（`AnimationPhase`）：轨道底色平滑插值 + 滑块飞行中段微弹性拉伸（仿 iOS `UISwitch`）+ 可随时打断反向；
  - `sliding_tabs` 升级为 X 坐标 + 宽度双弹簧同步形变（不同字数标签切换不再宽度跳变）；
  - 主内容区切换升级为**方向性弹簧过渡**（沿侧边栏向下/向上导航对应方向轻滑，改用 `.relative().top(...)` 替代旧 `.pt(...)`，彻底消除过渡期间虚拟列表逐帧高度重排）；
  - 状态提示条、右键菜单、Spotlight、电源浮动下拉菜单（按触发框上下展开方向锚定）、电源导入/导出弹窗、更新弹窗与卸载向导全面接入弹簧入场；高频表格行与工具提示保持克制无多余弹跳。

- **5 UI 开发规范固化至仓库永久约束与开发文档（`AGENTS.md` + `docs/UI-规范与设计检查清单.md`）**：
  - 将上述 4 级材质与投影层级令牌、GPUI 0.3 / Taffy 对齐与防 0px 塌缩规则、全站 `.cursor_pointer()` 即时物理按压反馈规范、5 档弹簧物理令牌 + 3 大 `with_spring` 语法坑点及动效克制边界永久写入仓库根目录 `AGENTS.md` 第 2–3 节与全面重写后的 GPUI 0.3 权威手册 `docs/UI-规范与设计检查清单.md`（淘汰过时 `iced` / `Canvas` 旧条款），确保后续任何接力 Agent 与 AI 模型按同一高标准交付。

---

## 0.0 历史进展：V 0.2.0 语义化版本号 + 上游 GitHub 自动检查更新与 Markdown 渲染弹窗 + 电源计划下拉精准锚定选项框下方与防换行操作列 + 调优手动改回原值自动清理备份记录 + 移除进程/电源撤销 + 仅留最新 ZIP（2026-12-29 23:51）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,942,144 字节**，SHA-256 `460DB6B71CABA9243496916E3E646800F35BCE9E564FE594759C7CF7AF02C0A5`（`EXE_MATCH=True`）；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "V 0.2.0"`、workspace `version = "0.2.0"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **196/196 全通过（0 失败，1 ignored，含 `arch_guard` 5/5、semver/GitHub 解析单测与手动改回原值自动清除备份单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 启动自动检查上游更新 + GitHub Markdown 渲染更新弹窗 + 关于页检查更新（`wa-win/src/http.rs` + `wa-app/src/update.rs` + `wa-ui/src/pages/update_modal.rs` + `pages/settings.rs` + `main.rs`）**：
  - 移除「设置 → 关于」中的「无联网 · 无自动更新」描述；
  - 新增纯 Win32 `winhttp.dll` 轻量 HTTPS 客户端（零额外依赖、零子进程、自动适配系统/代理，6.5 秒超时），每次启动在后台静默检查一次 GitHub Releases 上游版本（无更新或离线时保持静默不打扰）；
  - 检测到更高版本时自动弹出居中更新提示窗，内建原生 GPUI GitHub Markdown 渲染器（支持 `#`/`##`/`###` 标题、`>` 引用与提示框、代码块、分隔线、无序/有序嵌套列表以及基于 `StyledText` 自动换行的 `**粗体**`、`` `行内代码` ``、`[链接](url)`），仅提醒更新并提供「前往 GitHub 更新」跳转（暂不接入在线下载）；
  - 「设置 → 数据与关于」卡片新增「检查更新」按钮与状态展示，`Ctrl+K` 快捷搜索同步登记「检查软件更新」。
- **2 版本号全面切换为语义化 `V 0.2.0`（`Cargo.toml` + `wa-app/src/logging.rs` + `wa-app/src/update.rs`）**：
  - `APP_VERSION` 更新为 `"V 0.2.0"`，严格按 `MAJOR.MINOR.PATCH` 解析比较（自动忽略旧版单数字 tag 如 `v70-rc-preview`，避免误报更新）。
- **3 电源计划浮动单行下拉选择器修复 + 启用/锁定操作按钮防换行（`pages/power.rs` + `main.rs`）**：
  - 修复绝对定位下拉菜单直接挂 `.overflow_y_scrollbar()` 且缺少显式高度导致高度塌缩为 0px 不显示的问题：选项总高 ≤ 310px 时直接自然撑开不套滚动容器，超过 310px 时显式设置 `.h(px(310.))` + 内层滚动；按最长选项宽度自动撑开 `210–480px` 并智能贴边避让，每项强制 `.whitespace_nowrap().truncate()` 单行显示永不换行；
  - 操作列宽度增至 `138px` 并移除 `.flex_wrap()`，确保「启用 / 锁定 / 删」按钮始终保持单行水平排布不再分行。
- **4 调优手动改回原值自动移除对应备份记录（`wa-feature-tweak/src/lib.rs` + `ext_rules.rs` + `backup.rs`）**：
  - 全面覆盖核心调优、高级扩展调优与系统开关 3 条备份链路：用户将某项修改后若再次手动改回修改前的原始状态，系统自动移除该项对应的待还原备份记录与临时备份目录，不再留下「可还原」幽灵条目；多选项调优连续修改为不同非原值（如 `A → B → C`）时自动合并为一条记录并保留最早原始基线（`A → C`）。
- **5 移除进程管理与电源计划的撤销改动按钮和功能 + `dist\` 仅保留最新 ZIP（`pages/processes.rs` + `pages/power.rs` + `pages/detail.rs` + `pages/settings.rs` + `main.rs` + `AGENTS.md`）**：
  - 移除进程管理工具栏「撤销」按钮、撤销历史弹窗及状态栏/设置页的进程回滚计数；移除电源计划页「撤销上次应用」按钮及快捷搜索对应文案（系统调优与清理备份的「备份与还原」功能完整保留）；
  - 将「每次打包新 ZIP 必须先清理 `dist\*.zip` 旧版本」写入 `AGENTS.md` 第 4 节永久规范。

---

## 0.0 历史进展：v71-rc 系统管理全 8 页操作保滚动 + 规则中心自由选核心/回显/移除 + 浏览器默认不勾选 + 垃圾清理 ACL 预检去 31 项 rescache 假阳性 + 卸载向导高级扫描（2026-12-29 00:08）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,897,088 字节**，SHA-256 `76E8F0E653CB6D8174DCEF871AE564C3159DCA7A350000826FB05D7702EC6EE2`（`EXE_MATCH=True`）；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v71-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **192/192 全通过（0 失败，1 ignored，含 `arch_guard` 5/5）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 系统管理全 8 页启停/删除操作保持原滚动位置不回顶（`m2/mod.rs` + `m2/managers.rs`）**：
  - **根因**：此前 `m2_load_sys_view` 后台刷新期间 `if self.m2.sys_loading` 会把整个列表替换为单行「正在读取系统数据…」，导致容器高度瞬间塌缩并将滚动位置归零，且列表未挂载持久化 `ScrollHandle`；
  - **修复**：新增 `M2State::sys_scroll: ScrollHandle` 并配合常显可拖拽 `Scrollbar::vertical(&self.m2.sys_scroll)`；仅在页签首次未加载时显示加载提示，后续刷新保持原列表与滚动位置不动（仅切换页签时重置到顶部），全 8 页通用生效。
- **2 规则中心支持逐核自由勾选 CPU 亲和性（`pages/rules.rs` + `pages/rules_actions.rs` + `main.rs`）**：
  - 将 `proc_rule_aff_idx` 升级为 `proc_rule_aff_mask: Option<u64>`；在 6 档预设栏（`不修改 / 全部核心 / 仅大核心 / 仅小核心 / 关超线程 / 自定义核心`）下方新增与进程详情页一致的交互式核心网格（显示 `物理 / 超线程` 或 `大·物 / 大·超 / 小核` 标签与实时掩码徽章），点击任意核心即可自由增减；拆出 `pages/rules_actions.rs` 保持 `rules.rs` 低于 2500 行架构红线。
- **3 规则中心已保存进程自动回显配置并支持一键移除（`pages/rules.rs` + `pages/rules_actions.rs`）**：
  - 点击左侧「已配置规则的进程」自动回填其已保存的优先级、精确亲和性掩码、I/O、内存、GPU、能效模式与线程提升；
  - 当所选进程已有规则时，右上角主按钮自动切换为「更新进程规则」并在旁展示红色「移除规则」按钮（同时在左侧已配置进程每行右侧增加快捷 `×` 删除按钮），可一键移除该进程全部默认与高级规则。
- **4 浏览器清理默认全部不勾选（`wa-feature-uninstall/src/cleaners.rs`）**：
  - `JunkCategory::default_checked` 调整为默认仅勾选安全 Windows 垃圾项，全部 15 项浏览器缓存与 IE / 旧版 Edge 默认取消勾选（且浏览器清理目录本身仅包含 `Cache / GPUCache / Code Cache` 等纯缓存，绝不触碰 `Cookies / Login Data / History`）。
- **5 垃圾清理「跳过/失败 31 项」根治 + 卸载向导高级扫描选项（`wa-win/src/fs.rs` + `wa-feature-uninstall/src/cleaners.rs` + `m2/programs.rs`）**：
  - 实机核查 `Report_20261228_235824.txt` 确认 31 项失败 100% 均为 `TrustedInstaller` 锁定的 `C:\Windows\rescache\_merged\*\*.pri`（错误码 5 `ERROR_ACCESS_DENIED`）；
  - 在 `wa-win/src/fs.rs` 新增非破坏性 `is_file_acl_locked`（仅过滤 `ERROR_ACCESS_DENIED (5)` 硬锁文件，保留 `ERROR_SHARING_VIOLATION (32)` 可重启删除文件），并在 `SystemCache` 中移除 `rescache`、`scan_junk` 扫描阶段过滤硬锁文件，彻底消除必败假阳性；
  - 卸载向导确认页新增默认勾选的「卸载后执行高级深度残留扫描」选项（继续保持先运行软件自带卸载程序、完成后再执行残留扫描并展示供用户核对清理的两阶段流程）。

---

## 0.0 历史进展：v70-rc 电源计划选择器防换行与共享导入导出重构 + 去句号 + 托盘改名「清理内存」+ 系统调优全异步防阻塞 + 首个 GitHub Preview 预览包（2026-12-27 11:35）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,845,888 字节**，SHA-256 `2DD9A697B67DC47C46FC5E156502971EDCD1CEDEAA55E2D20C714B965EB4EC28`（`EXE_MATCH=True`）；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v70-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **192/192 全通过（0 失败，1 ignored，含 `arch_guard` 5/5 与新增电源去句号/重名去重单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 电源计划选择器防换行重构（`pages/power.rs`）**：
  - AC/DC 枚举触发按钮强制 `.whitespace_nowrap().truncate()` 与 `.flex_shrink_0()` 箭头，消除窄列内双行裁切；
  - 展开后的下拉选项改为在对应电源计划行下方以**全宽面板**展示（附 `{计划名} · AC/DC` 标题与收起按钮），每项选项强制单行 `.whitespace_nowrap().truncate()` 展示，长中文选项完整一行显示不再换行；同步优化右侧滚动区 `pr(px(16.))` 内边距。
- **2 电源计划导出/导入全面升级与修复同机误报「跳过 8 项」（`wa-feature-powersettings/src/service.rs` + `pages/power.rs` + `main.rs`）**：
  - **修复同机导出再导入误报「跳过 8 项本机不支持的硬件参数」**：原导出会把 `SettingKind::Unsupported` 只读项及 Windows 哨兵值写入文件，导入时又先于相等性判断直接计入 `skipped`；现导出阶段自动过滤只读/无效哨兵项，导入阶段优先跳过已相等项（`cur == Some(val)`），本机导出再导入实现 **0 误跳过**；
  - **导出支持自定义配置名称**：点击「导出配置」弹出模态框预设当前活动计划名并允许自由命名，再于后台线程弹出保存对话框（遵守 `AGENTS.md` 线程红线）；
  - **导入先预览确认 + 永不覆盖原有系统默认计划**：新增 `PowerService::preview_portable_config`，导入前弹出确认弹窗展示配置名称、原始基础计划、参数条数与导出时间，经用户点击「确认应用该电源计划」后**自动克隆新建独立电源计划并激活**（自动重名去重如 `平衡 (导入)`），绝不覆盖或破坏系统原有的平衡 / 高性能 / 节能计划。
- **3 电源计划全面去除尾部句号（`wa-feature-powersettings/src/service.rs` + `model.rs`）**：
  - 新增 `clean_power_text` 清洗 Windows API 返回的电源计划名、子组名、设置名、说明与枚举选项名尾部 `。`，并在 `PossibleValue::display_label()` 双重兜底。
- **4 托盘右键改名「清理内存」并统一走内存整理页面勾选策略（`wa-win/src/tray.rs` + `pages/memory.rs` + `main.rs`）**：
  - 托盘右键菜单由「整理内存」更名为「清理内存」，点击后按「内存整理」页面勾选的清理区域执行相同内核清理流程；同步清理快捷搜索中已下线的「游戏快清」残留项。
- **5 系统调优与核心路径审计加固（`pages/tweaks.rs` + `wa-feature-tweak/src/lib.rs`）**：
  - 将核心调优 `apply_core_tweak` 与扩展调优 `apply_ext_tweak` 迁入 `cx.background_executor()` 后台线程并由 `tweaks.busy` 互斥，杜绝执行 `reg.exe` / `netsh` / 外壳刷新时短暂卡顿 UI 或并发写日志；移除 `wa-feature-tweak/src/lib.rs` 中失败回滚分支的 `.unwrap()` 改为安全 `if let Some`。

---

## 0.0 历史进展：v69-rc 处理器 PDH 实时动态频率与移除失真电压 + 内存页/服务页精简 + 浏览器扩展图标完整加载与居中缩放 + 浅色主题系统图标对比度自适应（2026-12-27 11:20）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,729,664 字节**，SHA-256 `01F920C5A1E490EBCF31E92F50E68A42073B31907B0AB360166A7E93CF74F3F9`（`EXE_MATCH=True`）；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v69-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **191/191 全通过（0 失败，1 ignored，含 `arch_guard` 5/5、PDH 实时频率单测、扩展图标路径清洗单测、单色图标主题自适应单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 处理器实时频率动态刷新 + 移除失真静态电压（`wa-win/src/hardware_native.rs` + `pages/hardware.rs`）**：
  - **根因**：现代 Intel HWP / AMD CPPC 下 `CallNtPowerInformation(ProcessorInformation)` 仅返回静止的 ACPI 标称主频；SMBIOS Type 4 / WMI `CurrentVoltage` 为开机 POST 静态固件字节（常误报且不随负载变化）。
  - **修复**：在 `hardware_native.rs` 新增持久化 `PdhCpuSampler`（动态加载系统自带 `pdh.dll`，调用 `PdhAddEnglishCounterW("\\Processor Information(*)\\% Processor Performance")` + `PDH_FMT_DOUBLE | PDH_FMT_NOCAP100`），与每核标称基频相乘得出与任务管理器一致的真实 APERF/MPERF 动态睿频（每 1.2s 后台刷新，首次初始化预采样 80ms 即可立即出数）；处理器详情页移除失真的「参考电压」卡片并替换为实时联动的「实时峰值频率」。
- **2 移除内存整理右上角「游戏清备用」按钮（`pages/memory.rs`）**：
  - 删除标题区右侧的「游戏清备用」按钮，保留「立即清理内存」主按钮与预设栏（`游戏防卡顿` / `日常均衡` / `深度释放` / `自定义`）。
- **3 移除系统服务行内「启动/停止」按钮（`m2/managers.rs`）**：
  - 删除 `SysView::Services` 行内独立的「启动/停止」按钮，与其余系统管理页签保持统一的 `[打开文件位置]` `[打开注册表条目]` `[胶囊开关]` `[卸载]` 4 列对齐（右键菜单仍保留启动/停止服务入口）。
- **4 浏览器扩展图标完整加载与防裁切缩放（`wa-feature-uninstall/src/managers.rs` + `wa-ui/src/icons.rs` + `wa-ui/src/m2/mod.rs` + `wa-ui/src/m2/managers.rs` + `wa-ui/Cargo.toml`）**：
  - 修复 `manifest.json` 中前导 `/` 或 `./` 图标路径（如 `"/img/icon128.png"`）导致 `Path::join` 丢失扩展根目录而加载失败的问题；补齐任意尺寸 `icons` 键、`action.default_icon` / `browser_action.default_icon`（支持字符串或映射）及常见文件名兜底，并按数字版本号排序目录与剥离 UTF-8 BOM；
  - `wa-ui` 启用 `image` 的 `png` / `jpeg` / `webp` 解码器，通过 `image::load_from_memory` 自动识别真实图片格式；
  - 新增 `rgba_to_themed_icon_image` 使用 `Lanczos3` 将高分辨率/非正方形图标等比缩放到 48×48 透明正方形画布居中，并移除 `software_icon_tile` 内层 `img` 上的 `.rounded(px(5.))` 裁切、显式挂载 `.object_fit(ObjectFit::Contain)`，彻底解决图标边角被截断与缩略模糊。
- **5 浅色主题系统程序图标对比度自适应（`wa-ui/src/icons.rs` + `wa-ui/src/m2/mod.rs` + `wa-ui/src/process_model.rs` + `wa-ui/src/m2/managers.rs` + `wa-win/src/appx.rs`）**：
  - 新增 `adapt_icon_rgba_for_theme`：自动检测纯白单色系统图标（可见像素 ≥78% 高亮度低饱和度）并在浅色主题下平滑重绘为深岩灰（`#1E293B`，保留完整抗锯齿透明度），深色主题下反向提亮纯黑单色图标，彩色软件图标保持原色不动；
  - `EXE_ICON_CACHE`、`APP_ICONS`、`PNG_ICONS` 全部以主题明暗纳入缓存键，切换明暗主题即时生效，同时覆盖进程管理、程序卸载与系统管理全部 8 个页签；浅色主题下 `software_icon_tile` 补充柔和细边框提升图标轮廓清晰度；`appx.rs::resolve_scaled_asset` 补充 `lightunplated` 资源兜底。

---

## 0.0 历史进展：v68-rc 系统管理全 8 页「卸载」与服务/驱动分离 + 全站淡蓝悬停 + 关闭按钮边距 + 选项 C（遮挡休眠/后台采样/图标上限 + CPUID/NVML/PCIe/SMBIOS/NVMe 硬件深度探测）（2026-12-27 11:00）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,136,768 字节**，SHA-256 `CA9B94CFEA27C8C3C78A6280274EA4C75F71A08A92340020C5E95A2D3E73C131`（`EXE_MATCH=True`）；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v68-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **189/189 全通过（0 失败，1 ignored，含 `arch_guard` 5/5 与新增 `native_cpuid_and_smbios_smoke` 实机探测单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 系统管理全部 8 页垃圾桶按钮统一补齐「卸载」文字（`m2/managers.rs`）**：
  - 将启动项、程序组件、系统服务、计划程序任务管理、右键菜单、系统更新、浏览器扩展 7 个页签原本的纯图标按钮全部升级为 `trash_label_button(..., "卸载", ..., 74.0, ...)`，与商店应用完全对齐统一。
- **2 系统服务区分「系统服务」与「驱动程序」+ 全站列表淡蓝底悬停高亮（`m2/mod.rs` + `m2/managers.rs` + `pages/processes.rs` + `m2/programs.rs` + `m2/cleaners.rs` + `pages/power.rs`）**：
  - `ServiceRow` 新增 `is_driver` 与 `service_type_label`（`内核驱动` / `文件系统驱动` / `独立进程服务` / `共享进程服务`）；
  - `系统服务` 页顶部新增 **`全部 (N)` / `系统服务 (S)` / `驱动程序 (D)`** 三段切换条并在每行展示类型徽章；
  - 全站进程列表、系统管理全部 8 页、程序卸载列表、清理结果列表与电源计划行悬停统一呈现柔和蓝色底反馈（`with_alpha(p.accent, dark ? 0.14 : 0.08)`）。
- **3 标题栏关闭按钮边距优化（`main.rs`）**：
  - 标题栏右侧留白由 `14px` 增至 `22px`（与下方内容卡片右缘垂直对齐），增高至 `46px`、按钮间距 `6px`、圆角 `8px`，消除关闭按钮贴边感。
- **4 性能与资源占用深度优化（选项 A：`wa-win/src/lib.rs` + `wa-feature-process/src/lib.rs` + `wa-app/src/lib.rs` + `process_model.rs` + `m2/mod.rs` + `main.rs`）**：
  - **窗口遮挡与虚拟桌面自动休眠**：新增 `wa_win::main_window_occluded()`（检测 `DWMWA_CLOAKED` 虚拟桌面 + Z 序 `GetWindow(GW_HWNDPREV)` 上层不透明全屏/最大化窗口覆盖），未最小化但完全不可见时立即停止 1.2s UI 轮询与重绘，持续遮挡 15 秒后执行一次 `EmptyWorkingSet`；
  - **进程采样彻底移出 UI 线程 + PID 路径缓存**：`snapshot_processes()` 内置 `(pid, created_filetime) -> exe_path` 缓存（仅对新进程查一次路径）；`main.rs` 将 1.2s 进程/内存/磁盘/可见窗口采集全部移入 `cx.background_executor()` 后台线程并通过 `ProcessService::apply_snapshot` 零卡顿更新 UI；
  - **图标缓存 256 上限 + 休眠自动释放**：`EXE_ICON_CACHE`、`APP_ICONS`、`PNG_ICONS` 均设 256 项上限，最小化/托盘休眠时自动清空释放纹理内存。
- **5 纯用户态 CPU-Z / GPU-Z / NVMe 级别硬件深度探测（选项 B：新增 `crates/wa-win/src/hardware_native.rs` + `wa-feature-tweak/src/hardware.rs` + `pages/hardware.rs`）**：
  - **CPU**：原生 x86_64 `CPUID` 读取厂商、Family/Model/Stepping、完整指令集徽章（MMX/SSE4.2/AVX/AVX2/AVX-512/FMA3/AES-NI/SHA/BMI2/VT-x/AMD-V/x86-64）、L1d/L1i/L2/L3 缓存与关联度（ways）；`CallNtPowerInformation(ProcessorInformation)` 读取**逻辑核心实时频率**并在 CPU 页每 1.2s 实时更新；
  - **GPU**：`cfgmgr32.dll` 通用读取任意品牌显卡的 **PCIe 总线接口（如 `PCIe 4.0 x16 @ 4.0 x16`）**；动态加载驱动自带 `nvml.dll` 读取 NVIDIA **实时核心频率 / 最大加速频率、显存频率、温度、风扇转速、实时功耗 / 功耗上限、GPU 负载、实时显存占用、VBIOS 与 CUDA 计算能力**，在显卡页每 1.2s 实时刷新；
  - **主板 / 内存**：原生 `GetSystemFirmwareTable('RSMB')` 解析 SMBIOS Type 0/2/4/16/17 固件表作为零子进程极速补全；
  - **NVMe 硬盘**：原生 `DeviceIoControl(IOCTL_STORAGE_QUERY_PROPERTY)` 直读 NVMe SMART/Health Log Page 0x02（实时温度、磨损与剩余寿命%、可用备用块%、累计读写 TB/GB、通电小时、通电次数、异常断电次数）。

---

## 0.0 历史进展：v67-rc WebView2 先下后卸再装 + 去检查按钮 + 内存整理「自定义」预设 + 全站去 AI 味/第三方文案（2026-12-27 10:43）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,047,168 字节**，SHA-256 `1B27555E4F8833A6DFC704644F6AD17CAB1EB3ED8CA79BF4D9A0D5B96312E499`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v67-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **188/188 全通过（0 失败，1 ignored）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 WebView2 升级（`wa-feature-tweak/src/webview2_lite.rs` + `pages/webview2.rs`）**：
  - 移除右上角「检查微软最新版」按钮与冗余在线检查状态；
  - 调整 `download_and_install_lite` 流程：先从微软官方源下载并校验 Microsoft 数字签名 → 若本机已安装 WebView2，则**先彻底卸载旧版并清除目录与注册表残留**（下载或验签失败则绝不触动原安装）→ 再解包精简部署新版本；
  - 移除顶部「1:1」等多余描述。
- **2 内存整理新增「自定义」预设（`pages/memory.rs`）**：
  - 顶部预设栏升级为 4 档：`游戏防卡顿` / `日常均衡` / `深度释放` / **`自定义`**，手动切换任意 8 项清理区域开关时自动切到并记忆「自定义」组合。
- **3 全站去 AI 味、去口语化、去第三方工具名（`pages/webview2.rs` + `pages/memory.rs` + `pages/hardware.rs` + `pages/tweaks.rs` + `pages/backup.rs` + `pages/logs.rs` + `pages/rules.rs` + `m2/mod.rs` + `main.rs`）**：
  - 清除界面与 `Ctrl+K` 搜索中残留的 `Mem Reduct`、`ISLC`、`1:1`、`智能自动守护`、硬件页口语化表述（如「一眼看清…深挖…」），统一改为克制、准确的技术中文。

---

## 0.0 历史进展：v66-rc 注册表清理 ACL 预检与全站常显滚动条 + 商店应用深层零残留卸载 + 系统管理精简 + 备份与还原统一及真实回滚加固 + Defender 移除还原（2026-12-27 10:37）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,056,384 字节**，SHA-256 `DE954AB4D0089EF5D257BE00A4314B363E1BCAC2E3A789E989D6E639FF2B7AD6`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v66-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **188/188 全通过（0 失败，1 ignored，含 `arch_guard` 5/5 与新增扩展调优真实注册表写删回滚单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 注册表清理失败根因根治 + 全选默认 + 扫描后置灰 + 全站 `uniform_list` 常显滚动条（`wa-win/src/reg.rs` + `wa-feature-uninstall/src/cleaners.rs` + `m2/cleaners.rs` + `m2/programs.rs` + `pages/power.rs` + `pages/processes.rs` + `widgets.rs`）**：
  - **实机报告定位根因**：实测 `Report_20261227_101228.txt` / `Report_20261227_101238.txt` 揭示失败项几乎全为 `NT SERVICE\TrustedInstaller` 锁定的 Windows 内置 COM/CLSID（如 ADO/OLEDB）与受保护系统服务键（如 `wuappupsvc\Parameters|ServiceDll`），扫描阶段仅用只读 `RegKey::open_read` 导致产生大量清理时必然报 `ERROR_ACCESS_DENIED (5)` 的假阳性；
  - **彻底修复**：在 `wa-win/src/reg.rs` 新增无损权限探测 `can_delete_key_tree`（递归校验 `KEY_READ | DELETE`）与 `can_write_value`（校验 `KEY_SET_VALUE`），扫描阶段直接跳过不可写/不可删的系统保护键（本机实测全量扫描 429 条假阳性归零，仅保留真实可清理项）；
  - **默认全选 & 扫描后置灰**：垃圾清理与注册表清理扫描出的全部条目一律默认全选；新增 `M2State::cleaner_scanned` 状态，扫描完成后「立即扫描」置灰不可点，直到切换分类、更改勾选类别、返回类别选择或清理完成；
  - **举一反三全站补齐常显可拖拽滚动条**：新增 `widgets::uniform_list_with_scrollbar`（挂载 `Scrollbar::vertical(handle).mode(ScrollbarMode::Always).viewport_from_layout()`），一次性补齐全站全部 4 个 `uniform_list` 虚拟列表（`m2/cleaners.rs` 清理结果、`m2/programs.rs` 程序列表、`pages/power.rs` 电源计划参数表、`pages/processes.rs` 进程列表）并预留 `pr(px(18.))`~`pr(px(20.))` 右侧通道。
- **2 商店应用移除「重置」+ 红色垃圾桶旁补「卸载」+ 彻底零残留卸载（`wa-win/src/appx.rs` + `widgets.rs` + `m2/managers.rs`）**：
  - 移除「重置」行内按钮及右键「重置商店应用数据」；新增 `widgets::trash_label_button`（红色矢量垃圾桶 + 粗体「卸载」文字，`74×32px`）；
  - `wa-win/src/appx.rs::remove_store_app` 升级为 4 步深层彻底卸载：自动结束包安装目录下仍在运行的进程 → 执行 `Remove-AppxPackage -AllUsers` + 当前用户兜底 + `Remove-AppxProvisionedPackage -Online` 防止系统静默重装 → 清理 `%LOCALAPPDATA%\Packages\<Family>` 与 `%PROGRAMDATA%\Packages\<Family>` 残留目录 → 清理 `AppModel\Repository\Packages` / `AppModel\SystemAppData` / `ActivatableClasses\Package` 注册表残留。
- **3 系统管理精简统一（`m2/managers.rs` + `m2/mod.rs`）**：
  - **计划程序任务管理**：移除行内「运行」按钮，右侧操作栏与启动项严格保持 4 列对齐；
  - **右键菜单**：移除「隐藏 Microsoft 条目」按钮及过滤，避免误隐藏；
  - **移除「清理备份」页签**：系统管理精简为 8 个纯系统管理视图，清理备份统一归口「备份与还原」。
- **4 统一「备份与还原」页面 + 真实回滚链路全面审计与修复（`pages/backup.rs` + `pages/tweaks.rs` + `wa-feature-tweak/src/lib.rs` + `ext_rules.rs` + `main.rs`）**：
  - 「备份与还原」升级为全站统一备份中心，顶部提供 **`全部备份` / `系统调优` / `清理备份`** 三段视图（默认「全部备份」按时间倒序混合展示所有系统调优快照与 `data\m2\backups\` 清理备份包），当清理前自动备份未开启时直接给出提示与一键开启按钮；`Ctrl+K`「清理备份恢复」同步路由至此；
  - **修复 4 处真实回滚缺口**：
    1. 核心调优 `ClassicContextMenu`（Win11 经典右键菜单）回滚时若原不存在，补删空 `InprocServer32` 与父 `CLSID\{guid}` 键树（Windows 判键存在而非仅判默认值），并补齐 `rollback_last` 刷新外壳通知；
    2. 扩展调优 `ExtOp::DeleteKeyTree` 删键前导出 `deleted-NN.reg` 并写入 `ExtUndoStep::ImportRegFile`，回滚时真正执行 `reg.exe import` 并回读验证；
    3. 扩展调优 `ExtOp::Write` 新增 `key_existed` 字段，回滚新增值后自动清理新建空键（及空 CLSID 父键），并补齐写回回读校验、`MoveValueBack` 与 `NetshWfpNetEvents` 错误检查；
    4. 「系统调优」页顶部「一键还原」计数与动作补齐 `SysSwitch` 系统开关记录，并在执行任意核心/扩展调优后立即同步刷新备份列表。
- **5 Defender 卸载移除还原功能（`pages/defender.rs` + `wa-feature-defender/src/lib.rs` + `main.rs`）**：
  - 移除「一键还原 Defender」按钮、`stage == 3` 还原入口及备份目录展示，文案统一明确标注「Defender 卸载属于不可逆操作，不提供还原功能」。
- **6 同步更新永久规范**：更新 [`AGENTS.md`](../AGENTS.md) 固化 `uniform_list_with_scrollbar`、注册表 ACL 预检、商店应用彻底卸载、统一备份归口与 Defender 去还原规则。

---

## 0.0 历史进展：v65-rc 全站右侧防贴边根治 + 系统管理统一矢量垃圾桶/固定对齐操作栏/全行右键菜单 + 「计划程序任务管理」重排与「隐藏 Microsoft 条目」 + 永久 `AGENTS.md`（2026-12-27 10:08）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **23,033,344 字节**，SHA-256 `83E6D4254895DAAC706548E6987247B37BD08D7F49F8F7786ECF7D4D3D35D01C`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v65-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **187/187 全通过（0 失败，1 ignored，含 `arch_guard` 5/5）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 全站右侧贴边/裁切举一反三彻底根治（`main.rs` + `m2/mod.rs` + `m2/programs.rs` + `m2/cleaners.rs` + `m2/tools.rs` + `m2/managers.rs` + `pages/tweaks.rs` + `pages/power.rs` + `pages/rules.rs` + `pages/logs.rs`）**：
  - 根因：`main.rs` 的 `.with_animation(...)` 直接挂在 `flex_1()` 节点上（GPUI `AnimationElement` 不透传 `min_w_0()`）；同时卸载与清理及其余页面多处根容器使用裸 `.size_full()`、多列网格卡片与输入框缺 `.min_w_0()`、滚动条 `pr(px(16.))` 挂在外层而非内部滚动子容器上；
  - 修复：`main.rs` 在 `.with_animation(...)` 外层再套一层非动画 `.flex_1().min_h_0().min_w_0().w_full().overflow_hidden()` 并将外层右侧留白扩至 `pr(px(22.))`；全站所有页面/子 Tab/卡片根容器改用 `.flex_1().min_h_0().min_w_0().w_full().overflow_hidden()`，全部网格格子与输入框补 `.min_w_0().truncate()`，滚动留白统一加在内部子容器 `pr(px(16.))`，`uniform_list` 表格右侧预留 `pr(px(18.))`。
- **2 系统管理全 9 页统一升级（`icons.rs` + `widgets.rs` + `m2/managers.rs` + `m2/mod.rs`）**：
  - **纯代码红色矢量垃圾桶图标按钮**：新增 `Glyph::Trash` 纯代码矢量绘制与 `widgets::trash_icon_button`（32×32px 柔和红底+红色矢量垃圾桶+悬浮提示，不可删除项显式置灰），全面替换系统管理 9 页中的文字「删除 / 卸载 / 移除」按钮；
  - **固定列宽对齐按钮**：将「位置」更名为 **`打开文件位置`（固定 `96px`）**、「注册表」更名为 **`打开注册表条目`（固定 `108px`）**，无对应文件或注册表条目时**保持置灰不可点击占位**，确保上下行按钮与胶囊开关竖直严格对齐；
  - **全行右键详细菜单**：系统管理全部 9 个标签的每一行均接入 `MouseButton::Right` 右键菜单，支持启停/开关/运行/服务启动类型（自动/手动/禁用）、打开文件位置、打开注册表条目、**定位并卸载所属程序**（自动匹配已安装程序跳转卸载向导）、复制路径/命令行与删除/卸载。
- **3 计划任务更名「计划程序任务管理」+ 说明与触发条件 + 「隐藏 Microsoft 条目」（`m2/mod.rs` + `m2/managers.rs` + `main.rs`）**：
  - `SysView::Tasks` 与 `Ctrl+K` 快捷搜索统一更名为 **`计划程序任务管理`**；
  - 采用固定 2 行零换行排版：第 1 行「任务名 + 状态徽章 + 触发条件徽章（如 `触发：用户登录时 / 每天定时`）」，第 2 行固定 18px 高度展示**程序说明**（无说明则干净留白，绝不输出占位废话），排序优先第三方任务、已启用在前、名称有序；
  - 工具栏新增 **`隐藏 Microsoft 条目`** 复选过滤按钮，覆盖「计划程序任务管理」「系统服务」「启动项」「商店应用」「右键菜单」五大标签，一键排查用户自身应用条目。
- **4 固化永久防回归规范**：新建仓库根目录 [`AGENTS.md`](../AGENTS.md) 并同步更新 [`docs/UI-规范与设计检查清单.md`](UI-规范与设计检查清单.md)，确保后续任何接力 Agent/模型自动遵守全部架构与 UI 铁律。

---

## 0.0 历史进展：v64-rc 「系统管理」左侧独立板块 + HiBit 同源全量启动项检测（含已开启/未开启/UWP/开机任务）+ 全标签真实软件图标与胶囊开关（2026-12-27 09:53）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **22,886,912 字节**，SHA-256 `987FFD8CFB39286CE98E3F65C09059CD38007AE7F38D55E97C4287CB71695BFA`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v64-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **187/187 全通过（0 失败，1 ignored，含 `arch_guard` 5/5 与启动项路径解析/实机枚举单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 「系统管理」从「卸载与清理」抽离为左侧独立一级页面（`main.rs` + `m2/mod.rs`）**：
  - 新增 `Page::SysManager`（`系统管理`），置于侧边栏「清理与管理」组内（`卸载与清理` / `系统管理` / `WebView2在线下载与精简`）；`卸载与清理` 顶部精简为 `程序卸载`、`系统清理`、`实用工具` 3 枚清晰标签；
  - `Ctrl+K` 快捷搜索同步新增 `系统管理` 页面直达，并将全部 9 项管理器入口（启动项、商店应用、程序组件、系统服务、计划任务、右键菜单、系统更新、浏览器扩展、清理备份）全部路由至 `Page::SysManager`。
- **2 HiBit 同源全量启动项检测 + 真实开启/关闭状态切换（`wa-win/src/appx.rs` + `wa-feature-uninstall/src/managers.rs`）**：
  - **查明原检测为空根因**：旧版仅读 `Run`/`RunOnce` 与启动文件夹，既未读取 `StartupApproved` 禁用状态，也完全遗漏了 **UWP 商店应用 `StartupTask`**（如本机 `ChatGPT / OpenAI.Codex`，`State=0` 未开启）与 **登录/开机触发的第三方计划任务**（如本机 `MSIAfterburner`，`LogonTrigger` 已开启），导致本机列表直接为空；
  - **4 大来源全覆盖**：
    1. 注册表 `Run` / `RunOnce` / `Policies\Explorer\Run`（HKCU + HKLM 64/32 位）联合读取 `StartupApproved\Run` / `Run32` 判定已开启（首字节偶数）与未开启（首字节奇数），并支持通过写入 `StartupApproved` 无损切换开关；
    2. 当前用户与所有用户启动文件夹（`.lnk` 自动解析目标与图标）联合 `StartupApproved\StartupFolder` 读写状态；
    3. `wa-win/src/appx.rs` 增强 `AppxManifest.xml` 解析，直接提取 `<uap5:StartupTask>` / `<desktop:StartupTask>` 与缩放 PNG Logo（`Square44x44Logo` / `Logo`），并读写 `AppModel\SystemAppData\<Family>\<TaskId>\State`（`2`=已开启，`1`=用户已禁用）；
    4. 第三方非 `\Microsoft\Windows\` 登录/开机触发计划任务（与任务计划 `set_task_enabled` 联动开关）。
  - 启动项页顶部新增 **`全部 / 已开启 / 未开启`** 三段实时计数筛选条。
- **3 系统管理全 9 项标签统一升级为「真实软件图标 + 苹果胶囊开关」（`m2/managers.rs` + `m2/mod.rs`）**：
  - 新增 `cached_any_icon` 支持同时解码 PNG（商店应用 Logo、浏览器扩展 `manifest.json` 图标）与 PE/ICO（`.exe`/`.dll`/`.ico`），统一渲染 30×30 圆角图标底座（无图标时优雅回退矢量图标）；
  - 启动项、系统服务（`Disabled` ↔ `Demand`）、计划任务（启用 ↔ 停用）、右键菜单（新增非破坏性 `set_context_menu_enabled`：`LegacyDisable` / ShellEx CLSID `-` 前缀）全部改为苹果胶囊 `switch_toggle` 开关控制。

---

## 0.0 历史进展：v63-rc 新增「内存整理」独立板块（1:1 Rust 实现 Mem Reduct 8 项内核区域）+ 快捷搜索顶部圆角露直角修复（2026-12-27 00:48）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **22,786,560 字节**，SHA-256 `5D82479A1F6693567B718651C8C4437CEB9736D80DE5565D6598936F92C362B0`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v63-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **185/185 全通过（0 失败，1 ignored，含 `arch_guard` 5/5 与 3 项 NT 内存结构 ABI/实时快照/预设掩码单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 纯 Rust 1:1 实现 Mem Reduct 内核级内存整理引擎（新增 `crates/wa-win/src/memreduct.rs`，经 `wa-app` 导出）**：
  - 完整覆盖全部 **8 项 Windows 内核清理区域**（自动提权 `SeProfileSingleProcessPrivilege` + `SeIncreaseQuotaPrivilege`）：
    1. `进程工作集`（`MemoryEmptyWorkingSets`）
    2. `系统文件缓存`（`SystemFileCacheInformation` 64 字节 ABI 精确对齐）
    3. `低优先级备用列表`（`MemoryPurgeLowPriorityStandbyList`）
    4. `备用内存列表 Standby List`（`MemoryPurgeStandbyList`，等效 ISLC 解决 Win10/11 游戏微卡顿）
    5. `合并重复物理内存页`（`SystemCombinePhysicalMemoryInformation`，Win10+ 写时复制无损去重，返回实际合并页数与 MB）
    6. `注册表缓存`（`SystemRegistryReconciliationInformation`，Win8.1+）
    7. `已修改页面列表`（`MemoryFlushModifiedList`）
    8. `已修改文件缓存刷盘`（遍历本地固定卷执行 `FlushFileBuffers`）
  - 通过 `GlobalMemoryStatusEx` + `GetPerformanceInfo` 实时采集物理内存、提交/页面文件、系统文件缓存、分页/非分页内核池全维数据。
- **2 新增侧边栏独立页面「内存整理」（新增 `crates/wa-ui/src/pages/memory.rs`，置于「性能调度」组 `进程管理` 旁）**：
  - 顶部提供 **「立即清理内存」** 与 **「游戏清备用」**（一键执行 `PRESET_GAMING` 不改动用户默认配置）两个快捷按钮；
  - 3 卡实时内存仪表盘（带 GPU 动态进度条与负载色温）+ 上次清理结果逐项徽章 + 3 档滑动分段预设（`游戏防卡顿（推荐 · 等效 ISLC）` / `日常均衡（默认）` / `深度释放（全部 8 项）`）+ 8 项双列开关卡片（含风险等级徽章与 `?` 悬浮 NT 内核说明）+ 智能自动清理（超阈值 `%` 与固定分钟间隔，内置 60 秒冷却防抖，最小化到托盘仍静默生效）+ 本次会话清理历史；
  - 所有开关/阈值/间隔持久化到 `data\settings.json`（`AppSettings`），**托盘右键「整理内存」** 与 **`Ctrl+K` 快捷搜索**（已完整索引页面、即时动作及全部 8 项内核区域）均同步沿用用户选定策略；保留进程管理页单进程精准整理与其互补。
- **3 修复快捷搜索弹窗顶部圆角旁露出直角（`crates/wa-ui/src/main.rs`）**：
  - 根因：GPUI 0.3 的 `.overflow_hidden()` 仅执行矩形裁剪，而原 `palette-dialog`（`.rounded(px(20.))`）内部顶部搜索栏子元素设置了独立无圆角 `.bg(...)` 及两个 `inset: true` 阴影，导致子元素顶角超出外层圆角；
  - 修复：移除顶部搜索栏子容器的独立矩形背景（让外层液态玻璃渐变无缝过渡到 20px 圆角）并清除 `inset: true` 阴影，保留纯净双层外景深阴影与高光描边。

---

## 0.0 历史进展：v62-rc 工具链升级 + `TextInputHost` 误归类根治 + 导出/导入/选文件等全站闪退彻查（2026-12-27 00:34）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **22,586,880 字节**，SHA-256 `0B059BA19C288A5FDB32CA547BB0495216B55B91C21401E432678D353C9D713D`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v62-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **182/182 全通过（0 失败，1 ignored，含 `arch_guard` 5/5 与 `TextInputHost` / UTF-8 回归单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **0 工具链与依赖更新**：升级 `nightly-x86_64-pc-windows-msvc` 至最新每夜版 `rustc 1.103.0-nightly (6f5af70d5 2026-12-25)`、`cargo`/`clippy`/`rustfmt` 全套组件同步更新；`cargo update` 更新 15 项兼容依赖（`gpui-kit` 保持最新 `1.1.0`）。
- **1 根治 `TextInputHost.exe` 始终出现在「应用」分类末尾（`wa-win/src/icons.rs` + `wa-ui/src/process_model.rs`）**：
  - **实机抓证根因**：Windows 10/11 的 `TextInputHost.exe`（Windows 输入体验）常驻拥有 `Windows.UI.Core.CoreWindow` 顶层窗口，且 `IsWindowVisible=true`、`GW_OWNER=null`、`!WS_EX_TOOLWINDOW`、带标题 `"Windows 输入体验"`，但被 DWM 隐身标记为 **`DWMWA_CLOAKED = 2 (DWM_CLOAKED_SHELL)`**；原 `visible_window_pids()` 未检测 `DWMWA_CLOAKED`，导致所有 Win10/11 机器均误判其为可见应用；
  - **双层彻底修复**：`wa-win/src/icons.rs::visible_window_pids()` 增加 `DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED = 14)` 过滤、跳过 `WS_EX_NOACTIVATE`（无 `WS_EX_APPWINDOW`）及 `<=1×1` 非最小化隐藏窗口；`process_model.rs` 增加 `process_is_shell_overlay_host()`（覆盖 `TextInputHost`、`StartMenuExperienceHost`、`SearchHost`、`ShellExperienceHost`、`LockApp`、`Widgets` 等 SystemApps 壳宿主），即使输入法/表情面板弹出瞬间也稳定归类在「后台进程」。
- **2 全站闪退彻查与彻底修复（根因日志实锤 + 全代码库排查 8 处崩溃隐患）**：
  - **实锤崩溃日志**：`dist\WinAtelier-Portable\data\logs\current\actions.log` 与 `previous\actions.log` 均精准捕获 `[PANIC] RefCell already borrowed: attempted mutable App borrow at crates\wa-ui\src\main.rs:538:34; existing mutable borrow group began at gpui-0.3.0\src\window.rs:2586:22`；
  - **根本机理**：在 GPUI 点击回调中直接同步调用 Win32 模态文件对话框（`GetSaveFileNameW` / `GetOpenFileNameW`）会在主 UI 线程启动嵌套 Win32 消息循环；而点击事件外层仍持有 `App` 的 `RefCell` 可变借用，当 1.2s 定时刷新或异步任务唤醒执行 `this.update(cx, ...)` 时立刻触发二次可变借用 Panic（Release `panic = "abort"` 直接闪退）；
  - **全部已修复的 8 类隐患**：
    1. `pages/power.rs` **电源计划「导出配置」**：改移至 `cx.background_executor().spawn(...)` 后台线程弹出保存对话框，同时新增 `save_file_dialog_filtered` 修正原先硬编码 `.txt` 过滤器的问题，默认过滤 `*.json`；
    2. `pages/power.rs` **电源计划「导入配置」**：同源闪退，移至 `background_executor` 并使用 `pick_file_dialog_filtered`（`*.json;*.xml`）；
    3. `m2/tools.rs` **哈希与签名「选择文件…」**：同源闪退，移至 `background_executor` 并通过 `cx.update_window(win_handle, ...)` 安全回写输入框；
    4. `m2/tools.rs` **安全粉碎「选择文件…」**：同源闪退，移至 `background_executor` 并通过 `update_window` 安全回写；
    5. `wa-win/src/shell.rs`：`pick_file_dialog*` / `save_file_dialog*` 统一增加 RAII `ComGuard`（STA COM 初始化）与 `OFN_EXPLORER`，避免后台线程调用 ComCtl32 v6 通用对话框触发第三方 Shell 扩展异常；
    6. `wa-win/src/proc_exec.rs` + `shell.rs`：`shell_execute_detached` 移除 `SEE_MASK_NOASYNC`、`open_folder` 目录直启 `explorer.exe`，杜绝打开目录/网页时在 UI 线程触发同步 STA 消息泵重入；
    7. `wa-ui/src/main.rs::open_palette`：`capture_blurred_backdrop`（`PrintWindow`）移出同步 `cx.listener` 借用，改在 `background_executor`（~2ms）捕获后再通过 `update_window` 打开 Spotlight，杜绝极端无 DWM 场景 `WM_PRINTCLIENT` 重入风险；
    8. 修复 3 处潜在 UTF-8 非字符边界切片 Panic（`m2/programs.rs` `install_date.is_ascii()`、`wa-win/src/shell.rs` `normalize_regedit_key` `is_char_boundary`、`wa-feature-tweak/src/hardware.rs` PCI 字段 `as_bytes().get(..)`）；
  - **自动化防回归门禁**：`crates/wa-ui/tests/arch_guard.rs` 新增第 5 项强制测试 `modal_file_dialogs_must_run_on_background_thread`，从测试层彻底锁死 UI 线程同步调对话框的回归可能。

---

## 0.0 历史进展：v61-rc 轻柔毛玻璃调校 + 新增「备份与还原」独立板块 + 电源计划默认 DC 列与便携配置导入导出 + README 与 GitHub 源码同步（2026-12-27 00:12）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **22,571,520 字节**，SHA-256 `12DE04307DD802C814D55782457E2BC86B07E3AA443980845EC94CB1EA72178C`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v61-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **180/180 全通过（0 失败，1 ignored，含 `arch_guard` 4/4 与系统开关时间线排序单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 快捷搜索毛玻璃模糊度精细调校（`wa-win/src/tray.rs` + `wa-ui/src/main.rs`）**：将捕获分辨率提升至 `480px`、模糊核收轻为 2 遍 `radius=3`（约 9–10px 轻柔毛玻璃），降低叠加幕布不透明度（浅色 `0.14 + 0.08` / 深色 `0.20 + 0.18`），保留隐隐约约可见的后层界面轮廓。
- **2 新增侧边栏独立页面「备份与还原」（`wa-feature-tweak/src/backup.rs` + `lib.rs` + `ext_rules.rs` + `wa-ui/src/pages/backup.rs` + `main.rs`）**：
  - 统一汇聚系统调优（核心调优 `tweak-rollback.json` + 高级调优 `tweak-ext-rollback.json` + 新增系统开关日志 `tweak-sysswitch-rollback.json`，不含电源计划与进程管理），严格按时间戳倒序呈现；
  - 每条记录清晰展示操作时间、分类徽标、修改内容、可展开的修改前原值明细与备份路径，支持「全部 / 可还原 / 已还原」筛选与关键词搜索，并为每条待还原记录提供独立的 **「还原此项」** 精准回滚按钮（新增 `rollback_by_seq`、`rollback_by_index`、`rollback_sys_switch_by_seq`）；
  - 接入侧边栏「系统调优」分组及 `Ctrl+K` 快捷搜索索引。
- **3 电源计划默认开启 DC 列 + 跨设备便携导出/导入配置（`wa-feature-powersettings/src/service.rs` + `wa-ui/src/pages/power.rs`）**：
  - 移除「显示 DC（电池）列」勾选框与笔记本提示徽标，默认始终同时显示 AC 与 DC 两列；
  - 新增 **「导出配置」**（`export_portable_config` 导出含全部电源计划、名称、当前启用标志、AC/DC 数值与隐藏状态的便携 JSON）与 **「导入配置」**（`import_portable_config` 同时兼容 WinAtelier JSON 与经典 XML，跨设备导入他人配置时自动匹配/创建缺失的自定义电源计划、跳过不兼容硬件项、事务写入并自动备份可撤销，最后自动激活导入方案并刷新界面）。
- **4 更新 `README.md` 并提交推送源代码至 GitHub（不推任何二进制资产包）**。

---

## 0.0 历史进展：v60-rc 真毛玻璃快捷搜索与滚动锁定 + 9 按钮专业硬件页与代码自绘图标 + 全 9 页右侧边界根治（2026-12-26 23:55）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **22,332,928 字节**，SHA-256 `FBD0087A1E0EBA8D6AFEFF3F32A675004D687C3A59CB2A1CDFE934F2BCC6E9E3`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v60-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **179/179 全通过（0 失败，1 ignored，含 `arch_guard` 4/4）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 快捷搜索（`Ctrl+K`）真高斯毛玻璃模糊 + 顺滑入场过渡 + 背景滚动彻底锁定（`wa-win/src/tray.rs` + `wa-app/src/lib.rs` + `wa-ui/src/main.rs`）**：
  - 新增 `capture_blurred_backdrop()`：打开快捷搜索瞬间用 `PrintWindow(PW_CLIENTONLY | PW_RENDERFULLCONTENT)` 捕获当前窗口客户区、下采样至 360px 宽并执行 3 遍可分离高斯近似盒式模糊（约 24px 苹果毛玻璃模糊，耗时 ~2ms，关闭即释放零内存常驻），叠加半透明幕布渲染真实毛玻璃虚化背景；
  - 补齐苹果式顺滑入场过渡：背景毛玻璃 180ms 四次方缓出淡入，居中液态玻璃搜索框 200ms 轻柔上浮淡入；
  - 幕布（含快捷搜索、撤销弹窗、右键菜单）统一挂载 `.occlude().on_scroll(|_, _, cx| cx.stop_propagation())`，彻底阻断滚轮穿透滚动底层页面。
- **2 代码自绘 8 大矢量硬件图标 + 口语化顶部说明（`icons.rs` + `pages/hardware.rs`）**：
  - 在 `icons.rs` 新增 8 个纯代码矢量自绘硬件图标：`Glyph::Cpu`、`Motherboard`、`Gpu`、`Monitor`、`Memory`、`Disk`、`Network`、`Audio`（零字体依赖、不误用软件 Logo，任意 DPI 锐利清晰）；
  - 硬件概览顶部副标题改写为亲切口语化中文说明。
- **3 硬件概览后改为 1 硬件 1 独立按钮（共 9 按钮）+ 全量专业可读参数（`hardware.rs` + `pages/hardware.rs` + `main.rs`）**：
  - 拆分为 `硬件概览` / `处理器` / `主板` / `显卡` / `显示器` / `内存` / `硬盘` / `网卡` / `声卡` 9 枚独立按钮，并全部同步接入 `Ctrl+K` 快捷搜索；
  - 深度扩充采集字段：CPU（外频 BCLK、参考电压、L1/L2/L3 缓存、硬件虚拟化、步进/家族、CPUID、大小核/超线程拓扑）、主板（芯片组推断、UEFI/Legacy 引导模式、Secure Boot 安全启动、TPM 2.0 状态、SMBIOS 版本）、显卡（64 位真显存、芯片类型、色彩位深、DAC、PCI VEN/DEV/SUBSYS、INF、VBIOS）、显示器（EDID 品牌/型号/序列号、物理英寸与屏幕比例、视频接口类型 DisplayPort/HDMI/eDP、数字/模拟信号）、内存（主板总插槽数与最大支持容量、每条封装形态 DIMM/SODIMM、实际运行频率 vs JEDEC 基准频率、电压范围、数据位宽与 ECC 判定）、硬盘（分区表 GPT/MBR、逻辑/物理扇区字节、关联盘符与分区容量、固件/序列号、SMART 温度/磨损/通电/读写错误）、网卡（IPv4/IPv6、子网掩码、网关、DNS、DHCP、驱动版本、PnP ID）、声卡（厂商、驱动版本、日期、PnP ID）。
- **4 移除「WebView2在线下载与精简」顶部「刷新状态」按钮（`pages/webview2.rs`）**。
- **5 全站 9 页右侧界面贴边/裁切彻底根治（`main.rs` + 全部 11 个页面/M2 文件）**：
  - `main.rs` 改用 `window.viewport_size()`（精确客户区尺寸，排除 Win32 不可见边框）；`wa-root`、`anim_content` 与切页动画外层容器统一补齐 `.min_w_0().overflow_hidden().flex().flex_col()`，外层右侧留白扩至 `pr(px(18.))`；
  - 全站全部 `.overflow_y_scrollbar()` 滚动容器统一预留 `pr(px(14.))`–`pr(px(16.))` 独立滚动条通道，进程页与电源计划页响应宽公式同步扣除 `32px` 左右外边距并按比例钳制右侧详情栏宽度，杜绝任意页面贴边或显示不全。

---

## 0.0 历史进展：v59-rc 侧边栏防贴边精调 + 硬件概览单框全览与 5 大深度详情子页（2026-12-26 23:34）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **22,184,960 字节**，SHA-256 `D5A46230D292168FABD462DFB7A7930755F7BBE5FF573775F14194CCC80B9A5E`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v59-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **179/179 全通过（0 失败，1 ignored，含 `arch_guard` 4/4 与 PCI AIB 显卡/JEDEC 内存/EDID 显示器/SSD 品牌识别单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 侧边栏「WebView2在线下载与精简」留白修复（`crates/wa-ui/src/main.rs`）**：将 `SIDEBAR_W` 拓宽至 `236px`，导航项右侧内边距增至 `12px`、图标 `flex_shrink_0()`、文字 `flex_1().min_w_0().truncate()`，彻底消除选中态文字紧贴右侧胶囊边缘的问题。
- **2 全新深度硬件采集引擎（新增 `crates/wa-feature-tweak/src/hardware.rs`，经 `sys_actions.rs` 重导出）**：
  - **真实数据直采 + 国产与小众品牌全识别（未识别 OEM 原样保留绝不丢弃）**：
    - **显卡**：通过注册表 64 位 `HardwareInformation.qwMemorySize` 绕过 WMI 32 位 4GB 截断读取真实显存（如 8GB/12GB/16GB/24GB），读取 VBIOS 与驱动日期，并解析 `PNPDeviceID` 中的 PCI `SUBSYS` 厂商码识别全球及国产 AIB 品牌（七彩虹 `7377`、华硕、微星、技嘉、影驰、索泰、耕升、同德、映众、蓝宝石、撼讯、讯景、华擎、盈通、铭瑄、瀚铠、昂达、磐镭、翔升、必恩威、摩尔线程等），准确区分物理显卡与虚拟显示适配器；
    - **显示器**：读取 `WmiMonitorID` + `WmiMonitorBasicDisplayParams` 获取 EDID 厂商码（含盛色 `SAC`、惠科 `HKC`、康冠 `KTC`、泰坦军团 `TIT`、联合创新 `INZ`、科睿 `KOA`、蚂蚁电竞 `MJI`、小米、华为、京东方及全球主流品牌）、面板型号、物理对角线英寸与宽高厘米、出厂年份与周次；
    - **物理内存条**：解析 `SMBIOSMemoryType`（DDR4/DDR5/LPDDR5）、真实运行频率 `ConfiguredClockSpeed`（XMP/EXPO）与 JEDEC 基准频率、电压、插槽与通道、料号、序列号，内置光威（Gloway）、阿斯加特、金百达、长鑫、芝奇、金士顿、海盗船、三星、海力士、美光等品牌与 JEDEC 十六进制 ID 对照表；
    - **物理磁盘**：采用 `MSFT_PhysicalDisk` + `Get-StorageReliabilityCounter` 读取精确型号、品牌（雷克沙、致态、长江存储、梵想、光威、金胜维、移速、海康存储及全球主流）、容量、接口总线（NVMe/SATA/USB）、介质类型（SSD/HDD）、固件版本、序列号、健康状态及真实 SMART 温度/磨损/通电时长；
    - **CPU / 主板 / BIOS / 网卡 / 声卡**：采集物理核心与线程、插槽（如 AM5）、基准频率、L2/L3 缓存、主板品牌/型号/版本/序列号、BIOS 厂商/版本/日期、物理与虚拟网卡（IPv4/MAC/速率）及声卡列表。
- **3 硬件概览单框全览 + 5 大详情子页 + 快捷搜索全接入（`pages/hardware.rs` + `main.rs`）**：
  - 默认 **「硬件概览」** 页签以**单一整合主框架**完整呈现操作系统、处理器、主板与 BIOS、内存、显卡、显示器、硬盘、网卡、声卡全部真实型号与规格，点击任意一行直达对应详情页签，右上角提供一键 **「复制配置单」**；
  - 顶部苹果分段栏提供 **「处理器与主板」「显卡与显示器」「内存」「硬盘」「网络与声卡」** 5 大深度详情子页，并全部注册进 `Ctrl+K` 快捷搜索索引。

---

## 0.0 历史进展：v58-rc WebView2 实时状态重构 + 彻底卸载 + 液态玻璃居中快捷搜索 + 电源计划打磨（2026-12-26 23:20）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,956,608 字节**，SHA-256 `1456B8FDD3864D1ACD7DFF6966FEF776343EAC93EBDE73EF5E9A4FD9EEA8E647`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v58-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **177/177 全通过（0 失败，1 ignored，含 `arch_guard` 4/4、EdgeUpdate 本地态推导与电源计划纯标签单测）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 「WebView2在线下载与精简」全面重构（`webview2_lite.rs` + `pages/webview2.rs` + `main.rs`）**：
  - 侧边栏与页头更名为 **`WebView2在线下载与精简`**（侧边栏微调至 `218px` 完整显示无裁切），移除「原地重新核验并应用优化」按钮与「1:1 精简白名单说明」卡片（仅当本机存在未精简的官方 WebView2 且 `removable_files > 0` 时按需展示「原地精简本机官方版」）；
  - **EdgeUpdate 处理策略实时探测本机状态**：纯本地注册表 + 服务 + 目录探测 `EdgeUpdateLocalState`（`NotPresent` 无状态 / `Disabled` 已停用 / `Active` 运行中），无状态时自动置灰禁止误操作，已启用时支持实时点击「仅停用 EdgeUpdate 服务与计划任务」或二次确认「彻底删除 EdgeUpdate」；
  - **精简与清理选项全部实时生效 + 默认开启清理崩溃残留**：`删除 EdgeCore 目录`（按原版 Edge 与残留状态判断）、`阻止系统更新回装 Edge`（实时读写注册表）、`清理崩溃报告残留`（默认开启 + 有残留时支持立即清理）、新增 **`禁用 Edge 与 WebView2 遥测及崩溃上报`**（实时组策略从源头杜绝 Crashpad 再生）、`保留 WidevineCdm 版权视频解码`（本机存在时关闭立即实时移除）；
- **2 新增「彻底卸载 WebView2 / Microsoft Edge（无残留进程与服务）」（`webview2_lite.rs` + `pages/webview2.rs`）**：
  - `uninstall_webview2_completely`：终止 `msedgewebview2.exe`/`Widgets.exe`/`WidgetService.exe`/`MicrosoftEdgeUpdate.exe`、调用官方 `--force-uninstall`、删除系统/用户 `EdgeWebView` 目录（锁定自动登记重启删除）、清空全部 `Clients`/`ClientState`/`Uninstall` 注册表项，本机无原版 Edge 时连带清理 `EdgeCore`、`EdgeUpdate` 服务/计划任务与 `MsEdgeCrashpad`；
  - `uninstall_edge_completely`：终止全部 Edge/提权/更新进程、执行全通道 `--force-uninstall`、清理 Edge Appx 预装包、删除 `EdgeUpdate` 服务与计划任务、清理 `Edge`/`EdgeCore` 目录与快捷方式、清空注册表与自启项，并自动开启 `DoNotUpdateToEdgeWithChromium = 1` 阻止系统更新回装；
- **3 快捷搜索（`Ctrl+K`）全覆盖 + 居中弹出 + 苹果液态玻璃质感（`main.rs`）**：
  - 全量索引 `WebView2在线下载与精简` 下的所有功能开关/卸载项，以及电源计划与设置快捷项，并写入 UI 规范强约束（后续每新加页面或选项必须同步接入 `palette_items()`）；
  - 弹窗改为窗口正中定位（`items_center().justify_center()`），升级苹果液态玻璃渐变材质、高光内描边与多层景深阴影（`linear_gradient` + 4 层 `BoxShadow` 含 inset 高光），背景覆以半透明冷调毛玻璃幕布聚焦前台；
- **4 电源计划 5 项交互修复（`pages/power.rs` + `wa-feature-powersettings/src/model.rs`）**：
  - 移除顶部「经典选项」与「注册表」按钮；「新建计划」表单补齐「取消」按钮；
  - 平衡/高性能/节能等方案行的「当前」「已锁」徽标移至名称同行右侧（不再换行落到下方）；
  - 按钮文案「激活」改为更直观的 **`启用`**（「创建后立即启用」）；
  - 新增 `PossibleValue::display_label()`，AC / DC 枚举列与下拉选项彻底去除 `00000001` 十六进制前缀，仅显示干净可读内容。

---

## 0.0 历史进展：v57-rc 新增独立「WebView2 精简」板块（2026-12-26 22:59）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,854,208 字节**，SHA-256 `0827baecbd0ae5f05aa81e841dc31e213483fbe6f34605d20f9f77b62b137670`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v57-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **176/176 全通过（0 失败，1 ignored，含 2 项 WebView2 白名单/原地精简单测与 `arch_guard` 4/4）**、`cargo build --release --offline --bin winatelier` PASS。
- **独立侧边栏板块 `Page::WebView2`（新增 `crates/wa-feature-tweak/src/webview2_lite.rs` + `crates/wa-ui/src/pages/webview2.rs` + `wa-win/src/fs.rs` `schedule_replace_on_reboot`）**：
  - **1:1 28 文件精简白名单**：保留 23 项顶层核心（含 `<版本>.manifest`、`msedgewebview2.exe`、`msedge.dll`、`mspdf.dll`、`oneauth.dll` 等）、2 项 64/32 位桥接（`EBWebView\x64|x86\EmbeddedBrowserWebView.dll`）与 3 项语言包（`en-US`/`zh-CN`/`zh-TW`），剔除 80+ 多国语言包、Copilot、遥测、崩溃上报、跟踪防护与预加载；可选保留 `WidevineCdm`；
  - **双模式精简**：
    1. **在线下载微软官方版并精简安装**：显式按需连接微软官方接口与永久直链（`LinkId=2124701`）流式下载并实时显示 MB/进度条 → `verify_signature()` 强制校验微软官方数字签名 → 优先系统 `tar.exe` 直接纯净解包部署 28 文件（不触发 EdgeUpdate 安装），旧系统自动回退官方静默安装后原地裁剪 → 写入 WOW6432Node `Clients` / `ClientState` 4 项官方注册表键；占用文件自动 `.wv2new` + `MoveFileExW` 重启替换；
    2. **原地精简当前版本**：纯离线，扫描已安装目录并精准统计可释放体积，一键按白名单原地精简并核验注册表登记；
  - **EdgeUpdate 两档策略（按用户要求无括号表述）**：`仅停用 EdgeUpdate 服务与计划任务` / `彻底删除 EdgeUpdate`（首扫按是否检测到原版 Edge 自动推荐），配套 `删除 EdgeCore 目录`、`阻止系统更新回装 Edge`、`清理崩溃报告残留`、`保留 WidevineCdm 版权视频解码`、`操作前自动结束占用进程` 五项胶囊开关。

---

## 0.0 历史进展：v56-rc 实机反馈 9 项全修复（2026-12-26 19:30）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,568,512 字节**，SHA-256 `cc5327e1a42d901a8236b2e9418c51632ce0e4cff6534aaf985e613d8bea9575`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v56-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **174/174 全通过（0 失败，1 ignored，含 `arch_guard` 4/4）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 系统调优选项零截断（`pages/tweaks.rs`）**：新增 `seg_choice_width()` 精确按最长标签字符宽度动态计算分段选择器宽度；当所需宽度超过 `340px` 或存在 3–4 项选项时，自动通过 `tweak_row_card()` 纵向堆叠至卡片下方独立宽行（最宽 `680px`），彻底根治任意窗宽下的文字截断。
- **2 Windows 快捷入口根治 Win32 错误码 1155（`sys_actions.rs`）**：全部 `.cpl` 入口（`ncpa.cpl` / `firewall.cpl` / `appwiz.cpl` / `powercfg.cpl`）改为经 `control.exe <name>.cpl` 启动，全部 `.msc` 入口改为经 `mmc.exe "%SystemRoot%\System32\<name>.msc"` 启动，`hosts` 动态解析 `%SystemRoot%`，彻底消除无文件关联导致的 `ERROR_NO_ASSOCIATION (1155)`。
- **3 独立「硬件概览」页面 + 彻底修复符号错乱（新增 `pages/hardware.rs` + `sys_actions.rs`）**：
  - `run_ps()` 强制注入 `[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8;`，并由 WMI 输出纯 ASCII 结构化管道字段、在 Rust 端统一拼装中文标签，彻底消除 CP936/GBK 造成的符号错乱，同时补齐主板、BIOS、内存插槽详情、显卡驱动与网络适配器信息；
  - 从「Edge 与系统工具」迁出并建立侧边栏独立页面 **`Page::Hardware`（硬件概览）**，采用 Apple macOS「关于本机」卡片风格呈现。
- **4 Edge 与 WebView2 管理去一键安装、新增自启与服务开关（`sys_actions.rs` + `pages/tweaks.rs`）**：彻底移除 Edge 4 通道与 WebView2 的一键安装功能；新增「禁用 Edge 开机自启与后台预加载」（管理 `StartupBoostEnabled`/`BackgroundModeEnabled`/`AllowPrelaunch`/`AllowTabPreloading` 及用户自启项）与「停用 Edge 更新与后台提权服务」（可逆启停 `edgeupdate`、`edgeupdatem`、`MicrosoftEdgeElevationService` 及相关计划任务），仅展示本机实际已安装的通道卸载项。
- **5 彻底去除「Dism++ / Win11轻松设置」文案与来源徽标（`pages/tweaks.rs` / `ext_rules.rs` / `sys_actions.rs` / `main.rs`）**：移除每条调优项旁的来源标签徽标并清理全部用户可见的第三方软件名称。
- **6 快捷搜索（`Ctrl+K`）全站具体选项直达（`main.rs`）**：Spotlight 快捷搜索扩展覆盖全部页面、M2 子模块、43 项核心调优、全部扩展调优项、14 项系统服务开关、16 项 Windows 快捷入口（点击直接打开）、Edge/Defender 入口、已加载电源设置、已安装程序与运行中进程；结果上限提升至 48 条可滚动列表并展示命中计数徽标。
- **7 强化运维诊断日志（`wa-app/src/lib.rs` + `main.rs`）**：会话启动头补齐精确 Windows 版本/Build.UBR、CPU 型号与线程数、物理总内存、窗口尺寸与启用规则数；记录页面导航切换（`[导航]`）、快捷搜索直达（`[搜索]`）与包含完整命令/参数的报错上下文。
- **8 移除设置的「配置档案」页面（`pages/settings.rs` + `main.rs`）**：彻底移除 `SettingsTab::Profiles` 及其表单状态，设置页精简为「常规与外观 / 数据与关于」双段。
- **9 日志页面右侧零截断（`pages/logs.rs`）**：移除定高单行 `.truncate()`，改为全宽自动换行可滚动视图（`whitespace_normal()` + `line_height(px(19.))`，支持展示最新 600 条带语义配色日志），任何分辨率下右侧内容均完整展示。

---

## 0.0 历史进展：v55-rc Apple macOS Sonoma/Sequoia 视觉动效升级 + P2 批量右键与 Defender 空键还原（2026-12-26 19:07）

- **交付指纹（target 就绪，待退旧版覆盖 dist）**：`target\release\winatelier.exe` = **21,539,328 字节**，SHA-256 `b8b08ab838faff162073deea759f3566321b3319612337be0a670308f19d7f04`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v55-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **174/174 全通过（0 失败，1 ignored，含 `arch_guard` 4/4）**、`cargo build --release --offline --bin winatelier` PASS。
- **1 Apple macOS Sonoma / Sequoia 视觉与材质体系（`theme.rs` + `widgets.rs` + 全 7 页统一）**：
  - **色板升级**：浅色改为苹果温暖中性分组画布（`#f2f2f7` 底 + `#ffffff` 抬升卡片 + Apple System Blue `#007aff` / Green `#248a3d` / Red `#d70015` + `#1d1d1f` 高清字色），深色改为纯正石墨灰（`#141416` 底 + `#1e1e22` 卡片 + `#0a84ff` / `#30d158` / `#ff453a`），并全站清除遗留冷灰蓝悬停色；
  - **发丝线边框与层级阴影**：新增 `hairline_border()` 与 `floating_surface()`，卡片统一 `14px` 圆角 + `shadow_xs()`，所有标签升级为标准苹果圆胶囊（`rounded_full`），悬浮菜单/弹窗/气泡采用高透光底色 + 发丝线边框 + `shadow_lg()`；
  - **光学字号与标题栏/侧边栏精修**：KPI 指标卡放大至 `26px` 醒目数值配 `12px` 标题；标题栏收紧至 `44px` 并改用 `WinAtelier / 当前页` 苹果面包屑样式；侧边栏快捷搜索按钮与分组标题对齐 macOS System Settings 比例。
- **2 Apple 流体物理动效与触觉响应（`icons.rs` + `widgets.rs` + `main.rs` + `detail.rs`）**：
  - **全站 Pointer-Down 即时按压反馈**：所有主/次/危险/工具栏/小按钮、侧边栏导航项、标题栏控制键、分段控件未选项、CPU 核心卡片与预设按钮均补齐 `.active()` 即时按压态（遵循 Apple *Designing Fluid Interfaces*「按下瞬间即响应」原则）；
  - **临界阻尼流体弹簧与四次方缓出**：`snappy_spring` 升级为 `SpringConfig::new(500.0, 44.0, 1.0)`（快速起手、零多余回弹、随时可中断，收敛后 0% 空闲 CPU），新增 `apple_ease_out()`（四次方缓出）；
  - **克制、精准的转场与浮层动效**：切页改为 `180ms` 柔滑淡入 + `6px` 垂直轻落（移除 Material 风格 2px 横向流光条）；右键菜单采用 macOS 标志性蓝底白字高亮（危险项红底白字）+ `130ms` 原点微落浮现；撤销历史弹窗采用 `180ms` 柔滑缓升；底部通知升级为带 `160ms` 轻升淡入的苹果彩色胶囊条；**`Ctrl+K` Spotlight 命令面板坚持 0ms 零动画即时弹出**（遵循 Apple / Emil 键盘高频操作零延迟铁律）。
- **3 P2 功能打磨（`processes.rs` + `main.rs` + `wa-feature-defender` + 文档）**：
  - **同名进程组右键批量操作**：在进程列表分组视图下右键任意同名进程组（如 `chrome.exe (18)`），可直接弹出菜单对整组所有实例一键设置优先级、批量开关效能模式、整组禁用超线程、整组整理内存或结束整组进程（全中英双语）；
  - **Defender 还原空注册表键补全**：`RemovalBackend` 新增 `reg_create_key`，`write_tree` 还原前先显式创建每个键与空子键，保证空注册表键树 100% 原样恢复；
  - **架构与路线图文档同步清理**：重写 [ROADMAP-v2.0.md](ROADMAP-v2.0.md) 与更新 [UI-规范与设计检查清单.md](UI-规范与设计检查清单.md)、[HANDOVER.md](HANDOVER.md) 基线表，全面对齐 GPUI 现状。

---

## 0.0 历史进展：v54-rc 全 7 页端到端真实生效性大扫除与全链路深度优化（2026-12-26 17:38）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,435,904 字节**，SHA-256 `83130d465e203c6e31bddfd3fb1e787567e2302d68037a74ab9bf772b71733ce`，Built `2026-12-26 17:38`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v54-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **174/174 全通过（0 失败，1 ignored，含 `arch_guard` 4/4 与实机 `notepad.exe` 目录签名验证）**、`cargo build --release --offline --bin winatelier` PASS。
- **Phase 1 · Win32 底层与单实例/托盘/卸载修复（`wa-win` & `wa-app`）**：
  - **GPUI 主窗定位与最小化还原（`wa-win/src/{lib.rs, tray.rs}`）**：`choose_main_window` 补齐 GPUI 窗口类 `"GpuiFast::Window" | "Zed::Window"`，彻底修复最小化/托盘恢复与窗口可见检测找不到 GPUI 主窗的缺陷；`show_main_window` 对最小化窗口改用 `SW_RESTORE`；启动即调用 `wa_app::spawn_show_listener()` 并 `window.focus(&focus_handle, cx)`，确保二次启动唤醒与 `Ctrl+K` 零延迟可用。
  - **计划任务根目录支持（`wa-win/src/tasks.rs`）**：`split_task_path` 支持 `\TaskName` 根任务（同时仍拒绝无前导 `\` 的非法路径），不再对根任务报 Error 87。
  - **商店应用真实失败回报（`wa-win/src/appx.rs`、`wa-feature-uninstall/src/lib.rs`）**：`Remove-AppxPackage` / `Reset-AppxPackage` 用 `try { ... -ErrorAction Stop } catch { Write-Error $_; exit 1 }` 包裹，避免 PowerShell 非终止错误返回 0 假成功。
  - **目录签名验证 + 单遍全量哈希（`wa-win/src/crypto.rs`、`wa-feature-uninstall/src/tools.rs`）**：新增 `hash_all_file` 单遍并发计算 MD5/SHA1/SHA256/SHA512/CRC32（5× 文件读取提速）；`verify_signature` 新增 Windows Security Catalog（`WTD_CHOICE_CATALOG` + `CryptCATAdminAcquireContext2("SHA256")` + `hCatAdmin` + 多目录枚举）回退，使 `cmd.exe`/`notepad.exe` 等系统目录签名二进制正确显示 Microsoft 可信签名；文件体检页同步展示 SHA-512。
  - **底层缓存与零空转（`wa-win/src/{sys.rs, fs.rs}`、`wa-app/src/lib.rs`）**：缓存 D3DKMT 函数指针与 `cpu_set_entries`（`OnceLock`）；修正 `read_cpu_sets` 在 `needed == 0` 时返回 `Some(0)`；`graceful_close` 对无可见窗口进程直接终止；`wa-keep-awake` 改为 `Mutex + Condvar`（0% 空闲唤醒）；锁定文件放入回收站失败时自动回退 `schedule_delete_on_reboot`；修复 `uninstall_prepare` 删除开始菜单快捷方式、切换 CWD 到临时目录且仅在目录名含 `winatelier` 时才 `rmdir`，防止误删用户桌面或下载目录。
- **Phase 2 · 规则中心引擎真正执行与进程管理优化（`wa-feature-process` & `wa-ui`）**：
  - **最致命 P0 修复（`wa-feature-process/src/engine.rs`）**：旧版 `EngineRunner::tick()` 顶部在 `cfg.engine_enabled == false` 时直接 `return`，而默认值即 `false` 且旧「自动化总开关」UI 已移除，导致规则中心配置的默认规则与 13 类高级规则 100% 未执行！现改为仅将遗留全局自动化挂钩 `cfg.engine_enabled`，只要存在任一启用的默认进程规则或高级规则（`rules.has_autonomous_rules()`），后台引擎即持续执行并真实生效。
  - **规则引擎可靠性与性能**：修复 `WatchdogAction::Restart` 重启前先终止旧进程并记录错误；消除 `always: true` 失败刷屏日志（`failed_always_logged`）；`InstanceLimit` / `InstanceBalancer` 保护 `pid <= 4` 与自身 PID；防止 `CpuLimitRule` 与 `HardThrottleRule` 互相清除同一 PID 的 Job Object 限流；`launch_command_line` 改用 `.raw_arg()` 保留带空格引号参数；清除 `O(N²)` 存活检查（改 `HashSet<ProcessKey>`）与每 Tick 12 万次空转 `responsiveness_probe_ms()`。
  - **进程详情秒出 & 日志/窗口优化（`wa-feature-process/src/lib.rs`、`wa-ui/src/{main.rs, pages/detail.rs, pages/logs.rs}`）**：`set_detail_target` 选中进程瞬间同步 `query_detail(pid)` 消除 1.2s 等待；`set_notice` 统一落盘会话日志；日志页改为 `Arc<Vec<String>>` 并按 `log_sizes()` 变化触发刷新；窗口缩放改 400ms 防抖且最小化时不覆写；「关闭窗口」异步执行并刷新列表；右键「存为常驻规则」完整保存 7 类可读属性并去重；托盘切换电源计划联动刷新电源页；命令面板全量过滤进程再截取前 50 项。
- **Phase 3 · 卸载器、系统清理、9 大管理器与实用工具修复（`wa-feature-uninstall` & `wa-ui/src/m2/`）**：
  - **注册表清理全面激活 + 5–20× 提速（`clean.rs`、`cleaners.rs`、`leftover.rs`）**：修正 `protect_registry_reason` 对合法窄键（`HKCR\.ext`、`HKCR\<ProgID>\DefaultIcon`、非系统厂商 `HKCU/HKLM\Software\<Vendor>`）的误拦，重新激活 3 个原先被全量拦截的注册表清理扫描器；`scan_registry_categories` 将勾选类别下推至各扫描段，跳过未勾选项实现 5–20× 提速；修正 `leftover.rs` 右键 `shellex` CLSID 查找根键为 `HKCR`；放行 `systemprofile\AppData\Local\CrashDumps`。
  - **浏览器扩展与文件粉碎加固（`managers.rs`、`tools.rs`）**：修正 Opera 扩展目录路径；移除 Firefox 危险的 `p.join("extensions")` 兜底并禁止删除名为 `extensions` 的整个目录；文件粉碎补充 `symlink_metadata` 拒绝符号链接并在 `protect_reason` 前 `canonicalize()`；粉碎失败时保留路径便于重试。
  - **M2 UI 异步化与交互修复（`m2/{mod,programs,cleaners,managers,tools}.rs`）**：卸载向导展示可读日志且卸载程序失败/取消时默认不自动勾选残留删除；清理页新增「全选 / 取消全选」、忙碌时禁止切子标签并在清理后刷新备份列表；将启动项、计划任务、右键菜单、浏览器扩展、备份还原/删除全量迁至 `background_executor` 异步执行；备份页接入搜索过滤；修复程序组件刷新与计划任务中文状态显示；程序刷新时自动清理失效勾选键。
- **Phase 4 · 系统调优与 Defender 真实生效性修复（`wa-feature-tweak` & `wa-ui/src/pages/{tweaks.rs, defender.rs}`）**：
  - **致命 P0 修复（`wa-feature-tweak/src/lib.rs`）**：修正 `ClassicContextMenu` 后置钩子条件反置（`TweakChoice::First` vs `Second`）导致开启 Win11 经典右键菜单后立刻把刚写入的 CLSID 键删掉的 BUG；开启快速启动时自动检查并启用休眠（`powercfg /h on`）。
  - **注册表目标与极性批量修正（`catalog.rs`、`ext_rules.rs`、`sys_actions.rs`、`pages/tweaks.rs`）**：修复 `DisableDeliveryOptimization` 写入正确策略路径 `HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization\DODownloadMode`；补齐 `Widgets` 的 `Dsh\AllowNewsAndInterests`；修正 Dism++ 规则 `dism_016`（`60`）、`dism_024`（`SubscribedContent-338389Enabled=0`）、`dism_032`（`"2147483650"`）、`dism_158`（`HKLM`）、`dism_020`（`Warn` + 现代策略）、`dism_021`（`LowRiskFileTypes`）与 `NetshWfpNetEvents` 退出码校验；修复 `ext_rules` 缺失键默认值判定、原子 temp+rename 写入日志及中途失败自动回滚；修复 Edge Beta/Dev/Canary 官方链接与卸载退出码 `0 | 19 | 3010`、`ClearEventLogs` 零清理如实报错；修复 UI 全部 **18 项反置开关**与 2 项反置危险高亮、统一撤销按真实时间戳选最新、预取数与 RDP 端口保存异步化。
  - **Defender 状态提示如实反馈（`pages/defender.rs`）**：执行后通知严格依据 `manifest.stage` 判定成功/受阻，页面清晰渲染 `removal_error`、失败步骤列表与待重启还原状态。
- **Phase 5 · 电源计划防回退与交互完善（`wa-feature-powersettings/src/service.rs`、`pages/power.rs`、`main.rs`）**：
  - **显式切换防锁回退**：用户主动激活/新建并激活其它电源计划或删除锁定计划时，自动解除冲突的电源锁定，不再被 `wa-power-lock` 在 1.5 秒后静默切回；批量应用失败并自动回滚成功后自动清理过期回滚日志。
  - **交互与异步优化**：切换选中项自动清理过期非法输入标记（防止永久锁死「应用更改」）；双击隐藏复选框回归原态时自动取消挂起；笔记本硬件自动显示 `笔记本自动显示 AC / DC` 提示徽章；`Esc` 关闭枚举下拉框；「取消隐藏全部」与「撤销上次应用」迁至 `background_executor` 异步执行。

---

## 0.0 历史进展：v53-rc 优先级单行弹簧动效统一、规则中心图标与高级规则总览、系统调优秒开、移除 Defender 临时暂停及全量上游逆向对账修复（2026-12-24 21:03）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,313,536 字节**，SHA-256 `a2814795898f34078ecc8d59d1e962efd3581221b96cf138e3e857c92aa84c98`，Built `2026-12-24 21:03:06`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v53-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` 全通过（含 `arch_guard` 4/4）、`cargo build --release --offline --bin winatelier` PASS。
- **1 优先级一横排 + GPU 弹簧动效统一（`main.rs` / `processes.rs` / `icons.rs` / `detail.rs`）**：
  - `DETAIL_W` 扩至 `408px`（窄窗下限 `320px`），`sliding_segmented_toned` 在 `n >= 5` 时自动采用 `11.5px` 紧凑字号与 `2px` 槽内边距；
  - 「内存优先级」与「GPU 优先级」全面改回单行 `sliding_segmented_toned`，与「I/O 优先级」共享同一套 GPU 物理弹簧滑块动效且「低于正常」「高于正常」完整不缩略。
- **2 规则中心重排 + 真实图标 + 高级规则总览（`pages/rules.rs` + 新拆分 `pages/rules_meta.rs`）**：
  - 左侧列表升级为「**已配置规则的进程**（置顶，含未运行进程与规则数徽标）」+「**运行中进程**」，全部显示真实 16×16 `.exe` 图标；
  - 右侧新增「**已配置高级规则总览**」卡片，支持「全部高级规则 / 仅看当前进程」滑动切换，单列表聚合全部 13 类高级规则（图标 + 进程名 + 类别标签 + 自定义参数摘要 + 启停开关 + 删除 + 点击直达该进程与类别）；同时拆分 `rules_meta.rs` 满足 `arch_guard` 2500 行上限。
- **3 系统调优从 2–3 秒白屏优化为首帧秒开（`pages/tweaks.rs` + `wa-feature-tweak/src/sys_actions.rs`）**：
  - **两阶段加载**：进入系统调优或切换常规/Dism++ 注册表项时，仅执行纯本地注册表扫描 `reload_fast_tweaks()`（`< 3ms`），首帧即完整呈现所有常规与扩展调优项，不再等外部进程阻塞；
  - **系统开关探测 4× 提速**：`ReservedStorage` 改为直读 `ReserveManager\ShippedWithReserves`（免 `dism.exe` 1s），`BlockSearchFirewall` 改为直读防火墙规则注册表（免第 2 次 PowerShell 0.8s），VBS/DEP 合并为单次 `bcdedit /enum {current}`，剩余 3 项（`Get-MMAgent` / `bcdedit` / `netsh`）用 `std::thread::scope` 并行执行。
- **4 移除 Defender 临时暂停与提醒 + 严格对照上游逆向文档修复 Defender 与系统调优真实 BUG**：
  - **UI 精简（`pages/defender.rs` / `main.rs`）**：彻底移除「临时暂停防护」卡片与 1.2s Tick 到期提醒逻辑，仅保留「Windows Defender 实时状态（含 WMI 诊断）」与「彻底移除 / 还原 Defender（高危）」。
  - **Defender 状态探测修复（`wa-win/src/defender.rs`）**：修复 `$null` 被 PowerShell `[int][bool]$null` 强转成 `0`（误报「保护已关闭」）的隐患；补齐与上游 Win11轻松设置 一致的 `Get-CimInstance MSFT_MpComputerStatus` → `Get-MpComputerStatus` 双级回退。
  - **Defender 移除策略与服务修复（`wa-feature-defender/src/{removal.rs, backend.rs}`）**：修正 4 处注册表路径/值名错误（移除无效根键 `MAPSReporting`；将 `SubmitSamplesConsent` 与 `DisableBlockAtFirstSeen` 迁至正确子键 `...\Spynet`；修正拼写 `DisableScheduledSignatureUpdateIfOnBattery` → `DisableScheduledSignatureUpdateOnBattery`）；动态枚举每用户服务实例 `webthreatdefusersvc_<LUID>`；计划任务步骤 ID 改为稳定任务名而非循环序号。
  - **系统调优上游对账修复（`wa-win/src/reg.rs` / `wa-feature-tweak/src/{catalog.rs, lib.rs, sys_actions.rs}`）**：
    - 修复 `reg::rename_key` 缺少 `KEY_CREATE_SUB_KEY` 导致 Dism++ 视频/音频预览等重命名项必报 Error 5 的 BUG；
    - 修复 `UacProtection` 误写 `EnableVirtualization=2` / `PromptOnSecureDesktop=2`（Windows 布尔值应为 `1`）导致干净系统始终误报「自定义 UAC」；
    - 修复 `ClassicContextMenu` 恢复 Win11 新右键菜单时遗留空 `InprocServer32` 子键的问题（现完整递归删除两个 CLSID 树）；
    - 修复 `RemoveShortcutArrow` / `RemoveShieldOverlay` 写入类型应为 `REG_EXPAND_SZ`；
    - 为常规调优项补齐应用后立即刷新图标缓存（`refresh_icon_cache`）与通知资源管理器/任务栏（`notify_tray_settings`）；
    - 修复 `probe_service_active` 将「已启用但当前未运行」的自动/手动服务误判为「已禁用」；
    - 修复 `Vbs` 写入 `{default}` 而探测 `{current}` 的不一致，及 `bcdedit` 失败被误报成 VBS 已启用的 BUG；
    - 修复 `BlockSearchFirewall` 在 Win10 22H2 因缺少 `SearchHost.exe` 报错（现同时兼容 `SearchHost.exe` 与 Win10 `SearchApp.exe`）；
    - 修复 `UninstallWebView2` 同步结束 `Widgets.exe` / `WidgetService.exe`（防止 Win11 文件占用）。
  - **已明确记录的上游架构边界（未绕过系统访问控制）**：上游 Win11轻松设置 使用第三方 `MinSudo.exe --TrustedInstaller` 提权并强杀 `MsMpEng.exe`；WinAtelier 遵循安全边界，不打包第三方提权器，仅使用管理员令牌调用受支持 Win32 API 并在 PPL/TrustedInstaller 拒绝时如实报错回滚。

---

## 0.0 历史进展：v52-rc 移除 .DEFAULT 与导出 CSV、高级规则全自定义百分比与时长、CPU 核心统一开关色（2026-12-24 20:38）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,257,216 字节**，SHA-256 `e2aca9c0e53b1343bd61e9ff05d365d872876bd4269a52c2b280f8776df4b78d`，Built `2026-12-24 20:38:45`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT；`APP_VERSION = "v52-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` 全通过（含 `arch_guard`）、`cargo build --release --offline --bin winatelier` PASS。
- **1 移除系统调优「同时应用到新用户 (.DEFAULT)」**：清理 `crates/wa-ui/src/pages/tweaks.rs` 工具栏复选框、`?` 提示与状态位，默认仅作用于当前用户。
- **2 规则中心「高级与限制规则」全面支持自定义百分比、时长与动作（`crates/wa-ui/src/pages/rules.rs` + `main.rs`）**：
  - **CPU 限制器**：自定义触发 CPU 阈值（`1–100%`）、触发持续时长（秒）、限流后 CPU 上限（`1–100%`）、限流持续时长（秒）；
  - **实例均衡**：自定义每实例分配核数与系统保留核数；
  - **启动加速**：自定义目标优先级（高于正常/高/正常）、加速持续时长（秒）及是否期间关闭效能模式；
  - **看门狗**：自定义监控指标（CPU % / 工作集 MB / 线程数）、触发阈值、持续超过时长（秒）、触发动作（降为低于正常/降为空闲/结束进程/重启进程）与恢复后自动撤销等待时长（秒，0=不撤销）；
  - **实例数量限制**：自定义最大同时实例数；
  - 切换类别时自动填充合理初始值，「添加后的效果」实时随输入刷新，并在添加前做合法范围校验。
- **3 CPU 亲和性统一开关色（`crates/wa-ui/src/pages/detail.rs`）**：
  - 物理核心与超线程核心全部统一为「蓝色=已启用、白/底色=未启用」，彻底消除双色歧义；物理核与超线程通过卡片下标（`物理` / `超线程` 或 `大·物理` / `大·超线程` / `小核`）与悬停提示清晰区分。
- **4 移除卸载页面「导出 CSV」按钮（`crates/wa-ui/src/m2/programs.rs`）**：精简已安装程序工具栏，移除按钮与无用导入。

---

## 0.0 历史进展：v51-rc 撤销记录步骤通俗化、禁用态视觉明确、GPU/内存优先级 3 列防截断、进程操作精简与物理/超线程核心区分（2026-12-24 20:28）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,187,072 字节**，SHA-256 `c3be60a2304ab2ad150d25df60e71624a37ec424243f61979962e6ef496cf8c5`，Built `2026-12-24 20:28:37`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT 无动态依赖；`APP_VERSION = "v51-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` 全通过（含 `arch_guard`）、`cargo build --release --offline --bin winatelier` PASS。
- **1 撤销记录通俗化与明确步骤（`crates/wa-ui/src/main.rs`）**：
  - 每条撤销记录清晰标注「**第 N 步**」徽章与白话动作标题（如「修改了 CPU 优先级」「修改了 CPU 可用核心」「修改了磁盘读写（I/O）优先级」「修改了显卡（GPU）优先级」「切换了效能模式」「同步了软核心分配（CPU 核心集）」等）；
  - 将 `AffinityMask` / `CpuSets` 的十六进制位掩码（如 `0xffff` → `0x5555`）翻译为普通用户秒懂的中文描述（如「由『全部核心（共 16 核）』改为『仅物理核心 / 已关超线程（8 核）』」或「指定 4 核（核心 0-3）」），保留每行独立「撤销」按钮。
- **2 全大核 CPU 下「仅小核心」明确呈现不可用态（`crates/wa-ui/src/pages/detail.rs` + `widgets.rs`）**：
  - 升级 `mini_btn` 禁用样式：不可用时呈现明确灰暗凹陷底色 + 低不透明度（`0.62`）+ 默认非手型鼠标指针（`cursor_default`）+ 悬停提示原因（如全大核 CPU 悬停「仅小核心」显示「本机无小核心：当前处理器为全大核架构，没有能效小核心」；无 SMT CPU 悬停「关超线程」亦同步置灰并提示原因）。
- **3 GPU 与内存优先级防截断（`crates/wa-ui/src/pages/detail.rs` + `icons.rs`）**：
  - 将 5 档「内存优先级」与 5 档「GPU 优先级」改为与 CPU 优先级一致的**等宽 3 列两行网格**（第二行空位补 `.flex_1()` 占位），每格约 `96px`，确保「低于正常」「高于正常」在 980px–4K 任意窗宽下零截断；同时收紧 `sliding_segmented_toned` 内边距至 `3px`。
- **4 精简「进程操作」卡片并移除挂起/恢复（`crates/wa-ui/src/pages/detail.rs` + `main.rs`）**：
  - 移除「挂起」与「恢复」（含详情面板与进程右键菜单）；
  - 从右侧「进程操作」中移除「存为常驻规则」与「撤销历史」（撤销历史统一由进程页顶部工具栏入口打开，存为常驻规则保留于进程右键菜单），底部操作栏精简为单行 3 键：`整理内存` / `关闭窗口` / `结束进程`。
- **5 CPU 亲和性物理核心与超线程核心一目了然（`crates/wa-ui/src/pages/detail.rs`）**：
  - 核心网格升级为 4 列高 `36px` 双行卡片（上行核心编号 + 下行角色标签：`物理` / `超线程`；混合架构显示 `大·物理` / `大·超线程` / `小核`）；
  - 选中态区分配色（物理核心深蓝强调色，超线程逻辑核柔和蓝灰配色），网格上方配清晰图例条，且每格悬停均带精确核心拓扑提示。

---

## 0.0 历史进展：v50-rc 悬浮提示防溢出、系统调优选择题/开关分治与极性修正、电源计划 PowerSettingsExplorer 1:1 重构、动效升级与全 7 页深度体检（2026-12-24 19:28）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **21,175,296 字节**，SHA-256 `feca63bf5572028ec53433c73da90732c4f3a46b73668d47abec0d273ffc4450`，Built `2026-12-24 19:28:07`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT 无动态依赖；`APP_VERSION = "v50-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` 全通过（含 `arch_guard`）、`cargo build --release --offline --bin winatelier` PASS。
- **1 修复 `?` 悬浮提示文字溢出（`crates/wa-ui/src/widgets.rs`）**：
  - `HelpTooltipView` 固定容器宽度 `w(px(300.))` 并强制 `.overflow_hidden()` + `.whitespace_normal()` + `line_height(px(19.))`，彻底根治中文长说明在 GPUI tooltip 中横向撑破气泡边框的问题。
- **2 系统调优「开关 vs 选择题」全面分治 + 修正极性反置 + `.DEFAULT` 问号说明（`crates/wa-ui/src/pages/tweaks.rs`）**：
  - 区分「开/关二元项（胶囊开关）」与「A vs B 模式/对齐/样式/策略项（分段选择题 `sliding_segmented_toned`）」：
    - 核心调优项将 `CenterTaskbarIcons`（居中/靠左）、`LaunchThisPc`（此电脑/主页）、`ClassicContextMenu`（经典/新版）、`AlwaysShowIcons`、`ShowFullPathTitle`、`SecondsInTrayClock`、`LongUpdatePause`、`DisableDeliveryOptimization`、`BlockFeatureUpdates`、`KeepCpuMitigations`、`MemoryIntegrity`、`SmartAppControl` 全部改为直观分段选择题；
    - Dism++ / Win11 轻松设置扩展规则将 `win10_explorer_style`、`dism_005_auto_tray`、`dism_008_small_taskbar_icons`、`dism_048_ribbon_minimized`、`dism_050_separate_process`、`dism_062_classic_volume`、`dism_118_pinyin_default_en`、`dism_121_bopomofo_mode`、`dism_152_vhd_expand`、`dism_153_bsod_autoreboot`、`dism_163_portable_os` 全部改为分段选择题；
    - 系统级开关将 `Bbr2`（BBR2/默认 CUBIC）、`Vbs`、`Dep` 改为分段选择题；
  - 新增 `ext_first_is_on(id)` 显式映射，修正防火墙、SmartScreen、透明效果、锁定任务栏、自动播放、GameDVR 等原先第一档为「关闭/禁用」却误显示为开启的开关极性反置 BUG；
  - 在「同时应用到新用户 (.DEFAULT)」旁新增 `?` 悬浮说明气泡；
  - 新增 `sync_inputs_needed` 标记，使异步加载后的 MMAgent 预取数与 RDP 端口输入框自动回显真实系统值（不再停在空框）。
- **3 电源计划 1:1 PowerSettingsExplorer 重构（`crates/wa-ui/src/pages/power.rs` + `crates/wa-ui/src/main.rs`）**：
  - 左侧列表改为按 **可折叠子组标题行（`PowerListRow::Subgroup`）** 分组，每条子设置行（`PowerListRow::Setting`）不再重复标注所属子组名，保留原版枚举顺序与双击直达注册表；
  - 右侧面板重构为 PowerSettingsExplorer 风格的**电源计划配置表（`电源计划 | AC (接通电源) | DC (使用电池) | 操作`）**：
    - 范围型设置提供**真实可编辑数值 `Input` 输入框**（`sync_power_range_inputs` 按当前选中项同步真实 AC/DC 数值，实时用 `pending_value_valid` 校验最小/最大/步进，非法输入红色边框告警并阻止应用）；
    - 枚举型设置改为紧凑下拉选择器，展示精确 `PossibleValue::option_label()`；
    - 保留「经典选项（`open_powercfg_editor`）」「新建计划」「注册表」「取消隐藏全部」「撤销上次应用」「应用更改」并继续遵循无刷新/无 XML/无保存脚本约束。
- **4 动效升级（`crates/wa-ui/src/icons.rs`）**：
  - 将全站使用的 `sliding_segmented_toned` 升级为 **GPU 物理弹簧滑动指示胶囊**（`with_spring` 插值 `left: relative(idx / n)`，收敛后 0% 空闲 CPU），与顶栏分段页签动效完全统一。
- **5 全 7 页深度排查并修复的隐藏/恶性 BUG（`main.rs` / `m2/programs.rs` / `m2/managers.rs`）**：
  - **卸载向导残留规则失效（`m2/programs.rs`）**：原先硬编码空 `LeftoverRuleSet { apps: Vec::new() }`，现改为读取 `DataPaths::rules().join("leftovers.json")`（不存在时回退空集）并移除 `link_row` 里的 `.unwrap()`；
  - **系统管理器耗时操作阻塞 UI 线程（`m2/managers.rs`）**：将 `reset_store_app` / `remove_store_app` / `start_service` / `stop_service` / `set_service_start_type` / `delete_service` / `uninstall_windows_update` 全部迁至 `cx.background_executor().spawn(...)` 异步执行，避免点击卸载更新/商店应用/启停服务时界面假死；
  - **9 大系统管理器标签窄窗裁切（`m2/managers.rs`）**：改为自动换行响应胶囊栏（`flex_wrap`），980px 最小窗宽下 9 个标签 100% 完整可点；
  - **「跟随系统」主题动态切换缺失（`main.rs`）**：在 `Render::render` 检测 `window.appearance()`，Windows 系统切浅/深色时实时同步 Prism 色板与 `gpui-component::Theme`；
  - **Defender 暂停到期提醒未触发（`main.rs`）**：在既有 1.2s Tick 中接入 `DefenderService::fire_due_reminder(now_epoch)`，暂停计时到期时自动弹出 Notice 提醒用户重新开启实时保护。
- **验证边界**：本轮通过 `cargo fmt`、`cargo clippy -D warnings`（0 警告）、全量 `cargo test`（含 `arch_guard`）、`cargo build --release`、Windows SDK `mt.exe` 清单合并与 PE 指纹核验；实机视觉交互待用户启动便携版验收。

---

## 0.0 历史进展：v49-rc 全量 7 页与 Prism 动效/布局严格复刻迁移至 GPUI（2026-12-24 18:47）

- **交付指纹（dist & target）**：`dist\WinAtelier-Portable\winatelier.exe` = **20,974,592 字节**，SHA-256 `4e56aee06675df40dbe3ca4f0a75dcf01798e3e5c7398071a7987660195e1832`，Built `2026-12-24 19:13:23`；`RTSSHooksCompatibility=True`、`requireAdministrator=True`、`CommonControlsV6=True`、`SegmentHeap=True`、静态 CRT 无动态依赖；`APP_VERSION = "v49-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` 全通过（含 `arch_guard` 全部架构红线测试）、`cargo build --release --offline --bin winatelier` PASS。
- **架构切换与零重复复用**：
  - `crates/wa-ui` 从 `iced 0.14` 切换至 `gpui-kit = "1.1.0"`（`gpui 0.3` + `gpui-component 1.1` + DirectWrite + D3D11），移除根 `Cargo.toml` 中已废弃的 iced 补丁与临时 `experiments/wa-ui-gpui/` 目录；
  - 11 个后端 crate（`wa-app` / `wa-core` / `wa-win` / `wa-engine` / 5 个 feature crate）**零修改、100% 复用**，所有功能直连原有后端逻辑；
  - `crates/wa-ui/build.rs` 仅通过 `winatelier.rc` 嵌入 `winatelier.ico`（资源 #1），避免与 `gpui` 自带清单在 `CVTRES` 碰撞；Release 阶段使用 Windows SDK `mt.exe` 将 `assets/winatelier.manifest`（`requireAdministrator` + DPI 感知）合并至资源 #1，并保留 `/EXPORT:RTSSHooksCompatibility,DATA`。
- **视觉与动效 1:1 复刻（`theme.rs` / `icons.rs` / `widgets.rs` / `main.rs`）**：
  - 精确保留 Prism 浅/深双色板（`#eaeef5`/`#ffffff`/`#0a7aff` 与 `#0a0d13`/`#131923`/`#4da3ff`）并同步至 `gpui-component::Theme` 与 DirectWrite `Microsoft YaHei UI`；
  - 无边框自定义标题栏（`46px`，嵌入式液态玻璃 `winatelier-256.png` 图标、拖拽/双击最大化、最小化/最大化/关闭三键）、`188px` 四组可折叠侧边栏（含 `Ctrl+K` 快捷搜索入口 + 物理弹簧滑块 `nav_rail`）、工作台切页动效（`200ms` 三次缓出 `8px` 上滑 + 顶部 `2px` 强调色流光条，收敛后 0% 空闲 CPU）、胶囊开关（`44×24px` 弹簧滑块、无外框矩形悬停）、滑动分段标签/选择器（`sliding_tabs` / `sliding_segmented_toned`）、平滑指标条（`meter`）、扫描雷达脉冲动效（`scan_radar`）；
  - 保留单实例互斥、窗口宽高持久化（`980..=3840` × `640..=2160`）、托盘极简右键菜单（打开 / 整理内存 / 电源计划子菜单 / 退出）、隐藏/最小化自动 `trim_self_working_set()` 并暂停进程页刷新、撤销历史弹窗、全局 `Ctrl+K` 命令面板与浮动右键菜单。
- **7 大页面 100% 功能迁移**：
  1. **进程管理（`pages/processes.rs` + `pages/detail.rs` + `process_model.rs`）**：4 张响应式 KPI 卡片、分组/平铺、多选批量栏、可排序列头、虚拟化 `uniform_list` 三分区列表（应用/后台/Windows 进程，真实 `.exe` BGRA 图标缓存）、11 项右键菜单、`372px` 右侧详情面板（6 档 CPU 优先级、即勾即生效 CPU 亲和性含大/小核/关超线程/同步核心集、I/O/内存/GPU 优先级、Win11 效能模式、线程动态提升、悬浮 `?` 帮助气泡、挂起/恢复/整理内存/关闭/结束/存规则/撤销历史）；
  2. **卸载与系统清理（`m2/{mod.rs, programs.rs, cleaners.rs, managers.rs, tools.rs}`）**：已安装程序虚拟化列表（真实图标、多选批量、主列表/组件/全部、导出 CSV、右键菜单、v46 底部详情卡含安装位置/注册表/官网超链接）、完整卸载与残留清理向导弹窗、系统清理（Windows 17 项 + 15+2 真实浏览器图标缓存 + 16 项 HiBit 注册表清理 + 持久记忆备份/回收站开关 + `scan_radar` 扫描动效）、9 大系统管理器（商店应用/程序组件/启动项/系统服务/计划任务/右键菜单/系统更新/浏览器扩展/清理备份）、实用工具（哈希签名校验 + 多轮安全粉碎，均带系统文件选择器）；
  3. **系统调优与 Defender（`pages/tweaks.rs` + `pages/defender.rs`）**：6 大场景合一、统一搜索、`.DEFAULT` 同步、统一一键还原、全部二元项胶囊开关 + 3–4 档分段器、14 项系统/服务开关、MMAgent/RDP 数值设置、Edge & WebView2 管理、5 项维护操作、硬件/系统概览、16 项快捷工具、完整 Defender 状态/临时暂停/高危两阶段移除与还原；
  4. **电源计划（`pages/power.rs`）**：完整 PowerSettingsExplorer 枚举顺序虚拟化表、双击直接定位注册表、笔记本自动显示 AC/DC 并附说明 + 手动切换、隐藏/取消隐藏全部、自定义计划新建/切换/锁定/删除、枚举与范围编辑、事务应用与回滚；
  5. **规则中心（`pages/rules.rs`）**：左侧运行中进程选择器 + 右上按进程基础属性配置与已配置规则启停/删除 + 右下 3 组 13 类高级规则卡片、`?` 帮助、实时效果预览与本类规则合并列表；
  6. **日志（`pages/logs.rs`）**：本次/上次会话切换、虚拟化彩色日志列表、导出日志；
  7. **设置（`pages/settings.rs`）**：常规与外观（跟随系统/浅/深色、中英切换、托盘、开机自启）、配置档案（保存/应用/删除）、数据与关于（打开目录、回滚数、两步卸载确认、GPUI 版本标识）。
- **验证边界**：本轮通过全量编译、0 警告 Clippy、全量单元测试与架构守卫、PE 导出/清单/静态 CRT 校验；待用户退出旧版 `winatelier.exe` 并部署后进行实机 GUI 交互验收。

---

## 0.0 历史进展：v48-rc 系统调优胶囊开关改造 + 按钮对比度修复 + GPUI Kit / DirectWrite 预览版交付（2026-12-24 18:06）

- **主版交付指纹（v48-rc）**：`dist\WinAtelier-Portable\winatelier.exe` = **12,197,376 字节**，SHA-256 `22cd651a84e2a87e2b394a78f4df5e0e39778432492a043aa3a71818aadb9b38`，Built `2026-12-24 17:55:16`；`data\` 0 项；`BUILD-INFO.txt` UTF-8 BOM + CRLF；`RTSSHooksCompatibility` 导出存在；`APP_VERSION = "v48-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline`（208 passed / 0 failed / 1 ignored，含 `arch_guard`）PASS、`cargo build --release --offline --bin winatelier` PASS。
- **1 修复浅色主题禁用按钮「白字撞浅底」不可见缺陷（`crates/wa-ui/src/{theme.rs, widgets.rs}`）**：
  - `primary_button(Disabled)` 补齐可见边框色；
  - `widgets::action_button` 禁用态文字改为 `pal.text_muted`，解决此前禁用态用 `#ffffff` 画在 `#f1f4f9` 浅灰底上几乎看不见字的问题。
- **2 系统调优全部二元项升级为胶囊开关（`crates/wa-ui/src/{widgets.rs, pages/tweaks.rs, pages/tweaks_ext.rs}`）**：
  - 新增标准复合控件 `widgets::switch_control_with_state`（右侧状态胶囊 + Canvas 动画胶囊开关 `icons::switch_toggle`），浅/深色下边界清晰、状态一目了然；
  - 系统调优全部二元条目（核心调优项、2 档 Dism++/Win11轻松设置规则、14 项系统与高频服务开关）统一改为 `switch_control_with_state`；3–4 档多选项（如 4 档 UAC、3 档任务栏合并）保持 `icons::sliding_segmented_toned` 分段滑动选择器；
  - 同步更新 `docs/UI-规范与设计检查清单.md` 以反映最新控件约束。
- **3 交付 GPUI Kit (`gpui-kit 1.1.0`) 独立预览版（`experiments/wa-ui-gpui/` → `dist\WinAtelier-GPUI-Preview\winatelier-gpui.exe`）**：
  - **目的**：按用户选择的方案 A，在不动主版的前提下，提供基于 **Windows 原生 DirectWrite 字体渲染 + D3D11 120Hz GPU 合成 + shadcn 风格组件库（`Switch` / `TabBar::segmented()` / `Input` / `Progress` / `Tag`）** 的真机对比原型，彻底从底层验证解决 `iced`/`swash` 无 TrueType hinting 导致中文笔画偏细发虚的问题，同时对比实机内存与流畅度。
  - **后端零重复复用**：直接依赖 `wa-app` 与 `wa-core`（共享同一份 `data\rules.json`、系统调优、Dism++ 扩展规则、快捷工具、进程管理与电源计划后端），验证了 11 个后端 crate（42,577 行）与 UI 层的完全解耦。
  - **独立子工作区隔离**：`experiments/wa-ui-gpui/Cargo.toml` 声明独立 `[workspace]`，不修改主项目 `Cargo.lock`，主工作区 `--offline` 构建与单测零受影响。
  - **预览版指纹**：`dist\WinAtelier-GPUI-Preview\winatelier-gpui.exe` = **16,089,088 字节**，SHA-256 `117f628f1a8157376ca368dea76e8ead097f9c627483ae94700693db52d2dc86`，Built `2026-12-24 18:05:22`，`BUILD-INFO.txt` UTF-8 BOM + CRLF；支持浅/深色切换、`Microsoft YaHei UI` DirectWrite 渲染、进程管理实时刷新与优先级切换、系统调优 5 页签原生开关/分段器/搜索/`.DEFAULT` 同步/一键还原、规则中心只读一览与电源计划切换。
- **验证边界**：两版均已通过编译（主版另通过 fmt/clippy/208 项单测与 arch_guard），本轮未启动 GUI/未截图/未做实机写入；待用户并行启动两版验收后，决定后续是否全量迁移至 GPUI Kit（若确认迁移，可复用现有全部后端 crate，仅重写 `wa-ui` 页面层）。

---

## 0.0 历史进展：v47-rc 效能横幅与全局调度移除、HiBit 清理核心严格对齐、系统调优 6 大场景合一与全量补齐（2026-12-24 17:06）

- **交付指纹**：`dist\WinAtelier-Portable\winatelier.exe` = **12,196,864 字节**，SHA-256 `74934ff74459ade5a3bf2ec6663cf8c15da2519aea7c8351e8f456b4f722e557`，Built `2026-12-24 17:04:59`；`data\` 0 项；`BUILD-INFO.txt` UTF-8 BOM + CRLF；`RTSSHooksCompatibility` 导出存在；`APP_VERSION = "v47-rc"`。门禁：`cargo fmt --all -- --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline`（含新增 `arch_guard` 守卫）PASS、`cargo build --release --offline --bin winatelier` PASS。
- **1 移除进程页顶部效能模式提示横幅（`main.rs` / `arch_guard.rs`）**：删除 `eco_fallback_banner`，不再在进程管理顶部显示 EcoQoS 警告条（仅保留右侧详情 `?` 说明与日志诊断），并在 `arch_guard.rs` 锁死防回流。
- **2 彻底移除「全局调度」板块 + 规则引擎自动常驻（`wa-app/src/engine.rs` / `main.rs` / `pages/rules.rs` / 删除 `automations.rs` & `chart.rs`）**：
  - 删除工具栏「全局调度」按钮、`global_scheduler_modal` 弹窗、`pages/automations.rs` 与 `chart.rs`；
  - `engine_loop` 改为只要规则中心存在任意规则（`rules.has_autonomous_rules()`）即自动常驻轮询执行，无规则时阻塞在 `rx.recv()`（0% CPU）；
  - 规则中心移除依赖全局调度的 6 个无效类别，精简为 3 组 13 类有效高级规则（`advanced_rule_groups_cover_all_13_categories_once`）。
- **3 垃圾清理去时效 + 垃圾与注册表扫描核心严格对齐 HiBit（`wa-core/src/m2.rs` / `wa-feature-uninstall/src/{cleaners.rs, clean.rs}` / `m2/{mod.rs, cleaners_view.rs}`）**：
  - **垃圾清理**：移除 `TempFiles` / `OldPrefetch` / `MemoryDumps` / `ObsoleteInstaller` 全部时效门槛（`min_age_hours = 0`，扫到即清）；补齐 `ObsoleteInstaller` 真实 MSI/MSP `LocalPackage` 注册表引用比对（只清孤儿安装包）；修复 `thumbcachetodelete` 拼写缺陷；`protect_reason` 放行 `System32\LogFiles` / `WDI` / `sru` / `WinSxS\ManifestCache` 四处安全日志与缓存子目录；删完垃圾文件后自动回收空缓存子目录；扫描浏览器缓存前检测运行中的浏览器并提示。
  - **注册表清理**：移除 `SharedDLLs` / `MuiCache` / `AppCompat` / `FirewallRules` / `HistoryList` / `FileTypes` / `HelpFiles` / `Fonts` / `ActiveX/COM` / `ContextMenu` / `IFEO` 全部 `.take(...)` 硬截断上限；修复「声音和事件」扫错根键（改为 `HKCU\AppEvents\Schemes\Apps`）；ActiveX/COM 补齐 `WOW6432Node\CLSID`、`TypeLib`、`Interface`、`AppID` 及无效 GUID 引用检查；文件类型补齐 ProgID 的 `shell\<verb>\command` 与 `DefaultIcon` 缺失检查；启动项补齐 `WOW6432Node` 全分支、`HKU\.DEFAULT` 与空值检测；补齐 `HKCU\Software` 空注册表键（`EmptyRegkey`）检测。
- **4 系统调优 6 大场景合一 + 补齐全部 Win11轻松设置 & Dism++ 遗漏（`wa-feature-tweak/src/{sys_actions.rs, ext_rules.rs, catalog.rs, lib.rs}` / `wa-ui/src/pages/{tweaks.rs, tweaks_ext.rs, defender.rs}`）**：
  - 将原 4 个割裂页签重构为 **6 大功能场景页签**：`系统与安全` / `资源管理器与任务栏` / `隐私与更新` / `应用与体验` / `Edge 与系统工具` / `Defender 防护`，并支持跨全部来源的统一搜索与统一「一键还原」；
  - 补齐 Win11轻松设置 遗漏项：**4 个高频服务快捷开关**（`PcaSvc` / `DPS` / `SysMain` 联动 MMAgent / `WSearch`）、**MMAgent 只读「应用启动预取」状态**、**Edge 与 WebView2 管理**（禁止自动更新、四通道与 WebView2 强确认卸载、微软官方 HTTPS 安装/修复）、**清除系统事件日志**（`wevtutil` 二次确认）、**本机硬件与系统信息概览**（OS/CPU/内存条/显卡驱动/物理磁盘/显示器，异步采集无轮询）；
  - 补齐 Dism++ 差细节：**4 档完整 UAC**（`dism_017_uac_level`，UI 隐藏旧 2 档 UAC 防重复）、**「同时应用到新用户（HKU\.DEFAULT）」**勾选开关及原子双写回滚；
  - 对齐原版表述习惯：`catalog.rs` 全面改为 `Win11轻松设置` & `Dism++` 的直白熟悉中文表述（如「去除快捷方式小箭头」「禁用 Win11 新右键菜单」「Windows 更新（暂停至 2042）」「禁止使用 OneDrive」等），保留成对/多档分段控件与一键回滚。
- **验证边界**：本轮未启动 GUI/未截图/未做实机写入（仅通过源码走查、全量单元测试、架构守卫测试与 release 编译校验）；实机视觉与写入行为待用户启动便携版验收。

---

## 0.0 历史进展：v46-rc 工作台去 M1–M4 标识、卸载详情图标/超链接卡片、系统清理重排与真实浏览器图标（2026-12-22 13:47）

> 详版见 [v46-rc 交接附录：工作台改名与卸载详情及系统清理重排](v46-rc-交接附录-工作台改名与卸载详情及系统清理重排.md)。**未 commit/push；用户尚未说「通过」。**

- **触发**：用户提出三项：1）移除工作台的 M1–M4 名称；2）卸载页面选中程序后的底部详情重排，显示软件图标、安装位置、注册表项、网站等（可点击超链接），并移除隐藏与仅扫描残留；3）系统清理页面优化排版布局，Web 浏览器卡片使用对应真实浏览器图标而非代码绘图。
- **侧边栏去 M 标识（`main.rs` / `tweaks_ext.rs` / `m2/mod.rs`）**：`nav_item` 删除 badge 参数与徽标块，侧边栏 7 项不再显示 M1/M2/M3/M4；扩展调优说明去掉 M2/M4 字样；会话日志分类 `"M2"`→`"卸载清理"`、`"M2清理"`→`"清理"`。
- **卸载详情卡片（`m2/mod.rs` / `m2/list.rs`）**：`M2State::view(page_w)` / `view_programs(page_w)` / `detail_view(page_w)` 按页面宽度布局；左侧 40×40 圆角图标底座显示真实软件图标（`list::app_icon_handle` 读取后台预热句柄，缺失用占位图标）；标题行软件名 + 位数胶囊 + 版本/发布者均用 `fit_text` 截断；新增三行超链接字段「安装位置 / 注册表项 / 官方网站」，强调色文字 + `↗`，点击分别打开目录（`OpenFolder`）、注册表（`OpenRegistry`）、官网（`OpenUrl`，无协议自动补 `https://`）；空值显示「未记录/未提供」；移除底栏「仅扫描残留」「隐藏/取消隐藏」按钮（右键菜单辅助项与「组件/隐藏」筛选保留）。
- **系统清理排版（`m2/cleaners_view.rs`）**：工具栏改为两行（标题+精简说明+已选胶囊 / 次级选择按钮+右侧主按钮）；卡片网格按 `cleanup_grid_cols(page_w)` 自适应 1–3 列（980px 最小窗口 3 列）；取消固定 54px 高度，改为自适应换行的 40px 卡片；选中项用 `accent_tint` 浅底 + 强调色描边 + 半粗字，分组标题显示组内已选/总数；浏览器卡片使用简洁品牌名；页尾长段说明拆为「清理说明」内嵌卡片中的项目符号短句。
- **真实浏览器图标（`wa-feature-uninstall/cleaners.rs` / `m2/cleaner_icons.rs` / `m2/list.rs` / `icons.rs`）**：新增 `browser_exe_tails/candidates` 与 `browser_icon_rgba(cat)`，覆盖 IE、旧 Edge、Edge、Chrome、Firefox、Opera、Opera GX、UC、Yandex、Vivaldi、Brave、Comodo Dragon、Cent、360、Waterfox、Floorp、其他 Chromium，共 17 类；后台线程 `wa-m2-browser-icons` 在进入清理页时预热 32×32 真实 `.exe` 图标（全局原始 RGBA 缓存 + thread_local `image::Handle` 缓存，完成后发送 `IconsReady` 重绘）；未安装浏览器回退 `Glyph::Browser` 中性地球字符（E774）。新增测试 `browser_categories_have_real_exe_icon_candidates` 与 `cleaner_grid_adapts_to_window_width_and_labels_cover_all_categories`。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **208 passed / 1 ignored / 0 failed**（v45 206，+2 测试）；`cargo build --release --offline --bin winatelier` PASS。
- **指纹与部署**：`target\release\winatelier.exe` = **12,186,624 字节**，SHA-256 `41e73755df35bba970617d3020c5112ad213982552fc71b0d344548625363091`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA7A350` 值 0）；`APP_VERSION = "v46-rc"`。应用未运行时执行 `python .work/finalize_v46.py` 覆盖 `dist\WinAtelier-Portable\winatelier.exe`（同尺寸同 SHA-256，Built `2026-12-22 13:47:23`），`data\` 清空 0 项，`BUILD-INFO.txt` 为 v46-rc（UTF-8 BOM + CRLF）。
- **验证边界**：未启动 GUI/未截图/未注入键鼠；由源码走查、编译与单测校验。实测本机存在 Chrome 与 IE 可执行文件，安装后显示真实品牌图标；未安装的浏览器卡片显示中性地球图标占位。已知保留：右键菜单仍含「仅扫描残留项 / 从主列表隐藏」与「组件/隐藏」筛选模式。

---

## 0.0 历史进展：v45-rc 规则中心高级规则分组重排、问号说明、添加预览与本类规则合并（2026-12-22 13:29）

> 详版见 [v45-rc 交接附录：高级规则分组帮助说明与预览](v45-rc-交接附录-高级规则分组帮助说明与预览.md)。**未 commit/push；用户尚未说「通过」。**

- **触发**：用户反馈「规则中心下的高级与限制规则这个排序我怎么没有看懂怎么用？选择对应的按钮然后下面是什么添加规则，也没有讲清楚是什么意思和问号注释？」；说明方案后用户说「改出来我看看」。
- **分组重排（`rules.rs`）**：19 类按用途分 4 组（资源限制与调度 6 / 运行与系统联动 6 / 拦截与放行 2 / 排除名单 5）；分组标签显示各组规则数，点击切到该组首个类别；当前组类别以两列卡片显示「名称 + 数量 + 一句话说明」，选中高亮。
- **`?` 说明**：新增 `help_badge`（iced tooltip）；「高级与限制规则」总说明、选中类别完整帮助（`adv_help` = 类别描述 + `adv_tip` 适用场景/参数/预设）、进程匹配模式、启动命令行、电源计划、最大实例数与「本类现有规则」均带 `?`；全部 19 类补齐中英文短说明与帮助。
- **添加预览与动态按钮**：新增「添加后的效果」只读框（`rule_preview()` 随模式/命令行/实例数/节流档位/防睡眠开关实时生成中英文结果）；按钮按类别显示「添加CPU 限制器规则」等；固定预设类别在帮助与预览中写明全部预设数值；移除「禁止进程」无作用的“备注（可选）”输入（`needs_aux` 不再含 Disallowed）。
- **合并列表与启停**：编辑器与「本类现有规则」合并为同一张卡片；有 `enabled` 字段的类别显示开关（新增 `Message::ToggleRuleEnabled(u64)` / `App::toggle_rule_enabled`，切换后保存 `rules.json` 并提示「已启用/已停用规则 #id」），全部类别保留删除；纯字符串名单类无开关。`已配置进程规则` 卡片移至 `进程规则配置` 正下方，上半区按进程配置基础属性、下半区按类别添加高级规则。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **206 passed / 1 ignored / 0 failed**（v44 205，+1：`advanced_rule_groups_cover_all_19_categories_once`）；`cargo build --release --offline --bin winatelier` PASS。
- **指纹与部署**：`target\release\winatelier.exe` = **12,169,728 字节**，SHA-256 `8b5abe63c0c8394cdf462c26f89d89eb0e4fd767c7151a9fbc4f0cb873479cb6`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA75990` 值 0）；`APP_VERSION = "v45-rc"`。应用未运行时执行 `python .work/finalize_v45.py` 覆盖 `dist\WinAtelier-Portable\winatelier.exe`（同尺寸同 SHA-256，Built `2026-12-22 13:29:48`），`data\` 清空 0 项，`BUILD-INFO.txt` 为 v45-rc（UTF-8 BOM + CRLF）。
- **验证边界**：未启动 GUI/未截图/未注入键鼠；由代码走查、编译与单测校验。已知未做：CPU 限制器/实例均衡/启动加速/看门狗的阈值/时长/动作仍为固定预设；纯名单类规则无启停位。

---

## 0.1 历史进展：v44-rc 回退 v43 应用分组排版，恢复 v42 分组 / 平铺视图（2026-12-22 13:19）

> 详版见 [v44-rc 交接附录：回退 v43 分组恢复 v42 排版](v44-rc-交接附录-回退v43分组恢复v42排版.md)。**未 commit/push；用户尚未说「通过」。**

- **触发**：用户反馈 v43「这版改的并不好，还不如回退没改之前」。
- **回退**：撤回 v43 全部改动——`wa-win` 移除 `GetApplicationUserModelId`/`app_id` 与 `Win32_Storage_Packaging_Appx` 特性；`wa-core::ProcessRow` 移除 `parent_pid`/`app_id`；`wa-feature-process` 不再上送；`plist.rs` 删除应用树/AUMID 聚合、分区折叠、子进程缩进与 `all_group_keys()`，恢复 `build_display_items(rows, window_pids, grouped_view, expanded_groups, sort_col, sort_asc)` 与三桶内同名折叠（key = 小写 exe 名）/平铺、不可点击的 `Section { cat, count }`、Group PID 列「—」；`main.rs` 恢复 `grouped_view` 默认 true、`ToggleGroupedView` 与工具栏「分组 / 平铺」78px 按钮，移除 `ToggleSection`/`ToggleCollapseAll`/`collapsed_sections`/`all_collapsed`。
- **保留**：v39–v42 全部修复（EcoQoS 如实探测/提示、后台进程末尾行稳定、右侧详情溢出修复/文案精简、分段标签自适应）。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **205 passed / 1 ignored / 0 failed**（回到 v42 数量）；`cargo build --release --offline --bin winatelier` PASS。
- **指纹与部署**：`target\release\winatelier.exe` = **12,137,472 字节**，SHA-256 `d04f61adff7aeee3066cb3152820dc060a860e4983fd948e0a74daaa458f126a`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA70990` 值 0）；`APP_VERSION = "v44-rc"`。应用未运行时执行 `python .work/finalize_v44.py` 覆盖 `dist\WinAtelier-Portable\winatelier.exe`（同尺寸同 SHA-256，Built `2026-12-22 13:19:36`），`data\` 清空 0 项，`BUILD-INFO.txt` 为 v44-rc（UTF-8 BOM + CRLF）。
- **验证边界**：未启动 GUI/未截图/未注入键鼠；行为由单元测试与构建校验，实机视觉待用户启动确认。

---

## 0.2 历史进展：v43-rc（已撤回）应用进程树分组与分区折叠排版（2026-12-22 13:13）

> 详版见 [v43-rc 交接附录：应用进程树分组与折叠排版](v43-rc-交接附录-应用进程树分组与折叠排版.md)。**未 commit/push；用户尚未说「通过」。**

- **触发**：用户先问「任务管理器应用列表里一个应用有多个进程可展开，软件内应用列表只有一个、其余都在后台进程，为什么」；解释当前按单 PID 窗口判定、缺父子进程/AUMID 聚合后，用户说「那你做我看看」。
- **数据层**：`wa-win` `WinProcess` 新增 `app_id`，用 `GetApplicationUserModelId` 读取（新增 windows-sys `Win32_Storage_Packaging_Appx` 特性；`parent_pid` 原已有）；`wa-core::ProcessRow` 新增 `parent_pid`、`app_id`，`wa-feature-process` 刷新时上送。
- **分组模型（`plist.rs`）**：抽出 `process_is_system()`；应用组以 `visible_window_pids` 为根，按 `parent_pid` + `created` FILETIME（过滤 PID 复用）做 DFS 收集后代，跳过归类 System 的系统进程及其子树；打包 AUMID（`PackageFamily!AppId`）额外吸收未归属同 AUMID 进程，普通显式 AUMID（如 Chrome）不跨树合并；孤儿/托盘无窗口进程留后台。多进程应用产出 `DisplayItem::Group { is_app: true, key: "app:{pid}:{created}", first_key=根进程, PID列显示根PID, 聚合CPU/磁盘/内存 }`，单进程应用为普通行；后台/系统按 exe 名分组（key `bg:`/`sys:`）；组按聚合计值排序，组内同列排序；`all_group_keys()` 支撑全部展开；搜索非空时切换 `flat` 平铺命中行（含子进程）。
- **交互（`plist.rs`/`main.rs`）**：分区标题带箭头可折叠，显示 `应用 (3 个 · 5 进程)` / `后台进程 (9 组 · 18 进程)`；默认收起 Windows 进程分区、各应用/后台组默认折叠；移除「分组/平铺」开关（删除 `grouped_view`/`ToggleGroupedView`），工具栏改为「全部折叠 / 全部展开」（`ToggleCollapseAll`、`ToggleSection`）。展开后子进程缩进 16px 带左侧引导线。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **209 passed / 1 ignored / 0 failed**（v42 205，+4：应用树吸收与孤儿、AUMID 打包/非打包、分区折叠、搜索平铺）；`cargo build --release --offline --bin winatelier` PASS。
- **指纹与部署**：`target\release\winatelier.exe` = **12,171,776 字节**，SHA-256 `c73b857b523071337e568d02fd5d3e8367cb093e2fae21509d4b622d7d8d2f77`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA78990` 值 0）；`APP_VERSION = "v43-rc"`。应用未运行时执行 `python .work/finalize_v43.py` 覆盖 `dist\WinAtelier-Portable\winatelier.exe`（同尺寸同 SHA-256，Built `2026-12-22 13:13:19`），`data\` 清空 0 项，`BUILD-INFO.txt` 为 v43-rc（UTF-8 BOM + CRLF）。
- **验证边界与已知限制**：未启动 GUI/未截图/未注入键鼠；分组、孤儿、AUMID、折叠、搜索平铺由单元测试覆盖，实机视觉交互待用户按附录 §5 验收。已知限制：若 UWP 窗口由 `ApplicationFrameHost.exe` 持有而真实应用进程不是其树后代，当前会显示为 ApplicationFrameHost 应用、应用进程留后台；需窗口级 AUMID/PackageFamily 映射才能彻底对齐，本轮未做。

---

## 0.3 历史进展：v42-rc 高级调优分段选项标签截断修复（2026-12-22 13:00）

> 详版见 [v42-rc 交接附录：高级调优分段标签截断修复](v42-rc-交接附录-高级调优分段标签截断修复.md)。**未 commit/push；用户尚未说「通过」。**

- **触发**：用户反馈「选中进程后右侧的低于正常高于正常这些选项显示不完全，有一部分没有显示出来」。
- **根因**：右侧详情「高级调优」卡片的两组 5 档紧凑分段（内存优先级：最低/低/中/低于正常/正常；GPU 优先级：空闲/低于正常/正常/高于正常/高）由 `compact_cell` 以 13.0px 绘制；372px 面板下每格 58.4px、可用宽度 `avail=54.4px`，而 `fit_text` 按 1.05em 预算 4 个汉字需 `4×13.65=54.6px` 超出 0.2px，于是「低于正常」「高于正常」被截成「低于…」「高于…」；窗口缩窄（详情面板最小 286px、每格约 41px）时截得更短。雅黑 13px 实测 4 汉字 52px，但保守预算先触发截断。顶部 CPU 优先级 6 档 3×2 网格（格子 98px）不受影响。
- **修复**：`plist.rs` 新增 `fit_width()`（与 `fit_text` 同一权重）；`detail.rs` 新增 `compact_cols()`/`compact_track_h()`，按当前宽度与最宽选项标签自动决定列/行数（默认 340px 画布仍单行 5 格，窄面板自动 3+2 / 2+2+1 行），`compact_cell` 与 `fit_text` 统一用 `COMPACT_CELL_TEXT_SIZE=12.5`；`layout` 记录 `adv_io_track_h/adv_mem_track_h/adv_gpu_track_h`，`paint` 按实际行数画轨道；卡片总高随行数增长，滚动与点击命中同步；新增回归测试 `compact_segmented_labels_never_truncate_at_any_panel_width`（254/286/310/340/372 宽度断言 4+5+5 个标签无截断、无重叠，默认宽度内存优先级仍单行）。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **205 passed / 1 ignored / 0 failed**（+1 新测试）；`cargo build --release --offline --bin winatelier` PASS。
- **指纹（target）**：`target\release\winatelier.exe` = **12,137,472 字节**，SHA-256 `5a766abe76fa1e6e174fd0ace3123a3adcad95e454c828362f9ad904d5264ab1`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA70990` 值 0）；`APP_VERSION = "v42-rc"`。
- **部署（2026-12-22 13:00:30，应用未运行时执行 `python .work/finalize_v42.py`）**：`dist\WinAtelier-Portable\winatelier.exe` 已覆盖为 v42-rc = **12,137,472 字节**，SHA-256 `5a766abe76fa1e6e174fd0ace3123a3adcad95e454c828362f9ad904d5264ab1`（与 `target\release\winatelier.exe` 逐字节一致）；`dist\WinAtelier-Portable\data\` 已清空为 0 项；`BUILD-INFO.txt` 更新为 v42-rc（UTF-8 BOM + CRLF，Built `2026-12-22 13:00:30`）；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA70990` 数据值 0。
- **验证边界**：未启动 GUI、未截图、未注入键鼠；根因由代码、字号/宽度计算（PIL 实测雅黑 13px 下 4 汉字 52px，而 `fit_text` 预算 54.6px > `avail` 54.4px）与新增回归断言验证；若实机仍有选项显示不全，请告知是内存优先级还是 GPU 优先级控件。

---

## 0.4 历史进展：v41-rc 右侧详情文字溢出修复 + 顶部提示/相关文案精简（2026-12-21 19:26）

> 详版见 [v41-rc 交接附录：右侧详情溢出与文案精简](v41-rc-交接附录-右侧详情溢出与文案精简.md)。**未 commit/push；用户尚未说「通过」。**

- **触发**：用户反馈「选中部分进程后右侧的排版又出问题了，文字超出UI了，并且顶部提示xxx被拒绝那一串不要加句话并简化表达，不要一股AI味」。
- **1 右侧详情文字溢出（根因）**：`detail.rs` 多处 `fit_text(text, max_width, size)` 传入字号比实际绘制字号小 8%–15%（路径 11.0 vs 绘制 12.5、命令行 10.0 vs 11.5、副标题/亲和性/回滚条/优先级按钮 11.0 vs 12.5、紧凑单元格 12.0 vs 13.0），长路径/长命令行被截断后仍画到卡片右边界之外——只有被截断的进程才明显溢出，对应「选中部分进程后」。另修：`CPU Sets 0x…` 未截断、I/O/内存/GPU 当前值未截断、英文降级标签 "Soft throttle" 比 `?` 徽章按 "Efficiency" 计算的位置更宽会压字（新增 `eco_control_label()` 统一绘制与徽章宽度）。`plist::fit_text` 宽度权重同步为空格 0.30 / 大写 0.64 / 其余 ASCII 0.56 / 非 ASCII 1.05，省略号按 1.08em 预算，保证按 `text_width` 计量不超宽；新增回归测试 `fitted_detail_lines_fit_the_size_they_are_drawn_at`。
- **2 顶部提示与相关文案精简（去 AI 腔）**：进程页顶部琥珀条由两行长句改为单行「**本机开不了 EcoQoS，开启「能效模式」只会把进程优先级降为「低」。**」；详情 `?` 标题改「效能模式（本机不可用）」、正文改「本机开不了 EcoQoS，开启后只会把进程优先级降为「低」\n任务管理器里同样开不了」；操作结果后缀改「（本机开不了 EcoQoS，已降为低优先级）」；规则引擎日志后缀改「（软节流）」；规则页标签改「能效模式（本机仅降为低优先级）」；ProBalance 说明改「本机开不了 EcoQoS，只把被抑制进程降为低优先级」。会话日志 `[环境]` 行保留技术诊断（错误码 1）。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **204 passed / 1 ignored / 0 failed**（+1 新测试）；`cargo build --release --offline --bin winatelier` PASS。
- **指纹（target）**：`target\release\winatelier.exe` = **12,134,400 字节**，SHA-256 `6aa947fddc4f2bd0468becf1775c30f2335f41d7fd03bb253ed582a6068f384f`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA6F990` 值 0）；`APP_VERSION = "v41-rc"`。
- **部署（2026-12-21 22:59:57，用户「已退出」后执行 `python .work/finalize_v41.py`）**：`dist\WinAtelier-Portable\winatelier.exe` 已覆盖为 v41-rc = **12,134,400 字节**，SHA-256 `6aa947fddc4f2bd0468becf1775c30f2335f41d7fd03bb253ed582a6068f384f`（与 `target\release\winatelier.exe` 逐字节一致）；`dist\WinAtelier-Portable\data\` 已清空为 0 项；`BUILD-INFO.txt` 更新为 v41-rc（UTF-8 BOM + CRLF，Built `2026-12-21 22:59:57`）；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA6F990` 数据值 0。
- **验证边界**：未启动 GUI、未截图（用户在用机玩游戏）；溢出根因来自代码走查 + 新回归测试的 `text_width` 断言；若实机仍溢出需用户提供具体进程名与位置。

## 0.5 历史进展：v40-rc 能效模式探测修正——以真实 SetProcessInformation 为准（2026-12-21 19:06）

> 详版见 [v40-rc 交接附录：能效模式探测修正](v40-rc-交接附录-能效模式探测修正.md)（API 矩阵、桌面 Medium/High 上下文探针、kernelbase/ntoskrnl/Taskmgr 反汇编、逐文件清单、验收步骤）。**未 commit/push；用户尚未说「通过」。**

- **触发**：用户质疑「为什么会显示本机 Windows 内核未实现，明明任务管理器可以手动给指定进程开启效率模式」。
- **我上一轮的判断错误（已承认并修正）**：v38/v39 用 `GetProcessInformation(ProcessPowerThrottling)` 失败来推断「内核不支持 EcoQoS」。该 API 实际**不支持查询**（微软 Q&A、Vanara #275 均记录；健康 Win11 返回 `ERROR_INVALID_PARAMETER(87)`，本机映射为 `ERROR_INVALID_FUNCTION(1)`），因此即使系统支持 EcoQoS，探测也会返回 false，WinAtelier 便**从未真正调用过** `SetProcessInformation(4)` 而静默降级为 IDLE——这才是 v38「开了但任务管理器没绿叶」的直接原因。
- **本机实测（v40 调查）**：在沙箱 shell / 桌面 Medium（`explorer.exe` ShellExecute 拉起，不在沙箱 Job）/ 桌面 High 管理员（`Start-Process -Verb RunAs`，`net session` rc=0）/ 再加 `SeDebugPrivilege`+`SeIncreaseBasePriorityPrivilege` 四种上下文，`SetProcessInformation(self,4,{1,1,1},12)` 全部返回 0、错误码 **1**；直接 `NtSetInformationProcess(0x4D,12)` 返回 `0xC0000002 STATUS_NOT_IMPLEMENTED`；`NtQueryInformationProcess(0x4D,12)` 同样 `0xC0000002`。`ntoskrnl.exe` 反汇编：`NtSetInformationProcess` 跳转表 `class 0x4D → handler RVA 0xAE5F23`，校验长度 0xC、`Version==1`、`ControlMask` 合法后调用内部函数并返回 `STATUS_NOT_IMPLEMENTED`。`Taskmgr.exe` 反汇编：开启效率模式 `0x2A2D98` 先 `SetPriorityClass(h, IDLE=0x40)` 再 `SetProcessInformation(h,4,{1,1,1},12)`；关闭 `0x2A2FA4` 用 `{1,0,0}`；状态显示 `0x24BCD` 调 `NtQueryInformationProcess(h,0x4D,buf,12)`——**任务管理器与 WinAtelier 调用的是同一组 API**。`Taskmgr.exe.mui` 含「无法打开效率模式」「更改优先级将关闭效率模式」提示。
- **对「任务管理器可以开启」的诚实说明**：本机内核层面 `0x4D` 被拒，任务管理器启用效率模式时 `SetProcessInformation` 同样会失败（只留下成功设置了的 IDLE 优先级），其绿叶/勾选可能只是本地 UI 状态翻转；请用户复验：在任务管理器开启某进程效率模式后**关闭并重开任务管理器**，看绿叶是否仍在、是否弹「无法打开效率模式」。若重开后绿叶仍在，说明还有未发现的条件差异，请提供进程名/PID 再查；不把那句「任务管理器读同一状态所以不显示绿叶」当成已验证事实（v39 的断言过强，v40 文案已改为「调用同一接口，若它那边也打不开属系统层限制」）。
- **v40 改动**：`wa-win::sys`：`efficiency_probe()` 改为对自身真实 `SetProcessInformation(4,{1,1,1})` 成功后立刻 `{1,1,0}` 复原并缓存 `set_error`（不再调 `GetProcessInformation`），新增 `win32_error_label()`，`efficiency_probe_summary()` 输出 `EcoQoS=原生支持（SetProcessInformation(ProcessPowerThrottling) 成功）` 或 `EcoQoS=不可用：SetProcessInformation(ProcessPowerThrottling) 失败，错误码 X（…）；只能降级为 IDLE 低优先级软节流；任务管理器调用的是同一接口`；`read_efficiency()` 尽力读 eco 位、读不到用 `priority==IDLE` 代理（不再把 Get 失败当 `None`）；`set_efficiency_mode()` **不再按探针门控**，总是先调 `SetProcessInformation(4)`，仅错误 `1`/`87` 才降级 IDLE，其它错误直接返回。`wa-win/lib.rs` 注释与测试注释、`wa-app/lib.rs` 文档、`wa-ui`（main 提示条 / detail `?` 说明 / rules / automations）与 `wa-feature-process`（应用后缀 / engine 日志后缀）文案同步去掉「内核未实现/内核不支持」的断言；`APP_VERSION → v40-rc`。
- **用户实机复验（2026-12-21 19:11）**：用户确认「Win11 实测确实是提示函数不正确，无法正常切换到效率模式，但我以往的版本都试过可以正常切换，也许是某次 Windows 更新导致的吧」——任务管理器自己也报「函数不正确」，与探针一致；本轮补充只读系统记录：OS `InstallDate=2026-12-14 23:34:06`、`LastBootUpTime=2026-12-21 18:16:30`、26H2/26300.10253、ntoskrnl `10.0.26100.10248`、QFE `KB5143899/KB5135565/KB5137299/KB5121794`（WMI InstalledOn 2026-12-12）。推断为当前 26H2 安装/更新后的系统层问题；建议用户自选：重启 → `sfc /scannow` + `DISM /RestoreHealth` → 等更新/回退 25H2。WinAtelier 不修改系统或伪造状态。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **203 passed / 1 ignored / 0 failed**；`cargo build --release --offline --bin winatelier` PASS。
- **指纹（target）**：`target\release\winatelier.exe` = **12,134,912 字节**，SHA-256 `e5c4f76ff9b8492cceab6853235308f2bc1362a50226008f3bbc9a4b019ead40`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA6FA40` 值 0）。
- **部署（2026-12-21 19:19:38，用户「已退出」后执行 `python .work/finalize_v40.py`）**：`dist\WinAtelier-Portable\winatelier.exe` 已覆盖为 v40-rc = **12,134,912 字节**，SHA-256 `e5c4f76ff9b8492cceab6853235308f2bc1362a50226008f3bbc9a4b019ead40`（与 `target\release\winatelier.exe` 逐字节一致）；`dist\WinAtelier-Portable\data\` 已清空为 0 项；`BUILD-INFO.txt` 更新为 v40-rc（UTF-8 BOM + CRLF）；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA6FA40` 数据值 0。
- **验证边界**：未启动 GUI、未截图、未注入键鼠（用户在玩游戏）；探针只对自身/notepad，测试后恢复优先级与 eco 状态。

## 0.6 历史进展：v39-rc 能效模式如实降级 + 后台进程末尾无图标/点击消失修复（2026-12-21 18:43）

> 详版见 [v39-rc 交接附录：能效模式与后台进程修复](v39-rc-交接附录-能效模式与后台进程修复.md)（现场探针、kernelbase/Taskmgr 反汇编证据、逐文件清单、验证边界）。**未 commit/push；用户尚未说「通过」。**

- **交付指纹**：`dist\WinAtelier-Portable\winatelier.exe` = **12,134,912 字节**，SHA-256 `e3b185daa3ebfe620d9ef2f3333609cacc61d77c4e6bcc81ba27f5cab19c82d7`（与 `target\release\winatelier.exe` 逐字节一致），Built `2026-12-21 18:43:19`；`data\` 0 项；`BUILD-INFO.txt` UTF-8 BOM + CRLF；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA6FA10` 值 0）；`IMPORT_CRT_CHECK=PASS`；门禁：`cargo fmt --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告、`cargo test --workspace --offline` **203 passed / 1 ignored / 0 failed**、`cargo build --release --offline --bin winatelier` PASS。
- **1 效能模式在任务管理器不显示绿叶（根因已证实，非 WinAtelier 参数错误）**：本机（Windows 11 Pro 26H2 Build 26300.10253，ntoskrnl 10.0.26100.10248，Ryzen 7 7800X3D）**内核拒绝 `ProcessPowerThrottlingState(0x4D)`**：`NtQueryInformationProcess(0x4D,12)` 与 `NtSetInformationProcess(0x4D,12)` 均返回 `STATUS_NOT_IMPLEMENTED(0xC0000002)`，其它长度返回 `STATUS_INFO_LENGTH_MISMATCH`；kernelbase `SetProcessInformation(4)` 反汇编证实 `4 → 0x4D`；`GetProcessInformation(self/explorer,4)` 均 `ERROR_INVALID_FUNCTION(1)`。反汇编 `Taskmgr.exe` 的 `AtmViewItem::UpdateSuspendedOrEfficiencyModeStatus`（`0x24BCD` 调 `NtQueryInformationProcess(0x4D,12)`；失败即 `0x24D6A` 返回，**不会**再走 `GetPriorityClass==IDLE` 分支）证明：**本机任务管理器读不到该状态，任何进程都不可能显示绿叶**。v38 代码在 `efficiency_mode_supported()==false` 时静默降级为 IDLE 却把 UI 显示成「效能模式 开 + 绿色圆点」，造成“开了但没生效”的错觉。v39：`wa-win` 新增 `EfficiencySupport { NativeEcoQos, IdleFallback }` / `efficiency_support()` / `efficiency_probe_summary()`；`read_efficiency` 原生时只读 eco 位、降级时读 `priority==IDLE`；`set_efficiency_mode` 关闭时只在当前为 IDLE 才恢复 NORMAL（不覆盖其它优先级）；会话头新增 `[环境] 能效模式：EcoQoS=…` 诊断行；进程页顶部琥珀色提示条、列表角标（原生绿 / 降级琥珀）、详情面板「软节流」标签/胶囊/`?` 说明、规则页与 ProBalance 说明全部如实显示；应用后 Notice 明确写「已降级为 IDLE 低优先级软节流；任务管理器不会显示效率模式绿叶」。原生支持的机器行为不变（真实 EcoQoS + 绿叶）。
- **2 后台进程倒数几个无图标、点击后消失**：根因是 `snapshot_processes()` 首次快照前**未启用** `SeDebugPrivilege`/`SeIncreaseBasePriorityPrivilege`（只在 `query_detail`/`open_set` 才启用）。首次点击任意进程触发特权启用 → 后续快照能打开之前打不开的 SYSTEM 服务进程 → `path` 从 `None` 变 `Some(System32…)`、`private_bytes` 由 0 变真实值 → `classify_process` 把它从「后台进程」改判为「Windows 进程」→ 原本排在后台分区末尾（0 MB、无图标、无优先级）的行瞬间从该分区消失（其实移到下方系统分区）。v39：`snapshot_processes()` 开头调 `prepare_process_access()` 一次性启用特权，从第一帧起快照权限一致，不再有“点击前/点击后”两套进程集合；`classify_process` 增补 PPL 安全进程名 `msmpeng.exe/nissrv.exe/securityhealthservice.exe/sgrmbroker.exe`；新增回归测试 `pathless_system_services_never_jump_between_sections`。**验证边界**：Agent shell 非管理员，无法复现管理员特权前后 `OpenProcess` 差异；根因由代码路径 + 用户日志时序推出，需用户按附录 §6 复验（若仍出现请给进程名/PID）。
- **3 每轮改动更新交接文档（用户新红线）**：本轮同步更新 `docs/HANDOVER.md`（§0/§2/§1 红线）、`README.md`、`docs/ROADMAP-v2.0.md`、本附录、镜像 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`（逐字节一致）与 `.workbuddy/memory/2026-12-21.md`。
- **4 测试环境修正**：Agent 沙箱启动的子进程默认 IDLE（0x40），导致依赖「子进程默认 Normal」的旧测试在本环境失败；已把 `efficiency_mode_round_trip_on_child`、`extended_attributes_roundtrip_and_undo` 改为先 `SetPriorityClass(Normal)` 归一，测试总数 201 → **203**。
- **验证边界**：本轮未启动 GUI、未截图冒烟（用户在用机；改以单测 + 探针 + 用户 v38 日志备份 `.work/evidence-v38-userdata/` + 反汇编取证）；未对操作系统做 `sfc/DISM` 等修复。v38 用户日志中一次能效操作出现 1 条 `[手动]` + 2 条 `[界面操作]` 重复记录，本轮未改日志包装逻辑（留待后续）。

## 0.7 历史进展：v38-rc 架构精简、可读性升级与自动化守卫（2026-12-21 15:52）

- **交付指纹**：`dist\WinAtelier-Portable\winatelier.exe` = **12,130,304 字节**，SHA-256 `c955fab3baae99b9d329cd0950e10007ad238b554b367950ab9919ff67c98517`，Built `2026-12-21 15:50:27`；`data\` 0 项；`BUILD-INFO.txt` UTF-8 BOM + CRLF；`RTSSHooksCompatibility` 导出存在；自动门禁：`cargo fmt --check` PASS、`cargo clippy --workspace --all-targets --offline -- -D warnings` PASS、`cargo test --workspace --offline`（含新增 `arch_guard` 架构守卫测试）PASS、`cargo build --release` PASS。
- **1 字体清晰度与对比度升级**：增强 `theme.rs` 深浅主题文字对比度（深色 `#ffffff`/`#eef4fb`/`#c2d0e2`，浅色 `#060b14`/`#0f172a`/`#2d3a4f`），`widgets.rs` 标签/胶囊/表头小字提升至 `>= 13.0px` + `medium()` 字重。
- **2 取消独立「自动化」页 → 进程管理顶栏「全局调度」弹窗**：移除 `Page::Automations` 侧栏入口；进程管理工具栏新增「全局调度」按钮（亦支持 `Ctrl+K` 快捷搜索），通过稳定 `stack!` 顶层弹窗复用原自动化调度界面，不影响进程列表滚动状态。
- **3 规则中心统一为「按进程配置」全能模式**：移除「按分类配置」切换以及导入/导出规则按钮；选定进程后可一站式配置 7 项核心调度属性与全部 21 类高级限制/守护/排除规则（选定或输入进程名自动同步预填至高级规则编辑器）。
- **4 移除 M2 强制卸载**：彻底删除 `M2Tab::ForceUninstall` 页签、状态、消息与视图。
- **5 极简 Win32 托盘菜单 & 彻底移除 `--daemon` 独立后台引擎**：托盘右键仅保留 **打开 WinAtelier（默认加粗）** / **整理内存** / **电源计划（动态子菜单实时枚举并勾选当前激活方案，点击立即切换）** / **退出 WinAtelier**；最小化到托盘即常驻运行，托盘点击退出即真正退出，移除全部 `--daemon` 进程交接与设置开关。
- **6 自动化架构守卫测试（`crates/wa-ui/tests/arch_guard.rs`）**：每次 `cargo test` 自动校验四条硬红线：全仓库仅 `wa-win` 允许 `unsafe`；`wa-ui` 严禁直连 `wa-win` 或重新引入 `window::icon::from_rgba` / `ForceUninstall` / `--daemon`；`wa-app` 严禁重新引入 `--daemon` 且 `tray.rs` 保持极简；`main.rs`（≤5200 行）与 `pages/*.rs`（≤2500 行）行数上限。

## 0.8 历史进展：v35-rc 修复接力测试反馈的 11 项（2026-12-21 14:02）

> 详版见 [v35-rc 交接附录：修复清单与验收](v35-rc-交接附录-修复清单与验收.md)（逐文件、根因、只读实测、剩余风险）。**仍未 commit/push；用户尚未说「通过」。**

- **交付指纹**：`dist\WinAtelier-Portable\winatelier.exe` = **11,991,552 字节**，SHA-256 `6ad02ce2e2db53eb91e6aa4128e1e48d47ea8508d4d3ba866d22c13d429e9f5d`，Built 2026-12-21 13:56:51；`data\` 0 项；BUILD-INFO/README-验收 UTF-8 BOM+CRLF。PE 导出唯一 `RTSSHooksCompatibility` RVA `0xA4E2C0` 值 0；PE 导入无 VC/UCRT 运行库。自动门禁：fmt PASS、clippy 0 警告、**193 passed / 0 failed**、release PASS、release 只读 GUI 冒烟 PASS。
- **1 进程乱跳/点击消失**：`plist::sort_groups` 加小写名称确定性 tie-break（原来 0 内存组按随机 HashMap 顺序每 tick 重排）；`Message::Select` 不再强制立即 `refresh_now()` 重排。新增 40 次重复回归测试。
- **2 问号压字**：`detail.rs` 的标签绘制、徽章 x、pill 宽度共用字号常量（12.5/13/11.5）；tooltip 高度估算改为当前 13px 字体/更保守。release 进程详情截图已确认。
- **3 垃圾清理**：由 12 类扩到 **32 类（Windows 17 + 浏览器 15，全部图标）**；字体/系统/安装器缓存、CHK、过期 MSI/MSP、商店/回收站/IE/旧 Edge，以及 Opera/GX/UC/Yandex/Vivaldi/Brave/Dragon/Cent/360/Waterfox/Floorp/Chromium 缓存；每类年龄门槛（临时24h/预取7d/转储2d/MSI30d），上限 2048→200000，遍历不再跟随重解析点。UI 重写为全宽三列图标卡片；删除“推荐项”按钮；主按钮改为「扫描并清理」。Clipboard/Custom 未纳入并明确说明；删除仍走复核/备份/回收站/重启后删除/报告。
- **4 CMD 窗口**：查明当时唯一 cmd 是 WorkBuddy 插件，不是 WinAtelier。已给软件自身的 profile-install PowerShell、self-uninstall cmd、后台自动化启动补 `CREATE_NO_WINDOW`；修改源码时的三个命令窗口是 Agent 的 PowerShell/cargo 工具会话，解释写入 README/附录。
- **5 系统要求**：Windows 10 22H2 x64 / Windows 11 x64；管理员；绿色便携仅写 exe 旁 data；无 .NET/Java/WebView2/Python/VC++ 运行库安装需求（MSVC CRT 静态链接）；依赖 Windows 自带 PowerShell 5.1/reg/sc/schtasks/wusa/cmd 等及系统 API/字体；WMI/Defender 缺失时显示不可用，不伪造。详见附录 §2.5。
- **6 注册表清理**：7 类 → **16 行（HiBit 14 官方顺序 + MUI/Compat 附加）**；增加 ActiveX/COM、文件类型、帮助、历史、字体、声音、Windows 服务、右键菜单、IFEO。全量只读实测本机 211 候选/约0.56s；ActiveX 排除 Windows 系统目录且默认不勾；高风险/大量类别默认不勾并需人工复核；修正 registry value/key 保护，使窄 HKCR 扩展默认值/孤儿 CLSID 可删但仍禁止 hive/大类根。未执行真机删除，剩余覆盖限制见附录 §2.6。
- **7 卸载残留**：`leftover.rs` 增强高级扫描（嵌套 Software\厂商\程序 键最多3层、额外 Uninstall/AppPaths、更多 Run/RunOnceEx/RunServices/Policies/default-profile、深层目录最多2层）；保留 8 类原扫描。仍不保证识别所有任意 GUID/隐藏残留；候选未实机删除，详见附录 §2.7。
- **8 移除旧功能**：空文件夹清理、无效快捷方式清理两个 tab/消息/状态/扫描器/测试已删；卸载残留里的快捷方式查找保留。
- **9 电源计划**：稳定顺序 = 平衡、高性能、节能、自定义 API 顺序（与原版 PowerSettingsExplorer 实机参考截图一致）；右栏每方案改两行对齐卡片（名称/操作，上；AC/DC 等宽列，下）；Canvas/选择器字体 12.5–13，详情由细 MONOSPACE 改 Microsoft YaHei UI 13px、1.35 行高。只读截图值正常（3 plans/177 settings）；真机写入/Apply 仍待验收。
- **10 操作日志**：App `update` 包装所有变化的 Notice（成功/失败）写会话日志；Defender 另写预检/每条进度/结果和失败步骤；主题/语言/托盘/引擎配置持久化写日志；M2 `set_notice`、清理扫描/结果、电源守护恢复也写统一日志。新增日志回归测试通过。
- **11 四边拉伸**：根因是 guard 线程首次只看到 14x14 event target、主窗从未 subclass；后来尝试 GetWindowText 还会跨线程阻塞。现按 `GetClassNameW=="Window Class"` 从全部进程窗口选最大主窗、每轮重新应用 WS_THICKFRAME、无标题读取；DPI 缩放 hit-test。真实 debug 鼠标拖动：右+40、下+30、左+34、上+26 px 全成功。debug multi-instance env 仅 `cfg(debug_assertions)`，release 禁止。
- **验证边界**：release 仅只读页面截图/运行（日志、junk、registry、power、process detail）；危险清理/卸载/电源 Apply 未点；Win10 VM 仍需用户用 v35 复验。

## 0.9 历史进展：M4 电源计划（v34-rc，2026-12-21 13:10）

> 详版见 [M4-电源计划-实现与验收.md](M4-电源计划-实现与验收.md)。**仍未 commit/push；用户尚未说「通过」。**

- **已完成**：PowerSettingsExplorer 全量功能 Rust 重写接入（`wa-win::power` + 新 crate `wa-feature-powersettings` + `wa-app::power` 门面 + 新页面 `wa-ui/src/pages/power.rs`，侧栏「系统调优 → 电源计划 M4」/ 命令面板 / `WINATELIER_DEMO_PAGE=power`）；并新增 **创建/删除自定义电源计划**、**锁定当前电源计划（1.5 s 看门狗自动切回，日志 `data\logs\power-lock.log`）**、**事务化 Apply（索引+隐藏属性单事务、写前 JSON+`.reg` 快照、回读、失败自动回滚、“撤销上次”）**。
- **质量基线**：`cargo fmt --all` 通过；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **189 passed / 0 failed**（v33-rc 154 + 35 新增）。
- **新构建**：`target\release\winatelier.exe` = **11,874,816 字节**，SHA-256 `58018c0253f7533f9e2570db3e46c2eb9e34741b24165b6a21207f2680632be7`；`IMPORT_CRT_CHECK=PASS`、`PE_EXPORT_CHECK=PASS`（唯一导出 `RTSSHooksCompatibility=0`）。
- **部署已完成**（2026-12-21 13:09，用户关闭 WinAtelier 后）：`dist\WinAtelier-Portable\winatelier.exe` 已替换为 v34-rc（11,874,816 字节，SHA-256 `58018c02…32be7`，与 `target\release\winatelier.exe` 逐字节一致）；`dist\WinAtelier-Portable\data\` 已清空（空目录）；`dist\WinAtelier-Portable\BUILD-INFO.txt` 已更新为 v34-rc 指纹（UTF-8 BOM + CRLF）；PE 校验 `IMPORT_CRT_CHECK=PASS`（24 DLL，含 `powrprof.dll`）、`PE_EXPORT_CHECK=PASS`（唯一导出 `RTSSHooksCompatibility` RVA `0xA339E0` 数据值 0）。
- **验证边界**：本轮未启动 GUI、未做任何真机写入（用户在游戏/使用本机）；只读实机快照（3 schemes / 18 subgroups / 177 settings，约 182 ms）与无 GUI 的整页视图冒烟测试通过；写入类场景（Apply、隐藏、新建/删除计划、锁定恢复、导入、异核可能值）待用户手工按 §5 清单验收。
- **红线补充**：M4 写入需管理员（`wa-win::proc_exec::current_process_elevated`）；未文档化 overlay 函数用 `GetProcAddress` 动态绑定（缺失降级 `NotSupported`）；搜索为子串匹配（未引入 `regex`）；未移植原版 `bg/fg` 配色。

---

## 1. 不可触碰的红线（开始干活前必读）

1. **发布闸门（最高优先级）**
   - 用户明确说出「通过」前，**严禁 `git commit`、`git push`、打包正式发布 `.zip`**
   - 每次修改后只覆盖部署 `dist\WinAtelier-Portable\winatelier.exe`，清空 `dist\WinAtelier-Portable\data\` 内容（保留空目录），更新 `BUILD-INFO.txt`（必须 **UTF-8 BOM + CRLF**）
   - 覆盖 exe 前先 `Get-Process winatelier -ErrorAction SilentlyContinue`；**绝不擅自强杀用户正在体验的进程**，被占用就告知/等待。
2. **架构五条硬边界**
   - 每个功能独立 crate：`wa-feature-process`、`wa-feature-uninstall`、`wa-feature-tweak`、`wa-feature-defender`；后续 M4 用新 crate
   - **`wa-ui` 严禁直接调用 Win32 / `wa-win`**；系统访问经 `wa-app` 门面；v33 的新存盘对话框也只加在 `wa-win::shell` → `wa-app::save_file_dialog` → UI
   - 单向依赖：`wa-ui → wa-app → wa-feature-* → wa-engine / wa-win → wa-core`
   - 全仓库只有 `crates/wa-win` 允许 `unsafe`（`vendor/` 上游补丁除外）；离线 Cargo 命令一律 `--offline`
3. **绿色便携与系统修改安全边界**
   - 本体设置、规则、会话日志、回滚、Defender 备份全部在 exe 同级 `data\`；不写本体注册表、不装 SCM 服务、零遥测零后台联网
   - 普通 44 项调优写系统注册表前必须记录精确类型/原值、导出 UTF-16 `.reg`、持久化 `data\tweak-rollback.json`、写后回读、失败自动回滚、审计
   - **Defender 彻底移除不是普通调优**：独立高风险模块、独立 `data\defender-backups\<session>\` 事务，先校验备份/清单再删、分阶段、可还原、不自动重启、不绕安全机制；临时暂停只打开官方安全中心让用户手动操作并回读确认
4. **绝对不要重跑 `tools/make-icon.py`**：会覆盖新版图标并丢管理员提权清单；改资源直接编辑 `crates\wa-ui\assets\*.rc`
5. **沟通与验收**：全程简体中文、结论先行；用户是产品负责人，Agent 是技术负责人；真实主机 GUI 只做只读/不改系统状态的验证，破坏性动作由用户在实机决定；自动化破坏性测试只用临时目录/HKCU 测试树/模拟后端。
6. **每轮改动必须更新交接文档（用户 2026-12-21 新红线）**：任何代码/行为改动后，必须同步更新 `docs/HANDOVER.md`（§0 新增本轮进展 + 指纹/门禁基线）、对应 `vXX-rc-交接附录-*.md`、镜像 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`（逐字节一致）、`README.md` 版本行与 `.workbuddy/memory/YYYY-MM-DD.md`；未更新文档视为本轮未完成。

---

## 2. 代码/门禁基线（v57-rc GPUI 当前基线）

| 项目 | 当前值 |
|---|---|
| Git HEAD | `cd2d570`（Stage 0 基线；全部 v1–v57-rc 改动均在 working tree，待用户说「通过」后统一提交） |
| 交付可执行文件 | `dist\WinAtelier-Portable\winatelier.exe`（与 `target\release\winatelier.exe` 逐字节一致） |
| UI 架构 | **GPUI (`gpui-kit 1.1.0` + DirectWrite `Microsoft YaHei UI` + D3D11) · Apple macOS 视觉与流体动效** |
| 版本 / 体积 | `v57-rc` / **21,854,208 字节** |
| SHA-256 | `0827baecbd0ae5f05aa81e841dc31e213483fbe6f34605d20f9f77b62b137670` |
| PE 导出与清单 | `RTSSHooksCompatibility=True`、`requireAdministrator=True`、`Microsoft.Windows.Common-Controls 6.0.0.0=True`（经 Windows SDK `mt.exe` 合并至资源 `#1`）、`SegmentHeap=True` |
| 静态 CRT | `.cargo/config.toml`：`+crt-static`，`VCRUNTIME140.dll=False`（零 VC++ 运行库依赖） |
| 自动验证 | `cargo fmt --all -- --check` ✅ / `cargo clippy --workspace --all-targets --offline -- -D warnings` ✅ 0 警告 / `cargo test --workspace --offline` ✅ **174 passed / 1 ignored / 0 failed**（含 `arch_guard` 4/4）/ `cargo build --release --offline --bin winatelier` ✅ |
| 便携 data | 部署后 `dist\WinAtelier-Portable\data\` 须保持 **0 项空目录**；`BUILD-INFO.txt` UTF-8 BOM + CRLF |

### 2.1 v33 七项修复速查（逐文件证据见 v33 附录）

| 用户问题 | v33 实际处理 | 关键文件 / 验收 |
|---|---|---|
| 1. 字模糊、细笔画糊在一起、可读性差 | 默认字体改 `Microsoft YaHei UI`（中英文统一不再句中切换细回退）；正文/说明最小 12.5，普通文字 13，日志 13.5/行高 25；Canvas 表格/详情同步加大；浅色 muted `#475569→#3b4a61`、body 更深，深色 muted `#94a3b8→#aebcd0`、body 更亮；日志用 semibold。最小宽度下进程统计卡改 2×2，服务行状态/开关分行，避免放大后重叠。**未改全局 DPI/缩放 hack，未换渲染后端** | 色板 `theme.rs`、字体 `main.rs/plist.rs/logview.rs`，所有 `.size()` 小值统一提升；真实 GUI 默认 1800×1125、最小 1225×950 截图见附录 §3 |
| 2. 后台引擎是什么、适用场景 | 设置页该行重写为「退出后继续执行规则与自动化（后台引擎）」+ 完整人话说明；应用层确认：平时引擎在 GUI 进程内，开启后退出时启动同 exe 的无界面 `--daemon`，由命名内核对象衔接、新 GUI 启动自动收管；不是 Windows 服务、不自行开机启动、不下载 | `pages/settings.rs`、`wa-app/src/daemon.rs`；详见 §3.2 |
| 3. 「动作日志」改「日志」，去掉刷新/清空，加导出日志，并保留上次+本次 | 所有入口统一「日志 / Logs」；删除 `RefreshLog`/`ClearLog` 变体、UI 按钮、`AppCtx::clear_log`、EngineRunner/ActionLog 的 clear；页面用标准分段看本次/上次（自动刷新）。日志按会话 `data\logs\current` / `data\logs\previous` 保存，v32 平铺旧日志自动迁入 previous；GUI 退出交接 daemon 继续同一会话；新增环境/版本/时间/PID/管理员/配置头、正常退出事件、PANIC hook；导出用原生保存对话框，UTF-8 BOM+CRLF，上次在前本次在后，含两份会话的分段内容 | `wa-app/src/logging.rs`（新）`daemon.rs`、`wa-engine/src/action_log.rs`、`wa-win/src/shell.rs`、`pages/logs.rs`；2 项日志单测 + release 真 GUI 验证，详见 §3.3 |
| 4. Defender 移除页太复杂，参考项目一个确定就能执行 | 删除预检按钮/勾选/阶段1-2二次确认等向导；默认只留一个红色「彻底移除 Defender…」→ 一个明确确认 → 后台自动预检并安全地备份/阶段1；需重启时手动重启后点「继续完成移除…」即进入阶段2（不再二次确认）；还原改一键。后端所有备份/回读/重启门禁/还原不变 | `pages/defender.rs`；后端 test 仍 8 模拟 + 3 单元；真机只读，不点击破坏按钮，详见 §3.4 |
| 5. 系统管理「注册表」文案有歧义；服务启停/启动类型状态不清、两个按钮都像可点 | 全项目相关按钮统一改为「打开注册表位置 / Open registry location」（服务、程序组件、上下文菜单、卸载器选中程序、右键）；服务行改为：清晰状态胶囊（正在运行/已停止等）+ 独立「运行」滑动开关 + 标准分段「自动/手动/禁用」高亮当前项；移除歧义的独立「禁用」按钮；当前为禁用且未启动时点开关给出明确提示，避免“点了没反应”；右键仍保留全部旧动作 | `wa-ui/src/m2/managers_view.rs`、`m2/mod.rs`、`wa-feature-uninstall/src/lib.rs`；GUI 中/英、默认/最小宽度，详见 §3.5 |
| 6. Win10 22H2 报缺 `VCRUNTIME140.dll` | 新增 `.cargo/config.toml` 静态链接 MSVC CRT；release 重新构建；PE 导入表/字节扫描均无 VC 运行时与 UCRT API 集 DLL；release 真机 GUI 冒烟通过 | `.cargo/config.toml`、`.work/pe_imports.py`；**没有 Win10 VM，最终须用户把新 exe 放 Win10 22H2 实测确认**，详见 §3.6 |
| 7. 重新生成交接文档 | 本 `HANDOVER.md` 全新 v33 版 + 新 `v33-rc-交接附录-修改清单与验收.md` + 新截图/索引；README/ROADMAP/UI 清单/M3 验收引用更新；ProcessLasso 镜像同步 | docs、README、镜像；附录 §8 给逐项文件清单 |

### 2.2 必须诚实说明的验证边界

- **真机破坏性系统操作没有在本轮点击**：Defender 暂停/移除/还原、服务启停/改启动类型、M3 调优、M2 清理/卸载、规则改优先级等都不是本轮新做真机端到端验证。本轮只打开真实 GUI 截图/读状态；后端正确性依赖 154 项自动测试（含 Defender 模拟后端、临时目录/HKCU 测试树、故障注入）。
- **本机无 WinDefend/WMI**：真实 release 截图中 Defender 显示「不存在（SCM 1060）/未知（WMI 不可用）」就是事实；不能对用户说“Defender 真机移除已验证”。模拟夹具截图是历史证据，不是实机结果。
- **Win10 22H2 缺 CRT 的修复是 PE 级别验证 + Win11 运行冒烟**，不是 Win10 启动实测；请用户在 Win10 VM 复验新包。静态 CRT 不改变 `requireAdministrator`，仍需要管理员。
- 字体可读性改善通过真实 GUI 截图肉眼和可读性对比，不等于每个用户显示器/DPI 的主观感受；如仍不满，下一步应让用户指明页面/控件或给截图，再做定点调整，不要盲目再全局缩小/换后端。

---

## 3. v33 关键实现与运维说明

### 3.1 可读性/字体升级的约定

- `main.rs`：`body_font()` = `Microsoft YaHei UI` Normal；`semibold()`/`medium()` 同 family + Semibold；iced `.default_font(body_font())`。Canvas 纯文字统一 `crate::body_font()`（不再散落 `Font::DEFAULT` 导致混用回退）。日志 `logview.rs`：`FONT_SIZE 13.5`、`LINE_H 25`、`crate::medium()`。`plist.rs`/`detail.rs`/`m2/list.rs` Canvas 字体调到 12.0–13.5；`icons.rs` 滑动标签 13.0/13.5；`logview` 正文加粗。
- iced 中所有 `<12.5` 的字号统一提升（原 9→12.0；10/10.5→12.5；11/11.5→12.5；12→13；12.5→13；小号标题按原结构保留 13.5/15/20）。**以后新增 UI 不得再写小于 12.5 的正文/说明/按钮小字**；确需微型标记（如风险“安全”图标旁）最低 12.0。
- 颜色：`theme.rs` 深色 `fg #f8fafc / body #dde6f2 / muted #aebcd0`，浅色 `fg #0b1220 / body #172033 / muted #3b4a61`。不是为了装饰，是可读性对比。
- 布局回归处理：进程页统计卡在 `win_w < 1240` 时改 2×2；服务行把状态胶囊移到第二行并去掉行内重复右键提示，窄窗下不竖排断字；日志长行在窄窗会被省略号截断但导出文件保留全文（日志页不是全文编辑器）。
- 已看过的真实截图（均在 `docs/`）：`v33-screenshot-tweaks-light.png`、`v33-screenshot-tweaks-min.png`、`v33-screenshot-processes-dark.png`、`v33-screenshot-processes-min.png`、`v33-screenshot-settings-light.png`、`v33-screenshot-logs-light.png`、`v33-screenshot-logs-previous-min.png`、`v33-screenshot-services-light.png`、`v33-screenshot-services-min.png`、`v33-screenshot-defender-light.png`。另有 debug 深色 tweaks 等 `.work/crops` 证据未全部入库。

### 3.2 后台引擎（用户问题 2 的标准答复）

- **它是什么**：WinAtelier 的“规则/自动化执行引擎”。平时它作为线程跑在 GUI 进程内（你在界面里也能看到它每秒/按 tick 采样）；勾选设置里的「退出后继续执行规则与自动化（后台引擎）」后，退出 GUI 会启动**同一个 exe** 的无窗口进程 `winatelier.exe --daemon`。它不带 GUI、不带托盘，靠 `Local\WinAtelier.Daemon` / `.Stop` / `.Gui` 等命名对象与本软件衔接，PID 在 `data\daemon.pid`。再次打开 GUI 会先请后台退出并把控制权交回 GUI 内引擎；不是 Windows 服务、不写服务注册表；开机自启是另一个“启动文件夹 VBS”开关，开启后台引擎本身不会开机自启。
- **它能持续做什么**：规则中心里的进程优先级/亲和性/IO/内存/GPU/EcoQoS/线程动态提升/Always 保持；ProBalance、SmartTrim、性能模式/防睡眠/计时器精度、自动化的 profile 等；并往同一个当前会话日志写事件（交接用 `WINATELIER_CONTINUE_SESSION=1`，下次 GUI 启动时整个当前目录轮换为 previous）。
- **适用场景**：长时间游戏/渲染/编译/挂机，关掉主窗口后仍想让已经配置好的规则和自动化持续生效；或者你只想要“设好就走”的轻量守护。**只想临时用界面做一次性调整，或不需要退出后仍生效，就保持关闭即可**——设置页文案已写。
- **限制**：不是系统服务，不享受服务自恢复；用户手动结束进程/注销/重启后不会自行拉起（除非另开自启动）；它没有独立内核驱动；规则/Debug 日志与操作都受当前 `data\config.json` 的 engine/log 开关约束。`EngineRunner` 在总开关关闭时阻塞等消息，不空转。

### 3.3 日志（用户问题 3 的实现契约）

- 路径：`data\logs\current\actions.log`（当前会话；同会话超过 `log_max_bytes` 默认 1 MiB 时轮换到同目录 `actions.old.log`，只保留这两段）与 `data\logs\previous\actions.log`（+ 上次的 `actions.old.log`）。**每次新 GUI 会话**：若 current 有非空日志 → 删旧 previous → current 改名 previous → 新建 current 并写会话头；若 current 为空不覆盖已有 previous。v32 的 `data\logs\actions.log` / `actions.old.log` 若存在且没有 previous 目录 → 自动迁入 previous（合法升级路径，release 冒烟已确认旧 1573 字节日志迁入 previous）。
- daemon 交接用环境变量 `WINATELIER_CONTINUE_SESSION=1` 调 `AppCtx::new_continue_session`，不轮换，继续写当前会话；否则独立 `--daemon` 新会话正常轮换。`stop_daemon` 等后台退出后新 GUI `AppCtx::new` 才轮换，所以上一次使用（含退出后的后台运行）是一份完整 previous。
- 会话头：`===== WinAtelier v33-rc 会话开始 =====`、本地时间、`[会话] 开始使用 WinAtelier（PID n）`、`[环境]` 应用版本/PID/exe 绝对路径/OS/ARCH/是否管理员；设置：主题/语言/可见性/后台引擎；引擎：总开关/tick/日志启用/段上限。配置解析异常会写 `[配置诊断]`。正常退出写 `[会话] 应用退出…`，启用后台引擎则写交接事件。全局 panic hook 写 `[PANIC] 消息 @ 文件:行:列` 到当前会话 actions.log（已创建 logs 目录，release abort 前也能落盘）。
- UI：标题/侧栏/命令面板/托盘提示统一「日志 / Logs」；**没有刷新按钮、没有清空按钮**（代码里 Message 变体、handlers、AppCtx clear、EngineRunner/ActionLog clear 全删）。页面打开后由现有可见 Tick 每秒比较 current/previous 文件字节数，变化才重读（不新增定时器/线程），保留最近 800 条视图；切本次/上次用标准 `segmented_control`，切页滚动重置。**没有“清空日志”这个功能了；想保留证据请用导出。**
- 导出：右上「导出日志 / Export logs」→ 后台线程调 `wa-win::shell::save_file_dialog`（`GetSaveFileNameW`，建议名 `WinAtelier-log-<yyyymmddhhmmss>.txt`，可改路径/文件名、覆盖确认、取消）→ `wa_app::export_log_to` → 成功后写一条 `[日志] 日志已导出（含上次与本次会话）：<path>` 到当前日志并弹底部 Notice；取消不改日志。文件为 **UTF-8 BOM + CRLF**，头含版本/导出时间/日志目录/说明，然后 `上次会话 / PREVIOUS SESSION` 在前、`本次会话 / CURRENT SESSION` 在后，包含各自 archive+active 全文；无上次时明确写 `(无上次会话记录 / no previous session log)`，不伪造。
- 写入仍是 `ActionLog::append` 的 `YYYY-MM-DD HH:MM:SS [类别] 消息` 文本，方便 grep/记事本/附件；单测：`session_rotation_preserves_previous_and_current_for_export`、`legacy_flat_actions_log_migrates_to_previous`（wa-app 12 项由 10→12）。旧 `ActionLog::recent` 仍保留只读活动段给旧测试/调用；UI 改用 `recent_session`。大小上限是每会话每段约 2×`log_max_bytes`，长期日志不做无限归档，这是有意的磁盘纪律；需要长期趋势请定期导出。

### 3.4 Defender 一次确认流程（用户问题 4）

- 默认页现在是两块：上方只读「① 临时暂停」（原样保留，真实状态 + 官方安全中心 URI + 回读确认 + 15/30/60 提醒），下方「② 彻底移除 Defender 防病毒防护」一段短说明 + 一个红色按钮。**没有运行前置检查按钮、没有勾选同意框、没有再点阶段1/阶段2的向导。**
- 交互：点击「彻底移除 Defender…」→ 页面内出现一个红色确认面板（说明会先自动预检/备份/停用哪些，以及此时不删引擎文件、需重启后继续）→ 点「确认移除」= 用户唯一一次确认 → 后台线程自动执行 `svc.preflight()`；预检不通过：把 blockers 显示在页面（阻止项/提示）并弹底部通知，**不执行任何移除**；通过：自动 `execute_stage1` 备份并停用策略/任务/服务启动；保存 manifest。阶段1完成后若需要重启，页面显示 `AwaitingReboot` 摘要和红色「继续完成移除（重启后点击）…」；用户手动重启、重新打开软件，点它直接执行 `execute_stage2`（不再确认）。阶段2若被拒（没重启/引擎还在跑等）安全门禁拒绝、不删文件并显示原因。还原按钮一键直接执行（不再二次确认，但原备份始终保留）。
- **为什么内部仍然有阶段/重启**：参考原项目看起来一个确定就执行，是因为命令脚本会直接强制停止/删除并让用户重启；WinAtelier 的硬约束是“先校验备份再删、失败回读/回滚、不自动重启、不绕安全机制”。Windows 正在运行的 Defender 引擎/驱动文件被系统锁定，阶段2必须等系统重启后删除，所以只能保留“重启前停用配置 → 重启后删除文件”这一物理上必要的断续；v33 把这个断续之间的 UI 操作压到最少（确认一次 + 重启后点一次），技术上不牺牲备份与门禁。
- 后端可重试逻辑保留：`Stage1Blocked` 时页面按钮显示「重试/继续移除 Defender…」仍走确认；`Stage2Blocked` 时显示「继续完成移除（重试文件步骤）…」直接走阶段2；`Completed` 后只显示还原；`Restored` 后禁用还原。`preflight` 报告仍保留 blockers/warnings 双语字段（本轮在点击后才展示）。
- 安全边界未变（详见 v32 附录 §4）；本轮未改 `wa-feature-defender` 后端、未改其测试。未执行真实移除；模拟测试仍 8 项 + 单元 3 项全过。

### 3.5 系统管理 → 服务（用户问题 5）

- 数据/模型：`wa-feature-uninstall` 重导出 `ServiceState`、`ServiceStartType`；`ServiceRowItem` 增 `start_type`；`m2/mod.rs` 按 `i18n::is_english()` 映射状态/启动方式双语，`running = matches!(state, Running)`。
- 每行：第一行右侧列「运行」+ 标准 `switch_button`（关闭→SvcStart，开启→SvcStop），左侧标题 + 第二行 `状态胶囊（绿=正在运行 / 灰=已停止等）+ 启动方式：自动/手动/禁用`；第二行「启动方式」+ `segmented_control` 三选一（当前项填充：自动=Auto、手动=Demand、禁用=Disabled），点击直接调用 `SvcSetStart`，完成后 `TaskActionDone` 异步刷新列表与状态回读。Boot/System 驱动若不在三值内，无当前高亮但胶囊清楚显示原启动方式；不伪造。删除「禁用」独立按钮的歧义，删除行内「删除」按钮（右键菜单仍有「删除此服务」，保留高级危险动作）；「打开注册表位置」统一。
- 防误解：`M2Msg::SvcStart` handler 若该服务 `start_type == Disabled`，不调用 SCM 启动，直接在底部 Notice 提示“先把启动方式设为自动或手动再开运行开关”。服务操作仍全部在后台线程执行、由现有事件通道/Tick 回写；按钮点击不假成功。服务启停/改类型未在本轮真机点（只读截图），逻辑沿用原调用。
- 文案统一：`managers_view.rs` 所有 `注册表`/`在注册表中打开` 按钮与右键均改「打开注册表位置 / Open registry location」；`m2/mod.rs` 选中程序详情的「注册表」按钮也改同文案。**代码全文已无“添加注册表”字样**（v32 源码也没有；用户看到的“添加”可能是图标/旧版本/误读，现在关键是无论在哪都明确是“打开注册表位置”，不会再像新增项）。

### 3.6 静态 CRT / Win10 22H2 缺 VCRUNTIME140.dll（用户问题 6）

- 原因：此前 release 按默认 `x86_64-pc-windows-msvc` 动态链接 CRT，PE 导入 `VCRUNTIME140.dll` 与 `api-ms-win-crt-runtime-l1-1-0.dll`；干净的 Win10 22H2 没装 VC++ 2015–2022 Redistributable 就弹缺 DLL。
- 修复：根目录新增 `.cargo/config.toml`，`[target.x86_64-pc-windows-msvc] rustflags = ["-C", "target-feature=+crt-static"]`。全量重建（依赖也重编）；v33 release 大小 11,465,216。`target\release\winatelier.exe` 与 `.work\pe_imports.py` 校验：24 个导入条目全部是 Windows 系统 DLL，无 `VCRUNTIME*`/`MSVCP*`/`ucrtbase`/`api-ms-win-crt-*`；同时字节扫描也无这些名字。`RTSSHooksCompatibility` 仍唯一且值为 0。release 实际启动 GUI 截图（日志/Defender/服务/tweaks/settings/processes）全部成功。
- 注意：Windows 10 上仍需管理员（release manifest requireAdministrator）；静态 CRT 只是消除 VC 运行库依赖；没有 Win10 22H2 VM 可本轮验证，**请用 `dist\WinAtelier-Portable` 新包在用户 VM 实测**。如果 VM 仍报其它缺失请把准确 DLL 名/截图给下一任（可能需要额外系统组件/API 兼容，而不是继续猜）。

---

## 4. UI / Win32 / 性能继承红线（v32 精简保留）

1. **标准组件唯一**：新页面只用 `widgets.rs` / `icons.rs` / `theme.rs` 的 `action_button`、`danger_button`、`small_button`、`segmented_control`、`switch_button`（仅非调优/非移除的普通布尔偏好）、`pill`、`settings_row`、`settings_card`、`stat_card`、`context_menu_overlay` 等；禁止业务页手写重复按钮/分段样式。v33 的服务行直接复用 `switch_button`/`segmented_control`；日志页复用 `action_button`/`segmented_control`；Defender 继续复用 `danger_button`。**v32 的 44 项调优必须以 `paired_choice_control` 成对展示，不要改成单开关。**
2. **Shrink 按钮**内部只可 `.center_y(Length::Fill)`，禁止 `.center(Length::Fill)`；固定/Fill 宽按钮才可全 center；单行文字 `Wrapping::None`，多行中文说明 `Wrapping::WordOrGlyph`。最小宽度增大字号后务必看 980×760（物理 1225×950 @125%）。
3. **中文 Canvas** 必须 `Shaping::Advanced`；v33 让 Canvas 文字显式 `body_font()`。列表可见行单 Frame，禁逐行蒙版。
4. **组件树稳定**：禁止条件 `root ↔ stack![root, overlay]`；浮层保持顶层 stack 槽位（隐藏放 0×0 space），否则 Canvas 状态重建滚回顶部。v33 日志切本次/上次只改数据与 token，不改根树形状。
5. **零空闲 CPU**：动效收敛停帧；无全局 CursorMoved；进程 1s 刷新与日志自动重读只在可见时用既有 Tick；无新增轮询线程（日志导出用一次性后台线程，用户点击才起）。
6. **主窗口选择**：`wa-win::tray::main_window()` 必须优先可见顶层窗口，不能退回纯面积最大（v32 窄窗 Tick 停摆坑）。
7. **渲染**：wgpu(DX12)+tiny-skia fallback；vendor 补丁不随意删；v33 未切换渲染后端。
8. **Defender 安全边界**：不碰 SecurityHealthService/wscsvc/SecHealthUI/tray/UAC/VBS/Windows Update；不杀 MsMpEng/NisSrv；不绕 Tamper Protection；阶段2必须重启+服务禁用+引擎未跑；Target 范围与备份细节见 v32 附录 §4；不能可靠备份恢复的就不静默删除。
9. **M1/M2/调优功能**保持原实现；v33 未改 M1/M2 事务、调优 catalog/rollback、卸载器/清理器/备份逻辑，只动 M2 服务视图与服务枚举重导出、日志门面、设置描述、Defender UI 和字体/布局、链接配置。

---

## 5. 代码仓库全图（约 51,442 行 · 75 个 `.rs` 文件）

```text
crates/
├── wa-core/             # M1 进程模型/28 类规则 + M2 模型（纯数据）
├── wa-win/              # 唯一允许 unsafe：进程/系统指标、注册表、回收站/文件、服务、任务计划、AppX、签名、托盘/窗口子类化、图标
│   └── src/shell.rs     # v33 加 save_file_dialog(GetSaveFileNameW)；已有 pick_file_dialog
├── wa-engine/           # CpuSampler / RollbackJournal / ProBalance 状态机 / ActionLog
│   └── src/action_log.rs# v33 加 recent_session/read_session；移 clear；保留轮换 actions.old.log
├── wa-feature-process/  # M1 ProcessService + EngineRunner；v33 移 clear_log
├── wa-feature-uninstall/# M2 卸载/残留/清理/备份/工具箱/9 管理；v33 重导出 ServiceState、ServiceStartType
├── wa-feature-tweak/    # 44 项元数据/事务（v33 未改后端）
├── wa-feature-defender/ # v32 独立 Defender 暂停/移除/还原后端（v33 未改后端）
├── wa-app/              # 组合根
│   ├── src/lib.rs       # v33 new/new_continue_session、日志门面、save_file_dialog/export_log_to/local_time_string/install_panic_hook；删 clear_log
│   ├── src/logging.rs   # v33 新增：会话轮换/迁移/环境头/panic hook/大小探针/导出 UTF-8 BOM+CRLF
│   └── src/daemon.rs    # v33 交接 env、continue session、daemon 日志
└── wa-ui/               # iced 0.14 桌面界面（零 unsafe）
    ├── src/main.rs      # v33 默认字体/字号、日志状态/导出事件、Tick 自动重读/排空导出结果、demo 钩子、最小宽度统计卡
    ├── src/theme.rs / icons.rs / logview.rs / plist.rs / detail.rs
    ├── src/m2/mod.rs / m2/managers_view.rs / m2/list.rs  # v33 服务状态/开关/启动方式、注册表文案
    └── src/pages/{tweaks,defender,logs,settings,automations,...}.rs # v33 logs 重写、defender 简化、settings 说明、小字号统一
.cargo/config.toml       # v33 新增：MSVC 静态 CRT
```

---

## 6. 已完成功能清单 vs 待办

### 已完成（等待用户验收 `v33-rc`）
- **M1**：实时进程表/分组/真实图标/右键/亲和性/P-E-HT/核心集/IO/内存/GPU/EcoQoS/防睡眠/撤销；28 类规则；ProBalance/SmartTrim/IdleSaver/性能模式/KeepAwake/计时器精度/响应度曲线；daemon 交接。
- **M2**：卸载/静默/强制/残留/监控；清理/注册表/快捷方式/空目录；哈希签名/粉碎；9 大系统管理+右键；备份恢复。v33 修服务管理 UX 与所有注册表入口文案。
- **Phase A**：统一 Prism 组件库、分页拆分、右键/托盘/命令面板/折叠侧栏/滑动控件/窗口拉伸尺寸记忆/RTSS 导出。
- **M3**：44 项可逆调优（中性标题+成对选项+搜索+第三状态具体化+原值回读/UTF-16 .reg/失败回滚/一键还原）；独立纯 Rust Defender 只读状态/官方 URI 暂停/回读/提醒；清单先行分阶段移除/还原（未真机点）。
- **v33-rc**：可读性全局字体/字号/对比/窄窗排版；设置页后台引擎解释；日志会话轮换/旧日志迁移/daemon 接续/环境头/异常头/上次+本次分段自动显示/原生导出（BOM+CRLF）/删除刷新与清空；Defender 一次确认+自动预检+重启后一键续跑+一键还原；服务运行开关+状态胶囊+启动方式分段+禁用启动提示+全部注册表按钮改名；静态 CRT 去 VC 依赖；154 测试全过、release/真 GUI 冒烟通过、PE 导出与导入校验通过。

### 待办 / 下一阶段
0. **下一轮先读 v33 附录**，尤其 §2 逐文件 API/行为变更、§3 真实 GUI 验证记录和未覆盖边界、§5 验收命令、§7 给下任的坑；历史 Defender 细节继续查 v32 附录 §4。
1. **等待用户实机验收 `v33-rc`**：
   - 用户明确说「通过」后才提交/push/打正式包；之前不提交。
   - 请重点复验：Win10 22H2 VM 新包是否不再缺 DLL；有完整 Defender 的机器上临时暂停/移除一次确认/重启续跑/还原；服务开关/启动方式/禁用提示；日志导出文件确实同时含上次与本次且中文/编码正常；字体主观舒适度与常用分辨率/DPI。
2. **若继续 v34 改动**：先看用户具体反馈；字体若仍被点名，要按页面/控件定点处理（不要盲换回更细字体或缩字号）；不要重走 v33 已移除的日志清空/刷新按钮。
3. **M4（硬件与游戏辅助）** 仍未开始，新独立 crate `wa-feature-gaming`，待用户需求。
4. 未纳入的 Defender 大范围高风险项（Security App 删除、UAC/VBS 等）保持不变，不因参考工具有就顺手加。

---

## 7. 标准构建、自检与部署命令（PowerShell）

```powershell
# 工作目录：D:\AI Work\WinAtelier
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline
cargo build --release --offline --bin winatelier
$py='C:\Users\Administrator\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe'
& $py .work\pe_imports.py target\release\winatelier.exe
& $py .work\pe_exports.py target\release\winatelier.exe

# 部署前必须先查进程；若用户在体验，不要强杀
Get-Process winatelier -ErrorAction SilentlyContinue
Copy-Item target\release\winatelier.exe dist\WinAtelier-Portable\winatelier.exe -Force
if (Test-Path dist\WinAtelier-Portable\data) { Remove-Item dist\WinAtelier-Portable\data -Recurse -Force }
New-Item -ItemType Directory dist\WinAtelier-Portable\data | Out-Null
(Get-Item dist\WinAtelier-Portable\winatelier.exe).Length
(Get-FileHash dist\WinAtelier-Portable\winatelier.exe -Algorithm SHA256).Hash.ToLower()
# BUILD-INFO.txt 必须 UTF-8 BOM + CRLF 写；data 必须 0 项
```

- 截图工具：`tools/capture-win.py`（约等 0.9 秒）、`.work/capture-wait.py`（等异步扫描/环境读，`--wait=3.2 --scroll=-N --resize=W,H` 用命令行参数传；自定义环境变量可能被 UAC 重启用丢/乱码）。Demo 钩子：`WINATELIER_DEMO_PAGE=tweaks|defender|logs|settings|uninstaller|services|components|...`（v33 新增 `services`/`components` 直接开 M2 系统管理子页；`WINATELIER_DEMO_LOG_PREV=1` 直接看日志上次页签）、`WINATELIER_THEME=light|dark`、`WINATELIER_LANG=zh|en`、`WINATELIER_DEMO_TUNE_CAT`、`WINATELIER_DEMO_TUNE_QUERY`。默认/最小宽度截图物理 1800×1125 / 1225×950（125% DPI）。
- `.work/pe_imports.py` 是纯 Python PE32+ 导入表解析（自写；不依赖 pefile），同时断言无 banned CRT DLL；`.work/pe_exports.py` 查导出。`.work/capture-wait.py` 与 `.work/crops/` 是工作区测试脚本/截图，不进入部署包。
- 改 `target\debug\data\settings.json` 必须 **UTF-8 无 BOM**；debug 数据在 `target\debug\data`，release 调试在 `target\release\data`，部署在 `dist\WinAtelier-Portable\data`，三者不要混用；最终 dist data 必须清空为 0 项。不要用 dist data 做测试。

---

## 8. 历史版本演进速查

- **Stage 0（`cd2d570`）**：技术地基，选定 iced 0.14。
- **v1–v12**：M1 Process Lasso 全功能、详情单 Canvas、逐行缓存、单实例、vendor 软件渲染补丁。
- **v13–v17-rc**：M2 竖切片、8 类残留、5 步向导、备份恢复、清理与系统管理。
- **v18–v25-rc**：wgpu+fallback、EmptyWorkingSet、图标/标题修复、顶层?浮层、撤销弹窗、按进程规则、EcoQoS。
- **v26–v29-rc**：胶囊开关、RTSS 导出、Shrink 修复、拉伸+尺寸记忆、PDH 磁盘、P/E/HT/SMT、清理7类/9 管理、原生文件选择框。
- **v30-rc**：Phase A 抽组件库/拆页、场景右键、增强托盘、可折叠侧栏、Ctrl+K 命令面板、切页转场。
- **v31-rc**：M3 44 项纯 Rust 可逆注册表调优、精确回滚与 UTF-16 `.reg`。
- **v32-rc**：44 项中性标题+双选项+搜索+第三状态；独立 `wa-feature-defender` 暂停与分阶段移除/还原；修复窄窗 Tick；152 测试。
- **v33-rc（当前）**：字体可读性全局升级、日志会话化+导出、后台引擎说明、Defender 一次确认、服务管理开关+启动方式+注册表文案、MSVC 静态 CRT；154 测试，release 11,465,216 字节，SHA-256 见 §2。

---

## 9. 给下一个 Agent 的开场接力提示词

> 先完整阅读 `docs/HANDOVER.md`（与 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md` 同步）、**`docs/v33-rc-交接附录-修改清单与验收.md`（镜像 `D:\AI Work\ProcessLasso\WinAtelier-v33-交接附录.md`）**，以及 v32 附录/UI 清单/ROADMAP/M3 验收。当前 `v33-rc` 已部署，等待用户验收。
> 1. 红线：用户说「通过」前不 commit/push/正式 zip；覆盖 dist 前查进程不强杀；dist data 清空为 0 项、BUILD-INFO BOM+CRLF；只有 `wa-win` 可 unsafe；不重跑 make-icon.py；离线 Cargo。
> 2. UI：字号最低正文/说明/按钮小字 12.5，默认/强调 `Microsoft YaHei UI`，颜色对比按 v33 `theme.rs`；只用标准组件；Shrink `center_y`；说明 WordOrGlyph；浮层顶层稳定；Tick 仅可见；不新增空转。
> 3. 日志：不要恢复刷新/清空按钮；会话是 `data\logs\current`（由上次轮入 `previous`），daemon 用 `WINATELIER_CONTINUE_SESSION=1` 续写同一会话；导出必须同时含 previous+current 且 UTF-8 BOM/CRLF；不要改变 previous 轮换顺序，否则用户上次使用日志会丢。
> 4. Defender：UI 是一次确认自动预检+阶段1、重启后无二次确认续阶段2、一键还原；后端安全门禁/备份/回读不可为了“简单”删；不自动重启、不杀 MsMpEng、不绕 Tamper Protection、不碰 UAC/VBS/Update/Security UI。
> 5. 服务：运行用 switch，启动方式用 auto/manual/disabled 分段高亮当前，别再放独立“禁用/停止”两个都像可点的按钮；全部“打开注册表位置”不要再写“注册表/在注册表中打开”。
> 6. 便携：`.cargo/config.toml` 的 `+crt-static` 必须保留；改链接/资源后跑 `.work/pe_imports.py`（无 VCRUNTIME*/MSVCP*/UCRT/api-ms-win-crt-*）与 `.work/pe_exports.py`（唯一 RTSSHooksCompatibility=0）；Win10 22H2 仍待用户 VM 复验。
> 7. 当前自动门禁：fmt ✅、clippy 0 警告 ✅、154 tests ✅、release 11,465,216 bytes/SHA-256 `44e3a5db…2b48` ✅、真 release GUI 截图成功；本机无 WinDefend/WMI、无 Win10 VM，禁止把只读/模拟验证说成真机破坏性验证。下一轮改代码后必须重新跑全部门禁并更新本文+附录+镜像。
