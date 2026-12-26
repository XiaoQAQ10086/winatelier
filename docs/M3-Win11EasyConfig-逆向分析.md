# M3 前置逆向报告：Windows11轻松设置（Win11EasyConfig）

> 分析对象：`C:\Users\Administrator\Desktop\学习资料\Win11\Windows11轻松设置.exe` 及同目录发行用 `data\`  
> 分析日期：2026-12-20  
> 范围：仅静态逆向与功能分析，**未运行主程序、批处理、`MinSudo.exe` 或任何下载项，未修改目标目录与系统配置，未接入 WinAtelier**

## 1. 结论摘要

- 样本是**未签名的 .NET Framework 4.8.1 x64 WinForms 程序**（辅以一个 WPF 通知窗），不是加壳、NativeAOT 或混合本机代码；IL 可完整恢复为可读 C#，没有控制流混淆
- 功能规模：5 个窗体、主界面 6 个页签、系统/高级 16 个双态项、Explorer 与任务栏 20 个复选项和 4 个下拉项、Edge/WebView2 管理、Defender 深度禁用/恢复、61 个商店应用入口、43 个常用软件入口、3 个独立工具窗中的系统调节与隐私项
- 程序启动即请求管理员权限；Defender 深度操作再通过随包的 **NanaRun MinSudo 1.0 Preview 3 (Build 92)** 以 `TrustedInstaller` 身份运行批处理
- **主程序没有通用备份/回滚层**。绝大多数开关只做注册表 `SetValue/DeleteValue` 或直接调用 `sc`、`bcdedit`、`netsh`、`DISM`、`powercfg`，既不导出旧值也不写审计日志
- **Defender“一键恢复”不是快照还原**：`WD_DefenderRestoreAll.reg` 的 160 条操作全部是删除值，随后批处理写回作者假定的系统默认服务类型和 `RunAsPPL=1`；无法恢复用户原有定制策略
- **安装/更新链是主要供应链风险**：43 个常用软件的安装包、Store 离线包、WinGet、aria2、软件版本 XML 均通过明文 HTTP 下载后直接执行，未校验哈希或数字签名；aria2 的固定临时路径若已存在会被直接执行
- 存在规避 UCPD 的强制写法：普通写入失败时启动 `mshta.exe` 执行内嵌 JavaScript `ActiveXObject('WScript.Shell').RegWrite(...)`，这不是漏洞利用，但属于高风险 LOLBin 行为，易触发安全软件
- 主程序自身未见自动回连遥测、键盘记录、进程注入、隐藏自启或下载执行之外的代码执行链；联网均由用户点击安装/检查更新或打开打赏页触发。其行为足以被端点产品归类为系统风险工具/HackTool

## 2. 样本身份与逆向方法

| 项目 | 实测结果 |
|---|---|
| 文件大小 | 511,488 字节 |
| SHA-256 | `9b88470d1541d3df3f1bfb84d6a51083cb59b3f2a6fd288cff801089c7c4ebe8` |
| SHA-1 / MD5 | `6df34f0de3b9eb257799b5cf5bf42efbd8fe9cda` / `2cb401ff3a25a715b0da8fd2461862fc` |
| Authenticode | `NotSigned`，无签名者 |
| 文件版本 / 程序集版本 | `1.1.4.0`；产品名 `Win11EasyConfig`；说明 `Windows11轻松设置` |
| 界面/更新日志版本 | 关于框写 `v1.14`，日志写 `V1.14 正式版（2026-12-05）`，关于框内发布日期字符串仍为 `2026-12-03` |
| PE 格式 | PE32+，AMD64，CLR Header `0x2000/0x48`，IL-only，入口方法令牌 `0x060000e3` |
| 原始时间戳 | `0xD13F1C2A`（转为 2081 年，不能当作真实编译时间，可能是确定性构建的内容哈希）；文件修改时间 2026-12-05 20:07:28 |
| 节区 | 仅 `.text`、`.rsrc`；`.text` 熵 6.6474，`.rsrc` 熵 6.6912，无 overlay；未见加壳/加密载荷 |
| 托管规模 | Metadata 表：77 个 TypeDef、394 个 MethodDef、688 条 MemberRef、166 条 CustomAttribute；单模块、无额外 ModuleRef 托管 DLL |
| 目标运行时 | ILSpy 恢复的工程为 `net481`、`UseWindowsForms=true`、`PlatformTarget=x64`；本机为静态反编译临时安装了官方 .NET 10 运行时，未安装或运行样本 |

**工具链**：把样本复制到 `.work\re-win11easy\sample\` 并验证复制件哈希相同；使用官方 ILSpyCmd `10.1.1.8388` 反编译整个程序集为 C# 工程，pefile/dnfile 读取元数据，自编 Python 脚本枚举控件、IOC 与注册表操作。反编译产物在 `.work\re-win11easy\decompiled\`，原始工具报告在 `.work\re-win11easy\reports\`。

**引用程序集**：`mscorlib`、`System`、`System.Core`、`System.Windows.Forms`、`System.Drawing`、`System.ServiceProcess`、`System.Management`、`System.Xml`、`PresentationFramework`、`PresentationCore`、`WindowsBase`。没有第三方 NuGet/网络库；网络与提权通过系统自带 PowerShell、cmd、WinGet、DISM、netsh、bcdedit、aria2 与商店 URI 完成。

### 2.1 原生 P/Invoke

| DLL | 入口 | 用途 |
|---|---|---|
| user32 | `GetDpiForWindow`、`SetProcessDPIAware` | DPI、toast 对齐 |
| user32/gdi32 | `GetDC`、`GetDeviceCaps`、`ReleaseDC` | 主屏逻辑/物理分辨率、缩放比例 |
| kernel32 | `GetShortPathName` | Defender 调用前把带中文的路径转 8.3 短路径 |
| shell32 | `SHEmptyRecycleBin`、`SHChangeNotify` | 清空回收站（标志 7）、刷新关联/桌面图标 |
| user32 | `ShowWindowAsync`、`SetForegroundWindow` | 单实例唤醒已有窗口 |
| user32 | `SetWindowCompositionAttribute` | WPF 通知尝试启用 Acrylic（属性 3） |

## 3. 启动链、窗体与模块架构

### 3.1 `Program.Main`

1. 开启视觉样式、兼容文本渲染，挂接 WinForms 线程异常弹窗（只捕获 UI 线程异常）
2. `WindowsInfo.IsWin10()` 通过 WMI `root\CIMV2` 查询 `Win32_OperatingSystem.Version`，要求以 `10.` 开头，否则报“仅用于 Windows 10/11”后退出
3. 若无管理员角色：先按“进程名 + `MainModule.FileName` 全路径相同”寻找实例；已有则显示并置前；否则 `Process.Start` 自身并设 `Verb=runas`，原进程退出
4. 已是管理员：无同路径实例则 `SetProcessDPIAware()` 后 `Application.Run(new Form1())`；否则唤醒旧实例
5. 单实例只比较同路径，复制成不同路径可同时运行；无服务、驱动、自启动安装逻辑

### 3.2 文件职责

| 反编译文件 | 类型/职责 | 逻辑行范围 |
|---|---|---|
| `Program.cs` | 入口、OS 检查、自提权、单实例 | 1–129 |
| `Form1.cs` | 主窗体；内嵌 61 个 StoreApp、43 个 Software、P01–P08/P51–P58 全部状态机、Defender、下载安装、系统信息 | 1–3370；3371 起为设计器 |
| `Form2.cs` | “Explorer” 弹窗：资源管理器/任务栏/右键菜单/快捷打开 | 1–1022；1023 起设计器 |
| `Form3.cs` | “Edge” 弹窗：Edge 四通道、WebView2、更新禁用 | 1–507；508 起设计器 |
| `Form4.cs` | “其他设置”弹窗：休眠/启动/服务/内存管理/远程/日志工具 | 1–652；653 起设计器 |
| `Form5.cs` | “隐私”弹窗：搜索/广告/更新/推荐/防火墙 | 1–384；385 起设计器 |
| `RegControl.cs` | 注册表读写删封装；普通写失败转 `Form2.ForceChangeRegKey*` | 287 行 |
| `WpfToast.cs` | 顶部半透明通知窗，成功/错误图标、可点 ×、自动隐藏 | 293 行 |
| `WindowsInfo.cs` | WMI OS 版本、注册表 CurrentBuild/UBR/EditionID/DisplayVersion | 51 行 |
| `Software.cs` / `StoreApp.cs` | 目录 DTO | 32 / 23 行 |
| `PrimaryScreen.cs`、`RefreshDesktop.cs`、`HChange*.cs` | GDI/Shell 通知小工具 | 105/15/29/16 行 |
| `Resources.cs`、`Settings.cs`、`AssemblyInfo.cs` | 生成的资源/设置访问器与程序集属性，`Settings` 未实际持久化业务配置 | — |

### 3.3 主界面壳层

- 顶栏：标题 `Windows 11 轻松设置`、`刷新`、`👽 隐私`(Form5)、`⚙️ Edge`(Form3)、`📂 Explorer`(Form2)、`其他设置 ⫸`(Form4)、`退出`；非 Win11 时标题文本替换成 Windows10
- 主 `TabControl`：0 `系统设置`、1 `高级设置`、2 `Defender`、3 `Apps`(标题“微软商店🍭”)、4 `常用软件`、5 `系统信息`
- `Form1_Load`：按 GDI DPI 放大 tab item；先 `Task.Yield`，再 `LoadCurrentInfoAsync`、动态创建商店列表、刷新商店状态、创建常用软件列表
- 定时器 `UpdateTimerState`：仅在窗口可见、非最小化且处于对应页时启用。Defender 页 `timer1` 5 s；Apps 页 `AppTimer` 3 s；常用软件页 `SoftTimer` 2 s；系统信息页 `timer2` 20 ms。切页/缩放时重算，切离即停
- 系统信息页首次进入才后台跑 WMI：CPU 名称、每根内存容量/制造商、显卡名称/驱动版本、物理磁盘型号/容量、系统版本、DPI/分辨率/缩放；刷新按钮只重读开关状态，**不会重新采集系统信息**
- `timer2` 仅在系统信息页激活时反复把左侧装饰面板宽度在 `100*sf` 与 `330*sf` 间往返（20 ms 一步）——这是常驻 UI 动画，不符合 WinAtelier 的收敛停帧要求
- `WpfToast` 首次提示时创建 WPF `Application`，owner 为 Form1；确认/错误 `ShowTip`、默认 6 s 自动隐藏，移动/缩放主窗体时同步位置；关闭 Form1 时销毁
- 关于链接 `快乐无极@2026` 显示作者、版本、构建时间、免责声明与邮箱 `oyksoft@gmail.com`；不读在线更新日志

## 4. 主界面系统/高级开关

下表 HKLM/HKCU 分别代表完整 `HKEY_LOCAL_MACHINE`/`HKEY_CURRENT_USER`。每组由 `RadioButton.Click → PButton_Click → TurnToolAsync → TurnToolCoreAsync` 驱动；用 `panel.BackColor` 作“已经处于该侧”的额外去重状态。`onButton` 是界面“启用/默认/系统决定”侧，`offButton` 是“禁用/开启 BBR2/暂停到2042”等另一侧。

| ID | 文案 | 选择 on 侧按钮 | 选择 off 侧按钮 | 读取/备注 |
|---|---|---|---|---|
| 01 | 系统还原 | 删 `HKLM\Software\Policies\Microsoft\Windows NT\SystemRestore\DisableSR` | 写 DWORD `DisableSR=1` | 缺失或≤0 显示 on；不创建还原点、不备份 |
| 02 | 显示搜索热点 | 删 `HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search\EnableDynamicContentInWSB` | 写 `=0` | 仅在值恰为 0 时显示 off，其他（含缺失）为 on |
| 03 | 小组件 | 写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDa=1` | 写 `TaskbarDa=0` | 读取同时看 `HKLM\SOFTWARE\Policies\Microsoft\Dsh\AllowNewsAndInterests`，任一为 0 即显示 off；on 分支不清策略，策略为 0 时可能永远回退为 off |
| 04 | 自动更新硬件驱动 | 删 `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\ExcludeWUDriversInQualityUpdate` | 写 `=1` | 阻止质量更新附带驱动 |
| 05 | 微软客户体验改善计划 | 删 `HKLM\SOFTWARE\Policies\Microsoft\SQMClient\Windows\CEIPEnable` | 写 `=0` | 只关闭 CEIP，不是整套诊断遥测 |
| 06 | Windows 更新 | 删 `HKLM\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings` 下 7 个值：`PauseFeatureUpdatesStartTime`、`PauseFeatureUpdatesEndTime`、`PauseQualityUpdatesStartTime`、`PauseQualityUpdatesEndTime`、`PauseUpdatesStartTime`、`PauseUpdatesExpiryTime`、`FlightSettingsMaxPauseDays` | 写 6 个 REG_SZ 日期（起始 `2023-05-08T09:59:52Z`，结束/到期 `2042-07-07T09:59:52Z`），并写 `FlightSettingsMaxPauseDays=7000` | 只要 `PauseUpdatesExpiryTime` 字符串以 `2042` 开头就显示 off；不是永久停止更新，也不改 WSUS/策略刷新 |
| 07 | 程序兼容性助手 | `sc config PcaSvc start=auto && sc start PcaSvc` | `sc config PcaSvc start=disabled && sc stop PcaSvc` | 枚举 ServiceController；不存在或 Disabled 显示 off；命令输出未检查，失败仍会按成功着色 |
| 08 | 诊断策略服务 | `sc config DPS start=auto && sc start DPS` | `sc config DPS start=disabled && sc stop DPS` | 同上，服务名 DPS |
| 51 | Meltdown 与 Spectre 保护 | 删 `FeatureSettingsOverride`、`FeatureSettingsOverrideMask`，写 `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\FeatureSettings=0` | 写同键 `FeatureSettingsOverride=3`、`FeatureSettingsOverrideMask=3`、`FeatureSettings=1` | 仅当 `FeatureSettings>=1 && Override==3 && Mask==3` 显示 off（缓解被关闭）；恢复侧写 0 而非简单删除全部，属作者定义“默认” |
| 52 | 内存完整（HVCI） | 删 `HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity\Enabled` | 写 `Enabled=0` | 值恰为 0 显示 off，否则 on；未写 1 来强制开启，只是移除禁用值 |
| 53 | WD 应用程序控制 WDAC | 删 `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy\VerifiedAndReputablePolicyState` | 写 `=0` | 只动 Smart App Control 相关值，不是全面卸载 WDAC |
| 54 | 基于虚拟化的安全性 VBS | on 按钮文案“由系统决定”：删 `SOFTWARE\Policies\Microsoft\Windows\DeviceGuard` 的 `EnableVirtualizationBasedSecurity`、`HVCIMATRequired`、`LsaCfgFlags`，删 `SYSTEM\CurrentControlSet\Control\DeviceGuard\EnableVirtualizationBasedSecurity`；执行 `bcdedit /set {default} hypervisorlaunchtype auto & bcdedit /set {default} vsmlaunchtype auto` | off 按钮“强制禁用”：写策略 `EnableVirtualizationBasedSecurity=0`、`HVCIMATRequired=0`、`LsaCfgFlags=0`，写系统键 `EnableVirtualizationBasedSecurity=0`；`bcdedit ... hypervisorlaunchtype off & ... vsmlaunchtype off` | 只有四个策略/系统值全为 0 且 `bcdedit /enum {current}` 的 hypervisorlaunchtype 为 Off 才显示“强制禁用”；不校验 vsmlaunchtype，也不检查命令退出码；恢复默认会重新打开 Hypervisor，需重启 |
| 55 | TCP 网络拥塞控制 BBR2 | on 按钮“不开启（系统默认）”：把 Internet/Datacenter/Compat/DatacenterCustom/InternetCustom 五个模板设为 CUBIC（Compat=NewReno），再把 ipv4/ipv6 `loopbacklargemtu=enable` | off 按钮“开启BBR2”：五模板改 `bbr2`，ipv4/ipv6 `loopbacklargemtu=disabled`；输出不含 `Ok.` 即失败；随后读取 `netsh interface ipvN show global` 的 Loopback Large Mtu，有一族不是 disabled 就报部分失败并要求手修 | 仅在 `netsh int tcp show supplemental` 输出含小写 `bbr2` 时显示已开启；检查依赖英文输出。禁用 Loopback Large MTU 是为规避 Steam/VSCode/Gradle 冲突 |
| 56 | 数据执行保护 DEP | `bcdedit.exe /set {current} nx OptIn` | `bcdedit.exe /set {current} nx AlwaysOff`，输出不含英文 `successfully` 报失败并说明 UEFI 安全启动可能阻止 | 读取 `bcdedit | find "nx"` 含 `AlwaysOff` 显示 off；需重启，“默认”不是备份原 BCD 值 |
| 57 | 用户账户控制 UAC | on 按钮“启用（系统默认）”：`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System` 写 `EnableLUA=1`、`EnableVirtualization=2`、`EnableInstallerDetection=1`、`PromptOnSecureDesktop=2`、`EnableSecureUIAPaths=1`、`ConsentPromptBehaviorAdmin=5`、`ConsentPromptBehaviorUser=3`（源码重复写一次 EnableSecureUIAPaths） | off 按钮“禁用”：写 `EnableLUA=1`、`EnableVirtualization=0`、`EnableInstallerDetection=0`、`PromptOnSecureDesktop=0`、`EnableSecureUIAPaths=0`、`ConsentPromptBehaviorAdmin=0`、`ConsentPromptBehaviorUser=0`（重复写一次 EnableSecureUIAPaths） | 仅 `ConsentPromptBehaviorAdmin==5` 显示 on；off 实际是保留 EnableLUA 但降低 UAC 提示/安全桌面等，不是完全关闭 UAC。回读只查其中一个值 |
| 58 | Windows 系统保留的存储 | `DISM.exe /English /Online /Set-ReservedStorageState /State:Enabled`，输出不含 `successfully` 报磁盘空间等失败 | `DISM.exe /English /Online /Set-ReservedStorageState /State:Disabled`，同样按英文输出判断 | 读取 `DISM /English /Online /Get-ReservedStorageState` 是否含 `Reserved storage is enabled.`；依赖英文输出，需管理员 |

