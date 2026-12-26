# PowerSettingsExplorer 逆向分析（完整版 · 含 Rust 重写方案）

> 样本：`C:\Users\Administrator\Downloads\PowerSettingsExplorer-main\PowerSettingsExplorer.exe`  
> 配置：`C:\Users\Administrator\Downloads\PowerSettingsExplorer-main\PowerSettingsExplorer.exe.config`  
> 分析日期：2026-12-21（Asia/Shanghai）  
> 范围：**只做逆向分析与 Rust 重写设计，不改 WinAtelier 代码、不提交、不运行样本 GUI**  
> 证据目录：`D:\AI Work\ProcessLasso\.work\re_powersettings\`（隔离副本、IL 全量转储、脚本、资源、字符串表）  
> 分析方法：纯 Python 解析 PE/CLI 元数据 + 自写 IL 反汇编器（`dnmeta.py`/`dump_all.py`，使用从 .NET `OpCodes` 反射导出的 `opcodes.txt` 校正操作码表），未执行样本，未依赖第三方反编译器  
> 标注约定：**Observed** = IL/元数据/资源直接读出；**Inferred** = 基于 API 文档与调用上下文的推断（文中明确标注）

---

## 0. 结论摘要（30 秒版）

- 这是一个 **.NET Framework 4.5.1 / WinForms / C# 小工具**（99,328 字节，无壳、无混淆、无强名称、`asInvoker` 清单、英文 UI、无多语言资源），程序集名 `PowerSettingsExplorer`，版本 `1.0.0.0`，PowerSettings 1.0（Copyright © 2017）。
- 它只做一件事：**通过 `powrprof.dll` 的 Power Management API 把当前活动电源方案下的全部“电源设置”（包括隐藏的、Windows 电源选项 GUI 不显示的）枚举出来，并允许浏览/修改 AC/DC 索引、隐藏属性、编辑 4 个异核调度阈值设置的可能值、导出/导入 XML、生成 `powercfg` 批处理脚本**。
- 全部业务逻辑集中在一个窗体 `PowerSettings.Form1`（29 个方法）、一个设置模型 `PwrSetting`（74 个方法/属性/字段）、一个可能值模型 `PwrPossibleValue`、一个方案模型 `PowerScheme`（+ `PowerOverlay` 覆盖档位 / 未使用的 `PowerProfile`），以及静态入口类 `Program`（18 个 P/Invoke + 枚举/XML/脚本/激活方案逻辑）。
- 另有 **3 个第三方/模板控件类**（`DataGridViewNumericUpDownCell` / `...Column` / `...EditingControl`，Microsoft WinForms 示例风格的 NumericUpDown 单元格控件，实际为原样嵌入）和 1 个 `GrouppingDataGridView`（按第一列相同值合并显示）。
- 全部 Win32/注册表副作用共 6 类：① `PowerWriteACValueIndex/DCValueIndex` 写方案设置索引；② `PowerWriteSettingAttributes` 写隐藏属性；③ 取消隐藏时可能删除/改写 `HKLM\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{subgroup}` 的 `Attributes` 值；④ `PowerCreatePossibleSetting` + `PowerWritePossibleFriendlyName` + `PowerWritePossibleValue` 写异核阈值的可能值；⑤ `PowerSetActiveScheme` / `PowerSetActiveOverlayScheme` 切换活动方案/覆盖档位；⑥ 双击写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Applets\Regedit\Lastkey` 并起 `regedit.exe`，以及 `SplitterMoved` 写 `user.config`。
- 原始程序存在若干值得在重写时修正的问题（`GetValueDesriptionByIndex` 找不到索引时抛异常；`Apply` 后 `changedSchemes` 被清空导致“另存脚本”再也导不出改动；导入 XML 不校验 GUID 且忽略写入失败；配置写 `user.config` 不是便携的；工具栏按钮只显示相同的 16×16 占位图标且大多没有 ToolTip；`set_Hidden` 失败抛 `Win32Exception` 拿不到真实 powrprof 错误码等），见 §13。

---

## 1. 样本与程序集元数据

### 1.1 文件指纹（Observed）

| 项 | 值 |
|---|---|
| 大小 | 99,328 字节 |
| SHA-256 | `b2094d475bed243a6315965728af3d01890eea18bef3440f9202070400a0b902` |
| 文件日期 | 2024-08-02（文件系统时间） |
| PE 类型 | PE32 (i386, machine `0x14c`, optional magic `0x10b`)，.NET IL-only（无混合模式本机代码） |
| 节区 | `.text` VA `0x2000` VS `0x17868` raw `0x200` size `0x17a00`；`.rsrc` VA `0x1a000` VS `0x5ec` raw `0x17c00`；`.reloc` VA `0x1c000` raw `0x18200` |
| CLR header | RVA `0x2008`，size 72，运行时 `2.5`（v4.0.30319），**EntryPoint token `0x060000E4`（MethodDef #228 = `Program.Main`）**；IL-only flag `0x1`（无 strong-name 签名） |
| 托管资源 | RVA `0x1770c`，size 8,128；3 个 `.resources`（见 §12.1） |
| 文件版本信息 | `FileDescription`/`ProductName` = `PowerSettings`；`FileVersion`/`ProductVersion` = `1.0.0.0`；`LegalCopyright` = `Copyright ©  2017`；`OriginalFilename`/`InternalName` = `PowerSettingsExplorer.exe`；`CompanyName` 为空 |
| 清单（manifest） | `requestedExecutionLevel level="asInvoker" uiAccess="false"`（**不要求管理员**；但写 HKLM 电源属性/覆盖层等操作实际需要管理员权限，见 §13） |
| 签名 | 无 Authenticode 签名（PE 无 security 数据目录） |

### 1.2 .NET 程序集（Observed）

- **Assembly**：`PowerSettingsExplorer`，`1.0.0.0`，culture 中性，HashAlg 0x8004 (SHA1)。
- **程序集特性（解码后）**：
  - `CompilationRelaxations(8)`、`RuntimeCompatibility(WrapNonExceptionThrows=true)`、`Debuggable(2)`
  - `AssemblyTitle("PowerSettings")`、`AssemblyDescription("")`、`AssemblyConfiguration("")`、`AssemblyCompany("")`、`AssemblyProduct("PowerSettings")`、`AssemblyCopyright("Copyright ©  2017")`、`AssemblyTrademark("")`
  - `ComVisible(false)`、`Guid("76e740c6-9eaf-461d-9ad4-2408efa86be8")`
  - `AssemblyFileVersion("1.0.0.0")`、`TargetFrameworkAttribute(".NETFramework,Version=v4.5.1", FrameworkDisplayName=".NET Framework 4.5.1")`
- **引用程序集**：`mscorlib 4.0.0.0`、`System.Windows.Forms 4.0.0.0`、`System.Drawing 4.0.0.0`、`System 4.0.0.0`、`System.Configuration 4.0.0.0`、`System.Core 4.0.0.0`、`System.Xml.Linq 4.0.0.0`（全部为 4.0 框架程序集；只用 BCL + WinForms + LINQ to XML + `System.Configuration`）。
- **Module**：`PowerSettingsExplorer.exe`；**ModuleRef（3 个本机 DLL）**：`USER32.DLL`、`powrprof.dll`、`kernel32.dll`。
- **静态规模**：29 个 TypeDef（12 个真实业务类型 + 10 个编译器生成类型 + 7 个 `<Module>`/枚举/资源/设置壳类）、305 个 MethodDef、231 个 Field、53 个 Property、2 个 Event（`PwrPossibleValue.PropertyChanged`、`PwrSetting.PropertyChanged`）、244 个 TypeRef、623 个 MemberRef、135 条自定义特性、43 条 P/Invoke（ImplMap）、239 条用户字符串；全量 IL 共 10,440 条指令、305 个方法（其中 43 个无方法体=P/Invoke）。

### 1.3 配置文件 `PowerSettingsExplorer.exe.config`（Observed，全文 349 字节）

```xml
﻿<?xml version="1.0" encoding="utf-8" ?>
<configuration>
    <startup> 
        <supportedRuntime version="v4.0" sku=".NETFramework,Version=v4.5.1" />
    </startup>
  <appSettings>
	  <!-- add key="bg" value="Black" /-->
	  <!-- add key="fg" value="White" /-->
      <!-- add key="dc" value="true" /-->
  </appSettings>
</configuration>
```

配置键语义（由 IL 读出，**不区分大小写地读取两个拼写**）：

| 键（读取顺序） | 代码位置 | 语义 | 取值要求 |
|---|---|---|---|
| `BG` → `bg` | `Form1_Load` | `gridSettings` 默认单元格背景色 | `Enum.TryParse<KnownColor>(value, out)` —— **区分大小写**（`Enum.TryParse<T>(string, out T)` 无 ignoreCase），如 `Black`、`Window`、`Control`；解析失败忽略 |
| `FG` → `fg` | `Form1_Load` | 前景色 + `GridColor` | 同上，如 `White` |
| `dc` → `DC` | `Program.get_PowerPlatformRole` | 强制把平台角色当作 Mobile(2)，从而**显示并保存 DC 列**（包括台式机） | `bool.TryParse`（不区分大小写），仅 `true` 生效 |
| `splitContainer1` / `splitContainer2` | `Form1_Load` 读取；`splitContainer_SplitterMoved` 写入 | 两个 SplitContainer 的 `SplitterDistance` 记忆 | int；写入走 `ConfigurationManager.OpenExeConfiguration(ConfigurationUserLevel.None).AppSettings.Settings[name] = ...; config.Save(SaveMode.None)` → **落在用户 `user.config`（%LOCALAPPDATA%\...），不在 exe 目录** |

---

## 2. 类型总表（29 个 TypeDef，Observed）

| # | 类型 | 基类 | 方法数 | 职责 |
|---:|---|---|---:|---|
| 1 | `<Module>` | — | 0 | 模块 |
| 2 | `PowerSettings.DataGridViewNumericUpDownCell` | `DataGridViewTextBoxCell` | 38 | 数字输入单元格（模板示例控件；方法 1–38） |
| 3 | `PowerSettings.DataGridViewNumericUpDownColumn` | `DataGridViewColumn` | 19 | 对应列（方法 39–57） |
| 4 | `PowerSettings.DataGridViewNumericUpDownEditingControl` | `NumericUpDown` | 20 | 编辑控件（方法 58–77） |
| 5 | `PowerSettings.Form1` | `Form` | 29 | **主窗体，全部 UI 与交互**（方法 78–106） |
| 6 | `PowerSettings.GrouppingDataGridView` | `DataGridView` | 4 | 第一列同值合并单元格/隐藏重复文本 |
| 7 | `PowerSettings.HeteroCpuThresholdAddPossibleValueForm` | `Form` | 10 | 异核阈值“可能值”编辑对话框（方法 111–120） |
| 8 | `PowerSettings.SchemeTypes` | `Enum` | 0 | `scheme=0, overlay=1, profile=2` |
| 9 | `PowerSettings.PowerScheme` | `Object` | 7 | 方案/覆盖层模型（`Id/Name/Description` + AC/DC 访问） |
| 10 | `PowerSettings.PowerOverlay` | `PowerScheme` | 2 | `Type` 返回 `overlay(1)` |
| 11 | `PowerSettings.PowerProfile` | `PowerScheme` | 2 | `Type` 返回 `profile(2)`；**全程序未实例化** |
| 12 | `PowerSettings.RegType` | `Enum` | 0 | 注册表值类型 0..11（完整 Win32 `REG_*`） |
| 13 | `PowerSettings.PwrPossibleValue` | `Object` | 22 | 枚举型设置的一个可能值（原始字节/格式化显示/写回） |
| 14 | `PowerSettings.PwrSetting` | `Object` | 74 | **核心设置模型**（属性、枚举、隐藏、AC/DC 缓存、保存、脚本、ToString、可能值读写） |
| 15 | `PowerSettings.POWER_PLATFORM_ROLE` | `Enum` | 0 | 0..9 平台角色（Unspecified…Maximum） |
| 16 | `PowerSettings.Program` | `Object` | 37 | 入口、枚举、方案/覆盖层/子组、XML/脚本、激活、P/Invoke |
| 17 | `PowerSettings.Properties.Resources` | `Object` | 4 | 资源管理器壳（`PowerSettings.Properties.Resources`，无实际资源项） |
| 18 | `PowerSettings.Properties.Settings` | `ApplicationSettingsBase` | 3 | 空设置类（未定义任何设置属性） |
| 19 | `<PrivateImplementationDetails>` | `Object` | 1 | 静态数组初始化数据 `{0x32,0x3c,0x46,0x50}`（RVA `0x19860`） |
| 20 | `Form1+<>c` | `Object` | 2 | 闭包：`Exception.ToString` 相关 lambda（取 `Message`） |
| 21 | `Hetero...+<>c` | `Object` | 2 | `v => v.Index` |
| 22 | `Hetero...+<>c__DisplayClass5_0` | `Object` | 1 | `v => v.Index == index` |
| 23 | `PwrPossibleValue+<>c` | `Object` | 3 | 空监听 lambda；`byte b => b.ToString("X2")` |
| 24 | `PwrSetting+<>c` | `Object` | 5 | 空 lambda；`s => s.Length`；`byte => X2` |
| 25 | `PwrSetting+<>c__DisplayClass75_0` | `Object` | 1 | `d => d.Index == index` |
| 26 | `Program+POWER_DATA_ACCESSOR` | `Enum` | 0 | 0..27（见 §2.1） |
| 27 | `Program+<>c` | `Object` | 2 | `s => s.SubgroupGuid` |
| 28 | `Program+<>c__DisplayClass19_0` | `Object` | 2 | 生成 `<acindex>`/`<dcindex>` XElement |
| 29 | `Program+<EnumerateSchemesGuids>d__7` | `Object` | 8 | 迭代器状态机（为 `PowerEnumerate` 提供 `IEnumerable<Guid>`） |

### 2.1 枚举完整成员（Observed）

**`Program+POWER_DATA_ACCESSOR`（底层常量；应用只用到 16/17/18/26）**

| 值 | 名称 | 值 | 名称 |
|---:|---|---:|---|
| 0 | `ACCESS_AC_POWER_SETTING_INDEX` | 14 | `ACCESS_DEFAULT_SECURITY_DESCRIPTOR` |
| 1 | `ACCESS_DC_POWER_SETTING_INDEX` | 15 | `ACCESS_ATTRIBUTES` |
| 2 | `ACCESS_FRIENDLY_NAME` | 16 | `ACCESS_SCHEME` |
| 3 | `ACCESS_DESCRIPTION` | 17 | `ACCESS_SUBGROUP` |
| 4 | `ACCESS_POSSIBLE_POWER_SETTING` | 18 | `ACCESS_INDIVIDUAL_SETTING` |
| 5 | `ACCESS_POSSIBLE_POWER_SETTING_FRIENDLY_NAME` | 19 | `ACCESS_ACTIVE_SCHEME` |
| 6 | `ACCESS_POSSIBLE_POWER_SETTING_DESCRIPTION` | 20 | `ACCESS_CREATE_SCHEME` |
| 7 | `ACCESS_DEFAULT_AC_POWER_SETTING` | 21 | `ACCESS_AC_POWER_SETTING_MAX` |
| 8 | `ACCESS_DEFAULT_DC_POWER_SETTING` | 22 | `ACCESS_DC_POWER_SETTING_MAX` |
| 9 | `ACCESS_POSSIBLE_VALUE_MIN` | 23 | `ACCESS_AC_POWER_SETTING_MIN` |
| 10 | `ACCESS_POSSIBLE_VALUE_MAX` | 24 | `ACCESS_DC_POWER_SETTING_MIN` |
| 11 | `ACCESS_POSSIBLE_VALUE_INCREMENT` | 25 | `ACCESS_PROFILE` |
| 12 | `ACCESS_POSSIBLE_VALUE_UNITS` | 26 | `ACCESS_OVERLAY_SCHEME` |
| 13 | `ACCESS_ICON_RESOURCE` | 27 | `ACCESS_ACTIVE_OVERLAY_SCHEME` |

**`POWER_PLATFORM_ROLE`**：`PlatformRoleUnspecified=0, Desktop=1, Mobile=2, Workstation=3, EnterpriseServer=4, SOHOServer=5, AppliancePC=6, PerformanceServer=7, Slate=8, Maximum=9`。

**`RegType`（uint）**：`REG_NONE=0, REG_SZ=1, REG_EXPAND_SZ=2, REG_BINARY=3, REG_DWORD=4, REG_DWORD_BIG_ENDIAN=5, REG_LINK=6, REG_MULTI_SZ=7, REG_RESOURCE_LIST=8, REG_FULL_RESOURCE_DESCRIPTOR=9, REG_RESOURCE_REQUIREMENTS_LIST=10, REG_QWORD=11`。

