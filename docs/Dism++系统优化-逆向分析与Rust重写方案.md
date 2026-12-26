# Dism++ 系统优化板块 · 逆向分析与 Rust 重写接入方案

> 范围：只覆盖 **Dism++「系统优化」板块**（`Data.xml` 的 `SystemOptimization` 节点 + 对应页面与规则引擎），不涉及清理规则、驱动/更新/映像/AppX 等其他板块。
> 本文只做逆向分析与接入设计，**本轮不修改 WinAtelier 产品代码、不接入**。
> 证据样本：`C:\Users\Administrator\Desktop\学习资料\Dism\Dism++x64.exe`（复制到 `.work\re_dism\sample.exe`）与其同目录 `Config\`；逐项数据见 [Dism++系统优化-163项全量清单.md](Dism++系统优化-163项全量清单.md) 与 [`docs/data/`](data/)。

---

## 0. 结论摘要

1. **系统优化板块的实质是“数据 + 通用执行器”，不是一堆硬编码开关**：
   - `Config\Data.zip → Data.xml → <SystemOptimization>` 声明了 **21 个分组、163 个项目**（149 个开关 `CheckBox` + 14 个下拉 `Combo`）；
   - `Config\default.ui.zip → OptimizationView.xml` 声明页面布局：树形列表 4 列（**项目 / 当前用户 / 新用户 / 系统**）+ 底部 4 个按钮（查找 / 提交规则 / 导入配置 / 刷新）；
   - `Dism++x64.exe`（C++ / MFC，x64，MSVC 2021-08 构建）里是一套**通用规则引擎**：对每个项目的 `Applicable / State / True / False / Dropdown / Activate` 表达式求值并执行 6 种动作（`RegWrite`、`RegDelete`、`RegMove`、`ExplorerNotify`、`SetServiceStart`、`FileCreateByZIP`），不针对某一项写代码。
2. **三作用域**：`Current` = `HKEY_CURRENT_USER`，`Default` = `HKEY_USERS\DEFAULT`（新用户），`System` = `HKEY_LOCAL_MACHINE`。163 项中 59 项同时有 Current+Default，95 项仅 System，8 项三列都有，1 项仅 Current。
3. **语义全部从样本确认**（见 §4/§5）：条件有 9 种标签（`RegExist`、`OSVersion`、`FileExist`、`ImageFlags`、`Arch`、`QueryServiceStart`、`FileVersion`、`Not/And/Or`），动作有 6 种实际使用标签（引擎还支持 `ImportReg` 等 9 种但系统优化数据未用）。关键细节：`Data` 数值按**十六进制**解析；`Compare` 支持 `== != >= <= > < & N==`（`N` = 前缀比较，前导 `I` = 忽略大小写）；`RegDelete` **不校验**它上面的 `Type/Data`；`SetServiceStart` **直接写注册表** `Start/DelayedAutoStart`，不经过 SCM；`SetServiceStart Type=5` 表示“自动（延迟启动）”。
4. **与 WinAtelier 的同质避让**（详见 §8）：
   - **REUSE 19 项**：键值已存在于 `wa-feature-tweak`（44 项调优），直接复用，不重复实现；
   - **AVOID 35 项**：M2 上下文菜单管理器（24 项右键菜单）、M2 系统服务管理（8 项服务优化）、Defender 模块（关闭 Defender 策略）、M4 电源计划/快速启动（关闭休眠）、以及 1 项概念重合（Win7 右键菜单）；
   - **OLD 33 项**：IE 8/9/10/11、Flash、EdgeHTML、Win7/8.1 专有、GWX 等，2026 年 Win10/11 目标环境已不适用（规则数据仍可保留求值，不移植为界面项）；
   - **NEW 66 项 + NEWH 10 项**：真正可增补的差集；其中 10 项涉及安全/更新/日志/维护策略，必须按高风险门禁单独确认。
5. **原版缺陷/风险**：无事务、无回滚、无导出；`导入配置` 只是把 `*.reg` 原样导入且无校验；`RegDelete` 忽略 `Type/Data`；`RegMove` 对整键改名可能破坏 Shell 扩展；`RegWrite` 的 `Operator`（`|`/`&`/`^`/`+`）在目标值不存在时依赖 `Default`，否则报错；不检查管理员权限。
6. **建议的 Rust 落地形态**（待用户确认后再开工）：新 crate `wa-feature-sysopt`（零 `unsafe`，位于 `wa-app` 之后）+ `wa-win` 补充少量安全封装 + 复用 `wa-feature-tweak` 的注册表快照/回滚事务模型；自有规则格式（重新整理的 JSON/TOML），**不打包** Dism++ 的 `Data.xml`、`OptimizationView.xml`、图标或语言包（Dism++ 用户协议第 4 条禁止反汇编/二次包装，见 §10.3）。页面上只承载 66 个新候选（+10 个高风险候选项），与既有 44 项调优共享同一事务/备份基础设施，避免出现两套状态不同步的“优化”入口。

---

## 1. 样本、版本与证据

### 1.1 主样本 `Dism++x64.exe`

| 项目 | 值 |
|---|---|
| 文件名 / 大小 / SHA-256 | `Dism++x64.exe` / **1,071,616 字节** / `16bbdb339173d25b4332b377da96e80809aabfe6739cf35d5e70484f08cfdc42` |
| 格式 | PE32+（x86-64），MSVC 编译，无壳、无混淆；链接器时间戳 `1630133944`（2021-08-28） |
| 节区 | `.text`（VA `0x1000`，`0xC1B44`）、`.rdata`（`0xC3000`）、`.data`（`0xF4000`）、`.pdata`（`0xF7000`）、`.rsrc`（`0xFE000`） |
| 子系统 / DLL 特性 | Windows GUI；`0x8120` |
| 导入 | 29 个 DLL（含延迟导入：`CBSHost.dll`、`WIMGAPI.DLL`、`Cabinet.dll`、`SETUPAPI.dll`、`FLTLIB.DLL`、`VSSAPI.DLL`、`msi.dll`、`WININET.dll`、`WTSAPI32.dll`、`CRYPT32.dll` 等） |
| 导出 | **62 个 `Dism*` / `Bcd*` 接口**（`DismComponentCleanup`、`DismApplyImage`、`DismSetServiceStart` …；这些是给外部/脚本调用 Dism++ 的导出函数，与“系统优化”界面无直接关系） |
| 版本 | `Dism++.log`：`程序版本: 10.1.1002.1，CBS抽象层: 10.1.1002.1` |
| 同目录 | `Config\`（4.6 MB）：`Data.zip`、`default.ui.zip`、`Languages\`、`Plugins\`、`amd64\`/`x86\`/`arm64\`（`CBSHost.dll`、`NCleaner.dll`、`wimgapi.dll`、`wofadk.sys`、`bcdboot.exe`）、`Config.ini`、`Dism++.log` |

### 1.2 规则与界面数据（本次分析的核心输入）

| 文件 | 大小 | 条目 | 作用 |
|---|---|---|---|
| `Config\Data.zip` | 47,311 B | `Data.xml`（451,980 B / 8,206 行 / 276,000+ 字符） | 清理规则 `CleanCollection4`（73 项，**不在本次范围**）与 **`SystemOptimization`（21 组 / 163 项，本次全量分析）**；另有 `ESDDecryptKey`、`WSUS` 警告清单、`DefaultFilterList`、`TimeZoneMap` 等 |
| `Config\default.ui.zip` | 32,458 B | 36 条目 | 16 个页面/皮肤 XML（`OptimizationView.xml` 3,289 B 为系统优化页面）与 18 个图标 PNG（`SwitchON.png`、`SwitchOFF.png`、`SwitchDisabled.png`、`Folder_Open.png`、`list_icon_a/b.png` 等） |
| `Config\Languages\zh-Hans.zip` / `en.zip` 等 21 套 | — | `zh-Hans.xml` 17,907 B / `en.xml` 138,628 B | 译文。`zh-Hans.xml` 只有少量消息表与协议；**优化项名称/说明的英文来自 `en.xml`** 的 `<String Target="中文" Link="English"/>`（宽松解析得到 1,001 条映射，覆盖 268/284 条文本引用，16 条缺译按原文回退） |
| `Config\Config.ini` | 122 B | — | `[Dism++] UserAgreement=…`（用户协议哈希） |

> 运行时证据：`Config\Dism++.log` 记录 2026-12-21 13:15:49 一次启动（PID 14120），版本 10.1.1002.1，Host 版本 10.0.26100.10248。本轮分析**未启动**该程序（不产生运行痕迹；仅读取文件）。

### 1.3 证据文件（`.work/re_dism/`，保留在 ProcessLasso 工作区）

| 文件 | 内容 |
|---|---|
| `sample.exe`、`Config/`、`extract/Data/Data.xml`、`extract/ui/OptimizationView.xml`、`extract/en/en.xml`、`extract/zh-Hans/zh-Hans.xml` | 复制/解包的样本与数据 |
| `sysopt.json` | `SystemOptimization` 的结构化全量导出（21 组、163 项、全部条件/动作/警告/下拉） |
| `sysopt_summary.txt`（1,122 行） | 人读版摘要（每项：适用条件、三作用域 State/True/False/Dropdown 动作） |
| `en_map.json` | en.xml 的 `Target→Link` 译文映射（1,001 条） |
| `strings_wide.txt`（2,411 条）、`strings_ascii.txt`、`strings_utf16.txt` | exe 的宽/窄字符串（含中文，`#` 标签表在 VA `0x1400D7E00`–`0x1400D9B00` 一带） |
| `xrefs.txt` | 标签字符串的 RIP 相对引用（找到 53/53 个标签的代码引用） |
| `func_*.asm` | 关键函数的 capstone 反汇编（见 §4/§5 证据列） |
| `imports.txt`、`rtti.txt`、`funcs.json`、`pe_info.py`、`dump_func.py`、`disref2.py`、`scan_cjk.py` | PE 解析、反汇编与注解工具（capstone 5.0.7 / pefile 装在 `pylibs/`，仅分析用，**不进产品依赖**） |
| `winatelier_tweaks.json`、`compare_overlap.py` | WinAtelier 44 项 tweak 的注册表操作清单（由临时 example 导出，已删）与键值重叠检测 |
| `gen_deliverables.py`、`dispositions.py` | 生成 `docs/Dism++系统优化-163项全量清单.md`、`docs/data/*` 与处置表 |

