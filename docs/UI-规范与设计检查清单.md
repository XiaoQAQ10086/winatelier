# WinAtelier UI 规范与设计检查清单

> 目的：防止后续切换 Agent / 模型或新增页面时重复出现按钮错位、文字裁切、中文豆腐块、图标斑点、滚动卡顿、窗口回跳等问题。**每次改 UI 或发布 RC 前必须逐条核对本清单。**
>
> 当前 v65-rc（同时已固化至仓库根目录 [`AGENTS.md`](../AGENTS.md)）：**UI 框架为 GPUI (`gpui-kit 1.1.0` + Windows 原生 DirectWrite + D3D11)，全面采用 Apple macOS Sonoma/Sequoia 视觉与流体动效语言**。核心新增铁律：
> - **防右侧贴边铁律（全站通用）**：`main.rs` 切页 `.with_animation(...)` 必须包在非动画 `.flex_1().min_h_0().min_w_0().w_full().overflow_hidden()` 内，外层右侧留白 `22px`；所有页面/子页/卡片根容器禁用裸 `.size_full()`，必须带 `.min_w_0().overflow_hidden()`；所有多列网格格子与工具栏输入框必须带 `.min_w_0()`；滚动条 `16px` 留白必须加在滚动容器的**内部子元素**上；`uniform_list` 表格右侧预留 `pr(px(18.))`。
> - **系统管理统一交互规范**：独立一级页面「系统管理」（含「计划程序任务管理」）；全标签统一 30×30 真实软件图标底座 + 苹果胶囊开关 + 固定列宽对齐的「打开文件位置（96px）」「打开注册表条目（108px）」（无条目置灰占位不偏移）+ 纯代码绘制红色矢量垃圾桶按钮（`trash_icon_button`）；每一行均支持右键详细菜单（含定位并卸载所属程序）；支持「隐藏 Microsoft 条目」一键过滤；计划程序任务管理采用 2 行零换行排版（第 1 行名称+状态+触发条件，第 2 行程序说明、无说明则留白）。
> - **GPUI 圆角与模态安全铁律**：圆角弹窗内顶部子元素禁止叠无圆角 `.bg(...)` 且避免 `inset: true` 阴影（防止矩形裁剪露直角）；全部 Win32 模态文件对话框与 `PrintWindow` 必须运行在 `background_executor`（受 `arch_guard` 第 5 项测试强约束）。
> - 历史说明（v61–v64 已全部合并）：温暖中性分组画布（浅 `#f2f2f7` / 深 `#141416`）、Apple System Blue（`#007aff` / `#0a84ff`）、发丝线描边与层级阴影；临界阻尼弹簧 + 四次方缓出曲线；侧边栏 `236px` 4 组 `3/3/3/3` 对称；`Ctrl+K` 轻柔毛玻璃居中搜索并强制索引全站全部页面与选项；内存整理（Mem Reduct 8 项内核区域）、WebView2 在线下载与精简、备份与还原、硬件概览（9 按钮 + 矢量图标）、系统调优、电源计划默认 AC/DC + 便携导入导出；Release 构建后用 `mt.exe` 将 `crates/wa-ui/assets/winatelier.manifest` 合并至资源 `#1`。配套历史附录：[v46-rc 附录](v46-rc-交接附录-工作台改名与卸载详情及系统清理重排.md)、[v35-rc 附录](v35-rc-交接附录-修复清单与验收.md)。

## 1. 按钮与文字统一规范（唯一标准组件库：`crates/wa-ui/src/widgets.rs`）

> **强制约定**：新增或修改任何页面（含 M3/M4）时，必须直接复用 `crate::widgets::{action_button, danger_button, small_button, toolbar_button, switch_button, segmented_control, paired_choice_control, settings_card, settings_row, stat_card, pill, divider, context_menu_overlay, command_palette_overlay}` 与 `crate::icons::{sliding_tabs, sliding_segmented, sliding_segmented_toned, switch_toggle}` 以及 `crate::theme::prism_checkbox`，禁止在各页面手写重复按钮或未修饰的默认 `checkbox`。

