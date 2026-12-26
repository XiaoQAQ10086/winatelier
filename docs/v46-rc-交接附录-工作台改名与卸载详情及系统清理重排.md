# v46-rc 交接附录：工作台去 M1–M4 标识、卸载详情超链接卡片、系统清理排版与真实浏览器图标

- **日期**：2026-12-22
- **版本**：`v46-rc`（`APP_VERSION = "v46-rc"`）
- **触发**：用户提出三项改动：
  1. 移除工作台（侧边栏导航）的 M1–M4 名称；
  2. 卸载页面选中程序后的底部详情重排：显示软件图标、安装位置、注册表项、网站等，值为可点击超链接；移除「隐藏」和「仅扫描残留」；
  3. 系统清理页面优化排版布局，Web 浏览器卡片改用对应真实浏览器图标，不再用代码绘图。

## 1. 逐项改动

### 1.1 工作台移除 M1–M4

- `crates/wa-ui/src/main.rs`
  - `nav_item` 删除 `badge` 参数及徽标渲染块，调用全部改为四参数；侧边栏 7 个导航项不再出现 `M1` / `M2` / `M3` / `M4` 徽标（高度、间距、选中动画 Y 坐标均不变，`target_nav_y` 注释同步去掉 M 编号）。
- `crates/wa-ui/src/pages/tweaks_ext.rs`
  - 扩展调优状态行改为「已排除与常规调优、卸载器系统管理、Defender 和电源计划重复的条目」，不再出现 M2/M4 字样。
- `crates/wa-ui/src/m2/mod.rs`
  - 会话日志分类 `"M2"` → `"卸载清理"`，`"M2清理"` → `"清理"`，日志页面不再显示里程碑代号。

### 1.2 卸载页面底部详情卡片

- `crates/wa-ui/src/m2/list.rs`
  - 暴露 `app_icon_handle(app)`（读取后台预热的 32×32 真实程序图标句柄，绝不在 UI 线程同步提取）。
- `crates/wa-ui/src/m2/mod.rs`
  - `view(page_w)` 接收当前页面宽度；`view_programs(page_w)` → `detail_view(page_w)`。
  - 新详情卡片：
    - 左侧 40×40 圆角图标底座：有 `DisplayIcon` 图标时显示真实软件图标（32×32 线性缩放），缺失时用中性卸载图标占位；
    - 标题区：软件名（按可用宽度 `fit_text` 截断）+ 类型胶囊（64/32 位）+ 版本 / 发布者（同样截断），右侧仅保留「卸载并清理」主按钮；
    - 三行信息字段：**安装位置**、**注册表项**、**官方网站**；值以强调色文字 + `↗` 呈现为超链接，点击分别调用 `OpenFolder`（Explorer 打开安装目录）、`OpenRegistry`（regedit 定位注册表项）、`OpenUrl`（浏览器打开官网）；空值显示「未记录 / 未提供」弱化文字；所有值按实际卡片宽度截断，避免右侧溢出；
    - `OpenUrl` 对无协议头的网址自动补 `https://`。
  - 从底部详情移除「仅扫描残留」「隐藏 / 取消隐藏」按钮；右键菜单中的同名辅助项与「组件/隐藏」筛选模式保留未动（隐藏功能本体未删）。
  - 新增 `detail_info_row()` 与透明链接样式 `link_button`（悬停显示 `accent_tint` 底色）。

### 1.3 系统清理页面排版 + 真实 Web 浏览器图标

- `crates/wa-feature-uninstall/src/cleaners.rs`
  - 新增 `browser_exe_tails(cat)`（17 类：IE、旧 Edge、Edge、Chrome、Firefox、Opera、Opera GX、UC、Yandex、Vivaldi、Brave、Comodo Dragon、Cent、360、Waterfox、Floorp、其他 Chromium 的安装位置表）、`browser_exe_candidates()` 与 `browser_icon_rgba(cat)`：逐一检查已知安装路径的 `.exe` 并通过 `wa-win::extract_file_icon_rgba(path, 0, 32)` 提取真实品牌图标；浏览器未安装时返回 `None`。
  - 单元测试 `browser_categories_have_real_exe_icon_candidates` 覆盖全部 15 个浏览器类别 + IE + 旧 Edge。
- `crates/wa-ui/src/m2/cleaner_icons.rs`（新增）
  - 进入清理页时后台线程 `wa-m2-browser-icons` 一次性预热全部浏览器图标；全局 `Mutex<HashMap>` 存原始 RGBA，`thread_local!` 缓存 `iced::widget::image::Handle`；完成后发送 `M2Msg::IconsReady` 触发重绘，滚动/切页不阻塞 UI。