（反汇编地址均为 VA，ImageBase = `0x140000000`。）

---

## 2. 系统优化板块的运行时结构（界面 / 数据 / 引擎）

### 2.1 界面（`OptimizationView.xml`，Observed）

```
Root
├─ DefaultControl name="系统优化树根"   → 树根节点（无复选框，文件夹图标 list_icon_a/b.png）
├─ DefaultControl name="系统优化项目"   → 项目行（高 28、复选框 20×20、选中底色 #FFCCE8FB）
├─ DefaultControl name="系统优化Combo"  → 下拉（120 宽、高 28）
├─ DefaultControl name="系统优化Option" → 开关（SwitchON/SwitchOFF/SwitchDisabled 三态图，28,1,92,24）
└─ DefaultControl name="系统优化Empty"  → 空白占位（某作用域不存在时的单元格）
VerticalLayout
├─ TreeView name="系统优化树"（可折叠、竖向滚动条）
│   └─ ListHeader（底色 #FF9BC716）4 列：
│       项目 | Current "当前用户"（140）| Default "新用户"（140）| System "系统"（140）
│       表头 tooltip：
│         Current → "仅针对当前用户，即 HKEY_CURRENT_USER。"
│         Default → "针对未来新建的用户，即 HKEY_USERS\DEFAULT。"
│         System  → "针对系统，即 HKEY_LOCAL_MACHINE。"
└─ HorizontalLayout（高 40，底部按钮区）：查找 | (弹簧) | 提交规则 | 导入配置 | 刷新
```

- 树根文字为“系统优化”；项目行在每列出 `CheckBox` 开关或 `Combo` 下拉；某作用域未定义时该列显示 `系统优化Empty`。
- 列 ↔ 数据节点：**Current ↔ `HKCU`**、**Default ↔ `HKU\.DEFAULT`**、**System ↔ `HKLM`**（与 XML 中键路径前缀一致）。
- 行/列状态：`System 优化Option` 的 `disabledimage` 用于 `Applicable` 不满足（不可用）的行；开关高亮 = 该列的 `State` 命中。

### 2.2 按钮与行为

| 按钮（UI XML） | 行为 | 证据 |
|---|---|---|
| **查找** | 显示/使用搜索框在当前树中定位项目（按名称；数据/语言包里 `查找` 文本经 `#` 标记取自语言表）。UI 层行为，未逐指令深挖 | `OptimizationView.xml`、宽字符串 `提交规则`/`系统优化` 附近 |
| **提交规则** | 打开 `https://github.com/Chuyu-Team/Dism-Multi-language/issues`（带作者/规则提交） | exe 内 UTF-16 URL（VA `0x1400CE6B0` 区）与 `提交规则`（VA `0x1400E6558`）同区 |
| **导入配置** | 文件对话框过滤 `注册表文件 (*.reg)` → 调用注册表导入（`ImportReg`/RegEdit 引擎）把 `.reg` 原样导入；成功/失败提示：“操作成功，但是导入注册表文件过程遇到一些非致命性错误，具体错误信息请参考 Dism++.log。” / “导入注册表文件过程中遇到问题，具体错误信息请参考 Dism++.log。” | 宽字符串 VA `0x1400E6568`–`0x1400E6600`；`Data.xml` 的 `ImportReg` 动作标签（VA `0x1400D8908`） |
| **刷新** | 重新读取三列当前状态（重新求值 `State`/`Dropdown.Applicable` 并重绘开关/下拉） | UI XML 按钮名 `刷新`；代码中 `Current/Default/System` 加载函数（`0x1400B0EA0` 区）与状态求值链路 |

> 没有“应用/撤销/回滚/导出配置”按钮：Dism++ 系统优化是**即时生效**——点开关/改下拉即执行对应 `Activate`（`True`/`False`/`Dropdown` 动作），然后刷新该列。原版没有备份/回滚 UI；需要还原只能靠用户对照规则手工改回或导入事先导出的 `.reg`。← 这一点是重写时必须补齐的短板。

### 2.3 数据加载与语言（Observed + 少量 Inferred）

- 宽字符串 `Data/SystemOptimization`（VA `0x1400E6450`）、`Current`/`Default`/`System`、`Dropdown`、`Group`、`Item`、`Type`（`CheckBox`/`Combo`）、`Name`、`State`、`Applicable`、`True`/`False`、`Activate`、`Warning`：均在 `0x1400B0EA0`（UI 树模型构建）与 `0x140067BEC`/`0x1400654F0`（求值/动作工厂）出现。
- UI 构建函数 `0x1400B0EA0` 依次读取 `Data/SystemOptimization`、`Group`、`Item` 的 `Name/Type`，为 `Combo` 建 `系统优化Combo`、`CheckBox` 建 `系统优化Option`，未定义作用域建 `系统优化Empty`；每个作用域按 `Current/Default/System` 建子树。
- 文本标记：`#` 前缀（`0x23`）：在 `0x14006AB7C` 处判断首字符 `#` 且第二字符不是 `#` → 去 `#` 后作为语言键翻译（`0x1400A27D0` 翻译函数）；`##` 表示字面 `#`（不去前缀）。
- 语言包：`Config\Languages\<lang>.zip`（21 套：bg, cs, da, de, en, es, fa, fr, he, hu, it, ja, ko, nl, pl-PL, pt-BR, pt, ru, sl, sv, tr, vi, zh-CN(缺，原文即简体), zh-Hant）。`Data.xml` 里文本为中文原文，`zh-Hans` 无需翻译；`en.xml` 用 `<String Target="中文" Link="English"/>` 应用翻译（Observed：268 命中 / 16 缺译回退原文）。

---

## 3. 数据模型（`SystemOptimization`）

### 3.1 XML 结构（Observed，来自 `Data.xml`）

