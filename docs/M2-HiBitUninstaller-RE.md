# M2 逆向工程报告：HiBit Uninstaller 4.0.10（Portable）

> 用途：给 WinAtelier 的 M2（卸载器 / 系统维护工具集）提供一份**只看行为规格**的逆向资料，所有 Agent 可据此拆分并实现任务。
> 分析对象：`C:\Users\Administrator\Desktop\学习资料\Hibit\HiBitUninstaller-Portable.exe`
> 分析副本（不修改原样本）：`D:\AI Work\ProcessLasso\.work\re_hitbit\sample.exe`
> 净室声明：遵循仓库 `CLEANROOM.md`。本文不复制 HiBit 的代码、图标、界面文案与规则文件，只记录可观察行为、数据结构、系统接口与功能范围；WinAtelier 实现必须使用原创 UI、原创文案、自有数据格式与开源的图标/字体。
> 证据标记：**【实测】**=直接运行/抓取或读过真实文件；**【静态】**=从 PE 资源、DFM、字符串、导入表直接读出；**【推断】**=由多处证据合理推导，未逐条动态验证。

---

## 0. 摘要（TL;DR）

- HiBit Uninstaller 4.0.10 是一个 **Delphi（RAD Studio 12 / Delphi 23.0）编写的 32 位 VCL 桌面程序**，15.4 MB，无壳（`.text` 熵 6.43），资源占 7.1 MB。
- 它**不是单纯卸载器**，而是「卸载器 + 13 个系统维护工具 + 安装监控 + 备份/报告 + VirusTotal 集成」的套件；主窗口 TUninstaller 之外共有 **57 个 DFM 窗体**，内置 **21 套语言包**（与界面语言菜单一一对应：英/阿拉伯/巴西葡/简中/繁中/丹麦/荷兰/法/德/希伯来/匈/意/韩/波斯/波兰/俄/斯洛文尼亚/西/瑞典/土耳其/越南）。
- 主流程：
  1. 枚举 3 个（+WOW6432Node）`Uninstall` 注册表根，缓存为 `ListCach.dbu`，与 `ListN.dbu` 差分识别新装程序；
  2. 调原卸载程序（MSI 用 `MsiExec.exe /X`，内置「应用名→静默参数」表），等待/跳过；
  3. 卸载后做 **8 类残留扫描**（文件/文件夹、注册表、快捷方式、启动项、服务/驱动、运行中进程、计划任务、右键菜单），勾选清理；
  4. 清理前可建**系统还原点**与**备份**（`Registry.ini` + `BackupFiles.zip` + `FileList.txt`，容器扩展名 `.dbh`，System.Zip 实现）；
  5. 也可用**安装监控**（注册表前后快照 + `ReadDirectoryChangesW` 文件监控）记录安装过程，再按日志精确卸载。
- 工具集：Store 应用、程序组件、Windows 更新、浏览器扩展、注册表清理、垃圾文件清理（32 类）、空文件夹清理、快捷方式清理、文件粉碎、文件/注册表查找、重复文件查找、磁盘分析（含 NTFS MFT 读取）、进程管理、连接管理、启动项、服务/驱动、计划任务、右键菜单、系统还原、备份与报告、工具快捷方式。
- 数据布局：首次启动弹「Save Settings」二选一——存用户目录/注册表，或存 exe 同级的 `HiBitUninstaller\` 文件夹；便携模式下设置用**仿注册表导出的 UTF-16 `Settings.ini`**，大量缓存/规则为 `*.dbu / *.dbs`，日志为 `*.ini`/`*.txt`，图标缓存为 Delphi `TImageList` 流（`Icon24.dat/Icon32.dat`）。
- 关键复用价值：
  - 内置 **293 个应用的 2563 条残留规则**（`LocalDB.ini`，值按 UTF-16 码元 `+0x2E` 混淆，已解码到 `.work/re_hitbit/LocalDB.decoded.ini`）；
  - 垃圾清理 32 类的**具体路径与文件掩码**；
  - 注册表清理 14 类的**扫描根键与校验语义**；
  - 卸载项缓存 `ListCach.dbu` 的完整字段模型（19 个字段）。
- 明确**不要照搬**的部分：内置 VirusTotal 合作方 API Key、OpenSSL 1.0.2n DLL、hibitsoft 更新/下载地址、HiBit 品牌/图标/界面文案、LocalDB 原始文件与其混淆格式。

---

## 1. 样本与二进制结构

### 1.1 身份

| 项 | 值 | 来源 |
|---|---|---|
| 文件名 | `HiBitUninstaller-Portable.exe` | — |
| 大小 | `15,410,176` 字节 | 实测 |
| SHA-256 | `57cceca120ab7fa464c3a789c099a72a9ccdfeffc3ca458edd9465396091d9c8` | 实测 |
| 类型 | `PE32 executable for MS Windows 6.00 (GUI), Intel i386, 11 sections` | file.exe |
| 版本资源 | ProductName `HiBit Uninstaller`；ProductVersion/FileVersion `4.0.10.0`；Company `HiBitSoftware`；版权 `2017-2026` | VersionInfo |
| 时间戳 | `0x698acdb8` | PE 头 |
| 壳/压缩 | 无（`.text` 熵 6.43；导入表可见 698 个函数/20 个 DLL） | 自写 PE 解析 |

### 1.2 节区与数据目录（静态）

| 节 | VA | 原始大小 | 熵 | 说明 |
|---|---|---|---|---|
| `.text` | `0x1000` | `0x71b600` | 6.43 | 代码 + Delphi RTTI + 字符串 |
| `.itext` | `0x71d000` | `0x7600` | 6.15 | 入口点所在（`0x720e10`），Delphi 初始化/初始化表 |
| `.data` | `0x725000` | `0x35600` | 5.65 | 全局数据 |
| `.bss` | `0x75b000` | 0 | — | 未初始化 |
| `.idata` | `0x77d000` | `0x4a00` | 5.32 | 导入表 |
| `.didata` | `0x782000` | `0x1000` | 4.20 | 延迟导入 |
| `.edata` | `0x783000` | `0x200` | 1.43 | 导出（1 个） |
| `.tls` | `0x784000` | 0 | — | TLS |
| `.rdata` | `0x785000` | `0x200` | 1.39 | 调试目录等 |
| `.rsrc` | `0x80a000` | `0x6d0a00` | 6.40 | 资源（7.1 MB） |
| `.reloc` | `0x786000` | `0x83600` | 6.74 | 重定位 |

### 1.3 资源清单（自写解析器枚举，共 214 个资源叶）

| 资源类型 | 数量 | 内容 |
|---|---|---|
| `RCDATA` | 116 | 57 个 Delphi `TPF0` 窗体、22 个 UTF-16 文本（21 套语言包 + 1 个 `MEGAsync` 规则 INI）、2 个内嵌 DLL、35 个杂项（绝大多数为 PNG 图片） |
| 自定义类型 `10528` | 7 | `VCL_STYL` —— 7 套 VCL 样式（代码菜单里对应的主题：Windows 11 Dark、SlateGray、Carbon、Tablet Dark、Cobalt XEMedia、Iceberg、Luna 等） |
| `ICON` | 7 | 应用图标多尺寸（含 1 个 256×256 PNG） |
| `GROUP_ICON` / `VERSION` / `MANIFEST` | — | 常规 Win32 资源 |

**内嵌 DLL【实测】**（从 RCDATA 提取后看版本资源）：

| 资源名 | 大小 | 身份 |
|---|---|---|
| `11750` | 1,346,048 | `libeay32.dll` — The OpenSSL Toolkit 1.0.2n（32 位） |
| `12056` | 277,504 | `ssleay32.dll` — The OpenSSL Toolkit 1.0.2n（32 位） |

用途：Indy HTTPS 客户端（VirusTotal API、检查更新、下载更新包）。WinAtelier **不应**内嵌 OpenSSL 1.0.2n；使用 rustls / 系统 WinHTTP 即可。

**RCDATA `11768`**：与运行期 `Uninstaller\LocalDB.ini` 完全同尺寸（366,566 字节），即内置残留规则库的原始副本（见 §2.3、附录 D）。

**RCDATA `11846`**：6,240 字节，头部含 `UninstallM...`，不属 DFM/PE/文本，未进一步解析（推断为内部二进制数据表，不影响功能规格）。

### 1.4 技术栈与第三方库（静态）

- **Delphi / RAD Studio 12（Delphi 23.0）**：源码路径中出现 `c:\program files (x86)\embarcadero\studio\23.0\lib\Win32\debug\PerlRegEx.pas`；`System.Zip`、`System.ZLib`、`Winapi.*` 单元名遍布 RTTI。
- **VirtualTreeView 8.2**（`VirtualTrees.pas` 等）：列表/树控件，支持大列表虚拟化（进程、服务、任务、右键菜单、清理结果、磁盘分析都用它）。
- **PerlRegEx**：文件/注册表查找的正则引擎。
- **WMI（`WbemScripting_TLB.pas`）**：系统还原列表、Windows 更新（`Win32_QuickFixEngineering`）、OperatingSystem 信息。
- **任务计划 COM（`taskscheduler_tlb.pas`）**：`ITaskService` / `ITaskDefinition`。
- **VCL 样式**：7 套 `VCL_STYL` 资源 + 主窗口 7 个配色圆点（Blue/Custom/Gray/Orange/Yellow/Green/Purple）+ 主题菜单。
- **Indy + OpenSSL 1.0.2n**：HTTPS（VirusTotal v2 API、更新检查）。
- 自写模块线索：`FunctionUnit.pas`、`FileShredder/Shredder.pas`、`InstallMonitorUnit`、`AddIgnoreMonitorUnit`、`InstallMonitorIgnoreUnit`、`Virustotal_Scanner`、`NtfsMftReader` 等 RTTI 符号。

### 1.5 导入表要点（静态）

共 20 个 DLL、698 个导入函数。完整列表：`.work/re_hitbit/imports_full.txt`。与 M2 直接相关的：

- 注册表/服务/账户：`RegEnumKeyExW`、`RegQueryInfoKeyW`、`RegQueryValueExW`、`RegSetValueExW`、`RegDeleteKey*`、`RegSaveKeyW`、`RegLoadKeyW`、`RegReplaceKeyW`、`RegUnLoadKeyW`、`RegConnectRegistryW`、`CreateServiceW`、`ChangeServiceConfigW`、`ControlService`、`DeleteService`、`StartServiceW`、`OpenServiceW`、`CloseServiceHandle`、`QueryServiceStatus`、`LookupAccountSidW`、`GetTokenInformation`。
- Shell/文件：`SHFileOperationW`、`ShellExecuteW/ExW`、`SHGetFileInfoW`、`SHBrowseForFolderW`、`ExtractIconExW`、`ExtractAssociatedIconW`、`FindFirstFileW/FindNextFileW`、`GetFileTime/SetFileTime`、`SetFileAttributesW`、`QueryDosDeviceW`、`GetVolumeInformationW`。
- 杂项：`WinVerifyTrust`（文件签名）、`WTSRegisterSessionNotification`（会话变化）、`DnsFlushResolverCache`（刷新 DNS）、`InternetGetConnectedState`、`SHEmptyRecycleBinA`（经 Shell 导出）、`FlatSB_*`/`ImageList_*`（VCL）、`SafeArray*`/`Variant*`（COM）。
- **动态加载（GetProcAddress，静态字符串可见）**【静态】：`GetExtendedTcpTable`、`SetTcpEntry`、`GetPerTcpConnectionEStats`（iphlpapi）；`NtSuspendProcess`、`NtResumeProcess`（ntdll）；`EmptyWorkingSet`、`QueryFullProcessImageNameW`、`NtQuerySystemInformation`（psapi/ntdll）；`SRSetRestorePointW`、`SRRemoveRestorePoint`（`SRCLIENT.DLL`）；`WinVerifyTrust`（wintrust 静态导入）；`taskschd` COM。
- 进程/服务/任务等重活都要求**管理员权限**（应用清单为 requireAdministrator 级别，运行时确实弹出 UAC；实测以提权方式启动正常）。

---

## 2. 运行时行为与数据布局

### 2.1 首次启动：存储位置二选一【实测】

把 `HiBitUninstaller-Portable.exe` 单独放到空目录启动，弹出 733×173 的 **「Save Settings」** 窗口（`TSaveSettingsForm`），两个可点击项（无边框、白底、青色文字）：

1. `将应用程序设置和数据保存在用户文件夹中，然后注册`（对应原文 `Save the app settings and data in windows user folder and registry`）
   → 数据在 `%USERPROFILE%\AppData\Roaming\HiBit Uninstaller\`（旧版系统回退 `Application Data`），设置另写 `HKCU\Software\HiBit Uninstaller` / `HiBitSoftware\HiBit Uninstaller` 等。
2. `将应用程序设置和数据保存在应用程序目录的可执行文件中`（原文 `...in a folder next to the app executable file`）
   → 在 exe 同级创建 `HiBitUninstaller\` 目录（实测选择后立即生成 `Settings.ini`、`Uninstaller\...`，见下）。

**实测目录（选择「exe 旁」后，6 秒内生成的初始文件）**：

```
HiBitUninstaller\
  Settings.ini                      (初始仅 UTF-16 BOM；退出/改动时写入，见 2.2)
  Uninstaller\
    ChineseSimLang.ini              (90,926 B，即内置语言包；按当前语言写出)
    Icon24.dat / Icon32.dat         (Delphi TImageList 流，缓存程序图标)
    ListCach.dbu                    (已安装程序缓存，UTF-16 INI，见 2.4)
    LocalDB.ini                     (内置残留规则库副本，366,566 B)
    SuggestionsList.dbu             (建议/已知名称列表，UTF-16 行文本)
```

用户已有运行目录（`学习资料\Hibit\HiBitUninstaller\`）里还能看到完整运行后的文件树（见 2.3）。

### 2.2 `Settings.ini` 格式与已观察键【实测】

- UTF-16 LE 带 BOM，`\r\n` 换行；整体是**仿 `.reg` 导出**的 INI：

```ini
[HKEY_CURRENT_USER\SOFTWARE\HiBit Uninstaller Temp\]
Sec=

[HKEY_CURRENT_USER\SOFTWARE\HiBit Uninstaller Temp\Uninstaller\]
Sec=
WidthForm,Integer=1010
HeightForm,Integer=652
TopForm,Integer=226
LeftForm,Integer=519
Language,String=ChineseSimLang
LanguageID,Integer=6
SearchEngine,String=https://www.baidu.com/s?wd=
View,Integer=0
Color,Integer=-1
FontSize,Integer=9
...
```

- 每个节对应一个伪注册表键（固定前缀 `HKEY_CURRENT_USER\SOFTWARE\HiBit Uninstaller Temp\` + 子键）；属性写成 `名称,类型=值`，类型见 `Integer / String / Binary`（`Binary` 为十六进制串，如 `VSTCHeader` 的列宽状态）。
- 已观察子键（不同工具各自保存窗口/列宽/选项）：
  - `\`（根）、`\Uninstaller\`、`\Browser Extension\`、`\Context Menu Manager\`、`\Junk Files Cleaner\`、`\Registry Cleaner\`、`\Scheduler Task Manager\`、`\Services Manager\`、`\UBackup Manager\`、`\UStartup Manager\` 等。
- 已观察键举例：
  - 卸载器：`WidthForm/HeightForm/TopForm/LeftForm`、`Column0..`、`FontSize`、`View`、`SortedColumn`、`Descending`、`Color`、`Language`、`LanguageID`、`SearchEngine`；
  - 垃圾清理：`AutoScan`、`Temporary24`、`Prefetch7Day`、`MemoryDump2Day`、`RecycleBin24`、`CheckBox0..31`（分类勾选状态）、`LastScan`（字符串，含上次扫描时间/清理文件数/释放空间）；
  - 注册表清理：`AutoScan`、`LastScan`（上次扫描时间与解决问题数）、`CheckBox1..`；
  - 备份管理：`AutoDeleteBackup`（是否自动删 7 天前备份）。
- 非便携（用户目录）模式：以真实 `HKCU\Software\HiBit Uninstaller` 下同名键值保存；数据文件则放到 `%APPDATA%\HiBit Uninstaller\`。
- **对 WinAtelier 的启示**：不要模仿其“伪注册表 INI”；M2 统一用 `data\m2\settings.json` 等自有 JSON 结构，但保留其**按工具分组、按窗口保存几何与列宽、按分类保存勾选状态**的模型。

### 2.3 运行期数据文件

目录根：`<数据目录>` = exe 旁的 `HiBitUninstaller\`（便携）或 `%APPDATA%\HiBit Uninstaller\`（用户模式）。已实测的完整目录（用户先前运行留下的副本，已拷贝到 `.work/re_hitbit/runtime_data/`）：

```
HiBitUninstaller\
  Settings.ini                             13,984 B   UTF-16 伪注册表导出
  listsvc.dbs / listdrv.dbs / listConM.dbs / ListTskM.dbs   服务/驱动/连接/任务缓存（二进制或带分隔文本）
  Junk Files Cleaner\Exlist.dbs            垃圾清理忽略列表（UTF-16）
  Registry Cleaner\Exlist.dbs              注册表清理忽略列表
  Registry Cleaner\Backup\Backup dd-mm-yyyy_hh,nn,ss (N).ini   注册表清理前备份（仿 reg 导出）
  StartUp Manager\listss.dbs               启动项缓存
  Uninstaller\
    ListCach.dbu                           程序列表缓存（UTF-16 INI）
    ListN.dbu                              当前 Uninstall 键全量列表（UTF-16 行）
    ListHideUn.dbu                         从主列表隐藏的程序
    LocalDB.ini                            内置残留规则（与 RCDATA 11768 相同）
    SuggestionsList.dbu                    建议名称列表
    ChineseSimLang.ini                     当前语言包（资源解包）
    Icon24.dat / Icon32.dat                TImageList 流（24/32 像素图标缓存）
    InstallMonitor\InstallMonitorLogs\*.ini  安装监控日志（INI 段）
    InstallMonitor\Ignorelist.dbs          安装监控忽略列表
    Reports\Report_dd-mm-yyyy_hh,nn,ss.txt 卸载/清理报告（纯文本）
