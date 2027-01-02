# WinAtelier Project Engineering & UI Anti-Regression Rules (`AGENTS.md`)

> 本文件为 WinAtelier 仓库级永久约束规范。**所有接力 Agent 与模型在修改任何代码前必须完整遵守以下铁律，并在修复任何 BUG 时举一反三检查全站所有同类页面，严禁只修单点。**

---

## 1. 硬架构与安全红线（`crates/wa-ui/tests/arch_guard.rs` 自动门禁）

1. **层级隔离**：`unsafe` 代码仅允许存在于 `crates/wa-win`；`crates/wa-ui` 严禁直接导入或调用 `wa-win`，所有系统调用必须经 `wa-app` 门面转发。
2. **严禁在 GPUI UI 线程同步调用 Win32 模态对话框**：
   - `GetOpenFileNameW` / `GetSaveFileNameW`（`wa_app::pick_file_dialog*` / `wa_app::save_file_dialog*`）会在当前线程启动嵌套 Win32 消息循环，若在点击回调中同步调用会与 GPUI 外层 `App` 的 `RefCell::borrow_mut()` 冲突导致 `RefCell already borrowed` 闪退。
   - **铁律**：全部文件选择/保存对话框必须运行在 `cx.background_executor().spawn(...)` 中，且底层已自动初始化 RAII STA COM（`ComGuard`）；更新输入框需通过 `window.window_handle()` + `cx.update_window(...)` 安全回写。
   - `PrintWindow`（`capture_blurred_backdrop`）同样必须在 `background_executor` 中捕获后再打开 Spotlight；`ShellExecuteExW` 不得在 UI 线程带 `SEE_MASK_NOASYNC`。
3. **UTF-8 字符串切片安全**：对任何注册表值、硬件字符串、安装日期、路径执行字节切片 `&s[a..b]` 前，**必须**先校验 `s.is_ascii()` 或 `s.is_char_boundary(idx)`（或改用 `s.as_bytes().get(..)`），杜绝中文/非 ASCII 注册表数据触发运行时 Panic。
4. **DWM 隐身窗口过滤**：进程列表判断「应用」分类时，必须通过 `DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED = 14)` 过滤隐身 UWP 壳宿主，并在 `process_model.rs` 中将 `TextInputHost.exe` 等 SystemApps 壳宿主固定排除在「应用」分类之外。

---

## 2. GPUI 0.3 / Taffy 布局与防贴边铁律（血泪教训，全站通用）

1. **杜绝任何页面右侧贴边 / 裁切（全站统一）**：
   - 主窗口外壳（`main.rs`）外层左右留白 `pl(px(14.))` + `pr(px(22.))`，且 `.with_animation(...)` / `.with_spring(...)` **必须**包在一层非动画的 `.flex_1().min_h_0().min_w_0().w_full().overflow_hidden()` 容器内（GPUI `AnimationElement` / `SpringAnimationElement` 不传递 `min_w_0()` 约束）；页面/弹窗入场位移**必须**使用 `.relative().top(px(...))`，禁止使用 `.pt(...)` / `.mt(...)` 导致过渡期间 `uniform_list` 逐帧高度重排。
   - **每个页面、每个子 Tab、每张外层 `card()` 根容器** 禁止写裸 `.size_full()`，必须写 `.flex_1().min_h_0().min_w_0().w_full().overflow_hidden()`。
   - **每个水平 `flex_row()` 内的弹性列、输入框包裹层、多列网格卡片（如 3 列垃圾/注册表格子）** 必须带 `.flex_1().min_w_0()`，文字必须带 `.truncate()`，防止超长中文把整张卡片撑出右边界。
   - **滚动条通道必须放在滚动区内部子容器上**（如 `div().overflow_y_scrollbar().child(list.pr(px(16.)))`），而非只给外层套 `pr`，确保卡片右边框和最右侧按钮永远与滚动条保持 16px 呼吸间距。
   - `uniform_list` 表格的表头与行右侧必须预留 `pr(px(18.))`~`pr(px(20.))` 避免右对齐列紧贴卡片右边缘或被滚动条遮挡，且**全站所有 `uniform_list` 虚拟列表必须通过 `widgets::uniform_list_with_scrollbar` 挂载常显可拖拽垂直滚动条**（`Scrollbar::vertical(handle).mode(ScrollbarMode::Always)`），严禁出现只能靠滚轮慢滑的无滚动条列表。