```xml
<Data>
  <SystemOptimization>
    <Group Name="#任务栏相关设置">
      <Applicable>…</Applicable>                 <!-- 可选：分组级过滤（5 个组有） -->
      <Item Type="CheckBox" Name="#隐藏“任务视图”按钮">   <!-- 或 Type="Combo" -->
        <Applicable>…</Applicable>               <!-- 可选：项目级过滤（103 项） -->
        <Current>   <!-- 作用域：Current / Default / System，三选若干 -->
          <State>
            <Applicable>…</Applicable>           <!-- 勾选判据：真 ⇔ 开关为“开” -->
          </State>
          <True>  <Activate>…</Activate> [<Warning>#…</Warning>] </True>
          <False> <Activate>…</Activate> [<Warning>#…</Warning>] </False>
          <!-- Combo 用 <Dropdown Name="#选项"> <Applicable>…</Applicable> <Activate>…</Activate> <Warning>…</Warning> </Dropdown> 重复 -->
        </Current>
        <Default>…</Default>
        <System>…</System>
      </Item>
      …
    </Group>
    …
  </SystemOptimization>
  …
</Data>
```

### 3.2 语义规则

| 元素/属性 | 语义 |
|---|---|
| `Group/@Name`、`Item/@Name` | 显示文本；`#` 前缀走语言表（见 §2.3） |
| `Item/@Type` | 仅 `CheckBox`（139… 实为 149 项）与 `Combo`（14 项）两种；决定 UI 控件（开关 vs 下拉） |
| `Group/Applicable`、`Item/Applicable` | 过滤条件：不满足则整组/整项不显示（或置灰 `SwitchDisabled`） |
| 作用域 `Current`/`Default`/`System` | 每列一个独立“状态机”；同一项在不同作用域可以有不同的动作集合（通常只是 `HKEY_CURRENT_USER` 换成 `HKEY_USERS\DEFAULT`） |
| `CheckBox` 的 `State/Applicable` | **勾选判据**：求值为真 → 该列开关显示“开”，点击（取消）时执行 `False/Activate`；为假 → 显示“关”，点击（勾选）时执行 `True/Activate`。**`State` 缺失时默认 false？** 数据中所有 `CheckBox` 作用域都有 `State`（209 个 `State` = 103 个 System+68 个 Current+67 个 Default 中的 CheckBox 部分 186 + Combo 不计数；实际 `State` 出现 209 次 = 全部 93+58+58=209 个 CheckBox 作用域，无一缺失） |
| `Combo` 的 `Dropdown` | 每个作用域 2–4 个 `Dropdown`；`Dropdown/Applicable` 求值为真的那一个即“当前选中项”；用户选中其它项时执行该 `Dropdown/Activate`。数据里每个作用域都有恰好一个可命中的 `Dropdown`（常用 `Not(OR(…))` 或 `OR(NOT(Reg(…)), Reg(…==默认))` 兜底） |
| `Warning`（位于 `True`/`False`/`Dropdown` 下） | 应用该动作前的确认提示文本（可带 `#`）。`0x14006AAE4` 读取警告文本、`0x1400A27D0` 翻译、`0x1400AEC84`/`0x14006ABA4` 弹出确认（Observed）。全数据 17 处（15 条不同文本） |
| `Activate` | 动作列表，**按顺序执行**；任一失败可能中止（由 `SkipError` 决定是否跳过对应错误码） |

### 3.3 属性/取值全集（由数据统计，Observed）

| 标签 | 出现次数 | 属性全集（取值） |
|---|---|---|
| `Item` | 163 | `Type`（CheckBox 149，Combo 14）、`Name` |
| `Group` | 21 | `Name`；5 个组带 `Applicable`（Windows 7 体验、Microsoft Edge、微软拼音、微软注音、WinRAR） |
| `Applicable` | 400 | 仅容器；子条件 |
| `State` | 209 | 仅容器（全部为 CheckBox 作用域） |
| `True` / `False` | 209 / 209 | 容器：`Activate`（必带）、`Warning`（22 处 True + 2 处 False 共 24 处） |
| `Dropdown` | 83 | `Name`；容器：`Applicable`、`Activate`、`Warning`（4 处） |
| `Activate` | 501 | 容器：动作子元素 |
| `RegWrite` | 477 | `Key`、`Value`、`Type`、`Data`、`Operator`（28 处：`\|` 14 / `&` 14）、`Fun`（2 处：`True` + `Data="?ColorDialog()"`）、`Wow64`（46 处 `True`） |
| `RegMove` | 184 | `Key`、`NewKey`、`Value`/`NewValue`（值改名时）、`SkipError`（162 处 `2`）、`Wow64`（4 处 `True`） |
| `RegDelete` | 128 | `Key`、`Value`、`SkipError`（33 处 `2`）、`Type`/`Data`（8 处，**引擎实际不读**，见 §5.2）、`Wow64`（6 处 `True`） |
| `ExplorerNotify` | 79 | `Type`（Custom 41 / AssocChanged 33 / Cmd 5）；`msg`（`1A` 25 处、`111` 16 处）；`wParam`（`#A220` 25 处）；`lParam`（`TraySettings` 16 处）；`Explorer`（`True` 25 处）；`Cmd`（5 处：`powercfg -hibernate on/off`、`NETSH WFP SET OPTIONS NETEVENTS=ON/OFF`） |
| `SetServiceStart` | 16 | `Name`、`Type`（2/3/4/5） |
| `FileCreateByZIP` | 3 | `ZIPFile`（唯一值 `Config\default.ui.zip/Data/Blank.ico`）、`Path`（`%systemroot%\Blank.ico`） |
| `RegExist` | 681 | `Key`、`Value`、`Type`（REG_DWORD 270、REG_SZ 59、REG_BINARY 2、1 处无）、`Data`、`Compare`（`&` 14、`N==` 6）、`Wow64`（32 处 True、1 处 `All`） |
| `OSVersion` | 56 | `Compare`（`>=` 41、`<=` 5、`<` 4、`>` 1、缺省 5），文本 `major.minor[.build[.rev]]` |
| `QueryServiceStart` | 17 | `Name`；`Type` 可选（`4` 8 处、`3` 1 处） |
| `FileExist` | 4 | `FilePath`（`%SystemRoot%\System32\provsvc.dll`、`%SystemDrive%\Windows.old`、`%SystemDrive%\Windows\System32\GWX` 等） |
| `ImageFlags` | 4 | 文本 `40`、`10`、`1`（十六进制解析） |
| `Arch` | 1 | 文本 `9` |
| `Or` / `Not` / `And` | 72 / 71 / 11 | 容器；`Not` 为单个（或隐式 AND 的）子条件取反；`Or`/`And` 任意子节点 |

**作用域组合**（按项目）：

| 组合 | 项数 | 说明 |
|---|---|---|
| `Current + Default` | 59 | 用户级设置（HKCU + 新用户默认配置） |
| `System`（仅） | 95 | 机器级设置（HKLM / HKCR / 服务 / 文件） |
| `Current + Default + System` | 8 | 三处都要写（如“关闭打开程序安全警告”#21、#158 等） |
| `Current`（仅） | 1 | #121 微软注音（`Current` 下拉） |
| **合计** | **163** | CheckBox 149 / Combo 14 |

**警告文本（15 条不同文本，Observed，位于对应项的 True/False/Dropdown 下）**：安全风险（UAC 从不通知、关闭 Defender、关闭防火墙、降级 Flash 安全）、功能副作用（禁用 Search 变慢、禁用 IPv6、禁用自动维护影响预读、关闭快速启动变慢、关闭休眠影响混合休眠/断电风险、VHD 性能、关闭 OneDrive 影响 Store 应用、隐藏人脉/操作中心的平板手势、桌面壁纸质量/资源占用、导航窗格快速访问导致拖拽不可用、ESD/清理相关等）。

---

## 4. 条件表达式（`Applicable`）—— 逐标签语义与证据

求值器入口 `0x140067BEC`（返回 `1` 真 / `0` 假 / `-1` 错误），按节点标签分派：