**`SchemeTypes`**：`scheme=0, overlay=1, profile=2`。

### 2.2 GUID 常量（全部来自 `Program..cctor` / `PwrSetting..cctor`，Observed）

| 字段 | 位置 | 值 | 用途 |
|---|---|---|---|
| `NO_SUBGROUP_GUID` | `PwrSetting`（Assembly static） | `fea3413e-7e05-4911-9a71-700331f1c294` | “无子组”电源设置（放在子组枚举列表首位） |
| `powerPlanTypeGuid` | `Program` | `245d8541-3943-4422-b025-13a784f679b7` | 电源滑块启用开关（`PowerPlanType`），决定覆盖层 tab 提示与 ToString 末尾长说明 |
| `heteroIncreaseThresholdClass1` | `Program` | `b000397d-9b0b-483d-98c9-692a6060cfbf` | 异核阈值（可添加可能值）1 |
| `heteroDecreaseThresholdClass1` | `Program` | `f8861c27-95e7-475c-865b-13c0cb3f9d6b` | 异核阈值 2 |
| `heteroIncreaseThresholdClass2` | `Program` | `b000397d-9b0b-483d-98c9-692a6060cfc0` | 异核阈值 3 |
| `heteroDecreaseThresholdClass2` | `Program` | `f8861c27-95e7-475c-865b-13c0cb3f9d6c` | 异核阈值 4 |
| `currentSchemeGuid` | `Program` | `31F9F286-5084-42FE-B720-2B0264993763` | **仅声明+赋值，未使用**（旧版残留；推测为“高性能”方案 GUID，Inferred） |
| 程序集 `Guid` | Assembly | `76e740c6-9eaf-461d-9ad4-2408efa86be8` | COM 可见性 GUID |

---

## 3. P/Invoke 全表（43 条，Observed）

`powrprof.dll` 函数中，读/写/枚举类返回 `uint` Win32 错误码（0 成功；`ERROR_MORE_DATA = 234`）；**例外**：`PowerReadSettingAttributes` 返回属性位掩码（`POWER_SETTING_ATTRIBUTE_*`，非错误码）、`PowerDeterminePlatformRole` 返回平台角色枚举、`PowerOpenUserPowerKey` 返回错误码但把句柄写进出参。`ImplMap` 标志 `0x140`（CallConvWinapi + SupportsLastError，无字符集）或 `0x144`（额外 Unicode：所有带 `StringBuilder` 缓冲区的函数）。`Program` / `PwrSetting` / `PwrPossibleValue` / `PowerScheme` 均标注 `[SuppressUnmanagedCodeSecurity]`。

### 3.1 `powrprof.dll`（41 条）

| # | 方法（声明类） | 签名（完整） | 调用点数 |
|---:|---|---|---:|
| 1 | `PwrPossibleValue.PowerWritePossibleValue` | `uint (IntPtr RootPowerKey, ref Guid SubGroupOfPowerSettingGuid, ref Guid PowerSettingGuid, RegType Type, int Index, IntPtr Buffer, int BufferSize)` | 1 |
| 2 | `PwrSetting.PowerReadFriendlyName` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref Guid Setting, StringBuilder Buffer, ref int BufferSize)` | 2 |
| 3 | `PwrSetting.PowerReadDescription` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref Guid Setting, StringBuilder Buffer, ref int BufferSize)` | 2 |
| 4 | `PwrSetting.PowerWriteSettingAttributes` | `uint (ref Guid SubGroupGuid, ref Guid PowerSettingGuid, uint Attributes)` | 1 |
| 5 | `PwrSetting.PowerWriteSettingAttributes` | `uint (ref Guid SubGroupGuid, IntPtr PowerSettingGuid, uint Attributes)`（子组级：设置 GUID=NULL） | 2 |
| 6 | `PwrSetting.PowerReadSettingAttributes` | `uint (ref Guid SubGroupGuid, ref Guid PowerSettingGuid)` | 2 |
| 7 | `PwrSetting.PowerReadSettingAttributes` | `uint (ref Guid SubGroupGuid, IntPtr PowerSettingGuid)`（子组级） | 1 |
| 8 | `PwrSetting.PowerReadValueMin` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref uint valueMin)` | 1 |
| 9 | `PwrSetting.PowerReadValueMax` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref uint valueMax)` | 1 |
| 10 | `PwrSetting.PowerReadValueIncrement` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref uint valueIncrement)` | 1 |
| 11 | `PwrSetting.PowerReadPossibleValue` | `uint (IntPtr Root, ref Guid SubGroup, ref Guid Setting, ref RegType Type, int Index, IntPtr Buffer, ref int BufferSize)` | 5 |
| 12 | `PwrSetting.PowerWritePossibleValue` | 同 #1 签名（PwrSetting 自己的重声明） | 0（实际未直接调用；PwrPossibleValue 用 #1） |
| 13 | `PwrSetting.PowerReadPossibleFriendlyName` | `uint (IntPtr Root, ref Guid SubGroup, ref Guid Setting, int Index, StringBuilder Buffer, ref int BufferSize)` | 2 |
| 14 | `PwrSetting.PowerWritePossibleFriendlyName` | `uint (IntPtr Root, ref Guid SubGroup, ref Guid Setting, int Index, StringBuilder Buffer, int BufferSize)` | 1 |
| 15 | `PwrSetting.PowerReadPossibleDescription` | `uint (IntPtr Root, ref Guid SubGroup, ref Guid Setting, int Index, StringBuilder Buffer, ref int BufferSize)` | 2 |
| 16 | `PwrSetting.PowerReadValueUnitsSpecifier` | `uint (IntPtr Root, ref Guid SubGroup, ref Guid Setting, StringBuilder Buffer, ref int BufferSize)` | 2 |
| 17 | `PwrSetting.PowerReadACValueIndex` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref Guid Setting, ref uint AcValueIndex)` | 2 |
| 18 | `PwrSetting.PowerReadDCValueIndex` | 同上（`DcValueIndex`） | 1 |
| 19 | `PwrSetting.PowerWriteACValueIndex` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref Guid Setting, uint AcValueIndex)` | 2 |
| 20 | `PwrSetting.PowerWriteDCValueIndex` | 同上（`DcValueIndex`） | 2 |
| 21 | `PwrSetting.PowerReadACDefaultIndex` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref Guid Setting, ref uint AcDefaultIndex)` | 1 |
| 22 | `PwrSetting.PowerReadDCDefaultIndex` | 同上（`DcDefaultIndex`） | 1 |
| 23 | `PwrSetting.PowerCreatePossibleSetting` | `uint (IntPtr Root, ref Guid SubGroup, ref Guid Setting, uint PossibleSettingIndex)` | 1 |
| 24 | `Program.PowerGetActiveScheme` | `uint (IntPtr RootPowerKey, ref IntPtr SchemeGuid)` | 2 |
| 25 | `Program.PowerEnumerate`（重载 A） | `uint (IntPtr Root, ref Guid SchemeGuid, IntPtr SubGroup, POWER_DATA_ACCESSOR AccessFlags, int Index, ref Guid Buffer, ref int BufferSize)` | 0（声明保留） |
| 26 | `Program.PowerEnumerate`（重载 B） | `uint (IntPtr Root, IntPtr SchemeGuid, IntPtr SubGroup, ACCESSOR, int Index, ref Guid Buffer, ref int BufferSize)` | 1（`EnumerateSchemesGuids` 迭代器：三个指针全 NULL 枚举顶级 GUID） |
| 27 | `Program.PowerEnumerate`（重载 C） | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ACCESSOR, int Index, ref Guid Buffer, ref int BufferSize)` | 2（`GetSubgroupGuids` 与 `EnumeratePowerSettingsFunc`） |
| 28 | `Program.PowerReadFriendlyName`（重载 A） | `uint (IntPtr Root, ref Guid SchemeGuid, IntPtr SubGroup, IntPtr Setting, StringBuilder Buffer, ref int BufferSize)` | 2（读方案/覆盖层名） |
| 29 | `Program.PowerReadFriendlyName`（重载 B） | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, IntPtr Setting, StringBuilder Buffer, ref int BufferSize)` | 2（读子组名） |
| 30 | `Program.PowerReadDescription` | `uint (IntPtr Root, ref Guid SchemeGuid, IntPtr SubGroup, IntPtr Setting, StringBuilder Buffer, ref int BufferSize)` | 2（读方案/覆盖层描述） |
| 31 | `Program.PowerDeterminePlatformRole` | `POWER_PLATFORM_ROLE ()` | 1 |
| 32 | `Program.PowerWriteACValueIndex` | `uint (IntPtr Root, ref Guid SchemeGuid, ref Guid SubGroup, ref Guid Setting, uint AcValueIndex)` | 1（导入 XML） |
| 33 | `Program.PowerWriteDCValueIndex` | 同上 | 1（导入 XML） |
| 34 | `Program.PowerSetActiveScheme` | `uint (IntPtr RootPowerKey, ref Guid SchemeGuid)` | 2 |
| 35 | `Program.PowerSettingAccessCheck` | `uint (POWER_DATA_ACCESSOR AccessFlags, ref Guid PowerGuid)` | **0（声明未用）** |
| 36 | `Program.PowerOpenUserPowerKey` | `uint (ref IntPtr phUserPowerKey, uint Access, bool OpenExisting)` | 1 |
| 37 | `Program.PowerOpenSystemPowerKey` | 同 #36 | **0（声明未用）** |
| 38 | `Program.PowerSetActiveOverlayScheme` | `uint (ref Guid OverlaySchemeGuid)`（public） | 1 |
| 39 | `Program.PowerGetActualOverlayScheme` | `uint (ref Guid ActualOverlayGuid)`（public） | 1 |
| 40 | `Program.PowerGetEffectiveOverlayScheme` | `uint (ref Guid EffectiveOverlayGuid)`（public） | **0（声明未用）** |
| 41 | `kernel32.LocalFree` | `IntPtr (IntPtr hMem)` | 2 |

> 说明：#26/#27 中 `Guid Buffer` 实参在元数据里是 `ref Guid`，实际是**任意缓冲区**（16 字节 GUID 或字符串），`BufferSize` 初值 `Marshal.SizeOf(typeof(Guid)) == 16`。`PowerReadFriendlyName/Description/PossibleFriendlyName/PossibleDescription/ValueUnitsSpecifier` 的 `StringBuilder` 实参在 P/Invoke 中按 Unicode 字符缓冲传递（`StringBuilder.Capacity` 读失败后按返回的 `BufferSize` 扩容重试）。

### 3.2 `USER32.DLL`（2 条，仅第三方 NumericUpDown 控件使用）

| 方法 | 签名 | 用途 |
|---|---|---|
| `DataGridViewNumericUpDownCell.VkKeyScan` | `short VkKeyScan(char key)` | `KeyEntersEditMode` 判断按键是否属于可输入字符（`VkKeyScan(e.KeyCode) != -1`） |
| `DataGridViewNumericUpDownEditingControl.SendMessage` | `IntPtr SendMessage(IntPtr hWnd, int msg, IntPtr wParam, IntPtr lParam)` | `ProcessKeyEventArgs` 把消息转发给内部编辑 TextBox |

---

## 4. 运行时总流程（Observed）

### 4.1 `Program.Main`（Method #228，`[STAThread]`、`[HandleProcessCorruptedStateExceptions]`）

```
ptr = IntPtr.Zero
rc = PowerGetActiveScheme(NULL, ref ptr)      // 取当前活动方案 GUID（堆内存）
if rc != 0 -> throw new Win32Exception()
activeSchemeGuid = Marshal.PtrToStructure<Guid>(ptr)
LocalFree(ptr)
enumerateSettingsTask = Task.Factory.StartNew(EnumeratePowerSettingsFunc)   // 后台线程开始枚举
Application.EnableVisualStyles()
Application.SetCompatibleTextRenderingDefault(false)
Application.Run(new Form1())
```
（`try/catch` 只包住取活动方案段，捕获所有异常后继续启动窗体。）

### 4.2 枚举链

1. **`EnumeratePowerSettingsFunc`（后台任务）**
   - `subgroups = GetSubgroupGuids(activeSchemeGuid)`：
     - 列表首个固定为 `NO_SUBGROUP_GUID (fea3413e-…)`；
     - 然后 `idx=0..`：`PowerEnumerate(NULL, &activeSchemeGuid, NULL, ACCESS_SUBGROUP=17, idx, &guid, &size[16])`，返回 0 则 Add 并继续，非 0 停止。
   - 对每个 subgroup：
     - `subgroupName = ReadSubgroupFriendlyName(buffer, subgroup)`：`PowerReadFriendlyName(NULL, activeSchemeGuid, subgroup, NULL, ...)`；失败返回 subgroup GUID 字符串；`NO_SUBGROUP_GUID` 直接返回字符串 `"none"`。
     - `idx=0..`：`PowerEnumerate(NULL, activeSchemeGuid, subgroup, ACCESS_INDIVIDUAL_SETTING=18, idx, &settingGuid, &size[16])`，返回 0 则创建 `new PwrSetting(subgroup, settingGuid) { Subgroup = subgroupName }`，放进 `BlockingCollection<PwrSetting> initSettings`；否则结束该子组。
   - `finally { initSettings.CompleteAdding(); }`。
   - **注意**：只枚举**当前活动方案**中存在的设置；其它方案独有的设置不会出现（Inferred：PowerEnumerate 以 activeSchemeGuid 为范围）。
2. **`EnumeratePowerSettings(ref Task initTask)`**：`initTask = enumerateSettingsTask; return initSettings.GetConsumingEnumerable();` —— 阻塞式流式取结果；`Form1_Load` 在 UI 线程逐个 `Init()` 并 `lstSettings.Add(setting)`（UI 线程会被枚举过程阻塞，直到后台枚举完成）。
3. **`EnumerateSchemesGuids(access)`**（C# 迭代器，状态机 `d__7`）：`idx=0..`：`PowerEnumerate(NULL, NULL, NULL, access, idx, &guid, &size[16])`，返回 0 则 `yield return guid`。
4. **`EnumeratePowerSchemes()`**：结果缓存于 `Program.schemes`（首次调用才枚举）；
   - 调 `EnumerateSchemesGuids(ACCESS_SCHEME=16)`；
   - 每个 guid：`Id=guid`、`Name=ReadSchemeFriendlyName`（`PowerReadFriendlyName(NULL,&guid,NULL,NULL)`，失败则返回 GUID 字符串）、`Description=ReadSchemeDescription`（`PowerReadDescription(NULL,&guid,NULL,NULL)`，失败则 `null`）。
5. **`EnumeratePowerOverlays()`**：结果缓存于 `Program.overlays`（首次调用才枚举）：
   - `PowerOpenUserPowerKey(&h, KEY_READ=0x20019 (131097), openExisting=true)`；若成功，把句柄包成 `RegistryKey.FromHandle(new SafeRegistryHandle(h, ownsHandle:true))`；
   - `GetValue("ActiveOverlayAcPowerScheme") as string`：若为 null、不是 string、或等于全零 GUID 字符串 `"00000000-0000-0000-0000-000000000000"` → **不枚举**（overlays 为空列表）；
   - 否则调 `EnumerateSchemesGuids(ACCESS_OVERLAY_SCHEME=26)`，每个 guid 建 `PowerOverlay { Id, Name, Description }`；
   - **注意**：`ActiveOverlayAcPowerScheme` 的具体值只被检查“非空非零”，不参与过滤；覆盖层列表实际是 `PowerEnumerate(ACCESS_OVERLAY_SCHEME)` 的全部返回。
6. **`AnyPowerOverlays()`** = `EnumeratePowerOverlays().Any()`。

### 4.3 其它 `Program` 函数

- **`ReadSchemeFriendlyName` / `ReadSchemeDescription` / `ReadSubgroupFriendlyName`**：经典 `StringBuilder` + `ERROR_MORE_DATA(234)` 重试模式：先以当前 buffer 容量调用，若返回 234 则 `buffer.Capacity = 返回的 size（字符数）` 再调一次；失败时：FriendlyName 返回 `id.ToString()`（清空 buffer 后写入 GUID 字符串）；Description 返回 `null`；子组名对 `NO_SUBGROUP_GUID` 特判返回 `"none"`。
- **`get_PowerPlatformRole()`**（缓存 `_powerPlatformRole`）：仅当缓存 == 0 时计算：先 `PowerDeterminePlatformRole()`；再读 `ConfigurationManager.AppSettings` 的 `dc`/`DC`：若为非空白字符串且 `bool.TryParse == true` → 强制设为 `PlatformRoleMobile (2)`。**注意 Unspecified(0) 会导致每次重新计算**（Inferred：值 0 被当作“未初始化”）。
- **`SaveSettingsAsSctipt(fileName, settings)`**（原拼写 `Sctipt`）：`new StreamWriter(fileName, append:false)`；遍历 `settings`，对 `Dirty` 的调用 `WriteToBatchFile(writer)`；最后固定写两行：
  ```
  rem To apply changes
  powercfg /setactive SCHEME_CURRENT
  ```