2. **圆角容器防「圆角旁露直角」铁律**：
   - GPUI 0.3 的 `.overflow_hidden()` 仅执行**矩形裁剪**，不会按 `border_radius` 裁剪子元素。
   - 圆角弹窗/卡片（如 `palette-dialog` `.rounded(px(20.))`）内部紧贴顶部的子容器**禁止**再叠加不带圆角的独立 `.bg(...)`，且外层 `BoxShadow` 避免使用 `inset: true`。
3. **弹窗背景滚动锁定**：所有全屏遮罩（Spotlight、更新弹窗、卸载向导、电源导入/导出弹窗、电源浮动下拉菜单、右键菜单）必须挂载 `.occlude().on_scroll(|_, _, cx| cx.stop_propagation())`，并统一采用 `modal_scrim(p)` / `floating_surface(p)`。
4. **绝对定位浮层防 0px 塌缩铁律**：`.absolute()` 浮层（如下拉菜单）严禁仅靠 `.max_h(...)` 直接挂 `.overflow_y_scrollbar()`（Taffy 会将高度塌缩为 `0px`）；内容未超上限时直接自然撑开，超过上限时显式设 `.h(px(...))` 并在内层挂 `.flex_1().min_h_0().overflow_y_scrollbar()`。

---

## 3. Apple 视觉层级、即时物理反馈与跟手弹簧动效铁律（全站 UI 交付标准）

> 完整参数表、正反代码模板与交付核对清单见 [docs/UI-规范与设计检查清单.md](docs/UI-规范与设计检查清单.md)。任何修改 `crates/wa-ui` 的 Agent / 模型均须严格遵守以下三条铁律。

1. **4 级视觉层级与统一材质令牌（`crates/wa-ui/src/theme.rs` + `widgets.rs`）**：
   - 严禁在业务页面硬编码浮层底色、阴影或开关关闭轨道色，必须复用统一令牌：
     - **L0 窗口画布**：`p.bg`（浅 `#f2f2f7` / 深 `#141416`）
     - **L0.5 侧边栏结构材质**：`sidebar_surface(p)` + `hairline_border(p)` + `card_shadows(p)`（略沉稳于主工作区卡片，拉开导航与内容的主次空间关系）
     - **L1 主内容卡片**：`widgets::card()`（`p.surface` + `hairline_border(p)` + `rounded(px(14.))` + `card_shadows(p)` 双层柔和投影）
     - **L2 内嵌分组卡片**：`widgets::inset_card()`（浅色 `with_alpha(p.fg, 0.028)` / 深色 `p.surface_2` + `rounded(px(10.))`）
     - **L3 浮层与弹窗**：统一 `floating_surface(p)` + `hairline_border(p)`；下拉/右键/悬浮提示框使用 `popover_shadows(p)`；居中模态窗使用 `rounded(px(18.))` + `modal_shadows(p)` + `modal_scrim(p)`。
   - **开关关闭态轨道统一**：全站所有 `switch_toggle` 关闭轨道**必须**传入 `theme::switch_track_off(p)`（深 `#3a3a44` / 浅 `#d1d1d6`），严禁传入 `p.surface_2`（会在深色 `inset_card` 中隐身）或旧值 `0xadbdd2`。
   - **按钮与文字层级统一**：主动作 `action_button(..., true)`、次动作 `action_button(..., false)`、高危/不可逆二次确认**必须**使用 `danger_button(...)`（或系统管理 `trash_label_button` / `trash_icon_button`）；文字遵循页面主标题 `20px` SemiBold / 卡片节标题 `14–15px` SemiBold / 正文 `13px` / 副标题与辅助说明 `12.5px` Muted / 元数据与徽章 `12px`。