| 标签 | 属性 | 语义（Observed） | 反汇编证据 |
|---|---|---|---|
| `RegExist` | `Key`（必填）、`Value`（可选）、`Type`（可选）、`Data`（可选）、`Compare`（可选）、`Wow64`（可选） | 打开 `Key`；**无 `Value` 属性** → 键存在即真。有 `Value` → 读值：`Type` 指定时先核对实际值类型（类型不符 → 假）；无 `Type` 不看类型。**无 `Data`** → 值存在即真。有 `Data` → 按类型比较（见下）。`Wow64`：缺省读 64 位视图；`True` 读 32 位视图（`KEY_WOW64_32KEY=0x200`）；`All` 先 64 位、不满足再读 32 位，任一为真。支持类型 `REG_SZ`(1)、`REG_EXPAND_SZ`(2)、`REG_BINARY`(3)、`REG_DWORD`(4)、`REG_QWORD`(11)；`REG_MULTI_SZ`(7) 不支持（报“正在执行RegExist错误 不支持此属性比较”并返回 -1）。 | `0x140066DC4`（读值/分派）、`0x1400670B8`（打开键/Wow64/All）、`0x140060E14`（类型名→枚举 1/2/3/4/7/11）、`0x140066884`（数值比较）、`0x140066C58`+`0x140066B48`（字符串比较/前缀）、`0x14006698C`（二进制比较） |
| `FileExist` | `FilePath`、`Wow64`（可选） | `FilePath` 展开环境变量（并支持 `?Func()` 动态值，`0x14006253C`）；`Wow64=True` 走 32 位系统目录（SysWOW64），`All=任一`；结果=文件/目录存在 | `0x1400675AC` |
| `OSVersion` | 文本 `major.minor[.build[.rev]]`、`Compare`（可选，默认 `==`） | 系统版本 4 段（`swscanf("%hd.%hd.%hd.%hd")`，缺段=0）与文本按 `Compare` 数值比较（`>= <= > < == !=`；比较函数同 `0x140066884`，64 位无符号拼接） | `0x1400672BC` |
| `Arch` | 文本（十进制） | `wcstol(text, 0, 10)` 与上下文 arch 枚举比较。数据仅 `Arch=9`（= `PROCESSOR_ARCHITECTURE_AMD64`/x64；对照 exe 中 `x86/ARM/IA64/x64/ARM64` 字符串表，Inferred 但高度一致） | `0x140067D5E` |
| `ImageFlags` | 文本（十六进制） | `(image_flags & value) == value`（位包含）。数据值：`1`（在线系统映像；`Data.xml` 其它板块用 `ImageFlags=1` 表示在线）、`10`(0x10)、`40`(0x40)。0x10/0x40 的具体位定义未在文档化字符串中出现（Inferred：映像类型/环境标志，用于排除某些环境，如“关闭快速启动”在 `NOT(OR(ImageFlags=40, ImageFlags=10))` 时显示） | `0x140067C45` |
| `QueryServiceStart` | `Name`、`Type`（可选） | 读 `HKLM\SYSTEM\CurrentControlSet\Services\<Name>` 的 `Start` 与 `DelayedAutoStart`；`Type` 给出时做相等比较（`Start=2 且 DelayedAutoStart=1` 归为 `5`=自动延迟；`4`=禁用、`3`=手动、`2`=自动）；无 `Type` 时只判断服务是否存在（数据中用于服务优化 8 项的 `Applicable`） | `0x1400673A8` |
| `FileVersion` | `FilePath`、`Compare`（可选）、`Wow64`（可选） | 读取文件版本 4 段后按 `Compare` 比较（系统优化数据未使用） | `0x1400677BC` |
| `Not` | 子条件 1 个（若多个按 AND 处理） | 逻辑非；子为 -1 时整体保持 -1 | `0x140067CDF` |
| `Or` | 子条件 N 个 | 任一真即真（短路，遇真即返回） | `0x140067CF9` |
| `And` | 子条件 N 个 | 全部为真（短路，遇假即假） | `0x140067D3A` |
| `True` / `False` | — | 常量真 / 常量假 | `0x140067DB0` / `0x140067D98` |
| `CScript` / `Ratio` / `IsBeta` | — | 引擎支持（脚本条件、`Base` 评分累加比较、Beta 标志），**系统优化数据未用** | `0x140067E13`–`0x140067F60` |

**`Compare` 完整语义（数值与字符串）**：

- 数值（DWORD/QWORD/OSVersion/FileVersion，`0x140066884`）：`==`（默认）、`!=`、`>=`、`<=`、`>`、`<`、`&`（`(value & Data) == Data`，位包含）。无 `Compare` 时等价 `==`。
- 字符串（`REG_SZ`/`REG_EXPAND_SZ`，`0x140066C58`）：默认 `==`；`!=`、`>=`、`<=`、`>`、`<`；前导 `I`（如 `I==`）表示忽略大小写；前导 `N`（`N==` 等，`0x140066B48`）表示**前缀比较**（`wcsncmp(value, Data, wcslen(Data))` 与 0 比较），`N` 后还可带 `I`（`IN==`）→ 忽略大小写前缀；`&` 对宽字符串逐字符位掩码。数据中 6 处 `N==` 用于 IE `svcVersion` 的 `8.`/`9.`/`10.` 前缀判断。
- 二进制（`REG_BINARY`，`0x14006698C`）：先比长度，再 `memcmp`；支持 `==`/`>=`/`<=`/`>`/`<`；`&` 逐字节 `(a[i] & b[i]) == b[i]`；`N` 前缀比较。
- **`Data` 解析**：`REG_DWORD`/`REG_QWORD` 用 `wcstoul/wcstoui64` 以 **16 进制**解析（`0x10`，“100000”=0x100000，“FFEFFFFF”=0xFFEFFFFF），不校验尾部非法字符（非法→0）；字符串原样；二进制 `Data` 是按十六进制字符对解码的字节串（如 `"00000000"` → 4 字节 0；数据里仅 #43 一项）。
- **`RegExist` 无 `Value` + 有 `Type`/`Data` 的组合不存在**（数据中无此写法）；重写时保持“无 Value 只看键”。

---
## 5. 动作（`Activate`）—— 逐标签语义与证据

动作工厂 `0x1400654F0` 按子标签创建动作对象，然后由执行器逐个执行；`SkipError` 属性（`0x14006647A`）可让指定错误码被忽略（数据只用 `SkipError="2"` = `ERROR_FILE_NOT_FOUND`，用于“源不存在时跳过”的改名/删除类动作）。系统优化数据实际用到 **6 种**，引擎共支持 14+ 种（其余列在 5.7 供参考）。

### 5.1 `RegWrite`（`0x140060F58`）