- **`ExportSettings(fileName, settings)`** 与 **`ImportSettings(fileName)`**：见 §8。
- **`SetActiveScheme(scheme)`**：`activeSchemeGuid = scheme; PowerSetActiveScheme(NULL, &activeSchemeGuid)`（忽略返回值）。
- **`ReApplyActiveScheme()`**：`PowerGetActiveScheme(NULL, &ptr)` 成功 → `activeSchemeGuid=*ptr; LocalFree(ptr); PowerSetActiveScheme(NULL, &activeSchemeGuid)`。
- **`ReApplyActiveOverlay()`**：若 `AnyPowerOverlays()` 且 `PowerGetActualOverlayScheme(&activeOverlayGuid)==0` → `PowerSetActiveOverlayScheme(&activeOverlayGuid)`（重新应用当前实际覆盖层；`try/catch` 吞异常）。
- **未使用成员**：`PowerProfile`、`currentSchemeGuid`、`PwrSetting.GetStringValue`、`PowerOpenSystemPowerKey`、`PowerSettingAccessCheck`、`PowerGetEffectiveOverlayScheme`。

---

## 5. `PwrSetting` 完整契约（Observed）

### 5.1 字段与属性

字段：`SubgroupGuid`(Guid，internal)、`SettingGuid`(Guid，internal)、`Dictionary<Guid,uint> acIndexes`、`dcIndexes`、`HashSet<Guid> changedSchemes`、`hidden`(bool，实际字段，非自动属性)、`_valueMax`、`_valueMin`、`_valueIncrement`、`PropertyChanged`、`NO_SUBGROUP_GUID`；自动属性 backing fields：`Subgroup`(string，可 set)、`Setting`/`Description`(private set)、`Initialized`/`Dirty`/`IsRanged`/`PossibleValues`/`Units`、`ValueMax`/`ValueMin`/`ValueIncrement`（只读 getter）、`CanAddPossibleValues`（只读 getter）；实现 `INotifyPropertyChanged`（默认监听器为空 lambda）；`SuppressUnmanagedCodeSecurity`。

### 5.2 构造函数

`PwrSetting(Guid SubGroupGuid, Guid PowerSettingGuid)`：初始化 3 个集合与 `PropertyChanged`；保存两个 GUID；其余为空/默认。`Init()` 之前 `Initialized=false`。

### 5.3 `Init()`（返回 bool；`[HandleProcessCorruptedStateExceptions]`）

```
buffer = new StringBuilder(4000)
Setting     = ReadName(buffer)          // PowerReadFriendlyName(activeSchemeGuid, subgroup, setting)；失败返回 "settingGuid"
Description = ReadDescription(buffer)   // PowerReadDescription(同上)；失败返回 "-"
PossibleValues = new List<PwrPossibleValue>()
hidden = (PowerReadSettingAttributes(subgroup, setting) & 1) != 0
// ranged 判定：三个 API 全部返回 0 才为 true
valueMin  = PowerReadValueMin(NULL, &SubgroupGuid, &SettingGuid, &_valueMin)
valueMax  = PowerReadValueMax(NULL, &SubgroupGuid, &SettingGuid, &_valueMax)
valueIncrement = PowerReadValueIncrement(NULL, &SubgroupGuid, &SettingGuid, &_valueIncrement)
// 注：这三个函数的 C# 声明把第 2 个 GUID 参数误命名为 SchemeGuid，实际 Win32 原型为
// (RootPowerKey, SubGroupOfPowerSettingsGuid, PowerSettingGuid, &value)；调用顺序是正确的。
IsRanged = (minRc==0 && maxRc==0 && incRc==0)

if IsRanged:
    Units = ReadValueUnitsSpecifier(buffer)     // PowerReadValueUnitsSpecifier；失败返回 null
else:
    idx = FindFirstPossibleValueIndex()
    if idx < 0: return false
    size = 0
    while PowerReadPossibleValue(NULL, subgroup, setting, &type, idx, NULL, &size) == 0:
        name  = ReadPossibleValueName(buffer, idx)
        descr = ReadPossibleValueDescription(buffer, idx)
        pv = ReadPossibleValueValue(new PwrPossibleValue(name, descr, idx, this))
        PossibleValues.Add(pv)
        size = 0; idx++
    if PossibleValues.Count == 0: return false
Initialized = true; return true
catch (any): Initialized = false; return false
```
> 实测 IL 中 `PowerReadValueMin/Max/Increment` 第一个 `SchemeGuid` 实参取的是 `ldarg.0; ldflda SubgroupGuid`（即把 **SubgroupGuid** 当成“方案 GUID”传了），三个调用一致；这与 Win32 文档语义不同，属于原程序写法（Observed：IL_004D–IL_00A5）。在真实 Windows 上这些 API 对 `PowerSettingGuid` 定位，`SchemeGuid` 不影响读元数据，所以通常能工作。

**`FindFirstPossibleValueIndex()`**：
- 先探 `PowerReadPossibleValue(NULL, subgroup, setting, &type, index: 0, buffer: NULL, &size)`：
  - 返回 **0**（索引 0 合法）→ 直接返回 0；
  - 返回非 0 → 继续。
- 读当前活动方案的 AC 索引 `PowerReadACValueIndex(NULL, activeScheme, subgroup, setting, &ac)`：失败 → 返回 -1。
- 令 `k = ac`；循环：调用 `PowerReadPossibleValue(..., index = k - 1, NULL, &size)`；若返回 0 则 `k--` 并重复，否则返回 `k`。
  - 对标准连续索引 `0..N-1`：索引 0 合法 → 第一步就返回 0；只有索引 0 非法（异常/不连续集合）时才会走到后面这段“从 ac 向下探测”的路径（Observed；该路径未校验 `k` 本身是否合法）。
- 之后从该返回值开始连续枚举，遇到 `PowerReadPossibleValue` 非 0 即停止。

### 5.4 读取辅助函数（统一 234 重试）

| 方法 | API（参数） | 失败回退 | 备注 |
|---|---|---|---|
| `ReadValueUnitsSpecifier(buffer)` | `PowerReadValueUnitsSpecifier(NULL, subgroup, setting, buffer, &cap)` | `null` | 容量初值 = `buffer.Capacity`；234 时用返回 size 设 `Capacity` 重试；0 返回 `buffer.ToString()` |
| `ReadName(buffer)` | `PowerReadFriendlyName(NULL, &activeSchemeGuid, &subgroup, &setting, ...)` | `SettingGuid.ToString()` | 失败后 buffer 置为该 GUID 字符串再返回 buffer |
| `ReadDescription(buffer)` | `PowerReadDescription(NULL, &activeSchemeGuid, ...)` | `"-"` | 成功返回 buffer.ToString() |
| `ReadPossibleValueName(buffer, idx)` | `PowerReadPossibleFriendlyName(NULL, subgroup, setting, idx, ...)` | `"Value #{idx}"` | 失败返回格式化字符串 |
| `ReadPossibleValueDescription(buffer, idx)` | `PowerReadPossibleDescription(NULL, subgroup, setting, idx, ...)` | `""` | 失败返回空串 |
| `ReadPossibleValueValue(PwrPossibleValue)` | 两次 `PowerReadPossibleValue(..., buffer=NULL/alloc)` | 抛 `ApplicationException` | 见下 |

**`ReadPossibleValueValue(value)`**：
1. `buf=NULL; size=0; type=0`；调用 `PowerReadPossibleValue(..., &type, value.Index, NULL, &size)`；
2. 若 `rc == 0 || rc == 234`：`buf = Marshal.AllocHGlobal(size + 1)`，再调一次带 buffer 的同 API；
3. 若第二次 `rc == 0`：`value.RegType = type; value.RawLength = size; value.RawValue = buf`（触发 `UpdateValue`）；否则抛 `ApplicationException`（无消息）。
   - 内存未释放（`AllocHGlobal` 后无 `FreeHGlobal`，只在进程生命周期内；Observed：无释放调用）。

### 5.5 `Hidden` 属性（`get_Hidden` / `set_Hidden`，`[HandleProcessCorruptedStateExceptions]`）

`get` 直接返回字段。`set(bool value)`：
1. 若 `value == hidden` 直接 return；
2. `attrs = PowerReadSettingAttributes(subgroup, setting)`；
3. 若 `value == true`：`attrs |= 1`；否则 `attrs = (attrs & ~1) | 2`；
4. `rc = PowerWriteSettingAttributes(subgroup, setting, attrs)`；若 `rc != 0` → `NotifyPropertyChanged("Hidden")` 然后 `throw new Win32Exception()`（**未传入 rc，取的是 GetLastError 的旧值，可能误导**，Observed）；
5. `hidden = value; Notify("Hidden")`；
6. 若 `value == false` 且 `SubgroupGuid != NO_SUBGROUP_GUID`：
   - `sattr = PowerReadSettingAttributes(subgroup, IntPtr.Zero)`（子组属性）；
   - 若 `sattr == 1`：`using (k = Registry.LocalMachine.OpenSubKey(GetSubgroupRegistryPath(), writable:true)) k.DeleteValue("Attributes")`（整个块在 try/catch 中；catch 时调用 `PowerWriteSettingAttributes(subgroup, NULL, 0)`，异常吞掉）；
   - 否则若 `(sattr & 1) != 0`：`sattr &= ~1; PowerWriteSettingAttributes(subgroup, NULL, sattr)`；
7. 最后 `Program.ReApplyActiveScheme()`（让当前方案重新生效）。

> 结论：显示一个隐藏设置（unhide）不仅清 `Hidden` 位，还会**写 HKLM**：要么删掉子组注册表键下的 `Attributes` 值，要么清子组属性的 bit0。需要管理员权限（asInvoker 清单下普通用户会失败，然后抛 Win32Exception）。

### 5.6 `CanAddPossibleValues`

仅当 `SettingGuid` 等于 4 个 `hetero*ThresholdClass*` GUID 之一时返回 `true`（这些设置允许用户自定义“可能值”）。

### 5.7 AC/DC 索引访问与保存

- `uint getACIndex(Guid scheme)`：先查 `acIndexes` 缓存；未命中则 `PowerReadACValueIndex(NULL, &scheme, &subgroup, &setting, &v)`；非 0 → `throw new Win32Exception()`；写入缓存后返回。`getDCIndex` 同理用 `dcIndexes`/`PowerReadDCValueIndex`。
- `setACIndex(Guid scheme, uint acIndex)`：若缓存无该 scheme 或值不同 → `Dirty = true`，写入 `acIndexes[scheme]=acIndex`；无论是否相同都把 scheme 加入 `changedSchemes`。`setDCIndex` 同理（用 `dcIndexes`）。
- `saveACIndex(Guid scheme)`：仅当 `changedSchemes.Contains(scheme)` 且 `acIndexes.TryGetValue(scheme, out v)`：`PowerWriteACValueIndex(NULL, &scheme, &subgroup, &setting, v)`，返回非 0 → `throw new Win32Exception()`。`saveDCIndex` 同理。
- `Save()`：`Dirty=false`；`foreach scheme in Program.EnumeratePowerSchemes(): scheme.SaveSetting(this)`；`foreach overlay in Program.EnumeratePowerOverlays(): overlay.SaveSetting(this)`；`changedSchemes.Clear()`。
  - `PowerScheme.SaveSetting`：先 `saveACIndex(Id)`；若 `Program.PowerPlatformRole == PlatformRoleMobile(2)` 再 `saveDCIndex(Id)`。
  - → **在台式机（role ≠ 2 且配置未设 dc=true）上只写 AC，DC 的改动永远不会落盘**（虽然 UI 上也隐藏了 DC 列）。
- `ClearCache()`：`Dirty=false`；清空 `dcIndexes`、`acIndexes`、`changedSchemes`。
- `get_ValueMax/Min/Increment`、`get_Units`、`get_PossibleValues`、`get_Guid`、`get_Subgroup`、`get_Setting`、`get_Description`、`get_Initialized`、`get_Dirty`、`get_IsRanged` 为普通 getter；`set_Subgroup/set_Initialized/set_Dirty/set_IsRanged/set_PossibleValues/set_Units` 为 private setter（仅内部/反序列化用）。

### 5.8 注册表路径

- `GetRegistryPath()`：
  - 若 `SubgroupGuid != NO_SUBGROUP_GUID`：`HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{Subgroup:D}\{Setting:D}`
  - 否则：`HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{Setting:D}`（GUID 格式化为 `"D"`，小写带连字符）
- `GetSubgroupRegistryPath()`：`SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{Subgroup:D}`（不带 HKLM 前缀，用于 `Registry.LocalMachine.OpenSubKey`）。

### 5.9 `GetStringValue(PowerScheme scheme)`（未被 UI 调用，Observed）

- ranged：`role==Mobile` → `(AC: {ac} {Units}) (DC: {dc} {Units})`；否则 `(AC: {ac} {Units})`（`ac` 为 `GetAcIndex` 的装箱值）。
- 枚举型：`role==Mobile` → `(AC: {GetValueDesriptionByIndex(ac).Name}) (DC: {…dc…})`；否则 `(AC: {…})`。

### 5.10 `ToString()`（主窗体底部文本区显示的全部内容）

固定结构（`StringBuilder(500)`，`AppendLine` 为 `\r\n`）：
```
Setting:
  {Setting}

Description:
  {Description}

Subgroup:
  {Subgroup}

```
然后二选一：
- `IsRanged == true`：
  ```
  Range, Units:
    {ValueMin} .. {ValueMax} {Units}
  ```
- 否则：
  ```
  Possible values (index - hexadecimal or string value - friendly name - descr):
    {Join("\r\n  ", PossibleValues.Select(ToString))}
  ```
然后空行 +：
```
Subgroup / Setting GUIDs:
  {SubgroupGuid} / {SettingGuid}

```
再枚举 `Program.EnumeratePowerSchemes()` 的每个 scheme，收集默认值表：
- `PowerReadACDefaultIndex(NULL, &scheme.Id, &subgroup, &setting, &acDefault)`；若返回非 0 → **跳过该 scheme**（继续下一个）；
- `PowerReadDCDefaultIndex(..., &dcDefault)`；非 0 也跳过；
- 记录 `scheme.Name`；AC 显示值：ranged → `acDefault.ToString()`，否则 `GetValueDesriptionByIndex((int)acDefault).Name`；role==Mobile 时同理记 DC。
若收集到任意行，追加：
```
Default value for schemes:
  {名称左侧空格补齐} {名称}:  AC={AC值}{（Mobile 时）AC值右侧空格补齐}  |  DC={DC值}
```
（`名称`/`AC值` 用 `new string(' ', maxLen - len) + value` 右对齐；`AC` 前有 2 个空格缩进。）

最后：若 `SettingGuid == powerPlanTypeGuid` **且** `Program.AnyPowerOverlays()`，追加空行和以下英文长说明（逐行，完整原文见 §12.4）：
- `-------------- This setting can toggle on/off power slider UI - i.e. power overlays - for power schemes. --------------`
- `Power overlays allow to engage your customized power settings only when the power slider is in a particular position.`
- `The Windows power slider is available for AMD and Intel platforms running Windows 10, build 1709 and newer builds of Windows.`
- `The slider will appear on a device only when the Balanced power plan, or any plan that is derived from Balanced, is selected.`
- `Devices that have the High Performance, Power Saver, or any "OEM Recommended" power plans will not be disturbed during the`
- `Windows upgrade process. If a user upgrades from a version of Windows that does not support the slider, to a version that does,`
- `there will be no change to their High Performance, Power Saver, or "OEM Recommended" power plan. These users will not see the`
- `slider UI, and they can still configure their power plans in the same way they could before upgrading.`
- （空行）
- `Customers can choose one of four slider modes - i.e. power overlays:`
- `  Battery Saver - helps conserve power when the system is not connected to a power source. When battery saver is on, some Windows`
- `                  features are disabled, throttled, or behave differently. Screen brightness is also reduced. Available only on DC.`
- `  Better Battery - delivers longer battery life than the default settings on previous versions of Windows. In some cases, users will`
- `                   see this mode labeled Recommended, rather than Better Battery, in their slider UI. Available on both AC and DC. `
- `  Better Performance - default slider mode that slightly favors performance over battery life and is appropriate for users who want`
- `                       to tradeoff power for better performance of their apps. Available on both AC and DC.`
- `  Best Performance - favors performance over power and is targeted at users who want to tradeoff power for performance and`
- `                     responsiveness. Available on both AC and DC.`