**通用回写逻辑**：写操作返回 0 时只改面板背景色，不回读真实系统值；失败时翻转两个 RadioButton。`sc`、`bcdedit`、`netsh`、`DISM` 很多分支未设置失败码（尤其 07/08/51/54/57），因此 UI 可以显示成功但系统仍拒绝修改。

## 5. 注册表封装与 UCPD 强制写入

- `GetKeyValueOfInt/String` 包装 `Registry.GetValue`，异常或缺失：int 返回 `-1`，string 返回 `null`；`GetKeyValueOfInt` 直接拆箱 int，遇到 REG_SZ/REG_QWORD 会走异常返回 -1
- `SetKeyValueofInt/String` 都走私有 `SetKeyValue` → `Registry.SetValue` 默认值类型（int→DWORD，string→REG_SZ），返回 0/失败 -1
- 普通写失败时弹窗说明会尝试强制设置，随后对 int 调 `Form2.ForceChangeRegKey`，对 string 调 `ForceChangeRegKeyString`：拼出 `javascript:new ActiveXObject('WScript.Shell').RegWrite('...', 值, 'REG_DWORD'/'REG_SZ');close();`，隐藏启动 PowerShell，再 `Start-Process %SystemRoot%\System32\MSHta.exe` 执行该 URL；每 200 ms 轮询目标值，默认最多 3 s
- 成功返回 0；失败弹窗明确说受 UCPD 保护、新版 Windows 可能已禁 mshta，引导去 Form4 勾选“禁止微软 UCPD 驱动”
- `KeyExists/DelKeyTree` 可处理 HKLM/HKCU/HKCR；`DelKeyValue` 仅 HKLM/HKCU，键缺失时返回 0，值删除异常返回 -1；另有 `DelSubKeyTree(root,path,name)`、按前缀删子键、按谓词删值
- **没有保存旧值、没有导出 `.reg`、没有回滚日志**；失败时部分多步操作不会原子回滚，前面已成功的项会留下