- `crates/wa-ui/src/icons.rs`
  - 新增 `Glyph::Browser`（Segoe Fluent/MDL2 的 `E774` 地球字符），仅作为未安装浏览器的中性占位。
- `crates/wa-ui/src/m2/cleaners_view.rs`（重写）
  - **排版布局**：
    - 工具栏改为两行：第一行标题 + 精简说明 + 「已选 N/32」胶囊；第二行左侧「全选 / 全不选」、右侧主按钮「扫描并清理」（注册表页对应「仅安全项 / 全选 / 全不选 / 开始扫描注册表」），窄窗口不再挤压按钮；
    - 卡片网格按页面宽度自适应 1–3 列（`cleanup_grid_cols(page_w)`：980px 最小窗口 3 列、更窄降为 2/1 列），卡片取消固定 54px 高度，文字按 `Wrapping::WordOrGlyph` 自适应，不再出现裁切；
    - 选中卡片使用强调色浅底 + 强调色描边 + 半粗标题，未选卡片保持中性；每张卡片 24px 图标列 + 自适应文字 + 右侧复选框；
    - 分组标题右侧显示组内已选/总数（如「Windows 清理 17 类 · 已选 16/17」「Web 浏览器缓存 15 类 · 已选 15/15」）；
    - 浏览器卡片使用简洁品牌名（Microsoft Edge / Google Chrome / Mozilla Firefox / Opera / Brave / 360 浏览器 等），放在「Web 浏览器缓存」分组下；
    - 页尾长段说明拆为「清理说明」内嵌卡片中的 3 条（垃圾）/ 2 条（注册表）项目符号短句；顶部说明精简为单行要点。
  - **真实浏览器图标**：`card_icon()` 优先使用 `cleaner_icons::browser_icon(cat)` 的 20×20 真实 `.exe` 图标；未安装/预热中才回退到 `Glyph::Browser` 中性地球图标。
  - 新增单测 `cleaner_grid_adapts_to_window_width_and_labels_cover_all_categories`：验证列数自适应、全部 32 类与 16 注册表类标签非空、浏览器类均映射到 `Glyph::Browser` 回退。

## 2. 门禁与构建

- `cargo fmt --all -- --check`：PASS
- `cargo clippy --workspace --all-targets --offline -- -D warnings`：0 警告
- `cargo test --workspace --offline`：**208 passed / 1 ignored / 0 failed**（v45 为 206，新增 2 项：`browser_categories_have_real_exe_icon_candidates`、`cleaner_grid_adapts_to_window_width_and_labels_cover_all_categories`）
- `cargo build --release --offline --bin winatelier`：PASS
- 产物：`target\release\winatelier.exe` = **12,186,624 字节**，SHA-256 `41e73755df35bba970617d3020c5112ad213982552fc71b0d344548625363091`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA7A350` 数据值 0。

## 3. 部署记录

- 部署时 `winatelier.exe` 未运行；执行 `.work/finalize_v46.py` 覆盖 `dist\WinAtelier-Portable\winatelier.exe`：12,186,624 字节，SHA-256 `41e73755df35bba970617d3020c5112ad213982552fc71b0d344548625363091`，与 `target\release` 逐字节一致；Built `2026-12-22 13:47:23`。
- `dist\WinAtelier-Portable\data\` 已清空（0 项）；`BUILD-INFO.txt` 更新为 `v46-rc`（UTF-8 BOM + CRLF，Gate 记录 208 passed）。
- `docs/HANDOVER.md` 与镜像 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md` 逐字节同步；README、ROADMAP、`.workbuddy/memory/2026-12-22.md` 已更新。未 commit/push。

## 4. 验证边界与已知说明

- 按红线未启动 GUI、未截图、未注入键鼠；结果由源码走查、编译与单元测试验证，实机视觉待用户启动验收。
- 真实浏览器图标依赖本机已安装的浏览器：本机路径探测到 `Google Chrome`（`C:\Program Files\Google\Chrome\Application\chrome.exe`）与 Internet Explorer；未安装的 Edge/Firefox 等卡片显示中性地球图标占位，安装后下次启动会自动显示对应真实图标。
- 图标在后台线程预热，首次进入「系统清理」约 1 秒内（下一次轮询 Tick）从占位切换为真实图标。
- 卸载详情底栏移除了「隐藏 / 仅扫描残留」按钮；右键菜单仍保留「仅扫描残留项 / 从主列表隐藏」与「组件/隐藏」筛选（如希望彻底移除隐藏功能可再单独处理）。