| 属性 | 语义 |
|---|---|
| `Key` | 必填，完整根路径（`HKEY_CURRENT_USER\…` / `HKEY_LOCAL_MACHINE\…` / `HKEY_CLASSES_ROOT\…` / `HKEY_USERS\…`）；自动建缺失的中间键 |
| `Value` | 值名；**缺省 = 默认值 `""`**（数据中 #59 用 `Value=""` 写空字符串） |
| `Type` | `REG_SZ`、`REG_EXPAND_SZ`、`REG_BINARY`、`REG_DWORD`、`REG_MULTI_SZ`、`REG_QWORD`（映射 1/2/3/4/7/11）；其他 → `0x80004002`（不支持） |
| `Data` | `REG_DWORD`/`REG_QWORD`：**16 进制** `wcstoul/wcstoui64`；`REG_SZ`/`REG_EXPAND_SZ`：原样宽字符串；`REG_BINARY`：十六进制字符对（如 `00000000` → 4 字节 0）；`REG_MULTI_SZ`：以 `\` 或 `,` 分隔（数据未用，不深究） |
| `Operator` | 缺省 `=`（直接写）。`\|`：读旧值后按位或；`&`：按位与；`^`：异或；`+`：加（`0x140061531`–`0x1400616E3`，按 DWORD/QWORD/字符串分支各自实现）。读旧值失败时用 `Default` 属性的值作为旧值；再失败 → 报错“`%s 不存在，并且没有默认值，无法进行操作。`”。数据 28 处（`\|` 14 / `&` 14），用于 `ShellFolder\Attributes` 位标志的置位/清位 |
| `Default` | 仅与 `Operator` 搭配：旧值不存在时的初始值（16 进制，QWORD 时 `wcstoui64`） |
| `Fun` | 仅 `Fun="True"`（数据中 2 处，`Data="?ColorDialog()"`）：`Data` 为 `?Func( args )` 动态表达式，由 `0x14006253C` 求值；支持函数：`ColorDialog(...)`（弹系统颜色对话框，返回 COLORREF 颜色值）、`GetFileVersion(path)`（返回 `a.b.c.d` 字符串）、`GetRegSz(KeyPath[, Value])`、`GetIniData(file, section, key)`、`GetLocaleName()`、`GetTime(...)`，以及常量 `True`（其余为参数解析/环境变量展开逻辑） |
| `Wow64` | `True` → 以 `KEY_WOW64_32KEY (0x200)` 打开（写 32 位视图，即 `WOW6432Node`）；数据 46 处 |

补充：`Data` 为空串（`Data=""`）表示写入空字符串（#59 的 `REG_SZ = ""`）。`REG_EXPAND_SZ` 数据（3 处：`Shell Icons\29/77/179` = `%systemroot%\Blank.ico`）原样写入不展开。

### 5.2 `RegDelete`（`0x140061B08`）

- 属性：`Key`、`Value`（可选）、`Wow64`（可选）。
- **有 `Value`** → 打开键（`KEY_READ|KEY_SET_VALUE`），`RegDeleteValue` 删该值；**无 `Value`** → 递归删除整个键树（数据中 #44/#45/#46 的 `NameSpace\{GUID}`、#57/#62 的整键 `CTF\LangBar`、`MTCUVC` 等）。
- **`Type`/`Data` 不读取、不校验**：数据中 8 处（#30 Default.False 的 `SilentInstalledAppsEnabled [REG_DWORD == 1]`、#109/#111/#112 Default.False 的 IE 值、#146/#149/#161 附近的 `REG_DWORD` 等）写了 `Type`/`Data`，反汇编中只有 `Key`/`Value`/`Wow64`/`True` 的字符串引用，删除时不检查原值是否匹配（这一点与原版注释式写法一致，但与 `RegExist` 的严格条件不同）。重写时应**显式记录并决定**：保持原行为（删值）或加“仅当类型与数据匹配时才删”的校验并在报告里说明（建议：保持原行为但解析 `Type/Data` 时记录 warning）。
- `SkipError="2"`（33 处）用于值/键不存在时不报错。

### 5.3 `RegMove`（`0x140061CCC`）

- 属性：`Key`、`Value`（可选）、`NewKey`、`NewValue`（可选）、`SkipError`、`Wow64`。
- **值改名**（`Value` 存在，`NewValue` 存在）：打开 `Key`，读取 `Value` 的原类型与原数据 → 写入 `NewValue`（同类型同数据）→ 删除 `Value`。
- **键改名/移动**（无 `Value`）：把 `Key` 整个子树移到 `NewKey`（实现为“打开源键→目标位置创建/复制→删除源键”，`0x140061E31`/`0x140078454`/`0x14007841C` 附近调用；不是 `RegRenameKey` 的原子操作）。
- 典型用途（数据）：
  - `...\ContextMenuHandlers\X` → `...\-ContextMenuHandlers\X`（右键菜单 24 项）；`...\ShellEx\…` → `...\-ShellEx\…`（#53/#54 视频/音乐预览）；
  - `...\shell\cmd` 的 `HideBasedOnVelocityId` ↔ `ShowBasedOnVelocityId`（#42）；
  - `SystemFileAssociations\.bmp\Shell\T3D Print` → `HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.bmp\Shell\T3D Print`（#97/#98 用 `DismRegBackup` 作备份前缀）。
- `SkipError=2`（162 处）覆盖“源不存在”的情况；数据里 184 处 `RegMove` 中 162 处带 `SkipError`。

### 5.4 `ExplorerNotify`（`0x140062058`）

| `Type` | 行为（Observed） |
|---|---|
| `AssocChanged` | `SHChangeNotify(SHCNE_ASSOCCHANGED=0x08000000, SHCNF_FLUSH=0x1000, NULL, NULL)` — 通知 Shell 文件关联/图标缓存变化（33 处，多与 `Shell Icons` / 桌面图标项配对） |
| `Cmd` | 读 `Cmd` 属性（`0x14005EC2C` 展开环境变量）→ `0x1400747EC` 执行命令；`Async="True"` 表示不等待。数据 5 处：`powercfg -hibernate off`（#155 True）、`powercfg -hibernate on`（#154 False、#155 False）、`NETSH WFP SET OPTIONS NETEVENTS=OFF/ON`（#162 True/False） |
| `Custom` | 读 `msg`（`wcstoul(…, 16)` → `0x1A`=26=**WM_SETTINGCHANGE**，`0x111`=273=**WM_COMMAND**）、`wParam`/`lParam`（`0x140062004` 解析：`#` 前缀按十六进制，否则字符串→宽字符指针/常量）、`Explorer`（`True` 时 `FindWindowEx` 遍历所有 `CabinetWClass` 窗口逐个发送，再对一个默认窗口发送；否则 `SendMessageTimeout(HWND_BROADCAST=0xFFFF, …)`）。数据：`msg=1A lParam=TraySettings`（25 处，通知任务栏/Explorer 重新读取设置）；`msg=111 wParam=#A220 lParam=TraySettings Explorer=True`（16 处，向资源管理器窗口发 `WM_COMMAND 0xA220`，刷新托盘/桌面） |

### 5.5 `SetServiceStart`（`0x14001E164`）

- 属性：`Name`（服务名）、`Type`。
- 直接操作注册表：打开 `HKLM\SYSTEM\CurrentControlSet\Services\<Name>`，先读 `Type` 并检查 `(Type & 0x33) != 0`（服务/驱动类型合法性，否则 `0x80070057`）；然后：
  - `Type ∈ {2,3,4}`：删除 `DelayedAutoStart` 值，写 `Start = Type`（2 自动、3 手动、4 禁用）；
  - `Type ∈ {0,1}`：仅当服务 `Type & 3`（Win32 服务）时写 `Start = 0/1`（驱动类启动级别）；
  - **`Type = 5`**：写 `DelayedAutoStart = 1` → 若成功返回 5（“自动（延迟启动）”）；失败则回退为 `Start = 2`（普通自动）。实现中先尝试读 `Group` 值（驱动/服务分组），存在才视为支持延迟自动；
  - 其他 `Type` → `ERROR_INVALID_PARAMETER (0x57)`。
- **不调用 SCM**：不停止/启动服务、不刷新 SCM 缓存；改动通常在服务重启或系统重启后生效；`Start` 是 `REG_DWORD`。
- 数据 16 处：PcaSvc/RemoteRegistry/DPS/iphlpsvc/WSearch/WerSvc/HomeGroupProvider/TrkWks 的 True/False 动作（WSearch 恢复为 5；WerSvc/HomeGroupProvider 恢复为 3；TrkWks True 为 3/4）。

### 5.6 `FileCreateByZIP`（`0x140065048`）

- 属性：`ZIPFile`、`Path`。
- `ZIPFile` 为 `压缩包路径/包内条目`（数据唯一值 `Config\default.ui.zip/Data/Blank.ico`）；`Path` 为目标路径（`%systemroot%\Blank.ico`，展开环境变量）。解压写出（自动建目录）。
- 数据 3 处（#39/#40/#41 的 True 动作首步），用于把空白图标写到 `%systemroot%\Blank.ico` 再把它作为 `Shell Icons\29/77/179` 的 `REG_EXPAND_SZ` 值；需要管理员权限（写系统盘）。

### 5.7 引擎支持但系统优化数据未使用的动作标签（参考）

`Work`（清理项工作单元）、`General`（删除/清理文件）、`FileMove`、`ImportReg`（`配置导入` 按钮走这条路）、`AddDriver`、`AddPackage`、`CScript`（外部脚本）、`Custom`（内置例程：如 `DismComponentCleanup`、`DismAppxsCleanup`）、`Rescan`/`Restart`（标记执行后重扫/重启相关）、`Explorer`（重启 explorer）等；以及属性 `Restart`、`Rescan`、`Explorer`（restart 列表）。这些属于清理/映像板块，本报告不展开。

---

## 6. 数据全量统计（21 组 / 163 项）

### 6.1 分组总表

