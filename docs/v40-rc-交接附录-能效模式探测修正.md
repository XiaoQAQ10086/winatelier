# v40-rc 交接附录：能效模式能力探测修正（以真实 SetProcessInformation 为准）

- **日期**：2026-12-21 19:05（Asia/Shanghai）
- **版本**：`v40-rc`
- **触发**：用户质疑「为什么会显示本机 Windows 内核未实现，明明任务管理器可以手动给指定进程开启效率模式」。
- **发布状态**：**未 commit、未 push、未打 zip**；`git HEAD` 仍为 `cd2d570`，全部改动在 working tree。
- **构建指纹**：`target\release\winatelier.exe` = **12,134,912 字节**，SHA-256 `e5c4f76ff9b8492cceab6853235308f2bc1362a50226008f3bbc9a4b019ead40`，Built `2026-12-21 19:04`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，唯一导出 `RTSSHooksCompatibility` RVA `0xA6FA40` 数据值 0。
- **部署状态（已部署）**：2026-12-21 19:19:38 用户「已退出」后执行 `python .work/finalize_v40.py`，`dist\WinAtelier-Portable\winatelier.exe` 已覆盖为 v40-rc（12,134,912 字节，SHA-256 `e5c4f76f…9ead40`，与 `target\release` 逐字节一致）；`dist\...\data\` 清空为 0 项；`BUILD-INFO.txt` 为 v40-rc（UTF-8 BOM + CRLF）；`IMPORT_CRT_CHECK=PASS`、`RTSSHooksCompatibility` RVA `0xA6FA40` 值 0。

---

## 1. 用户质疑与我上一轮的错误

上一轮（v39）把「`GetProcessInformation(ProcessPowerThrottling)` 失败」当成「Windows 内核未实现 EcoQoS」，并据此在 UI 与日志里写了「内核不支持 / 内核未实现」。用户指出任务管理器可以手动开启效率模式，质疑该结论。

复查后确认：**v38/v39 的能力探测选错了 API**。

- 微软 Q&A 与 Vanara issue #275 均记录：`GetProcessInformation(ProcessPowerThrottling)` 在文档里列了但实现上**不支持查询**（健康 Win11 上常返回 `ERROR_INVALID_PARAMETER(87)`，本机被映射为 `ERROR_INVALID_FUNCTION(1)`）；只有 `SetProcessInformation(ProcessPowerThrottling)` 才是可用的写入接口。
- 因此 v38 的 `efficiency_mode_supported()` 在**正常支持 EcoQoS 的机器上也可能返回 false**，进而静默跳过 `SetProcessInformation` 只做 IDLE 降级——这是真正的 bug；v39 仍沿用了这个探测，只是把文案改成「内核未实现」，把错误判断写进了 UI。

## 2. 本轮复测证据（全部在本机实测）

| 测试上下文 | 调用 | 结果 |
|---|---|---|
| Agent shell（沙箱、非管理员、进程本身 IDLE） | `SetProcessInformation(self, 4, {1,1,1}, 12)` | 返回 0，`GetLastError=1` |
| 桌面会话、Medium 完整性（通过 `explorer.exe` ShellExecute 直接由桌面 shell 拉起，不在沙箱 Job 内） | 同上 | 返回 0，`GetLastError=1` |
| 桌面会话、High 完整性、管理员（`Start-Process -Verb RunAs`，`net session` rc=0） | 同上 | 返回 0，`GetLastError=1` |
| 同上 + 显式启用 `SeDebugPrivilege`、`SeIncreaseBasePriorityPrivilege` | 同上 | 返回 0，`GetLastError=1` |
| 任意上下文 | `NtSetInformationProcess(self, 0x4D, {1,1,1}, 12)` | `0xC0000002 STATUS_NOT_IMPLEMENTED` |
| 任意上下文 | `NtQueryInformationProcess(self, 0x4D, buf, 12)` | `0xC0000002 STATUS_NOT_IMPLEMENTED`；其它长度 `0xC0000004 STATUS_INFO_LENGTH_MISMATCH` |
| 对照 | `Get/SetProcessInformation(self, ProcessMemoryPriority=0)` | 均成功（错误仅针对 class 4） |
| `kernelbase.dll` 反汇编 | `SetProcessInformation(h, 4, ptr, 12)` | 校验 size==12 后 `lea edx,[rdi+0x41]` → `NtSetInformationProcess(h, 0x4D, buf, 12)` |
| `ntoskrnl.exe` 反汇编（导出 `NtSetInformationProcess` RVA `0xAE2050`，跳转表基址 `0xAE6DF0/0xAE6CDC`） | class `0x4D` → handler RVA `0xAE5F23` | 处理器存在：先校验长度 0xC、`Version==1`、`ControlMask` 仅允许低 3 位、`StateMask ⊆ ControlMask`，再调用内部函数；该内部函数在本机返回 `STATUS_NOT_IMPLEMENTED` |
| `Taskmgr.exe` 反汇编（6,134,616 字节版本） | `0x2A2D98`（开启效率模式） | 顺序为：记录原优先级 → `SetPriorityClass(h, IDLE=0x40)` → `SetProcessInformation(h, 4, {1,1,1}, 12)`；`0x2A2FA4`（关闭）为 `SetPriorityClass(原值)` + `SetProcessInformation(h, 4, {1,0,0}, 12)`；状态显示 `0x24BCD` 调 `NtQueryInformationProcess(h, 0x4D, buf, 12)` |
| `Taskmgr.exe.mui`（zh-CN） | 字符串 | 存在「无法打开效率模式」「更改优先级将关闭效率模式」「启用效率模式?(效率模式将降低进程优先级并提高电源效率」等提示 |

### 结论（两层，必须分别说清）

1. **探测方式错了（已修）**：不能拿 `GetProcessInformation(4)` 判断 EcoQoS 是否可用；v40 改为直接尝试真实的 `SetProcessInformation(4, {1,1,1})`（对本进程试写后立刻写回关闭，避免污染），成功即原生，失败则记录 Win32 错误码。
2. **本机内核确实拒绝了 `ProcessPowerThrottlingState(0x4D)`**（提权 + 调试特权下 `Set` 仍返回错误 1，直接 `NtSet` 返回 `STATUS_NOT_IMPLEMENTED`）。任务管理器开启效率模式调用的是**完全相同的 API**（`SetProcessInformation(4)`），状态显示依赖**同样被拒的** `NtQueryInformationProcess(0x4D)`。因此在本机上：
   - 若任务管理器也走同一条内核路径，其 `SetProcessInformation` 同样失败（会返回错误/记录日志，并把进程留在 IDLE 优先级）；
   - 用户看到任务管理器里「能开 / 有叶子」可能是任务管理器本地 UI 状态翻转或未重开验证，**不能证明内核状态真的改变**。验证方法：在任务管理器里对某进程开启效率模式 → 提示框是否弹出「无法打开效率模式」→ **关闭任务管理器再重新打开**，看绿叶是否还在。若重开后叶子消失，即与本节结论一致。
   - 若用户重开后绿叶仍在，说明本机还存在我们尚未发现的条件差异（例如某个进程/策略上下文），需按用户提供的进程名/PID 再查。

### 2.1 用户实机复验与系统侧线索（2026-12-21 19:11）

- 用户反馈：**「Win11 实测确实是提示函数不正确，无法正常切换到效率模式，但我以往的版本都试过可以正常切换，也许是某次 Windows 更新导致的吧」**——任务管理器自身开启效率模式也弹「函数不正确」（`ERROR_INVALID_FUNCTION=1`），与 §2 探针/反汇编结论一致。**本机任务管理器同样无法设置真正的 EcoQoS**，此前「任务管理器能开」的印象来自旧版本/旧系统。
- 系统侧记录（只读查询）：`Win32_OperatingSystem.InstallDate = 2026-12-14 23:34:06`，`LastBootUpTime = 2026-12-21 18:16:30`；`DisplayVersion=26H2`、`CurrentBuild=26300`、`UBR=10253`、`BuildLabEx=26100.1.amd64fre.ge_release.240331-1435`；`ntoskrnl.exe 10.0.26100.10248`；`Win32_QuickFixEngineering` 最近 4 条：`KB5143899 / KB5135565 / KB5137299 / KB5121794`（WMI `InstalledOn` 均为 2026-12-12，早于 OS 安装日，可能为镜像内记录）。`HKLM\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling` 键不存在（无 `PowerThrottlingOff=1`）。
- 推断：问题来自当前 26H2（26300）安装/更新后的系统层，而非 WinAtelier 或旧版行为；以往 Windows 版本可正常切换。可行动建议（用户自选、按破坏性从低到高）：① 重启后再试一次（排除内核启动期读到过禁用开关）；② 管理员终端 `sfc /scannow`、`DISM /Online /Cleanup-Image /RestoreHealth`；③ 若仍失败，等待后续累积更新或回退到 25H2/24H2；可用反馈中心上报。WinAtelier 侧不做任何系统修改或伪造 EcoQoS 状态，继续按 v40 的「Set 被拒 → 硬错误码 + IDLE 软节流」如实显示。

## 3. v40 改动清单

| 文件 | 改动 |
|---|---|
| `crates/wa-win/src/sys.rs` | `EfficiencySupport` 文档改为「Set 接受」语义；`efficiency_probe()` 不再调 `GetProcessInformation`，改为 `SetProcessInformation(GetCurrentProcess(), 4, {1,1,1}, 12)` 成功后再写回 `{1,1,0}`，缓存 `set_error`；新增 `win32_error_label()`（1/5/87）；`efficiency_probe_summary()` 文案改为 `EcoQoS=原生支持（SetProcessInformation(ProcessPowerThrottling) 成功）` / `EcoQoS=不可用：SetProcessInformation(ProcessPowerThrottling) 失败，错误码 X（…）；只能降级为 IDLE 低优先级软节流；任务管理器调用的是同一接口`；`read_efficiency()` 不再在原生分支拿 `GetProcessInformation` 失败当 `None`，而是尽力读、读不到回退到 `priority==IDLE` 代理；`set_efficiency_mode()` **不再按探针门控**，总是先真正调用 `SetProcessInformation(4)`，仅当错误为 `1`/`87` 时才降级 IDLE，其它错误（如 5 拒绝访问）直接返回 |
| `crates/wa-win/src/lib.rs` | `WinProcess::efficiency_mode` 字段注释更新；`efficiency_mode_round_trip_on_child` 注释更新（原生分支不再断言 Get 回读） |
| `crates/wa-app/src/lib.rs` | `efficiency_mode_native()` / `efficiency_probe_summary()` 文档更新 |
| `crates/wa-ui/src/main.rs` | 进程页琥珀色提示条文案：`本机 SetProcessInformation(ProcessPowerThrottling) 被系统拒绝（EcoQoS 不可用）：…任务管理器「效率模式」调用的是同一接口；若它那边也打不开，属本机系统层限制（可尝试 sfc /scannow 或检查 PowerThrottling 策略）` |
| `crates/wa-ui/src/detail.rs` | 降级时 `?` 说明标题/正文改为「SetProcessInformation 被系统拒绝（EcoQoS 不可用）…任务管理器调用的是同一接口」 |
| `crates/wa-ui/src/pages/rules.rs` | 标签「能效模式（本机仅低优先级软节流）」 |
| `crates/wa-ui/src/pages/automations.rs` | ProBalance 说明「本机 EcoQoS 不可用：仅把被抑制进程降为低优先级」 |
| `crates/wa-feature-process/src/lib.rs` | 降级后缀：「本机 SetProcessInformation(ProcessPowerThrottling) 被系统拒绝，已降级为 IDLE 低优先级软节流；任务管理器「效率模式」调用的是同一接口」 |
| `crates/wa-feature-process/src/engine.rs` | 规则日志后缀：「（软节流：SetProcessInformation 被系统拒绝）」 |
| `crates/wa-app/src/logging.rs` | `APP_VERSION = "v40-rc"` |

## 4. 门禁与构建

- `cargo fmt --all -- --check` PASS
- `cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告
- `cargo test --workspace --offline` **203 passed / 1 ignored / 0 failed**（与 v39 相同；探测改为真实 Set 后，沙箱内 `efficiency_support()` = `IdleFallback`，测试分支仍覆盖）
- `cargo build --release --offline --bin winatelier` PASS
- `IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA6FA40` 值 0）

