# v39-rc 交接附录：效能模式如实降级 + 后台进程末尾无图标/点击后消失修复

- **日期**：2026-12-21 18:43（Asia/Shanghai）
- **版本**：`v39-rc`
- **过程**：用户 v38-rc 反馈 3 项（① 效能模式开启后任务管理器不显示 Win11 效率模式；② 进程管理「后台进程」倒数几个进程没有图标、点击后突然自己消失；③ 以后每改一次就更新交接文档）。本轮完成 ①② 的代码修复与 ③ 的文档同步。
- **发布状态**：**未 commit、未 push、未打 zip**；`git HEAD` 仍为 `cd2d570`，所有改动在 working tree。
- **交付指纹**：`dist\WinAtelier-Portable\winatelier.exe` = **12,134,912 字节**，SHA-256 `e3b185daa3ebfe620d9ef2f3333609cacc61d77c4e6bcc81ba27f5cab19c82d7`（与 `target\release\winatelier.exe` 逐字节一致），Built `2026-12-21 18:43:19`；`dist\...\data\` 已清空为 0 项；`BUILD-INFO.txt` UTF-8 BOM + CRLF。
- **门禁**：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告；`cargo test --workspace --offline` **203 passed / 1 ignored / 0 failed**（v38 为 201）；`cargo build --release --offline --bin winatelier` PASS；`IMPORT_CRT_CHECK=PASS`（无 VCRUNTIME/UCRT/api-ms-win-crt）；`PE_EXPORTS_COUNT=1`，唯一导出 `RTSSHooksCompatibility` RVA `0xA6FA10` 数据值 0。

---

## 1. 用户反馈原文与本轮范围

1. 「效能模式开启后在任务管理器中查看并未生效，没有显示 Win11 的效率模式。」
2. 「进程管理页面下的后台进程倒数几个进程没有图标点击后会突然自己消失，不知道什么问题引起的。」
3. 「每改动一次你就更新交接文档。」

---

## 2. 问题 ①：效能模式（EcoQoS）为什么在任务管理器里看不到绿叶

### 2.1 现场证据（全部为本机实测，非推断）

**A. 用户 18:23 的 v38-rc 会话日志**（`dist\WinAtelier-Portable\data\logs\current\actions.log`，部署前已备份到 `.work/evidence-v38-userdata/`）：

```
2026-12-21 18:23:12 [手动] 已把 WorkBuddy-app.exe (PID 7280) 的能效模式：关闭 → 开启，已读回确认（回滚记录 #1）（当前 CPU 使用低优先级软能效模式）
2026-12-21 18:23:34 [手动] 已把 WorkBuddy-app.exe (PID 3832) 的能效模式：关闭 → 开启，已读回确认（回滚记录 #2）（当前 CPU 使用低优先级软能效模式）
```

这条后缀只在 `wa_win::efficiency_mode_supported()` 返回 **false** 时追加（见 v38 `crates/wa-feature-process/src/lib.rs` 的 `apply_efficiency_mode`），说明**用户真实桌面（管理员权限、非沙箱）里 `GetProcessInformation(ProcessPowerThrottling)` 本身就失败**，WinAtelier 当时走的是「IDLE 低优先级降级」，不是真 EcoQoS。

**B. 探针实测（Python ctypes，Bash 与 PowerShell 两条路径结果一致）**：

| 调用 | 结果 |
|---|---|
| `GetProcessInformation(GetCurrentProcess(), 4, &state, 12)` | 返回 0，`GetLastError = 1`（`ERROR_INVALID_FUNCTION`） |
| `SetProcessInformation(self, 4, {Version=1, ControlMask=1, StateMask=1}, 12)` | 返回 0，`GetLastError = 1` |
| `GetProcessInformation(explorer.exe 句柄, 4, &state, 12)` | 返回 0，`GetLastError = 1`（不是本进程/沙箱特有） |
| `NtQueryInformationProcess(self, 0x4D, buf, 12)` | `0xC0000002`（`STATUS_NOT_IMPLEMENTED`） |
| `NtQueryInformationProcess(self, 0x4D, buf, 其他长度)` | `0xC0000004`（`STATUS_INFO_LENGTH_MISMATCH`，说明内核认识该类且期望 12 字节） |
| `NtSetInformationProcess(self, 0x4D, buf, 12)` | `0xC0000002`（`STATUS_NOT_IMPLEMENTED`） |
| 对照：`NtQueryInformationProcess(self, 0/7, ...)` | `STATUS_SUCCESS`（探测本身有效） |

**C. `kernelbase.dll` 反汇编（capstone）**：`SetProcessInformation(h, 4, ptr, 12)` 校验完 `sizeof==12` 后 `lea edx, [rdi+0x41]` → `edx = 0x4D`，再调 `NtSetInformationProcess`。即 Win32 的 `ProcessPowerThrottling=4` 就是 NT 类 `0x4D`（`ProcessPowerThrottlingState`），SDK 10.0.26100.0 `processthreadsapi.h` 里枚举值也为 4。内核返回 `STATUS_NOT_IMPLEMENTED`，kernelbase 映射成 `ERROR_INVALID_FUNCTION(1)`。

**D. `Taskmgr.exe` 反汇编（本机 6,134,616 字节版本）**：任务管理器在 `AtmViewItem::UpdateSuspendedOrEfficiencyModeStatus` 中：

- `0x24BCD–0x24BD3`：`NtQueryInformationProcess(hProcess, 0x4D, buf, 12, 0)`；
- 返回负状态（如 `STATUS_NOT_IMPLEMENTED`）→ `0x24D6A` 记日志并 `0x24DC1` 直接返回，**不会继续**走到 `0x24C00` 的 `GetPriorityClass` / `cmp eax,0x40(IDLE)` 分支；只有查询成功时才读 `StateMask & 1`（EcoQoS）并把 `IDLE` 优先级也算作效率模式。

→ **在本机上，任务管理器对任何进程（包括系统自己节流的后台进程）都读不到 `0x4D`，因此不可能画出效率模式绿叶；「把优先级改成低」也不会触发绿叶。** 这不是 WinAtelier 参数写错，而是 Windows 内核在 Build 26300 上拒绝了该信息类。

**E. 本机环境**：Windows 11 Pro（ProductName Windows 10 Pro / DisplayVersion 26H2 / CurrentBuild 26300 / UBR 10253），`ntoskrnl.exe` 文件版本 10.0.26100.10248；AMD Ryzen 7 7800X3D 8C/16T；`HKLM\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling` 不存在（排除 `PowerThrottlingOff=1` 组策略开关）。

### 2.2 v38 代码的问题（为什么用户觉得“开了但没生效”）

- `set_efficiency_mode` 在 `efficiency_mode_supported()==false` 时**静默**把进程设为 `IDLE_PRIORITY_CLASS` 并返回 `Ok`；
- `read_efficiency` 把 `IDLE_PRIORITY_CLASS` 直接当成 `efficiency_mode = Some(true)`；
- 列表把任何 IDLE 进程画成绿色圆点，详情页显示「效能模式」胶囊与选中「开」，标题写「Win11 EcoQoS」；
- 结果：WinAtelier 自己说“已开启/已读回确认”，任务管理器却永远没有绿叶 —— 用户看到的就是这个矛盾。

### 2.3 v39 修复（如实区分「原生 EcoQoS」与「低优先级软节流」）

| 文件 | 改动 |
|---|---|
| `crates/wa-win/src/sys.rs` | 新增 `EfficiencySupport { NativeEcoQos, IdleFallback }`、`efficiency_support()`（进程级 OnceLock 缓存 `GetProcessInformation(4)` 及错误码）、`efficiency_probe_summary()`；`efficiency_mode_supported()` 改为 `matches!(support, NativeEcoQos)`；`read_efficiency`：原生支持时**只**读 `PROCESS_POWER_THROTTLING_EXECUTION_SPEED` 位（`GetProcessInformation` 失败返回 None，不再用 IDLE 冒充）；降级时返回 `priority == IDLE_PRIORITY_CLASS`；`set_efficiency_mode`：降级/关闭时仅在当前为 IDLE 时才恢复 `NORMAL_PRIORITY_CLASS`，不再把原本的 低于正常/高 等优先级覆盖成正常；新增 `pub(crate) prepare_process_access()`（见 §3） |
| `crates/wa-win/src/lib.rs` | 重导出 `EfficiencySupport`、`efficiency_support`、`efficiency_probe_summary`；`snapshot_processes()` 开头调用 `sys::prepare_process_access()`；`efficiency_mode_round_trip_on_child` 测试先把子进程优先级归一为 Normal 并分支断言原生/降级；新增 `efficiency_probe_summary_is_actionable` |
| `crates/wa-app/src/lib.rs` | 新增 `efficiency_mode_native()`、`efficiency_probe_summary()` 门面；会话头新增一行 `[环境] 能效模式：EcoQoS=原生支持…` 或 `EcoQoS=内核不支持（GetProcessInformation 失败，错误码 1；仅能降级为 IDLE 低优先级，任务管理器不会显示效率模式绿叶）`，下次用户日志自带诊断 |
| `crates/wa-app/src/logging.rs` | `APP_VERSION` → `v39-rc` |
| `crates/wa-feature-process/src/lib.rs` | `apply_efficiency_mode` 在降级时提示改为：`（当前系统内核未实现 EcoQoS / ProcessPowerThrottling，已降级为 IDLE 低优先级软节流；任务管理器不会显示效率模式绿叶）`；`extended_attributes_roundtrip_and_undo` 测试先归一子进程优先级为 Normal（详见 §5.2） |
| `crates/wa-feature-process/src/engine.rs` | 规则引擎应用 `Efficiency` 时，降级情况下日志值写 `开启（软节流，内核不支持 EcoQoS）` |
| `crates/wa-ui/src/detail.rs` | `DetailModel` 新增 `eco_native: bool`（参与帧缓存签名）；降级时标签改「软节流 / Soft throttle」，胶囊改琥珀色「软节流」，`?` 说明标题/正文改成本机真实情况（内核拒绝 ProcessPowerThrottling，任务管理器不会显示绿叶）；原生支持时文案保持 Win11 EcoQoS |
| `crates/wa-ui/src/plist.rs` | 列表角标：仅原生 EcoQoS 为绿色圆点；降级 + IDLE 为**琥珀色**圆点，不再冒充任务管理器绿叶；`classify_process` 增补 PPL 安全进程名（见 §3） |
| `crates/wa-ui/src/main.rs` | 进程页在 `!wa_app::efficiency_mode_native()` 时显示两行琥珀色提示条：「本机 Windows 内核未实现 EcoQoS（ProcessPowerThrottling）：开启『能效模式』只会降为低优先级软节流（琥珀色圆点）。任务管理器读取同一内核状态也会失败，因此本机任何进程都不会显示效率模式绿叶。」；`detail_model()` 填 `eco_native` |
| `crates/wa-ui/src/pages/rules.rs` | 规则编辑「能效模式 (EcoQoS)」标签在降级时改「能效模式（本机无 EcoQoS，仅低优先级软节流）」 |
| `crates/wa-ui/src/pages/automations.rs` | ProBalance「抑制时同时开启能效模式（EcoQoS）」说明在降级时改为「本机内核不支持 EcoQoS：仅把被抑制进程降为低优先级（任务管理器不显示绿叶）」 |

### 2.4 用户可做的系统侧确认（可选）

- 打开任务管理器 → 右键任意后台进程看「效率模式」：在本机上它同样会失败/不生效，并且任何进程都不会出现绿叶（因为 `Taskmgr.exe` 走同一个 `NtQueryInformationProcess(0x4D)`）。
- 若其他机器/重装系统上内核正常，WinAtelier v39 会自动走原生 EcoQoS 分支（`[环境] 能效模式：EcoQoS=原生支持…`），任务管理器即可看到绿叶。
- 本机若要真正恢复 EcoQoS，只能在系统侧处理（`sfc /scannow` / `DISM /Online /Cleanup-Image /RestoreHealth` / 系统更新 / 非精简版镜像）；WinAtelier 不修改内核、不伪造状态。

---

## 3. 问题 ②：后台进程倒数几个没有图标、点击后突然自己消失

### 3.1 根因（代码路径 + 用户日志时序）

1. `wa-win::snapshot_processes()` 每秒枚举 Toolhelp 列表并对每个 PID 调 `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`；**它自己不启用任何特权**。`ensure_process_privileges()`（启用 `SeDebugPrivilege` + `SeIncreaseBasePriorityPrivilege`）只在 `wa-win::sys::query_detail()` / `open_set()` 里调用。
2. v38 流程里，第一次**点击/选择任意进程**后，下一次 1 秒刷新首次调用 `query_detail()` → 进程令牌一次性启用 `SeDebugPrivilege`；此后同样的 `OpenProcess` 能打开之前打不开的 SYSTEM 服务进程。
3. 打不开时：`path = None`、`priority = None`、`private_bytes = 0`、`efficiency_mode = None` → 列表按内存降序排在最后、没有图标（占位符）、优先级显示「—」；`classify_process` 因拿不到 `C:\Windows\System32\...` 路径而把名字不在系统名单里的 SYSTEM 进程（如 `WUDFHost.exe`、`WmiPrvSE.exe`、`dasHost.exe`、`wlanext.exe` 等）分到「后台进程」。**这些正是「后台进程倒数几个没有图标」的行。**
4. 点击后特权被启用 → 下一拍快照读到 `path = C:\Windows\System32\...` → `classify_process` 改判成 `System` → 行**从「后台进程」分区末尾消失**（实际是移动到下面的「Windows 进程」分区，用户视觉上是突然消失）；第三方 SYSTEM 服务（`nvcontainer.exe`、`NVDisplay.Container.exe` 等）则留在后台分区但突然多出图标和内存值。

### 3.2 v39 修复

| 文件 | 改动 |
|---|---|
| `crates/wa-win/src/sys.rs` | `prepare_process_access()`：在**第一次快照之前**就启用 `SeDebugPrivilege` / `SeIncreaseBasePriorityPrivilege`（OnceLock 只执行一次） |
| `crates/wa-win/src/lib.rs` | `snapshot_processes()` 开头调用 `prepare_process_access()` → 从第一帧起快照权限一致，不再有「点击前 / 点击后」两种进程集合，行不会在点击后换分区 |
| `crates/wa-ui/src/plist.rs` | `classify_process` 的系统名单增补 PPL / 安全核心进程：`msmpeng.exe`、`nissrv.exe`、`securityhealthservice.exe`、`sgrmbroker.exe`（即使特权也拿不到路径，按名字稳定归入「Windows 进程」，不会卡在后台分区末尾） |
| `crates/wa-ui/src/plist.rs` | 新增回归测试 `pathless_system_services_never_jump_between_sections`：上述名字在「无路径」和「有 System32 路径」两种状态下都必须分类为 `System`；第三方 `nvcontainer.exe` 两种情况都必须分类为 `Background` |

### 3.3 验证边界（诚实说明）

- 当前 Agent 的 Bash/PowerShell 进程是**非管理员**，无法在本机复现「管理员未启用 SeDebugPrivilege 时 `OpenProcess` 被拒 → 启用后成功」的前后差异；根因由代码路径（`snapshot_processes` 不启用特权、`query_detail` 首次启用）+ 用户日志（18:23 之前无任何进程操作、之后才出现详情查询）推出。
- 已用单测固定分类稳定性；用户侧复验方法：启动 v39 → 滚到「后台进程」底部，**第一帧就应该有图标/优先级/内存** → 点击任意几行 → 连续观察 10 秒，行不应消失或换区。若仍出现，请把该行进程名与 PID 发给下一任（可结合会话日志排查）。
- 另：v38 用户日志中一次能效操作出现 1 条 `[手动]` + 2 条 `[界面操作]` 重复记录，本轮未改日志包装逻辑（非用户本轮要求），留待后续统一去重。

---

## 4. 逐文件变更清单（v39-rc）

1. `crates/wa-win/src/sys.rs` — `EfficiencySupport` / `efficiency_support` / `efficiency_probe_summary` / `prepare_process_access` / `read_efficiency` / `set_efficiency_mode`
2. `crates/wa-win/src/lib.rs` — 导出、`snapshot_processes` 先启用特权、测试 2 项（1 改 1 新）
3. `crates/wa-app/src/lib.rs` — `efficiency_mode_native` / `efficiency_probe_summary`、会话头 `[环境] 能效模式` 行
4. `crates/wa-app/src/logging.rs` — `APP_VERSION = "v39-rc"`
5. `crates/wa-feature-process/src/lib.rs` — 降级提示文案；测试子进程优先级归一
6. `crates/wa-feature-process/src/engine.rs` — 规则应用能效模式日志后缀
7. `crates/wa-ui/src/detail.rs` — `DetailModel.eco_native`、标签/胶囊/说明文案、帧缓存签名、测试模型
8. `crates/wa-ui/src/plist.rs` — 列表角标原生/降级区分、PPL 名字分类、分类稳定性测试
9. `crates/wa-ui/src/main.rs` — 进程页降级提示条、`eco_native` 传参
10. `crates/wa-ui/src/pages/rules.rs`、`crates/wa-ui/src/pages/automations.rs` — 降级文案
11. 文档：`docs/v39-rc-交接附录-能效模式与后台进程修复.md`（本文）、`docs/HANDOVER.md`、`README.md`、`docs/ROADMAP-v2.0.md`、镜像 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`、`.workbuddy/memory/2026-12-21.md`

