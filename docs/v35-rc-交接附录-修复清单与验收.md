# v35-rc 交接附录：接力测试 11 项问题的修复、验证与剩余边界

- 配套主文档：[HANDOVER.md](HANDOVER.md)（v35-rc 顶部新增说明）
- 上一版能力：[M4-电源计划-实现与验收.md](M4-电源计划-实现与验收.md)（v34 的电源后端/事务细节仍适用，本附录记录 v35 的排序/排版/日志修正）
- 镜像：`D:\AI Work\ProcessLasso\WinAtelier-v35-交接附录.md`、`D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`
- 日期：2026-12-21；工作目录 `D:\AI Work\WinAtelier`；Git HEAD 仍 `cd2d570`，未 commit / 未 push / 未正式 zip。

## 1. 最终交付指纹

| 项目 | 值 |
|---|---|
| 版本 | `v35-rc`（v34 M4 Power Plans + 接力反馈 11 项修复） |
| release / dist 可执行文件 | 11,991,552 字节 |
| SHA-256 | `6ad02ce2e2db53eb91e6aa4128e1e48d47ea8508d4d3ba866d22c13d429e9f5d` |
| Built | 2026-12-21 13:56:51 |
| 工具链 | rustc 1.103.0-nightly (1e69bab43 2026-12-19) / cargo 1.103.0-nightly (27b02cce6 2026-12-18) |
| 静态 CRT | `.cargo/config.toml` `+crt-static`；PE 导入检查 `IMPORT_CRT_CHECK=PASS`，无 VCRUNTIME*/MSVCP*/UCRT/api-ms-win-crt-* |
| PE 导出 | `RTSSHooksCompatibility` 唯一导出，RVA `0xA4E2C0`，值 0；`PE_EXPORT_CHECK=PASS` |
| 自动门禁 | fmt PASS；clippy `--all-targets -D warnings` PASS 0 警告；`cargo test --workspace --offline` **193 passed / 0 failed**；release 构建 PASS |
| 部署 | 用户原 v34 进程退出后覆盖 `dist\WinAtelier-Portable\winatelier.exe`；`data\` 清空为 0 项；`BUILD-INFO.txt` / `README-验收.txt` 为 UTF-8 BOM + CRLF；之后只在 `target\release\data` 做 release 冒烟，未污染 dist data |
| 新增测试 | `tied_background_groups_stay_alphabetical_across_refreshes`（wa-ui）、`builtin_scheme_rank_matches_power_settings_explorer_order`（power 服务）、`junk_has_32_unique_icon_categories_and_expected_defaults`（cleaner）、`settings_changes_are_written_to_the_session_log`（wa-ui）；v34 的 189 → v35 的 193 |
| 只读实测 | 全量注册表类别扫描 211 个候选、约 0.56 秒（ActiveX 190、帮助 1、共享 DLL 6、历史 11、服务 3；未删除任何东西）；release 只读页面冒烟日志/垃圾/注册表/电源/进程详情成功；debug 四边窗口拖动成功 |

## 2. 逐项修复（按用户 11 条）

### 2.1 进程列表末尾乱跳、一点击就消失

- 根因 1：`plist::sort_groups` 只按当前列汇总值排序，没有稳定 tie-break；分组数据来自随机种子 `HashMap`，默认按内存降序时大量空闲/后台组汇总为 0，相等即保留随机顺序，每次 1 秒刷新重新洗牌。
  - 修复：`sort_groups` 在原排序结果后 `.then_with(|| na.cmp(nb))`，按小写进程名升序稳定 tie-break；`sort_rows` 原有 PID tie-break 保留。`plist.rs` 测试 `tied_background_groups_stay_alphabetical_across_refreshes` 连续 40 次构造相同 0 内存组，断言 `alpha,beta,gamma,omega,zeta` 始终不变。
- 根因 2：`Message::Select` 选择进程时调用 `refresh_now()` 强制新快照；当分组/行汇总有微小变化时，控件刚收到点击后列表就重排，行从光标下移走，看起来“消失”。
  - 修复：`main.rs` Select 分支不再强制 refresh（只更新选中、pending_mask、detail target；正常可见 Tick 仍每秒刷新）。ToggleGroup 不刷新数据，展开/收起只改 `expanded_groups`。
- 验证：release 进程详情截图（`v35-screenshot-process-detail-light.png`）选择 explorer.exe（2 个实例）正常展开显示，右侧详情出现；没有乱跳/丢失。没有改任务栅栏/威胁相关逻辑。

### 2.2 进程详情右侧问号说明挡住文字

- 根因：v33 全局放大字体后，`detail.rs` 绘制标签已用 13/12.5/11.5，但 `HelpTip.rect` 的 x 仍是旧字号估算（10/10.5/11）；`draw_pill` 的宽度估算也还是旧 11，导致 `?` 徽章压到标签末尾。悬浮层高度估算还用旧 16.2 行高/小字符宽度，可能低估后盖住下面内容。
- 修复：定义 `TITLE_TEXT_SIZE=12.5`、`ADV_LABEL_TEXT_SIZE=13.0`、`COMPACT_LABEL_TEXT_SIZE=11.5`、`PILL_TEXT_SIZE=12.5`；所有绘制和 `text_width`/徽章 x 共用这些常量，徽章间距改为 +7；`draw_pill` 宽度用 `PILL_TEXT_SIZE`。tooltip 估算字符宽改为 ASCII 7.2 / 非 ASCII 12.8，行高 18.5+保守余量。
- 验证：release `v35-screenshot-process-detail-light.png` 可见 CPU 亲和性、I/O 优先级、内存优先级、GPU 优先级、效能模式、线程提升的 `?` 都在文字右侧留空，不压字；未做真实鼠标悬浮截图，但布局常量已统一。tooltip 仍为顶层 overlay，不改变控件树形状。

### 2.3 垃圾清理：项目遗漏、图标、排版、按钮文案

- **原实现只有 12 类**（8 Windows + Edge/Chrome/Firefox/Other），与 HiBit 的 32 类差距大。v35 参考 `docs/M2-HiBitUninstaller-RE.md` §8.6 扩展为 **32 类：Windows 17 + Web 浏览器 15**：
  - Windows：临时文件、Windows 日志、缩略图缓存、旧预读、字体缓存、系统缓存、安装器缓存、内存转储、错误报告、CHK 碎片、过期安装器（MSI/MSP）、Windows 更新缓存、应用商店缓存、回收站、最近文档、IE 缓存、旧版 Edge 缓存。
  - 浏览器：Microsoft Edge（Chromium，额外项）、Chrome、Firefox、Opera、Opera GX、UC、Yandex、Vivaldi、Brave、Dragon、Cent Browser、360 浏览器、Waterfox、Floorp、其他 Chromium/Thorium。
  - 未纳入：HiBit 的 **Clipboard（剪贴板）**（RE 明确“实现未确认”，且剪贴板数据不能可靠备份/恢复）、**Custom（自定义目录）**（需要用户自定义规则，不属于默认垃圾列表）。这两项在 UI 说明与文档明确写出，不伪装已支持。
- **补齐路径**（`wa-feature-uninstall/src/cleaners.rs::junk_roots`）：
  - Temp 增加 `%SystemRoot%\SystemTemp`；日志增加 `System32\LogFiles`、`sru`、`WDI`、`USOShared\Logs`。
  - FontCache 扫描 `ServiceProfiles\LocalService\...\FontCache`、`%LOCALAPPDATA%\Microsoft\Windows\FontCache`。
  - SystemCache：WinSxS ManifestCache、rescache、D3DSCache、DeliveryOptimization、Terminal Server Client、WebCache、Explorer/Caches、CryptnetUrlCache、NVIDIA DX/GLCache、Intel ShaderCache、TokenBroker、Power Efficiency Diagnostics。
  - InstallerCache：`$PatchCache$`、ProgramData/LocalAppData `Package Cache`、AppData\Microsoft\Installer。
  - MemoryDumps / WER 增加 systemprofile、LocalService CrashDumps、WER\Temp；Windows Update Download；Store 的 Search/Cortana/WebExperience/DevHome 包缓存。
  - 浏览器改为遍历所有 `Default` 与 `Profile N`：Cache/Code Cache/GPUCache/ShaderCache/GrShaderCache/GraphiteDawnCache/component_crx_cache/extensions_crx_cache/Service Worker\CacheStorage；Firefox 系扫描 cache2/startupCache/jumpListCache/TempState。Opera 同时检查 Roaming/Local 的 Stable/GX 八个缓存子目录。
- **年龄与完整性**：
  - 临时文件 24 小时、旧预取 7 天、内存转储 2 天、过期 MSI/MSP 30 天；其他类别无年龄门槛。旧实现无年龄过滤。
  - `WalkOptions.max_entries` 从每根 2048 提高到 200000（原上限会真实漏掉大量缓存），Chkdsk/过期安装器只扫根的直接文件；不再有“只清前 2048 个”的明显截断。
  - 修复 `wa-win::fs::walk_dir`：**任何符号链接/重解析点都不再向下遍历**（旧条件仅在 skip_hidden_system 时阻止，默认 false 可穿过 junction）。避免扫描逃出根目录/重复循环。
  - 缩略图只取 thumbcache_*/iconcache*/ThumCacheToDelete/IconCacheToDelete；Prefetch 只取 .pf/snapshot.etl；Chk 只 .chk；Installer 只 .msi/.msp。
- **图标**：UI 每个类别用 `Glyph` 生成左侧图标（垃圾清理 32 个类别全部映射），配选中色/未选灰色；不引入第三方图标资产。
- **排版**：`cleaners_view.rs` 重写为顶部工具条（标题/说明/已选 n/32/全选/全不选/主按钮）+ 分隔线 + 可滚动三列卡片网格；每个卡片含图标、名称、勾选框；Windows 与浏览器分组标题带数量；底部有筛选年龄/排除项说明。占满 M2 Cleaner 卡片宽度，不再只有左右两个稀疏列。
- **文案/按钮**：删除 `推荐项` 按钮及其 message/handler（`CleanerSelectRecommendedJunk` 已删）；主按钮中文改为 **「扫描并清理」**（英文 `Scan & Clean`）。默认勾选 25/32（与旧策略一致：旧预取、系统/安装器/过期安装器/回收站/最近文档/旧 Edge 不勾；ActiveX 相关不在此页）。注意流程仍是“扫描→结果复核→确认清理”，不会在用户未复核的情况下直接删。
- **删不干净的风险与处理**：被占用的浏览器缓存/字体缓存等 `delete_path` 失败若为锁定错误且允许则用 `MoveFileEx(MOVEFILE_DELAY_UNTIL_REBOOT)` 计划重启删除（Wizard CleanOptions.allow_reboot_delete=true）；仍被拒绝/权限不足的项会进入 `Failed/Blocked` 并显示、写报告，不假报成功。回收站走 `SHQueryRecycleBinW` 统计 + `SHEmptyRecycleBinW` 清空（不会把回收站条目再移入回收站）；新增 `CleanupKind::RecycleBin`，备份流程不备份回收站内容（属于已删除用户文件的容器，HiBit 同样直接清空，默认不勾选）。清理前 `create_backup`/回收站选项仍沿用原向导。

### 2.4 每次修改项目弹三个 CMD 窗口

- 实际检查：当时系统只有 WorkBuddy 插件的长期 `cmd.exe`（PID 5520，`run-node.cmd ...weixinpay...`），不是 WinAtelier；WinAtelier 运行时不常驻 cmd。修改项目时出现的三个控制台来自 **Agent 的 PowerShell/cargo 构建/检查命令进程**（我们一次收尾会连续跑 fmt/clippy/test/build 等），不是软件自身启动的窗口。
- 仍修复了 WinAtelier 自身所有可能可见的控制台启动：
  - `wa-app/src/lib.rs::install_to_user_profile` 的 PowerShell 快捷方式创建：加 `CREATE_NO_WINDOW`；
  - `wa-app/src/lib.rs::uninstall_prepare` 的延迟自删除 `cmd.exe`：加 `CREATE_NO_WINDOW`；
  - `wa-feature-process/src/engine.rs::launch_command_line` 后台自动化启动：加 `CREATE_NO_WINDOW`。
  - 既有 `defender` WMI PowerShell、`managers` Get-HotFix PowerShell、`restore` PowerShell、AppX 移除、`reg.exe` 导入、`sc.exe` 删除、`schtasks` 删除、`wusa` 安装等已通过 `RunOptions Hidden` 或显式 CREATE_NO_WINDOW 隐藏；未改用户主动打开的 explorer/Windows 安全中心。
- 结论给用户：软件运行时不会为普通修改源码/构建弹 CMD；那些是 Agent 工具命令。若用户仍在正常使用 WinAtelier 时看到 cmd，请用任务管理器查 CommandLine；本仓库代码已不存在无隐藏标志的自身常驻控制台启动。

### 2.5 适用系统与依赖（README/Handover 已记录）

- **支持范围**：Windows 10 22H2 x64、Windows 11 x64（本机 Win11 Pro 26H2 build 26300 实测；框架 iced 0.14/wgpu，x86_64-pc-windows-msvc）。不宣称 Windows 7/8、32 位 x86、ARM64、Server 或老旧 Win10 1507 等；它们未构建/未测试。Win10 VM 上一轮已由用户发现 CRT 问题，v33 静态 CRT 后请用户继续用 v35 复验。
- **权限**：release manifest `requireAdministrator`，需要管理员/UAC 通过；无管理员时扫描读取多数仍可、写入类会明确失败（原实现已有检查）。便携程序目录需可写（放 `Program Files` 下修改 data 可能需管理员，本身已提权）。
- **运行依赖**：无 .NET Desktop Runtime / Java / WebView2 / Python / VC++ Redistributable 安装要求；`wa-win` 通过静态 `windows-sys` 调 OS API，MSVC CRT 静态链接，PE 导入仅 Windows 系统 DLL（含 `powrprof.dll`、`api-ms-win-core-synch-l1-2-0.dll` 等，Windows 10 22H2 自带）。
- **内置组件依赖**：少量功能会调用 Windows 自带 `powershell.exe`（只读 Defender WMI 状态/Get-HotFix/系统还原查询等）、`reg.exe`、`sc.exe`、`schtasks.exe`、`wusa.exe`、`cmd.exe`、`explorer.exe`、`rundll32.exe`；精简/损坏系统若缺这些工具或 WMI/Defender 服务，相关功能显示失败/未知，不伪造成功。不下载任何外部工具。
- **图形/字体**：iced `wgpu`(DX12)+vendor `tiny-skia` 兜底；显卡驱动需能运行对应 wgpu 后端（有软件兜底但性能/兼容不保证极老 GPU）。字体使用 Windows 自带 `Microsoft YaHei UI`/`Segoe UI` 与图标字体 `Segoe Fluent Icons`(Win11)/`Segoe MDL2 Assets`(Win10)；极简系统缺字体时可能回退，界面不会故障但字形风格可能变化。
- **硬件相关可选功能**：EcoQoS、GPU 优先级(D3DKMT)、CPU Sets、SMT/P-E 核心、电源覆盖层、笔记本 DC 通道等需相应 Windows/硬件支持；不支持时 UI 显示不可用/隐藏或降级，不应视为安装依赖。
- **无网络**：应用不访问网络，不自动下载；浏览器缓存只是本地文件清理。Defender 删除/高级注册表/服务/电源写入等系统级动作均需管理员并且用户复核确认。

### 2.6 注册表清理遗漏、候选与删除风险

- 原只有 7 类；v35 变为 **16 行 = HiBit 14 个官方分类（顺序）+ MUI 缓存 + AppCompat 两个附加**：
  1 ActiveX/COM；2 文件类型；3 应用程序路径；4 已安装程序；5 帮助文件；6 历史记录；7 共享 DLL；8 字体；9 防火墙规则；10 启动程序；11 声音和事件；12 Windows 服务；13 右键菜单；14 映像劫持项（IFEO）；15 MUI 名称缓存（附加）；16 兼容性记录（附加）。
- `wa-feature-uninstall/src/cleaners.rs` 新扫描实现：
  - ActiveX：HKCR\CLSID 的 Inproc/LocalServer32 缺失文件；**排除 `%SystemRoot%` 下 Windows 自身 COM**, 且候选 `certain=false`（不自动勾选）；默认类别不勾选。
  - File Types：HKCR `.ext` 默认 ProgID 不存在，删除的是扩展默认值而不是整棵 `.ext` 键。
  - Help/HTML Help、Fonts、SharedDlls、AppPaths（含 WOW6432Node）、InstalledPrograms、Firewall：缺失文件引用；Fonts 支持文件名相对 `%SystemRoot%\Fonts`；SharedDlls 64/32。
  - Sounds/AppEvents：递归到 `.Current` 默认值并检查 WAV 缺失。
  - Windows Services：ImagePath 缺失或 svchost `Parameters\ServiceDll` 缺失；未直接自动删服务。
  - Context Menu：shell verb command / shellex ContextMenuHandlers + DragDropHandlers 的 DLL 缺失；HKLM/HKCU Classes。
  - IFEO：Debugger 指向不存在 exe。
  - History：ComDlg32、RecentDocs、WordWheelQuery 的 MRU 候选（隐私清理，不一定“损坏”，certain=false，默认不勾）。
  - MUI/AppCompat：原 v33 已实现，保留为附加。
  - 启动项扫描扩展 RunOnceEx/RunServices/RunServicesOnce/Policies Run（HKLM 64/WOW、HKCU）等。
- **只读实测**：`cargo test -p wa-feature-uninstall live_registry_scan_all_categories_is_read_only_smoke -- --ignored --nocapture`：16 类共 211 候选，约 0.56 秒（ActiveX 190、帮助 1、共享 DLL 6、历史 11、Windows 服务 3）；测试只读断言无根/关键键候选。没有在本轮删除/清理真实注册表。
- **安全/残留风险与修正**：
  - 默认只勾常规安全类别 8/16；ActiveX/历史/防火墙/启动/声音/服务/右键/兼容性不勾，必须人工复核候选；ActiveX 高量 + 32/64 位视图可能仍有假阳性，所以默认不勾且跳过 Windows 路径。
  - `clean.rs::protect_registry_reason` 原先 depth<3 一律阻止导致 ActiveX `HKCR\CLSID\{guid}` 候选即便勾选也永远删除失败；v35 允许 HKCR 的 CLSID/TypeLib/Interface/AppID/ProxyStub 两层窄孤儿键，仍禁止 hive/关键大类根。
  - RegValue 分支改用 `protect_registry_value_reason`：允许删除窄键下的具体值（例如 `HKCR\.ext` 默认值），仍保护 hive-level/system/classes 根容器。启动项/防火墙等既有值删除也通过该检查。
  - 删除仍走向导备份（`data\m2\backups`）、创建报告（`data\m2\reports`）、逐项 `CleanResult`；失败/拒绝会列出，不假成功。多候选（ActiveX 190）需逐条勾选，不能一键默认清空；如果要启用 ActiveX，请先备份/确认，必要时用原 `.reg` 恢复。
  - **未覆盖**：所有 ActiveX TypeLib/Interface GUID 交叉验证目前仅覆盖 server DLL/EXE 缺失，不是 HiBit 的全部 GUID 引用分析；File Types 没覆盖命令/图标 DLL 的所有缺失组合；History 是隐私候选而非“错误”；MUI/Compat 是附加。将在 UI 底部和交接文档写明，避免宣称 100% 等价。
  - 删除注册表项可能被 ACL/TrustedInstaller/运行中服务拒绝；失败会留在报告，需关闭占用/提权后重试。无自动重启或内核级回滚，仅备份恢复。

### 2.7 卸载残留与 HiBit 高级扫描/高级删除对比

- 原 v33 已经有 8 类只读扫描 + 清理向导，但高级模式偏弱。v35 `leftover.rs` 增强：
  - 额外数据根 `%PROGRAMFILES(X86)%`、`%PROGRAMW6432%`、`%COMMONPROGRAMFILES%`；advanced=true 时在 LOCALAPPDATA/APPDATA/PROGRAMDATA 做最多两层、每根最多 6000 项的目录名模糊检查（跳过 Microsoft/Windows/Packages，候选 certain=false，不 follow reparse）。
  - 嵌套注册表搜索 `HKCU\Software`、`HKLM\SOFTWARE`、`HKLM\SOFTWARE\WOW6432Node` 最多 3 层、每层最多 400 个分支、总上限 12000 键；跳过 Microsoft/Windows/Classes/Policies/RegisteredApplications/Clients/WinAtelier；匹配名称 token（advanced 模式下包含 token），一律 certain=false 需人工复核。
  - 额外 Uninstall 项（HKLM 64/WOW32/HKCU）与 App Paths（HKLM/HKCU/WOW）按安装路径/token/DisplayName 匹配，排除当前正在卸载的 `app.reg_key` 本身；均 certain=false。
  - 启动项新增 RunOnceEx/RunServices/RunServicesOnce/Policies Run 以及 HKU\.DEFAULT 的 Run/RunOnce；保留原有注册表键、启动文件夹 `.lnk`。
  - 原有文件/规则库、快捷方式（桌面/公共桌面/开始菜单）、服务/驱动（ImagePath）、计划任务（System32\Tasks XML）、右键菜单、运行中进程、安装监控日志扫描保留；服务/任务/右键菜单等仍在 `include_system=true` 默认开启。
  - 清理执行沿用 `CleanupKind` 删除：文件/文件夹（备份/回收站/失败计划重启）、注册表键/值、启动项、快捷方式、服务（`sc delete` 隐藏）、计划任务（`schtasks` 隐藏）、右键菜单、进程。监控日志不是扫描猜测，而是安装期真实变更记录，精度更高。
- HiBit 的“高级扫描”在其卸载后有 8 类残留并给用户勾选；v35 维持同思路且比原 v33 多了嵌套键/额外入口/深层目录。仍需诚实：不能保证所有 app 的所有隐蔽残留（例如仅以任意 GUID 命名的 COM、写入其他应用设置内部的值、驱动/服务别名的复杂路径）都能自动识别；自动扫描宁可漏报也不误删，用户可在安装前开启安装监视（已有 M2 monitor）来补充。
- 本轮没有真实卸载一个软件/删除残留；测试只验证编译器/既有测试和只读扫描逻辑。候选均需用户复核。

### 2.8 删除空文件夹清理、无效快捷方式

- `CleanerKind` 由 4 个减为 `Junk | Registry`。
- `cleaners_view.rs` 只保留两个滑动 tab（垃圾文件清理 / 注册表清理）；删除空文件夹 root 输入、无效快捷方式卡片与全部相关消息/状态：`CleanerEmptyRootChanged`、`CleanerSelectRecommendedJunk` 删除，`empty_scan_root` 字段删除。
- `M2Msg::RunCleaner`/worker 只处理 Junk/Registry；空文件夹/无效快捷方式分支删除。
- `wa-feature-uninstall/src/cleaners.rs` 删除 `scan_empty_folders`、`scan_broken_shortcuts` 及对应 imports；测试改为只测垃圾文件扫描与 CSV；`find_empty_dirs`/resolve_shortcut 不再用于 cleaners。
- 注意：`CleanupKind::Shortcut` 和卸载残留扫描中的快捷方式仍保留（用户只要求删除“无效快捷方式清理”功能，不是卸载残留里的快捷方式查找）；UI/后台不再有独立空目录/无效快捷方式清理入口。

### 2.9 电源计划排序、表述、数值、排版与字体

- **排序**：`wa-feature-powersettings/src/service.rs::read_scheme_list(false)` 现在稳定排序 rank：平衡 0、高性能 1、节能 2、自定义/其它 3（`sort_by_key` 稳定保留 API 枚举顺序）。与原版 PowerSettingsExplorer 实机截图（右侧行：平衡、高性能、节能）一致；本机只读页同样显示三行该顺序。覆盖层列表不排序保持 API 顺序。新增 `builtin_scheme_rank_matches_power_settings_explorer_order` 测试。
- **表述**：检查原版详情 ToString 结构仍为 `Setting / Description / Subgroup / Range, Units / Possible values... / SubGroup / Setting GUIDs / Default value for schemes`；没有为了“中文化”更改原版字段结构。右栏是电源计划/覆盖层、左栏设置表；工具按钮新增的自定义计划/锁定/撤销等不属于原版，但原功能名称（应用、导出、导入、脚本、全部取消隐藏、打开注册表位置、计划编辑器）保留/更明确。M4 后端读取格式（格式化值、范围、枚举、默认值）未改；`v35-power-detail-light.png` 中“硬盘脉冲忽略时间”显示范围 0..4294967295 秒 step 1、默认 平衡 AC=0、高性能 AC=0、节能 AC=30，与 Windows 当前值一致（只读）。
- **右栏排版**：原 `row![active, lock, delete, name, AC/DC]` 在窄宽会把名称挤出去；现每个方案是两行卡片：
  - 第一行：左侧方案名（medium 14、可换行），右侧固定宽度控件：当前状态/设为当前、锁定/已锁定、可选删除；各控件有固定容器宽度对齐。
  - 第二行（选中设置后）：AC 与 DC 各占 FillPortion(1) 的等宽列，标签 medium 13，输入/pick_list 填满该列；桌面只显示 AC，右侧保留占位保持列对齐。
  - 卡片高度随数值行显示动态估算（52/86px），滚动上限 300px；最小 980 宽截图右栏不重叠。
- **字体发虚**：`power.rs` Canvas 设置名 12→13、分组 11.5→12.5、GUID 11 等宽→12`crate::body_font()`；表头 13 medium；所有 `.size(12.5)`→13；pick_list `text_size(12.5)`→13；详情从 `Font::MONOSPACE`(细回退、CJK 发虚) 改 `crate::body_font()`、13px、line_height 1.35。截图默认/最小宽度下可读。
- **数值读取与应用**：读取路径未改，只读 live snapshot 仍约 177 个设置；新增 UI 测试环境和手动只读截图覆盖。写入（Apply/隐藏/新建删除/锁定恢复/导入/异核）**本轮没有在真机执行**（用户在用机器、且先前红线只读）；v34 的单元测试/事务回滚测试仍通过。不要宣称已实机写入验证，请用户在方便时按 M4 文档 §5 验收。

### 2.10 Defender 及其他操作日志

- `main.rs::App::update` 包装原 `update_inner`：任何 `Notice` 内容从无→有或变化时写当前会话日志，前缀 `[成功]` 或 `[失败/提示]`；类别按文本启发式归为 Defender / 系统调优 / 电源计划 / 界面操作。因而：
  - Defender 暂停确认/恢复回读、移除确认/阶段1/阶段2/还原结果、错误、提醒都写入；另 `apply_defender_preflight` 写 `Defender预检`（ready/blockers/warnings）；`apply_defender_progress` 写 `Defender移除` 每条进度；`apply_defender_overview` 在 Stage1/Stage2/Restored 写 `Defender结果`（阶段、成功/跳过/失败/待重启数量、失败步骤详情及可重试状态）。
  - 电源计划/调优/Tweaks/规则中心/批量操作等凡产生 App notice 的操作自动写入；颜色/语言/关闭到托盘设置单独写 `[设置]`；`persist_config` 保存成功后写 `[引擎配置] 配置已保存：<Debug>`（包括引擎开关、tick、ProBalance、SmartTrim、性能模式、IdleSaver、目录/电源等全部配置）。
  - `m2::M2State::set_notice` 直接调用 `wa_app::log_session_event` 写 `[M2]`；`WizScanFinished` 写 `[M2清理] 扫描完成：N 项，候选...`；`WizCleanFinished` 写成功/重启/失败/阻止数量、备份 ID、报告路径、前 8 个失败路径；备份失败也写。仍遵守 config.log_enabled/log_max_bytes。
  - 电源锁定看门狗 `lock.rs` 在 `enforce_lock_once` 成功切回时，除原 power-lock.log 外也追加一行到 current session log（类别 `[电源计划守护]`，读取 config.log_enabled）。
- 新增测试 `settings_changes_are_written_to_the_session_log`：用临时 AppCtx 调 SetThemeMode + SetBackgroundEngine，断言日志含“主题模式已保存”“退出后”“[成功]”，测试通过。
- 局限：日志抓的是 UI Notice/关键后端事件，不是每条内部 Win32 调用的逐步审计；失败在 Win32 上层格式化后也会通过 Notice 落盘。用户若要长期诊断，用“日志导出”同时导出上次+本次。

### 2.11 上下左右无法拉伸/缩小

- **真实根因**（用 `WINATELIER_CLOSE_GUARD_LOG` 诊断）：
  1. 启动早期首次 `ensure_close_guard()` 只看到 1 个可见窗口（14x14 `Winit Thread Event Target`），真正主窗口尚不可见；旧逻辑仅在 `saved==0` 时查一次标题/退化取 `windows[0]`，于是 `GUARD_HWND` 永久指向 helper，真正窗口从未收到 `WM_NCHITTEST`。
  2. v35 初次修复把选择改为遍历所有隐藏窗口并用 `GetWindowTextW`，但 guard 线程在第二次调用时卡在读取可见主窗标题（跨线程 GetWindowText 与 winit UI 线程互等），导致主窗始终未 subclass。改为只读 `GetClassNameW`（缓存，不阻塞），选 class `Window Class` 中面积最大的窗口；图标设置也用同一个 main hwnd，不再用 GetWindowText。
  3. `ensure_close_guard` 每次重新解析主窗口，不再只在首次选择；每个可见窗口仍安装 WM_CLOSE guard（包括主窗第二次 pass 可见时）。
- 现在 `enable_frameless_resize_style` 每次对 main hwnd 检查并补 `WS_THICKFRAME|WS_MAXIMIZEBOX|WS_MINIMIZEBOX`（移除一次性 RESIZE_STYLE_APPLIED 限制）；保留 `WM_NCCALCSIZE` 让非客户区=客户区、最大化贴合工作区；`WM_NCHITTEST` 边角 8 个方向按 `GetDpiForWindow` 缩放（8px 逻辑 →125% 10px、150% 12px）。
- **实测**：`.work/test-resize.py` 启动独立 debug 多实例（`WINATELIER_ALLOW_MULTI=1`，仅 `cfg(debug_assertions)` 编译，release 无效；不影响用户 release），真实鼠标拖动：右 +40 px → 宽 1520；下 +30 → 高 930；左 +34 → 宽 1554；上 +26 → 高 956。全部成功。直接 SendMessageTimeout 的数值探针返回 1 似乎受跨进程/权限影响，但真实鼠标拖动是最终依据。
- 该修复涉及 `wa-win/src/lib.rs`；release 部署后需用户实际拖边验证（已用同源 release 的 UI 截图/运行确认，但 release 的拖动式自动化是 debug 做的；代码路径相同）。

## 3. 代码/文件清单（v35 变更）

- `crates/wa-ui/src/plist.rs`：sort_groups tie-break + regression test。
- `crates/wa-ui/src/main.rs`：Select 不再强制 refresh；Notice PartialEq + update wrapper 日志；power/junk demo hooks；debug 多实例开关；显式设置日志；power persist log；M2 wizard hook。
- `crates/wa-ui/src/detail.rs`：Text 尺寸常量统一、tooltip 估算。
- `crates/wa-ui/src/m2/cleaners_view.rs`：全量重写图标卡片 32/16 类布局；移除旧两个 tab；删除推荐项。
- `crates/wa-ui/src/m2/mod.rs`：CleanerKind 仅两值；移除 empty root/推荐/旧分支；M2 日志；wizard scan/clean 结果日志；ServiceRowItem start_type 保留。
- `crates/wa-ui/src/m2/wizard.rs`：RecycleBin kind 标签。
- `crates/wa-ui/src/pages/power.rs`：方案右栏两行卡片、AC/DC 填充、字体/详情字体、demo power row。
- `crates/wa-feature-powersettings/src/service.rs`：scheme rank/排序 + test。
- `crates/wa-feature-powersettings/src/lock.rs`：守护恢复同步写会话日志。
- `crates/wa-feature-uninstall/src/cleaners.rs`：32 类垃圾、16 类注册表、新扫描、旧扫描删除、忽略 live test；`is_missing_local_file` 支持 `\??\`/`\SystemRoot\`/`system32\`。
- `crates/wa-feature-uninstall/src/clean.rs`：RecycleBin 删除分支；寄存器 value/key 保护细化。
- `crates/wa-feature-uninstall/src/leftover.rs`：深层/嵌套/额外入口/启动键扫描。
- `crates/wa-core/src/m2.rs`：CleanupKind::RecycleBin 变体（ALL 11、标签/parse/rank）。
- `crates/wa-win/src/lib.rs`：guard 主窗口识别用 class，不再 GetWindowText，主窗每次应用 style，DPI hit-test，多实例仅 release 无；诊断日志（env 仅启用时写）。
- `crates/wa-win/src/fs.rs`：reparse 永远不 descend；`query_recycle_bin`；imports SHQUERYRBINFO/SHQueryRecycleBinW。
- `crates/wa-win/src/shell.rs`：沿用 v33 save dialog；未改。
- `crates/wa-app/src/lib.rs`/`daemon.rs`/`logging.rs`：隐藏 PowerShell/cmd flags、`log_session_event`、APP_VERSION=v35-rc、日志测试版本字符串可仍 v33 fixture值（只测试数据）。
- `crates/wa-feature-process/src/engine.rs`：自动化启动 CREATE_NO_WINDOW。
- `README.md`、`docs/HANDOVER.md`、`docs/M4-电源计划-实现与验收.md`、`docs/v35-rc-交接附录-修复清单与验收.md`、v35 截图；镜像。

## 4. GUI/验证证据

截图（docs/）：
- `v35-screenshot-logs-light.png`：release 日志页，验证 v35 会话/旧数据正常；属真实旧引擎运行日志，不是清理演示。
- `v35-screenshot-junk-light.png`：release 垃圾清理桌面宽度三列 32 类图标卡片、无推荐项、按钮“扫描并清理”。
- `v35-screenshot-registry-light.png`：release 注册表清理 16 类图标卡片、默认选择 8/16、无推荐按钮/旧空目录快捷方式。
- `v35-screenshot-power-detail-light.png`：release 选中“硬盘脉冲忽略时间”，左表 13px、右栏三行方案对齐两行卡片、详情 YaHei 13px（范围/默认值显示正常）。
- `v35-screenshot-process-detail-light.png`：release 选中 explorer.exe，`?` 徽章位置；背景列表稳定（同一时刻截图不能证明时间稳定性，tie-break 单测证明）。
- `v35-screenshot-junk-min.png`、`v35-screenshot-registry-min.png`、`v35-screenshot-power-min.png`：debug 980×760 最小宽度（物理1225×950），三列仍可读、按钮不重叠、详情可滚动。
- `.work/crops/original-power.png`：原版 PowerSettingsExplorer 在本机只读参考截图（右侧 平衡/高性能/节能），非交付截图。
- `.work/resize-guard.log` / `.work/test-resize.py`：窗口子类化/四边拖拽诊断证据（保留工作区）。

## 5. 未验证/风险边界（必须诚实）

- 没有真实点击：垃圾/注册表/卸载残留的清理删除、回收站清空、清空调优/服务/计划任务/Defender 移除/还原、电源 Apply/新建删除/锁定恢复/导入/异核数值写入。只读测试和单元/模拟后端是主要证据。
- 注册表只读候选量 211（ActiveX 190）基于本机 Win11；不同机器结果不同。ActiveX 候选可能仍有 32/64 位/系统组件假阳性，默认不勾且排除 Windows 路径；若要全部清理请逐条复核并用备份。
- 垃圾类别 32 类中 Clipboard/Custom 未实现；旧 Edge、部分浏览器安装路径在 Win11 可能为空，属正常无项目而非扫描失败。某些缓存/字体/回收站 needing elevation 或锁占用会失败/计划重启删除，需重启后复查。
- Windows 10 22H2 真实 VM 本轮仍未实测；仅保留静态 CRT/PE 校验，请用户用 v35 新包复验。
- 电源计划值读取只读验证（3 schemes/177 settings，截图显示预期数值）；真实写入/回滚/锁定恢复尚未在本轮点，M4 单元测试（v34 的 35 项）仍全过。
- CMD 弹窗：不能从历史进程列表证明用户看到的每个窗口；当前已查明系统只有 WorkBuddy 插件 cmd（非 WinAtelier），并已堵住软件自身剩余无隐藏标志的控制台启动。若修改源码时仍弹，是 Agent 的 PowerShell/cargo 工具进程。
- 四边拉伸实际鼠标拖拽是在 debug 多实例上验证；release 禁止 debug 多实例 env，但用的是同一 `wa-win` 代码。release 截图与运行正常。

## 6. 复验步骤（下一任/用户）

1. `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --offline -- -D warnings`；`cargo test --workspace --offline` 应为 193 passed（1 ignored live diagnostic 默认不跑；如果算 ignored 不计入 passed）。
2. `cargo build --release --offline --bin winatelier`；`.work/pe_imports.py`/`pe_exports.py` 确认无 CRT、唯一 RTSS=0。
3. 用户关闭旧 WinAtelier 后部署：copy exe→清空 dist data→BUILD-INFO/README UTF-8 BOM+CRLF。**当前 dist 已是 v35-rc，data 空。**
4. 只读 GUI 复验：进程页选中底部后台组/子进程观察 10 秒不乱跳不消失；右侧多个 `?` 不压字；垃圾清理 32 类图标/全宽三列/无推荐/按钮文案；注册表 16 类；电源右侧三计划顺序+两行对齐+详情可读；四边拖动窗口确认。
5. 危险操作留给用户：确认清理前备份选项；若清 ActiveX 请逐条勾选并接受可能失败；卸载残留需选真实软件做前/后注册表与服务对比；电源 Apply/锁定回读验证需用户授权。
6. 文档镜像：主 HANDOVER + v35 附录同步到 ProcessLasso；v34/v33 历史附录保留。

## 7. 其它

- `.work/test-resize.py` 使用 `WINATELIER_ALLOW_MULTI=1` 启动 debug 与当前用户 release 并存；该 env 只在 debug 编译分支识别，不影响 release/打包。debug 数据在 `target\debug\data`；release 冒烟在 `target\release\data`；**不要用 dist data 做测试**。本轮 release 截图从 target\release 跑，dist 仍空。
- 构建/测试日志：`.work/clippy-v35.log`、`.work/test-v35-final.log`、`.work/live-reg-scan.log`、`.work/test-log-v35.log`、`.work/release-v35.log`（保留工作区，不部署）。
- 版本号：`logging.rs APP_VERSION=v35-rc`；v34 M4 的 README/旧文档可能有“v34 当前”历史字样，以主 HANDOVER 顶部与 BUILD-INFO 为准。
