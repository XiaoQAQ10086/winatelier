# Stage 0 — 地基验证报告

- 日期：2026-12-17
- 触发：用户说「UI 用最新的 GPUI，不用 kit，动手」
- 结论：**主要门槛通过，内存口径需要你拍板（见 §5）**

## 1. 本轮做了什么

- 新建 Cargo workspace 仓库骨架：`wa-core / wa-feature-api / wa-compat / wa-win / wa-engine / wa-app / wa-ui`
- 写 ADR、性能红线、兼容矩阵骨架、CLEANROOM、许可证（MIT OR Apache-2.0）
- 用 **官方 GPUI 0.3.0（zed-industries/gpui）+ gpui_platform 0.3.0**（非 GPUI Kit）做了第一个空窗口 `wa-ui`（`winatelier.exe`）
- 写并跑通 `tools/measure-stage0.ps1`（冷启动、内存、空闲 CPU、退出残留）
- 抓图：`docs/stage0-screenshot.png`（PrintWindow 截到窗口；看到中文正常渲染）

## 2. 环境 / 版本

| 项 | 值 |
|---|---|
| OS | Windows 11 Pro 64-bit 10.0.26300（26H2），基准机 |
| CPU | AMD Ryzen 7 7800X3D，8C/16T |
| RAM | 15.7 GB |
| Rust | rustc 1.102.0-nightly (995a63205 2026-12-14) / cargo 1.102.0-nightly (7eba9fe95 2026-12-11) |
| 目标 | x86_64-pc-windows-msvc |
| UI crate | gpui 0.3.0, gpui_platform 0.3.0（Apache-2.0，2026-12-09 发布） |
| 产物 | `target/release/winatelier.exe`：8,574,976 字节（≈8.2 MiB） |

## 3. 实测结果（5 次运行，每次空闲 5 秒；详见 stage0-measurement-short5s.json）

| 门槛 | 红线 | 实测（平均） | 结论 |
|---|---:|---:|---|
| 冷启动：进程启动→首帧 ready 文件 | ≤1 s | **141.1 ms**（范围 137.7–149.3） | ✅ 通过 |
| 冷启动：进程启动→主窗口可见 | ≤1 s | **151.1 ms**（范围 140.3–161.2） | ✅ 通过 |
| 空闲 CPU（5 秒样本均值） | <0.1% | **0.047%**（短样本，含 1 次 0.195% 噪声） | ⏳ 以 5 分钟长测为准 |
| 专用工作集（任务管理器默认“内存”） | ≤50 MB | **18.5 MB**（17.5–18.8） | ✅ 通过 |
| WorkingSet64（含共享页，`Get-Process WorkingSet64`） | ≤50 MB（原文字面） | **61.0 MB**（60.8–61.4） | ❌ 超线约 11 MB → 见 §5 |
| 退出后残留 | 0 | 5/5 次 0 残留；`CloseMainWindow` 后正常退出 | ✅ 通过 |
| 句柄 / 线程（空闲） | — | 507–513 / 32–34 | 记录 |
| 中文渲染 | 可见 | 截图中文正常（WinAtelier / Windows 工坊 / 基础验证窗口 / …） | ✅ 通过 |
| 子进程 | 0 | 0（单进程） | 记录 |

5 分钟空闲 CPU 长测：见 `stage0-measurement.json`（`measure_seconds: 300`）。
**结果：0.021%（<0.1% → 达标）。** 同一次长测：WorkingSet64 60.8 MB、专用工作集 18.9 MB、startup_ready 146.8 ms、startup_window 174.3 ms、退出 clean=True、residue 0、handles 510、threads 33。

## 4. 哪些还没验证（不能吹）

- **Win10 1507 VM 可运行性**：没有 VM 环境，未测 ❓。
- **中文 IME 输入**：本窗口没有文本输入框，未测（留到 M1 的输入框）。
- **高 DPI**：当前单屏 100% 基线，未测其他缩放。
- **默认管理员 manifest**：stage 0 还没加 `requireAdministrator`（先不把 UAC 拦在测量里）。
- **GPUI 0.14?** 不是 —— 用的是 crates.io 最新 `gpui` 0.3.0；GPUI Kit 1.0 没用。

## 5. 需要你拍板：内存那个 ≤50 MB 的口径

我们原来写「主进程+托盘总工作集 ≤50 MB」时没有定义 Windows 的两种“工作集”：

- **专用工作集（private working set）**：任务管理器默认「内存」列，`Get-Counter '\Process(winatelier)\Working Set - Private'` = **18.5 MB** → 通过 50 MB。
- **WorkingSet64（total working set）**：`Get-Process` 的 WorkingSet64，包含 D3D/共享 DLL 的共享页 = **61.0 MB** → 超出 50 MB 11 MB。

两种都是合法读法（Task Manager 默认显示的是前者）。我的建议：**红线用「专用工作集」**（用户实际看到的数字，也更能反映本程序自己占的物理内存），同时每次报告两个数都写出来。
但按我们之前「数字只能下调」的约定，这个口径要你确认。若坚持「WorkingSet64 ≤50 MB」的字面红线：GPUI 0.3 基线 61 MB 不达标 →
①继续优化试一下（关默认 feature / 减少缓存），②还不行就按约定回来商量换 egui 0.36，或 ③你同意把「总」改按专用工作集。

更细的归属对照：[STAGE0-memory-analysis.md](STAGE0-memory-analysis.md)（空 GPUI 窗口 58.0 MB ≈ 全部超线的 95%；我们的界面内容只加 2.9 MB）。

## 6. 文件 / 复现

- 测：`powershell -File tools/measure-stage0.ps1 -Runs 5 -SettleSeconds 5 -MeasureSeconds 5`
- 长测：`powershell -File tools/measure-stage0.ps1 -Runs 1 -SettleSeconds 5 -MeasureSeconds 300`
- 截图：`powershell -File tools/capture-stage0.ps1`
- 结果：`docs/stage0-measurement-short5s.json`（5 次）、`docs/stage0-measurement.json`（5 分钟）、`docs/stage0-screenshot.png`
- 构建：`cargo build --release -p wa-ui` → `target/release/winatelier.exe`