| # | 分组（中文 / 英文） | 项数 | 控件（CheckBox/Combo） | 处置分布（NEW / NEWH / REUSE / AVOID / OLD） | 组适用条件 |
|---|---|---|---|---|---|
| 1 | 任务栏相关设置 / Taskbar settings | 11 | 9 / 2 | 6 / 0 / 2 / 0 / 3 | — |
| 2 | Windows 主题相关设置 / Windows theme settings | 5 | 4 / 1 | 4 / 0 / 0 / 0 / 1 | — |
| 3 | 安全相关设置 / Security Settings | 6 | 5 / 1 | 1 / 2 / 1 / 1 / 1 | — |
| 4 | 开始菜单以及 Windows 体验 / Start&Windows Experience | 13 | 13 / 0 | 11 / 0 / 1 / 0 / 1 | — |
| 5 | Explorer | 24 | 24 / 0 | 12 / 0 / 10 / 0 / 2 | — |
| 6 | Windows 7 体验 / Windows 7 Experience | 4 | 4 / 0 | 1 / 0 / 0 / 1 / 2 | `OS >= 10.0`（注：与名字相反，仅 Win10+ 显示） |
| 7 | 桌面图标管理 / Desktop icon management | 6 | 0 / 6 | 6 / 0 / 0 / 0 / 0 | — |
| 8 | 资源管理器导航窗口图标管理 / Icon management in navigation pane | 7 | 7 / 0 | 7 / 0 / 0 / 0 / 0 | — |
| 9 | 右键菜单管理 / Context menu management | 24 | 24 / 0 | 0 / 0 / 0 / 24 / 0 | — |
| 10 | Microsoft Edge | 2 | 2 / 0 | 0 / 0 / 0 / 0 / 2 | `OS >= 10.0 AND Exists(…\Microsoft.MicrosoftEdge_8wekyb3d8bbwe\AppxManifest.xml)` |
| 11 | Internet Explorer | 15 | 15 / 0 | 0 / 0 / 0 / 0 / 15 | — |
| 12 | 微软拼音输入法 / Microsoft Pinyin IME | 3 | 3 / 0 | 3 / 0 / 0 / 0 / 0 | `Reg(HKLM\SOFTWARE\Microsoft\InputMethod\Chs)` |
| 13 | 微软注音输入法 | 1 | 0 / 1 | 1 / 0 / 0 / 0 / 0 | `Reg(HKLM\SOFTWARE\Microsoft\IME\15.0\IMETC)` |
| 14 | Windows Update | 9 | 7 / 2 | 2 / 1 / 2 / 0 / 4 | — |
| 15 | 记事本 / Notepad | 2 | 2 / 0 | 2 / 0 / 0 / 0 / 0 | — |
| 16 | 网络设置 / Network | 4 | 4 / 0 | 0 / 2 / 1 / 0 / 1 | — |
| 17 | 服务优化 / Service | 10 | 10 / 0 | 0 / 1 / 1 / 8 / 0 | — |
| 18 | WinRAR | 2 | 2 / 0 | 2 / 0 / 0 / 0 / 0 | `Reg(HKLM\Software\WinRAR, wow64=All)` |
| 19 | Windows Media Player | 1 | 1 / 0 | 1 / 0 / 0 / 0 / 0 | — |
| 20 | Windows 照片查看器 / Windows Photo Viewer | 1 | 1 / 0 | 1 / 0 / 0 / 0 / 0 | — |
| 21 | 其他 / Others | 13 | 12 / 1 | 6 / 4 / 1 / 1 / 1 | — |
| | **合计** | **163** | **149 / 14** | **66 / 10 / 19 / 35 / 33** | 组级过滤 5 组 |

### 6.2 结构计数（Observed）

- 项作用域：`Current+Default` 59、`System` 95、`Current+Default+System` 8、`Current` 1。
- 动作实例（按 `Activate` 内元素计）：**887** 个 = `RegWrite` 477 + `RegMove` 184 + `RegDelete` 128 + `ExplorerNotify` 79 + `SetServiceStart` 16 + `FileCreateByZIP` 3。
- 条件实例：`RegExist` 681 + `Or` 72 + `Not` 71 + `OSVersion` 56 + `QueryServiceStart` 17 + `And` 11 + `FileExist` 4 + `ImageFlags` 4 + `Arch` 1。
- `Dropdown` 83 个（分布在 14 个 Combo 项的 10 Current / 9 Default / 10 System 作用域；每作用域 2–4 个选项）。
- `Warning` 字段 17 处 / 15 条不同文本；`#` 语言标记 100% 出现在名称/说明/警告/选项文本上。
- 键范围：`HKEY_CURRENT_USER`、`HKEY_USERS\DEFAULT`（仅 `Default` 作用域）、`HKEY_USERS\.DEFAULT`（#32 登录小键盘，`System` 作用域写 `HKU\.DEFAULT\Control Panel\Keyboard`）、`HKEY_LOCAL_MACHINE`、`HKEY_CLASSES_ROOT`（约 24 个右键/ShellEx 规则 + #42/#60/#61/#97/#98 等）。

---

## 7. 原版缺陷、边界与风险（重写必须处理）

| # | 问题 | 证据/说明 | 重写建议 |
|---|---|---|---|
| 1 | **即时写入，无确认、无备份、无回滚** | 点击开关即执行 `Activate`；界面 4 个按钮没有“导出/应用/撤销”；只有带 `Warning` 的项会弹确认 | 所有写操作走事务：写前记录原值/类型（JSON 日志）+ 导出 `.reg` + 写后回读 + 失败回滚 + 一键撤销（复用/抽取 `wa-feature-tweak` 的 `TweakService` 模式） |
| 2 | **`RegDelete` 不读 `Type/Data`** | `0x140061B08` 只引用 `Key/Value/Wow64/True`；数据 8 处写了 `Type/Data` 不会校验 | 保持原行为或明确做校验并在规则解析时标 warning；删除整键（无 `Value`）必须二次确认（原版默认无 `Value` 即删整键） |
| 3 | **“导入配置”直接导入 `*.reg`，无校验、无回滚** | 提示文案 `操作成功，但是导入注册表文件过程遇到一些非致命性错误…`（VA `0x1400E6590`）；界面只做文件过滤 `*.reg` | 重写不要照搬“导入 .reg 即执行”；若保留导入，需限定仅允许导入本工具导出的配置、解析校验路径白名单、快照+回滚 |
| 4 | **不检查管理员权限** | `SetServiceStart` 等直接写 `HKLM/HKCR`，失败返回错误码写日志 | 写前 `current_process_elevated()`；未提权给出明确中文提示，不静默失败 |
| 5 | **`SetServiceStart` 绕过 SCM** | 直接写 `Start`/`DelayedAutoStart`（`0x14001E164`）；运行中服务不受影响，SCM 缓存/延迟自动状态可能需重启才一致 | 交给 M2 服务管理（`ChangeServiceConfig`/`ChangeServiceConfig2` 已实现）或至少提示“需重启服务/系统” |
| 6 | **`QueryServiceStart` 直接读注册表** | `0x1400673A8` 读 `Start`/`DelayedAutoStart`；与 SCM 的 `QueryServiceConfig` 语义可能有差异 | 查询走 SCM（M2 `svc.rs` 已有），规则求值可用 SCM 结果映射为 2/3/4/5 |
| 7 | **16 进制解析宽松** | `Data` 用 `wcstoul/wcstoui64(base 16)`，不检查尾部字符、不查溢出；非法→0 静默 | 解析时严格校验 `Data`（十六进制、位数、DWORD/QWORD 范围），非法规则拒绝加载/标错误 |
| 8 | **`RegMove` 整键移动不是原子重命名** | 实现为复制/删或 rename 辅助（`0x140078454`/`0x14007841C`）；`SkipError=2` 仅容忍“不存在” | 用 `RegRenameKey`（最小 Win10 1809+ 的 `RegRenameKey` 或“打开+备份+移动+失败还原”），先备份被移动键 |
| 9 | **高风险项无分级 UI** | 关闭 Defender（#22）、UAC 从不通知（#17）、关闭防火墙（#134）、关 SmartScreen/安全警告（#20/#21）、更新策略“从不检查”（#127）、默认共享（#133）、自动维护（#146）、CBS/WER 日志与备份（#156–#159）只靠一句 `Warning` | 风险分级（安全/更新/稳定性/提示）+ 红色确认 + 默认折叠/筛选；涉及 Defender/UAC 的规则不进入规则引擎直接执行（Defender 交给独立模块） |
| 10 | **项间耦合/副作用** | #76 附带写 `HKCU\…\Advanced\LaunchTo=1` 与 #36 冲突；#154 False 先执行 `powercfg -hibernate on` 再写两处值，与 #155 相互影响；#38 一项同时改 `Hidden`+`ShowSuperHidden`；#39/#40/#41 依赖写 `%systemroot%\Blank.ico`；#59 写空字符串；#161 `REG_SZ="0"/"1"`；#32 `REG_SZ="2147483648"` | 规则内置依赖/互斥关系（#36↔#76、#154↔#155、#38 与 tweak 的两项）；执行前检查依赖；文件写入与提权前校验；值类型严格按规则（#161 是 REG_SZ 不要写 DWORD） |
| 11 | **过时规则仍在数据中** | IE 8–11（15 项）、Flash、EdgeHTML、Win7/8.1、GWX、旧 Win10 build 限制等依赖 `Applicable` 过滤；若 `OSVersion`/`FileExist`/`ImageFlags` 求值偏差会在现代系统错误显示 | 新规则库只保留 NEW/NEWH（剔除 OLD/AVOID/REUSE），或在导入 Dism++ 风格规则时按同样语义过滤并单测 |
| 12 | **语义细节** | `#` 文本（`##` 转义）；`Warning` 文本也走 `#`；`Compare` 的 `N`/`I`/`&` 前缀；`Wow64=True` 是 **32 位**视图（`0x200`）而非常见命名直觉；`ImageFlags` 位包含；`Arch=9`；`ExplorerNotify` 的 `msg` 是十六进制；`SetServiceStart` 的 `5` 是延迟自动 | 全部进单元测试；见 §9.4 测试计划 |
| 13 | **未完全确认项** | `ImageFlags 0x10/0x40` 确切含义；`Arch` 枚举与 Win32 常量对应关系（按 `9=AMD64` 推断）；`Ratio`/`CScript`/`IsBeta` 语义；界面“查找”搜索框的逐指令行为；`ImportReg` 引擎细节 | 文档内标注 Inferred；重写时不依赖这些未用特性；如需移植 `ImageFlags` 相关两项（#154/#155）也已在避让/合并范围，不进入新规则库 |