> 风险点：`GetValueDesriptionByIndex(index)` 用 `PossibleValues.Where(d => d.Index == index).First()`；只要某方案的当前/默认索引在 `PossibleValues` 中不存在（系统升级/导入异常值/隐藏子组设置常见），`ToString()` 就会抛 `InvalidOperationException`，进而在 `RowEnter` 中让 UI 报错（Observed；未捕获）。

### 5.11 `GetAddPossibleValueDialog()` 与 `AddPossibleValue(int index, byte[] bytes)`

- `GetAddPossibleValueDialog()`：按 `SettingGuid` 匹配 4 个异核 GUID → `new HeteroCpuThresholdAddPossibleValueForm(this) { Text = "HeteroDecreaseThresholdClass1" / "HeteroIncreaseThresholdClass1" / "HeteroDecreaseThresholdClass2" / "HeteroIncreaseThresholdClass2" }`；否则 `null`。
- `AddPossibleValue(index, bytes)`（仅在 `PossibleValues.Any()` 时生效）：
  1. `rc = PowerCreatePossibleSetting(NULL, &subgroup, &setting, (uint)index)`；非 0 → 直接返回（不添加）。
  2. 生成友好名：`string.Format("({0}) {1}", index, Join("", bytes.Select(b => b.ToString("X2"))))`（如 `(3) 64746464`）；
  3. `PowerWritePossibleFriendlyName(NULL, &subgroup, &setting, index, name, name.Length)`（忽略 rc）；
  4. 取 `first = PossibleValues.First()`；新建 `PwrPossibleValue("", "", index, this)`，复制 `RegType`、`RawLength`，`RawValue = Marshal.AllocHGlobal(RawLength)`，`RawBytes = bytes`（会触发 `UpdateValue` + `PowerWritePossibleValue` 写值）；
  5. 加入 `PossibleValues`。

---

## 6. `PwrPossibleValue` 完整契约（Observed）

- 字段：`IntPtr rawValue`（初始 `IntPtr.Zero`）、`Setting`(只读)、`Index`(只读)、`Name`(可 set)、`Descr`(只读)、`Value`(可 set)、`RegType`(可 set)、`RawLength`(可 set)、`RawValue`(get/set)、`RawBytes`(get/set)、`PropertyChanged` 事件（默认订阅空 lambda）。
- 构造：`PwrPossibleValue(string name, string descr, int idx, PwrSetting setting)` → 设 Name/Descr/Index/Setting。
- `set_RawValue(IntPtr)`：写字段后调用 `UpdateValue()`。

### 6.1 `UpdateValue()`（格式化 `Value` 并按需改名）

`switch (RegType - 1)`：

| RegType | 输出 `Value` |
|---|---|
| `REG_SZ(1)` / `REG_EXPAND_SZ(2)` / `REG_LINK(6)` | `Marshal.PtrToStringUni(rawValue)` |
| `REG_BINARY(3)` | `RawBytes` 每字节 `X2`，**空格分隔**（如 `01 00 00 00`） |
| `REG_DWORD(4)` | `Marshal.ReadInt32(rawValue).ToString("X8")`（如 `00000001`） |
| `REG_DWORD_BIG_ENDIAN(5)` | 取 `RawBytes`（该函数对 type 5 已做字节反转）再 `Reverse()`，每字节 `X2` **无分隔拼接** |
| `REG_MULTI_SZ(7)` | 从 `rawValue` 起按 UTF-16 NUL 分隔读多字符串，`+` 连接（指针每次 += `字符串.Length + 1`；遇空串停止） |
| `REG_QWORD(11)` | `Marshal.ReadInt64(rawValue).ToString("X16")` |
| `8/9/10` 及其它 | 不修改 `Value` |

最后：若 `Setting.SettingGuid` 是 4 个异核阈值 GUID 之一：`Name = string.Join(",", RawBytes)`（逗号分隔十进制字节）并 `Notify("Name")`；总是 `Notify("Value")`。`Notify` 对 `PropertyChanged` 做 null 检查后触发。

### 6.2 `RawBytes` getter / setter

- 支持的类型只有 **`3 (BINARY)、4 (DWORD)、5 (DWORD_BIG_ENDIAN)、11 (QWORD)`**（条件 `(type-3) <= 1 || type==5 || type==11`）；其它类型：
  - getter 返回 `null`；
  - setter 仍先做长度校验、然后不做任何字节拷贝，直接 `UpdateValue()` 并调用 `PowerWritePossibleValue(...)` 写回旧缓冲区。
- **getter**：分配 `new byte[RawLength]`；type 5：`dest[len-i] = ReadByte(src, i-1)`（i=1..len，即反转）；其它：`dest[i] = ReadByte(src, i)`。
- **setter**：
  - 若 `value.Length != RawLength` → `throw new InvalidOperationException()`（无消息）；
  - type 5：`WriteByte(dst, i-1, value[len-i])`（反转写）；其它：顺序 `WriteByte`；
  - `UpdateValue()`；
  - `PowerWritePossibleValue(NULL, &subgroup, &setting, RegType, Index, rawValue, RawLength)`（忽略 rc）。

### 6.3 `ToString()`

- 若 `RegType` ∈ {`REG_SZ(1)`、`REG_EXPAND_SZ(2)`、`REG_MULTI_SZ(7)`、`REG_LINK(6)`}：`"{Index} - '{Value}' - {Name} - {Descr}"`
- 否则：`"{Index} - {Value} - {Name} - {Descr}"`

---

## 7. `PowerScheme` / `PowerOverlay` / `PowerProfile`（Observed）

- `PowerScheme`：public 字段 `Guid Id`、`string Name`、`string Description`；virtual `SchemeTypes Type => scheme(0)`。
  - `object GetAcIndex(PwrSetting setting)`：`v = setting.getACIndex(Id)`；`IsRanged ? (object)(uint)v : (object)(int)v`（`uint` 装箱 / `Convert.ToInt32` 装箱）。
  - `GetDcIndex` 同理（`getDCIndex`）。
  - `SetAcIndex(setting, idx)`：`setting.setACIndex(Id, Convert.ToUInt32(idx))`；`SetDcIndex` 同理。
  - `SaveSetting(setting)`：`setting.saveACIndex(Id)`；若 `Program.PowerPlatformRole == PlatformRoleMobile(2)` 再 `setting.saveDCIndex(Id)`。
- `PowerOverlay : PowerScheme`：`Type => overlay(1)`；无额外成员。
- `PowerProfile : PowerScheme`：`Type => profile(2)`；无额外成员，**从未实例化**（`SchemeTypes.profile` 亦未被使用）。

---

## 8. 导出 / 导入 XML 与批处理脚本格式（Observed）

### 8.1 `ExportSettings(fileName, settings)`

- 结构（XDocument → `Save(fileName)`；默认带 XML 声明与缩进，**Inferred** 为标准 `XDocument.Save` 行为）：
```xml
<?xml version="1.0" encoding="utf-8"?>
<root>
  <subgroup guid="aaaaaaaa-...-D 格式小写连字符">
    <setting guid="bbbb...-D" name="电源设置友好名">
      <acindex scheme="方案或覆盖层 GUID-D" value="AC索引" />
      <acindex scheme="..." value="..." />
      ...
      <dcindex scheme="..." value="DC索引" />
      ...
    </setting>
    ...
  </subgroup>
  ...
</root>
```
- 细节：
  - `settings` 按 `SubgroupGuid` 分组（`GroupBy(s => s.SubgroupGuid)`）；
  - `schemes = EnumeratePowerSchemes().Concat(EnumeratePowerOverlays())`（**方案 + 覆盖层都写出**）；
  - 每个设置元素属性：`guid`（`SettingGuid:"D"`）、`name`（`Setting` 友好名）；
  - 子元素：对 `schemes` 每个元素依次一个 `<acindex scheme="{Id:D}" value="{GetAcIndex}" />`，再依次一个 `<dcindex scheme="{Id:D}" value="{GetDcIndex}" />`；
  - `value` 是 `GetAcIndex/GetDcIndex` 的装箱值（ranged 为 `UInt32`，非 ranged 为 `Int32`），序列化为十进制数字字符串；
  - 不导出隐藏属性、范围/可能值定义、默认索引。

### 8.2 `ImportSettings(fileName)`

1. `XDocument.Load(fileName).Root.Elements("subgroup")`；
2. 每个 `subgroup`：读 `guid` 属性，`string.IsNullOrWhiteSpace` 或 `Guid.TryParse` 失败 → 跳过；
3. 其下 `Elements("setting")`：读 `guid` 属性并 `Guid.TryParse`，失败跳过；
4. 其下 `Elements("acindex")`：读 `scheme`（Guid）与 `value`（`uint.TryParse`），均合法 → `PowerWriteACValueIndex(NULL, ref scheme, ref subgroup, ref setting, value)`（**忽略返回码**）；`dcindex` 同理调 `PowerWriteDCValueIndex`；
5. 全部完成后：`ReApplyActiveScheme(); ReApplyActiveOverlay();`。
- 不校验 subgroup/setting/scheme 是否属于当前系统；不检查写入失败；解析异常向外抛（由 `btnImport_Click` 捕获后弹 `MessageBox`）。

### 8.3 批处理脚本（`WriteToBatchFile` / `SaveSettingsAsSctipt`）

仅对 `Dirty == true` 的设置输出：
```
rem {Subgroup}\{Setting}
powercfg /setacvalueindex {schemeGuid} {subgroupGuid} {settingGuid} {acIndex}
powercfg /setdcvalueindex {schemeGuid} {subgroupGuid} {settingGuid} {dcIndex}   <- 仅 PowerPlatformRole==Mobile 且 dcIndexes 有值
```
- `changedSchemes` 中每个 scheme：若 `acIndexes` 有该 scheme 输出 AC 行；若 role==Mobile 且 `dcIndexes` 有则输出 DC 行。
- 全部设置后追加：
```
rem To apply changes
powercfg /setactive SCHEME_CURRENT
```
- 文件用 `new StreamWriter(fileName, false)` 写入（.NET Framework 默认 UTF-8 无 BOM，**Inferred**；换行为 `\r\n`）。
- **重要缺陷（Observed）**：`btnApply_Click` 调用 `Save()`，而 `Save()` 会 `Dirty=false` 并 `changedSchemes.Clear()`；同时 Apply 后两个按钮都被禁用。因此“Save changed settings as script...”**只能在未点 Apply 之前**导出改动，Apply 之后就再也导不出（重写时应单独保留 pending-changes 集合或让脚本导出不依赖 Dirty/清空状态）。

---

## 9. `Form1` 界面与事件（Observed）

### 9.1 窗体与控件树

- 窗体：`Text="PowerSettingsExplorer"`，`ClientSize=1004×828`，`WindowState=Maximized`，`ShowIcon=false`，`DoubleBuffered=true`，`AutoScaleMode=Font`（`AutoScaleDimensions=6×13`），`SizeGripStyle` 启用，`IsMdiContainer=false`。
- `splitContainer1`（`Dock=Fill`，`Orientation=Vertical`，`BorderStyle=FixedSingle`，`SplitterDistance=633`，`SplitterWidth=6`，`Panel2MinSize=200`）
  - **Panel1** → `splitContainer2`
  - **Panel2** → `toolStrip2`（`Dock=Top`，`GripStyle=Hidden`）+ `tabSchemes`（`Dock=Fill`）
    - `tabPageSchemes`（`Text="power schemes"`）→ `gridValues`
    - `tabPageOverlays`（`Text="power overlays (the steps of power slider)"`）→ `gridValuesOverlays`
- `splitContainer2`（`Dock=Fill`，`Orientation=Horizontal`，`SplitterDistance=606`，`SplitterWidth=6`，`Panel2MinSize=200`）
  - **Panel1**（`AutoScroll=true`）→ `gridSettings`（`GrouppingDataGridView`，`Dock=Fill`）
  - **Panel2** → `lblDescriptions`（`TextBox`，`Dock=Fill`，`Multiline=true`，`ReadOnly=true`，`AcceptsReturn=true`，`AcceptsTab=true`，`Font=Consolas 8.25pt`，初始 `Text="setting"`）+ `toolStrip1`（`Dock=Top`，`GripStyle=Hidden`）
    - `toolStrip1`：`btnAddPossibleValue`（`Text="Edit possible values..."`，`ToolTipText="Add possible value to power setting"`，图片 `btnAddPossibleValue.Image`）

**`toolStrip2` 项目（顺序）**：`btnApply`（`Apply`，初始 `Enabled=false`）· sep · `btnExport`（`Export...`）· sep3 · `btnImport`（`Import...`）· sep4 · `btnUnhideAll`（`Unhide all`）· sep5 · `btnSaveScript`（`Save changed settings as script...`，初始 `Enabled=false`）。
> 设计器把按钮的 `DisplayStyle` 设为 `Image`（16×16 图片，AutoToolTip 大多 false，ToolTipText 多数未设）；9 张工具栏图片在资源里是**同一张 16×16 PNG**（SHA-256 前缀 `8b104f9683229aae…`，609 字节）。即原程序工具栏基本是“同图标无文字”的占位风格（Observed from resources/IL；重写时应改为正常文字/图标+提示）。

**`gridSettings`（主设置表）**：
- `AllowUserToAddRows=false`、`AllowUserToDeleteRows=false`、`MultiSelect=false`、`SelectionMode=CellSelect(0)`、`EditMode=EditOnEnter(0)`、`ClipboardCopyMode=EnableWithoutHeaderText(2)`、`AutoSizeRowsMode` 开启、`EnableHeadersVisualStyles=false`、`RowHeadersWidthSizeMode=DisableResizing(3)`、`ColumnHeadersHeightSizeMode=DisableResizing(2)`、`Dock=Fill`；`AutoGenerateColumns=false`（构造函数里设置）。
- 列（`Columns` 顺序）：
  1. `clmnGroup`：`DataPropertyName="Subgroup"`，`HeaderText="subgroup"`，`ReadOnly=true`，`Width=65`（分组列）
  2. `clmnSetting`：`DataPropertyName="Setting"`，`HeaderText="setting"`，`ReadOnly=true`，`Width=51`（实际随内容自动大小，见 IL：`AutoSizeMode=AllCells`）
  3. `clmnHidden`：`DataGridViewCheckBoxColumn`，`DataPropertyName="Hidden"`，`HeaderText="hidden"`，`Width=51`（可编辑）
  4. `clmnDescription`：`DataPropertyName="Guid"`，`HeaderText="guid"`，`ReadOnly=true`，`Width=37`，`Font=Consolas 8.25pt`，`WrapMode=true`（显示 `PwrSetting.Guid` 即 SettingGuid）
- 事件接线：`CellBeginEdit`、`CellFormatting`、`CurrentCellChanged`、`CurrentCellDirtyStateChanged`、`DataError`、`RowEnter`、`DoubleClick`、`KeyUp`。

**`gridValues` / `gridValuesOverlays`（右侧方案表/覆盖层表）**：
- 列：`clmnCurScheme`(checkbox，`HeaderText="active"`，仅 `gridValues` 有区别？覆盖层网格同样有该列但似乎未用/隐藏；见 IL 列定义) → `clmnSchemeGuid`/`clmnOverlayGuid`（"scheme guid"/"overlay guid"）→ `clmnScheme`/`clmnOverlay`（"scheme name"/"overlay name"）→ `clmnSchemeRangeValueAC`/`clmnOverlayRangeValueAC`（"AC value"，`DataGridViewNumericUpDownColumn`）→ `…RangeValueDC`（"DC value"）→ `…EnumValueAC`（"AC value"，`DataGridViewComboBoxColumn`，`DisplayStyle=Nothing`? 实为 DropDownButton）→ `…EnumValueDC`（"DC value"）。
- 网格设置：`AllowUserToAddRows=false`、`AllowUserToDeleteRows=false`、`AllowUserToResizeRows=false`、`AutoSizeColumnsMode` 设定、`SelectionMode=FullRowSelect(1)`、`MultiSelect=false`、`Dock=Fill`、`EditMode` 默认。
- 两个网格的事件：`CellEndEdit`、`CurrentCellDirtyStateChanged`、`DoubleClick` 都接到同一组 handler（`gridValues_*`）。