2. **即时物理按压反馈（零死点铁律）**：
   - 响应必须在指针按下瞬间（`.active(...)`）触发，禁止等到释放才给视觉反馈。
   - 全部共享按钮与砖块/核心格控件必须挂 `.relative()`，按下瞬间执行物理 `1px` 键帽下沉 + 投影塌陷（`.active(move |s| s.bg(active_bg).shadow(Vec::new()).top(px(1.)))`），纯视觉偏移、零布局重排。
   - 全站**每一处**带 `.cursor_pointer()` 的交互元素（列表行、表头排序、分组折叠头、侧边栏项、下拉触发框、弹窗关闭按钮、展开胶囊等）**必须**同时配备 `.hover(...)` 与 `.active(...)`（列表行统一用 `row_hover_bg(p)` / `row_press_bg(p)`，中性图标与胶囊用 `subtle_hover_bg(p)` / `subtle_press_bg(p)`）。
3. **跟手的弹簧物理动效与克制边界（`crates/wa-ui/src/icons.rs`）**：
   - 统一使用 GPUI 0.3 原生速度保持解析弹簧 `.with_spring(...)`（支持中途打断、自动响应系统 `reduce_motion`、收敛后 **0% 空闲 CPU**）；禁止为普通交互新写硬编码固定时长的 `with_animation(...)` 或 `ease-in` 曲线。
   - **5 档唯一弹簧令牌**（禁止私造零散 `SpringConfig`）：
     - `spring_tactile()`（`k=620, c=40`）：胶囊开关（单弹簧相位锁定轨道渐变 + 飞行微拉伸）、页签指示条（`sliding_tabs` X 与宽度双弹簧同步形变）、分段控件与侧边栏 `nav_rail`。
     - `spring_popover()`（`k=560, c=46`）：右键菜单、触发框锚定下拉（按向上/向下展开方向顺向滑出）、状态通知条。
     - `spring_spotlight()`（`k=720, c=54`）：高频快捷键 `Ctrl+K` 快捷搜索（极速临界阻尼，不拖慢键盘流）。
     - `spring_sheet()`（`k=420, c=41`）：主内容**方向性**切页（`page_transition_dir`）与所有居中弹窗入场。
     - `spring_meter()`（`k=240, c=31`）：CPU / 内存 / 磁盘实时仪表条。
   - **GPUI 0.3 `with_spring` 3 条硬语法铁律**：
     - 一次性入场动画必须带递增 `gen` 编号且按 **`.to(1.0_f32).from(0.0_f32)`** 链式顺序调用（`SpringAnimation::new` 先 `.to` 后 `.from`）；持久状态控件保持稳定 `ElementId` 且不设 `.from(...)`。
     - 同一元素同时挂 `.id(elem_id)` 交互与 `.with_spring(spring_id, ...)` 时，两者 `ElementId` **必须不同**（如 `format!("{elem_id:?}-spring")`），避免覆盖 GPUI 状态槽。
     - 双弹簧嵌套须先把内层弹簧子元素 `.child(...)` 挂入外层 `Div`，再对外层调用 `.with_spring(...)`。
   - **克制边界**：高频数据表格行（进程/卸载/清理/系统管理）与悬浮提示框**禁止**加错峰弹跳或入场延迟；一个容器只允许一层入场动效（禁止父弹窗动画再叠子项 stagger）。

---

## 4. 系统管理与全站 UI 一致性规范