---

## 5. 验证记录

### 5.1 自动门禁

- `cargo fmt --all` → `cargo fmt --all -- --check` PASS
- `cargo clippy --workspace --all-targets --offline -- -D warnings` PASS（0 警告）
- `cargo test --workspace --offline`：**203 passed / 1 ignored / 0 failed**（wa-feature-process 2、wa-win 61、wa-ui 30 + 4 arch_guard 等；日志 `.work/test-v39.log`）
- `cargo build --release --offline --bin winatelier` PASS：`target\release\winatelier.exe` = 12,134,912 字节，SHA-256 `e3b185daa3ebfe620d9ef2f3333609cacc61d77c4e6bcc81ba27f5cab19c82d7`
- PE 校验：`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA6FA10` DATA_VALUE=0

### 5.2 测试环境注意点（供接力）

- 本 Agent 的 Bash/PowerShell 启动的子进程默认是 **IDLE 优先级（0x40）**（沙箱行为）。因此依赖「子进程默认 Normal」的测试直接跑会失败（v38 的 `efficiency_mode_round_trip_on_child` 在本环境实测 FAILED：`Some(true) != Some(false)`）。v39 在 `efficiency_mode_round_trip_on_child` 与 `extended_attributes_roundtrip_and_undo` 开头显式 `SetPriorityClass(Normal)` 归一，使测试不依赖启动器优先级；这既修了环境差异，也让「降级软节流（IDLE）」的读回断言保持确定性。
- 所有探针脚本与日志证据在 `.work/`：`eco_probe*.py`、`kb_disasm.py`、`tm_disasm*.py`、`evidence-v38-userdata/`、`test-v39.log`、`clippy-v39.log`、`build-v39.log`、`finalize_v39.py`。

