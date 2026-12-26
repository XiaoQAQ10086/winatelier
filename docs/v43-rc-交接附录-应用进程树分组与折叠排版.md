# v43-rc 交接附录：应用进程树分组与分区折叠排版

> **状态：已撤回（v44-rc）。** 用户反馈该版排版不如 v42，已在 v44-rc 整体回退，见 [v44-rc 附录](v44-rc-交接附录-回退v43分组恢复v42排版.md)。

- **日期**：2026-12-22 13:13（Asia/Shanghai）
- **版本**：`v43-rc`
- **触发**：用户先问「为什么任务管理器应用列表里一个应用有多个进程可展开，软件内应用列表只有一个、其余都在后台进程」，随后说「那你做我看看」，确认按应用组聚合 + 折叠排版方案实施。
- **发布状态**：**未 commit、未 push、未打 zip**；`git HEAD` 仍为 `cd2d570`，全部改动在 working tree。**已部署 `dist`**。
- **构建指纹**：`target\release\winatelier.exe` = **12,171,776 字节**，SHA-256 `c73b857b523071337e568d02fd5d3e8367cb093e2fae21509d4b622d7d8d2f77`，Built `2026-12-22 13:13`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA78990` 数据值 0。
- **部署状态**：`dist\WinAtelier-Portable\winatelier.exe` = 12,171,776 字节，SHA-256 同 target（Built `2026-12-22 13:13:19`）；`data\` 已清空为 0 项；`BUILD-INFO.txt` 为 v43-rc（UTF-8 BOM + CRLF）。

---

## 1. 数据层：父进程 + AppUserModelID

| 文件 | 改动 |
|---|---|
| `crates/wa-win/Cargo.toml` | windows-sys 新增 `Win32_Storage_Packaging_Appx`（为了 `GetApplicationUserModelId`） |
| `crates/wa-win/src/lib.rs` | `WinProcess` 新增 `app_id: Option<String>`；新增 `read_app_id(handle)`：`GetApplicationUserModelId` 先用 0 长度取所需长度，再读 UTF-16 缓冲，失败/空返回 `None`（普通 Win32 进程一般为 `None`；UWP/MSIX 为 `PackageFamily!AppId`，部分 Win32 应用会设置显式 AUMID）；`enrich()` 里一并读取。`parent_pid` 原本已在 `WinProcess` 中，只差上送 UI |
| `crates/wa-core/src/lib.rs` | `ProcessRow` 新增 `parent_pid: u32` 与 `app_id: Option<String>` |
| `crates/wa-feature-process/src/lib.rs` | 刷新进程快照时把 `p.parent_pid`、`p.app_id` 填入 `ProcessRow` |

## 2. 分组模型（`crates/wa-ui/src/plist.rs`）

- `process_is_system()` 从原 `classify_process()` 中抽出（PID≤4、系统进程名名单、System32/SysWOW64/WinSxS 路径）；`classify_process()` 行为不变（有顶层窗口优先归应用）。
- **应用组构建**（`build_display_items`，非搜索状态）：
  1. 以拥有可见顶层窗口（`visible_window_pids`）的 PID 为根，按 `parent_pid` 建子进程表；用 `created` FILETIME 过滤 PID 复用的陈旧父链接（父创建时间晚于子则忽略）。
  2. 从根做深度优先收集后代（不吸入归类为 `System` 的系统进程及其后代，例如 `conhost.exe` 仍留在「Windows 进程」）。
  3. 若根的 `app_id` 形如打包 AUMID（含 `!`），再把未归属、同 AUMID、非 System 的进程及其后代并入该应用组；普通显式 AUMID（如 Chrome 的 `Chrome`）不用于跨树合并，避免把多份用户配置/不相关进程混成一组。
  4. 父进程已不存在的孤儿（以及最小化到托盘/无窗口进程）保留在「后台进程」，不硬塞回应用组。
  5. 多进程应用输出 `DisplayItem::Group { is_app: true, key: "app:{pid}:{created}", name/path = 根进程, first_key = 根 ProcessKey, 汇总 CPU/磁盘/内存 }`；单进程应用直接显示普通进程行（无多余箭头）。
  6. 应用组按当前排序列以**聚合值**排序（Name/PID/Priority 取根进程，CPU/Disk/Memory 求和），组内展开时按同一列排序子进程。
- **后台 / Windows 进程**：未归属应用组的进程按 exe 小写名分组，key 分别为 `bg:{name}` / `sys:{name}`；`is_app: false`。
- `DisplayItem::Section` 新增 `groups`（顶层组数）与 `collapsed`；`DisplayItem::Group` 新增 `is_app`。
- 新增 `all_group_keys(rows, window_pids)`：返回当前快照所有组 key，供「全部展开」。
- **搜索状态（`flat` = 查询非空）**：不再折叠，按三个分区平铺全部命中进程（含应用子进程），展开状态与分区折叠都不影响搜索结果。

## 3. 界面与交互（`crates/wa-ui/src/plist.rs` / `crates/wa-ui/src/main.rs`）

- 分区标题栏可点击折叠/展开（左侧矢量箭头）：标题显示 `应用 (3 个 · 5 进程)`、`后台进程 (9 组 · 18 进程)`（组数等于进程数时只显示进程数）、`Windows 进程 (62)`。
- 默认：**Windows 进程分区收起**，应用组与后台组默认收起（只显示组头汇总），首屏聚焦应用；点击分区/组头展开。
- 进程页工具栏移除「分组/平铺」开关，改为 **「全部折叠 / 全部展开」**（92px，`Message::ToggleCollapseAll`）：全部折叠清空展开集合并收起三个分区；全部展开把 `all_group_keys` 返回的全部组 key 放进展开集合并展开分区。`Message::ToggleGroupedView` 与 `App.grouped_view` 删除。
- 应用组头：箭头 + 根进程图标 + `名称 (进程数)`，PID 列显示根 PID（后台组仍为「—」），右侧显示聚合 CPU/磁盘/内存与统一优先级（混合则「混合」）；展开后子进程行缩进 16px 并带左侧引导线。
- 组头/分区头 hover 指针与点击命中沿用原 `row_at` 逻辑；右键组头仍以根进程 `first_key` 打开菜单。

## 4. 门禁与构建

- `cargo fmt --all -- --check` PASS
- `cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告
- `cargo test --workspace --offline` **209 passed / 1 ignored / 0 failed**（v42 为 205；新增 4 项：`app_groups_absorb_process_tree_and_orphans_stay_background`、`packaged_aumid_absorbs_siblings_but_unpackaged_does_not`、`collapsed_sections_keep_header_but_hide_rows`、`flat_search_mode_lists_every_child_without_groups`）
- `cargo build --release --offline --bin winatelier` PASS
- `IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA78990` 值 0）
- 版本号：`wa-app/src/logging.rs` `APP_VERSION = "v43-rc"`

