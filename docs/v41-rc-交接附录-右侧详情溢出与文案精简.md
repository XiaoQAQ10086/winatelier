# v41-rc 交接附录：右侧详情面板文字溢出修复 + 顶部提示文案精简

- **日期**：2026-12-21 19:26（Asia/Shanghai）
- **版本**：`v41-rc`
- **触发**：用户反馈「选中部分进程后右侧的排版又出问题了，文字超出UI了，并且顶部提示xxx被拒绝那一串不要加句话并简化表达，不要一股AI味」。
- **发布状态**：**未 commit、未 push、未打 zip**；`git HEAD` 仍为 `cd2d570`，全部改动在 working tree（**已部署 dist**）。
- **构建指纹**：`target\release\winatelier.exe` = **12,134,400 字节**，SHA-256 `6aa947fddc4f2bd0468becf1775c30f2335f41d7fd03bb253ed582a6068f384f`，Built `2026-12-21 19:25`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA6F990` 数据值 0。
- **部署状态**：**已部署 `dist`（2026-12-21 22:59:57）**——用户「已退出」后执行 `python .work/finalize_v41.py`：`dist\WinAtelier-Portable\winatelier.exe` = 12,134,400 字节，SHA-256 `6aa947fddc4f2bd0468becf1775c30f2335f41d7fd03bb253ed582a6068f384f`（与 `target\release` 逐字节一致）；`data\` 0 项；`BUILD-INFO.txt` 为 v41-rc（UTF-8 BOM + CRLF）；`IMPORT_CRT_CHECK=PASS`；`RTSSHooksCompatibility` RVA `0xA6F990` 值 0。

---

## 1. 右侧详情面板文字超出 UI（根因与修复）

### 1.1 根因

`crates/wa-ui/src/detail.rs` 用 `fit_text(text, max_width, size)` 预估截断宽度，但多处传入的 `size` 比实际绘制字号小：

| 文本 | 原 fit 字号 | 实际绘制字号 | 溢出比例 |
|---|---|---|---|
| 进程路径 `path_text`（12.5px） | 11.0 | 12.5 | +13.6% |
| 命令行 `cmd`（11.5px） | 10.0 | 11.5 | +15.0% |
| 副标题 PID/线程（12.5px） | 11.0 | 12.5 | +13.6% |
| 亲和性文本 `aff_text`（12.5px） | 11.0 | 12.5 | +13.6% |
| 回滚条文案（12.5px） | 11.0 | 12.5 | +13.6% |
| 优先级分段按钮（12.5px） | 11.0 | 12.5 | +13.6% |
| 高级调优紧凑单元格（13.0px） | 12.0 | 13.0 | +8.3% |

所以只有**路径/命令行足够长而被截断的进程**（多数系统目录进程、带长参数的浏览器/Electron 进程等）会把省略号后的文本画到卡片右边界之外；路径短的进程不触发截断，看起来正常——对应用户说的「选中部分进程后」。

另有两处未截断的过程相关文本：高级调优右上角 `CPU Sets 0x…`（CPU Sets 为长 64 位掩码时可能超宽）与 I/O/内存/GPU 当前值标签；以及降级状态下 `?` 徽章位置仍按「效能模式 / Efficiency」宽度计算，英文界面用更长的 "Soft throttle" 标签时徽章会压字。

### 1.2 修复

| 文件 | 改动 |
|---|---|
| `crates/wa-ui/src/detail.rs` | 全部 `fit_text` 调用改为与实际绘制字号一致（12.5 / 11.5 / 12.5 / 12.5 / 12.5 / 13.0 / 12.5）；`cs`（CPU Sets）按标题剩余宽度 `fit_text`；I/O/内存/GPU 当前值标签 `fit_text`；高级调优「软节流 / Soft throttle」标签 `fit_text`，并新增 `eco_control_label()` 让 `?` 徽章位置与绘制标签使用同一文案；顶部/详情 `?` 说明文案同步精简（见 §2） |
| `crates/wa-ui/src/plist.rs` | `fit_text` 宽度模型改与 `text_width` 同一权重（空格 0.30、大写 0.64、其余 ASCII 0.56、非 ASCII 1.05），省略号按 1.08em 预算，保证 `fit_text(s, w, size)` 的结果按 `text_width(…, size)` 计量一定 ≤ `w` |
| `crates/wa-ui/src/detail.rs`（测试） | 新增 `fitted_detail_lines_fit_the_size_they_are_drawn_at`：对长路径、长命令行、长参数、中文长名在 11.5/12.5/13.0 与 90/160/220/274 宽度下断言 `text_width(fit_text(...)) <= 宽度` |

## 2. 顶部提示与相关文案精简（去 AI 腔）

| 位置 | 之前（v40） | 现在（v41） |
|---|---|---|
| 进程页顶部琥珀条（`main.rs`） | 两行：「本机 SetProcessInformation(ProcessPowerThrottling) 被系统拒绝（EcoQoS 不可用）：开启「能效模式」只会降为低优先级软节流（琥珀色圆点）。」＋「任务管理器「效率模式」调用的是同一接口；若它那边也打不开，属本机系统层限制（可尝试 sfc /scannow 或检查 PowerThrottling 策略）。」 | 单行：「**本机开不了 EcoQoS，开启「能效模式」只会把进程优先级降为「低」。**」（英文：`EcoQoS isn't available here; turning on Efficiency mode only lowers the process priority to Low.`） |
| 详情面板 `?` 说明（降级） | 标题「效能模式（本机仅降级为低优先级软节流）」；正文提 SetProcessInformation / 任务管理器同一接口 | 标题「效能模式（本机不可用）」；正文「本机开不了 EcoQoS，开启后只会把进程优先级降为「低」\n任务管理器里同样开不了」 |
| 操作结果后的提示（`wa-feature-process/src/lib.rs`） | 「（本机 SetProcessInformation(ProcessPowerThrottling) 被系统拒绝，已降级为 IDLE 低优先级软节流；任务管理器「效率模式」调用的是同一接口）」 | 「（本机开不了 EcoQoS，已降为低优先级）」 |
| 规则引擎日志（`engine.rs`） | 「（软节流：SetProcessInformation 被系统拒绝）」 | 「（软节流）」 |
| 规则页标签（`rules.rs`） | 「能效模式（本机仅低优先级软节流）」 | 「能效模式（本机仅降为低优先级）」 |
| ProBalance 说明（`automations.rs`） | 「本机 EcoQoS 不可用：仅把被抑制进程降为低优先级」 | 「本机开不了 EcoQoS，只把被抑制进程降为低优先级」 |
| 会话日志 `[环境]` 行 / 探针摘要 | 保留技术细节（`EcoQoS=不可用：SetProcessInformation(ProcessPowerThrottling) 失败，错误码 1（ERROR_INVALID_FUNCTION/函数不正确）…`），便于诊断 | 不变 |