**对话框**：
| 字段 | 类型 | 关键属性 |
|---|---|---|
| `importFileDialog` | `OpenFileDialog` | `DefaultExt="xml"`，`Filter="xml-files|*.xml|All files|*.*"`，`Title="Choos file to load settings from"`（原文拼写） |
| `exportFileDialog` | `SaveFileDialog` | `DefaultExt="xml"`，同 Filter，`Title="Choose file to save settings to"` |
| `saveAsScriptFileDialog` | `SaveFileDialog` | `DefaultExt="bat"`，`Filter="bat-files|*.bat|All files|*.*"`，`Title="Choose file to save changed settings to"` |

**未挂载到任何网格的“模板列”字段**（`dataGridViewTextBoxColumn1..4`、`dataGridViewNumericUpDownColumn1..2`，HeaderText 分别为 group/setting/description/schemes/AC value/DC value）：在 `InitializeComponent` 中创建并设置属性，但**从未加入任何 DataGridView.Columns**（设计器残留，Observed）。重写时忽略。

### 9.2 事件/方法行为清单（29 个方法）

| 方法 | 触发 | 行为（Observed） |
|---|---|---|
| `.ctor` | 启动 | 初始化 `lstSettings`(BindingList)、`initSettings`(BlockingCollection)、`selectedRowIndex=-1`；`InitializeComponent()`；`gridSettings.AutoGenerateColumns=false` |
| `Form1_Load` | 窗体加载 | 见 §9.3 |
| `gridSettings_CurrentCellDirtyStateChanged` | 单元格进入 dirty | 若 `IsCurrentCellDirty` → `CommitEdit(512)`（立即提交复选框改动等） |
| `gridSettings_DataError` | 绑定/提交异常 | 若 `Context == 512` 且异常非空 → 把异常消息写到该行 `clmnSetting` 单元的 `ErrorText`，并 `e.ThrowException=false` |
| `gridSettings_CellBeginEdit` | 开始编辑 | 清空该行 `clmnSetting` 的 `ErrorText` |
| `gridSettings_DoubleClick` | 双击主表任意处 | 取当前行 `PwrSetting`；若存在：在 `HKCU\Software\Microsoft\Windows\CurrentVersion\Applets\Regedit`（不存在时先在 `Applets` 下建 `Regedit`）写 `Lastkey = setting.GetRegistryPath()`；启动 `regedit.exe`（`UseShellExecute=false`）；异常 → MessageBox `"Error"` |
| `gridSettings_RowEnter` | 选中行变化 | 若 `rowIndex < lstSettings.Count`：`selectedRowIndex=rowIndex`；`s=lstSettings[row]`；`lblDescriptions.Text = s.ToString()`；`btnAddPossibleValue.Enabled = s.CanAddPossibleValues`；若 `!s.Initialized` → 隐藏 AC/DC 的 range/enum 共 8 列（4 个别名×2 网格）并 return；否则 `PopulateSettingValues(s, gridValues, ...)`；若 `AnyPowerOverlays()` 再填充 `gridValuesOverlays` |
| `PopulateSettingValues(setting, grid, rangeAC, rangeDC, enumAC, enumDC)` | 行选中/切换设置 | `grid.Tag=setting`；若有行，`Rows[0].Cells[0].Selected=true`；遍历所有行/可编辑非 `clmnCurScheme` 单元：`ErrorText=""`、`Value=null`；设置列可见性：`enumAC.Visible = !IsRanged`；`enumDC.Visible = (role==Mobile && !IsRanged)`；`rangeAC.Visible = IsRanged`；`rangeDC.Visible = (role==Mobile && IsRanged)`；ranged → `rangeAC.SetParameters(min,max,inc)` + `SetColumnAC`，若 `rangeDC.Visible` → `SetParameters` + `SetColumnDC`；非 ranged → `enumAC.DataSource=PossibleValues; ValueMember="Index"; DisplayMember="Name"` + `SetColumnAC`；若 `enumDC.Visible` 同理 + `SetColumnDC` |
| `SetColumnAC/DC` | 填值 | 遍历 `grid.Rows`，跳过不可见行；`scheme=(PowerScheme)row.Tag`；`cell=row.Cells[column.Name]`；`cell.Value = scheme.GetAcIndex(setting)` / `GetDcIndex`；单行失败 catch 跳过 |
| `gridSettings_CurrentCellChanged` | 当前单元变化 | 若 `toolStripSearch` 可见：把旧聚焦列头恢复默认样式，记录新 `focusedColumn` 并套用高亮样式（`focusedColumnHeaderStyle`） |
| `gridSettings_KeyUp` | 主表按键 | `Ctrl+F` → `ToggleSearchToolStrip()` |
| `ToggleSearchToolStrip` | Ctrl+F / 隐藏按钮 | 首次：创建 `toolStripSearch`（`ToolStripTextBox searchEdit` 400×25、AcceptsReturn/Tab=false、CharacterCasing=Normal、HideSelection=true、MaxLength=32000、KeyUp 同上；`ToolStripButton` 以 `new ToolStripButton("next"|"prev"|"hide")` 创建，`AutoSize=true`、`AutoToolTip=false`、`DisplayStyle=Image(1)` 但未设置任何 Image（原版 Observed；实际可能显示为无文字小按钮/空白，属 UI 缺陷），加入 `splitContainer1.Panel1`，`Dock=Top`、`GripStyle=Hidden`、`LayoutStyle=HorizontalStackWithOverflow`、`Location=(0,74)`、`Size=1041×25`、`TabIndex=2`、`Visible=true`，聚焦 `searchEdit`。后续：切换 `Visible`；显示时记录 `focusedColumn` 并高亮、聚焦输入框；隐藏时聚焦主表、恢复列头样式、`focusedColumn=null` |
| `btnSearchNext_Click` | 搜索下一个 | 聚焦输入框；文本为空白 → return；`pattern=searchEdit.Text`；从 `CurrentCell.RowIndex+1` 向下遍历**当前列**：`Regex.IsMatch(Convert.ToString(cell.Value) ?? "", pattern, RegexOptions.IgnoreCase=1)` 命中 → `gridSettings.CurrentCell = cell`；无命中不循环 |
| `btnSearchPrev_Click` | 搜索上一个 | 同上，从 `RowIndex-1` 向上遍历至 0 |
| `btnSearchHide_Click` | 隐藏搜索条 | `ToggleSearchToolStrip()` |
| `btnApply_Click` | 应用 | 聚焦主表；`btnApply.Enabled = btnSaveScript.Enabled = false`；遍历 `lstSettings` 中 `Dirty` 者调用 `Save()`；`ReApplyActiveScheme(); ReApplyActiveOverlay(); gridSettings.Refresh()`（无异常捕获，保存失败会抛到 UI 线程） |
| `gridValues_CurrentCellDirtyStateChanged` | 右侧网格 dirty | `grid = sender as DataGridView`；若 dirty：当前单元是 `DataGridViewComboBoxCell` → 清 `ErrorText` 并 return（不提交？由正常编辑流程处理）；是 `DataGridViewNumericUpDownCell` → 清 `ErrorText` 并 return；若所属列是 `clmnCurScheme`：`s=row.Tag`；若 `s.Id == activeSchemeGuid` → `CancelEdit()` return；`CommitEdit(512)`；把所有 `Id==activeSchemeGuid` 的行的 `clmnCurScheme` 置 false；最后 `Program.SetActiveScheme(s.Id)` |
| `gridValues_CellEndEdit` | 右侧网格编辑结束 | `grid = sender as DataGridView`；`setting = grid.Tag as PwrSetting`（null → return）；`col = Columns[e.ColumnIndex]`；若 `col==clmnCurScheme` → return；`btnApply.Enabled = btnSaveScript.Enabled = true`；`scheme = (PowerScheme)Rows[e.RowIndex].Tag`；ranged：当前单元 `DataGridViewNumericUpDownCell` 且 `Value!=null`：`col.Name.EndsWith("AC")` → `scheme.SetAcIndex(setting, value)`；`EndsWith("DC")` → `SetDcIndex`；异常 → cell.ErrorText；非 ranged：当前单元 `DataGridViewComboBoxCell` 且 `Value!=null`：先 `Convert.ToInt32(value)` 校验，然后按列名 `AC`/`DC` 调 `SetAcIndex/SetDcIndex`；异常 → cell.ErrorText；最后 `gridSettings.InvalidateCell(clmnSetting.DisplayIndex, selectedRowIndex)`（刷新左侧 dirty 粗体显示） |
| `gridValues_DoubleClick` | 双击右侧行 | 若当前列为 `clmnScheme` 或 `clmnSchemeGuid`（overlay 网格同样接线）：`scheme = CurrentRow.Tag`；启动 `rundll32.exe "shell32.dll,Control_RunDLL PowerCfg.cpl @0,/editplan:{scheme.Id:D}"`（`UseShellExecute=false`）打开经典电源计划编辑器 |
| `btnImport_Click` | 导入 | 聚焦主表；OpenFileDialog OK 且文件名非空 → `Program.ImportSettings(file)`；遍历 `lstSettings` 调 `ClearCache()`；`gridSettings.Refresh()`；禁用 Apply/SaveScript；当前行索引为 0 时选中第 1 行第 0 格，否则第 0 行第 0 格；异常 → MessageBox |
| `btnExport_Click` | 导出 | 聚焦；SaveFileDialog OK → `Program.ExportSettings(file, lstSettings)`；异常 → MessageBox |
| `btnUnhideAll_Click` | 全部取消隐藏 | 聚焦；遍历 `lstSettings`，对 `Hidden==true` 的逐个 `setting.Hidden=false`（逐项写 HKLM；异常未捕获） |
| `btnSaveScript_Click` | 保存脚本 | SaveFileDialog OK → `Program.SaveSettingsAsSctipt(file, lstSettings)`；异常 → MessageBox；最后聚焦主表 |
| `gridSettings_CellFormatting` | 主表格式 | 若 `e.ColumnIndex == clmnSetting.DisplayIndex` 且对应设置 `Dirty` → `e.CellStyle.Font = dirtySettingFont`（粗体） |
| `splitContainer_SplitterMoved` | 拖动分割条 | `SplitContainer` 的 `Name` 作为 key，把 `SplitterDistance` 写入 `user.config` 的 appSettings 并 `Save`、`RefreshSection("appSettings")`；异常吞掉 |
| `btnAddPossibleValue_Click` | 编辑可能值 | `selectedRowIndex>=0`：`setting=lstSettings[idx]`；`dlg=setting.GetAddPossibleValueDialog()`；`ShowDialog(this)==OK` → `lblDescriptions.Text = setting.ToString()`；`gridValues.InvalidateColumn(enum AC 列)`；Mobile 时同时 invalidate DC 列；`AnyPowerOverlays()` 时 invalidate 覆盖层网格 AC/DC 列；异常吞掉 |
| `Dispose(bool)` | 释放 | 标准 `components?.Dispose()` + `base.Dispose` |
| `InitializeComponent` | 设计器生成 | 见 §9.1（2,293 行 IL） |

### 9.3 `Form1_Load` 流程

1. 配置 `appSettings` 非空时：
   - `BG`/`bg` → `KnownColor` 枚举解析成功 → `gridSettings.DefaultCellStyle.BackColor = Color.FromKnownColor(...)`；
   - `FG`/`fg` → `gridSettings.DefaultCellStyle.ForeColor = ...; gridSettings.GridColor = ...`。
2. `gridSettings.DataSource = lstSettings`；`focusedColumnHeaderStyle = ColumnHeadersDefaultCellStyle.Clone()`，其 `ForeColor=SelectionForeColor`、`BackColor=SelectionBackColor`；`dirtySettingFont = new Font(DefaultCellStyle.Font, FontStyle.Bold)`。
3. 遍历 `EnumeratePowerSchemes()`：为 `gridValues` 加行，`row.Tag=scheme`；`clmnScheme=Name` 且 `cell.ToolTipText=Description`；`clmnSchemeGuid=Id.ToString()`；若 `scheme.Id==activeSchemeGuid` → `clmnCurScheme=true`。
4. 遍历 `EnumeratePowerOverlays()`：为 `gridValuesOverlays` 加行，`Tag=overlay`、`clmnOverlay=Name` + tooltip、`clmnOverlayGuid=Id.ToString()`。
5. 若 `AnyPowerOverlays()==false`：`tabSchemes.TabPages.Remove(tabPageOverlays)`（隐藏覆盖层页签）。
6. 流式取 `EnumeratePowerSettings(ref task)`：每项调用 `Init()`；`lstSettings.Add(setting)`；若 `setting.SettingGuid==powerPlanTypeGuid` → `tabPageOverlays.ToolTipText = "The power slider is enabled only for power schemes with personality \"Balanced\".\nLook for details in setting \"" + setting.Setting + "\"."`；最后 `task.Wait()`。
7. 异常：`AggregateException` → MessageBox `Join("\n", ex.InnerExceptions.Select(e=>e.Message))`，标题 `"Error"`，图标 `Error`；普通 `Exception` 同理。
8. 若 `appSettings` 非空：按 `splitContainer1.Name`、`splitContainer2.Name` 查 int，分别设置 `SplitterDistance`；然后挂接两个 `SplitterMoved` 事件（注意：只有在 `appSettings != null` 时才挂事件；`appSettings` 在无 `<appSettings>` 节时仍非 null，因此通常都会挂上）。

---

## 10. `HeteroCpuThresholdAddPossibleValueForm`（Observed）

- 用途：编辑 4 个异核调度阈值设置（`hetero*ThresholdClass*`）的 `PossibleValues`；每个可能值原始数据固定 4 字节（`RawLength` 应为 4；`core1..core4` 每字节代表一个阈值）。
- 布局：`ClientSize=301×237`，`ControlBox=false`，`ShowIcon=false`，`ShowInTaskbar=false`，`SizeGripStyle` 启用，`StartPosition=Manual`（4），`Text="HeteroCpuThreshold"`；`toolStrip1`（Dock=Top，按钮 `btnAddNew` "Add new"、`btnCancel` "Cancel"、`btnOk` "OK"，各带 16×16 图片且 `ImageScalingSize` 等设计器值） + `gvValues`（Dock=Fill；列：`clmnIndex` 文本列 "index" 只读、`clmnCore1` "core1"、`clmnCore2` "core2"、`clmnCore3` "core3"、`clmnCore4` "core4+"，均为 `DataGridViewNumericUpDownColumn`，宽约 48；`gvValues.CellEndEdit` → dirty 标记并启用 OK）。
- 构造函数：无参 `new` 调 `InitializeComponent`；`HeteroCpuThresholdAddPossibleValueForm(PwrSetting setting)` 保存 setting。
- `Load`：四个数值列 `SetParameters(0, 100, 1)`；遍历 `setting.PossibleValues.OrderByDescending(v => v.Index)`：加一行，`cell0 = v.Index`，`cell1..4 = v.RawBytes[0..3]`（越界不检查，Observed：直接 `byte[]` 下标访问）。
- `btnAddNew_Click`：`minIndex = GetMinimumIndex()`（各行 cell0 的 `Convert.ToInt32` 最小值，空表返回 `int.MaxValue`）；若 `minIndex <= 0` 直接 return；加一行：`cell0 = minIndex - 1`；`cell1..4` 来自静态数组 `{0x32,0x3c,0x46,0x50}`（十进制 50/60/70/80；Observed bytes，语义 Inferred 为默认四核阈值）；把新行号加入 `dirtyRows`；启用 `btnOk`。
- `gvValues_CellEndEdit`：把行号加入 `dirtyRows`；启用 `btnOk`。
- `btnCancel_Click`：`DialogResult = Cancel`。
- `btnOk_Click`：仅处理 `dirtyRows` 中的行：构造 `byte[4]`（`Convert.ToByte(cell1..4.Value)`）；`index=Convert.ToInt32(cell0.Value)`；在 `setting.PossibleValues` 中找 `Index==index` 的项 → 存在则 `pv.RawBytes = bytes`（会 `UpdateValue` 并把值写回 `PowerWritePossibleValue`）；否则 `setting.AddPossibleValue(index, bytes)`（内部走 `PowerCreatePossibleSetting` + `PowerWritePossibleFriendlyName` + 写值 + 加列表）；最后 `DialogResult = OK`。
- `GetMinimumIndex()`：遍历行取最小 `index`（`int.MaxValue` 作为初值）。

---

## 11. 第三方/模板控件类（Observed）

### 11.1 `DataGridViewNumericUpDownCell` / `...Column` / `...EditingControl`

这是经典 Microsoft WinForms “DataGridViewNumericUpDownColumn” 示例代码（命名空间被改为 `PowerSettings`），实现表格中的十进制数字输入：