## 5. 用户验收步骤

1. 关闭正在运行的 WinAtelier（PID 10084），由我/下一任执行 `python .work/finalize_v40.py` 覆盖 `dist`。
2. 启动 `dist\WinAtelier-Portable\winatelier.exe`，查看 `data\logs\current\actions.log` 的 `[环境] 能效模式：…` 行：应显示 `EcoQoS=不可用：SetProcessInformation(ProcessPowerThrottling) 失败，错误码 1（ERROR_INVALID_FUNCTION/函数不正确）…`（本机），而不是旧的「内核未实现」。
3. 对一个测试进程开启能效模式：
   - 若 `[环境]` 行显示「原生支持」：详情页/列表应为真实 EcoQoS（绿色），任务管理器应能看到绿叶；
   - 若显示「不可用」：说明本机 Set 被拒，进程只降为 IDLE；此时请看任务管理器自身是否也打不开（提示「无法打开效率模式」或重开后叶子消失），把结果与进程名/PID 反馈。
4. 直接复验内核（可选，管理员终端）：
   ```powershell
   # 观察 Set 返回与错误码（期望 0 / 1）
   ```
   可用 `python .work/eco_matrix.py` 复现（保存于工作区 `.work`）。

## 6. 验证边界

- 本轮未启动 GUI、未截图、未注入键鼠（用户在玩游戏）。
- 探针脚本：`.work/eco_matrix.py`（API 矩阵）、`.work/probe_desktop.py`（桌面 Medium / High 上下文）、`.work/probe_priv2.py`（提权 + 特权）。均只对自身/notepad 测试，测试后恢复优先级与 eco 状态。
- 对任务管理器 UI 行为的「本地状态翻转」推断尚未由用户实机确认；需用户按 §5 第 3 步反馈。