| 类型 | 统一高度 | 水平内边距 | 字号与字重 | 对齐 | 换行策略 |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 顶部/主工具栏按钮（`toolbar_button`） | `CTRL_H`（36px） | 自定宽度（留 ≥16px 余量） | `13.0` | `.center(Length::Fill)` | `Wrapping::None` |
| 主/次操作按钮（`action_button` / `tool_btn`） | `32.0px` | 左右 `14.0px`（`Shrink` 宽） | `12.0` + `medium()` | `.center_y(Length::Fill)` | `Wrapping::None` |
| 卡片内小按钮（`small_button`） | `34.0px` | 显式宽（中文字 ×12 + 24px） | `12.0` | `.center(Length::Fill)` | `Wrapping::None` |
| 页面顶层 Tab（`m2::tab_btn`） | `32.0px` | 左右 `14.0px`（`Shrink` 宽） | `12.5` + `medium()` | `.center_y(Length::Fill)` | `Wrapping::None` |
| 二级切换按钮（`mode_btn` / `sub_btn` / `pass_btn`） | `28.0px` | 左右 `10–12px`（`Shrink` 宽） | `12.0` + `medium()` | `.center_y(Length::Fill)` | `Wrapping::None` |
| 胶囊开关（`switch_button` / `switch_control_with_state`） | `42×24px`（带当前态胶囊标签） | 无外框矩形 | 状态胶囊 `11.5` Medium | Canvas 独立胶囊动效 | 系统调优所有二元开关与 14 项系统/服务开关统一采用 |
| 多档分段选择（`icons::sliding_segmented_toned`） | `32px` 内容 + 4px 轨道内边距 | 等宽分段 | `12.0` Medium/SemiBold；选中侧填充、未选侧描边/文字 | Canvas 居中 + `Shaping::Advanced` | 仅用于 3–4 档多选项（如 4 档 UAC、3 档任务栏合并），标签短而明确、不截断 |
| 危险确认按钮（`widgets::danger_button`） | `32.0px` | 左右 `14.0px`（`Shrink` 宽） | `12.0` + `medium()` | `.center_y(Length::Fill)` | `Wrapping::None`，仅高危确认/最终删除确认 |
| 多行说明文字（卡片副标题 / 提示） | 自适应 | — | `11.5–12.0` | 左对齐 | **必须** `.wrapping(Wrapping::WordOrGlyph)` |

**禁止项**：
- **禁止**在未显式指定 `width(Fixed/Fill)` 的 `Shrink` 宽度按钮内写 `.center(Length::Fill)`（`center(Length::Fill)` 会强制内部 `width = Length::Fill`，与同行 `space::horizontal()` 竞争导致按钮被压窄、文字溢出按钮外框！`Shrink` 按钮必须用 `.center_y(Length::Fill)`，仅固定/撑满宽度的按钮才用 `.center(Length::Fill)`）
- **禁止**把胶囊开关套在 `button(...).style(ghost_button)` 里（悬停会出现突兀长方形底框）；必须使用 `icons::switch_toggle`
- 禁止给含中文的按钮写 `< 28.0px` 高度或 `size < 11.5`
- 禁止给含中文的说明段省略 `.wrapping(Wrapping::WordOrGlyph)`（`iced` 默认按单词换行，无空格中文会横向裁切）
- 禁止在多行 `segmented_control` 里让末行按钮拉伸得比第一行宽：不足列数时补 `space::horizontal().width(Length::Fill)`
- **系统调优严格区分开关与选择题**：真二元开/关项使用胶囊开关（显式核对极性，避免「关闭/禁用」项误显为开），凡属 A vs B 模式/对齐/样式/策略项（如任务栏居中/靠左、资源管理器启动位置、经典/新版右键菜单、经典/新版音量条、BBR2/CUBIC 等）必须使用 `sliding_segmented_toned` 分段选择题，禁止强塞进开/关按钮；风险/重启提示放标题行或说明附近，不叠在右栏控件上方
- 非二元/第三状态不得硬选一侧冒充当前状态：开关保持关闭态并在状态胶囊显示「自定义/未知」或具体值；读取失败如实显示错误并禁用该项，不猜默认值
- 危险选项色只能通过标准 `paired_choice_control` 的 `danger_idx` / `sliding_segmented_toned` 使用；危险确认按钮只能调用标准 `danger_button`，普通操作保持主题强调色

## 2. 中文渲染与 Canvas 规范

- **任何可能包含中文的 `canvas::Text` 必须用 `Shaping::Advanced`**（`Shaping::Basic` 不做 CJK 字体回退，会把「位」等汉字渲染成 `□` 方框）
- Canvas 列表禁止每行拆 `draw_with_bounds` 建独立蒙版；所有可见行画进**单个 `Frame`**，由层视口统一裁剪
- 图标绘制坐标使用 `.round()` 对齐整数像素
- 若需悬浮层（如 `?` 问号说明框），**必须**放在独立的 `iced::widget::stack` 顶层容器里，禁止画在同一 `canvas::Frame` 里（`iced` 总是先画 `primitives` 再画 `text`，同层矩形会被按钮文字穿透）
- **组件树结构必须稳定**：使用 `stack![base, overlay]` 时，无论 `overlay` 是否显示都要保持 `stack` 形状（无内容时放零宽 `space`），否则 `iced` 会销毁重建 `Canvas::State` 导致 `scroll_y` 清零回跳