1. **系统管理统一行规范（`crates/wa-ui/src/m2/managers.rs`）**：
   - 每行左侧统一 30×30 圆角软件图标底座（真实 `.exe`/`.png`/`.ico` 图标，无图标时优雅回退矢量图标）。
   - 可启停项（启动项、系统服务、计划程序任务管理、右键菜单）统一采用 **苹果胶囊开关（`switch_toggle`）**。
   - 右侧操作区固定列宽对齐，**永不因某项缺失而隐藏占位导致上下行错位**：
     - `打开文件位置`（固定 `96px`，无文件路径时显式置灰不可点）
     - `打开注册表条目`（固定 `108px`，无注册表项时显式置灰不可点）
     - 红色纯代码矢量垃圾桶 +「卸载」文字按钮（`trash_label_button`，`74×32px`，统一覆盖系统管理全部 8 个页签；其中「商店应用」移除「重置」按钮并执行四步零残留卸载；计划任务行不放置「运行」按钮；不可删除项显式置灰）
   - **系统服务区分服务与驱动程序**：`系统服务` 顶部提供 `全部 / 系统服务 / 驱动程序` 三段切换条并展示服务类型徽章（内核驱动 / 文件系统驱动 / 独立进程服务 / 共享进程服务）；全站所有进程列表、系统管理行、卸载列表、清理结果与电源计划行悬停统一呈现淡蓝色底高亮（`with_alpha(p.accent, dark ? 0.14 : 0.08)`）。
   - **每一行必须支持右键菜单**（`MouseButton::Right`），提供详细控制项以及「定位并卸载所属程序」。
   - 支持 **「隐藏 Microsoft 条目」** 一键过滤（覆盖计划程序任务管理、系统服务、启动项、商店应用；**右键菜单界面不显示该过滤按钮**）。
   - **计划程序任务管理**固定 2 行无换行排版：第 1 行「任务名 + 状态徽章 + 触发条件徽章」，第 2 行「程序说明（无说明则保持空白占位，禁止显示占位废话）」。
   - **备份归口统一**：清理与卸载备份统一归口在左侧「备份与还原」页面（与系统调优历史记录同页管理），「系统管理」不再保留单独的「清理备份」页签；**Defender 卸载为不可逆操作，不提供还原按钮**。
   - **系统清理铁律**：注册表清理在扫描阶段必须先调用 `wa_win::reg::can_delete_key_tree` / `can_write_value` 过滤 `TrustedInstaller` / ACL 锁定键，避免扫描出大量 `ERROR_ACCESS_DENIED (5)` 无法清理的假阳性；垃圾与注册表扫描结果一律**默认全选**；扫描后「立即扫描」置灰不可点，直到切换分类、修改勾选类别、返回类别选择或清理完成。
2. **强制 `Ctrl+K` 快捷搜索全覆盖**：每新增任何一级页面、子页签、开关或核心动作，必须同步登记到 `crates/wa-ui/src/main.rs::palette_items()`。
3. **禁止第三方抄袭感标识**：系统调优/工具文案一律自然中文，不出现源工具名（如 `dism++` 等）。

---

## 5. 每次改动的强制发布验收门禁

1. `cargo fmt --all -- --check` 零差异
2. `cargo clippy --workspace --all-targets --offline -- -D warnings` 零警告
3. `cargo test --workspace --offline` 全部通过（含 `arch_guard`）
4. 若改动涉及 `crates/wa-ui`，交付前须逐条完成 [docs/UI-规范与设计检查清单.md](docs/UI-规范与设计检查清单.md) 中的 4 级视觉层级、对齐/滚动留白、`.cursor_pointer()` 按压反馈全覆盖与弹簧物理动效核验
5. `cargo build --release --offline --bin winatelier` 后，用 Windows SDK `mt.exe` 将 `crates\wa-ui\assets\winatelier.manifest` 合并至资源 `#1`
6. PE 校验 5 项全绿：`HAS_CC6=True`、`HAS_ADMIN=True`、`HAS_SEGHEAP=True`、`HAS_RTSS=True`、`HAS_VCRUNTIME=False`
7. 确认无正在运行的 `winatelier.exe` 后再覆盖 `dist\WinAtelier-Portable\winatelier.exe`，更新 `BUILD-INFO.txt`（UTF-8 BOM + CRLF）
8. 同步更新 `docs/HANDOVER.md` 并逐字节镜像至 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`（校验 `HANDOVER_MATCH=True`）
9. 未经用户明确要求，禁止自动 `git push` 或发布 GitHub Release 资产包
10. 每次在 `dist\` 打包生成新的 ZIP 时，必须先删除上一轮遗留的旧版本 `dist\*.zip`，`dist\` 仅保留当前最新一版 ZIP
