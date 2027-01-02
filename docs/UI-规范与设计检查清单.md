# WinAtelier UI 开发规范与设计检查清单（GPUI 0.3 永久版）

> **用途**：本文件是 WinAtelier 的权威前端开发与验收手册，与仓库根目录 [`AGENTS.md`](../AGENTS.md) 配套生效。**任何接力 Agent 或 AI 模型在新增页面、修改样式、调整弹窗或编写动效前必须先通读本手册，交付前逐项核对第 6 节检查清单。**
>
> **当前技术栈（V 0.2.0 起，旧版 `iced` / `Canvas` 规范已彻底退役）**：
> - UI 渲染：**GPUI 0.3（`gpui-kit 1.1.0`）+ Windows 原生 DirectWrite（`Microsoft YaHei UI`）+ D3D11 硬件加速**
> - 设计语言：**Apple macOS 4 级材质层级 + 严密视觉对齐 + 按下即响应物理反馈 + 速度保持弹簧物理动效**
> - 唯一共享原语入口：[`crates/wa-ui/src/theme.rs`](../crates/wa-ui/src/theme.rs)、[`crates/wa-ui/src/widgets.rs`](../crates/wa-ui/src/widgets.rs)、[`crates/wa-ui/src/icons.rs`](../crates/wa-ui/src/icons.rs)

---

## 1. 视觉层级与材质设计令牌（`theme.rs` + `widgets.rs`）

严禁在业务页面手写裸颜色、裸阴影或平行样式体系，必须复用 `theme.rs` 与 `widgets.rs` 令牌。

### 1.1 4 级材质与投影层级表

| 层级 | 语义 | 标准令牌 / 构造器 | 浅色主题 | 深色主题 | 用途 |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **L0** | 窗口底布 | `p.bg` | `#f2f2f7` | `#141416` | 应用根窗口背景 |
| **L0.5** | 结构导航层 | `sidebar_surface(p)` + `hairline_border(p)` + `card_shadows(p)` | `#f6f6fa` | `#18181c` | 左侧 `236px` 导航栏（略沉稳于主卡片，建立主次空间感） |
| **L1** | 主工作区卡片 | `widgets::card()`（含 `card_shadows(p)` + `rounded(px(14.))`） | `#ffffff` + 双层柔和投影 | `#1e1e22` + 暗影接触 | 页面主体卡片、KPI 卡片、列表容器 |
| **L2** | 内嵌分组卡 | `widgets::inset_card()`（`rounded(px(10.))`） | `with_alpha(p.fg, 0.028)` | `p.surface_2`（`#28282e`） | 嵌套于 L1 卡片内的子项、配置行、详情组 |
| **L3a** | 浮动弹出层 | `floating_surface(p)` + `hairline_border(p)` + `popover_shadows(p)` | `rgba(255,255,255,0.96)` | `rgba(35,35,40,0.96)` | 电源浮动下拉、右键菜单、悬浮 `?` 提示框 |
| **L3b** | 居中模态弹窗 | `floating_surface(p)` + `rounded(px(18.))` + `modal_shadows(p)` + `modal_scrim(p)` | 同上 + `rgba(0,0,0,0.28)` 遮罩 | 同上 + `rgba(0,0,0,0.52)` 遮罩 | 更新弹窗、卸载向导、电源导入/导出确认窗 |

### 1.2 排版字号与对比度阶梯

| 角色 | 字号 | 字重 | 颜色令牌 | 规范要求 |
| :--- | :--- | :--- | :--- | :--- |
| 页面主标题 | `20px` | `font_semibold()` | `p.fg` | 全部 12 个一级页面统一字号，与右侧操作按钮 `items_center()` 基线居中 |
| 弹窗标题 | `16px` | `font_semibold()` | `p.fg` | 配合右侧关闭按钮或版本徽章 |
| 卡片节标题 | `14–15px` | `font_semibold()` | `p.fg` | 卡片顶部主标题 |
| 列表主文案 / 按钮文字 | `13px` | `font_semibold()`（按钮/选中态）或常规 | `p.fg` / `p.body` | 按钮文字不换行，长名称配 `.truncate()` |
| 页面副标题 / 辅助说明 | `12.5px` | 常规 | `p.muted` / `p.body` | 多行说明须配 `.whitespace_normal()` 与 `line_height(px(18..19))` |
| 元数据 / 小节标签 / 徽章 | `12px` | `font_semibold()`（标签/徽章） | `p.muted` 或语义色 | 状态徽章统一 `widgets::pill(label, fg, with_alpha(fg, 0.14))` |
| KPI 大数值 | `26px` | `font_semibold()` | `p.fg` | `line_height(px(29.))`，与单位 `13px` 底部对齐 |