## 5. 验收步骤

1. 启动 `dist\WinAtelier-Portable\winatelier.exe`（v43-rc）。
2. 进程页首屏应看到「应用」分区：Chrome / Edge / VS Code / 微信等有窗口的应用各占一行；多进程应用行末带 `(N)`，PID 列显示主进程 PID，CPU/内存/磁盘为聚合值；单进程应用无箭头直接是普通行。Windows 进程默认收起，仅一行标题。
3. 点击 Chrome 组头展开：浏览器、GPU、渲染器、utility 等进程缩进列在组内，带左侧竖线，指标为各自真实值；再点收起。
4. 「后台进程」里不再出现有窗口的 Chrome 主进程；按 exe 名折叠（如 `chrome.exe (N)` 只对应真正无窗口的辅助/后台实例），点击可展开。
5. 工具栏「全部折叠」→ 仅剩三个分区标题；「全部展开」→ 所有组与分区展开；点击某分区标题可单独收起（如 Windows 进程）。
6. 搜索框输入进程名/CPU/PID：列表自动变为平铺命中结果，子进程也能被搜到；清空搜索恢复分组视图。
7. 排序：点表头内存/CPU 等，应用组按聚合值重排，展开后组内子进程按同一列排序；展开/折叠不改变组顺序。

## 6. 已知限制与验证边界

- **UWP 窗口宿主**：若某 UWP 应用的顶层窗口由 `ApplicationFrameHost.exe` 持有、真实应用进程又不是它的后代，则当前实现会把 `ApplicationFrameHost` 作为应用、真实应用进程留在后台；要彻底对齐需要窗口级 AUMID/PackageFamilyName 映射，本轮未做。
- **未启动 GUI、未截图、未注入键鼠**：应用分组、孤儿处理、AUMID 合并、分区折叠与搜索平铺均由新增单元测试在内存快照上断言；实机视觉与交互需按 §5 验收，若某个应用分组不符请提供进程名/PID 与父子关系截图以外的描述（任务管理器展开后的列表）。
- 未修改任何进程属性、服务、注册表或系统设置；只读枚举与展示逻辑变更。