```

其它代码中出现过的文件/路径（静态字符串，不一定每个版本都会生成）：

- `Uninstaller\ListHideUn.dbu`、`Uninstaller\ListCach.dbu`、`Uninstaller\ListN.dbu`、`StoreAppsList.dbu`、`ListWinUpdate.dbu`、`listBrow.dbs`、`listConMAll.dbs`、`FileList.dbu`、`FolderList.dbu`、`Folderlist.dbu`、`FileList.dbu`、`FileList.txt`、`BackupFiles.zip`、`Registry.ini`；
- `Junk Files Cleaner\CustomClean.dbs`、`Masklist.dbs`；`Shortcuts Cleaner\FList.dbs`、`Iglist.dbs`；`Empty Folder Cleaner\FList.dbs`、`Iglist.dbs`；
- `HiBitUninstaller\Settings.ini`、`%APPDATA%\HiBit Uninstaller\...`、`%USERPROFILE%\AppData\Roaming\HiBitSoftware\HiBit Uninstaller`（品牌目录名变体，兼容旧版）。

### 2.4 `ListCach.dbu`：已安装程序缓存的字段模型【实测】

UTF-16 LE、带 BOM 的 INI；**节名 = 完整卸载注册表键路径**，如：

```ini
[HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\7-Zip]
Name=7-Zip 26.06 (x64)
Date=2026/12/14
Size=5.64 MB
Type=64 位
Version=26.06
Publisher=Igor Pavlov
Comments=
UninstallString="D:\7-Zip\Uninstall.exe"
IconPath=D:\7-Zip\7zFM.exe
SizeR2=5899436
SizeR=5761
DateTime=7300170922
Date2=14/12/2026
IconIndex=2
Path=D:\7-Zip\
CDate=14/12/2026 16:10:17
```

字段含义（实测字段名 + 与注册表值的对应关系）：

| 字段 | 含义 | 来源/换算 |
|---|---|---|
| 节名 | 卸载项注册表键 | 三个根之一（见 §3.1） |
| `Name` | 显示名称 | `DisplayName` |
| `Date` | 安装日期（列表显示） | `InstallDate`（`YYYYMMDD`）格式化 `YYYY/MM/DD`；缺失用注册表键最后写入时间/`CDate` 推断【推断】 |
| `Date2` | 备用日期（dd/mm/yyyy） | 同上，排序/显示使用 |
| `DateTime` | 时间戳数值 | 文件时间（FT）或注册表时间转换；用于排序【推断】 |
| `Size` | 人类可读大小 | `EstimatedSize`（KB）换算（>1024 进 MB/GB） |
| `SizeR` | 原始大小（KB） | `EstimatedSize` |
| `SizeR2` | 字节大小（≈ SizeR×1024） | `EstimatedSize×1024`（7-Zip 例：5761 KB→5,899,264；`SizeR2=5,899,436` 略有差异） |
| `Type` | `64 位` / `32 位` | 来自枚举根：HKLM 64 位视图→64 位；WOW6432Node→32 位；不可判定时按 `ProgramFiles` 路径推断【推断】 |
| `Version` | 版本 | `DisplayVersion` |
| `Publisher` | 发布者 | `Publisher` |
| `Comments` | 备注 | `Comments` |
| `UninstallString` | 卸载命令 | `UninstallString`；`WindowsInstaller=1` 时可能构造为 `MsiExec.exe /X{...}` |
| `IconPath` | 图标文件 | `DisplayIcon` 解析（去掉 `,索引`、引号；`.ico`/`.exe`/`.dll`） |
| `IconIndex` | 图标索引 | `DisplayIcon` 的 `,N` 部分 |
| `Path` | 安装目录 | `InstallLocation`（缺失时取 UninstallString 可执行文件目录【推断】） |
| `CDate` | 显示创建/安装时间 | 字符串 `dd/mm/yyyy HH:MM:SS`（与注册表键创建时间或 `InstallDate` 关联）【推断】 |

`Uninstaller\ListN.dbu`（3,899 字符 / 7,800 字节）实测是逐行 UTF-16 的卸载键路径（**全大写**），用于与上次快照比对找出「最近安装」；`SuggestionsList.dbu` 是逐行的程序名/发行商建议列表（前缀 `7-Zip 26.06 (x64)`、`Advanced Micro Devices, Inc...`）。

### 2.5 其它数据文件格式（实测摘要）

| 文件 | 编码 | 观察到的格式 |
|---|---|---|
| `LocalDB.ini`（内置残留规则） | UTF-16 LE | INI；`[显示名\|发布者\|安装ID/标识]` 节；键 `Folder/File/RegKey/RegValue/Shortcut/Startup/ContextMenu/Service/Task`；值**每字符 +0x2E（mod 256）** 混淆，可无损解码 |
| `Registry Cleaner\Backup\Backup <ts> (N).ini` | UTF-16/ANSI 仿 reg 导出 | `[HKEY_...]` 节；`Sec=`；`值名,类型=数据`，默认值写作 `,类型=数据`（例：`,String={E920...}`）；用于「Restore」还原 |
| `Uninstaller\Reports\Report_<ts>.txt` | UTF-8/系统 ANSI | 首行时间、第二行程序名、分隔线；之后逐行「`<动作成功/失败本地化文案> = <对象路径>`」，如 `删除文件成功 = C:\Windows\prefetch\直播伴侣.EXE-....pf` |
| `InstallMonitor\InstallMonitorLogs\*.ini` | INI | 段名/键：`ProgramKey`、`HKEY_...`、`File/Folder`、`Registry`、`Shortcut`、`Services` 等（代码字符串可见） |
| `Exlist.dbs` 等忽略表 | UTF-16 行文本 | 每行一条路径/规则（例：`C:\Users\Administrator\AppData\Local\Temp\OpenSSL...`） |
| `Icon24.dat` / `Icon32.dat` | Delphi 二进制流 | `TPF0 ... TImageList` 组件流（从 `0x0A 0x54 0x49 0x4D 0x41 0x47 0x45...` 即 `TPF0 TImageList` 开始） |
| `listConM.dbs` / `listsvc.dbs` 等 | 混合 | `listConM.dbs` 头部可见 `DesktopBackground\shell\.SpotlightLearnMoreC:\Windows\System32\shell32.dll...`（以 `\0` 或分隔符串联的缓存字符串），非关键格式，M2 不复用 |
| 备份 `.dbh` | ZIP（System.Zip） | 由 `Registry.ini` + `BackupFiles.zip` + `FileList.txt` 组成；`FileList.txt` 行格式形如 `Folder\|...` / `File\|...`（字符串 `Folder\|`、`FileList.txt`、`BackupFiles.zip` 可见）；**容器内部布局为推断** |

---

## 3. 主窗口 `TUninstaller`

### 3.1 布局（DFM + 实测截图，1600 宽下窗口 1010×652 左右）

从上到下（DFM 顺序与实测截图对应）：

1. **横幅图** `img1`（989×104，顶部对齐、随宽度拉伸）：左侧 HiBit 图标 + 产品名；右侧一行**系统信息**（实测：`AMD Ryzen 7 5800X3D 8-Core Processor, NVIDIA GeForce RTX 3070, 15.6 GB 的可用内存`；下一行 `Windows 11 Professional (64 位) 运行时间: 2 小时 17 分 0 秒`）。数据来自 WMI/注册表/`GetTickCount` 类接口【推断，实测可见】。
2. **右上角控件**：7 个 16×16 配色圆点（`DefImage` 蓝、`RedImage` 自定义、`OreImage` 橙、`YelImage` 黄、`GreImage` 绿、`PerImage` 紫、`GrayImage` 灰）；`rkGlassButton1`=工具菜单、`rkGlassButton3`=设置菜单、`rkGlassButton2`=关于；**搜索框** `ButtonedEdit1`（占位 `搜索...`，右侧清除按钮）。
3. **程序列表** `ListView1`（`vsReport`，可切 `vsIcon` 图标视图）：
   - 列（实测 + DFM 隐藏列）：复选框、图标、`程序名`、`安装日期`、`大小`、`类型`、`版本`、`发布者`，隐藏列还有 `Comments`、`Uninstall String`、`Icon Path`、`Reg Entrie`、`Raw Size`、`Raw Date`、`Raw Date 2`、`LogAddress`、`Path`。
   - 特性：行选择高亮、复选框支持多选、列头点击排序（数据排序 `stData`）、右键列头弹列显隐菜单、列表右键菜单、双击=卸载、拖放 `.exe`/`.lnk` 到窗口=按文件卸载/定位【实测文案 `Support drag and drop to Uninstall the program`；拖放目标行为部分推断】。
   - 安装日期实测显示 `2026/12/14 (6 天前)`：日期 + 相对时间（`Today`、`N 天前`、月/年），文案键见 `en.ini` Messages（`DayAgo/DaysAgo/Today/Yesterday/...`）。
4. **底部左侧面板** `Panel1`（高 81）：
   - 左：`ImageIcon`（当前选中程序 36×38 图标）。
   - `GroupBox2`（三行信息）：`Publisher/Version/Install Date` 与 `Install Location/Registry Entry/Website` 标签（未选中显示 `N/A`）；实测截图中显示 `安装位置: D:\7-Zip\`、`注册表项: HKEY_LOCAL_MACHINE\...\Uninstall\7-Zip`、`网站: N/A`，均为可点击链接（点位置/注册表/网站打开对应项）。
   - 选中统计：`SelectedPanel` → `SelectedLabel`（如 `N 个程序已选择，总大小 ...`，键 `SelProgram`）；`Button1`=`卸载所选项`（有勾选时出现）、`SelectNoneButton`=`取消选择`。
5. **状态栏** `StatusBar1`：`总计: N 项`、`大小: X`（所有项 EstimatedSize 之和；实测出现 `117 GB`，说明对异常大的 EstimatedSize 未做上限）、拖放提示、`捐赠` 链接按钮。

### 3.2 列表右键菜单（`PopupMenu1`，静态 + 实测中文截图）

| 菜单项（英文枚举） | 行为 | 备注 |
|---|---|---|
| Uninstall Selected / Uninstall | 对勾选的/当前项执行卸载流程（§4） | 双击行同 Uninstall |
| Modify | 运行 `ModifyPath`（MSI 为 `MsiExec.exe /I{ProductCode}` 或 `msiexec /I` 变体） | 【推断】 |
| Force Removal | 打开 Force Uninstall 并带入该程序信息（§5） | |
| Show Log File / Delete Log File | 若该项带安装监控日志：打开/删除日志文件 | `TLogSaveForm` 等 |
| Delete Entries | 删除卸载注册表项（确认框 `Are you sure you want to remove this entry?`），并清理关联项【推断】 | |
| Edit Info | 打开 `TEditInfoForm`：修改 Name/Publisher/Comments/图标（`Change icon`），确认/取消 | 持久化方式未在数据文件中直接确认（推断写回覆盖表或注册表自建键，见 §13） |
| Hide From List / Hide Selected From List | 把项写入 `ListHideUn.dbu` 并从主列表隐藏；可在「程序组件管理器 → Show in Main List」恢复 | |
| Select All / Select None | 全选/全不选（区分当前显示 vs 全部） | |
| Refresh | 重新扫描注册表并重读缓存 | |
| View By → Icons / Details | 切换 `ListView` 的 `vsIcon`/`vsReport` | 保存 `View` 设置 |
| Open Registry Key | 打开 `regedit.exe` 并定位到该项键 | 或 `regedit /m` 等（推断） |
| Installation Folder | 资源管理器打开 `InstallLocation` | 目录不存在时提示 |
| Program Website | 打开 `URLInfoAbout` | |
| Search Online | 用设置中的搜索引擎打开 `"<程序名>"` 搜索 URL（默认 Google；可选 Bing/DuckDuckGo/Yandex/Baidu） | URL 模板见 §3.4 |
| Copy Name to Clipboard | 复制显示名 | |
| Export List to… | 打开 `TExportForm`（§3.5） | |

### 3.3 工具菜单 `PopupMenuTools`（`工具` 按钮）

24 项，按 DFM 顺序：

| 分组 | 菜单项（中文实测/英文字符串） | 打开窗体 | 命令行开关（见 §9） |
|---|---|---|---|
| 卸载 | 强制卸载（Force Uninstall） | TForceUninstallForm | `/FORCE` |
| 卸载 | 安装监控（Installation Monitoring） | TInstallMonitorForm | `/INSTALL` |
| 卸载 | Windows 商店应用管理（Windows Store Apps Manager） | TWindowsAppForm | `/STOREAPP` |
| 卸载 | 程序组件管理（Program Components Manager） | TProgramComponentsForm | `/COMPON` |
| 卸载 | Windows 更新管理（Windows Updates Manager） | TWinUpdateForm | `/WINUPDATE` |
| 卸载 | 浏览器扩展管理（Browser Extension Manager） | TBrowserExtForm | `/BROWSER` |
| 清理 | 注册表清理（Registry Cleaner） | TRegistryCleanerForm | `/RCLEAN` / `/RClean` |
| 清理 | 垃圾文件清理（Junk Files Cleaner） | TJFCleanerForm | `/JCLEAN` / `/JClean` |
| 清理 | 空文件夹清理（Empty Folder Cleaner） | TEmptyFolderForm | `/ECLEAN` / `/EClean` |
| 清理 | 快捷方式清理（Shortcuts Cleaner） | TShortcutFixerForm | `/SCLEAN` / `/SClean` |
| 查找 | 文件与注册表查找（File & Registry Finder） | TFileRegFinderForm | `/FIND` |
| 查找 | 重复文件查找（Duplicate File Finder） | TDuplicateFileFinderForm | `/DUPL` |
| 磁盘 | 磁盘分析（Disk Analyzer） | TDiskAnalyzerForm | `/DISK` |
| 安全 | 文件粉碎（File Shredder） | TFileShredderForm | `/SHRED` |
| 系统 | 进程管理（Processes Manager） | TProcessesManagerForm | `/PROCESS` |
| 系统 | 连接管理（Connection Manager） | TConnectionManagerForm | `/CONN` |
| 系统 | 启动项管理（Startup Manager） | TStartupManagerForm | `/STARTUP` |
| 系统 | 服务管理（Services Manager） | TServicesForm | `/SERVICE` |
| 系统 | 计划任务管理（Task Scheduler Manager） | TScheduleTaskFrom | `/TASK` |
| 系统 | 右键菜单管理（Context Menu Manager） | TContextMenuForm | `/MENU` |
| 系统 | 系统还原管理（System Restore Manager） | TSysRestoreForm | `/RESTOR` |
| 杂项 | 备份与报告管理（Backups & Reports Manager） | TBackupForm | （未观察到开关） |
| 杂项 | 工具快捷方式管理（Tools Shortcut Manager） | TToolsshortcutForm | （未观察到开关） |
| 杂项 | 检查更新（Check for updates） | TUpdateForm | `-updater`?（见 §9） |

### 3.4 设置菜单 `PopupMenuSettings`（`设置` 按钮）

- **语言（Language）**：子菜单列出：
  English、Arabic、Brazilian Portuguese、Chinese Simplified、Chinese Traditional、Danish、Dutch、French、German、Hebrew（标注 `*Developing`）、Hungarian、Italian、Korean、Persian、Polish、Russian、Slovenian、Spanish、Swedish、Turkish、Vietnamese。
  → 内置 21 份语言资源（与菜单一致；希伯来语在菜单标注 `*Developing`；见附录 B），资源 ID 与语种：`10984=ar, 11470=zh-CN, 11500=zh-TW, 11530=da, 11552=nl, 11586=en, 11610=fr, 11632=de, 11654=he, 11676=hu, 11704=it, 11728=ko, 11870=fa, 11926=pl, 11948=pt-BR, 11980=ru, 12004=sl, 12032=es, 12074=sv, 13954=tr, 14118=vi`。
  选语言后即时加载 INI（每节 `[窗体名]`、`控件名.属性=文本`），并复制到 `Uninstaller\<LangName>.ini`；设置写入 `Language`（如 `ChineseSimLang`）与 `LanguageID=6`（中文简体）。
- **主题（Themes）**：Windows Default / Windows 11 Dark / Windows 10 SlateGray / Carbon / Tablet Dark / Cobalt XEMedia / Iceberg Classico / Luna（对应 7 套 `VCL_STYL` + Windows 默认）；另有主横幅上的 7 个自定义强调色圆点（保存为 `Color` 数值）。
- **默认搜索引擎（Default Search Engine）**：Google / Bing / DuckDuckGo / Yandex / Baidu，保存为 `SearchEngine`：
  实测保存值 `https://www.baidu.com/s?wd=`；静态字符串中模板：
  `https://www.google.com/search?q=`、`https://www.bing.com/search?q=`、`https://duckduckgo.com/?q=`、`https://yandex.com/search/?text=`、`https://www.baidu.com/s?wd=`。