### 1.3 标准组件与控件语义红线

- **按钮层级**：
  - 主动作：`widgets::action_button(id, label, glyph, true, on_click)`（`32px` 高，`rounded(9.)`，强调色实心填充）
  - 次动作：`widgets::action_button(id, label, glyph, false, on_click)` 或 `widgets::small_button`（固定宽） / `widgets::toolbar_button`（`CTRL_H = 36px`）
  - 高危 / 不可逆二次确认：**必须**用 `widgets::danger_button(...)`（例如设置页二次确认卸载、WebView2/Edge 彻底卸载、Defender 卸载）；系统管理删除/卸载列统一用 `widgets::trash_label_button`（`74×32px`）或 `widgets::trash_icon_button`（`32×32px`），禁止把高危确认做成普通白色次按钮。
- **胶囊开关轨道红线**：
  - 全站所有 `icons::switch_toggle(...)` 的 `track_off` 参数**必须**统一传 `theme::switch_track_off(p)`（深色 `#3a3a44` / 浅色 `#d1d1d6`）。
  - **严禁**传入 `p.surface_2`（会在深色 `inset_card` 中与底色完全融合隐身）或硬编码旧蓝灰 `0xadbdd2`。
- **系统调优「开关 vs 分段选择题」红线**：
  - 真二元开/关项使用 `widgets::switch_control_with_state`（胶囊状态标签 + 胶囊开关），严格核对极性避免「禁用项显示为开启」。
  - 凡属 A vs B 模式/对齐/样式/策略项（任务栏居中/靠左、经典/新版右键菜单、BBR2/CUBIC、多档 UAC 等）**必须**使用 `icons::sliding_segmented_toned`。
  - 读到未知/第三方自定义状态时不得强选某一侧，保持未选/关闭态并在状态标签如实标明「自定义/未知」。

---

## 2. GPUI 0.3 / Taffy 布局与视觉对齐铁律

### 2.1 防右侧贴边、防溢出与防滚动条遮挡

1. **窗口外壳与动画隔离**：主窗口左右留白 `pl(px(14.))` + `pr(px(22.))`；任何 `.with_spring(...)` / `.with_animation(...)` **必须**包在一层非动画的 `.flex_1().min_h_0().min_w_0().w_full().overflow_hidden()` 容器内（动画包装元素不会向内传递 `min_w_0()`）。
2. **禁止裸 `.size_full()`**：所有页面根容器、子页签根容器、卡片主体容器均应写：
   ```rust
   div()
       .flex_1()
       .min_h_0()
       .min_w_0()
       .w_full()
       .overflow_hidden()
   ```
3. **滚动条 16px 呼吸间距必须内移到滚动子元素**：
   ```rust
   // ✅ 正确：滚动条贴右边界，内容与滚动条保持 16px 呼吸间距
   div()
       .flex_1()
       .min_h_0()
       .min_w_0()
       .w_full()
       .overflow_hidden()
       .overflow_y_scrollbar()
       .child(content.pr(px(16.)))

   // ❌ 错误：把 pr 写在 overflow_y_scrollbar() 外层容器上会导致裁切或留白错位
   div().size_full().overflow_y_scrollbar().pr(px(16.)).child(content)
   ```
4. **水平行与多列网格防撑破**：每个 `flex_row()` 内的弹性列、输入框外框、3 列清理分类砖块、表头文字容器都必须带 `.flex_1().min_w_0()`，单行文字带 `.truncate()`。
5. **虚拟列表强制常显滚动条**：所有 `uniform_list` 必须经 `widgets::uniform_list_with_scrollbar(id, list, &handle)` 包装，表头与行右侧预留 `pr(px(18.))`~`pr(px(20.))`。
6. **统一控件对齐**：同行搜索框与工具栏按钮保持统一高度（`CTRL_H = 36px`）、统一圆角（`rounded(px(9.))`）与 `hairline_border(p)`；同面板内的并列卡片保持统一内边距（如进程详情 4 张内嵌卡统一 `p(px(12.))`）；工具栏与操作列按钮禁止因窄列发生中文断字换行。