### 5.3 本轮未做（按红线）

- 未启动 WinAtelier GUI、未注入键鼠、未做 release 截图冒烟（用户正在使用本机；改用单测 + 代码路径 + 用户日志 + 反汇编取证）。
- 未对本机系统做任何写入/修复（`sfc`/`DISM` 需管理员且会改动系统，留给用户决定）。

---

## 6. 用户验收清单（v39-rc）

1. 启动 `dist\WinAtelier-Portable\winatelier.exe`（v39-rc）。
2. **进程页顶部**应出现琥珀色两行提示：本机内核未实现 EcoQoS，「能效模式」只会降为低优先级软节流，任务管理器不会显示绿叶。
3. 打开日志页或 `data\logs\current\actions.log` 会话头，应看到 `[环境] 能效模式：EcoQoS=内核不支持（…错误码 1…）`。
4. 选择任意后台测试进程 → 详情面板高级属性：标签为「软节流 / Soft throttle」，`?` 说明写明本机真实情况；点「开」后底部 Notice 末尾包含「任务管理器不会显示效率模式绿叶」，列表角标应为**琥珀色**圆点而非绿色。
5. 打开任务管理器（Ctrl+Shift+Esc）：本机对任何进程都不会有绿叶（右键效率模式本身也会失败），这是系统内核层面的限制，不是 WinAtelier 未生效。
6. 回到「后台进程」分区，滚到最底部连续观察 10 秒并点击其中多行：**第一帧起**末尾行应有图标/优先级/内存，点击后不应突然消失或换区（原先进程行若属 System32 已从第一帧就在「Windows 进程」分区）。

---

## 7. 交接备注

- 下一任若要继续追查其他系统上的 EcoQoS：先看会话头 `[环境] 能效模式：` 行；`EcoQoS=原生支持` 时详情面板恢复 Win11 文案与绿色圆点。
- 文档红线保持：每轮改动必须同步本附录、`docs/HANDOVER.md` 与 `D:\AI Work\ProcessLasso\WinAtelier-交接文档.md`（逐字节一致）、`.workbuddy/memory/YYYY-MM-DD.md`。