## 3. 门禁与构建

- `cargo fmt --all -- --check` PASS
- `cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告
- `cargo test --workspace --offline` **204 passed / 1 ignored / 0 failed**（v40 为 203，新增详情截断回归测试 1 项）
- `cargo build --release --offline --bin winatelier` PASS
- `IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA6F990` 值 0）
- 版本号：`wa-app/src/logging.rs` `APP_VERSION = "v41-rc"`

## 4. 用户验收

1. （已完成）关闭正在运行的 `winatelier.exe` 后执行 `python .work/finalize_v41.py` 覆盖 `dist`；启动 `dist\WinAtelier-Portable\winatelier.exe` 即可。
2. 启动后选中路径/命令行很长的进程（如 `C:\Windows\System32\DriverStore\…`、浏览器子进程、WindowsApps 应用），右侧详情卡片里的路径、命令行、副标题、亲和性、回滚条都应完整落在卡片内并以 `…` 结尾，不再越过右边界。
3. 进程页顶部提示应只有一行短句，不再是两行技术说明。

## 5. 验证边界

- 本轮未启动 GUI、未截图（用户在用机玩游戏）；溢出根因来自代码走查（fit_text 字号与实际绘制字号不一致，误差 8%–15%），并通过新回归测试用 `text_width` 计量断言固定；若用户实机仍有溢出，请告知具体进程名与页面位置，再按该进程文本定位。