### 2.2 圆角裁剪、遮罩锁定与绝对定位防 0px 塌缩

- **圆角容器防露直角**：GPUI 0.3 `.overflow_hidden()` 仅做矩形裁剪，圆角弹窗（如 `rounded(px(18..20))`）内紧贴顶部的子容器禁止再叠加不带圆角的独立 `.bg(...)`，阴影禁止 `inset: true`。
- **全屏遮罩滚轮锁定**：所有模态弹窗、浮动下拉、右键菜单、Spotlight 的外层遮罩必须挂 `.occlude().on_scroll(|_, _, cx| cx.stop_propagation())`。
- **绝对定位浮层防高度塌缩**：`.absolute()` 浮层（如下拉列表）严禁仅靠 `.max_h(...)` 直接挂 `.overflow_y_scrollbar()`（Taffy 会塌缩成 `0px` 看不见）。正确做法：计算内容高度 `content_h`，未超过上限（如 `310px`）时直接渲染不套滚动容器，超过上限时显式设 `.h(px(310.))` 再在内部子容器挂 `.flex_1().min_h_0().overflow_y_scrollbar()`。

---

## 3. 即时物理按压反馈规范（零「死点」准则）

响应必须在鼠标按下瞬间（`WM_LBUTTONDOWN` → `.active(...)`）发生，不能等到松手触发 `on_click` 才变化。

### 3.1 按钮与可点击砖块的标准键帽下沉写法

```rust
div()
    .id(id)
    .relative() // 必须为 relative，保证 top(1px) 纯视觉下沉且零布局重排
    .rounded(px(9.))
    .bg(bg)
    .border_1()
    .border_color(border)
    .shadow_xs()
    .cursor_pointer()
    .hover(move |s| s.bg(hover_bg).border_color(hover_border))
    .active(move |s| s.bg(active_bg).shadow(Vec::new()).top(px(1.)))
```

> 注：GPUI 0.3 清除阴影应显式使用 `.shadow(Vec::new())`（已在 `StyleRefinement` 上验证稳定可用）。

### 3.2 全站交互反馈分类对照表

| 交互元素类型 | 悬停反馈（`.hover`） | 按下瞬间反馈（`.active`） |
| :--- | :--- | :--- |
| 主 / 次 / 危险 / 小 / 工具栏按钮 | 底色提亮 + 边框微强调 | `active_bg` + `.shadow(Vec::new())` + `.top(px(1.))` |
| 红色垃圾桶删除/卸载按钮 | 红底加深 + 红边框增强 | 更深红底 + `p.danger` 边框 + `.top(px(1.))` |
| CPU 核心格 / 清理分类砖 / 规则分类卡 | 选中态提亮 / 未选态浅灰底 | 深按压底色 + `.shadow(Vec::new())` + `.top(px(1.))` |
| 列表行（进程 / 程序 / 清理 / 系统管理 / 电源 / 硬件概览 / 快捷搜索） | `theme::row_hover_bg(p)`（淡蓝底） | `theme::row_press_bg(p)`（瞬时加深蓝底） |
| 侧边栏项 / 分组头 / 标题栏控制键 / 弹窗关闭按钮 / 展开胶囊 | `theme::subtle_hover_bg(p)` | `theme::subtle_press_bg(p)`（按钮可叠加 `.top(px(0.5))`） |
| 表头排序列 / 可点击路径链接 | `text_color(p.fg / p.accent_hover)` | `text_color(p.accent)` 或 `.opacity(0.75)` |

**交付前零遗漏自检**：全仓搜索 `crates/wa-ui/src` 内每一处 `.cursor_pointer()`，确认不存在「只有 `.cursor_pointer()` 却缺少 `.hover(...)` 或 `.active(...)`」的死点。

---

## 4. 跟手的弹簧物理动效规范（`icons.rs`）

全站动效基于 GPUI 0.3 原生速度保持解析弹簧 `.with_spring(...)`：支持随时打断并继承当前速度反向、自动遵循 Windows 系统「减弱动态效果（`cx.reduce_motion()`）」、收敛后立即停止请求动画帧（**0% 空闲 CPU**）。**禁止**为普通 UI 交互新写固定时长 `with_animation(...)` 或 `ease-in` 曲线。

### 4.1 5 档唯一弹簧物理令牌（禁止另起炉灶）

