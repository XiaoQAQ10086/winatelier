# UI Bakeoff — egui vs iced vs 纯原生 Win32（2026-12-17）

问题：**egui、iced、纯原生 Rust UI 三种，哪个更低、更合适？**

同口径：同一台机（Ryzen 7 7800X3D / 16 线程 / 15.7 GB，Win11 26H2 26300）· release 构建 ·
980×600 最小窗口 · 只放一行文字（GPUI 的 58.0 是更早的“空窗口”基线，60.9 是 Stage 0 完整界面，二者都在表里）·
`tools/measure-stage0.ps1`：每项 3 次（GPUI 原测 5 次），先等 5 s 稳定，再测 5 s；表里用中位值。
原始数据在 `docs/ui-bakeoff-*.json`。

## 先看结论

**按“低开销 + 现代 UI + 解耦”三条一起看：推荐 iced 0.14 + tiny-skia 渲染器（精简 features）。**

- **纯 Win32 原生（windows-sys 直调，无 UI 框架）最低**：10.1 MB / 1.1 MB 专用工作集 / 0.12 MB exe / 4 线程。
  但“现代 UI 审美”要自己从零写布局、文本、主题、无障碍、DPI、输入法 —— 成本最高，不适合当主 UI。
- **iced 0.14 + tiny-skia 精简配置，是低开销 UI 框架里的惊喜**：**21.9 MB WorkingSet64、7.8 MB 专用工作集、3.59 MB exe、24 线程、28.8 ms 启动**。
  不到 50 MB 红线的一半。**中文也能正常渲染（系统字体 fallback，见截图）**。Elm 的 Model/Message/update/view 结构也天然适合解耦。
  ⚠ 前提是关掉默认 feature，改用 **tiny-skia 软件渲染** 的 lean 配置；iced 默认 wgpu 配置是 134 MB。
- **egui 0.38.1：比想象中重，没打过 GPUI。** 最轻配置（eframe + glow + 精简 feature）中位 78.8 MB，默认 wgpu 配置 160.5 MB。
  它开发快（即时模式生态好），但在我们的 50 MB 门槛下不达标。
- **GPUI 0.3 参照**：空窗口 58.0 MB / 专用工作集 17.3 MB；Stage 0 完整窗口 60.9 / 18.5。它比 egui 轻，但比 iced tiny-skia 重约 2.7 倍。
- **iced 默认 wgpu 配置 = 134 MB**（和 egui wgpu 差不多）→ 千万不要用默认配置；要用 `default-features=false` + `tiny-skia`。

## 完整数字（3 次中位，单位 MB / ms）

| 方案 | WorkingSet64 | 专用工作集 | 启动到窗口 | 线程 | exe |
|---|---:|---:|---:|---:|---:|
| **纯 Win32 原生（windows-sys）** | **10.1** | **1.1** | 25.0 | 4 | 0.12 MB |
| **iced 0.14 + tiny-skia（lean）** | **21.9** | **7.8** | 28.8 | 24 | 3.59 MB |
| GPUI 0.3 空窗口（对照） | 58.0 | 17.3 | 153.0 | 29 | 8.39 MB |
| GPUI 0.3 Stage 0 完整界面（对照） | 61.0 | 18.5 | 150.9 | 33 | 8.57 MB |
| egui 0.38 + glow（lean，无 system_fonts） | 78.8 | 46.4 | 18.8 | 13 | 12.65 MB |
| egui 0.38 + glow（默认 feature） | 85.6 | 51.0 | 25.4 | 14 | 14.03 MB |
| iced 0.14 默认（wgpu + tiny-skia） | 134.0 | 92.6 | 31.1 | 37 | 9.87 MB |
| egui 0.38 + wgpu（lean） | 154.1 | 100.0 | 26.5 | 29 | 12.65 MB |
| egui 0.38 + wgpu（默认 feature） | 160.5 | 101.9 | 32.2 | 30 | 14.03 MB |

注：egui 第一轮运行有明显冷启动/首次初始化的高值（如 glow lean 首轮 134 → 后两轮 75.2/78.8）；表里中位是稳态，平均值在 JSON 里。
iced tiny-skia 三次 22.6 / 21.9 / 21.9（平均 22.1）。加中文文案后 22.3 MB（不变）。

## 测试现场（可复现）

```
experiments/ui-bakeoff/
  egui-wgpu-baseline/ egui-glow-baseline/ egui-wgpu-lean/ egui-glow-lean/
  iced-baseline/ iced-tiny-lean/  win32-baseline/
```

- egui: `eframe 0.38.1`（glow 那组开 `glow` feature，lean 只留 `default_fonts`）
- iced: `iced 0.14.0`，lean 用 `default-features = false, features = ["tiny-skia","crisp","thread-pool"]`
- 原生: `windows-sys 0.61.2`，`CreateWindowExW` + `RegisterClassExW` + `GetMessageW` 标准消息循环（约 100 行）
- 截图：`docs/ui-bakeoff-iced-tiny-lean.png`（英文基线）与 `docs/ui-bakeoff-iced-tiny-lean-cjk.png`（中文“中文测试”正常显示）

## 适配性判断

| | 内存低 | 现代 UI 上限 | 开发速度/生态 | 评价 |
|---|---:|---:|---:|---|
| 纯 Win32 原生 | ★★★★★ | ★☆（全靠自己画） | ★☆ | 只适合小 popup / 骨架 / 做底层；不做主 UI |
| iced 0.14 + tiny-skia lean | ★★★★★ | ★★★★ | ★★★★ | **推荐主 UI**。要注意 iced 0.14 最新版是一年前，生态小于 egui；表格虚拟化需自做 |
| egui 0.38 | ★★★ | ★★★ | ★★★★★ | 快，但 50 MB 预算内不达标；若预算放宽可当备选 |
| GPUI 0.3 | ★★★ | ★★★★★ | ★★★★ | 已做 Stage 0；但 61 MB > 50，用户现要求更轻 |

## 建议下一步

如果你点头：把主 UI 从 GPUI 0.3 换为 **iced 0.14 + tiny-skia lean**，改 ADR-0002；
用同一 980×600 的 Stage 0 四卡界面再测一遍（应该仍 ~23 MB，而不是 GPUI 的 61 MB）；
同时把「iced 0.14 是否仍有人维护、新版计划、表格/虚拟列表工作量」列为 M1 前的风险。