## 6. Defender 页：真实状态、禁用与“恢复”

### 6.1 状态读取与显示

- UI 初始 `WDShowLable` 为“正在检测中”；进入页、5 s 定时器、操作结束均异步刷新；`Form1_Shown` 先预热查询
- 服务存在/运行：直接读 `HKLM\SYSTEM\CurrentControlSet\Services\WinDefend\Start`（4=禁用）；引擎快速检测为进程 `MsMpEng` 或 `ServiceController("WinDefend").Status==Running`
- 真实保护态：WMI `root\Microsoft\Windows\Defender` 的 `MSFT_MpComputerStatus` 查询 `AMRunningMode/RealTimeProtectionEnabled/IsTamperProtected`，最多等 5 s；WMI 无结果再等 PowerShell `Get-MpComputerStatus`（10 s）解析 `AMRUN=`,`RTP=`,`TAMPER=`
- 文本显示服务是否存在/被禁/运行，以及实时保护、篡改防护“已启用/未启用/未知”。还有依据旧注册表值的 `IsRealtimeProtectionOn/IsTamperProtectionOn`，但静态引用计数显示它们已不被最终流程调用
- 进入禁用前若 UI 报告实时保护或篡改防护仍为真：不自动关保护，弹窗指导用户手动去“病毒和威胁防护→管理设置”先关闭，然后 `start windowsdefender://Threatsettings`

### 6.2 禁用流程

1. `CheckFile()` 只检查 `data\MinSudo.exe` 存在；`EnsureAdministrator()` 再查管理员（正常启动时已提权），否则问是否 runas
2. `HasWdService()` 检查 WinDefend 的 `Start>=0`，不存在则提示系统已精简
3. 强警告确认（默认按钮 No），置 `wdOperationRunning`，双按钮禁用，按钮/标签显示进行中，异常也确保 finally 恢复
4. 用短路径调用：`MinSudo.exe --TrustedInstaller data\DisableWD.bat`，隐藏 cmd，超时 120 s；输出追加 `C:\Windows\Temp\Win11EasyConfig\DisableWD.log`，随后尝试转 UTF-8 BOM
5. 主程序再写 `HKCU\...\Notifications\Settings\Windows.SystemToast.SecurityAndMaintenance\Enabled=0`、`HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy\VerifiedAndReputablePolicyState=0`
6. 最多等 10 s 让 WinDefend `Start==4` 或引擎退出；若引擎已停但启动类型还不是 4，再跑一次 `DisableWD.bat`，仍不行再跑 `WD_DisableAutoStart.bat`（30 s）
7. 最终 `Start<0`（服务已移除）或 `==4` 则报成功，删除 HKLM/HKCU Run 下 `SecurityHealth`、`Windows Defender`、`WindowsDefender` 若干值；否则提示重启后再点或查看日志

### 6.3 `data\DisableWD.bat` 实际动作

- `chcp 65001`；日志/完成标记写 `%SystemRoot%\Temp\Win11EasyConfig`，不使用进程 `%TEMP%`（TrustedInstaller 的 TEMP 不同）；重置旧日志；`whoami` 写入日志
- 提权自检：写 `HKLM\SOFTWARE\Win11EasyConfig\WriteTest=1`（留下测试键），不能写即 FATAL；**这是脚本自行判断提权的依据**
- `reg import WD_DefenderDisableAll.reg`，导入失败只记录 partially rejected 并继续；无旧值导出
- `sc stop WinDefend`；强制杀 `MsMpEng.exe`、`NisSrv.exe`；尝试停 `WdNisSvc`、`WdFilter`、`Sense`、`SecurityHealthService`、`wscsvc`
- 对 `MsSecFlt SecurityHealthService Sense WdBoot WdFilter WdNisDrv WdNisSvc WinDefend wscsvc SgrmAgent SgrmBroker` 逐一：直接写注册表 `Start=4` → `sc config ... disabled` → 记录回读；再对 `webthreatdefsvc`、`webthreatdefusersvc` 及所有名称含 `webthreatdefusersvc` 的服务子键写 `Start=4`
- 删除 HKLM/HKCU Run 的 `SecurityHealth`
- 禁用四个 Defender 计划任务：`\Microsoft\Windows\Windows Defender\` 下 `CleanUp`、`Scheduled Scan`、`Maintenance`、`MpEng`
- `reg import smartscreen\disable.reg` 删除 SmartScreen COM 注册；另写 HKCU `Policies\Associations\DefaultFileTypeRisk=6152`、`LowRiskFileTypes` 白名单（含 `.bat .exe .reg .vbs .zip` 等），`Policies\Attachments\SaveZoneInformation=1`、`ModRiskFileTypes` 列表，降低下载文件风险提示
- 成功末尾写日志 `[DONE]` 与 `DisableWD.done`

### 6.4 “一键恢复 WD”流程与 `EnableWD.bat`

- 同样先检查 MinSudo、服务存在、确认、锁按钮；`MinSudo --TrustedInstaller EnableWD.bat`，超时 240 s，输出追加 `EnableWD.log` 后转码
- 主程序递归删 `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Notifications\Settings\Windows.SystemToast.SecurityAndMaintenance`；删 `HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy\VerifiedAndReputablePolicyState`
- 给 HKLM/HKCU Run 写 `SecurityHealth=%systemroot%\system32\SecurityHealthSystray.exe`（`Registry.SetValue` 字符串为 REG_SZ）；删 `HKLM\SOFTWARE\Policies\Microsoft\Windows Defender` 的 `DisableAntiSpyware`、`DisableAntiVirus`
- 读取 WinDefend 服务 `ImagePath`，将 `MsMpEng.exe` 或 `MsMpEng1.exe` 替换为 `MpCmdRun.exe`，以 `MinSudo --TrustedInstaller --Privileged --NoLogo "<MpCmdRun>" -wdenable` 调用（120 s）；最多等 30 s 服务 Running，再等 3 s
- `Start==2` 或服务正在运行 → 提示成功/建议重启；`Start==4` → 提示服务已恢复但启动类型仍禁用；否则提示失败并给日志路径
- `EnableWD.bat` 先 `reg import WD_DefenderRestoreAll.reg`；再直接写注册表并用 `sc config` 把服务启动类型硬编码回：`MsSecFlt=0 boot`、`SecurityHealthService=3 demand`、`Sense=3 demand`、`WdBoot=0 boot`、`WdFilter=0 boot`、`WdNisDrv=3 demand`、`WdNisSvc=3 demand`、`WinDefend=2 auto`、`wscsvc=2 auto`、`SgrmAgent=0 boot`、`SgrmBroker=2 auto`；`webthreatdefsvc=3`、`webthreatdefusersvc=2` 及所有匹配子键同前
- 写 `HKLM\SYSTEM\CurrentControlSet\Control\Lsa\RunAsPPL=1`；重新启用上述四个计划任务；以 `REG_EXPAND_SZ` 恢复两处 SecurityHealth Run；依次 `sc start` WinDefend/wscsvc/SecurityHealthService/Sense/WdNisSvc/WdFilter，中间两次 `ping -n 3 127.0.0.1` 等待
- 删除 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\smartscreen.exe` 整键；导入 `smartscreen\restore.reg`；**删除整个 `HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\Associations` 键**，删 HKCU `Policies\Attachments\SaveZoneInformation`，写 `HKLM\...\Explorer\SmartScreenEnabled=On`，删 Defender SmartScreen 策略键及 HKCU/HKLM `Policies\Microsoft\Edge\PhishingFilter\EnabledV9`
- 完成后写 `EnableWD.done`

### 6.5 Defender 注册表文件的精确核对

| 文件 | 编码/大小 | 实际内容 |
|---|---|---|
| `WD_DefenderDisableAll.reg` | UTF-16LE BOM，27,726 B | **84 个键、160 条值操作 = 138 条写 DWORD + 5 条写 hex + 4 条写 string + 13 条删值**；没有删整键。注释声称“只写不删/160策略+8 PPL”与实际不完全一致：13 条是删除，8 条 `LaunchProtected=0` 本身包含在 138 条 DWORD 写中 |
| `WD_DefenderRestoreAll.reg` | UTF-16LE BOM，23,606 B | **同一批 84 键/160 个值名，160 条全部是 `=-` 删除值**；无一条写回原值，也无 `rollback.json`。文件头还误写为 “Disable Windows Defender” |
| `smartscreen\disable.reg` | ASCII/UTF-8，888 B | 删除 10 个 SmartScreen AppID/CLSID 注册分支（`{a463fcb9-6b1c-4e0d-a80b-a2ca7999e25d}` 的 HKCR/HKLM Classes、WOW6432Node 视图） |
| `smartscreen\restore.reg` | UTF-16LE BOM，23,212 B | 20 个键、50 条写入，包含 COM 默认值、`ThreadingModel`、`AppIDFlags`、`RunAs=Interactive User`、`PreferredServerBitness` 及 `AccessPermission/LaunchPermission` 二进制安全描述符；是随包硬编码基线，不是导出用户原状态 |

`WD_DefenderDisableAll.reg` 的 147 条写操作覆盖以下类别（完整逐值清单见附录 JSON）：