| 令牌函数（`crate::icons`） | 参数 `(k, c, m)` | 阻尼比 ζ | 手感特征 | 唯一适用范围 |
| :--- | :--- | :--- | :--- | :--- |
| `spring_tactile()` | `(620, 40, 1.0)` | `~0.80` | 极快起动、极轻微物理落定 | `switch_toggle`、`sliding_tabs`、`sliding_segmented_toned`、`nav_rail` |
| `spring_popover()` | `(560, 46, 1.0)` | `~0.97` | 利落临界阻尼、无多余回弹 | 右键菜单、电源浮动下拉菜单（按上下锚定方向滑出）、底部状态通知条 |
| `spring_spotlight()` | `(720, 54, 1.0)` | `~1.00` | 极速临界阻尼 | 高频快捷键 `Ctrl+K` 快捷搜索弹窗与毛玻璃遮罩 |
| `spring_sheet()` | `(420, 41, 1.0)` | `~1.00` | 沉稳优雅、绝对零回弹 | 主内容**方向性**切页（`page_transition_dir`）、更新弹窗、卸载向导、电源导入/导出弹窗 |
| `spring_meter()` | `(240, 31, 1.0)` | `~1.00` | 平滑液态跟随 | CPU / 内存 / 磁盘实时仪表进度条 |

### 4.2 两种标准使用模板与 3 大 GPUI 0.3 硬坑点

1. **持久状态控件（可中途打断，不设 `.from()`）**：保持稳定 `ElementId`，直接 `.to(target)`；若同元素带 `.id(elem_id)`，弹簧必须使用不同 ID（如 `format!("{elem_id:?}-spring")`）避免状态槽冲突。
   - `switch_toggle`：单弹簧驱动 `bool -> AnimationPhase`，同一相位同步插值轨道底色 `phase.interpolate_clamped(track_off, accent)` 与滑块位置 + 飞行中段 `sin(πt) * 3.2px` 微拉伸（严格 clamp 在轨道内）。
   - `sliding_tabs`：外层 `Div` 先 `.child(内层宽度弹簧)` 再对外层挂 `.with_spring(pill_x_id, ...)`，实现 X 坐标与宽度同步弹簧形变。
2. **一次性入场过渡（弹窗 / 切页 / 下拉）**：使用递增 `gen` 编号，**必须先 `.to(1.0_f32)` 再 `.from(0.0_f32)`**（`SpringAnimation::new` 返回 `SpringAnimation<()>`，`.from` 仅在 `.to` 确定 `SpringTarget` 后可用），且位置位移只允许用 `.relative().top(px(...))` 禁止 `.pt(...)`：
   ```rust
   div()
       .id("my-dialog")
       .relative()
       // ...内容...
       .with_spring(
           ElementId::Name(format!("my-dlg-{gen}").into()),
           SpringAnimation::new(spring_sheet())
               .to(1.0_f32)
               .from(0.0_f32)
               .with_epsilon(0.002),
           |el, v| el.opacity(v.clamp(0.0, 1.0)).top(px((1.0 - v) * 12.0)),
       )
   ```

### 4.3 动效克制边界（什么刻意不加动画）

| 场景 | 策略 | 原因 |
| :--- | :--- | :--- |
| 进程 / 程序 / 清理 / 系统管理表格行 | **不加**入场错峰或弹跳 | 高频阅读与点击数据面，延迟和晃动会拖慢操作 |
| 弹窗/下拉内子项 | **不加**子项 stagger | 遵守「单容器单层入场」，父容器已做弹簧入场，子项应立即就位可点 |
| 悬浮 `?` 提示框 | 保持 GPUI 原生即时显隐 | 辅助信息需零延迟呼出 |
| `Ctrl+K` 快捷搜索 | 仅极速 `spring_spotlight` + 轻位移（10px） | 日均高频快捷键绝不可拖沓 |

---

## 5. 系统管理、图标、快捷搜索与性能安全红线

1. **系统管理统一行规范（`m2/managers.rs`）**：每行统一 30×30 圆角软件图标底座 + 苹果胶囊开关 + 固定列宽操作区（`打开文件位置 96px`、`打开注册表条目 108px`、`红色矢量垃圾桶 + 卸载 74×32px`，缺项置灰占位不偏移）+ 全行右键菜单（含定位并卸载所属程序）+ 除右键菜单页外的「隐藏 Microsoft 条目」过滤；计划程序任务管理固定 2 行零换行。
2. **窗口标题、图标与浅深色自适应**：
   - 窗口标题与托盘 Tooltip 只保留 `"WinAtelier"`。
   - 窗口图标从嵌入式 PE 资源 `#1` 由 `wa-win` 通过 `LoadImageW` 注入，严禁 `window::icon::from_rgba`（受 `arch_guard` 门禁检查）。
   - 软件/扩展/系统图标经 `icons::rgba_to_themed_icon_image` + `adapt_icon_rgba_for_theme` 做 Lanczos3 等比居中与单色图标浅/深色自动反色适配，跨页持久化缓存。