- **Add Uninstaller to Context Menu**：在 `exefile\shell\HiBitMonitor` / `Msi.Package\shell\HiBitMonitor` 之类位置写右键「用 HiBit 卸载器卸载/安装监控」动词（DFM 中 `Msi.Package\shell\HiBitMonitor\command`、`exefile\shell\HiBitMonitor\command` 字符串；菜单项文案实际为 `Add Uninstaller to Context Menu` 与 `Add Install Monitor to Context Menu`）。
- **Add Install Monitor to Context Menu**：同上，注册「用 HiBit 安装监控安装」动词（带 `/INSTALL`）。
- **Reset Settings**：确认框 `Are you sure you want to Reset Settings?`，复位所有设置为默认。
- **Backup Settings / Restore Settings**：导出/导入 `.dbh`（`Hibit Backup File(*.dbh)`），用于整体备份设置与数据。
- **Cleanup && Exit**（`Cl1`，DFM 默认隐藏）：确认 `Are you sure you want to remove backup and config information and exit the program?`，清理备份与配置后退出。

### 3.5 导出列表 `TExportForm`

- 列选择（复选框）：Name、Install Date、Size、Type、Version、Publisher、Comments、Uninstall String。
- 导出格式（单选）：HTML File / Text File / CSV File；HTML 可设 `Page Color`（`ColorButton`），字段分隔符 `Separator`。
- 按钮 `Export` / `Close`；导出路径通过保存对话框（DFM `SaveDialog1` 过滤器 `Text File(*.txt)|*.txt` 等）。

---

## 4. 已安装程序采集（主列表）

### 4.1 注册表扫描根（静态）

- `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall`
- `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall`
- `HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall`
- （代码里还出现 `HKEY_CURRENT_USER\SOFTWARE\WOW6432Node\...` 变体与 `HKEY_CLASSES_ROOT\Installer\Products`、`Software\Microsoft\Installer\Products`、`Installer\UserData` 等，用于**程序组件/MSI 信息补全**。）

### 4.2 读取的值（静态 + ListCach 实测）

`DisplayName`、`UninstallString`、`QuietUninstallString`、`InstallLocation`、`DisplayIcon`、`DisplayVersion`、`Publisher`、`Comments`、`InstallDate`、`EstimatedSize`、`URLInfoAbout`、`ModifyPath`、`SystemComponent`、`ParentKeyName`、`ParentDisplayName`、`WindowsInstaller`、`ReleaseType`、`InstallSource`、`NoRemove`、`ParentDisplayName`。

### 4.3 过滤/归类规则

- **主列表**：有 `DisplayName`；`SystemComponent=1` 的项不在主列表（进入「程序组件管理器」）；`ParentKeyName`/`ParentDisplayName`（更新/子组件）默认不显示【推断：`ParentDisplayName` 纳入组件管理器】；隐藏表 `ListHideUn.dbu` 中的键不显示；无 `UninstallString` 的项也显示（如 System 组件/无卸载器的条目，仍可 Force/Delete Entries，实测主列表中存在如 `AMD Chipset Software` 等只能管理的信息项——具体过滤细节以实测为准）。
- **程序组件管理器**（`TProgramComponentsForm`）：使用同一套枚举但 **包含 `SystemComponent=1`** 的项 + 被隐藏项；操作列有 `Show in Main List`（恢复隐藏）。
- **Windows Installer 项**：`WindowsInstaller=1` 时若需要构造卸载命令，使用 `MsiExec.exe /X<注册表子键名（ProductCode）>`；`Modify` 用 `MsiExec.exe /I...`【推断】。

### 4.4 派生字段映射

见 §2.4 表格（`Name/Date/Date2/DateTime/Size/SizeR/SizeR2/Type/Version/Publisher/Comments/UninstallString/IconPath/IconIndex/Path/CDate`）。

- **大小**：`EstimatedSize` 单位 KB；`Size` 字符串按 1024 进 GB/MB/KB 格式化（实测 `5.64 MB` ↔ `5761 KB`；`7-Zip` 示例 5.64 MB ≈ 5,761 KB）。
- **安装日期**：优先 `InstallDate`（8 位 `YYYYMMDD`）；缺失时取 `CDate`/注册表键时间。列表显示 `YYYY/MM/DD (相对时间)`。
- **类型**：按视图（64 位=HKLM 原生，32 位=WOW6432Node）判 `64 位`/`32 位`。
- **图标**：`DisplayIcon` → 文件 + 可选 `,index`；缺失时取 `InstallLocation` 下主 exe 或 `UninstallString` 可执行文件【推断】；图标缓存到 `Icon24.dat`/`Icon32.dat`（`TImageList`），列表用 `SHGetFileInfo`/`ExtractIconEx` 取图标。
- **新装检测**：每次扫描后把当前所有 Uninstall 键写 `ListN.dbu`（全大写）；对比上次列表，新出现的项在列表里标 `RecentlyInstalled`（DFM `Messages` 有 `RecentlyIns=Recently Installed`）并可能置顶/高亮【推断：用于提示新装程序】。

### 4.5 搜索与排序

- 搜索框实时过滤（`ButtonedEdit1Change`）：按程序名（推断含发布者）子串匹配，清空恢复；过滤后列表底部选中状态联动。
- 列头排序：`ListView1ColumnClick` + `OnCompare`（`stData`，支持各列数值/日期/字符串排序）；当前排序列/方向写入设置（`SortedColumn`、`Descending`）。
- 列显隐：列头右键菜单 `ColumPopupMenu`（ProgramsName/InstallDate/Size/Type/Version/Publisher/Comments/UninstallString）。

---

## 5. 卸载流程（`TUninstallForm` + 主流程）

### 5.1 入口与确认

- 选中 1 个或多个程序：双击单项=卸载；右键 `Uninstall`/`Uninstall Selected`；底部 `卸载所选项` 按钮。
- 确认框：`Are you sure you want to Uninstall <name>?` / `Are you sure you want to uninstall selected items?`（`QUninstall2`/`Uninstallselected`）。
- 多选卸载：逐项执行并汇总结果。

### 5.2 卸载前选项（`TUninstallForm` 可见控件，英文枚举）

| 控件 | 文本 | 默认 | 说明 |
|---|---|---|---|
| `CheckBoxRestore` | Create a system restore point | 可见性由设置决定，默认未勾选【推断】 | 需要系统还原开启；若禁用弹 `System Restore is disabled. Do You Want to enable it?` |
| `BackCheckBox` | Create backup | 默认勾选（DFM `Checked = True`） | 卸载/清理前备份注册表与文件；`Skip` 可跳过 |
| `CheckBox1` | Advanced Scan | 未勾选 | 更深的残留扫描（扩展规则/耗时）【推断】 |
| `AutoCleanCheckBox` | Automatically Clean Up | 未勾选 | 扫描后自动勾选/自动清理（仍会先显示结果）【推断】 |
| `CheckBoxSilent` | Hide original uninstallation entry (if possible) | 默认勾选，通常隐藏 | 卸载完成后删除/隐藏原卸载注册项 |
| `CheckBoxLog` | Use log File | 默认勾选 | 若存在安装监控日志（`LogAddress`/日志目录对应项），用日志精确勾选残留 |
| `CheckBoxOpenReport` | Open report file after cleanup | 未勾选 | 清理完成后打开报告文件 |
| `Label6` | Stop waiting | 隐藏/按需显示 | 停止等待原卸载程序（不再等其退出即进入扫描） |
| `Label7` / `SkipBackupButton` | Skip | 隐藏/按需显示 | 跳过备份/还原点创建 |

其余标签：`Label3=Ready`、`CheckBoxLog` 等；`ButtonStart=Start`、`ButtonScan=Scan`、`ButtonClose=Cancel`、`ButtonRemov=Finish`。

### 5.3 原卸载程序执行

1. **命令解析**：
   - `UninstallString` 原样（可能含引号、参数、`MsiExec.exe /I{...}` / `RunDll32` 等）；
   - `WindowsInstaller=1` → `MsiExec.exe /X{GUID}`；
   - 静默卸载：若勾选/需要静默，追加或替换为内置表中的参数；静态字符串中观察到的「应用名 → 参数」字面量（顺序相邻，配对关系为**推断**）：
     - IrfanView → `/silent`
     - Google Chrome → `/silent /norestart`
     - Brave → `--force-uninstall`
     - Vivaldi / Yandex（自身带 `--force-uninstall` 或类似）【推断】
     - SumatraPDF / XAMPP → `--mode unattended`
     - WinRAR（`/S` 常规，字符串中未见）
     - AIMP → `/AUTO /SILENT`
     - Avidemux VC++ / Spotify / Smart Switch 等
     - Avast Secure Browser → `/SILENT`
     - `--uninstall`（通用）/`--force-uninstall`/`/SILENT`/`/silent`/`-uninstall` 等通用参数
   - MSI 静默可用 `/quiet` 或 `/qn`【推断，未见完整字面量】。
2. **启动与等待**：`ShellExecuteEx`（可见 `ShellExecuteW/ExW` 导入）以管理员身份运行卸载程序；等待其进程退出（可能还有子进程/`msiexec`）；`Label6=Stop waiting` 允许用户中止等待（超时）；`Label7=Skip` 允许跳过备份/还原点步骤。
3. **失败/取消检测**：`ErrorExecut`/`ErrorExecut2`/`ErrorExecutF`（卸载程序不存在）、`UninstallNotFound`、`FailedUninstall`、`QFailUninstall`（失败后问是否重试）、`WrongUninsall` + `QRemoveThem`（原卸载器未清干净/被取消 → 提示仍有注册表与文件残留，问是否移除）。
4. **执行完成后**：自动进入残留扫描（或等待用户点 `Scan`），并把结果以树形显示。

### 5.4 残留扫描（8 大类，静态消息 + 进度文案）

扫描进度提示（依次）：

| 类别（消息键） | 扫描对象 | 说明 |
|---|---|---|
| `ScanFileFol=Scanning Files / Folders...` | 文件/文件夹 → `Files / Folders` | 按安装目录、程序名/发布者、常见残留目录（AppData/LocalAppData/ProgramData/Program Files/开始菜单/桌面等）与规则库匹配 |
| `Scanregistry=Scanning Registry Entries...` | 注册表 → `Registry Entries` | 扫描 `HKCU/HKLM Software\<名称>`、Uninstall 键、Classes、App Paths、MUI Cache、服务/启动等 |
| `ScanShortcuts=Scanning Shortcuts...` | 快捷方式 → `Shortcuts` | 桌面/开始菜单等处的 `.lnk` 指向该程序/安装目录 |
| `ScanStartups=Scanning Startups...` | 启动项 → `Startups` | Run/RunOnce/RunServices/Policies/Startup 文件夹中命令行指向该程序 |
| `ScanService=Scanning Service/Drivers...` | 服务/驱动 → `Service/Drivers` | ImagePath/服务名匹配 |
| `ScanProces=Scanning Running Processes...` | 运行中进程 → `Running Processes` | 映像路径在安装目录/名称匹配的进程 |
| `ScanTask=Scanning Task Scheduler...` | 计划任务 → `Task Scheduler` | COM 枚举任务，Action 可执行文件/参数匹配 |
| `ScanContext=Scanning Context Menu...` | 右键菜单 → `Context Menu` | shell/shellex 命令指向该程序/安装目录 |

- 结束文案：`Completed`、`ItemsFound=items found`（`N items found`）。
- 结果树 `VST`（VirtualStringTree）：两列 `Location`（分组/路径）与 `Data`；带复选框与图标；右键菜单（`BrowsMenu`/`PopupMenu1`）：
  - `Browse...`（定位文件/键）、`Check All`、`Uncheck All`、`Expand All`、`Collapse All`、`Tree View`（切换树/列表模式）、`Check Completed`（只勾选确定项）。
  - 结果按类别分组，父节点可整体勾选/取消（消息 `CheckThisFolder/CheckThisKey/CheckFile /Folder3/Check Registry Entries/Check Shortcut/...` 与 `Uncheck...` 在 `[Messages]` 中有对应文案）。
- `Advanced Scan`：扩大匹配（如按发布者、相似名称、模糊路径规则、LocalDB 规则库全量匹配）；普通扫描可能只做基础匹配【推断】。
- 与日志联动：`Use log File` 勾选时，将安装监控日志记录的项并入扫描结果；`LogAddress` 列保存日志文件名。`LogUninstall1/2`：若程序与其它程序共享日志，提示会同时卸载它们；`LogShow`：显示日志归属程序列表；`AreYouContinue2` 确认。

### 5.5 清理执行

- 用户勾选要删的项 → 点 `Finish`（`ButtonRemov`，或清理按钮）。
- 执行前：
  - `BackCheckBox` 勾选 → 创建备份（`CreatBackup=Creating registry backup...`，`ErrorBackup` 失败提示；`Skip` 可跳过）；备份先导出注册表（`Registry.ini`），再打包被删文件（`BackupFiles.zip` + `FileList.txt`），存入备份区（`.dbh` 容器）。
  - `CheckBoxRestore` 勾选 → 创建系统还原点（`CreatRestore=Creating a system restore point...`；`SRSetRestorePointW` 或 `wmic ... CreateRestorePoint "Created by HiBit Uninstaller (...)"`；若系统还原被禁用询问是否启用 `QSystemRestore`）。