- **内核/启动缓解**：`WindowsMitigation\UserPreference=2`；`Session Manager\kernel` 的 `MitigationAuditOptions`、`MitigationOptions`、`KernelSEHOPEnabled=0`；`SCMConfig\EnableSvchostMitigationPolicy=0`；`Control\CI\Config\VulnerableDriverBlocklistEnable=0` 等
- **PPL/LSA**：`Policies\Microsoft\Windows\System` 的 `RunAsPPL=0`、`EnableSmartScreen=0`；`Control\Lsa` 的 `LsaConfigFlags=0`、`RunAsPPL=0`、`RunAsPPLBoot=0`；8 个 Defender 相关服务的 `LaunchProtected=0`
- **Defender 本体/引擎/实时保护**：`Windows Defender\Features` 下 TamperProtection、TamperProtectionSource、MpCapability、MpPlatformKillbitsFromEngine；Policies Windows Defender 的 DisableAntiSpyware、DisableAntiVirus、DisableRoutinelyTakingAction、ServiceKeepAlive、AllowFastServiceStartup、PUAProtection 等；Real-Time Protection 下 DisableRealtimeMonitoring、DisableBehaviorMonitoring、DisableIOAVProtection、DisableOnAccessProtection、DisableIntrusionPreventionSystem、DisableRawWriteNotification、IOAVMaxSize 等
- **云/上报/样本/通知**：SpynetReporting、SubmitSamplesConsent、DisableBlockAtFirstSeen、Reporting、Security Center 通知/托盘隐藏、SettingsPageVisibility=`hide:windowsdefender;`、HeartbeatTrackingIndex 等
- **Exploit Guard/ASR**：Controlled Folder Access、Network Protection、网络检查、邮件/归档/可移动介质/脚本扫描相关策略及大量 PolicyManager default 值
- **SmartScreen/文件风险评估**：系统与 Edge 的 SmartScreenEnabled、AppHost 的 `EnableWebContentEvaluation/PreventOverride`、ConfigureAppInstallControl=`Anywhere`、Explorer SmartScreenEnabled=`off`，再配合脚本降低附件风险提示
- **值删除**：7 个 Defender/系统高级值、3 条防火墙静态规则、HKCU/HKLM Run 与 StartupApproved 项（具体 13 条见 JSON）

**还原结论**：该实现对“恢复”的语义是“删掉禁用脚本写入的全部值 + 写死一套默认值”。它没有读取修改前状态。如果企业策略、第三方安全软件或用户原本自定义过这些值，都会被抹除或覆盖，不能视为可靠一键还原。

## 7. Apps / 常用软件商店

### 7.1 61 个 Appx 入口

- 完整 61 行名称、LabelNum、StoreID、Appx 前缀与处理器见[附录 A](M3-Win11EasyConfig-附录-完整数据目录.md)；机器可读版为 `M3-Win11EasyConfig-功能目录.json`
- 55 项 `AutoDeal=true` 走 `IUButtonClick`；6 项特殊：85 Xbox 游戏语音窗口、86 设备制造商 HEVC、79 Solitaire、93 Teams、58 Microsoft Store、82 付费版 HEVC 扩展
- 动态创建：每 7 行一组、每组横向 3 列（名称、安装/详情、卸载），`tableLayoutPanel3`。状态刷新比较 `C|包名`/`P|包名` 缓存，避免无谓重绘；当前用户安装为深绿、预装为深紫
- 当前用户：枚举 `HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData`，只把 `Schemas\PackageFullName` 非空的子键算已装；系统预装：枚举 `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Appx\AppxAllUserStore\Applications`，按包前缀匹配
- 页面切换时异步采集，后台预取另一模式；非当前模式完成不覆盖当前 UI；3 s 定时器仅在 Apps 页可见时刷新

**通用安装** `InstallApp(pkg, method)`：依赖 `Form1.ActiveControl`，若当前控件文本为“详情”直接开商店；method 1 强制 WinGet，2 强制商店，0 看复选框 `使用WinGet安装应用`（默认未勾选=商店）。WinGet 为 `Form2.RunExe("winget", "install <StoreID> -e --accept-source-agreements --accept-package-agreements")`；商店为 PowerShell `start "ms-windows-store://pdp?hl=zh-cn&productid=<id>&mode=mini&pos=0,0,1920,1032&referrer=storeforweb"`。WinGet 缺失/抛错时弹窗并引导安装新版 WinGet。

**通用卸载**：系统预装模式用相邻 Label 的 `Tag`（完整包名）执行 `DISM.exe /Online /Remove-ProvisionedAppxPackage /PackageName:<full>`，明确说明只阻止新用户预装、不等于当前用户卸载，重确认默认 No。当前用户模式：可选确认（`卸载应用前询问` 默认勾选）→ 禁用 panel → `winget uninstall <StoreID> -e --accept-source-agreements` → PowerShell `Get-AppxPackage <前缀首段> | Remove-AppxPackage` → 若 `同时卸载相应预装应用(!)` 勾选，遍历 AppxAllUserStore 找该前缀第一个完整名并 DISM 移除预装 → 恢复 panel。全程不备份应用数据。

**特殊入口**：

| LabelNum/项 | 专用逻辑 |
|---|---|
| 85 Xbox 游戏语音窗口 | 安装：直接 HTTP 下载 `IPA_XboxSpeechToTextOverlay_SpeechToTextOverlay_x64.msix`；已装时点“详情”只提示无详情 |
| 86 来自设备制造商的 HEVC | 安装：HTTP 下载 `Microsoft.HEVCVideoExtension_neutral_._8wekyb3d8bbwe.AppxBundle`；已装时“详情”开 Store 页 |
| 82 HEVC 视频扩展（付费） | 安装：HTTP 下载 `HEVCVideoExtensions.zip`（解压运行 install.bat）；已装时切换为 Store/WinGet 安装 |
| 58 Microsoft Store | 安装：提示三选：是=WinGet ID `9WZDNCRFJBMP`；否=HTTP 下载约65MB `Microsoft.WindowsStore_neutral_._8wekyb3d8bbwe.msixbundle`；取消退出；卸载换绑 `button50_Click` 强确认后通用卸载 |
| 79 Solitaire | 安装仅走商店 URI；`button92_Click` 中另有 `taskkill WinStore.App.exe` + `UninstallAppAsync("Microsoft.MicrosoftSolitaireCollection_8wekyb3d8bbwe")`，但该事件**未绑定任何控件，为死代码** |
| 93 Microsoft Teams | 安装只弹窗说明改走 Win+C/任务栏聊天，不执行安装 |

### 7.2 WinGet 安装/修复分支

- 读取 `HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\Schemas\PackageFullName`
- 能解析版本且 `>=1.20.1881.0` 时提示已安装，仍允许继续修复
- 用户同意后下载 `http://hk.oyk.pub:5244/d/aliyun/Microsoft.DesktopAppInstaller_8wekyb3d8bbwe.msixbundle`；下载阶段先执行 `taskkill /f /im winget.exe;taskkill /f /im WindowsPackageManagerServer.exe`，最后执行 `winget source reset --force`

### 7.3 43 个常用软件入口

- 完整 43 行 SoftID、名称、检测键、备用键、固定文件名见[附录 A](M3-Win11EasyConfig-附录-完整数据目录.md)
- 列表由 `LoadSoft` 动态生成：名称标签背景色按 `SilentInstall`（false=MidnightBlue，true=RoyalBlue）区分，安装按钮、卸载按钮、状态标签；浅色刷新 = 读各软件注册表
- 状态读取：默认用目录 RegKey；若以 `Installer\UpgradeCodes` 开头，取 `HKCR\<该路径>` 的第一个值名，再拼 `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\UserData\S-1-5-18\Products\<值名>\InstallProperties`；有 RegKey2 且主键无 `DisplayVersion` 时改用备用键；读 `DisplayVersion` 与 `UninstallString`，没有卸载串但 `WindowsInstaller==1` 时拼 `msiexec.exe /x<末段名>`
- 未装：红底“未安装”、按钮“一键安装”、卸载禁用；已装：绿底显示版本、卸载可用；若手工检查更新得到服务器版本，则相同→“修复安装/绿色”，本地旧→“立即更新/橙红”，本地更高→“修复安装/深蓝提示”，非标准版本串→橙色提示自行比较；未检查更新时只显示“修复安装”
- 安装按钮 `DownloadInstallExe`：除非取消“一键安装前询问”（默认询问），否则确认后按 SoftID 查固定文件名，拼 `http://hk.oyk.pub:5244/d/aliyun/<file>` 调 `DownloadInstall`
- 卸载按钮 `UnintallSoft`：Tag 为注册表 UninstallString 时，若不以引号开头则试图在最后一个 `.exe` 后补引号，再经 `cmd` 执行；Tag 为空提示未安装。卸载串来自本机注册表，路径/参数异常时这种简单插引号可能失败
- 2 s 定时器仅在常用软件页可见时刷新；`检查软件更新` 按钮只下载远程 XML 更新“服务器版本”，不是检查主程序自身；下载临时文件清理按钮只 `rd /s /q "%temp%\aria2-1.36.0-win-64bit-build1"`，会留下自举压缩包等
- `安装系统必备软件` 按钮弹右键菜单，唯一项“VC 运行库”直接 HTTP 下载 `VisualCppRedist_AIO_x86_x64.exe`

### 7.4 `DownloadInstall` 下载执行管线（关键风险面）

1. 若 `%TEMP%\aria2-1.36.0-win-64bit-build1\aria2c.exe` 不存在，PowerShell `iwr` 从明文 HTTP 下载 `aria2-1.36.0-win-64bit-build1.zip`，`Expand-Archive` 到 `%TEMP%`，不验签/不校验哈希
2. `cd $env:temp` 进入固定 aria2 目录，删除同名旧文件，执行 `./aria2c "<Url>" -j8 -x8 -c --console-log-level=warn -o "<FileName>"`；已存在 aria2c 会被直接使用
3. 按扩展名决定后续：`.msix/.msixbundle/AppxBundle` → `Add-AppxPackage` 安装到当前用户 + `dism /online /Add-ProvisionedAppxPackage /packagepath:... /SkipLicense` 尝试预装到所有用户；`.zip` → 解压 `.\tmp` 后执行 `.\install.bat` 再删 tmp；`.exe` → 尝试直接启动（源码拼接形式为 `.\'<FileName>'`，属于异常但未实机验证的语法点）
4. 执行可选的 `AfterDownloadCMD/LastCMD`，再 `del '<FileName>'`；整体通过可见 PowerShell（`noWindow=false`，不等退出）从标准输入喂入
- 下载文件名/URL 虽来自硬编码映射，但传输无机密性、无完整性校验，且后续以管理员权限执行；被中间人、DNS/代理劫持或下载源投毒即可接管管理员权限

## 8. Explorer 弹窗（Form2）

### 8.1 文件资源管理器复选项

