# Stage 0 — 地基验证报告（iced 0.14 最终版）

- 日期：2026-12-17
- UI 选型过程：GPUI 0.3（初版）→ UI bakeoff → 用户 13:56「改用 iced」→ **iced 0.14.0 + tiny-skia lean**（ADR-0003）
- 结论：**全部门槛通过**（内存约 22 MB，只有原 GPUI 的 1/3）

## 1. 现在是什么

- Cargo workspace：`wa-core / wa-feature-api / wa-compat / wa-win / wa-engine / wa-app / wa-ui`
- `wa-ui` 用 **iced 0.14.0**，`default-features = false`，features = `["tiny-skia","crisp","thread-pool"]`（软件渲染 lean 配置，见 ADR-0003）
- Stage 0 界面：同款四卡（WinAtelier、Windows 工坊、iced 0.14 基础验证窗口、中文文案），截图 `docs/stage0-screenshot.png`
- 旧 GPUI 版已退役：ADR-0002 标 superseded；旧数据存档见 `stage0-measurement-gpui-*.json`

## 2. 环境 / 版本

| 项 | 值 |
|---|---|
| OS | Windows 11 Pro 64-bit 10.0.26300（26H2），基准机 |
| CPU | AMD Ryzen 7 7800X3D，8C/16T |
| RAM | 15.7 GB |
| Rust | rustc 1.102.0-nightly / cargo 1.102.0-nightly，x86_64-pc-windows-msvc |
| UI crate | **iced 0.14.0**（MIT）· tiny-skia 软件渲染 · 无 wgpu · 无 GPUI |
| 产物 | `target/release/winatelier.exe`：2,998,272 字节（≈2.86 MiB） |

## 3. 实测（5 次运行，每次空闲 5 秒；`stage0-measurement-short5s.json`）

| 门槛 | 红线 | 实测（平均） | 结论 |
|---|---:|---:|---|
| 冷启动：进程启动→主窗口可见 | ≤1 s | **28.5 ms**（23.8–36.4） | ✅ 通过 |
| 空闲 CPU（5 秒样本均值） | <0.1% | **0.004%** | ✅ 通过 |
| WorkingSet64（`Get-Process`，含共享页） | ≤50 MB | **22.2 MB**（21.9–22.6） | ✅ 通过 |
| 专用工作集（任务管理器默认“内存”） | ≤50 MB | **7.5 MB**（7.2–8.0） | ✅ 通过 |
| 退出后残留 | 0 | 5/5 次 0 残留 | ✅ 通过 |
| 句柄 / 线程（空闲） | — | 216 / 24 | 记录 |
| 中文渲染 | 可见 | 截图中文正常（WinAtelier / Windows 工坊 / iced 0.14 基础验证窗口） | ✅ 通过 |
| 子进程 | 0 | 0（单进程） | 记录 |

**5 分钟空闲 CPU 长测**（`stage0-measurement.json`，`measure_seconds: 300`）：`avg_idle_cpu_pct = 0.000%`（<0.1% → 达标）；同一次：WorkingSet64 21.9 MB、专用工作集 7.2 MB、startup_window 39.8 ms、exit_clean=True、residue 0、handles 215、threads 24。
（`stage0-measurement-iced-5min-firsttry.json` 是加 `.exit_on_close_request(true)` 前的早测：exit 字段 false 是测量脚本 WaitForExit 5 秒未等到；60s 复测/5 次短测都 clean，加显式 `.exit_on_close_request(true)` 后的第二次 5 分钟长测 exit_clean=True。firsttry 留作故障记录。）

## 4. 哪些还没验证（不能吹）

- **Win10 1507 VM 可运行性**：没有 VM 环境，未测 ❓。
- **中文 IME 输入**：窗口没有文本输入框，未测（留到 M1）。
- **高 DPI**：当前单屏 100% 基线，未测其他缩放。
- **默认管理员 manifest**：stage 0 还没加 `requireAdministrator`（先不把 UAC 拦在测量里）。

## 5. 内存口径（已解决）

GPUI 初版时 WorkingSet64 61 MB 超线，追问「是不是 UI 层导致的」→ 做空窗口对照：空 GPUI 58 MB ≈ 95% 是 GPUI+D3D11 栈的基础成本。
之后 UI bakeoff 比较了 egui 78.8、iced 21.9、Slint 22.4、纯 Win32 11.4 → 用户改用 **iced**。
现在 **WorkingSet64 22.2 和专用工作集 7.5 两个数都低于 50 MB**，不用再拍板口径。
详见 `UI-BAKEOFF.md`、`STAGE0-memory-analysis.md`。

## 6. 文件 / 复现

- 测：`powershell -File tools/measure-stage0.ps1 -Runs 5 -SettleSeconds 5 -MeasureSeconds 5`
- 长测：`powershell -File tools/measure-stage0.ps1 -Runs 1 -SettleSeconds 5 -MeasureSeconds 300`
- 截图：`powershell -File tools/capture-stage0.ps1`
- 结果：`docs/stage0-measurement-short5s.json`（5 次）、`docs/stage0-measurement.json`（5 分钟）、`docs/stage0-screenshot.png`
- 构建：`cargo build --release -p wa-ui` → `target/release/winatelier.exe`
