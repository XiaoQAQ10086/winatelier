> 注：本文是 2026-12-17 GPUI 时期的历史分析；之后 UI bakeoff 改用 iced 0.14，见 UI-BAKEOFF.md / ADR-0003。

# Stage 0 内存归属分析：60.9 MB 是不是 UI 层导致的？

- 日期：2026-12-17
- 问题：内存超出（WorkingSet64 60.9 MB vs 50 MB 红线）是 UI 层面导致的吗？
- 数据：`docs/stage0-measurement-short5s.json`、`docs/stage0-memory-baseline-minimal.json`

## 结论

**是——主要是 UI 框架（GPUI 0.3 + D3D11 渲染）的基础开销，不是我们的界面内容，也不是业务代码。**
即使把界面清空，也还有 58 MB，仍然超过 50 MB 的字面红线。

## 对照实验

同一个 crate、同一份源、同样的窗口大小（980x600）、同一个测量脚本：

| 二进制 | 内容 | WorkingSet64 | 专用工作集 | 线程 | 启动到窗口 |
|---|---:|---:|---:|---:|---:|
| `target/release/winatelier.exe` | Stage 0 全套：标题、中文、4 张卡片 | **60.9 MB** | **18.5 MB** | 33 | 151.1 ms |
| `target/release/examples/minimal.exe` | 只有一个空 `div()` | **58.0 MB** | **17.3 MB** | 29 | 155.5 ms |
| 差（我们的界面内容） | | **+2.9 MB** | **+1.2 MB** | +4 | — |

- **空 GPUI 窗口 = 58.0 / 60.9 = 95.2% 的 WorkingSet64**，它在没有任何业务内容时就已存在。
- 我们的 UI 内容（所有中文文字、卡片、边框）只加了 **2.9 MB**（5%）。
- 所以「超 50 MB」的根因是 GPUI 的 UI 栈基线，不是我们写的卡片/中文文案。删光界面也低不过 50。

## 为什么还有 40 多 MB 是“共享”的

- 专用工作集 18.9 MB（任务管理器默认“内存”列）- WorkingSet64 60.8 MB → **差 41.9 MB 是共享页面**。
- 空窗口的共享部分也已有 40.7 MB（58.0−17.3）。
- 进程加载了 D3D11/文字排版所需的系统 DLL 与 NVIDIA 驱动用户态组件（如 `d3d11.dll`、`D3DCOMPILER_47.dll`、`dwrite.dll`、`nvgpucomp64.dll`、`nvwgf2umx.dll` 等）。
  它们大多是与其它进程共享的 DLL 页面，算在 WorkingSet64 里，但不是本程序独占的内存。

## 试过的选项（不能拿来充当门槛）

- `EmptyWorkingSet`（OS 的工作集裁剪，power shell psapi 测）：63.5 MB → **8.1 MB**，2 秒后 8.4 MB。
  这是系统把页换出，不是真的少占内存，**不能当“空闲内存”门槛的结果**；以后可以做成“释放内存”按钮，不计基线。
- 若死守 `WorkingSet64 ≤50 MB`：只能换更轻的 UI 栈（egui 0.36 待实测），或接受“专用工作集 18.5 MB 已达线”这个口径。
- 如果接受「任务管理器的默认内存列 = 专用工作集」，则 18.5 MB 通过，√。

## 复现

```powershell
cargo build --release -p wa-ui --example minimal
.\tools\measure-stage0.ps1 -Exe .\target\release\examples\minimal.exe -Runs 3 -SettleSeconds 5 -MeasureSeconds 5 -OutFile .\docs\stage0-memory-baseline-minimal.json
```