- 执行：
  - 进程先结束（如果进程占用目标文件，先尝试终止匹配的进程/请用户结束）；
  - 删除顺序（由 `MsgDialogForm`、报告文案与菜单字符串可证）：`Terminate Process` → `Delete Services` → `Delete Registry Key` / `Delete Registry Value` → `Delete Task` → `Delete Startup` → `Delete Shortcut` → `Delete File` → `Delete Folder`；失败后继续其它项并累计失败数。
  - 被占用/无法删除的文件：尝试重命名/标记为**重启后删除**（`MoveFileEx(..., MOVEFILE_DELAY_UNTIL_REBOOT)`；字符串 `Some files can not be deleted, they will be deleted after restarting the system.`，`TMsgDialogForm`，带 `Do not show this message again`）。
  - 结果：`CleanupCom=Cleanup is completed`；`ProblemSol=Problems solved:` / `problemSolved=...problems have been solved from ...`；`Leftovers=Leftovers`。
- 报告：写入 `Uninstaller\Reports\Report_<ts>.txt`，逐项记录动作与成功/失败（实测格式见 §2.5）；若勾选则清理完成后自动打开（`CheckBoxOpenReport`）。
- 清理结束：`ButtonRemov` → `Finish` / 关闭对话框；主列表自动刷新（被删的 Uninstall 项消失）。

### 5.6 主列表其它操作

- **Delete Entries**：直接删除选中项的卸载注册表键（不运行原卸载器）；提示 `Are you sure you want to remove this entry?`；可能有备份/无备份差异【推断】。
- **Show Log File / Delete Log File**：如果 `LogAddress` 存在（安装监控日志），打开该日志文本/文件或删除之（`QRemoveLogFile`）。
- **Edit Info**（`TEditInfoForm`）：字段 `Name`、`Publisher`、`Comments`、`Change icon`（选 `.ico/.exe` 并提取图标）、`OK`/`Cancel`。用途：修正主列表显示信息（不改变原程序本身）。**持久化位置未在静态/数据文件中确认**（可能是 `HKCU\Software\HiBit Uninstaller\Uninstaller` 或自身缓存覆盖表）；M2 用自有 JSON 覆盖表（`data\m2\apps-overrides.json`）是等价实现。
- **Hide From List**：把节名/键写入 `ListHideUn.dbu`；程序组件管理器 `Show in Main List` 将其移除（消息 `RestoreHide`）。
- **Force Removal**：打开 Force Uninstall，带入当前程序名/路径（§6）。

---

## 6. 强制卸载（`TForceUninstallForm`）

- 界面：标题 `Force Uninstall (Drag and Drop Support)`；说明文字：`Force Uninstall helps you uninstall a program which cannot be uninstalled in a routine way and clean its residual files thoroughly.`
  - `Program name:` 输入框（`Label NameLabel` + `TEdit Edit1`）
  - `File or Folder Path:` 输入框（`Edit2`，支持拖放）
  - 按钮：`Browse for file`（`Button2`）、`Browse for folder`（`BrowseFolder1`）、`Start`（`StartButton`）、`Close`。
- 流程：
  1. 输入/拖入程序名与安装路径（至少一个；若拖入 exe，自动填路径与名称【推断】）。
  2. `Start` 前若有匹配的原始卸载器：弹 `FoundOriginalUninstal=Program original uninstaller was found, do you want run original uninstaller first?`，可先跑原卸载器；否则 `ScanByForce=Do you want to scan by Force Uninstall?`。
  3. 扫描（与 §5.4 同类的残留）：文件/文件夹（含安装目录内全部内容）、注册表（按名称/路径引用）、快捷方式、启动项、服务/驱动、运行中进程、计划任务、右键菜单；可能弹 `WarningDelete=Warning: All data in this folder will be deleted`。
  4. 展示结果（同 TUninstallForm 的树/列表），勾选 → 清理（同样有备份/还原点、报告）。
  5. 失败重试 `QFailUninstall`。
- 典型用途：卸载器已损坏/缺失的程序、绿色软件残留、已卸载程序的残骸。不能卸载 Store 应用/系统保护组件时应拒绝并提示【推断】。

---

## 7. 安装监控（`TInstallMonitorForm`）

### 7.1 定位与界面

- 标题 `Installation Monitoring`；说明：`Install Monitor detects and logs system changes in installation, which allows you to uninstall the monitored programs completely.`
- 三步页面（DFM 三个 TabSheet，实际以向导状态显示）：
  1. 选择安装程序：`Drag and drop setup file here` + `Select setup file`（也支持把安装程序拖入窗口 / 资源管理器右键「用 HiBit 安装监控安装」→ `/INSTALL "%1"`）。
  2. 执行与操作状态列表（`Operations`）：
     - `Creating first registry snapshot`（创建第一份注册表快照）
     - `Starting file/folder monitoring`（启动文件/文件夹监控）
     - `Executing setup file`（执行安装程序）
     - `Stop file/folder monitoring`
     - `Creating second registry snapshot`
     - `Creating installation log`
     - 右栏 `Important`：`Please, don't run any other setup files, programs or anything else and don't restart your system during the installation of the program!`；`When the installer finishes, please run and close the new application at least once, before clicking "Installation completed".`
     - 按钮：`Installation completed`、`Cancel`。
  3. 结果页：`Installation logged successfully`（`LabelResult`），计数项：`Name(s)`、`Files/Folders`、`Registry Entries`、`Services/Drivers`、`Context Menu`、`Shortcut`、`Startup`、`Task Scheduler`、`Time elapsed`；`This is an update for`（识别为已有程序的更新）；`Merge with other logs`（合并到已有日志/程序）；`Finish`、`Cancel`。
- `Ignore List`（`TInstallMonitorIgnoreForm`、`TAddIgnoreMonitorForm`）：忽略文件/文件夹或注册表键/值（路径、键路径、值名）；列表 `Type / Value`；可增删、刷新。

### 7.2 工作机制（静态证据 + 推断）

- **注册表快照**：安装前后各导出一份（`RegistrySnapshot` 类；`snapshot.etl` 名称字符串出现在相近区域，但导入表中无 ETW 相关 API，更可能是自行命名的临时快照文件【推断】）；差分得到新增/修改的键值（`Registry` 类别）。
- **文件监控**：导入 `ReadDirectoryChangesW`（监听常见目录：Program Files、Program Files (x86)、ProgramData、AppData、Windows、开始菜单、桌面等；或对驱动器根目录递归监听【推断】）；也监控运行中的新进程/服务/任务/快捷方式，以便记录正在安装的组件。
- **执行安装程序**：`ShellExecuteEx` 运行 setup（等待其退出）；安装完成后等待用户启动并关闭新程序至少一次，再点「Installation completed」。
- **生成日志**：写入 `Uninstaller\InstallMonitor\InstallMonitorLogs\<name>.ini`（INI 段：`ProgramKey`、`File/Folder`、`Registry`、`Shortcut`、`Services`…）；主窗口侧显示 `LogAddress`；可被主卸载流程的 `Use log File` 引用，卸载时按日志精确还原/删除。
- **过滤**：忽略列表（`Ignorelist.dbs`）+ 内置白名单：安全软件/驱动发布者（`Kaspersky Internet Security`、`Windows Firewall Control`、`Padvish AV`、`Snagit`、`Silhouette`、`NeuShield Data Sentine`、`Spy Emergency`、`VideoProc Converter AI`、`Babylon`、`CyberLink`、`Proton Mail` 等）与硬件驱动发布者（`NVIDIA`、`Intel Corporation`、`Intel(R) Corporation`、`Conexant`、`Advanced Micro Devices`、`AMD Technologies`、`Hewlett-Packard`、`Qualcomm`、`Realtek`、`VIA Vinyl`、`SoundMAX` 等）——避免把驱动/系统级安装算入日志。
- **与卸载的关系**：有了监控日志的程序，主列表 `LogAddress` 非空；`Show Log File` 可查看；卸载时用 `Use log File` 精确列出要清理项，且可提示日志共享关系（`LogUninstall1/2`）。

### 7.3 对 M2 的实现建议

不装驱动/服务；用「注册表快照差分（`RegSaveKey`/导出比较）+ `ReadDirectoryChangesW` 目录监控 + 进程/服务/任务/快捷方式前后对比」实现同等效果；日志存 JSON（`data\m2\monitor\<id>.json`），在卸载流程中作为额外规则源。

---

## 8. 工具集（逐项规格）

> 每个工具独立窗体，均有类似标题横幅/说明文字/状态栏的布局；下面只列规格要点。未特别标注的菜单项文案来自英文语言包（列在控件旁）作功能定位，实现时用原创中文文案。

### 8.1 Windows Store 应用管理（`TWindowsAppForm`）

- 说明：卸载预装/商店应用。
- 列：`Apps Name, Install Date, Size, Version, Location(隐), RegKey(隐), Raw Size(隐), Raw Date(隐), Publisher, Gid(隐), Icon Path(隐), Color(隐), PackageName(隐), PackageFullName(隐)`。
- 选择：行复选框、`Uninstall Selected`、`Select None`、搜索/过滤；右键：Uninstall / Uninstall Selected / Reinstall / Run / Open in Windows Store / Reset / Open Registry Key / Installation Folder / Copy Name to Clipboard / Report(HTML/Text)。
- 数据源：Store 应用清单（`%ProgramFiles%\WindowsApps\*\AppxManifest.xml` 解析 DisplayName/Publisher/Logo/Version；注册表 `Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages`、`AppxAllUserStore`、`SystemAppData` 等判断安装状态/用户）；缓存 `StoreAppsList.dbu`。
- 动作（静态 PowerShell 命令行）：
  - 卸载：`powershell.exe Remove-AppxPackage <PackageFullName>`
  - 重装：`powershell.exe "Add-AppxPackage -register '<dir>\AppxManifest.xml'"`
  - 重置：`powershell.exe "Reset-AppxPackage -Package <PackageFullName>"`
  - 运行：Shell 激活（`explorer.exe shell:AppsFolder\<PackageFamilyName>!<AppId>` 或 IApplicationActivationManager）【推断】
  - 打开商店页面：`ms-windows-store://pdp/?PFN=<PackageFamilyName>`【推断】
- 报告：HTML/Text。需 Win8+（提示 `Your windows must be 8 or higher to run Windows Store Apps Manager`）。

### 8.2 程序组件管理（`TProgramComponentsForm`）

- 说明：管理「随其它程序一起安装的组件」（隐藏/系统组件）。
- 列同主列表 + 隐藏列 `Location, WebSite, Path`。
- 数据：与主列表相同枚举，包含 `SystemComponent=1` 项以及被隐藏项（`ListHideUn.dbu`）；按钮 `Uninstall Selected`、`Select None`；右键同主列表 + `Show in Main List`（恢复隐藏）、Report(HTML/Text)。
- `RestoreHide` 提示：可在组件管理器里恢复被隐藏项。

### 8.3 Windows 更新管理（`TWinUpdateForm`）

- 列：`Update Name, Update Type, Installed Date, Installed By, Comments`（+ 隐藏列）。
- 数据：WMI `SELECT * FROM Win32_QuickFixEngineering`（`HotFixID`、`Description`、`InstalledOn`、`InstalledBy`、`Caption`）；缓存 `ListWinUpdate.dbu`。
- 动作：`Uninstall`（确认后 `cmd.exe /c wusa.exe /uninstall /KB<编号> /quiet /norestart`【静态前缀 `cmd.exe /c wusa.exe /uninstall /`】）；`More Info`（打开微软支持页，KB 链接【推断】）；`Refresh`；`Report`(HTML/Text)。

### 8.4 浏览器扩展管理（`TBrowserExtForm`）

- 标签页：`Mozilla Firefox`、`Google Chrome`、`Opera`、`Edge`（旧 EdgeHTML）、`Edge`（Chromium）、`Yandex`、`Vivaldi`、`Brave`、`Comodo Dragon`、`Internet Explorer`（共 10 个）。
- 列（各页略有差异）：`Name, Status, Version, Profile, Publisher, Description` + 隐藏 `Path, id/ID, ProfilePath`；IE 页为 `Name, Version, Description`（隐藏 `Path, Data`）。
- 数据源：
  - Chromium 系：`%LocalAppData%\Google\Chrome\User Data`（Chrome）、`%LocalAppData%\Microsoft\Edge\User Data`、`%LocalAppData%\Vivaldi\User Data`、`%LocalAppData%\BraveSoftware\Brave-Browser\User Data`、`%LocalAppData%\Yandex\YandexBrowser\User Data`、`%LocalAppData%\Comodo\Dragon\User Data`、Opera：`%AppData%\Opera Software\Opera Stable` / `Opera Next` / `Opera GX Stable`、`%LocalAppData%\Opera Software\...`；`User Data\Default\Extensions\<id>\<version>\manifest.json`（名称/版本/描述）+ `Preferences`/`Secure Preferences` 判断启用状态；`NativeMessagingHosts` 注册表（`SOFTWARE\...\NativeMessagingHosts`）。
  - Firefox：`%AppData%\Mozilla\Firefox\Profiles.ini` → Profile 目录（`extensions.json`、`extensions\*.xpi`）；含 `LocalCache\Roaming\Mozilla\Firefox` 等 MSIX 路径变体。
  - IE：`HKLM/HKCU\Software\Microsoft\Internet Explorer\Extensions`、`Extension Compatibility`、`Toolbar`、`Browser Helper Objects`、`Windows\CurrentVersion\Shell Extensions\Approved`（工具栏/BHO）。
- 动作：`Uninstall Selected`/`Uninstall`（Chrome 扩展删目录+从 Preferences 移除配置；Firefox 删文件/记录；IE 删注册表键）、`Delete`、`Open Folder`、`Open Registry Key`、`Search Online`、`Refresh`；若目标浏览器在运行则询问关闭（`ChromeClose/FirefoxClose/OperaClose/EdgeClose/IEClose/UCClose/YandexClose`，进程名 `chrome.exe/firefox.exe/opera.exe/msedge.exe/iexplore.exe/vivaldi.exe/brave.exe/dragon.exe/waterfox.exe/floorp.exe/...`）。
- 提示：`GoogleMsg`：避免 Chrome 同步自动装回扩展，请在 Chrome 设置里关闭 `Sync Apps` 与 `Sync Extensions`。
- 缓存：`listBrow.dbs`。

### 8.5 注册表清理（`TRegistryCleanerForm`）

- 界面：左侧分类列表（勾选 + 图标 + 名称），右侧结果列表（列：`Description, Location, Value, Data(隐)`，复选）；底部按钮 `Scan`、`Clean`、`Close`；玻璃按钮 `Restore`（打开 `TRegRestoreForm`，列 `Name, Time, Problems`；`Restore/Remove/Remove all`；从 `Registry Cleaner\Backup\*.ini` 还原）、`Ignore List`（`TExclusionListForm`，列 `Location`，增删刷新）；复选 `Auto scan after start`；状态栏上次扫描时间/结果；分类/结果右键菜单：`Check All / Uncheck All / Check Safe Only / Check / Uncheck / Invert`。
- **14 个扫描分类**（代码中顺序 + 扫描根【静态】）：

