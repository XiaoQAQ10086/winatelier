# 附录 A｜Windows11轻松设置 完整内置目录（机器提取）

本附录由 ILSpy 反编译源码自动提取，与主报告配套。源码位置：`.work/re-win11easy/decompiled/Win11EasyConfig/Form1.cs`（源码行 68–178、208–271、3025–3073）

## A.1 常用软件目录：43 项

所有 43 项均有固定下载文件名，下载 URL 统一为 `http://hk.oyk.pub:5244/d/aliyun/<downloadFile>`。`SilentInstall` 在源码中只影响名称背景色，不改变 PowerShell 启动参数；是否真正静默由打包文件决定，静态无法确认。

| # | SoftID | 界面名称 | 检测注册表路径（优先） | 备用路径 | 固定下载文件 |
|---:|---|---|---|---|---|
| 1 | `winrar` | WinRAR官方简体中文注册版 | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\WinRAR archiver` | — | `winrar-x64-sc-SI.zip` |
| 2 | `notepad3` | NotePad3（替代记事本） | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Notepad3_is1` | — | `Notepad3_x64_SI.zip` |
| 3 | `xnviewmp` | XnViewMP看图软件 | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\XnView MP (x64)_is1` | — | `XnViewMP-win-x64-SI.zip` |
| 4 | `potplayer` | PotPlayer媒体播放器 | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PotPlayer64` | — | `PotPlayerSetup64-SI.zip` |
| 5 | `7zip` | 7-Zip压缩解压缩软件 | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\7-Zip` | — | `7z.zip` |
| 6 | `everything` | Everything极速文件搜索 | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Everything` | — | `everything-SI.zip` |
| 7 | `xshell` | Xshell个人免费版 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\InstallShield_{4E3C6853-2BAC-4D1D-AD22-D820D0426FE0}` | — | `XshellP_SI.zip` |
| 8 | `xftp` | Xftp个人免费版 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\InstallShield_{E39EDB79-D3A2-462C-B016-69FB50B4061E}` | — | `XftpP_SI.zip` |
| 9 | `youdaonote` | 有道云笔记 | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\e0397fb9-ce0d-5ee5-8455-1e3dc75b4034` | — | `youdaonote-SI.zip` |
| 10 | `unlocker` | IObit Unlocker | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\IObit Unlocker_is1` | — | `unlocker-SI.zip` |
| 11 | `qq` | 腾讯QQ（经典版） | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{052CFB79-9D62-42E3-8A15-DE66C2C97C3E}` | — | `QQ_Setup.exe` |
| 12 | `qqnt` | 腾讯QQ（全新体验版） | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\QQ` | — | `qqnt.zip` |
| 13 | `wx` | 微信电脑版 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Weixin` | — | `WeChatSetup.exe` |
| 14 | `tim` | 腾讯TIM（QQ简化版） | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\TIM` | — | `TimSetup.exe` |
| 15 | `qqmusic` | QQ音乐 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\QQMusic` | — | `QQMusic_YQQWinPCDL.exe` |
| 16 | `wpsperson` | WPS Office 个人版 / （建议WPS会员用户使用） | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kingsoft Office` | — | `wpsperson.zip` |
| 17 | `wps` | WPS Office 专业增强版 / （已激活版） | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Kingsoft Office` | — | `WPS2019_JM.exe` |
| 18 | `baidupan` | 百度网盘 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\百度云管家` | — | `BaiduNetdisk_Setup.exe` |
| 19 | `aliyunpan` | 阿里云盘 | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\300f80e0-781e-56db-ae9d-9d0190486ca9` | — | `aDrive.exe` |
| 20 | `quark` | 夸克浏览器（夸克网盘） | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\{FB7670C2-7F99-426D-B687-21BB585A5C73}_is1` | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{FB7670C2-7F99-426D-B687-21BB585A5C73}_is1` | `QuarkCloudDrive.exe` |
| 21 | `weiyun` | 腾讯微云网盘 | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\WeiyunDisk` | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\c5cf1501-68df-5d7e-9349-7223666c05d9` | `WeiyunApp-Setup-X64.zip` |
| 22 | `mcloud` | 中国移动云盘 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\中国移动云盘` | — | `mCloud_Setup.zip` |
| 23 | `123pan` | 123云盘 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\123pan` | — | `123PanSetup.zip` |
| 24 | `onedrive` | 微软OneDrive网盘 | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\OneDriveSetup.exe` | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\OneDriveSetup.exe` | `OneDriveSetup.exe` |
| 25 | `raylink` | RayLink远程控制软件 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\RayLink` | — | `RayLink_Setup.exe` |
| 26 | `git` | Git For Windows | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Git_is1` | — | `Git-64-bit.exe` |
| 27 | `torgit` | TortoiseGit简体中文版 | `Installer\UpgradeCodes\11E0D64FA17F0A84A8B7DF68965B80C0` | — | `TortoiseGit-SI.zip` |
| 28 | `golanguage` | GO语言 | `Installer\UpgradeCodes\0567AE226CA41004FB924F8B77D51B0C` | — | `go-SI.zip` |
| 29 | `sogouwubi` | 搜狗五笔输入法 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Sogou WBInput` | — | `sogou_wubi.zip` |
| 30 | `sogoupinyin` | 搜狗拼音输入法 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Sogou Input` | — | `sogou_pinyin.zip` |
| 31 | `baidupinyin` | 百度拼音输入法 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\BaiduPinyin` | — | `BaiduPinyinSetup.zip` |
| 32 | `wymusic` | 网易云音乐 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\网易云音乐` | — | `NeteaseCloudMusic_Music_official.zip` |
| 33 | `kgmusic` | 酷狗音乐 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\酷狗音乐` | — | `kugou.zip` |
| 34 | `kwmusic` | 酷我音乐 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\KwMusic7` | — | `kwmusic.zip` |
| 35 | `baidumusic` | 千千音乐（原百度音乐） | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\ba146a37-f4c4-53cd-ab56-7c24cc2483f9` | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\ba146a37-f4c4-53cd-ab56-7c24cc2483f9` | `qianqian_music.zip` |
| 36 | `bilibili` | 哔哩哔哩bilibili | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\BiliBili` | — | `bili_win-install.zip` |
| 37 | `txvideo` | 腾讯视频 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\qqlive` | — | `TencentVideo.zip` |
| 38 | `iqiyi` | 爱奇艺 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\PPStream` | — | `IQIYIsetup.zip` |
| 39 | `mgtv` | 芒果TV | `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\MGTVPCC` | — | `mgtv_setup.zip` |
| 40 | `douyin` | 抖音 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\douyin` | — | `douyin-downloader.zip` |
| 41 | `vmlite` | VMware Workstation Pro / 精简注册版 | `Installer\UpgradeCodes\3F935F414A4C79542AD9C8D157A3CC39` | — | `VMware-Workstation-Lite.exe` |
| 42 | `vbox` | VirtualBox 虚拟机 | `Installer\UpgradeCodes\077DAB4C8EFBC2D45A299603827A12B5` | — | `VirtualBox-Win.zip` |
| 43 | `steam` | Steam 高质量游戏平台 | `HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Steam` | — | `steam.zip` |

说明：`torgit`、`golanguage`、`vmlite`、`vbox` 的检测根是 `HKCR\Installer\UpgradeCodes\...`，程序先取该键第一个值名再拼到 `HKLM\...\Installer\UserData\S-1-5-18\Products\<值名>\InstallProperties`。

## A.2 微软商店 / Appx 目录：61 项

状态检测：当前用户读 `HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData`，要求子键下 `Schemas` 的 `PackageFullName` 非空；系统预装读 `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Appx\AppxAllUserStore\Applications`，用下表包前缀匹配。

| # | LabelNum | 界面名称 | Store ID | Appx 包前缀 | 安装处理器 |
|---:|---:|---|---|---|---|
| 1 | 35 | 照片 | `9WZDNCRFJBH4` | `Microsoft.Windows.Photos_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 2 | 36 | 计算器 | `9WZDNCRFHVN5` | `Microsoft.WindowsCalculator_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 3 | 37 | 时钟 | `9WZDNCRFJ3PR` | `Microsoft.WindowsAlarms_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 4 | 42 | 录音机 | `9WZDNCRFHWKN` | `Microsoft.WindowsSoundRecorder_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 5 | 39 | 记事本 | `9MSMLRH6LZF3` | `Microsoft.WindowsNotepad_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 6 | 40 | 画图 | `9PCFS5B6T72H` | `Microsoft.Paint_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 7 | 47 | 天气 | `9WZDNCRFJ3Q2` | `Microsoft.BingWeather_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 8 | 41 | 截图工具 | `9MZ95KL8MR0L` | `Microsoft.ScreenSketch_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 9 | 52 | 相机 | `9WZDNCRFJBBG` | `Microsoft.WindowsCamera_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 10 | 51 | Cortana | `9NFFX4SZZ23L` | `Microsoft.549981C3F5F10_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 11 | 44 | 终端 | `9N0DX20HK701` | `Microsoft.WindowsTerminal_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 12 | 45 | 媒体播放器 | `9WZDNCRFJ3PT` | `Microsoft.ZuneMusic_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 13 | 46 | 电影和电视 | `9WZDNCRFJ3P2` | `Microsoft.ZuneVideo_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 14 | 48 | 资讯 | `9WZDNCRFHVFW` | `Microsoft.BingNews_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 15 | 38 | DV+HDR扩展 | `9PLTG1LWPHLF` | `DolbyLaboratories.DolbyVisionAccess_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 16 | 43 | AV1视频扩展 | `9MVZQVXJBQ9V` | `Microsoft.AV1VideoExtension_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 17 | 57 | VP9视频扩展 | `9N4D0MSMP0PT` | `Microsoft.VP9VideoExtensions_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 18 | 56 | Webp图像扩展 | `9PG2DK419DRG` | `Microsoft.WebpImageExtension_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 19 | 53 | HEIF图像扩展 | `9PMMSR1CGPWG` | `Microsoft.HEIFImageExtension_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 20 | 54 | 原始图像扩展 | `9NCTDW2W1BH8` | `Microsoft.RawImageExtension_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 21 | 55 | Web媒体扩展 | `9N5TDP8VCMHS` | `Microsoft.WebMediaExtensions_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 22 | 63 | 邮件和日历 | `9WZDNCRFHVQM` | `microsoft.windowscommunicationsapps_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 23 | 60 | Xbox | `9MV0B5HZVK9Z` | `Microsoft.GamingApp_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 24 | 67 | Xbox身份验证 | `9WZDNCRD1HKW` | `Microsoft.XboxIdentityProvider_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 25 | 66 | 游戏服务 | `9MWPM2CQNLHN` | `Microsoft.GamingServices_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 26 | 65 | Xbox主机小帮手 | `9WZDNCRFJBD8` | `Microsoft.XboxApp_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 27 | 61 | Xbox游戏工具栏 | `9NZKPSTSNW4P` | `Microsoft.XboxGamingOverlay_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 28 | 83 | Xbox工具栏插件 | `9NBLGGH537C2` | `Microsoft.XboxGameOverlay_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 29 | 50 | 小组件 | `9MSSGKG348SP` | `MicrosoftWindows.Client.WebExperience_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 30 | 77 | 地图 | `9WZDNCRDTBVB` | `Microsoft.WindowsMaps_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 31 | 62 | Clipchamp | `9P1J8S7CCWWT` | `Clipchamp.Clipchamp_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 32 | 59 | 使用技巧 | `9WZDNCRDTBJJ` | `Microsoft.Getstarted_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 33 | 68 | 便笺 | `9NBLGGH4QGHW` | `Microsoft.MicrosoftStickyNotes_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 34 | 84 | Xbox TCUI | `9NKNC0LD5NN6` | `Microsoft.Xbox.TCUI_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 35 | 85 | Xbox游戏语音窗口 | `（空）` | `Microsoft.XboxSpeechToTextOverlay_` | button99_Click: 直接下载 Xbox Speech ToText MSIX |
| 36 | 70 | 画图 3D | `9NBLGGH5FV99` | `Microsoft.MSPaint_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 37 | 71 | 待办ToDo | `9NBLGGH5R558` | `Microsoft.Todos_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 38 | 72 | 3D 查看器 | `9NBLGGH42THS` | `Microsoft.Microsoft3DViewer_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 39 | 73 | 反馈中心 | `9NBLGGH4R32N` | `Microsoft.WindowsFeedbackHub_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 40 | 74 | 获取帮助 | `9PKDZBMV1H3T` | `Microsoft.GetHelp_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 41 | 75 | 扫描 | `9WZDNCRFJ3PV` | `Microsoft.WindowsScan_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 42 | 76 | 快速助手 | `9P7BP5VNWKX5` | `MicrosoftCorporationII.QuickAssist_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 43 | 86 | 来自设备制造商的HEVC视频扩展 | `9N4WGH0Z6VHQ` | `Microsoft.HEVCVideoExtension_` | button101_Click: 直接下载设备制造商 HEVC AppxBundle；已安装态打开商店详情 |
| 44 | 78 | Power Automate | `9NFTCH6J7FHV` | `Microsoft.PowerAutomateDesktop_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 45 | 79 | Solitaire游戏合集 | `9WZDNCRFHWD2` | `Microsoft.MicrosoftSolitaireCollection_` | button91_Click: 仅商店详情安装 |
| 46 | 80 | 照片(旧版) | `9NV2L4XVMCXM` | `Microsoft.PhotosLegacy_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 47 | 64 | 手机连接 | `9NMPJ99VJBWV` | `Microsoft.YourPhone_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 48 | 69 | 微软365 | `9WZDNCRD29V9` | `Microsoft.MicrosoftOfficeHub_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 49 | 87 | 家庭安全 | `9PDJDJS743XF` | `MicrosoftCorporationII.MicrosoftFamily_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 50 | 92 | Microsoft 人脉 | `9NBLGGH10PG8` | `Microsoft.People_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 51 | 93 | Microsoft Teams | `XP8BT8DW290MPQ` | `MicrosoftTeams_` | button93_Click: 仅弹窗说明，不安装 |
| 52 | 94 | Skype | `9WZDNCRFJ364` | `Microsoft.SkypeApp_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 53 | 95 | Outlook | `9NRX63209R7B` | `Microsoft.OutlookForWindows_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 54 | 96 | Dev Home (开发人员主页) | `9N8MHTPHNGVV` | `Microsoft.Windows.DevHome_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 55 | 58 | Microsoft Store | `（空）` | `Microsoft.WindowsStore_` | button49_Click: Store 特殊安装分支；卸载 button50_Click |
| 56 | 82 | HEVC 视频扩展 | `9NMZLZ57R3T7` | `Microsoft.HEVCVideoExtensions_` | button109_Click: 直接下载 HEVCVideoExtensions.zip；已安装态调用 Store |
| 57 | 88 | PowerToys | `XP89DCGQ3K6VLD` | `Microsoft.PowerToys.ImageResizerContextMenu_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 58 | 90 | Bandizip MSE | `9P2W3W81SPPB` | `Bandisoft.com.15700C60EE320_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 59 | 89 | NanaZip预览版 | `9NZL0LRP1BNL` | `40174MouriNaruto.NanaZipPreview_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 60 | 49 | 测网速Speedtest | `9NBLGGH4Z1JC` | `Ookla.SpeedtestbyOokla_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |
| 61 | 91 | 任务栏透明 TranslucentTB | `9PF4KZ2VN4W9` | `28017CharlesMilette.TranslucentTB_` | IUButtonClick: InstallApp(Store/WinGet) / UninstallAppAsync |

说明：61 项全部收录，其中 55 项走通用 `IUButtonClick`；6 项 `AutoDeal=false` 有专用安装分支（上表已标出处理器）。通用卸载按钮中，只有 Microsoft Store（LabelNum 58）换绑 `button50_Click`，其余仍走 `IUButtonClick → UninstallAppAsync`。

## A.3 额外固定下载项

| 功能 | 文件 | URL |
|---|---|---|
| 安装系统必备软件 → Visual C++ 运行库 | `VisualCppRedist_AIO_x86_x64.exe` | `http://dl.oyk.pub/VisualCppRedist_AIO_x86_x64.exe` |
| WinGet 安装/修复 | `Microsoft.DesktopAppInstaller_8wekyb3d8bbwe.msixbundle` | `http://hk.oyk.pub:5244/d/aliyun/Microsoft.DesktopAppInstaller_8wekyb3d8bbwe.msixbundle` |
| aria2 下载器自举 | `aria2c.zip` | `http://hk.oyk.pub:5244/d/aliyun/aria2-1.36.0-win-64bit-build1.zip` |
| 旧版目录版本检查 | `win11easyconfig_software.xml` | `http://hk.oyk.pub:5244/d/aliyun/win11easyconfig_software.xml` |

## A.4 嵌入式工具提示文本（非功能逻辑）

`Win11EasyConfig.Form1.resources` 有 5 个自定义 ToolTip 条目；ILSpy 提取到：`checkBox2.ToolTip`（WinGet 安装模式说明）、Windows 11 的 `label35.ToolTip`（BBR2 与 Loopback Large MTU 兼容性）；Form4 的 `label2.ToolTip`（快速启动需休眠）、`label4.ToolTip`（SysMain）、`label8.ToolTip`（Operation Recorder/MaxOperationAPIFiles 范围 1–8192，默认512，双击复位）。这些文本已经体现在主报告对应功能说明中。