## 3. 窗口标题、图标与托盘规范

- **窗口标题与托盘 Tooltip 只保留 `"WinAtelier"`**，不要拼接 `"· 进程管理"`
- **禁止**把 `from_rgba` 的 64×64 位图传给 `winit` 的 `window::Settings::icon`（`winit` 的 `CreateIcon` AND 掩码错误会导致任务管理器子行出现橙色噪点斑块）；必须设 `icon: None`，在 `wa-win` 中从嵌入式 PE 资源 `1` 用 `LoadImageW(LR_DEFAULTCOLOR | LR_SHARED)` 同时设置 `WM_SETICON`（`ICON_SMALL`/`ICON_BIG`）与 `SetClassLongPtrW`（`GCLP_HICON`/`GCLP_HICONSM`）
- 进程列表与卸载器图标提取必须经过 `wa-win::icons::extract_file_icon_rgba`（支持环境变量展开、MSI `ProductIcon`、`LoadImageW` 兜底、`a < 16` 防反预乘噪点放大）
- 图标缓存必须使用跨页面存活的缓存（`thread_local!` 或后台预热），**禁止**放在会随 `Page` 切换销毁的 widget `State` 里

## 4. 性能与内存规范

- 渲染后端为 **GPUI (`gpui-kit 1.1.0` · DirectWrite + D3D11)**，长列表（进程管理、已安装程序、清理结果、电源计划、会话日志）均使用虚拟化 `uniform_list`
- 进程/应用/浏览器图标统一经 `icons::rgba_to_render_image` 转换为 BGRA `Arc<RenderImage>` 并做进程级缓存，切页不销毁、滚动不阻塞
- 导出 PE 数据符号 `RTSSHooksCompatibility = 0`（`wa-win` 定义 + `wa-ui/build.rs` 链接 `/EXPORT:RTSSHooksCompatibility,DATA`），避免微星小飞机（RTSS）自动注入 OSD 遮挡界面
- 动效（胶囊开关、侧边栏指示条、切页过渡、指标条插值）**必须**在收敛后立即停止请求重绘 / 退订 `window::frames()`，保证空闲 CPU 保持 `< 0.1%`
- Defender 到期提醒只允许挂钩现有可见 1s `Tick` 与现有 Notice，不新增定时器/后台轮询线程/空闲帧
- 滚动列表（`plist.rs`、`detail.rs`、`m2/list.rs`）采用低延迟高阻尼惯性滚动（`0.42` 收敛、`diff < 0.5` 精确归零）
- 最小化或隐藏到托盘时，边沿触发一次 `wa_app::trim_self_working_set()`（`EmptyWorkingSet(GetCurrentProcess())`）压缩冷 UI / GPU 内存页，后台引擎线程保持正常运行
- 切页时禁止在 `SetPage` 里同步阻塞调用 `refresh_now()` 或 `PrivateExtractIconsW`
- 主窗口发现必须优先可见顶层窗口（`wa-win::tray::main_window()` 已修）：纯按面积最大在最小 980px 宽时可能选中不可见大 helper 窗口，导致 `main_window_visible()==false`，现有 Tick 不再排空后台结果，页面卡在加载态

## 5. 发版 / 交接前必查项

- [ ] `cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --workspace --all-targets --offline -- -D warnings` 通过（0 警告）
- [ ] `cargo test --workspace --offline` 通过（0 失败）
- [ ] 检查是否有 `winatelier.exe` 正在运行，确认未占用后再覆盖 `dist\WinAtelier-Portable\winatelier.exe`
- [ ] 确认 `dist\WinAtelier-Portable\data\` 为空目录
- [ ] 未获用户明确「通过」前，**绝不**执行 `git commit`、`git push` 或正式发布打包
- [ ] M3 调优/Defender 改动需真实 GUI 检查浅/深色、中英文、四类全部条目、搜索、滚到底部与 980×760 最小宽度；Defender 危险按钮只由用户以后实机点击，自动测试只用模拟后端
- [ ] **快捷搜索全覆盖铁律**：凡新增任何页面、开关、清理项或功能入口，必须同步注册进 `crates/wa-ui/src/main.rs` 的 `palette_items()`，确保 `Ctrl+K` 快捷搜索能以关键词直达
- [ ] 核对 PE 导出唯一 `RTSSHooksCompatibility` 且数据值 `0`；核对清单 `#1` 同时包含 `requireAdministrator`、`Microsoft.Windows.Common-Controls 6.0.0.0`（否则 GPUI 启动报 `TaskDialogIndirect in comctl32.dll` 找不到入口点）与 `SegmentHeap`；核对 `BUILD-INFO.txt` UTF-8 BOM + CRLF 与最终大小/哈希