| # | 分类（消息键） | 主要扫描根 / 判据 |
|---|---|---|
| 1 | ActiveX/COM Components（`ActivexC`） | `HKCR\CLSID`、`TypeLib`、`Interface`、`AppID`、`ProxyStub`；`InprocServer32`/`LocalServer32` 指向文件不存在 → `ModuleNotExist`；引用无效 GUID → `InvalidCLSID` / `InvalidTypeLib` / `InvalidAppID` / `InvalidProxyStubClsid` / `InvalidProxyStubClsid32` |
| 2 | File Types（`FileTypes`） | `HKCR\.ext`、Classes 文件类型、MIME 数据库；命令/图标/DLL 引用缺失 → `InvalidFileType`、`FileNotExist` |
| 3 | Application Paths（`ApplPaths`） | `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths`（及 WOW6432Node）；默认值 exe 不存在 |
| 4 | Installed Programs（`InstalledPrograms`） | `HKLM/HKCU ...\Uninstall`（及 WOW6432Node）；`UninstallString` 指向程序不存在 → `UninstallnotExist`，`SystemComponent` 等 |
| 5 | Help Files（`HelpFiles`） | `SOFTWARE\Microsoft\Windows\Help`、`HTML Help`（含 WOW6432Node）；CHM/HLP 文件缺失 |
| 6 | History List（`HistoryList`） | `Explorer\ComDlg32`、`WordWheelQuery`、`StreamMRU`、`RecentDocs` 等 MRU 值（`MRUhistory`） |
| 7 | Shared DLLs（`SharedDLLs`） | `SOFTWARE\Microsoft\Windows\CurrentVersion\SharedDlls`（及 WOW6432Node）；路径不存在 |
| 8 | Fonts（`Fonts`） | `SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`（及 WOW6432Node）；字体文件不存在 |
| 9 | Firewall Rules（`FirewallR`） | `SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules`；程序路径不存在 → `Invalidfirewall` |
| 10 | Startup programs（`StartupP`） | Run/RunOnce/RunOnceEx/RunServices/RunServicesOnce/Policies\Explorer\Run（HKLM、HKCU、WOW6432Node、`.DEFAULT`）；文件缺失/空值/被劫持 → `InvalidStartup`、`EmptyStartup`、`Hijacked` |
| 11 | Sounds and Appevents（`SoundsAppevents`） | `AppEvents\Schemes`；声音文件缺失 → `SoundNotExist` |
| 12 | Windows Services（`WinServices`） | `SYSTEM\CurrentControlSet\Services`；ImagePath 文件不存在 → `ServiceNotExist` |
| 13 | Context Menu（`Contextmenu`） | `*`, `AllFilesystemObjects`, `Directory`, `Folder`, `Drive`, `exefile`, `lnkfile` 下的 `shell` 与 `shellex\ContextMenuHandlers`/`DragDropHandlers`；命令/处理器 DLL 缺失 |
| 14 | Image File Execution（`ImageExecution`） | `SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\`；Debugger 不存在 |

另：空项清理（`EmptyRegkey=Empty unused registry key`）、`MUICache`（`HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache` 指向不存在文件）等作为细分问题类型出现在结果描述中（代码有 `RegScanMrtCache`、`RegScanMuiCache` 类似方法）。

- 清理：备份当前注册表（`Registry Cleaner\Backup\Backup dd-mm-yyyy_hh,nn,ss (N).ini`，仿 reg 导出，默认导出 64/32 视图若干根）；删除选中键/值；统计 `问题已解决数` 写 `LastScan`；可忽略项写入 `Exlist.dbs`；`Clean` 前确认；`Restore` 从备份还原（可多选）。
- 安全策略：界面有 `Check Safe Only`；安全项=文件引用缺失的 CLSID/App Paths/Uninstall/Help/SharedDlls/Fonts/IFEO 等，高级项=History/MUI/Startup/Services/ContextMenu/Firewall/Sounds（**哪些分类默认勾选未从静态资源中确定**【推断】，WinAtelier 应显式分级并默认只勾安全项）。

### 8.6 垃圾文件清理（`TJFCleanerForm`）

- 两个 Tab：
  - **Common Cleaner**：左侧分类列表（勾选 + 图标 + 名称）+ 结果树（`File Name, Size, Path, Last Accessed`，复选）；按钮 `Scan`、`Clean`、`Close`；菜单：`Check All / Uncheck All / Invert Check`、`Open File Location`、`Ignore this File / Ignore this Folder / Ignore Selected Files`、`Expand All / Collapse All`；顶部 `Recommended`（勾选推荐项）。
  - **Advanced Cleaner**：左侧磁盘列表（`Drives, Capacity, Free Space`，勾选）+ 结果树（`File Name, Size, Path, Last Accessed, Type`）；按用户自定义掩码扫描整盘。
  - 玻璃按钮 `Settings`（`TCustomCleanForm`：`Auto scan after start`；`Only delete Windows temporary files older than 24 hours`；`Only delete Prefetch files older than 7 days`；`Only delete memory dump files older than 2 days`；`Only delete files in Recycle Bin older than 24 hours`；`Common Cleaner` 分类开关；`Custom Files and Folders` 列表 `Path, Type, SubFolder` 可增删）与 `Ignore List`（`TFJIgnoreForm`：`Add Folder/Add File/Delete/Refresh`）。
  - 掩码设置 `TJFSettingForm`：列表 `Mask, Description, Type`（高级清理器的文件掩码集合）。
- **分类（32 个 ID，静态提取）** 与路径/掩码证据（实测/静态字符串）：

| 分类 ID | 含义 | 已观察路径/掩码 |
|---|---|---|
| `TemporaryFiles` | 临时文件 | `%Temp%`、`%systemroot%\temp`、`%systemroot%\SystemTemp`；掩码 `*.tmp, *.temp, *.gid, *.fts, *.ftg, *.---, *.~*, *.??$, *.___, *._mp, *.~mp, *.dmp, CHKLIST.MS, *.?$?, *.??~, *.?~?, chklist.*, mscreate.dir`；可选仅删 24h 以上 |
| `WindowsLog` | Windows 日志 | `%systemroot%\System32\LogFiles`、`...\LogFiles\HTTPERR`、`%systemroot%\System32\sru`、`%systemroot%\System32\WDI`、`%LocalAppData%\Diagnostics`、`%ProgramData%\USOShared\Logs`、`Windows\Logs` 等 |
| `ThumbnailCache` | 缩略图/图标缓存 | `%LocalAppData%\Microsoft\Windows\Explorer`：`thumbcache_*.db`、`iconcache*.db`、`ThumbCacheToDelete`、`IconCacheToDelete` |
| `OldPrefetch` | 旧预读数据 | `%systemroot%\prefetch`（旧 `.pf` / `snapshot.etl`）；可选仅删 7 天以上 |
| `FontCache` | 字体缓存 | `FNTCACHE.DAT`、`GDIPFONTCACHEV1.DAT`、`%systemroot%\ServiceProfiles\LocalService\AppData\Local\FontCache` |
| `SystemCache` | 系统缓存 | `%systemroot%\winsxs\ManifestCache`、`%LocalAppData%\Microsoft\Windows\Explorer`、CryptnetUrlCache（Content/MetaData）、D3DSCache、DeliveryOptimization\Cache、Terminal Server Client\Cache、WebCache、`%systemroot%\rescache`、`%ProgramData%\Microsoft\Windows\Power Efficiency Diagnostics\`、NVIDIA NV_Cache、Intel ShaderCache、TokenBroker\Cache 等 |
| `InstallerCache` | 安装器缓存 | `%systemroot%\Installer\$PatchCache$`、`%ProgramData%\Package Cache`、`%LocalAppData%\Package Cache`、`%AppData%\Microsoft\Installer` |
| `MemoryDumps` | 内存转储 | `%systemroot%\minidump`、`%LocalAppData%\CrashDumps`、`systemprofile\AppData\Local\CrashDumps`；可选仅删 2 天以上 |
| `ErrorReporting` | 错误报告 | `%ALLUSERSPROFILE%\Microsoft\Windows\WER\ReportArchive/ReportQueue/Temp`、`%USERPROFILE%\AppData\Local\Microsoft\Windows\WER\...`、`%ProgramData%\Microsoft\Windows\WER\Temp` |
| `ChkdskFragments` | CHK 碎片 | `*:\*.chk`（Recovered file）【推断覆盖全盘根】 |
| `ObsoleteInstaller` | 过期安装器 | `%systemroot%\Installer\` 中无引用的 `.msi/.msp` 等【推断】 |
| `WindowsUpdate` | Windows 更新缓存 | `%systemroot%\SoftwareDistribution\Download`（含 `DataStore` 判断） |
| `WindowsAppsCache` | Store 应用缓存 | `%LocalAppData%\Packages\Microsoft.Windows.Search_...\LocalState\AppIconCache\100`、`Cortana...\AC\INetCache/AppCache`、`MicrosoftWindows.Client.WebExperience...\EBWebView\Default\Code Cache` 等 |
| `RecycleBin` | 回收站 | `SHEmptyRecycleBin`（可选仅删 24h 以上） |
| `RecentDocument` | 最近文档 | `%AppData%\Microsoft\Windows\Recent`【推断】 |
| `Clipboard` | 剪贴板 | （实现未确认，可能清空剪贴板/临时剪贴板文件）【未确认】 |
| `Custom` | 自定义 | `CustomClean.dbs` 的路径/文件/子目录开关 |
| `IECache` | IE 缓存 | `%LocalAppData%\Microsoft\Windows\INetCache`、`Temporary Internet Files`、`Packages\windows_ie_ac_001\AC\INetCache`、`Feeds Cache`、`WebCache` |
| `EdgeCache` | 旧 Edge 缓存 | `%LocalAppData%\Packages\Microsoft.MicrosoftEdge_8wekyb3d8bbwe\AC\#!00x\MicrosoftEdge\Cache`、`...\User\Default\TemporaryFiles`、`AppCache`、`Temp`、`IndexedDB` 等 |
| `ChromeCache` | Chrome 缓存 | User Data 下 `Cache`、`Code Cache`、`GPUCache`、`ShaderCache`、`GrShaderCache`、`GraphiteDawnCache`、`component_crx_cache`、`extensions_crx_cache`、`Service Worker` 等【分类 ID 明确，Chrome 具体子路径由同族模式生成】 |
| `FireFoxCache` | Firefox 缓存 | Profiles 下 `cache2`、`startupCache`、`jumpListCache`、`TempState` 等 |
| `OperaCache` / `OperaGX`（同 ID 族） | Opera 缓存 | Opera Stable / Next / GX 的 Cache、Media Cache、GPUCache、ShaderCache、Code Cache、System Cache、temporary_downloads、opcache 等（见字符串清单） |
| `UCCache` | UC 浏览器 | `%LocalAppData%\UCBrowser\User Data_i18n\Default\Cache`、`GPUCache` |
| `YandexCache` / `VivaldiCache` / `BraveCache` / `DragonCache` / `CentBrowserCache` / `360Browser` / `WaterfoxCache` / `FloorpCache` / `ChromiumBased` | 其它 Chromium 系浏览器 | 各 User Data 下通用缓存目录（Cache/Code Cache/GPUCache/ShaderCache/GrShaderCache/Dawn* 等） |
| 浏览器运行判断 | 关闭提示 | `ChromeClose/FirefoxClose/OperaClose/EdgeClose/UCClose/YandexClose/BrowserClose`；`Otherwisecleaned=Otherwise caches Can't be cleaned.`（未关闭则缓存无法清） |

- 清理流程：扫描统计每类文件大小（树节点显示总大小/文件数）；`Clean` 时（先确认）逐类删除，跳过占用文件（`SomeFilesCannotDeleted`），最后态 `CleanupCom`、`Removed N files freeing X`；上次扫描记录写设置 `LastScan`（`上次扫描时间: ... 已删除 X 个文件, 释放了 Y MB 磁盘空间.`）。忽略列表 `Junk Files Cleaner\Exlist.dbs`。

### 8.7 空文件夹清理（`TEmptyFolderForm`）

- 列/树：结果 `Name, Location, Date Created`（+ 磁盘选择列表 `Drives`）；按钮 `Scan`、`Delete`、`Close`；`Check All / Uncheck All`；右键 `Open Folder`、`Ignore this Folder`、`Ignore Selected Folders`。
- 玻璃按钮 `Restore`（`TEmptyFolSettForm` 的 Restore 页：`Name, Time`，可恢复被删空文件夹；菜单 `Restore/Remove/Remove all`）与 `Ignore List`（`Add Folder/Delete/Refresh`）。
- 算法：枚举所选驱动器/目录的文件夹树判定**无任何文件且无子目录**（或只剩空子目录——递归自底向上）；默认跳过系统/隐藏/关键目录（`System Volume Information`、`$Recycle.Bin`、Windows 目录等）【推断】；删除时记录到恢复列表（仅记录路径，Restore 重建目录【推断】）；忽略列表 `Empty Folder Cleaner\Iglist.dbs`、`FList.dbs`。

### 8.8 快捷方式清理（`TShortcutFixerForm`）

- 结果：`Location, Data`（无效快捷方式及原因/目标）+ `Drives`；按钮 `Scan`、`Delete`、`Close`；`Check All / Uncheck All`、`Browse...`（指定扫描目录）、`Ignore this File / this Folder / Ignore Selected Items`；玻璃按钮 `Ignore List`（`TShortcatIgnoreListForm`：`Name`，`Add Folder/Delete/Refresh`）。
- 算法：扫描所选磁盘/用户配置/公共目录（桌面、开始菜单、快速启动、任务栏等）中的 `.lnk`（可能含 `.url`【推断】），用 `IShellLink`/`CoCreateInstance` 解析目标路径；目标不存在/驱动器不存在判定为损坏；桌面/开始菜单范围含 All Users 与当前用户。删除前可备份（沿用全局备份/报告）；忽略列表 `Shortcuts Cleaner\Iglist.dbs`/`FList.dbs`。

### 8.9 文件粉碎（`TFileShredderForm`）

- 列表 `Name, Path, Size, Type`（拖放/添加文件/文件夹/右键 SendTo）；`Overwrite method` 下拉（顺序/默认 `US DoD 5220.22-M (E) (3 pass)`；选项：`Zeros`、`Ones`、`Pseudorandom Data`、`RCMP (DSX) (3 pass)`、`US DoD 5220.22-M (E) (3 pass)`、`US DoD 5220.22-M (ECE) (7 pass)`、`Gutmann (35 pass)`）与 `Overwrite passes`（数值 SpinEdit，默认 3；随方法预设）；`Shred`、`Cancel`；勾选 `Add File Shredder to Send To Menu`。
- 算法：打开文件独占写 → 按方法/遍数写满随机/0/1/特定模式 → flush/`FlushFileBuffers` → 重命名临时名/置随机长度 → 删除；目录先递归清空再删目录；大文件用 64KB+ 缓冲多线程（后台线程 `TShredThread` 类名可见）；进度条分别显示当前文件/总进度；不可粉碎时 `The file can not be Shredded.`；字符串 `TShredFreeSpaceBlock`、`Error running external (3rd party) free space shredder` 说明还支持**剩余空间粉碎**（外部/可选功能，未在 UI 发现入口，可能为命令行/隐藏功能）。覆写不可逆，需二次确认。

### 8.10 文件与注册表查找（`TFileRegFinderForm`）

- 两 Tab：`Search Options` / `Search Results`。
- 搜索项（多行文本框，每行一个独立搜索词，最少 3 字符）；选项：`Use Regular Expression`（PerlRegEx）、`Match Case`、`Match Whole String`；目标：`Folder && Files`（`Files`/`Folders` 复选 + 驱动/路径列表 `Drivers`，`Browse...` 添加路径）与 `Registry`（`Keys`/`Values`/`Data` 复选）；`Create backup`、`Create a system restore point`、`Find`（运行/停止）。
- 结果：两棵树（文件命名/位置/大小；注册表 `Name, Location, Data, Category`）+ 详情列 `Description, Path`；`Clean Up`（删除勾选结果）；`Report`（HTML/Text）；`Check All / Uncheck`.
- 行为：文件按名称或内容搜索（正则/普通、大小写/全词）；注册表遍历 HKLM/HKCU/HKCR/HKU 的键名、值名、字符串数据；结果分类、可定位；`Clean Up` 前强确认（提示含文件夹/注册表键将永久删除及其全部子项）。

### 8.11 重复文件查找（`TDuplicateFileFinderForm`）

- 四 Tab：`Scan Options`、`Folders to Scan`、`Ignored Folders`、`Scan Results`。
- 选项：
  - 比较方式：`File Content`（内容相同，MD5）或 `File Properties`（属性相同：`Same File Name`、`Same File Size`、`Same Modified Date`、`Same Create Date`，及 `Compare only files with same extensions`）。
  - 过滤：`File Types`（通配符）、`Ignore Files Larger Than`、`Ignore files smaller than`、`Ignore Read Only Files`、`Ignore System Files`、`Ignore Hidden Files`。
  - 目录：`Folders to Scan` 添加/移除/清空；`Ignored Folders` 添加/移除。
