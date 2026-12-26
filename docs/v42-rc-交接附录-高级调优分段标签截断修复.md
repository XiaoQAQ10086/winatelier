# v42-rc 交接附录：高级调优分段选项标签截断修复

- **日期**：2026-12-22 13:00（Asia/Shanghai）
- **版本**：`v42-rc`
- **触发**：用户反馈「选中进程后右侧的低于正常高于正常这些选项显示不完全，有一部分没有显示出来」。
- **发布状态**：**未 commit、未 push、未打 zip**；`git HEAD` 仍为 `cd2d570`，全部改动在 working tree。**已部署 `dist`**。
- **构建指纹**：`target\release\winatelier.exe` = **12,137,472 字节**，SHA-256 `5a766abe76fa1e6e174fd0ace3123a3adcad95e454c828362f9ad904d5264ab1`，Built `2026-12-22 13:00`；`IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`，`RTSSHooksCompatibility` RVA `0xA70990` 数据值 0。
- **部署状态**：`dist\WinAtelier-Portable\winatelier.exe` 已覆盖为 v42-rc（12,137,472 字节，SHA-256 同 target，Built `2026-12-22 13:00:30`）；`data\` 已清空为 0 项；`BUILD-INFO.txt` 为 v42-rc（UTF-8 BOM + CRLF）。

---

## 1. 根因：5 档紧凑分段的格子比 4 字标签窄

出现「低于正常 / 高于正常」的不只是顶部 CPU 优先级 3×2 网格（那组格子 98px 足够），更直接的是右侧详情「高级调优」卡片里的两组 5 档紧凑分段：

| 控件 | 选项（中文） | 单格宽度（372px 面板） | 文本可用宽 `avail` |
|---|---|---|---|
| 内存优先级 | 最低 / 低 / 中 / **低于正常** / 正常 | 58.4px | 54.4px |
| GPU 优先级 | 空闲 / **低于正常** / 正常 / **高于正常** / 高 | 58.4px | 54.4px |

- `compact_cell` 原来按 **13.0px** 绘制，`fit_text(label, avail, 13.0)` 对 4 个汉字按 `1.05em` 预算：`4 × 13.65 = 54.6px > 54.4px` → 截断为 `低于…` / `高于…`。
- 微软雅黑 UI 在 13px 下实测 4 个汉字 52px（PIL 量 `msyh.ttc/msyhbd.ttc/msyhl.ttc`），但可用宽只剩 54.4px，`fit_text` 的保守预算先触发截断；面板变窄（`detail` 可到 286px）时每格只剩约 41px，截得更短。
- 顶部 CPU 优先级 6 档为 3×2 网格，格子 98px，4 字标签一直正常。

## 2. 修复

| 文件 | 改动 |
|---|---|
| `crates/wa-ui/src/plist.rs` | 新增 `pub(crate) fn fit_width(value, size) -> f32`，按 `fit_step` 同一权重计算标签宽度，供布局按文字反推格子尺寸 |
| `crates/wa-ui/src/detail.rs` | 新增 `COMPACT_CELL_TEXT_SIZE = 12.5`、`COMPACT_CELL_H = 24.0`、`compact_cols(labels, cells_w)`（按最宽标签决定列/行数：优先一行；放不下时自动改 3+2 / 2+2+1 等均衡多行）、`compact_track_h(rows)`；`layout` 的 I/O、内存、GPU 三组分段改用动态行列并记录 `adv_io_track_h / adv_mem_track_h / adv_gpu_track_h`；`paint` 按传入的 track 高度画轨道；`compact_cell` 统一以 `COMPACT_CELL_TEXT_SIZE` 计算并绘制，标签不再出现 `…` |
| `crates/wa-ui/src/detail.rs`（测试） | 新增 `compact_segmented_labels_never_truncate_at_any_panel_width`：在 254/286/310/340/372 宽度下断言 4+5+5 个紧凑标签 `fit_text` 后等于原文、实测宽 ≤ avail、命中矩形在面板内且互不重叠；并断言默认 340 画布宽下内存优先级仍为单行 |

布局自适应行为：
- 默认 1474 逻辑像素窗口（详情面板 372px、画布 340px）：内存/GPU 5 档仍保持**单行 5 格**（12.5px，4 字 52.5px 预算 ≤ 54.4px）。
- 窗口缩窄（如 1200px 宽窗口，详情面板约 350px）：5 档自动排成 **3+2** 两行；最小面板（286px）时为 **2+2+1** 三行；英文界面更宽的 `Below Normal` / `Above Normal` 同样按实测预算换行，不再截断。
- 轨道高度与卡片总高随行数增长，滚动范围自动更新；数字/文字仍居中，点击命中矩形与绘制位置一致。

## 3. 门禁与构建

- `cargo fmt --all -- --check` PASS
- `cargo clippy --workspace --all-targets --offline -- -D warnings` 0 警告
- `cargo test --workspace --offline` **205 passed / 1 ignored / 0 failed**（v41 为 204，新增 1 项）
- `cargo build --release --offline --bin winatelier` PASS
- `IMPORT_CRT_CHECK=PASS`；`PE_EXPORTS_COUNT=1`（`RTSSHooksCompatibility` RVA `0xA70990` 值 0）
- 版本号：`wa-app/src/logging.rs` `APP_VERSION = "v42-rc"`

## 4. 用户验收

1. 启动 `dist\WinAtelier-Portable\winatelier.exe`（v42-rc），选中任意进程。
2. 右侧「高级调优」卡片：内存优先级 5 档（含「低于正常」）与 GPU 优先级 5 档（含「低于正常 / 高于正常」）应完整显示，不再出现「低于… / 高于…」。
3. 把窗口拉窄到接近 980px：这两组会自动换成 2–3 行显示，所有文字仍完整；点击任一选项仍能生效并在底部提示已读回确认。
4. 顶部 CPU 优先级 3×2 网格与其他控件保持不变。

## 5. 验证边界

- 本轮未启动 GUI、未截图、未注入键鼠；根因来自代码与字体实测（PIL 量雅黑 4 个汉字 52px，13px 下 `fit_text` 预算 54.6px 超出 372px 面板的 54.4px 可用宽），并由新回归测试在 254–372px 全宽度断言固定。
- 若实机仍有某个选项显示不全，请告知是内存优先级还是 GPU 优先级（或提供窗口宽度），我再按该控件定位。
