# UI Bakeoff v2 — 所有候选 Rust UI 的轻量对比

日期：2026-12-17（v1 测 egui/iced/GPUI；v2 追加 Slint 与**原生 Win32 自绘 UI 层**）

同口径：Ryzen 7 7800X3D / 16 线程 / 15.7 GB，Win11 26H2 26300，release，980×600 窗口，一行文字的最小窗口；
`tools/measure-stage0.ps1`（5 s settle + 5 s measure，3 次中位；GPUI 原测 5 次）。原始 JSON：`docs/ui-bakeoff-*.json`。

## 结论

| 排名（低开销） | 方案 | WorkingSet64 | 专用工作集 | 线程 | 启动到窗口 | exe | 否决/推荐 |
|---:|---|---:|---:|---:|---:|---:|---|
| 1 | **原生 Win32 自绘 UI 层**（纯 windows-sys） | **11.4** | **1.5** | 4 | 18.7 ms | 0.12 MB | 最低，但全部 UI 自己做 → 看 §3 |
| 2 | **iced 0.14 + tiny-skia lean** | **21.9** | **7.8** | 24 | 28.8 ms | 3.59 MB | **综合最合适 → 主 UI** |
| 2 | **Slint 1.19.1 lean** | **22.4** | **5.9** | 8 | 31.6 ms | 9.61 MB | 性能并列；许可证冲突 → §2 |
| 4 | GPUI 0.3 空窗口（旧主 UI，已退役） | 58.0 | 17.3 | 29 | 153 ms | 8.39 MB | 超 50 MB 红线 |
| 4 | GPUI 0.3 Stage 0 完整界面 | 61.0 | 18.5 | 33 | 150.9 ms | 8.57 MB | 超 50 MB 红线 |
| 6 | egui 0.38 glow lean（最轻） | 78.8 | 46.4 | 13 | 18.8 ms | 12.65 MB | 不达标，没赢 GPUI |
| — | egui 0.38 glow 默认 / wgpu lean / wgpu 默认 | 85.6 / 154.1 / 160.5 | 51.0 / 100.0 / 101.9 | 14/29/30 | — | 14.03 MB | 否决 |
| — | iced 0.14 默认（wgpu） | 134.0 | 92.6 | 37 | 31.1 ms | 9.87 MB | 否决：必须用 tiny-skia lean |
| — | 纯 Win32 空窗口（对照） | 10.1 | 1.1 | 4 | 25.0 ms | 0.12 MB | 基线（空窗口） |

**综合「低开销 + 现代 UI + 解耦」：iced 0.14 + tiny-skia lean 仍是推荐主 UI**（同 v1）。
**Slint 1.19.1 lean 性能几乎完全并列（专用工作集更低 5.9，线程仅 8）但许可证不可接受**：`GPL-3.0-only OR Slint Royalty-free 2.0 OR Slint Software 3.0`，
与已定的 **MIT OR Apache-2.0** 不兼容 —— 除非你愿意把整个项目改成 GPL-3.0 或买商业许可。要不要为 Slint 改许可证，是你的决定。
**原生 Win32 自绘层确实最低**：见 §3 的样机和评估。

## 2. Slint 1.19.1 lean 细节

- `slint = { version = "1.19.1", default-features = false, features = ["std","backend-winit","renderer-software","software-renderer-systemfonts","compat-1-18"] }`
- 冷启动 31.6 ms，空闲 CPU 0%，3/3 正常退出、0 残留；中文（系统字体）在截图 `ui-bakeoff-slint-lean.png` 正常显示。
- 它的声明式 DSL 写 UI 很舒服、主题/控件齐全（自带 Fluent 风格）。
- **硬伤：许可证**（GPL-3.0-only / Royalty-free 2.0 / 商业）。我们当前 `Cargo.toml` 是 `MIT OR Apache-2.0`。所以不能直接设为依赖。
- 如果以后接受 GPL-3.0：Slint 是 iced 的强替代（同样轻，线程更少，专用工作集更低）。
- （本轮 Slint 只测了 1.19.1 lean；默认 features 会更重，未测。）

## 3. 原生 Win32 自绘 UI 层（11.4 MB）— 我做了样机

文件：`experiments/ui-bakeoff/win32-ui-layer/src/main.rs`（约 250 行，无任何 UI 框架，仅 windows-sys 0.61.2 + GDI + DWM）
截图：`docs/ui-bakeoff-win32-ui-layer.png`（和 iced Stage 0 同款四卡界面的原生复刻）

| 实测（3 次中位） | 值 |
|---|---:|
| WorkingSet64 | **11.4 MB** |
| 专用工作集 | **1.5 MB** |
| 线程 | 4 |
| 启动到窗口 | 18.7 ms |
| exe | 0.12 MB |
| 退出残留 | 0（3/3） |
| 中文渲染 | 正常（Microsoft YaHei UI + GDI ClearType） |
| 效果 | 深色标题栏（DWM）、圆角窗口、自绘圆角卡片、分隔线 —— 截图看效果 |

**合不合要求？分两面：**
- **“低开销 + 第一屏能看”：完全合格，而且最低。** 比 iced 再少一半内存（11.4 vs 21.9），线程 4 个、exe 0.12 MB。
- **长期做一个完整工具箱：不合算。** 这一页所有东西都是我手动算坐标、画矩形、写字体调 DrawText 的：
  没有布局引擎、没有滚动条、没有列表虚拟化、没有点击/焦点/Tab 键、没有输入框和中文 IME、没有可访问性、没有动画、没有高 DPI 缩放适配。
  要自己造等于重写一个小 UI 工具包；每个新界面都要手写像素级代码、改样式要重画。
  它适合：托盘/菜单/启动画面/一两个固定的小弹窗（或顶层骨架）；**不适合当整个工具箱的主 UI 框架**。
- 如果只想要「能看的第一屏」：原生能做到截图这个程度。如果要「解耦性强 + 长期多模块高速迭代」→ 我判断还是 iced 更合适。

## 4. 被排除、没测的候选（及理由）

- Tauri 2（WebView2）——不是纯 Rust UI，多进程 + WebView2 常驻内存，按经验大；不进低开销候选。
- Dioxus 0.8-alpha —— alpha；桌面默认 WebView 或新 Blitz 都未到能押注的成熟度。
- Freya 0.6-alpha（Skia）——alpha。
- Makepad 1.0 —— GPU-first，新，生态/文档小；这轮没测。
- Xilem / Floem / Vizia —— pre-alpha 或停更。
- WinUI 3 via windows-rs —— 不是纯 Rust，API 复杂度高（WinRT）——没有纳入。
- `winit + wgpu` 自定义 —— 不是 widget toolkit（要自己写 UI 层，等同 §3 那条路）。

## 5. 复现

```
cd experiments/ui-bakeoff
cargo build --release --workspace
powershell -File ../../tools/measure-stage0.ps1 -Exe target\release\slint-lean.exe -Runs 3 -SettleSeconds 5 -MeasureSeconds 5
powershell -File ../../tools/measure-stage0.ps1 -Exe target\release\win32-ui-layer.exe -Runs 3 -SettleSeconds 5 -MeasureSeconds 5
```