- 结果列：`Name, Location, Size, Modified Date, Create Date, Type, MD5`；树按组（每组重复文件）显示；右侧预览（图片/文本/媒体，`Autoplay` 可选；无预览显示 `No Preview Available`）。
- 选择辅助（右键）：`Invert selections`、`Deselect All`、`Select All`、`Select one file in each group`、`Select newest files in each group`、`Select oldest files in each group`、`Select all files in this folder`、`Select all files in this folder and sub-folders`、`File properties`、`Open file location`、`Open`。
- 扫描三阶段（状态文案）：`Searching For Files` → `Comparing File Attributes` → `Comparing File Contents`；先按大小分组（+属性条件），再对候选做 MD5（`MD5` 列）。
- 删除：`Delete Permanently` 或 `Move to Recycle Bin`；`Delete Files` 强确认（提示将永久删除文件夹/注册表键及其子项）；导出 `HTML/CSV/Text`。

### 8.12 磁盘分析（`TDiskAnalyzerForm`）

- Tab：`This PC`（驱动器列表 `Name, Total Size, Free, Used, Percent`，可加自定义文件夹 `Scan Custom Folder`、`Root`、`Rescan`）、`Scan Results`、`Overview`、`Folder Contents`、`File Extensions`、`File Types`、`File Ages`、`All Contents`。
- 概览（Overview）：`Top Folders`（`Name, Size, Percent`）、`Top Files`、`File Types`（按扩展名分组：`Name, Count, Size, Percent`）、`File Ages`（日期基准可切 `Date Modified/Date Created/Date Accessed`；分桶 `1 Day`、`1 Day - 1 Week`、`1 Week - 1 Month`、`1 Month - 6 Months`、`6 Months - 1 Year`、`Over 1 Year`）。
- 目录树（Folder View）：`Name, Size, Allocated, Files, Folders, % of Parent (Allocated), Type, Date Modified, Date Created, Attributes`；另有按文件/扩展名/文件年龄的明细列表（`Name, Size, Allocated, Percent, File Location, Date Modified/Created/Accessed, Attributes` 等）；顶部分类按钮 `Audios, Videos, Images, Documents, Archives, Other`；复选 `Files`/`Folders`。
- 右键：`Open`、`Open With`、`Open in Windows Explorer`、`Select All`、`Copy Name/Full Path`、`Cut`、`Copy`、`Delete (Recycle Bin)`、`Delete (Permanently)`、`Rename`、`Properties`、`Sort by Name/Size`、`Collapse All`。
- 算法：卷信息 `GetVolumeInformationW`；NTFS 上使用 **`NtfsMftReader` 直接读 MFT**（`FILE` 记录、`Allocated` 分配大小）加速扫描；非 NTFS/受限时回退 `FindFirstFile` 枚举【推断】；结果按目录树聚合，大小/分配/百分比；`Cancel` 中止。

### 8.13 进程管理（`TProcessesManagerForm`）

- 列（20）：`Name, PID, CPU, CPU Time, I/O Total Rate, Memory (Working Set), Description, Path, VirusTotal, Priority, Running time, User Name, Publisher, I/O Priority, I/O Read Rate, I/O Writes Rate, Private Bytes, Handles, Threads, Parent PID`；树形可切（`Tree View` 按父子 PID 分组）；复选 `Hide Microsoft Entries`（隐藏微软签名/路径项）。
- 动作/菜单：
  - `Terminate`、`Terminate Tree`（杀进程树）、`End Task`（`TaskKill`/`EndTask` 等）、`Terminate && Delete File on Reboot`（杀进程并登记重启后删其文件）、`Uninstall`（若属于某已装程序，跳到卸载）。
  - `Affinity`（打开 `TAffinityForm` 选择 CPU 核心）、`Suspend`（`NtSuspendProcess`，再点恢复）、`Priority`（Real Time / High / Above Normal / Normal / Below Normal / Low）、`I/O Priority`（High/Normal/Low/Very Low）。
  - `Freeing Memory`（`EmptyWorkingSet` 清理工作集）。
  - `Properties`（`TProcPropertiForm`：File/Statistics/CPU/I/O/Memory/Other/Threads 分组；字段：Image file name、Priority、User/Kernel/Total time、Private bytes、Peak private bytes、Virtual size、Peak virtual size、Page faults、Working set、Peak working set、Reads/Read bytes、Writes/Write bytes、Other/Other bytes、Handles、Threads、Modules；线程表 `TID, CPU, Context Switches, Running time, Priority`；可 Terminate/Suspend/改优先级）、`File Information`（`TFileInfoForm`）、`File Checksum`（`TFileChecksForm`）、`Scan with VirusTotal`（`TVirustotalScanForm`）。
  - `Open File Location`、`Search Online`、`Copy to Clipboard`（复制行）、`Copy All`、`Copy Name/PID/Description/Path/User Name`。
  - `Refresh`、`Refresh Automatically`、`Block New Processes`（开始监视新进程，期间新出现的进程被结束/阻止；再点停止【推断】）、`Minimize to Tray`、`Open`/`Exit`。
- 基础数据来自 `CreateToolhelp32Snapshot`/`NtQuerySystemInformation`（CPU 时间/句柄/线程/IO 计数）、`QueryFullProcessImageNameW`、`GetVersion`/文件版本资源（Description/Publisher）、`WTS`/令牌（User Name）、CPU 占用率由前后两次 CPU 时间差/间隔计算；I/O 速率同理由 `GetProcessIoCounters` 差分；`OpenProcess` 权限不足时优雅降级为空值。

### 8.14 连接管理（`TConnectionManagerForm`）

- 列：`Name, PID, Local IP, Local Port, Remote IP, Remote Port, Download Speed, Upload Speed, Received, Sent, Path`（树按进程分组，`Hide apps without active connection` 勾选）。
- 数据：`GetExtendedTcpTable`（TCP IPv4/IPv6，含 PID）、`GetPerTcpConnectionEStats`（每连接收/发字节 → 差分算速率与累计）、进程名/路径由 PID 反查。
- 动作：`Close Connection(s)`（`SetTcpEntry` 删除 TCP 连接，管理员）、`Terminate Process`、`Uninstall`、`Ping`（`cmd /K ping <远程IP>`，IPv6 `ping -6`）、`Block All Connections`（未确认内部机制：推断持续关闭所有活动连接或防火墙阻断）、`Flush DNS Cache`（`DnsFlushResolverCache`）、`Refresh`、`Search Online`、`Open File Location`、`Scan with VirusTotal`、`File Information`、`File Checksum`、`Copy`、`Expand All / Collapse All`、`Minimize to Tray`。

### 8.15 启动项管理（`TStartupManagerForm`）

- 列：`Name, State(隐), Description, Command Line, Publisher, Registry Entries(隐), Path(隐), Gid(隐), Startup Impact, VirusTotal`；复选 `Hide Microsoft Entries`（若有）；按钮 `Create`、`Refresh`、`Close`。
- 数据来源（15 个可创建位置 + 额外检测）：
  - 注册表：HKLM 与 HKCU 的 `Run`、`RunOnce`、`RunOnceEx`、`RunServices`、`RunServicesOnce`、`Policies\Explorer\Run`；WOW6432Node 对应项；`.DEFAULT\...\Run`；
  - 启动文件夹：`All Users`（`%ProgramData%\Microsoft\Windows\Start Menu\Programs\StartUp`）与当前用户；
  - 另从消息键看到 `WinlogonReg`（Winlogon Shell/Userinit）与 `LoadReg`（`HKCU\...\Windows\CurrentVersion\Run` 之外的 `Load`/`Run` 等），主列表也可能纳入 Winlogon/Windows Load；
  - `StartupImpact` 列由系统启动影响估算（CPU at startup / Disk I/O at startup；消息键 `CPUStartup/DiskStartup/Severe/Critical/High/Medium/...`）。
- 动作：`Delete`、`Edit`（`TEditStartupForm`：Name/File Path/Command/Move to 位置）、`Uninstall`（定位所属程序）、`Open Registry Entry`、`Open File Location`、`Search Online`、`Scan with VirusTotal`、`File Information`、`File Checksum`、`Copy to Clipboard/Name/Description/Command Line/Publisher`、`Report`（HTML/Text：`HiBit Startup Manager Report`）。
- `Create`（`TAddStartupForm`）：文件浏览、Name、File Path/Command、位置下拉（上述 15 项，或 Advanced 选择当前用户/所有用户）；校验：字段必填、名称查重（`StartupExist`/`ChangeStartupName`）。
- 缓存 `StartUp Manager\listss.dbs`；写操作可能需要提权（HKLM/All Users）。

### 8.16 服务管理（`TServicesForm`）

- 两 Tab：`Services` 与 `Drivers`；列：`Service Name / Driver Name, Display Name, Status, Type, Command Line, Publisher, VirusTotal`；复选 `Hide Microsoft Entries`；按钮 `Create`、`Refresh`、`Close`。
- 数据：SCM（`OpenSCManager`/`EnumServicesStatusEx`/`QueryServiceConfig`；驱动用 `SERVICE_DRIVER` 枚举/`EnumServicesStatusEx`）或注册表 `SYSTEM\CurrentControlSet\Services`；状态：Running/Stopped/Paused/Wait(Start/Stop Pending)/Not Installed；启动类型：Boot Start / System Start / Automatic / Manual / Disabled；服务类型：Own Process / Share Process / Interactive Process / FS Driver 等；错误控制：Critical/Severe/Normal/Ignore。
- 动作：`Start`/`Stop`（`StartServiceW`/`ControlService`）、修改启动类型（`ChangeServiceConfigW`）、`Delete`（`DeleteService`，确认）、`Uninstall`、`Open Registry Entry`、`Open File Location`、`Search Online`、`Scan with VirusTotal`、`File Information`、`File Checksum`、`Copy ...`、`Report`（Services/Drivers Report HTML/Text）。
- `Create`（`TAddServicesForm`）：File Path（浏览）、Name、Display Name、Type、Error Control、Start Type；安装服务或驱动（`CreateServiceW`）；需要管理员。缓存 `listsvc.dbs`、`listdrv.dbs`。

### 8.17 计划任务管理（`TScheduleTaskFrom`）

- 列：`Name, Status, Description, Command Line, VirusTotal, Trigger, Last Run Time, Next Run Time, Publisher, Location, Author, Task Description, FilePath`；复选 `Hide Microsoft Entries`；按钮 `Create`、`Refresh`、`Close`。
- 数据：任务计划 COM（`ITaskService`，`taskschd.dll`，字符串可见 `<LogonTrigger`、`<BootTrigger`、`<IdleTrigger`、`<EventTrigger`、`<TimeTrigger>`、`<CalendarTrigger` 等任务 XML 触发标签）；状态（Ready/Running/Disabled/Queued/Unknown）；触发器描述（`At user log on`、`At system startup`、`When computer is idle`、`On event`、`At HH:MM every N day / on yyyy-MM-dd`）；缓存 `ListTskM.dbs`。
- 动作：`Run`（`IRegisteredTask::Run`）、`Delete`、`Uninstall`（定位所属程序）、`Refresh`、`Open File Location`、`Search Online`、`Scan with VirusTotal`、`File Information`、`File Checksum`、`Copy ...`、`Report`（HTML/Text）。
- `Create`（`TCreateTaskForm`）：File Path/浏览、Name、Arguments；Trigger：`At log on` / `On idle` / `On a schedule`（One Time / Daily / Weekly / Monthly：Start 时间、Recur every N days、每周复选框、每月日期复选框）；`Run with highest privileges`；写任务到根目录（`\`）或指定位置；校验名称/路径/重名。

### 8.18 右键菜单管理（`TContextMenuForm`）

- 两 Tab：`Common`（常用：静态 `shell` 动词）与 `Advanced`（`shellex` 处理器、更多系统位置）；列：Common `Name, Description, Command Line, Publisher, Locate(隐), Path(隐), Gid(隐), VirusTotal`；Advanced `Name, Type, Description, Command Line, Publisher, Registry Entry, Locate(隐), Path(隐)`；复选 `Hide Microsoft Entries`；按钮 `Create`、`Refresh`、`Close`。
- 数据源（字符串）：
  - 位置键：`*`, `AllFilesystemObjects`, `Directory`, `Folder`, `Drive`, `exefile`, `lnkfile`, `Directory\Background`, `DesktopBackground` 等的 `shell\<verb>` 与 `shellex\ContextMenuHandlers\<name>`、`DragDropHandlers`；`HKCR` 与 `HKCU\Software\Classes`；`SendTo`；`Windows\CurrentVersion\Explorer\CommandStore\shell` 等。
  - 记录命令（默认值/`command`）、图标、处理器 CLSID 及对应 DLL/发布者；
- 动作：`Delete`、`Uninstall`（定位程序）、`Refresh`、`Search Online`、`Open Registry Entry`、`Open File Location`、`Scan with VirusTotal`、`File Information`、`File Checksum`、`Copy ...`、`Report`（HTML/Text）。
- `Create`（`TCreateContextMForm`）：文件/程序路径（浏览）、Name、Command、Icon Path、`With Icon` 复选、`Location`（文件/目录/目录背景/桌面背景/驱动器/回收站/发送到 等）；写入 `HKCU\Software\Classes\<location>\shell\<name>`（`Icon` 值可选）。缓存 `listConM.dbs`。

### 8.19 系统还原管理（`TSysRestoreForm`）

- 列：`ID, Name, Created On, Description, Event Type`；按钮 `Create`、`Refresh`、`Close`；动作：`Restore`（确认 `AYRestore`；提示重启 `SystemWillReboot`）、`Delete`、`Delete All`（保留最近一个，`AYDeleteAll`）、`Refresh`。
- 数据：WMI `root\default: SystemRestore`（`SELECT * FROM SystemRestore`）或 `SRClient` 接口；事件类型文案：Application Installed/Uninstalled/DeleteRestore、Device Installed、ApplicationFR、General Restore、System Begun/Ended 等（`ApplicationInstalled`…）；`RestorePoint Type`/Event Type 列表来自 `TAddSysRestoreForm`。
- 创建（`TAddSysRestoreForm`）：Name、`RestorePoint Type`、`Event Type`、`Advanced options`、`Create by WMI service`（勾选时用 `wmic.exe /Namespace:\\root\default Path SystemRestore Call CreateRestorePoint "..."`，否则 `SRSetRestorePointW`；默认 `Created by HiBit Uninstaller (<时间>)` 文案仅作观察）；`Please enter a restore point name` 校验。
- 关系：卸载/清理流程勾选 `Create a system restore point` 也走此能力；若系统还原被禁用弹 `QSystemRestore` 引导启用（`SystemRestore` 注册表键 `SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore`）。

### 8.20 备份与报告管理（`TBackupForm`）

- 两 Tab：`Backups`（列 `Name, Registry, Files, Size, Time`，隐藏 `Loc, T, SizeRaw`）与 `Reports`（列 `Name, Time`，隐藏 `Loc, T`）。
- Backups 动作：`Restore All`、`Restore Registry`、`Restore Files/Folders`（打开 `TBackupDetailsForm`：可勾选具体备份项，`Check All/Uncheck All`，`Restore`，`Delete backup after restore` 复选，`Close`）、`Delete`、`Delete all backups`（确认 `AYDeleteBackups`）、`Refresh`、`Show Details`。
- Reports 动作：`Open`、`Delete`、`Delete all`、`Refresh`。
- 设置：`AutoDeleteCheckBox=Automatically delete backups older than 7 days`（写 `UBackup Manager\AutoDeleteBackup`）。
- 备份内容：每次卸载/清理清理前生成的 `.dbh`（注册表导出 `Registry.ini` + 被删文件压缩包 `BackupFiles.zip` + `FileList.txt` 清单）；报告为 `Uninstaller\Reports\Report_*.txt`（及可能的 HTML）。恢复操作：`Restoring registry...`、`Restoring Files/Folder`、`ErrorBackupRes`、`Error restoring backup`。恢复失败提示 `ErrorBackupRes`。

### 8.21 工具快捷方式管理（`TToolsshortcutForm`）

- 两列位置：`Desktop` / `Start Menu`；每行一个工具（Store Apps、Program Components、Windows Updates、Browser Extension、Registry Cleaner、Junk Files Cleaner、Empty Folder Cleaner、Shortcuts Cleaner、File Shredder、Processes Manager、Startup Manager、Services Manager、Task Scheduler、Context Menu、System Restore、File & Registry Finder、Duplicate File Finder、Disk Analyzer、Connection Manager 等——标签 `LabelStore...LabelAnalyzer`）；勾选即创建/删除桌面/开始菜单快捷方式（`.lnk`，名称 `HiBit <Tool>.lnk`；快捷方式带命令行开关，如 `FileShredder` 链接字符串 `HiBit File Shredder.lnk`，目标参数 `/SHRED` 等【推断】）。

### 8.22 文件信息 / 校验和 / VirusTotal

- **文件信息** `TFileInfoForm`：两页 `File info`（文件属性/版本信息：FileDescription、ProductName、CompanyName、FileVersion、ProductVersion、Copyright、InternalName、OriginalFileName、Trademarks、PrivateBuild、SpecialBuild、LanguageName、LanguageID、时间戳、大小…；属性 `Read-only/Hidden/System/Archive` 可改；按钮 `File Properties`、`Verify Signature`（`WinVerifyTrust` → `The signature of this application is OK` / `No signature found on this application`）、`Set` 应用属性、`Close`）与 `PE Structure`（`Entry Point`、`EP Section`、`File Offset`、`First Bytes`、`PE Type`（PE32/PE32+）、`Linker Info`、`SubSystem`、`Machine`；PE Sections 表 `Name, Virtual Offset, Raw Size, Raw Offset, Flags`）。`Copy to Clipboard`。
- **校验和** `TFileChecksForm`：计算 MD5、SHA-1、SHA-256、SHA-512、CRC32（`Calculate MD5/SHA-1/...`）；每个哈希旁：复制/`Search Online`/`Compare with`（输入或文件比较 → `The Codes Match!`/`The Codes Do Not Match!`）/`Save .MD5/.SHA1/.SHA256/.SHA512`；状态栏 `Ready`。实现可用 Win32 CNG/BCrypt 或 RustCrypto（sha2/md-5/crc32fast）。
- **VirusTotal** `TVirustotalScanForm` / `TVirustotalApiForm`：
  - 结果：`File Name`、`File Size`、`Last Analysis`、`Detection Rate`、`Permalink`；表 `Antivirus, Result, Database Update, Database Version, ID`；`Change VirusTotal API` 链接；`Close`。
  - API 设置：`App default API`（内置合作方 Key，**WinAtelier 不采用**）或 `My private API`（用户填自己的 Key，写本地设置）。
  - 流程：计算文件 SHA-256 → 查 `https://www.virustotal.com/vtapi/v2/file/report`（`resource=<sha256>&apikey=...`）；未分析则询问 `This file has not been analyzed by VirusTotal. Do you want to upload and analyze it?` → 上传 `.../file/scan`（或 UI 文件页 `https://www.virustotal.com/ui/files/`）；`Permalink` 打开 `https://www.virustotal.com/file/<sha256>/...`；网络错误 `Network Error`、`Upload error`、`The file has not been successfully downloaded...`。
  - M2 可采用同样的“哈希查询 + 可选上传”流程，但 API Key 必须由用户填写或留空（不得内置任何第三方 Key），并走我们自己的 HTTP 客户端。