- **Cell 字段**：`anyRight` / `anyCenter`（静态 `DataGridViewContentAlignment`）、`DATAGRIDVIEWNUMERICUPDOWNCELL_defaultRenderingBitmapWidth=100`、`...Height=22`、`defaultDecimalPlaces=0`、`defaultIncrement=0`（`DecimalConstantAttribute` 0）、`defaultMaximum=100`、`defaultMinimum=0`、`defaultThousandsSeparator=false`、`defaultEditType=typeof(DataGridViewNumericUpDownEditingControl)`、`defaultValueType=typeof(decimal)`、线程静态 `renderingBitmap`（`Bitmap(100,22)`）与 `paintingNumericUpDown`（`NumericUpDown`）、实例字段 `decimalPlaces`、`increment`、`minimum`、`maximum`、`thousandsSeparator`。
- **Cell 属性**：`DecimalPlaces`（0..99，默认 0；越界抛 ArgumentOutOfRangeException「The DecimalPlaces property cannot be smaller than 0 or larger than 99.」）、`Increment`（≥0，默认 0；负数抛「The Increment property cannot be smaller than 0.」）、`Maximum`（默认 100）、`Minimum`（默认 0）、`ThousandsSeparator`（默认 false）、`EditType => DataGridViewNumericUpDownEditingControl`、`ValueType => typeof(decimal)`、只读 `EditingNumericUpDown`。
- **Cell 关键方法**：`Clone`、`Constrain(value)`（夹到 [min,max]）、`DetachEditingControl`、`GetAdjustedEditingControlBounds`、`GetErrorIconBounds`、`GetFormattedValue`（有千分位用 `"N"` + `DecimalPlaces`，否则 `"F"` + `DecimalPlaces`）、`GetPreferredSize`、`InitializeEditingControl`（创建编辑控件、同步 DecimalPlaces/Increment/Maximum/Minimum/ThousandsSeparator/Value）、`KeyEntersEditMode`（`VkKeyScan(e.KeyCode) != -1` 等）、`OnCommonChange`（Set 属性时通知 DataGridView）、`OwnsEditingNumericUpDown`、`Paint`（自行绘制 100×22 位图 + 文本 + 错误图标 + 聚焦框；处理对齐、错误文本、只读/选中状态）、`PositionEditingControl`、`SetDecimalPlaces/SetIncrement/SetMaximum/SetMinimum/SetThousandsSeparator/SetParameters(rowIndex, minimum, maximum, increment)`（更新实例字段、把现有值夹到新范围并 `SetValue`、同步正在编辑的 `NumericUpDown`）、`ToString`（`DataGridViewNumericUpDownCell { ColumnIndex=.., RowIndex=.. }`）、`TranslateAlignment`（static：`Cell`→`HorizontalAlignment` 左/右/中）。
- **Column 字段/属性**：内部自动属性 `DecimalPlaces`(=0)、`Increment`(=0)、`Maximum`(=100)、`Minimum`(=0)、`ThousandsSeparator`(=false)，都带 Category/Description/DefaultValue/RefreshProperties 特性，并转发到 `NumericUpDownCellTemplate`（`CellTemplate` 的强类型包装）；`ShouldSerializeX` 与默认值比较；`CellTemplate` setter 校验 null 或 `DataGridViewNumericUpDownCell` 否则抛 `InvalidCastException`（「Value provided for CellTemplate must be of type ...」）；`ToString`：`DataGridViewNumericUpDownColumn { Name=..., Index=... }`；`SetParameters(uint min, uint max, uint inc)`：写模板的 Minimum/Maximum/Increment（`decimal` 隐式转换 uint），若已绑定 DataGridView 则遍历所有行调用每个 cell 的 `SetParameters(rowIndex, min, max, inc)`（无 CellTemplate 时抛 `InvalidOperationException`）。
- **EditingControl**（继承 `NumericUpDown`，实现 `IDataGridViewEditingControl`）：字段 `dataGridView`、`rowIndex`、`valueChanged`、`onKeyPress` 等；属性：`EditingControlDataGridView`、`EditingControlFormattedValue`（`Value` / `Text`）、`EditingControlRowIndex`、`EditingControlValueChanged`、`EditingPanelCursor => Cursors.Default`、`RepositionEditingControlOnValueChange => false`；方法：`ApplyCellStyleToEditingControl`、`EditingControlWantsInputKey`、`GetEditingControlFormattedValue`、`PrepareEditingControlForEdit`（selectAll → SelectAll()）、`NotifyDataGridViewOfValueChange`（若未标记则置 true 并 `dataGridView.NotifyCurrentCellDirty(true)`）、`OnKeyPress`（若字符是当前区域数字格式的小数分隔符/千分位/负号且长度为 1 → Notify）、`OnValueChanged`（聚焦时 Notify）、`ProcessKeyEventArgs`（把按键消息 `SendMessage` 给内部 TextBox 并返回 true，否则 `base.ProcessKeyEventArgs`）。
- Rust 重写不需要移植该控件；用 iced/WinAtelier 的数值文本输入即可，但需保留数值范围/步进/小数位/千分位与“编辑后立即回写 Dirty”语义。

### 11.2 `GrouppingDataGridView`

- `OnCellPainting`：`RowIndex>=0` 时每格 `AdvancedBorderStyle.Bottom = Single`；列 0 且与上一行该列字符串相同（`string.Equals`）→ `Top = None`（不画上边框，形成合并视觉）；否则恢复默认上边框。
- `OnCellFormatting`：列 0 且与上一行值相同 → `e.Value = string.Empty; e.FormattingApplied = true`（重复分组名隐藏）。
- `IsTheSameValueAsAbove(rowIndex, columnIndex, value)`：`rowIndex<=0` → false；否则比较上一行同列 `cell.Value as string` 与 `value as string` 是否 `string.Equals`。
- 即：**仅对第一列（subgroup 列）做视觉分组**（同组后续行首列文字留空、无上边框）。

---

## 12. 资源、字符串与文案清点

### 12.1 资源（Observed）

- 3 个 `.resources`：
  1. `PowerSettings.Form1.resources`（5,206 字节，6 个条目，类型 `System.Drawing.Bitmap`）：`btnAddPossibleValue.Image`、`btnApply.Image`、`btnExport.Image`、`btnImport.Image`、`btnSaveScript.Image`、`btnUnhideAll.Image`
  2. `PowerSettings.HeteroCpuThresholdAddPossibleValueForm.resources`（2,721 字节，3 个条目）：`btnAddNew.Image`、`btnCancel.Image`、`btnOk.Image`
  3. `PowerSettings.Properties.Resources.resources`（180 字节，0 个条目）
- 9 个图像值均为 BinaryFormatter 序列化的 `Bitmap`，内嵌 PNG **16×16，609 字节，全部相同**（SHA-256 前缀 `8b104f9683229aae…`）。
- 未发现图标（`.ico`）、字符串表、独立图片或本地化卫星资源；窗体 `ShowIcon=false`。

### 12.2 用户字符串表

共 239 条（含首尾 4 条空串及多处重复）；完整逐条清单见附录 B（`userstrings.txt`）。

### 12.3 主要 UI/格式文案（按用途）

| 类别 | 文本 |
|---|---|
| 窗口/页签/列头 | `PowerSettingsExplorer`、`power schemes`、`power overlays (the steps of power slider)`、`subgroup`、`setting`、`hidden`、`guid`、`active`、`scheme guid`、`scheme name`、`overlay guid`、`overlay name`、`AC value`、`DC value` |
| 工具栏 | `Apply`、`Export...`、`Import...`、`Unhide all`、`Save changed settings as script...`、`Edit possible values...`（tooltip `Add possible value to power setting`） |
| 对话框 | 标题 `Choos file to load settings from` / `Choose file to save settings to` / `Choose file to save changed settings to`；过滤器 `xml-files|*.xml|All files|*.*` / `bat-files|*.bat|All files|*.*` |
| 异核对话框 | 标题 `HeteroCpuThreshold`；列 `index`/`core1`/`core2`/`core3`/`core4+`；按钮 `Add new`/`Cancel`/`OK`；设置名 `HeteroIncreaseThresholdClass1/Class2`、`HeteroDecreaseThresholdClass1/Class2` |
| 错误 | `Error`、`Value #{0}`、`-`、`none` |
| 注册表/命令 | `HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{0}\{1}`、`…\{0}`、`SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{0}`、`Attributes`、`Software\Microsoft\Windows\CurrentVersion\Applets\Regedit`、`Lastkey`、`regedit.exe`、`rundll32.exe`、`shell32.dll,Control_RunDLL PowerCfg.cpl @0,/editplan:`、`powercfg /setacvalueindex {0} {1} {2} {3}`、`powercfg /setdcvalueindex {0} {1} {2} {3}`、`powercfg /setactive SCHEME_CURRENT`、`rem `、`rem To apply changes` |
| XML | `root`、`subgroup`、`setting`、`guid`、`name`、`acindex`、`dcindex`、`scheme`、`value` |
| 配置/注册表值 | `BG`、`bg`、`FG`、`fg`、`dc`、`DC`、`ActiveOverlayAcPowerScheme`、`00000000-0000-0000-0000-000000000000`、`splitContainer1`、`splitContainer2` |
| 其它 | `Index`、`Name`、`Value`、`Description`、`Subgroup`、`Setting`、`Hidden`、`Guid`、`Attributes`、`X2`、`X8`、`X16`、`+`、`,`、空格、`CrLf 空格空格` 等 |

### 12.4 电源滑块（Power Overlays）长说明原文

见 §5.10 末尾 17 行；另 `tabPageOverlays.ToolTipText` 原文为：
`The power slider is enabled only for power schemes with personality "Balanced".\nLook for details in setting "{Setting}".`

---

## 13. 缺陷、边界与隐藏前提（全部为 Observed，除非注明）

1. **`ToString()` / `GetStringValue()` 可能崩**：`GetValueDesriptionByIndex` 用 `Where(...).First()`；当某方案的当前或默认 AC/DC 索引不在 `PossibleValues` 中时抛 `InvalidOperationException`。`RowEnter` 调用 `lblDescriptions.Text = setting.ToString()` 无 try/catch → 选中该类设置会抛异常到 WinForms 消息循环（可能弹未处理异常对话框，若 `Application.SetUnhandledExceptionMode` 未设置）。
2. **Apply 后无法导出脚本**：`Save()` 清空 `changedSchemes` 且 `Dirty=false`，同时 Apply 禁用了 `btnSaveScript`；批处理只能表示“当前未应用的改动”。
3. **`setACIndex/setDCIndex` 语义**：即便新值与缓存相同，也会把 scheme 加入 `changedSchemes`；但首次缓存未命中时 `TryGetValue` 返回 false → 认为值变化并置 `Dirty=true`（即使系统原值恰等于写入值），因此只要在 UI 中编辑过单元格就会被标脏（Inferred from IL 分支）。
4. **DC 仅 Mobile 生效**：`SaveSetting` 与 UI 可见性都依赖 `PowerPlatformRole == 2`（`PowerDeterminePlatformRole()` 返回 2 或 `app.config` 强制 `dc=true`）；在台式机上 DC 改动既不显示也不保存（除非配置覆盖）。覆盖层（overlay）网格虽也填 DC 列，同样受此限制。
5. **P/Invoke 声明参数命名误导**：`PowerReadValueMin/Max/Increment` 等声明的参数名写成 `SchemeGuid`，实际按 Win32 原型传入 `SubgroupGuid` + `SettingGuid`（顺序正确，仅命名错误）；`PowerEnumerate` 的 `Guid Buffer` 实为任意缓冲区（GUID/字符串）。重写时不要把参数名当语义。
6. **`PowerSettingPlatformRole` 缓存 0 值问题**：`PlatformRoleUnspecified=0` 使缓存条件 `if (_powerPlatformRole == 0)` 永远成立 → 每次都重新调用 `PowerDeterminePlatformRole()` 并读配置（Inferred）。
7. **`set_Hidden` 抛错不准确**：`PowerWriteSettingAttributes` 非 0 时 `throw new Win32Exception()` 用 `Marshal.GetLastWin32Error()`，而 powrprof API 直接返回错误码、未必设置 LastError → 异常消息可能是无关的“操作成功完成/旧错误”。
8. **取消隐藏写 HKLM**：`Hidden=false` 可能删除/修改 `HKLM\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\{subgroup}` 的 `Attributes`（见 §5.5）；`asInvoker` 清单下普通用户权限不足会抛异常；`btnUnhideAll_Click` 无 try/catch，中途失败会中断并弹未处理异常。
9. **`Save()` 与 `btnApply_Click` 无异常处理**：任一 `PowerWriteACValueIndex` 返回非 0 → `Win32Exception` 从 `btnApply_Click` 冒泡；已成功写入的前面项不会回滚（无事务）。
10. **导入 XML 不校验、不报错**：任意 GUID/索引都直接调 `PowerWrite*ValueIndex` 并丢弃返回码；不存在/无权限的写入静默失败；导入后只 `ClearCache()` + 重绑表格，不重新 `Init()` 设置名/可能值/范围；`ReApplyActiveScheme`/`ReApplyActiveOverlay` 后也不保证 UI 选中行数据刷新（`PopulateSettingValues` 只在 `RowEnter` 重新触发时执行）。
11. **只枚举活动方案**：设置列表来自活动方案（`PowerEnumerate(activeSchemeGuid, ACCESS_INDIVIDUAL_SETTING)`），不随方案切换重新枚举；`EnumeratePowerSchemes()` / `EnumeratePowerOverlays()` 结果永久缓存，运行中新建的方案/覆盖层不出现。
12. **覆盖层探测依赖用户键值字符串**：仅当 `ActiveOverlayAcPowerScheme` 存在、为 string、非全零 GUID 时才枚举覆盖层；该值本身不用于筛选；`PowerOpenUserPowerKey` 成功的句柄包进拥有所有权的 `SafeRegistryHandle` 后用 `RegistryKey.FromHandle` 释放（用 `RegCloseKey` 关闭 `PowerOpenUserPowerKey` 返回的句柄是否合法，Inferred：Windows 上该句柄通常就是注册表键句柄，通常可关闭，但并非文档保证）。
13. **`PowerReadPossibleValue` 的 0/234 处理**：`ReadPossibleValueValue` 把第一次返回 `rc==0` 也当作需要重试（与只应 234 的惯例不同）；缓冲区 `AllocHGlobal` 从不 `FreeHGlobal`（小泄漏，进程级）。
14. **ranged/枚举互斥判定**：只要 Min/Max/Increment 三者任一读取失败（非 0）即判为非 ranged，于是进入可能值枚举；可能值为空则 `Init()==false`，该设置行在 UI 中显示但所有值列隐藏且无法编辑。
15. **`FindFirstPossibleValueIndex` 的边界路径**：索引 0 合法直接返回 0（正常情形）；仅当索引 0 `PowerReadPossibleValue` 失败时，才走“读 AC 索引 → 从 `ac-1` 向下探测连续合法索引并返回最低合法起点”的路径；该路径不校验返回的 `k` 本身是否合法，可能导致后续枚举为空 → `Init()` 失败（见 §5.3）。
16. **字节序语义（非 ranged）**：`PowerReadPossibleValue` 对 `REG_DWORD_BIG_ENDIAN(5)` 返回的是大端序字节；`RawBytes` 反转一次、`UpdateValue` 又反转一次，显示值为内存序十六进制拼接；`PowerWritePossibleValue` 写回时经 `set_RawBytes` 反转一次（写回大端序）。
17. **`RegType` 为 8/9/10 的可能值**：`UpdateValue` 不更新 Value（留空/初始值）；`RawBytes` 返回 null；`ToString()` 仍走 `{Index} - {Value} - ...`。
18. **`Form1_Load` 同步阻塞**：在 UI 线程消费 `BlockingCollection.GetConsumingEnumerable()` 直至后台枚举完（`task.Wait()` 之前循环因 `CompleteAdding` 自然结束）；设置很多（数百~上千项）时启动可能卡顿（Inferred）。
19. **搜索行为**：仅对**当前聚焦列**做正则匹配（`Regex.IsMatch(…, IgnoreCase)`），不跨列/跨组、不回绕；非法正则表达式会抛 `ArgumentException`（`btnSearchNext_Click` 无 try/catch，Observed）。
20. **配置非便携**：`splitContainer*` 写 `user.config`（用户配置目录），与 “绿色便携” 不符；`bg/fg/dc` 仍留在 exe 旁 `.exe.config`。
21. **设计器残留**：6 个未挂载列（`dataGridViewTextBoxColumn1..4`、`dataGridViewNumericUpDownColumn1..2`）；`PowerProfile`、`currentSchemeGuid`、`GetStringValue`、`PowerOpenSystemPowerKey`、`PowerSettingAccessCheck`、`PowerGetEffectiveOverlayScheme` 未使用；程序集 `ComVisible(false)` 却带 `Guid` 特性。
22. **图标与按钮可用性**：全部 9 个工具栏图片相同；多数按钮 `AutoToolTip=false` 且无 `ToolTipText`（仅 `btnAddPossibleValue` 有 tooltip）；`DisplayStyle=Image`（无文字）。属于明显 UI 缺陷（Observed from IL；未启动 GUI 确认实际绘制）。
23. **`Hetero` 对话框假设 4 字节**：`Load` 用 `RawBytes[0..3]` 未检查长度；若 `RawLength != 4` 会 `IndexOutOfRangeException`；`AddPossibleValue` 使用 `PossibleValues.First()` 复制 RegType/RawLength 也假设列表非空（有 `Any()` 保护）。
24. **权限前提**：虽然清单是 `asInvoker`，修改 `PowerWriteSettingAttributes`、写 HKLM 子组 `Attributes`、创建可能值/写隐藏属性通常需要管理员；隐藏设置本身很多位于 `HKLM\...\PowerSettings`（受保护）。原程序未做提权/失败提示（仅 `set_Hidden` 有 Win32Exception）。
25. **环境差异**：Power overlays API（`PowerSetActiveOverlayScheme/PowerGetActualOverlayScheme/PowerGetEffectiveOverlayScheme`）为未文档化导出，不同 Windows 版本可能缺失（Inferred；现代 Win10/11 存在）。