---

## 8. 与 WinAtelier 现有功能的同质对照与避让（重点）

### 8.1 现状盘点（2026-12-21，v34-rc）

| 现有模块 | 与系统优化可能重叠的能力 |
|---|---|
| **`wa-feature-tweak`（M3，44 项调优）** | 任务栏/资源管理器/隐私/安全双向开关；已有完整事务（`tweak-rollback.json` + `.reg` 快照 + 回读 + 回滚 + 撤销） |
| **`wa-feature-uninstall`（M2）**：系统服务管理 | 服务列表、状态、启停、启动方式（自动/手动/禁用）、注册表定位 |
| **M2 上下文菜单管理器** | 枚举 `*\` / `Directory\` / `Directory\Background` / `DesktopBackground` / `Drive` / `lnkfile` 的 `shell` 静态命令与 `shellex\ContextMenuHandlers`（**删除整键**，`delete_context_menu`，带受保护路径拦截，但**无备份/回滚**） |
| **`wa-feature-defender`** | Defender 移除（两阶段）/暂停/还原（高风险事务） |
| **`wa-feature-powersettings`（M4）** | 电源方案/设置枚举、AC/DC、隐藏属性、XML/脚本、自定义方案、锁定方案 |
| **M2 Windows 更新管理器** | 已安装更新列表与卸载（不是更新策略） |
| **M2 启动/计划任务/浏览器扩展管理器** | 与系统优化 163 项无直接同键值重叠（服务除外） |
| **M1 进程管理** | 无重叠 |

### 8.2 处置总览

| 处置 | 数量 | 含义 | 处理原则 |
|---|---|---|---|
| **REUSE** | 19 | 同键值已在 `wa-feature-tweak` | **复用现有 tweak 项**，不新增同键值入口；新页面若展示只做引用/跳转（避免两处开关状态不同步） |
| **AVOID** | 35 | 同质功能已在其它模块 | **不移植**：24 项右键 → M2 上下文菜单；8 项服务 → M2 服务管理；1 项 Defender → `wa-feature-defender`；1 项休眠 → M4 电源/`EnableFastStartup`；1 项 Win7 右键菜单 → 概念归 `ClassicContextMenu` |
| **OLD** | 33 | 过时/不适用（2026 Win10/11） | 不移植；若保留原规则数据则依赖 `Applicable` 过滤 |
| **NEW** | 66 | 新候选 | 进入新规则库候选清单（按价值/风险排优先级） |
| **NEWH** | 10 | 新候选但高风险 | 独立风险门禁（见 §9.5） |

### 8.3 REUSE：19 项（键值级重合，自动比对 + 人工复核）

| Dism++ # | Dism++ 名称 | WinAtelier tweak id | 共同键/值 | 语义差异（重写若合并需注意） |
|---|---|---|---|---|
| 2 | 隐藏“任务视图”按钮 | `ShowTaskViewButton` | `HKCU\…\Explorer\Advanced\ShowTaskViewButton` | Dism++ 勾选=隐藏(0)/取消=显示(1)；tweak 为“显示/隐藏”双向显式选择 |
| 11 | 任务栏时钟精确到秒 | `SecondsInTrayClock` | `HKCU\…\Explorer\Advanced\ShowSecondsInSystemClock` | 一致 |
| 17 | 将 UAC 调整为（4 档下拉） | `UacProtection` | `HKLM\…\Policies\System\{EnableLUA, PromptOnSecureDesktop, ConsentPromptBehaviorAdmin}` | Dism++ 含“从不通知（不推荐）”；tweak 为“保护/降低保护”两档（写 7 个值）。保留 tweak，不移植“从不通知” |
| 33 | 关闭 OneDrive | `DisableOneDriveSync` | `HKLM\SOFTWARE\Policies\Microsoft\Windows\OneDrive\DisableFileSyncNGSC` | 一致（tweak 另带 `ShowCloudFiles` 不同键） |
| 36 | 打开资源管理器时显示此电脑 | `LaunchThisPc` | `HKCU\…\Explorer\Advanced\LaunchTo` | Dism++：1=此电脑、2=快速访问；tweak：1 / 删除 |
| 37 | 显示所有文件扩展名 | `ShowFileExtensions` | `HKCU\…\Explorer\Advanced\HideFileExt` | 一致 |
| 38 | 显示所有隐藏文件 | `ShowHiddenFiles` + `HideProtectedOsFiles` | `…\Advanced\Hidden`、`…\Advanced\ShowSuperHidden` | Dism++ 一项同时写 `Hidden=1` 与 `ShowSuperHidden=1`（False 写 `Hidden=2`,`ShowSuperHidden=0`）；tweak 拆成两项，注意 False 语义对齐 |
| 39 | 隐藏快捷方式小箭头 | `RemoveShortcutArrow` | `HKLM\…\Explorer\Shell Icons\29` | Dism++ 写 `Blank.ico`（自解压）；tweak 写 `%systemroot%\system32\imageres.dll,197` |
| 40 | 隐藏可执行文件小盾牌 | `RemoveShieldOverlay` | `HKLM\…\Explorer\Shell Icons\77` | 同上 |
| 43 | 创建快捷方式不带“快捷方式”文字 | `RemoveShortcutSuffix` | `HKCU\…\Explorer\Link` | Dism++ 值名 `Link`、`REG_BINARY 00000000`；tweak 值名小写 `link` 4 字节 0（注册表名大小写不敏感，等价） |
| 52 | 资源管理器最小化时显示完整路径 | `ShowFullPathTitle` | `HKCU\…\Explorer\CabinetState\FullPath` | 一致 |
| 55 | 快速访问不显示常用文件夹 | `ShowFrequentFolders` | `HKCU\…\Explorer\ShowFrequent` | Dism++ 勾选=0；tweak 1/0 双向 |
| 56 | 快速访问不显示最近使用的文件 | `ShowRecentFiles` | `HKCU\…\Explorer\ShowRecent` | 同上 |
| 59 | 禁用 Win11 新右键菜单 | `ClassicContextMenu` | `HKCU\Software\Classes\CLSID\{86ca1aa0-…}\InprocServer32`（空 `REG_SZ`） | tweak 同时处理 `{51668040-…}` 并写/删空值 |
| 124 | Windows 更新不包括驱动程序 | `DriverUpdatesBlock` | `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\ExcludeWUDriversInQualityUpdate` | 一致（tweak 为允许/阻止） |
| 125 | Windows 更新不包括恶意软件删除工具 | `DisableMrt` | `HKLM\SOFTWARE\Policies\Microsoft\MRT\DontOfferThroughWUAU` | 一致 |
| 135 | 关闭远程协助 | `DisableRemoteAssistance` | `HKLM\SYSTEM\CurrentControlSet\Control\Remote Assistance\fAllowToGetHelp` | 一致 |
| 144 | 禁用客户体验改善计划 | `CeipOff` | `HKLM\SOFTWARE\Policies\Microsoft\SQMClient\Windows\CEIPEnable` | 一致 |
| 154 | 关闭快速启动 | `EnableFastStartup` | `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power\HiberbootEnabled` | Dism++ 还读 `HibernateEnabled` 作为 State 的 OR，False 先执行 `powercfg -hibernate on` 再写两处；tweak 只写 `HiberbootEnabled`。需在说明里提示与休眠的联动 |

> 说明：#76“隐藏导航窗格快速访问”的 True 动作附带写 `HKCU\…\Advanced\LaunchTo=1`，与 `LaunchThisPc`（#36）共享值 → 归入 NEW 但标注冲突（见 §7.10），不归 REUSE。

### 8.4 AVOID：35 项（同质模块已承担）

| 模块 | Dism++ # | 数量 | 现状与避让建议 |
|---|---|---|---|
| **M2 上下文菜单管理器** | 77–100 | 24 | 现有管理器枚举 `shell` 静态命令 + `shellex\ContextMenuHandlers`（7 个作用域）→ `delete_context_menu` **整键删除**（有受保护路径拒绝、无备份/无回滚）。Dism++ 24 项覆盖更广（含 `-ShellNew`、`DismRegBackup`、`SystemFileAssociations`、`*-shellex` 等）且全部用 **改名保留可逆**（`-ShellEx`、`-ContextMenuHandlers`、`-shell`、`-ShellNew`）。避让：不把 24 项搬进新模块；若需要，作为 M2 管理器的“可逆禁用（改名）+备份”升级项（推荐，顺带修 M2 删除不可逆的问题）。 |
| **M2 系统服务管理** | 137–143、145 | 8 | PcaSvc / RemoteRegistry / DPS / iphlpsvc / WSearch / WerSvc / HomeGroupProvider / TrkWks。M2 已有启停与启动方式（SCM）。避让：不移植 `SetServiceStart` 规则；可在服务管理页给“推荐优化”提示（可选），不要第二个服务修改入口。另 #143 依赖 `%SystemRoot%\System32\provsvc.dll`（家庭组已弃用）。 |
| **`wa-feature-defender`** | 22 | 1 | `DisableAntiSpyware`/`DisableRealtimeMonitoring` 策略在现代 Win10/11 既被忽略又降低安全；Defender 由独立高风险模块（备份/预检/两阶段/还原）处理。不移植。 |
| **M4 电源计划 + `EnableFastStartup`** | 155 | 1 | 关闭休眠（`powercfg -hibernate off` + `HibernateEnabled=0`）。与 M4 电源页相邻、与 `EnableFastStartup`（#154）强相关。不单独设入口；若需要，作为 M4 的“电源操作”或 `EnableFastStartup` 的说明联动。 |
| **`ClassicContextMenu`（概念）** | 63 | 1 | `FlightedFeatures\ImmersiveContextMenu=0` 同属“恢复经典右键菜单”，与 tweak #59 键不同；不新增第二个入口，若要保留语义可并入 `ClassicContextMenu` 的 ops 列表（需真机验证是否仍有效）。 |

### 8.5 OLD：33 项（不移植；如保留数据则按 `Applicable` 过滤）

| 类别 | Dism++ # | 说明 |
|---|---|---|
| IE 专属（15 项） | 103–117 | Win10/11 已退役 IE；IE 模式不读这些键 |
| 旧系统/旧构建专用 | 3（OS<10）、14（OS<10.0.17134）、19（OS≤6.3）、23（OS<10.0.16299）、44（OS==6.3）、51（OS≤6.1）、60（OS≤10.0.10586）、61（OS≤10.0.14393）、126（OS<6.4）、136（OS≤6.1）、151（要求 `System32\GWX`） | `Applicable` 在当前 Win10/11 下不命中，不应出现在界面 |
| 已消失的组件/功能 | 9（人脉，Win10 1903+ 移除）、10（nvata 旧驱动）、101（旧 EdgeHTML）、102（Flash EOL）、128–130（IE9/10/11 升级封锁） | 依赖组/项条件或已无实际效果 |

### 8.6 NEW 66 / NEWH 10 的分布（详见全量清单）

| 分组 | NEW | NEWH | 备注 |
|---|---|---|---|
| 任务栏 | 6 | 0 | #1、#4–#8 |
| Windows 主题 | 4 | 0 | #12、#13、#15（含 `?ColorDialog()` 颜色选择）、#16 |
| 安全 | 1 | 2 | #18；NEWH #20 SmartScreen、#21 安全警告 |
| 开始菜单与体验 | 11 | 0 | #24–#32、#34、#35（#34 仅 Win10 有效） |
| Explorer | 12 | 0 | #41、#42、#45–#50、#53、#54、#57、#58（#53/#54 预览改名；#76 另列导航组） |
| 桌面图标 | 6 | 0 | #64–#69（6 个 Combo） |
| 导航窗格 | 7 | 0 | #70–#76（#76 与 #36 冲突需联动） |
| 微软拼音/注音 | 4 | 0 | #118–#121（中文用户高价值） |
| Windows Update | 2 | 1 | #122、#123；NEWH #127（AU 策略） |
| 记事本 | 2 | 0 | #131、#132（Win10 有效，Win11 新版记事本为 Store 应用不读） |
| 网络设置 | 0 | 2 | NEWH #133 默认共享、#134 防火墙 |
| 服务优化 | 0 | 1 | NEWH #146 禁止自动维护计划（注册表策略，非服务） |
| WinRAR / WMP / 照片查看器 | 4 | 0 | #147、#148、#149（第三方，低优先）、#150（照片查看器，实用） |
| 其他 | 6 | 4 | NEW #152、#153、#160、#161、#162、#163；NEWH #156–#159（CBS/DPX/WER 日志、CBS 备份） |
| **合计** | **66** | **10** | 其中“Win10 有效 / Win11 可忽略 / 第三方”三类需在产品里标注适用系统 |

### 8.7 与现有 tweak 的语义差异与统一入口建议

- **双向 vs 单向**：现有 44 项是“两档显式选择 + 回滚事务 + 风险徽章”（pair choice）；Dism++ 是“单开关/下拉 + 即时写入”。新模块不能把 19 个 REUSE 项再做一遍开关，否则会出现两个入口写同一个值、状态不同步、回滚记录分叉。
- **建议**（待用户决定）：若决定接入，采用“**一个调优中心**”：
  1. 把 `wa-feature-tweak` 作为单一事务/回滚引擎，新 crate `wa-feature-sysopt` 只提供 66 个新候选的规则模型与执行；页面可与 tweaks 合并为同一页面的“高级（规则库）”分区，或独立页但 REUSE 项显示为“由调优页管理”的只读引用；
  2. **M2 上下文菜单管理器**补“改名禁用 + 备份 + 撤销”（用 Dism++ 的 `-ShellEx/-ContextMenuHandlers/-shell/-ShellNew/-sheLL` 思路做自有实现），不改现有删除路径之外的 24 项新 UI；
  3. **M2 服务管理**保持唯一服务入口（SCM），可选加“推荐：禁用 PcaSvc/RemoteRegistry/DPS/… ”的跳转提示；
  4. **Defender / M4 电源 / 快速启动**：不新增重复项，仅在说明里交叉引用。