### 8.23 检查更新（`TUpdateForm`）

- 界面：`Current Version`、`Latest version`、`Check for updates when program is launched` 复选、`Cancel`、`Changelog` 分组（`GroupBox2`）。
- 流程：`Checking for new version...` → 请求 `http://www.hibitsoft.ir/HiBitUninstaller/Ver.DBS` 与 `Changelog.txt`（实测字符串）；比较版本 → `You are using the latest version...` 或 `A new version ... is available!` + `Download`（`HiBitUninstaller-setup.exe` / `HiBitUninstaller-Portable.zip`，带版本号拼 URL）；网络错误 `NetworkError/NetworkError2`。
- M2 不需要自动更新；如需实现，使用我们自己的发布源与签名校验（或直接省略，💡不属于逆向必做项）。

### 8.24 关于（`TAboutForm`）

- 标题/版本 `Current Version: 4.0.10.0`、`Portable version`、HomePage `https://www.hibitsoft.ir`、支持邮箱（`Support@Hibitsoft.ir` / `HiBitSoftware@Gmail.com`）、版权行、`Translated by HiBitSoftware`、Donate 链接、关闭按钮（自绘淡入 AlphaBlend）；双击图片/ESC 关闭。

---

## 9. 命令行开关（静态，样例入口判定）

主程序启动时可在命令行传入以下字面量（Uppercase 匹配，Delphi `AnsiCompareText` 风格），直接打开对应工具或执行动作（结合相邻字符串与常见行为，**用途为推断**）：

| 开关 | 对应工具/动作 |
|---|---|
| `/UNINSTALL`、`/UNIN` | 主窗口（默认）或卸载上下文（右键 `unins000.exe` 风格） |
| `/UNINSTALLIT` | 用 HiBit 执行卸载（提示 `Install with HiBit Uninstaller`） |
| `/INSTALL` | 安装监控（Shell 右键：`exefile\shell\HiBitMonitor\command` → `"<exe>" /INSTALL "%1"`；`Msi.Package` 同理） |
| `/FORCE` | Force Uninstall（可带文件路径 `"%1"`） |
| `/SHRED` | File Shredder（可带文件列表） |
| `/FIND` | File & Registry Finder |
| `/DUPL` | Duplicate File Finder |
| `/DISK` | Disk Analyzer（可带盘符） |
| `/JCLEAN` / `/JClean` | Junk Files Cleaner |
| `/RCLEAN` / `/RClean` | Registry Cleaner |
| `/ECLEAN` / `/EClean` | Empty Folder Cleaner |
| `/SCLEAN` / `/SClean` | Shortcuts Cleaner |
| `/COMPON` | Program Components Manager |
| `/WINUPDATE` | Windows Updates Manager |
| `/BROWSER` | Browser Extension Manager |
| `/PROCESS` | Processes Manager |
| `/CONN` | Connection Manager |
| `/STARTUP` | Startup Manager |
| `/SERVICE` | Services Manager |
| `/TASK` | Task Scheduler Manager |
| `/MENU` | Context Menu Manager |
| `/RESTOR` | System Restore Manager |
| `/STOREAPP` | Windows Store Apps Manager |
| `/silent`、`/SILENT`、`/silent` | 静默模式（配合上述工具减少确认/窗口） |
| `-updater` | 更新器模式（旧版升级辅助） |
| `--force-uninstall`、`-uninstall`、`/UNINSTALL` | 通用静默卸载参数（也作为 `UninstallString` 追加参数） |
| `--uninstall-app-id=` | 按应用 ID 卸载（配合商店/组件条目，前缀 `--uninstall-app-id=`） |
| `/analyse`、`/analysis` | 未确认（可能为内部诊断模式） |
| `-INF`、`-tvf`、`-pVv` | 未确认（疑为 Delphi/第三方库解析参数，非用户功能） |

> 实测 `Visible`：直接以 `/...` 启动会打开对应工具窗；若与主实例重复，是否会单实例重定向未验证【未确认】。

---

## 10. WinAtelier M2 实现映射（架构与硬约定）

### 10.1 与 M1 的边界

- M1 已完成「进程监控/规则/自动化引擎」；M2 是「卸载器 + 系统维护工具集」。**只允许 `wa-win` 出现 `unsafe`**；`wa-core`、新业务 crate、`wa-app`、`wa-ui` 全部安全代码。
- 便携约定：数据全在 exe 旁 `data\`；不写注册表作为设置（仅在用户明确执行「卸载项删除/清理/服务/任务/右键菜单/开机自启」等**业务操作**时写/删注册表）；不安装服务/驱动。
- 发布构建已嵌 `requireAdministrator`（release），M2 大量操作依赖管理员权限，需在 UI 中处理"未提权时只读浏览、写操作提示"。
- UI：iced 0.14 + 自定义 canvas 列表（参考 `plist.rs`、`detail.rs`、`logview.rs` 的高性能模式）；中文为主 + i18n（`i18n.rs`）；全站已有设计变量（`theme.rs`、两边栏、标题栏、卡片）；不抄 HiBit 的 VCL 样式/亮蓝渐变/图标；自有玻璃液态 Win 图标体系可延续。

### 10.2 建议 crate / 模块拆分

| 层 | 新增内容 |
|---|---|
| `wa-core` | 纯数据模型与规则类型：`InstalledApp`、`RegistryRef`、`CleanupItem`/`CleanupCategory`、`LeftoverRule`、`BackupRecord`、`MonitorLog`、`JunkCategory`、`RegistryIssue`、`StartupEntry`、`ServiceEntry`、`TaskEntry`、`ContextMenuEntry`、`BrowserExtension`、`StoreApp`、`WinUpdate`、`DuplicateGroup`、`DiskNode` 等（全部可序列化、可单测）。 |
| `wa-win` | 新安全封装模块：`reg.rs`（键/值枚举、读取、写入、删除、导出/导入、64/32 视图）、`fs.rs`（目录枚举、大小、只读属性、回收站删除 `SHFileOperation`、延迟删除）、`shell.rs`（`.lnk` 解析/创建、打开文件夹/注册表/URL、图标提取复用 `icons.rs`）、`proc_exec.rs`（`ShellExecuteEx` 运行并等待、命令拆分、创建进程/结束进程树）、`svc.rs`（SCM 枚举/启停/改配置/创建/删除）、`tasks.rs`（任务计划 COM 或 XML 枚举/创建/删除/运行）、`restore.rs`（`SRSetRestorePointW`/`SRRemoveRestorePoint`/WMI 查询封装的 Win32 调用）、`net.rs`（TCP 表/EStats/SetTcpEntry/ICMP）、`crypto.rs`（MD5/SHA1/SHA256/SHA512/CRC32、`WinVerifyTrust`）、`appx.rs`（Appx 枚举辅助：文件系统/注册表/版本资源）、`filemon.rs`（`ReadDirectoryChangesW` 封装）。 |
| `wa-feature-uninstall`（新 crate） | 业务逻辑，全部可脱离 UI 单测：`apps.rs`（枚举/缓存/过滤/搜索/排序/新装检测/隐藏/组件）、`uninstall.rs`（卸载命令构造/静默表/执行/等待/结果判断）、`leftover.rs`（8 类残留扫描、匹配规则、规则库加载）、`clean.rs`（勾选清理、动作顺序、延迟删除、报告生成、忽略表）、`backup.rs`（注册表导出/文件打包/恢复/自动清理）、`monitor.rs`（安装监控快照+文件监控+日志）、`cleaners/`（registry/junk/empty/shortcut）、`tools/`（services/startup/tasks/context/restore/store/winupdate/browser/find/dup/disk/shred/process/conn/fileinfo）。 |
| `wa-app` | `m2` 上下文：数据目录 `data\m2\`、`m2-apps-cache.json`、`m2-hidden.json`、`m2-settings.json`、`m2-backups\`、`m2-reports\`、`m2-monitor\`、`m2-rules\`；动作日志复用 `logs\actions.log`（记录删除/卸载/服务变更，支持回滚信息）；后台任务通道（扫描/清理进度、取消）。 |
| `wa-ui` | 新模块：`uninstall.rs` / `uninstall_detail.rs`（主列表 + 底部详情 + 卸载流程对话框）、`uninstall_tools.rs`（工具窗口外框/Tabs）、`cleaner_*.rs`、`tool_*.rs`、`m2_i18n` 文案键；页面入口：左侧栏新增「卸载器」「清理」「工具」分组（可折叠）；窗口/列宽记忆复用现有设置模式。 |

> 依赖：`wa-win` 已依赖 `windows` crate（M1 在使用）；新增 COM（任务计划）优先用 `windows` crate 的 `Win32_System_Com` / `Win32_System_TaskScheduler`（检查 vendor/cargo 可用版本；如无对应 feature 可用 XML + `schtasks` 仅作兜底【推断】）；哈希优先用系统 CNG（`BCryptDeriveKey` 等）或工作区已有依赖，避免无必要新依赖。

### 10.3 自有数据格式（建议）

- `data\m2\apps-cache.json`：`{ "schema": 1, "scanned_at": "...", "apps": [ { "reg_key": "...", "name": "...", "version": "...", "publisher": "...", "comments": "...", "install_date": "YYYYMMDD", "install_location": "...", "display_icon": "...", "uninstall_string": "...", "quiet_uninstall_string": "...", "modify_path": "...", "url": "...", "estimated_kb": 1234, "windows_installer": false, "system_component": false, "parent_key": "", "type64": true, "hidden": false, "source": "uninstall_reg", "folder_size_bytes": 0, "monitor_log": "" } ] }`。
- `data\m2\hidden.json`：隐藏的卸载键列表；`data\m2\overrides.json`：Edit Info 覆盖（name/publisher/comments/icon）。
- `data\m2\rules\leftovers.json`：规则库（我们自己的 schema：`{"apps":[{"match":["DisplayName 正则/包含"], "publisher":"...", "rules":[{"kind":"folder","path":"%LocalAppData%\\..."} ...]}]}`），由我们整理（可参考已解码 LocalDB 的条目作为输入但重新组织/校验，不直接分发其原始文件）。
- `data\m2\backups\<id>\manifest.json` + `registry.reg`（reg 导出）+ `files.zip` + `filelist.json`；兼容性上可导出 `.zip` 供用户保存（不叫 `.dbh`）。
- `data\m2\reports\<ts>.txt|.html`：自有模板；`data\m2\monitor\<id>.json`：`{program_key, display_name, created_at, items:{files:[], registry:[], shortcuts:[], startup:[], services:[], tasks:[], context_menu:[]}}`。
- `data\m2\settings.json`（或并入 `settings.json` 的 `m2` 节）：窗口几何/列宽/排序、主题、上次扫描统计、各工具选项与忽略列表。
- `data\m2\logs\` 可继续复用 `logs\actions.log`（动作日志格式已统一）。

### 10.4 安全与回滚（必须项）

- **破坏性操作前**：默认先备份（注册表导出 + 被删文件移入备份/回收站）并写回滚记录；对注册表清理/强力删除/服务删除/计划任务删除**必须二次确认**并显示影响数。
- **系统保护黑名单**：禁止清理 `C:\Windows\System32`、`SysWOW64`、`WinSxS` 关键目录、`System Volume Information`、`$Recycle.Bin` 根、用户配置根、`.git` 等；禁止删除当前运行的 WinAtelier 自身文件与该进程使用的文件；禁止对 `HKLM\SAM|SECURITY|SYSTEM` 等关键 hive 做常规清理（只允许通过系统 API 正常修改服务/启动项等）。
- **管理员**：未提权时禁用写入/删除类按钮并提示；获取 `SeDebugPrivilege/SeBackupPrivilege/SeRestorePrivilege` 以便备份/杀进程（参考 HiBit 的 `AdjustTokenPrivileges` 做法，我们用 `wa-win` 封装）。
- **回收站优先**：文件删除默认走回收站（可配置改为永久删除并强确认）；粉碎器/永久删除需输入确认或二次确认。
- **资源限制**：磁盘分析/查找/重复文件扫描在后台线程并支持取消；避免 OOM（MFT 解析/树结构按需，节点上限、流式枚举）。
- **测得的 API 权限**：HKLM/服务/任务/系统还原/进程结束/连接关闭需管理员；HKCU/用户目录扫描/文件查找无需管理员（仅提示）。

### 10.5 净室与"不要做"

- 不复刻 HiBit 的图标、品牌、界面布局像素级外观与文案翻译（使用自己的文案；功能名称可近似如"强制卸载""安装监视"等通用词）。
- 不内置 VirusTotal 合作方 Key；我们提供“用户自己的 API Key”输入并默认禁用联网，或仅提供本地哈希/签名校验。
- 不内嵌 OpenSSL 1.0.2n；不请求 hibitsoft.ir 更新源；不实现其 `-updater` 自动下载。
- 不分发 LocalDB.ini 原始文件或其混淆编码；规则库作为我们自己的 JSON 维护（可由团队参考解码结果整理，建议做逐条验证与去重）。
- 不写 `HKCU\Software\HiBit Uninstaller` 或类似键；不建 `HiBitUninstaller\` 目录。
- 不装内核驱动/服务；安装监控用用户态快照+文件监听。

---

## 11. 任务拆分与验收

见配套文档 **`docs/M2-任务分解.md`**：按 P0→P3 分 20+ 个可独立交付任务，含涉及文件、依赖、验收清单与测试夹具建议。关键依赖顺序：

```
M2-01 wa-win 基础设施
  ├─ M2-02 已装程序采集 ─ M2-03 主列表 UI ─ M2-04 卸载执行器
  │                                  ├─ M2-05 残留扫描 ─ M2-07 清理执行/报告
  │                                  ├─ M2-06 备份/恢复
  │                                  └─ M2-08 强制卸载/编辑/隐藏/导出
  ├─ M2-09 安装监控
  ├─ M2-10/11/12 清理器（注册表/垃圾/空目录/快捷方式）
  └─ M2-13..19 管理与工具（启动项/服务/任务/右键/系统还原/Store/组件/更新/浏览器扩展/查找/重复/磁盘/粉碎/进程/连接/文件信息/校验/VT）