---

## 14. Rust 重写方案（面向 WinAtelier）

> 本节是设计计划，不含实现；遵循 WinAtelier 已定红线（§14.1）。目标：**功能 100% 对齐原程序（含 XML/bat 互操作），修掉 §13 的缺陷，并符合 WinAtelier 组件库/便携/可回滚规范**。

### 14.1 架构落点（建议）

- **功能 crate**：新建 `crates/wa-feature-powersettings`（零 `unsafe`，仅依赖 `wa-win`、`wa-core`、`serde`、`serde_json`、`roxmltree`（只读 XML 解析，已在 Cargo.lock）、`regex`（搜索，缓存已有 1.13.2））。
  - 也可并入 M4 `wa-feature-gaming` 作为电源子模块；**建议独立 crate**，便于单独验收/测试。
- **`wa-win/src/power.rs`（唯一 unsafe）**：
  - 启用 `windows-sys` feature `Win32_System_Power`（已核对 0.61.2 覆盖除 3 个 overlay 函数外的全部所需 powrprof API：`PowerGetActiveScheme/PowerSetActiveScheme/PowerEnumerate/PowerReadFriendlyName/PowerReadDescription/PowerReadACValueIndex/PowerReadDCValueIndex/PowerWriteACValueIndex/PowerWriteDCValueIndex/PowerReadACDefaultIndex/PowerReadDCDefaultIndex/PowerReadValueMin/Max/Increment/PowerReadPossibleValue/PowerWritePossibleValue/PowerReadPossibleFriendlyName/PowerWritePossibleFriendlyName/PowerReadPossibleDescription/PowerReadValueUnitsSpecifier/PowerReadSettingAttributes/PowerWriteSettingAttributes/PowerCreatePossibleSetting/PowerDeterminePlatformRole/PowerOpenUserPowerKey/PowerOpenSystemPowerKey/PowerSettingAccessCheck`）。
  - 3 个未文档化函数 `PowerSetActiveOverlayScheme` / `PowerGetActualOverlayScheme` / `PowerGetEffectiveOverlayScheme` 用本 crate 内 `#[link(name="powrprof")] extern "system"` 声明（与 `sys.rs` 现有 `#[link(name="powrprof")]` 做法一致），调用时对 `PROC_ADDRESS` 缺失做兼容降级（加载/调用失败返回 `NotSupported`）。
  - 统一错误类型：`PowerError::Win32(u32)`（直接使用 API 返回码，不用 `GetLastError`）；缓冲区读取封装 `read_string(|buf,len| ...)` 实现 234 扩容重试（使用 `Vec<u16>` 精确传递容量，避免 `StringBuilder.Capacity` 字符/字节歧义）。
  - 暴露安全 API（全部返回 `Result<_, PowerError>`）：`get_active_scheme`、`set_active_scheme`、`enumerate_schemes`、`enumerate_overlays`、`enumerate_subgroups(active)`、`enumerate_settings(active, subgroup)`、`read_setting_meta`（name/description/attrs/range/units/possible values）、`read_ac_index/dc_index`、`write_ac_index/dc_index`、`read_ac_default/dc_default`、`read/write_setting_attributes`、`set_hidden`（**返回明确错误码**）、`create_possible_setting`、`write_possible_value/friendly_name`、`platform_role`、`open_user_power_key_readonly`（读取 `ActiveOverlayAcPowerScheme` 用于 overlay 可用性判断，句柄用 RAII `RegKey` 关闭）、`actual_overlay` 等。
  - 可选：封装 `powercfg.cpl` 高级编辑器启动（`rundll32.exe shell32.dll,Control_RunDLL PowerCfg.cpl @0,/editplan:{guid}`）与 `regedit` 定位（复用现有 `wa-win::shell::open_regedit_key`，不要直接写用户 `Lastkey` 以外的注册表）。
- **`wa-app` 门面**：`pub use wa_feature_powersettings as power;`，`AppCtx` 持有服务实例；`wa-ui` 只经 `wa-app`。
- **UI**：`crates/wa-ui/src/pages/power.rs`（新页面 + 侧栏条目 + `Ctrl+K` 命令“电源设置”），或挂在 `Page::Tweaks` 作为第三个分段；**建议独立 `Page::Power`**（导航分组“系统调优”或“硬件与游戏”）。

### 14.2 后端抽象与测试策略

- `wa-feature-powersettings` 内部定义 `trait PowerBackend`（只含 §14.1 列出的原始操作，GUID/字符串/字节级）。生产实现 `WinBackend` 调 `wa_win::power`；测试实现 `FakeBackend`（内存中的方案/子组/设置/可能值/属性表，可注入失败码与 “indices not in PossibleValues” 等异常数据）。
- 可单测的全部逻辑（不触碰真实系统）：模型初始化（ranged 判定、可能值枚举、隐藏位、Units）、`Init` 失败路径、序列化显示（`UpdateValue` 等价物：SZ/EXPAND_SZ/LINK/BINARY/DWORD/DWORD_BE/MULTI_SZ/QWORD）、RawBytes 字节序与长度校验、`ToString` 文本与对齐、XML 导出/导入（与附录 D 互导）、批处理脚本格式、搜索匹配、dirty/changed 集合状态机、Apply 事务与回滚、隐藏/取消隐藏对注册表路径的决策（不执行真实写入）。
- 集成（可选，只读）：在真实系统上只读枚举并断言“当前活动方案 GUID 非空、至少 1 个方案、枚举设置不崩、ranged/枚举至少一类存在”；写操作自动化只在临时/模拟后端做。真机写入仍走人工验收。

### 14.3 核心模型与状态机（建议改进）

- `SettingMeta { subgroup_guid, setting_guid, subgroup_name, name, description, hidden, kind: Kind }`，`enum Kind { Ranged { min, max, increment, units }, Enum { values: Vec<PossibleValue> } , Unsupported }`。
- `Scheme { id, name, description, kind: SchemeKind::Scheme }`；`Overlay` 用同一结构 + `kind` 字段（替代继承）；`PowerProfile` 不实现（无调用者）。
- `SettingState`：`ac_indices: HashMap<Guid, u32>`、`dc_indices: HashMap<Guid, u32>`、`pending_ac/pending_dc`（与已写入值分离，避免“导出脚本失败”）；`hidden_pending`。
- **Pending 变更显式化**：`HashMap<(scheme, setting, channel), u32>` + `hidden_changes`；`dirty` 由 pending 非空推导；Apply 前导出脚本使用 pending 快照；Apply 成功才 commit/清空；批次失败时可逐项回滚已写项（记录逆操作）。
- 写前快照（借鉴 M3）：对每个将被改的 `(scheme, subgroup, setting)` 读旧 AC/DC 索引与属性、子组 `Attributes`（若涉及取消隐藏），写 `data\powersettings-rollback.json` + 导出 UTF-16 `.reg`（HKLM 路径 / 可选导出整个子树），写后回读校验；失败自动回滚；支持“最近一次还原”与审计日志。
- 平台角色：`is_mobile = role == Mobile || config.force_dc`；UI 与保存统一使用 `show_dc` 判定。

### 14.4 界面映射（WinAtelier Prism 组件 + iced canvas）

| 原 WinForms 元素 | WinAtelier 实现 |
|---|---|
| 窗体标题 `PowerSettingsExplorer`，最大化的左右+上下 SplitContainer | `Page::Power` 标准页面：工具栏 + 左右两栏（复用进程页的分栏/响应式思路；窄窗可切单栏） |
| 左侧 `gridSettings`（分组列/设置/隐藏/GUID） | canvas 虚拟列表（复用 `plist.rs` 单 Frame + 逐行缓存口径）；列头可点击排序（默认按分组+设置名）；**分组标题行**（粗体/底色，替代 `GrouppingDataGridView` 的隐藏重复文本）；列：分组、设置、隐藏（checkbox，点击切换 pending + 立刻/确认后写）、GUID（等宽字体）；右键菜单：打开注册表位置 / 复制 GUID / 恢复默认显示状态 |
| 右侧上方 `toolStrip2`：Apply/Export/Import/Unhide all/Save script | 顶部 `action_button`：应用（显示 pending 数量，无变更为禁用）、导出…、导入…、全部取消隐藏（危险操作需确认/快照）、导出脚本…；保留文字 + 图标（修正原版仅图标问题） |
| 右侧 `tabSchemes`：`power schemes` / `power overlays (the steps of power slider)` | 标准 `segmented_control` 两段（覆盖层不可用时隐藏/禁用并解释原因）；内存中两张表 |
| 右侧 `gridValues`：active / guid / name / AC / DC（ranged 数字列 / 枚举下拉列，按设置类型互斥显示） | canvas 表格或 iced 行列表：首列 active 单选（点击切活动方案，采用“先确认/立即生效 + 提示”）；AC/DC 列按 `Kind` 渲染：Ranged → 数值输入（最小值/最大值/步进校验；显示单位）；Enum → 下拉（`overlay`/自定义列表，显示 `Name`，找不到索引时显示 `#索引（未知）` 而不是崩溃）；窄窗/非 Mobile 隐藏 DC 列；方案行右键：打开注册表位置/高级电源计划编辑器（`PowerCfg.cpl`） |
| 底部 `lblDescriptions`（等宽只读多行） | 详情面板（可折叠/可滚动），以等宽字体显示与原版 `ToString()` 同构的文本（或结构化卡片 + “复制文本”）；`Edit possible values…` 按钮仅在 4 个异核设置时可点（`CanAddPossibleValues`） |
| 覆盖层页签 tooltip 长说明 | 页面内 info 提示/浮层（同原文，支持 i18n） |
| `Ctrl+F` 搜索工具条（regex、当前列、Next/Prev/Hide） | 顶层固定搜索栏：输入框（regex，错误内联提示不崩溃）、上一个/下一个、关闭；`Ctrl+F` 打开；匹配全部列或“当前列”开关；匹配高亮/滚动定位（替代原版仅当前列+不回绕行为，可保留兼容选项） |
| `HeteroCpuThresholdAddPossibleValueForm` | 标准模态/浮层对话框：索引 + core1..4（0..100 数值输入）、新增（最小索引-1 预填 50/60/70/80）、取消、确定；Apply 时按索引新增或改写 RawBytes（需确保 4 字节），错误内联显示 |
| 文件对话框 | 原生 `wa-win::shell` 打开/保存对话框（导出/导入/脚本）；默认扩展名与过滤器同原版 |
| `user.config`（splitter） | 写入 `data\powersettings.json`（窗口/分栏宽度、dc 覆盖、主题无关）；不再写用户配置目录；可选迁移读取旧 `user.config`（低优先级） |

### 14.5 行为兼容矩阵（必须逐项覆盖）

| 原功能 | 重写要求 |
|---|---|
| 启动取活动方案、后台枚举设置、阻塞流式加载 | 保持异步枚举 + 进度/可取消；不卡 UI；枚举失败分项报错 |
| 方案列表（名称/tooltip/描述）、活动标记、覆盖层列表与页签隐藏 | 兼容；覆盖层探测逻辑保持（`ActiveOverlayAcPowerScheme` 存在且非零 + `ACCESS_OVERLAY_SCHEME` 枚举），API 缺失时静默降级 |
| 设置 Init：FriendlyName/Description 回退（GUID/`-`）、Hidden 位、三 API ranged 判定、Units、可能值枚举、失败项显示但不可编辑 | 兼容 + 修复 SubgroupGuid 误传问题（使用真实活动方案 GUID；若需严格对齐可配置开关） |
| AC/DC 缓存读取、单元格编辑写 pending、Apply 写 SCM（`PowerWrite*ValueIndex`）、Mobile 才写 DC | 兼容 + 写前快照/回读/失败回滚；DC 可见性由 `is_mobile` 统一控制 |
| Active 复选框切活动方案（同方案取消、旧活动取消勾选、立即 `PowerSetActiveScheme`） | 兼容（可加确认/失败提示，不再忽略返回值） |
| Hidden 复选框写属性；Unhide all；取消隐藏时的子组属性清理 | 兼容 HKLM 位操作与注册表清理，但**先快照再写、逐项失败报告、需管理员提示/确认**；不静默吞异常 |
| 双击设置行打开 regedit 到对应注册表路径 | 用 `wa-win::shell::open_regedit_key`（必要时写 `Lastkey` 由 wa-win 统一实现）；双击方案行打开 `PowerCfg.cpl @0,/editplan:{guid}` |
| 导出/导入 XML（同构、可互导） | 必须与原版 XML 结构/属性名完全兼容（见 §8.1）；导入增加严格校验（只接受枚举出的合法 subgroup/setting/scheme GUID、value ≤ u32），默认预览+确认，写入走事务/回读；保留“可选宽松模式”以导入外部文件 |
| 导出 `.bat`（`rem` 注释 + `powercfg /setacvalueindex` / `/setdcvalueindex` / 结尾两行） | 字节级兼容（无 BOM UTF-8/CRLF；保留 `Subgroup\Setting` 注释行与 scheme 顺序规则） |
| 搜索（regex、IgnoreCase、下一个/上一个、隐藏） | 兼容并处理非法正则（内联提示）；可增加全列/回绕选项 |
| Apply / 脚本按钮启用规则、dirty 行粗体、清空设置缓存后刷新 | 以 pending 状态驱动；脚本导出不因 Apply 失效；导入后重新读取/刷新 |
| `App.config` 的 `bg/fg/dc` 语义 | 可选支持迁移到 `data\powersettings.json`（保留读 exe.config 的兼容键）；颜色仅在有效 KnownColor/自定义色时生效 |
| 异核阈值可能值编辑（列表降序、新增 index-1、默认 50/60/70/80、写 FriendlyName/值） | 兼容；显示友好名自定义（`(idx) HEX`）并可编辑 core1..4；长度校验 |

### 14.6 安全、权限与合规

- **只读优先**：枚举/读取全部只读，不写注册表/不切方案；页面初次打开绝不产生系统副作用。
- **写操作分层**：显式“应用”/确认；危险项（Unhide all、导入覆盖、删除/改写可能值、隐藏属性写 HKLM）单独确认 + 写前备份 + 审计。
- **管理员检测**：写属性/可能值/切换方案前检查提权状态（`wa-win` 已有提权检测），不足时明确提示而不是抛模糊 Win32Exception。
- **不移植原程序“直接写 regedit Lastkey”逻辑到业务层**：统一由 `wa-win::shell` 实现；不写任何其它注册表（除 PowerSettings API 要求的子组 Attributes 清理外）。
- **不依赖未文档化 API 完成核心功能**：overlay 函数按“可用则显示、不可用则隐藏/禁用并说明”降级。
- **净室**：不复制原程序任何 UI 图标/资源（9 张占位图不需要）、不复制第三方 `DataGridViewNumericUpDown` 代码、不复制原文长说明以外的受版权保护资产（长说明文本是 Windows 文档风格功能描述；重写时用自写中文/英文 i18n 文案表达同一含义，避免直接照抄大段英文——如需保留兼容 `ToString()` 文本则保留功能性字段，不改写原文也可，但建议自写说明）。

### 14.7 测试与验收清单（建议）