下表路径省略公共前缀：A=`HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced`；E=`HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer`；凡写入失败，RegControl 走第5节强制/UCPD提示；写成功无审计。检查项显示态多数为“值缺失=>默认勾选或特定默认”，见主状态读取。

| 控件 | 文案 | 勾选动作 | 取消动作 | 读取/额外动作 |
|---|---|---|---|---|
| checkBox1 | 显示所有文件的文件扩展名 | A `HideFileExt=0` | `=1` | 读取==0 为勾选 |
| checkBox2 | 在标题栏中显示完整路径 | `HKCU\...\Explorer\CabinetState\FullPath=1` | `=0` | >=1 勾选 |
| checkBox3 | 显示隐藏的文件、文件夹和驱动器 | A `Hidden=1` | `=2` | ==1 勾选 |
| checkBox4 | 隐藏受保护的系统文件(推荐) | A `ShowSuperHidden=0` | `=1` | ==0 勾选（反向语义） |
| checkBox5 | 始终显示图标，从不显示缩略图 | A `IconsOnly=1` | `=0` | >=1 勾选 |
| checkBox6 | 显示空的驱动器 | A `HideDrivesWithNoMedia=0` | `=1` | ==0 勾选（反向语义） |
| checkBox7 | 显示最近使用的文件 | E `ShowRecent=1` | `=0` | !=0 勾选；缺失返回-1→勾选 |
| checkBox8 | 显示常用文件夹 | E `ShowFrequent=1` | `=0` | 同上 |
| checkBox9 | 显示来自 office.com 的文件 | E `ShowCloudFilesInQuickAccess=1` | `=0` | 同上，不是 Office 本体 |
| checkBox10 | 任务视图 | A `ShowTaskViewButton=1` | `=0` | !=0 勾选 |
| checkBox11 | 聊天 | A `TaskbarMn=1` | `=0` | !=0 勾选 |
| checkBox12 | 小组件 | A `TaskbarDa=1` | `=0` | !=0 勾选；不结合 Dsh 策略 |
| checkBox13 | 自动隐藏任务栏 | 修改 `HKCU\...\Explorer\StuckRects3\Settings` 二进制 byte[8] 的 bit0 使之为奇 | 清除该位 | 不直接重写固定常量，读现有二进制；随后**无确认立即重启 explorer** |
| checkBox14 | 系统托盘时间显示秒 | A `ShowSecondsInSystemClock=1` | `=0` | ==1 勾选 |
| checkBox15 | 去除快捷方式的小箭头 | HKLM `SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\29` = `%systemroot%\system32\imageres.dll,197` | 删值29 | 每次切换都问是否重启 Explorer |
| checkBox16 | 去除程序图标的盾牌标识 | 同键值 `77` 写相同字符串 | 删值77 | 仅勾选时问重启；无论哪侧都 `SHChangeNotify(SHCNE_ASSOCCHANGED)` |
| checkBox17 | 创建快捷方式时不加“快捷方式”文字 | 写 E `link`=4 字节全0（REG_BINARY） | 删 `link` | 读取原始字节十六进制为 `00 00 00 00` 算勾选；问重启 |
| checkBox18 | 禁止使用 OneDrive | HKLM `SOFTWARE\Policies\Microsoft\Windows\OneDrive\DisableFileSyncNGSC=1` | 删值 | >=1 勾选；这是 OneDrive 同步策略而非卸载 |
| checkBox19 | Copilot | 删 A `ShowCopilotButton` | 写 `=0` | ==0 不勾选，缺失/其他值勾选（反向语义） |
| checkBox20 | 使用Win10资源管理器风格 | 写 HKCU `Software\Classes\CLSID\{2aa9162e-c906-4dd9-ad0b-3d24a8eef5a0}` 默认串 `CLSID_ItemsViewAdapter` 和 `{6480100b-5a83-4d1e-9f69-8ae5a88e9a33}` 默认 `File Explorer Xaml Island View Adapter`；两者 `InProcServer32` 默认=`C:\Windows\System32\Windows.UI.FileExplorer.dll_`、`ThreadingModel=Apartment` | 删这两个 HKCU CLSID 整树 | 检测必须两 CLSID 的默认值与 ThreadingModel 全匹配；切换后**无确认重启 Explorer**；仅 Win11>22000 可用（非 Win11 及 build22000 时禁用）；硬编码 C:\Windows |

不保存“原始值”：例如原 `ShowCopilotButton=1` 或原本存在的 `link` 数据，取消勾选会删除/写0，无法知道原值。

### 8.2 下拉框（SelectionChangeCommitted）

| 控件 | 选项与写入 | 读取 |
|---|---|---|
| comboBox1 | `主文件夹`(index0)=删 A `LaunchTo`；`此电脑`(index1)=写1 | 值==1 选1，否则0 |
| comboBox2 | `隐藏/仅“搜索”图标/搜索框/搜索图标和标签` → `HKCU\...\CurrentVersion\Search\SearchboxTaskbarMode=0..3` | 越界/缺失归2 |
| comboBox3 | `靠左/居中` → A `TaskbarAl=0/1` | ==0 选0否则1 |
| comboBox4 | `始终合并/任务栏已满时合并/从不合并` → A `TaskbarGlomLevel=0/1/2` | 越界归0；成功写入后**无确认重启 Explorer** |

### 8.3 右键菜单风格

- 监控两个 `HKCU\Software\Classes\CLSID\<id>\InprocServer32`：`{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}` 与 `{51668040-5e31-4023-bbe3-149163bd80f1}`。默认值（空名称）存在且 Trim 后为空视为“经典补丁已应用”
- 两者都没补丁=现代 11；都补丁=经典 10；只补一个=部分状态0，加载时自动补齐第二个后按经典显示（作者称修复新版 Win11 兼容）
- 选 Win10 经典：对每个 CLSID `CreateSubKey` 并写默认值空串，逐一验证，失败弹窗并把 radio 改回现代；成功后询问是否立即 `RestartExplorer`
- 选 Win11 现代：递归删除两个 HKCU CLSID 树并验证不再补丁；失败弹窗提示。恢复时不自动重启 Explorer；两者均无旧键值备份
- 非 Win11 禁用整个右键风格组；Win11 build22000 仅禁用 Win10 资源管理器风格

### 8.4 工具按钮

- `清空回收站`：确认后 `SHEmptyRecycleBin(handle, "", 7)`，参数 NOCONFIRMATION|NOPROGRESSUI|NOSOUND；无二次回收站、直接永久清空
- `重启文件资源管理器`：确认后杀死**所有**名为 explorer 的进程（逐进程 Kill，异常仅弹消息）；依赖系统自动重启外壳
- `刷新系统图标缓存`：只调用 `SHChangeNotify(SHCNE_ASSOCCHANGED,SHCNF_IDLIST)`，不清 `iconcache.db`
- 快速打开：`控制面板=control`、`系统设置=ms-settings:`、`网络连接=ncpa.cpl`、`上帝模式=shell:::{ED7BA470-8E54-465E-825C-99712043E01C}`、`磁盘管理=diskmgmt.msc`、`屏幕键盘=osk`、`性能选项=systempropertiesperformance`、`程序和功能=appwiz.cpl`、`计算机管理=compmgmt.msc`、`设备管理器=devmgmt.msc`、`电源选项=powercfg.cpl`、`桌面图标设置=rundll32.exe shell32.dll,Control_RunDLL desk.cpl,,0`

## 9. Edge / WebView2 弹窗（Form3）

### 9.1 状态检测

- Edge Stable：依次读 `HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge\Version`、同基 `\{224D921D-4786-3747-81C8-3C2A7897068A}\DisplayVersion`、`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\UserData\S-1-5-18\Products\D129D42268747473188CC3A2877960A8\InstallProperties\DisplayVersion`、`HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{56EB18F8-B008-4CBD-B6D2-8C97FE7E9062}\pv`；后三者标“企业版”，否则显示已安装版本
- Beta：Uninstall `Microsoft Edge Beta\Version` 或 GUID `{EE5F1C18-EF37-3048-894A-2F363967691D}\DisplayVersion`（企业版）；Dev 类似 `Microsoft Edge Dev` / `{D2B0A5B7-2117-36FF-8FBB-95978645C45C}`；Canary 读 `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge SxS\Version`
- WebView2：全局读 HKLM WOW6432 Uninstall `Microsoft EdgeWebView\Version`；当前用户读 HKCU Uninstall `Microsoft EdgeWebView\Version`
- 状态标签未安装=红、普通已装=绿、企业版=蓝

### 9.2 安装/升级

- 下拉四项：正式版 Stable、测试版 Beta、开发版 Dev、金丝雀版 Canary。确认后用可见且等待的 PowerShell：设窗口标题、`cd $env:temp`、`iwr` 下载微软官方 HTTPS 地址到 `%TEMP%\MicrosoftEdgeSetup_<channel>.exe`、`Start-Process -Wait` 安装，再刷新状态。未校验下载文件签名/哈希（依赖 HTTPS 与安装器自身）
- 官方 URL：Stable `https://c2rsetup.officeapps.live.com/c2r/downloadEdge.aspx?platform=Default&source=EdgeStablePage&Channel=Stable&language=zh-cn&brand=M100`；Beta/Dev/Canary 为 `https://c2rsetup.edog.officeapps.live.com/c2r/downloadEdge.aspx?platform=Default&source=EdgeInsiderPage&Channel=Beta|Dev|Canary&language=zh-cn`
- WebView2 全局安装/升级：确认后可见 PowerShell `iwr https://go.microsoft.com/fwlink/p/?LinkId=2124703 -OutFile %TEMP%\MicrosoftEdgeWebview2Setup.exe` 后 `Start-Process -Wait`

### 9.3 卸载与破坏性删除

