# WinAtelier v2.0 长期架构与模块接入指南（供 M4 及后续模块接力）

> 本文档记录解耦后的模块布局与扩展规范。**当前已推进至 `v55-rc`（全量 GPUI `gpui-kit 1.1.0` + DirectWrite + D3D11 + Apple macOS 风格视觉/动效体系 + 全 7 页端到端真实生效性修复与进程组批量右键）**，详版见 [HANDOVER.md](HANDOVER.md)。后续硬件与游戏辅助仍按独立新 crate 接入，继续沿用本架构与组件库。

## 1. 产品定位与红线

- **定位**：极客级 Windows 全能优化工坊（单 EXE 绿色便携、零联网遥测、MIT OR Apache-2.0）
- **安全与回滚红线**：
  - WinAtelier 本体配置全部落在 `exe` 同级 `data\` 目录（不写本体注册表、不装 Windows 服务）
  - 系统调优与电源计划允许读取与写入系统注册表，但**所有修改前必须记录原值 / 自动 `.reg` 备份，支持一键还原**，并按风险分级标注（安全 / 进阶 / 高危）
- **Unsafe 边界**：只有 `crates/wa-win` 允许 `unsafe`；`wa-ui` 永远不直接调 `wa-win`，统一经 `wa-app` 转发（由 `crates/wa-ui/tests/arch_guard.rs` 强制守卫）
- **渲染与性能**：**GPUI（`gpui-kit 1.1.0` · DirectWrite + D3D11）**，导出 PE 符号 `RTSSHooksCompatibility = 0` 避免微星小飞机遮挡；所有弹簧/缓出动效收敛后 0% 空闲 CPU，最小化或隐藏到托盘时自动调用 `trim_self_working_set()` 并暂停进程列表刷新

## 2. 解耦后的 UI 模块布局（`crates/wa-ui/src/`）

| 文件 / 目录 | 职责 |
| :--- | :--- |
| `theme.rs` | Apple macOS Sonoma / Sequoia 浅深双色板（`#f2f2f7` / `#141416`）、`hairline_border`、`floating_surface`，并同步 `gpui-component::Theme` |
| `widgets.rs` | **唯一标准组件库**：`card`、`inset_card`、`action_button`、`danger_button`、`small_button`、`toolbar_button`、`switch_control_with_state`、`stat_card`、`pill`、`help_badge`、`tooltip_view`（全部含 pointer-down `.active()` 触觉按压反馈） |
| `icons.rs` | Segoe Fluent 图标、嵌入式液态玻璃品牌标、`RGBA→BGRA` 图标转换、Apple 临界阻尼弹簧（`snappy_spring`）与四次方缓出曲线（`apple_ease_out`）、`nav_rail`、`switch_toggle`、`sliding_tabs`、`sliding_segmented_toned`、`meter`、`scan_radar` |
| `main.rs` | 应用壳、标题栏、侧边栏、状态栏通知胶囊、`Ctrl+K` 零延迟 Spotlight 命令面板、macOS 悬浮右键菜单、撤销历史弹窗与事件路由 |
| `pages/` | 独立页面：`processes.rs`、`detail.rs`、`rules.rs` + `rules_meta.rs`、`tweaks.rs`、`defender.rs`、`power.rs`、`logs.rs`、`settings.rs` |
| `m2/` | M2 工作台：`mod.rs`、`programs.rs`（程序列表/卸载向导）、`cleaners.rs`（Windows/浏览器/注册表清理）、`managers.rs`（9 大系统管理器异步执行）、`tools.rs`（单遍全量哈希+目录签名/文件粉碎） |

## 3. 里程碑进度与后续 M4 接入步骤

- **M1（进程管理与规则中心）**：已完成并落地（实时进程表/分组批量右键/真实图标/P-E-HT 核心拓扑/I/O-内存-GPU 优先级/效能模式/常驻规则引擎自动执行）
- **M2（卸载与系统清理工作台）**：已完成并落地（程序卸载/向导/残留清理/浏览器与注册表清理/9 大管理器/文件体检与粉碎）
- **M3（系统调优、Defender 与电源计划）**：已完成并落地（纯注册表秒开 + 并行子进程回填 + PowerSettingsExplorer 1:1 电源计划 + 独立安全边界 Defender 模块）
- **M4（硬件与游戏辅助）——待启动**：
  1. 新建独立 crate `crates/wa-feature-gaming`（只读硬件传感器与游戏模式逻辑，Win32 封装进 `wa-win`）
  2. 联动 `wa-engine`：进入游戏模式自动切高性能电源、提高计时器精度、为目标游戏进程锁大核/关超线程/整理工作集/防睡眠
  3. 在 `crates/wa-ui/src/pages/gaming.rs` 实现页面，复用标准 Apple 组件库接入侧边栏与 `Ctrl+K` 命令面板
  4. 保持最小化/后台不刷新图表，空闲 CPU 保持 `< 0.1%`