3. **Win32 线程与性能红线**：
   - 所有 `save_file_dialog*` / `pick_file_dialog*` 与 `capture_blurred_backdrop` 必须运行在 `cx.background_executor().spawn(...)` 中（受 `arch_guard` 检查），防止 GPUI `RefCell already borrowed` 闪退。
   - `unsafe` 仅允许存在于 `crates/wa-win`，`crates/wa-ui` 严禁直接导入 `wa-win`；单文件行数遵守 `arch_guard` 上限（`main.rs <= 5200`，`pages/*.rs <= 2500`）。
   - 导出 PE 数据符号 `RTSSHooksCompatibility = 0` 防 RTSS 遮挡；最小化/托盘隐藏时触发 `trim_self_working_set()` 释放冷 UI 内存页；不可见时暂停进程与硬件高频轮询。
4. **快捷搜索与文案红线**：每新增一级页面、子页签、开关或核心动作必须同步注册到 `main.rs::palette_items()`；全站文案保持自然中文，不出现第三方源工具名，不出现多余句号或 AI 味口语。

---

## 6. Agent / AI 模型交付前强制逐项检查清单

### UI 视觉、对齐、反馈与动效自检
- [ ] **层级**：卡片、内嵌卡、侧边栏、浮层、弹窗均使用 `theme.rs` / `widgets.rs` 统一令牌，未硬编码阴影或开关关闭底色（全部使用 `switch_track_off(p)`）
- [ ] **对齐与防贴边**：无裸 `.size_full()` 页面根容器；所有 `.overflow_y_scrollbar()` 均把 `pr(px(16.))` 写在内部子容器上；所有 `uniform_list` 均走 `uniform_list_with_scrollbar` 且右侧留 `18–20px`；绝对定位下拉无 0px 塌缩风险；全屏遮罩均挂 `.occlude().on_scroll(...)`
- [ ] **即时物理反馈**：检查本次改动所有 `.cursor_pointer()` 元素均已同时具备 `.hover(...)` 与 `.active(...)`（按钮具备 `.relative()` + `.shadow(Vec::new()).top(px(1.))` 按压下沉）
- [ ] **弹簧物理动效**：复用 5 档弹簧令牌，无新增固定时长 `with_animation`，`.to().from()` 顺序正确，同元素交互与弹簧 `ElementId` 不冲突，切页/弹窗用 `.relative().top(...)` 无布局重排，高频表格无多余错峰弹跳
- [ ] **双主题 & 窄窗 & 搜索**：浅色/深色对比度清晰，980×640 最小窗口无截断无异常换行，新增入口已注册到 `Ctrl+K` `palette_items()`

### 工程与发布门禁（`AGENTS.md` 第 5 节）
- [ ] `cargo fmt --all -- --check` 零差异
- [ ] `cargo clippy --workspace --all-targets --offline -- -D warnings` 零警告
- [ ] `cargo test --workspace --offline` 全部通过（含 `arch_guard` 5/5）
- [ ] `cargo build --release --offline --bin winatelier` 后已用 `mt.exe` 合并 `winatelier.manifest` 至资源 `#1`
- [ ] PE 5 项全绿：`HAS_CC6=True`、`HAS_ADMIN=True`、`HAS_SEGHEAP=True`、`HAS_RTSS=True`、`HAS_VCRUNTIME=False`
- [ ] 确认无运行中的 `winatelier.exe` 后覆盖 `dist\WinAtelier-Portable\winatelier.exe`，更新 UTF-8 BOM + CRLF 的 `BUILD-INFO.txt`
- [ ] 若打包 ZIP：已先删除旧版 `dist\*.zip`，`dist\` 仅保留当前最新一版 ZIP
- [ ] 已同步更新 `docs/HANDOVER.md` 并逐字节镜像至 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`（`HANDOVER_MATCH=True`）
- [ ] 未经用户明确要求，未执行 `git push` 或发布 GitHub Release