- **Stable 强制卸载**：三次确认（默认 No）后依次查四个注册表位置找卸载串/安装位置；找到后 `taskkill /f /im msedge.exe`，`rd /S /Q` 删除注册的 InstallLocation、`%ProgramFiles(x86)%\Microsoft\Edge`、`...\Temp`、`...\EdgeCore`；停更新服务/删 EdgeUpdate/EdgeCore 目录、删更新计划任务与相关注册表（见下）；删开始菜单/桌面/任务栏/Quick Launch 快捷方式；PowerShell 移除 `*Microsoft.MicrosoftEdge.Stable*` Appx；最后另问是否删除 `%localappdata%\Microsoft\Edge` 用户数据（默认 No）。无备份/无回收站
- Stable 清理的注册表范围：HKLM `SOFTWARE\Clients\StartMenuInternet\Microsoft Edge`、`...\Uninstall\Microsoft Edge`、`SOFTWARE\Classes\MSEdgeHTM`、`MSEdgePDF`、按前缀 `MicrosoftEdgeUpdate.`、`microsoft-edge`（HKLM/HKCU Classes）；`App Paths\msedge.exe`；HKCU Run 中 `MicrosoftEdgeAutoLaunch_*`/`Microsoft Edge Update`；HKCU `ApplicationAssociationToasts` 的 `MSEdgeHTM_*`/`MSEdgeMHT_*`；WOW6432 Uninstall 的 Microsoft Edge/Update/{224D...}；MSI UserData Products、HKCR/HKLM Installer Features/Products/Components 的 `D129D422...`；`HKLM\Software\Microsoft\Edge` 整树；`HKLM\SOFTWARE\Microsoft\Active Setup\Installed Components\{9459C573-B17A-45AE-9F64-1857B5D58CEE}`；EdgeUpdate Clients `{56EB...}`；`HKCU\Software\Microsoft\Edge` 整树
- Beta/Dev：取对应卸载串，非 `MsiExec.exe` 开头追加 ` --force-uninstall`，MSI 开头追加 `/quiet`，经 cmd 执行；Canary 同理取 HKCU SxS。问是否删 `%localappdata%\Microsoft\Edge <Beta|Dev|SxS>` 用户数据。无检测文件是否存在、无备份
- **全局 WebView2 强制卸载**：读 HKLM WOW6432 Uninstall `Microsoft EdgeWebView\UninstallString`，两次确认；`taskkill /f /im Widgets.exe`、`WidgetService.exe`、`msedgewebview2.exe`；执行 `<UninstallString> --force-uninstall`；延时1s 后 rd InstallLocation；尝试删 Uninstall 键、EdgeUpdate Clients `{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`、HKCU `Software\Microsoft\EdgeWebView`。后三次 `DelSubKeyTree` 把子键名传空串，按 .NET 语义可能抛异常被吞，存在清不干净的风险
- **当前用户 WebView2 卸载**：取 HKCU Uninstall `Microsoft EdgeWebView\UninstallString`，确认后追加 `--force-uninstall` 执行；无额外目录清理

### 9.4 禁止自动更新与启动增强

- “🚫禁止Edge和WebView2自动更新”：确认后执行 `EndEdgeUpdateService`，不询问是否重启；之后提示只要重装任一组件，更新服务和计划任务会被微软重建，需要再次点击
- `EndEdgeUpdateService`：杀 `MicrosoftEdgeUpdate.exe`；`sc delete MicrosoftEdgeElevationService`、`edgeupdate`、`edgeupdatem`；rd 四个 EdgeUpdate/EdgeCore 用户与机器目录；删除名称含 MicrosoftEdge 的更新计划任务（`schtasks /query /fo csv | findstr /I MicrosoftEdge` 解析后逐个 `/Delete /F /TN`）；删 HKCU `Software\Microsoft\EdgeUpdate`、HKLM WOW6432 Uninstall `Microsoft Edge Update`；删两处 Uninstall 的 `ModifyPath` 值及 HKCU Run `Microsoft Edge Update`
- “禁止Edge启动增强功能（开机启动、后台驻留）”：勾选写 `HKLM\SOFTWARE\Policies\Microsoft\Edge\StartupBoostEnabled=0`；取消删除该值。加载时该值==0 即勾选

## 10. “其他设置”弹窗（Form4）

### 10.1 系统功能调节

| ID | 文案 | 开启/启用侧 | 禁用/关闭侧 | 检测与注意 |
|---|---|---|---|---|
| 1 | 系统休眠 | `powercfg /h on 2>&1`，输出含 `not support`/`不支持` 则失败并恢复 UI | `powercfg /h off`，并禁用快速启动面板 | 用 `File.Exists(%SystemRoot%\..\hiberfil.sys)` 判开启；关闭休眠会删休眠文件且使快速启动不可用，未提示 |
| 2 | 快速启动 | 注册表 `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power\HiberbootEnabled=1` | `=0` | ==0 显示关；休眠关闭时整个面板禁用 |
| 3 | SysMain服务 | `sc config SysMain start=auto && sc start SysMain`，临时锁 panel/刷新按钮，强制重查 mmagent | `sc stop SysMain && sc config SysMain start=disabled` | `ServiceController.Status==Running` 判开启；P4/P5/P6/P7/P8 都只在 SysMain 开时可用；无输出错误处理 |
| 4 | 内存压缩 | PowerShell `enable-mmagent -mc` | `disable-mmagent -mc` | 从 `get-mmagent` 找精确子串 `MemoryCompression            : True`；操作期间隐藏单选显示 loading，不解析命令失败 |
| 5 | 应用预启动 | `enable-mmagent -ApplicationPreLaunch` | `disable-mmagent -ApplicationPreLaunch` | 同理解析 `ApplicationPreLaunch         : True` |
| 6 | 应用启动预取（只读） | 两个按钮 Enabled=false 且无 Click | — | 仅显示 `ApplicationLaunchPrefetching : True`，不支持设置 |
| 7 | 内存页面合并 | `enable-mmagent -PageCombining` | `disable-mmagent -PageCombining` | 解析 `PageCombining                : True` |
| 8 | 最大预取文件数（界面“最大预取文件数”，实际 `MaxOperationAPIFiles`） | NumericUpDown 范围1–8192，默认512；应用执行 PowerShell `Set-MMAgent -MaxOperationAPIFiles <n>`；双击标签复位512 | — | 读取正则 `MaxOperationAPIFiles\s*: ([0-9]+)` 后却 `int.TryParse(match.Value.Trim())`，匹配串含字段名必然失败，`result` 保持0，因此刷新基本不会显示真实值；设置后不验证 |
| A | 远程协助 | `HKLM\SYSTEM\CurrentControlSet\Control\Remote Assistance\fAllowToGetHelp=1` | `=0` | <=0 显示关 |
| B | 远程桌面 | `HKLM\SYSTEM\CurrentControlSet\Control\Terminal Server\fDenyTSConnections=0` | `=1` | >=1 显示关；只改此值，不保证 NLA/服务/防火墙完整可用 |

- 远程桌面端口 `numericUpDown2` 范围1000–65535，默认3389，读取 `...\Terminal Server\WinStations\RDP-Tcp\PortNumber`；双击“远程桌面”标签复位3389。点“更改端口”确认后直接写 PortNumber，随后问是否加防火墙规则；同意则 PowerShell 删旧 `RDPPORTLatest-TCP-In/UDP-In`，新建同名入站 Allow TCP/UDP 本地端口规则；弹“成功”不检查错误，需重启
- `禁止微软UCPD驱动`：读取 `HKLM\SYSTEM\CurrentControlSet\Services\UCPD\Start==4`。勾选确认后 `sc config UCPD start= disabled && schtasks /change /disable /tn "\Microsoft\Windows\AppxDeploymentClient\UCPD velocity"`；取消勾选确认后 `sc config UCPD start= auto && sc start UCPD && schtasks /change /enable ...`（两处成功弹窗标题都写“已成功禁止UCPD”）。无备份、不改回原本启动类型、不检查错误，需重启

### 10.2 右侧系统工具

- `防火墙状态...` → `firewall.cpl`；`防火墙规则设置...` → `wf.msc`
- `刷新DNS解析缓存` → `ipconfig /flushdns`
- `事件查看器...` → `eventvwr.msc`
- `修改HOSTS文件` → `notepad %SystemRoot%\System32\drivers\etc\hosts`，无备份/编码处理
- `清除系统日志`：确认“完全清除”，按钮变黑显示“正在清除中……”；后台线程先 `taskkill /f /im mmc.exe`（杀所有 MMC，不只事件查看器）；Win11：找 EventLog 服务，Running 则 Stop，轮询至 Stopped，最多10次 `rd /S /Q "%windir%\System32\winevt\Logs"`（每次隔200ms直到目录消失），再 `md` 重建目录并尝试启动 EventLog；Win10：PowerShell `Get-EventLog -List` 对每个日志 `Clear-EventLog`。完成后按钮闪绿/蓝 20 次×150ms≈3s 后复位。**不可恢复，且强杀所有 MMC 会关闭正在使用的其他管理控制台**

## 11. “隐私”弹窗（Form5）

所有更改立即生效，仅当前用户或指定策略范围；没有恢复默认按钮、无备份/日志。复选框文案与勾选语义如下，尤其注意“禁止…”项是勾选=关闭，而“允许…”项是勾选=功能开启。