```

每个任务都必须包含：实现 + 单元测试（不依赖真实系统副作用的规则/模型/解析器）+ 至少一个端到端/可重复验证脚本（真实读取系统只读数据或受控测试注册表键/HKCU 测试项）+ 截图（若有 UI）+ 文档更新。

---

## 12. 复核与测试建议（M2 特有）

1. **注册表隔离测试夹具**：在 `HKCU\Software\WinAtelierTest\<case>` 下创建 `Uninstall\FakeApp`（含 DisplayName/UninstallString/EstimatedSize/WindowsInstaller 等）+ 指向临时 `fake_uninstall.cmd`（执行后写标记文件、删除自身键）；验证扫描/缓存/卸载执行/等待/静默参数/卸载后清理。
2. **残余规则测试**：临时目录构造安装目录 + 伪造 AppData/ProgramData/开始菜单快捷方式 + HKCU 注册表项 + HKCU Run 启动项；跑残留扫描应全部命中、清理后仅删除我们创建的项。
3. **MSI 卸载路径**：用 `WindowsInstaller=1` 的测试键验证命令构造为 `MsiExec.exe /X{...}`（不实际执行）。
4. **备份恢复**：清理前备份后，从备份恢复应还原注册表键值与被删文件；校验 `.zip` 清单。
5. **清理器**：为注册表清理各分类各构造 1 条坏引用（指向不存在的文件/无效 CLSID）读取应报告且只删该测试项；禁止在真实系统上以默认全选运行。
6. **安装监控**：用测试安装脚本（复制文件 + 写 HKCU 键 + 建快捷方式）走一遍 → 日志条目与变化完全对应；重复安装合并日志。
7. **进程/服务/任务/连接**：只做只读枚举 + 对测试进程/测试服务/测试任务做可控操作（创建后删除）；连接管理只读查看 + 测试进程连接 Close。
8. **性能**：主列表 500+ 项滚动/过滤/排序应维持 M1 的 60fps 体感与低 CPU；磁盘分析对大目录可取消并内存平稳。
9. **权限矩阵**：普通用户启动→只读可用，写操作提示需要管理员；管理员启动→全部可用；杀毒/受保护进程失败需友好提示。
10. **语言/主题**：中文/English 切换（i18n）、浅/深主题下新页面可读、无截断（参考 M1 v8–v12 的字体/对比度约定）。

---

## 13. 未确认点（不要当作已证实事实）

| 项 | 说明 | 建议 |
|---|---|---|
| 各工具「Edit Info / 设置」持久化细节 | 未见独立覆盖文件，可能在 `HKCU\Software\HiBit Uninstaller\Uninstaller` 或另存缓存 | WinAtelier 用 JSON 覆盖表即可 |
| 注册表清理安全/高级分类的精确默认勾选 | 静态仅见 `Check Safe Only` 与 `CheckBox` 存盘状态（0/1 索引与分类的映射未直接恢复） | 按风险自定并写进规格/测试 |
| 「Block All Connections」「Block New Processes」内部机制 | 未见 `netsh`/`fwpuclnt` 字面量；可能轮询+`SetTcpEntry`/杀进程 | 设计为「持续关闭/阻止直到关闭开关」并文档化 |
| `.dbh` 容器精确布局 | 有 `System.Zip`、`BackupFiles.zip`、`FileList.txt` 证据；目录结构未实际打开样本验证（用户目录无 `.dbh` 文件） | 自定 ZIP 清单格式即可 |
| 注册表快照实现方式 | 只见 `RegistrySnapshot` 类名、`snapshot.etl` 字面量、`RegSaveKey/RegLoadKey/RegReplaceKey` 导入 | 用 `RegSaveKey` 或导出比较即可 |
| 是否支持多选同时卸载的先后/失败策略 | 有 `Uninstalling/Uninstall ... programs to uninstall` 文案，细节未验证 | 逐项执行+汇总报告 |
| `TEditInfoForm` 图标写入位置 | 同上 | 覆盖表 + 界面缓存 |
| `ChkdskFragments` 扫描根 | 仅见 `*.chk`（Recovered file）与分类名 | 扫描盘根 `FOUND.*`/`*.chk` |
| `Clipboard` 分类行为 | 只见分类名 | 可暂不实现或清空剪贴板（低风险） |
| 系统还原 Event Type / RestorePoint Type 全枚举 | 仅见部分文案（ApplicationInstalled 等） | 参考 MSDN `RESTORE_POINT_TYPE`/`EVENT_TYPE` 常量 |
| 希伯来语标注 `*Developing` | 菜单显示为开发中；资源仍存在 | M2 的 i18n 不承诺该语种 |
| 进程管理器 “CPU Time / Running time / CPU” 精确格式 | 截图/列名已知，格式未逐列核对 | 参考常规格式（`HH:MM:SS` / `0.0%`） |

---

## 14. 附录

### 附录 A：57 个窗体目录（资源名 RCDATA ID = 见 `.work/re_hitbit/rsrc_list.txt`）

| 类名 | 作用 | 关键控件/备注 |
|---|---|---|
| `TUninstaller` | 主窗口 | 横幅、色点、搜索、程序列表、底部信息、工具/设置菜单、定时器 |
| `TUninstallForm` | 卸载与残留扫描 | 进度、选项复选框、结果树、结果列表 |
| `TEditInfoForm` | 编辑程序显示信息 | Name/Publisher/Comments/Change icon |
| `TExportForm` | 导出程序列表 | 列选择、HTML/Text/CSV、页面颜色、分隔符 |
| `TForceUninstallForm` | 强制卸载 | Program name / Path、浏览、Start |
| `TInstallMonitorForm` | 安装监控 | 选 setup、6 步状态、结果计数、Merge |
| `TInstallMonitorIgnoreForm` | 监控忽略列表 | Type/Value、增删刷新 |
| `TAddIgnoreMonitorForm` | 添加监控忽略 | File/Folder 或 Registry |
| `TLogSaveForm` | 日志命名保存 | Save/Close |
| `TWindowsAppForm` | Store 应用管理 | 列表+右键动作、Report |
| `TProgramComponentsForm` | 程序组件管理 | 列表+显示/恢复隐藏 |
| `TWinUpdateForm` | Windows 更新 | 列表、卸载、更多信息 |
| `TBrowserExtForm` | 浏览器扩展 | 10 个浏览器 Tab、列表+菜单 |
| `TRegistryCleanerForm` | 注册表清理 | 分类列表、结果列表、Scan/Clean、Restore/Ignore |
| `TExclusionListForm` | 注册表清理忽略表 | 列 Location |
| `TRegRestoreForm` | 注册表清理备份还原 | 列 Name/Time/Problems，Restore/Remove/Remove all |
| `TJFCleanerForm` | 垃圾清理 | 两个 Tab（Common/Advanced）、结果树、设置/忽略 |
| `TJFSettingForm` | 垃圾清理掩码设置 | 列 Mask/Description/Type |
| `TFJIgnoreForm` | 垃圾清理忽略表 | Add Folder/Add File |
| `TCustomCleanForm` | 垃圾清理设置 | 分类勾选、时间阈值、自定义目录 |
| `TAddCustomCleanForm` | 添加自定义目录 | Folder/File、子目录 |
| `TEmptyFolderForm` | 空文件夹清理 | 结果树、Drives、Scan/Delete |
| `TEmptyFolSettForm` | 空文件夹还原/忽略 | Restore 列表、Ignore 列表 |
| `TShortcutFixerForm` | 快捷方式清理 | 结果树、Drives、Scan/Delete |
| `TShortcatIgnoreListForm` | 快捷方式忽略表 | 列 Name |
| `TFileShredderForm` | 文件粉碎 | 方法/遍数、列表、Shred/Cancel、SendTo |
| `TFileRegFinderForm` | 文件与注册表查找 | 两 Tab、正则/大小写/全词、文件/注册表范围 |
| `TDuplicateFileFinderForm` | 重复文件查找 | 四 Tab、比较方式/过滤、三阶段扫描、预览 |
| `TDiskAnalyzerForm` | 磁盘分析 | 8 Tab、MFT 读取、treemap/树、明细表 |
| `TDeleteFileForm` | 删除进度对话框 | 取消 |
| `TMsgDialogForm` | 通用提示（重启后删文件） | 不再提示复选框 |
| `TProcessesManagerForm` | 进程管理 | 20 列树表、操作菜单、Block New Processes |
| `TAffinityForm` | CPU 亲和性选择 | Ok/Cancel + CPU 复选框 |
| `TProcPropertiForm` | 进程属性 | 7 个分组 + 线程表 |
| `TConnectionManagerForm` | 连接管理 | 11 列、菜单（关闭/Ping/禁连等） |
| `TStartupManagerForm` | 启动项管理 | 列/树（Registry Entries/Path）、Create/Edit/Delete |
| `TAddStartupForm` | 新建启动项 | 15 个位置下拉、高级选项 |
| `TEditStartupForm` | 编辑启动项 | Name/Path/Command/Move to |
| `TServicesForm` | 服务/驱动管理 | Services/Drivers 两 Tab、Start/Stop/Type/Delete/Create |
| `TAddServicesForm` | 新建服务 | Path/Name/Display/Type/ErrorControl/StartType |
| `TScheduleTaskFrom` | 计划任务管理 | 列/树、Create/Run/Delete |
| `TCreateTaskForm` | 新建计划任务 | 触发器（登录/空闲/定时、一次/日/周/月）、最高权限 |
| `TContextMenuForm` | 右键菜单管理 | Common/Advanced 两 Tab、Create/Delete |
| `TCreateContextMForm` | 新建右键菜单项 | 路径/名称/命令/图标/位置 |
| `TSysRestoreForm` | 系统还原管理 | 列表、Create/Restore/Delete/Delete All |
| `TAddSysRestoreForm` | 新建还原点 | 名称/类型/事件/WMI |
| `TBackupForm` | 备份与报告管理 | Backups/Reports 两 Tab |
| `TBackupDetailsForm` | 备份还原明细 | 勾选条目、Restore、删除备份选项 |
| `TToolsshortcutForm` | 工具快捷方式 | Desktop/Start Menu 两列勾选 |
| `TUpdateForm` | 检查更新 | 版本、Changelog、下载 |
| `TAboutForm` | 关于 | 版本/主页/邮箱/版权/翻译者 |
| `TFileChecksForm` | 文件校验和 | MD5/SHA1/SHA256/SHA512/CRC32、复制/比较/保存 |
| `TVirustotalScanForm` | VirusTotal 结果 | 检测率、杀软结果表、Permalink |
| `TVirustotalApiForm` | VirusTotal API 设置 | 默认/私有 API Key |
| `TFileInfoForm` | 文件信息 | 属性/版本信息/签名校验/PE 结构 |
| `TFloatingStatusForm` | 浮动状态小窗 | （进程/连接管理器的最小化悬浮条）【推断】 |
| `TSaveSettingsForm` | 首启存储位置选择 | 两个选项（用户目录/注册表 或 exe 旁） |

（完整控件树与事件见 `.work/re_hitbit/dfm/<Class>.dfm.txt` 与 `dfm_digest.txt`；列定义见 `columns_all.txt`。）

### 附录 B：语言资源

共 21 套，RCDATA ID → 语种：
`10984=ar`、`11470=zh-CN`、`11500=zh-TW`、`11530=da`、`11552=nl`、`11586=en`、`11610=fr`、`11632=de`、`11654=he`、`11676=hu`、`11704=it`、`11728=ko`、`11870=fa`、`11926=pl`、`11948=pt-BR`、`11980=ru`、`12004=sl`、`12032=es`、`12074=sv`、`13954=tr`、`14118=vi`。
另有资源 `11768`（`MEGAsync` 规则 INI，非语言）与 `11572`（16 字节二进制，疑似 GUID 常量）。
语言文件格式：UTF-16 LE 文本（部分带 BOM）、按窗体分节 `[TFormClassName]`、每行 `控件名.属性=译文`；以 `;` 开头为注释。运行时按 `Language`（如 `ChineseSimLang`）选择，并复制到数据目录 `Uninstaller\<Language>.ini`。

### 附录 C：分析产物与原始证据（本机路径）

目录：`D:\AI Work\ProcessLasso\.work\re_hitbit\`

| 文件 | 内容 |
|---|---|
| `sample.exe` | 样本副本（SHA-256 见 §1.1） |
| `imports_full.txt` | 全部 698 个导入函数（按 DLL） |
| `rsrc_list.txt` / `classify_rcdata.txt` | 资源/DFM/语言/内嵌 PE 清单 |
| `dfm/<Class>.dfm.txt`、`dfm_digest.txt`、`columns_all.txt` | 57 个窗体转文本、控件/事件摘要、列定义 |
| `en.ini` | 英文语言包（仅本地参考；不随产品分发） |
| `lang/*.ini` | 21 种语言资源（仅本地参考） |
| `strings_ascii.txt` / `strings_utf16.txt` | 从 `.text/.itext/.data/.idata/.didata/.edata/.rdata/.reloc` 提取的 ASCII/UTF-16 字符串（带地址） |
| `kw_hits.txt`、`s_analyze.txt` | 关键词命中分类；源码单元/注册表/开关/服务线索 |
| `LocalDB.decoded.ini` | 内置残留规则解码（292 应用 + 1 空节，2563 条：RegKey 1009 / Folder 673 / Service 387 / File 309 / Shortcut 65 / ContextMenu 56 / RegValue 43 / Startup 17 / Task 4） |
| `runtime_data/` | 用户运行期目录副本：`Settings.ini`、`Uninstaller/ListCach.dbu`、`ListN.dbu`、`LocalDB.ini`、`Reports/Report_*.txt`、`Registry Cleaner/Backup/*.ini` 等 |
| `run_hibit.py` + `shots/hibit_main.png`、`shots/hibit_main2.png` | 实测首次运行「Save Settings」对话框与主界面截图（证据） |
| `pe_info.py`、`dfm.py`、`dump_dfm.py`… | 自写解析脚本，可复现上述结果 |

### 附录 D：LocalDB.ini 解码

- 编码：UTF-16 LE 文本；每个值的每个 UTF-16 码元 `c` 解密为 `chr((ord(c) - 0x2E) & 0xFF)`（即 ASCII + 0x2E 的凯撒位移；`\r\n`、`[`、`=` 等结构字符不编码）。
- 节名 `[DisplayName|Publisher|InstallId]`，部分含通配符 `*`（如 `FL Studio*|Image-Line|`）；键 `Folder/File/RegKey/RegValue/Shortcut/Startup/ContextMenu/Service/Task`；值为路径/键/命令/服务名。
- 例（`Google Chrome|Google LLC|`）：`%LocalAppData%\Google\Chrome`、`%ProgramFiles%\Google\Chrome`、`HKCU\Software\Google\Chrome`、`HKLM\SOFTWARE\Google\Update\Clients\{8A69D345-...}`、开始菜单/桌面快捷方式、`App Paths\chrome.exe` 等。
- 对 M2：可把解码结果视为「规则知识」，筛选/校验后转成 WinAtelier 的 `leftovers.json`（我们自己的 schema）；**不要把原始混淆文件或明文整表随产品发布**。

---

*报告完。下一步：见 `docs/M2-任务分解.md`。*