1. **单测（FakeBackend）**：≥ 35 项——模型/单位/隐藏/ranged/可能值/字节序/格式化/ToString 对齐/XML 往返/导入校验/批处理脚本/pending-Apply-回滚/搜索/Ctrl+F 逻辑/异核新增与更新/覆盖层缺失/索引缺失降级/配置覆盖 dc。
2. **只读真机冒烟**（管理员/普通双身份）：启动枚举耗时、条目数、无崩溃；覆盖层 tab 是否出现与说明一致；切方案只读观察；不点击写操作。
3. **手工写入验收（用户执行/确认）**：在非关键方案（新建一个副本方案）上改 1 个 AC 范围值/1 个枚举值 → Apply → `powercfg /query` 验证；导出脚本文件内容对比 `powercfg` 命令；导出 XML → 还原 → 导入；隐藏/取消隐藏 1 个设置并检查注册表路径与恢复；异核阈值在支持的 CPU 上编辑；Splitter 记忆（data\powersettings.json）。
4. **回归保护**：`cargo fmt --check`、`clippy -D warnings`、`cargo test --workspace --offline`（总数只增不减）、release PE 检查（`pe_imports.py` 无新增 CRT 依赖、`pe_exports.py` 仍只有 `RTSSHooksCompatibility`）、最小宽度 980×760 截图。

---

## 15. 给下一棒（实现阶段）的待确认问题

1. 产品归属：独立页面 `Page::Power`，还是挂在 M4 `wa-feature-gaming`？侧栏分组放“系统调优”还是“硬件与游戏”？（建议独立 `wa-feature-powersettings` + `Page::Power`）
2. 写操作是否需要“完整事务”（写前自动导出 `.reg` + JSON 快照 + 写后回读 + 失败回滚 + 最近一次还原）？建议需要（与 WinAtelier M3 口径一致）；代价是 Apply 流程多 1 步快照。
3. 导入 XML 默认严格校验还是兼容原版宽松行为？建议默认严格（预览 diff + 确认），提供“宽松兼容模式”。
4. `ToString()` 文本/英文原文是否需要在 Rust 版完全一致（用于用户对照/复制）？建议保留同构结构，同时提供中文 i18n。
5. 异核阈值默认新增字节 `{50,60,70,80}` 是否确认有意义（当前只是原程序静态数组，未在真机验证该设置行为）。
6. `dc=true` 覆盖开关是否在 UI 暴露为设置项（原版只在 exe.config）？建议放进设置页或页面内高级选项。

---

## 附录 A：证据文件与复现（`.work/re_powersettings/`）

| 文件 | 说明 |
|---|---|
| `sample.exe` / `sample.exe.config` | 样本副本（SHA-256 同 §1.1） |
| `dnmeta.py` | 纯 Python PE/CLI 元数据 + 签名解码 + IL 反汇编库 |
| `opcodes.txt` | 从 .NET `OpCodes` 反射导出的完整操作码表（校正） |
| `dump_all.py` | 生成 `il_dump.txt`（全部类型/字段/属性/事件/方法/IL） |
| `il_dump.txt` | **全量反汇编（11,765 行，10,440 条 IL，305 方法）**，方法用 `method[N]` 标注（N 与元数据 MethodDef 行号一致） |
| `userstrings.txt` | 239 条用户字符串（偏移 + repr） |
| `res/res1.bin` `res2.bin` `res3.bin` | 3 个嵌入 `.resources` 原始数据 |
| `parse_res.py` | `.resources` 键名/条目解析脚本（辅助） |
| `form_init.txt` / `inspect_form.py` | 从 `InitializeComponent` 抽取的控件文本/关键属性/事件接线 |
| `pe_meta.py` | 清单/版本信息/PNG 资源提取 |
| `refs.py` | P/Invoke 调用点与未用成员统计 |

复现命令（任意时刻）：
```bash
cd "D:/AI Work/ProcessLasso/.work/re_powersettings"
python dump_all.py            # 重新生成 il_dump.txt
python parse_res.py res/res1.bin res/res2.bin res/res3.bin
python refs.py
sha256sum sample.exe sample.exe.config
```
（注：`opcodes.txt` 由 PowerShell 反射 `[System.Reflection.Emit.OpCodes]` 导出；如缺失可重新生成。）

---

## 附录 B：239 条用户字符串完整清单（Observed）

```
000000 ''
000001 'The DecimalPlaces property cannot be smaller than 0 or larger than 99.'
000090 'The Increment property cannot be smaller than 0.'
0000f2 'Cell is detached or its grid has no editing control.'
00015c 'F'
000160 'N'
000164 'DataGridViewNumericUpDownCell { ColumnIndex='
0001be ', RowIndex='
0001d6 ' }'
0001dc 'Value provided for CellTemplate must be of type DataGridViewNumericUpDownElements.DataGridViewNumericUpDownCell or derive from it.'
0002e3 'Operation cannot be completed because this DataGridViewColumn does not have a CellTemplate.'
00039c 'DataGridViewNumericUpDownColumn { Name='
0003ec ', Index='
0003fe 'BG'
000404 'bg'
00040a 'FG'
000410 'fg'
000416 'The power slider is enabled only for power schemes with personality "Balanced".\nLook for details in setting "'
0004f3 '".'
0004f9 '\n'
0004fd 'Error'
000509 ''
00050b 'Software\\Microsoft\\Windows\\CurrentVersion\\Applets\\Regedit'
00057f 'Software\\Microsoft\\Windows\\CurrentVersion\\Applets'
0005e3 'Regedit'
0005f3 'Lastkey'
000603 'regedit.exe'
00061b 'Index'
000627 'Name'
000631 'searchEdit'
000647 'next'
000651 'searchNext'
000667 'prev'
000671 'searchPrev'
000687 'hide'
000691 'searchHide'
0006a7 'toolStripSearch'
0006c7 'AC'
0006cd 'DC'
0006d3 'rundll32.exe'
0006ed 'shell32.dll,Control_RunDLL PowerCfg.cpl @0,/editplan:'
000759 'D'
00075d 'splitContainer1'
00077d 'splitContainer2'
00079d 'Microsoft Sans Serif'
0007c7 'gridSettings'
0007e1 'Subgroup'
0007f3 'subgroup'
000805 'clmnGroup'
000819 'Setting'
000829 'setting'
000839 'clmnSetting'
000851 'Hidden'
00085f 'hidden'
00086d 'clmnHidden'
000883 'Guid'
00088d 'Consolas'
00089f 'guid'
0008a9 'clmnDescription'
0008c9 'lblDescriptions'
0008e9 'toolStrip1'
0008ff 'btnAddPossibleValue.Image'
000933 'btnAddPossibleValue'
00095b 'Edit possible values...'
00098b 'Add possible value to power setting'
0009d3 'tabSchemes'
0009e9 'tabPageSchemes'
000a07 'power schemes'
000a23 'gridValues'
000a39 'active'
000a47 'clmnCurScheme'
000a63 'scheme guid'
000a7b 'clmnSchemeGuid'
000a99 'scheme name'
000ab1 'clmnScheme'
000ac7 'AC value'
000ad9 'clmnSchemeRangeValueAC'
000b07 'DC value'
000b19 'clmnSchemeRangeValueDC'
000b47 'clmnSchemeEnumValueAC'
000b73 'clmnSchemeEnumValueDC'
000b9f 'tabPageOverlays'
000bbf 'power overlays (the steps of power slider)'
000c15 'gridValuesOverlays'
000c3b 'overlay guid'
000c55 'clmnOverlayGuid'
000c75 'overlay name'
000c8f 'clmnOverlay'
000ca7 'clmnOverlayRangeValueAC'
000cd7 'clmnOverlayRangeValueDC'
000d07 'clmnOverlayEnumValueAC'
000d35 'clmnOverlayEnumValueDC'
000d63 'toolStrip2'
000d79 'toolStripSeparator1'
000da1 'btnApply.Image'
000dbf 'btnApply'
000dd1 'Apply'
000ddd 'toolStripSeparator2'
000e05 'toolStripSeparator3'
000e2d 'btnExport.Image'
000e4d 'btnExport'
000e61 'Export...'
000e75 'toolStripSeparator4'
000e9d 'btnImport.Image'
000ebd 'btnImport'
000ed1 'Import...'
000ee5 'toolStripSeparator5'
000f0d 'btnUnhideAll.Image'
000f33 'btnUnhideAll'
000f4d 'Unhide all'
000f63 'toolStripSeparator6'
000f8b 'btnSaveScript.Image'
000fb3 'btnSaveScript'
000fcf 'Save changed settings as script...'
001015 'Group'
001021 'group'
00102d 'dataGridViewTextBoxColumn1'
001063 'dataGridViewTextBoxColumn2'
001099 'Description'
0010b1 'description'
0010c9 'dataGridViewTextBoxColumn3'
0010ff 'schemes'
00110f 'dataGridViewTextBoxColumn4'
001145 'dataGridViewNumericUpDownColumn1'
001187 'dataGridViewNumericUpDownColumn2'
0011c9 'xml'
0011d1 'xml-files|*.xml|All files|*.*'
00120d 'Choos file to load settings from'
00124f 'Choose file to save settings to'
00128f 'bat'
001297 'bat-files|*.bat|All files|*.*'
0012d3 'Choose file to save changed settings to'
001323 'Form1'
00132f 'PowerSettingsExplorer'
00135b 'btnAddNew.Image'
00137b 'btnAddNew'
00138f 'Add new'
00139f 'btnCancel.Image'
0013bf 'btnCancel'
0013d3 'Cancel'
0013e1 'btnOk.Image'
0013f9 'btnOk'
001405 'OK'
00140b 'gvValues'
00141d 'index'
001429 'clmnIndex'
00143d 'core1'
001449 'clmnCore1'
00145d 'core2'
001469 'clmbCore2'
00147d 'core3'
001489 'clmnCore3'
00149d 'core4+'
0014ab 'clmnCore4'
0014bf 'HeteroCpuThresholdAddPossibleValueForm'
00150d 'HeteroCpuThreshold'
001533 'X8'
001539 'X16'
001541 '+'
001545 'X2'
00154b ' '
00154f ','
001553 'Value'
00155f " - '"
001569 "' - "
001573 ' - '
00157b 'Attributes'
001591 'rem '
00159b '\\'
00159f 'powercfg /setacvalueindex {0} {1} {2} {3}'
0015f3 'powercfg /setdcvalueindex {0} {1} {2} {3}'
001647 'HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Power\\PowerSettings\\{0}\\{1}'
0016e8 'HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Power\\PowerSettings\\{0}'
001781 'SYSTEM\\CurrentControlSet\\Control\\Power\\PowerSettings\\{0}'
0017f3 '(AC: {0} {1}) (DC: {2} {3})'
00182b '(AC: {0} {1})'
001847 '(AC: '
001853 ') (DC: '
001863 ')'
001867 'Setting:'
001879 '  '
00187f 'Description:'
001899 'Subgroup:'
0018ad 'Range, Units:'
0018c9 ' .. '
0018d3 'Possible values (index - hexadecimal or string value - friendly name - descr):'
001972 '\r\n  '
00197c 'Subgroup / Setting GUIDs:'
0019b0 ' / '
0019b8 'Default value for schemes:'
0019ee ':  AC='
0019fc '  |  DC='
001a0e '-------------- This setting can toggle on/off power slider UI - i.e. power overlays - for power schemes. --------------'
001aff 'Power overlays allow to engage your customized power settings only when the power slider is in a particular position.'
001bec 'The Windows power slider is available for AMD and Intel platforms running Windows 10, build 1709 and newer builds of Windows.'
001ce9 'The slider will appear on a device only when the Balanced power plan, or any plan that is derived from Balanced, is selected.'
001de6 'Devices that have the High Performance, Power Saver, or any "OEM Recommended" power plans will not be disturbed during the'
001edd 'Windows upgrade process. If a user upgrades from a version of Windows that does not support the slider, to a version that does,'
001fde 'there will be no change to their High Performance, Power Saver, or "OEM Recommended" power plan. These users will not see the'
0020db 'slider UI, and they can still configure their power plans in the same way they could before upgrading.'
0021aa 'Customers can choose one of four slider modes - i.e. power overlays:'
002235 '  Battery Saver - helps conserve power when the system is not connected to a power source. When battery saver is on, some Windows'
00233a '                  features are disabled, throttled, or behave differently. Screen brightness is also reduced. Available only on DC.'
002443 '  Better Battery - delivers longer battery life than the default settings on previous versions of Windows. In some cases, users will'
00254e '                   see this mode labeled Recommended, rather than Better Battery, in their slider UI. Available on both AC and DC. '
002657 '  Better Performance - default slider mode that slightly favors performance over battery life and is appropriate for users who want'
002760 '                       to tradeoff power for better performance of their apps. Available on both AC and DC.'
002839 '  Best Performance - favors performance over power and is targeted at users who want to tradeoff power for performance and'
002930 '                     responsiveness. Available on both AC and DC.'
0029b5 'HeteroDecreaseThresholdClass1'
0029f1 'HeteroIncreaseThresholdClass1'
002a2d 'HeteroDecreaseThresholdClass2'
002a69 'HeteroIncreaseThresholdClass2'
002aa5 '({0}) {1}'
002ab9 '-'
002abd 'Value #{0}'
002ad3 'fea3413e-7e05-4911-9a71-700331f1c294'
002b1d 'ActiveOverlayAcPowerScheme'
002b53 '00000000-0000-0000-0000-000000000000'
002b9d 'none'
002ba7 'dc'
002bad 'rem To apply changes'
002bd7 'powercfg /setactive SCHEME_CURRENT'
002c1d 'root'
002c27 'name'
002c31 'acindex'
002c41 'scheme'
002c4f 'value'
002c5b 'dcindex'
002c6b '245d8541-3943-4422-b025-13a784f679b7'
002cb5 'b000397d-9b0b-483d-98c9-692a6060cfbf'
002cff 'f8861c27-95e7-475c-865b-13c0cb3f9d6b'
002d49 'b000397d-9b0b-483d-98c9-692a6060cfc0'
002d93 'f8861c27-95e7-475c-865b-13c0cb3f9d6c'
002ddd '31F9F286-5084-42FE-B720-2B0264993763'
002e27 'PowerSettings.Properties.Resources'
002e6d ''
002e6e ''
002e6f ''
```

---

## 附录 C：关键方法索引（`il_dump.txt` 中 `method[N]`）

| 方法号 | 方法 | 说明 |
|---:|---|---|
| 1, 58 | `VkKeyScan` / `SendMessage` | USER32 P/Invoke |
| 2–38 | Cell/Column/EditingControl | 模板控件 |
| 39–57 | Column 属性/方法 | 含 `SetParameters(uint,uint,uint)` |
| 78–106 | Form1 全部方法 | `.ctor`/`Load`/各事件/`InitializeComponent` |
| 107–110 | GrouppingDataGridView | 分组绘制 |
| 111–120 | Hetero 窗体 | 逻辑+`InitializeComponent` |
| 121–127 | PowerScheme | Type/GetAcIndex/GetDcIndex/SetAcIndex/SetDcIndex/SaveSetting/.ctor |
| 128–131 | PowerOverlay / PowerProfile | Type + ctor |
| 132–153 | PwrPossibleValue | ctor…`PowerWritePossibleValue` |
| 154–227 | PwrSetting | ctor/Init/属性/隐藏/索引/保存/脚本/路径/ToString/可能值/Read* + P/Invoke |
| 228–264 | Program | Main/枚举/名称/角色/脚本/导出/导入/激活 + P/Invoke + `.cctor` |
| 265–271 | Resources / Settings | 设计器壳 |
| 298–305 | 迭代器状态机 | `MoveNext` 等 |

---

## 附录 D：导出 XML / 脚本样例（由逻辑推导，Inferred 具体缩进）

```xml
<?xml version="1.0" encoding="utf-8"?>
<root>
  <subgroup guid="54533251-82be-4824-96c1-47b60b740d00">
    <setting guid="bc5038f7-23e0-4960-96da-33abaf5935ec" name="Maximum processor state">
      <acindex scheme="381b4222-f694-41f0-9685-ff5bb260df2e" value="100" />
      <acindex scheme="8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" value="100" />
      <acindex scheme="e9a42b74-cbcf-4f30-9a1a-3b4a04e6d6ec" value="100" />
      <dcindex scheme="381b4222-f694-41f0-9685-ff5bb260df2e" value="80" />
      ...
    </setting>
  </subgroup>
</root>
```

```bat
rem Subgroup Name\Setting Name
powercfg /setacvalueindex {scheme-guid} {subgroup-guid} {setting-guid} 100
rem Other\Another setting
powercfg /setacvalueindex {scheme-guid} {subgroup-guid} {setting-guid} 1
rem To apply changes
powercfg /setactive SCHEME_CURRENT
```

---

*文档结束。本文件只新增分析文档与 `.work` 证据，未修改 WinAtelier 代码、未提交、未运行样本 GUI。*