| # | 界面文案 | 勾选动作 | 取消动作 | 读取/注意 |
|---|---|---|---|---|
| 1 | 搜索界面禁止云内容搜索 | `HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search\AllowCloudSearch=0` | 删值 | ==0 勾选 |
| 2 | 搜索界面禁止Web搜索（仅当前用户） | `HKCU\Software\Microsoft\Windows\CurrentVersion\Search\BingSearchEnabled=0`，成功后提示仅隐藏 Web 结果、仍可能联网 | 删值 | ==0 勾选；勾选成功走 MessageBox 提示 |
| 3 | 禁止本地存储搜索历史记录（仅当前用户） | `HKCU\...\SearchSettings\IsDeviceSearchHistoryEnabled=0` | 删值 | ==0 勾选 |
| 4 | 允许应用使用广告ID展示个性化广告 | `HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo\Enabled=1` | 写 `=0` | !=0 勾选；默认建议取消 |
| 5 | 允许网站通过访问语言列表来显示本地相关内容 | 删 `HKCU\Control Panel\International\User Profile\HttpAcceptLanguageOptOut` | 写 `=1` | <=0 勾选（缺失=-1也算勾选）；与文案反向存储 |
| 6 | 允许Windows跟踪应用启动以改进搜索结果 | `HKCU\...\Explorer\Advanced\Start_TrackProgs=1` | `=0` | !=0 勾选 |
| 7 | 在设置应用中为我显示建议的内容 | `HKCU\...\ContentDeliveryManager\SubscribedContent-338393Enabled`、`-353694Enabled`、`-353696Enabled` 同写1 | 三个都写0 | 任一 !=0 即勾选；缺失 -1 被视为开启 |
| 8 | 禁止Windows更新传递优化 | `HKEY_USERS\S-1-5-20\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Settings\DownloadMode=0` | 写1 | ==0 勾选；写的是服务账户 SID，不是当前用户策略键，0也不等于完整禁用 DO |
| 9 | 禁止Win大版本更新（如23H2→24H2） | HKLM `SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate` 写 `TargetReleaseVersion=1`、`TargetReleaseVersionInfo=<当前DisplayVersion>` | 删这两值 | `TargetReleaseVersion==1 && TargetReleaseVersionInfo.Equals(DisplayVersion)` 才勾选；若前者为1而后字符串缺失，`.Equals` 空引用，加载可能异常 |
| 10 | Windows更新不包括恶意软件删除工具 | HKLM `SOFTWARE\Policies\Microsoft\MRT\DontOfferThroughWUAU=1` | 删值 | >0 勾选 |
| 11 | 自定义墨迹书写和键入词典 | HKCU `Software\Microsoft\Personalization\Settings\AcceptedPrivacyPolicy=1` | `=0` | >0 勾选；是正向“允许”项，建议取消 |

**开始菜单推荐项目行数**（`panel1`）：RadioButton Tag 映射 一行=1、三行默认=0、四行=2，写 `HKCU\...\Explorer\Advanced\Start_Layout`；读取 1→一行，2→四行，其他（含0/缺失）→三行。无确认。

**防火墙/搜索服务按钮**：

- `添加防火墙规则`：确认后 PowerShell `Remove-NetFirewallRule -DisplayName "阻止Windows搜索联网"`，再 `New-NetFirewallRule -DisplayName "阻止Windows搜索联网" -Direction Outbound -Program "C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe" -Action Block`；硬编码路径，未验证存在/命令成功却总弹成功
- `移除防火墙规则`：确认后按同名 `Remove-NetFirewallRule`；总弹成功
- `停止并禁止Windows Search服务`：确认后 `sc stop WSearch && sc config WSearch start=disabled`，总弹成功
- `恢复并允许Windows Search服务`：确认后 `sc config WSearch start=delayed-auto&&sc start WSearch `，总弹成功

## 12. 辅助入口、网络端点与落盘位置

### 12.1 关于、打赏、检查更新

- `打赏`：用 `File.WriteAllText` 写 `%TEMP%\ds.html`（内嵌 HTML/CSS），含远程图片 `https://jump.oyk.pub/win11easyconfig-reward.png` 与最新版链接 `https://newhk.oyk.pub/get_win11_easy_config.php`，再 `explorer "%temp%\ds.html"`；会向跳转域名暴露 IP/浏览器元数据
- `检查软件更新`：按钮禁用并显示“检测中……”，隐藏 PowerShell `cd $env:temp;iwr -Uri "http://hk.oyk.pub:5244/d/aliyun/win11easyconfig_software.xml" -OutFile win11easyconfig_software.xml`，用 `XmlDocument.Load` 解析根节点每个子节点 `id` 属性与 `InnerText`，存入 `SoftwareInfo`；成功 toast 并刷新常用软件按钮，失败 toast。解析无 schema、无签名、明文 HTTP；它只检查内置软件目录版本，**不检查主程序自身版本**
- `检查更新`结果提示是顶部 WPF 半透明通知；不作任何自动安装

### 12.2 联网端点汇总

| 主机/协议 | 用途 |
|---|---|
| `http://hk.oyk.pub:5244/d/aliyun/` | aria2、WinGet、Store/HEVC/Xbox 包、软件版本 XML、全部43常用软件安装文件；明文 |
| `http://dl.oyk.pub/VisualCppRedist_AIO_x86_x64.exe` | VC++ 运行库；明文 |
| `https://jump.oyk.pub/win11easyconfig-reward.png`、`https://newhk.oyk.pub/get_win11_easy_config.php` | 打赏/最新版 HTML；HTTPS |
| `https://c2rsetup.officeapps.live.com/...`、`https://c2rsetup.edog.officeapps.live.com/...` | Edge Stable/Beta/Dev/Canary 安装器；HTTPS |
| `https://go.microsoft.com/fwlink/p/?LinkId=2124703` | WebView2 Evergreen 安装器；HTTPS |
| `ms-windows-store://pdp?...`、`windowsdefender://Threatsettings` | 调起系统商店详情、安全中心；非网络 API |
| `winget install/uninstall`、`winget source reset --force` | WinGet 自行访问微软源，主程序不实现 TLS/下载校验 |

代码中未出现 HttpClient/Socket/WebClient 等直接遥测；所有程序自有下载经 PowerShell `iwr` 或 aria2。样本静态分析不能保证远端当前内容未被替换、是否仍在线或所含第三方安装器自身行为。

### 12.3 实际落盘

- 程序本体不写 `data\settings.json` 或自有配置；只读 `data\` 的脚本和 MinSudo。下载临时目录 `%TEMP%\aria2-1.36.0-win-64bit-build1\`、`%TEMP%\aria2c.zip`（自举后未清）、`%TEMP%\tmp\`（zip 安装临时）、`%TEMP%\MicrosoftEdgeSetup_*.exe`、`%TEMP%\MicrosoftEdgeWebview2Setup.exe`
- `%TEMP%\ds.html`、`%TEMP%\win11easyconfig_software.xml`
- `%SystemRoot%\Temp\Win11EasyConfig\`：`DisableWD.log/.done/.prev`、`EnableWD.log/.done/.prev`、`DisableAutoStart.log/.done`
- `HKLM\SOFTWARE\Win11EasyConfig\WriteTest=1` 提权测试键
- 清空事件日志后重建 `%windir%\System32\winevt\Logs`
- Edge/WebView2 用户资料/安装目录、回收站、Explorer 进程等按各节所述外部副作用

## 13. 随包 `data\` 与依赖文件

| 文件 | 大小 | SHA-256 | 说明 |
|---|---:|---|---|
| `DisableWD.bat` | 5,390 | `58553ffa4ead75489dd69c55ec81ea2754ed9b41f61b52c68a2266893bcf9c15` | ASCII/UTF-8，无BOM；Defender 禁用序列，详见6.3 |
| `EnableWD.bat` | 6,116 | `176ef0b687b39cd157f091852fd8567c755695e4cfa64b30dd8eec47e7ce07e3` | ASCII/UTF-8，无BOM；恢复序列，详见6.4 |
| `WD_DisableAutoStart.bat` | 1,737 | `c1afe6298e860533f3fcd7293ecf0b4f473f13d2c7d8a46055c259791dc68192` | 提权重试补刀：先停 WinDefend/WdNisSvc/Sense，再每约2s（ping -n3）最多3轮对 WinDefend/WdNisSvc/WdBoot/WdFilter/WdNisDrv 设 disabled，对 Sense/SecurityHealthService 设 demand、wscsvc 设 auto；发现 WinDefend Start为0x4提前结束；日志 DisableAutoStart.log/done |
| `WD_DefenderDisableAll.reg` | 27,726 | `c5c47f9676c4a81532dc7bdd77c08ac589f8e21964d6292586643fce83279c06` | UTF-16LE BOM，内容见6.5 |
| `WD_DefenderRestoreAll.reg` | 23,606 | `1f865fb8a594097f8669b163003cd4f7fe4c4934a203e94382b9707cf1f3c837` | UTF-16LE BOM，仅删除值，**非原值快照** |
| `smartscreen\disable.reg` | 888 | `ba4586f8e85bd92792e26b4c7d5c26b7023ec142f758da757e42f65dd1670c22` | 删除 SmartScreen COM 注册10分支 |
| `smartscreen\restore.reg` | 23,212 | `f1fadf92ef62760d73330d2660c76e03687a6ec4f2f5a0a7226e4fc90e78a3bf` | 硬编码恢复20键50值（含安全描述符） |
| `MinSudo.exe` | 147,456 | `acf768406de3dcd3c50b9040df569d4e2bb5dd1ac5392eb00bad839e2bdf90bf` | 原生 x64 PE，`M2-Team` / NanaRun，`MinSudo 1.0 Preview 3 (Build 92)`，Unsigned；PDB 路径 `D:\Projects\MouriNaruto\NanaRun\Output\Binaries\Release\x64\MinSudo.pdb` |
| `readme.txt` | 87 | `f193c69deee2058dbc88c6af821e02e419dae4fccc4dfb8755b3628900372fa5` | UTF-8 BOM：“请勿删除和修改此文件夹中的任何内容…” |

**MinSudo 边界审计**：它是独立原生 CRT 程序，非 .NET；导入 `OpenProcessToken/AdjustTokenPrivileges/DuplicateTokenEx/SetTokenInformation/SetThreadToken/CreateProcessAsUserW/OpenSCManagerW/OpenServiceW/StartServiceW/ShellExecuteExW/WTSEnumerateProcessesW/CreateEnvironmentBlock` 等。Unicode 字符串给出 NanaRun 项目、MinSudo 版本及参数：`--NoLogo/-NoL`、`--Verbose/-V`、`--WorkDir`、`--System/-S`、`--TrustedInstaller/-TI`、`--Privileged/-P`、`--Version`、帮助；默认命令 `cmd.exe`。清单 `asInvoker`，提权由工具内部令牌操作完成。主程序只用到 `--TrustedInstaller` 与 `--Privileged --NoLogo`。本报告完整覆盖主程序托管逻辑；对第三方 MinSudo 仅做到版本/接口/导入/哈希审计，未声称完成其全部本地函数逐条还原。

## 14. 缺陷、风险与不可直接移植点

| 级别 | 发现 | 证据/影响 |
|---|---|---|
| 严重（供应链） | HTTP 下载后以管理员执行，无签名/哈希；预测路径 aria2c 若已存在直接执行 | `Form1.DownloadInstall` L2900–2932；43 软件、WinGet、Store离线、VC++、XML 全覆盖；MITM/源投毒即管理员代码执行 |
| 严重（安全功能） | 有意停用/强杀 Defender 与多个安全服务、写关闭策略、降内核缓解/PPL/SmartScreen/附件风险提示 | 第6节；禁用后系统真实失去防护，不是 UI 隐藏 |
| 严重（恢复） | 无通用备份；Defender恢复是删160值+硬编码默认；批量写测试键；删除整 Associations 键、整个用户Edge目录可选 | 第5/6/9节；用户原有策略、许可/服务类型差异、其他关联策略可能永久丢失 |
| 高（提权链） | 启动即自动 runas；调用未签名 MinSudo 以 TrustedInstaller 执行脚本；UCPD fallback 用 mshta+ActiveX 隐藏写注册表 | 易被 EDR/杀软拦截，也扩大被利用面；无任何签名校验 |
| 高（不可逆操作） | 强制卸载 Edge 正式版/全局 WebView2、清空用户数据、全面清事件日志、清 DNS、杀 explorer/mmc | 第8/9/10节；部分为批量强杀、无回收站/导出，Edge删除范围很宽 |
| 高（远程暴露） | 一键开放 RDP 自定义 TCP/UDP 入站，远程协助可开启 | `Form4.TurnToolAsync` case B/A、`button3_Click`；不检查当前网络/防火墙配置，可能不必要暴露 |
| 中（命令/输出健壮性） | sc/netsh/bcdedit/DISM/PowerShell 大量不检查退出码；按英文关键字 `Ok.`/`successfully`/`not support`、固定格式 `get-mmagent` 解析 | 非英文SKU、输出格式变动或权限失败时 UI 假成功/误判 |
| 中（确定代码缺陷） | `MaxOperationAPIFiles` 正则结果整串 `int.TryParse` 恒失败；Form5 `TargetReleaseVersionInfo` 可能空引用；WebView2 卸载空子键名可能失败；多处重复/死代码 | 见下表与第15节 |
| 中（完整性/可用性） | 固定服务器、旧版 aria2/WinGet/软件文件名，远端更新可令入口失效或下载非预期内容；PowerToys 检测前缀仅 ImageResizer 子包，疑似漏检 | `AppPackagePrefixes["88"]="Microsoft.PowerToys.ImageResizerContextMenu_"`；静态不能保证当前远端状态 |
| 中（UI真实态） | 很多开关只改一处但读取看多处，或只写成功即显示；缺失注册表值按 -1 处理导致若干“允许”默认勾选 | P03、P57、Form2 check7/8/9/19、Form5 check5/7 等 |
| 低（隐私） | 打赏页本地HTML加载远程图片/链接，暴露访问行为 | `button123_Click` 第3299–3304行；仅用户点击后发生 |
| 低（性能） | 系统信息页20ms常数动画；软件/商店/Defender状态轮询在可见页运行；大量同步 WMI 调用在后台线程 | 与 WinAtelier 空闲停帧、切页无阻塞红线相冲突 |

**值得优先记录的具体缺陷**

- `RefreshMmAgentStateAsync` 的 `int.TryParse(match.Value.Trim(), out result)` 永远尝试解析带字段名的文本，导致数字不会载入；用户设置后也没有回读验证
- `Form5_Load` 在 `TargetReleaseVersion==1` 但 `TargetReleaseVersionInfo` 缺失时调用 `null.Equals(...)`，可能未处理异常
- P57 on/off 分支都重复写 `EnableSecureUIAPaths`，少一次独立校验，on 分支只是尽力恢复基线而非原值
- Form4 的 `SetMmAgentAsync` 用 PowerShell/cmd 文本交互未检查退出码；`ApplyMmAgentAsync` 仅隐藏按钮，不阻止命令失败仍按尝试值回显直到下次刷新
- `Form2.RestartExplorer` 不自行启动 explorer，依赖系统 AutoRestartShell；若系统配置禁用自动重启，用户会暂时失去外壳
- `Form3.EndEdgeUpdateService` 先删 EdgeUpdate/EdgeCore，可能导致后续想用自动更新恢复时缺少组件，只能重装；成功提示未核验各删除命令
- `Form1.CheckFile` 只查 MinSudo，不查批处理/注册表附件是否存在；附件缺失时 Defender 流程会失败并写不完整日志
- `WdLogDir` 与完成检测路径不一致：批处理输出到 `%SystemRoot%\Temp\Win11EasyConfig`，未被调用的 `IsWdLogCompleted/GetWdLogIncompleteTip` 却读 `exe\data`；这些是死代码，但显示“把%WindowsTemp日志发给作者”，排查体验差
- `EnsureAdministrator` 中误把换行写成字面 `\\r\\n`，提示会显示反斜杠（正常启动已提权，很少触发）
- 仅声明、无 UI/调用路径的非生命周期方法：`GetAutoScaleFactor`、`IsRealtimeProtectionOn`、`IsTamperProtectionOn`、`IsDefenderEngineRunning`、`SetRegDWordQuiet`、`IsServiceInScm`、`GetWdLogIncompleteTip`、`WdPolicyRebootedSinceWrite`、`IsDefenderDisabledByPolicy`、`IsWdServiceDisabled`、`IsWdPolicyDisabled`、`button92_Click`；`IsWdLogCompleted` 只被已死的 `GetWdLogIncompleteTip` 引用。它们不构成用户可达功能，但解释了旧版检测逻辑残留

## 15. 静态覆盖度与证据索引

### 15.1 已覆盖功能

- [x] 入口、OS版本分支、自提权、单实例、异常处理、DPI、通知窗
- [x] Form1 全部 16 个双态设置、状态回读、失败回写
- [x] Defender 状态、禁用、恢复、批处理、注册表全套值、日志路径
- [x] Apps 61 项、6 特殊分支、WinGet/Store/卸载/DISM、状态缓存
- [x] 常用软件43项、检测/版本比较/卸载/下载/更新XML/临时清理/VC++菜单
- [x] Form2 20 复选、4下拉、右键菜单风格、Explorer 重启/回收站/图标通知/12快速入口
- [x] Form3 四通道 Edge、WebView2全局/用户、状态、更新禁用、启动增强
- [x] Form4 休眠/快速启动/SysMain/mmagent四开关与数值/远程协助/RDP端口/防火墙/UCPD/事件日志/DNS/HOSTS
- [x] Form5 11复选、开始菜单行数、搜索防火墙/服务
- [x] 嵌入资源、外置 data 全部文件哈希及脚本行为、MinSudo接口边界
- [x] 网络端点、下载执行链、落盘、风险、缺陷、认证/授权/备份缺口

### 15.2 证据文件（相对 WinAtelier 根目录）

| 路径 | 内容 |
|---|---|
| `.work\re-win11easy\decompiled\Win11EasyConfig\Form1.cs` 等18个.cs | ILSpy 全量反编译源码，主证据 |
| `.work\re-win11easy\reports\pe-inspect.txt` | 样本 PE/CLR/资源/节区熵 |
| `.work\re-win11easy\reports\minsudo-pe.txt` | MinSudo PE/导入/节/调试目录 |
| `.work\re-win11easy\reports\ui-controls.txt` | 各窗体控件文案、初值、事件绑定自动枚举（365行） |
| `.work\re-win11easy\reports\reg-inventory.json` | 4个reg文件逐键逐值完整机器清单（含编码、删除/写入、原始值） |
| `.work\re-win11easy\scripts\parse_reg.py`、`build_catalog.py`、`render_appendix.py` | 可复现解析脚本 |
| `.work\re-win11easy\resources\` | ILSpy 提取的嵌入 ToolTip/icon/setting/Defender 图像 |

### 15.3 未做/边界

- 未进行动态运行、网络抓包、实际下载包安全检查或兼容性实测；凡是依赖远端/本机实时状态均标为静态结论
- 未逐函数还原第三方原生 `MinSudo.exe`（仅确定版本、导入、参数与主程序调用方式）
- 远端域名当前是否仍在线、返回文件当前哈希/签名与恶意性未验证；报告只判定客户端**缺少校验并采用明文 HTTP**

## 16. 面向 WinAtelier 的接入结论（仅分析，未写接入代码）

1. **不能直接搬运实现**：样本无备份/回滚、无网络完整性校验、自动管理员运行、使用 mshta/UCPD 绕过和硬编码英文输出，逐条触碰本项目的发布红线与安全边界；且原程序未附可确认的再分发许可证，Defender 注册表注释声称取自 DefenderRemover（MIT/GPL），需先厘清许可与来源
2. **可独立立项为 M3 的只读/可逆子集**：显示当前状态、解释风险、在明确同意后通过 `wa-win` 封装执行，并把复杂变更放新 crate `wa-feature-tweak`，经 `wa-app` 暴露，不在 `wa-ui` 直接做系统调用
3. **任何写操作先快照**：记录键是否存在、值类型、原始数据、服务原启动类型/状态、BCD原值、计划任务原状态等，写 `data\` 下 `.reg` + `rollback.json` 并逐项审计；禁用 Defender/清日志/删用户数据不应做“尽力删除+写死默认”的一键恢复
4. **下载链必须重设计**：只走 HTTPS 官方固定域名、锁定版本、验证发布者签名/哈希，下载与执行分离，绝不执行 `%TEMP%` 可预测路径的既有二进制，不通过 PowerShell 文本管道拼接未校验变量；第三方软件商店如需接入应单独列供应链信任与许可
5. **高风险项分级**：Defender/安全中心、HVCI/VBS/DEP/内核缓解、UAC、WDAC、UCPD、RDP防火墙、清除事件日志、强制卸载 Edge/WebView2 等必须单独高危分区与二次确认；默认不提供“自动关闭全部防护”
6. **性能/UI**：如未来做页面，应使用 `widgets.rs` 既有控件与稳定 `stack!`、收敛停帧；不要复制 20ms 无限往返动画、同步长命令或无上限轮询

—— 报告完 ——
