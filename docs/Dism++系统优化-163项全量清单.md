# Dism++ 系统优化 · 163 项全量清单（逆向附录）

> 来源：`Dism++x64.exe` 10.1.1002.1 配套 `Config/Data.zip → Data.xml → SystemOptimization`（`Config/default.ui.zip → OptimizationView.xml` 为界面定义），SHA-256 `16bbdb339173d25b4332b377da96e80809aabfe6739cf35d5e70484f08cfdc42`。
> 本文由 `.work/re_dism/` 的解析脚本从样本数据自动生成；英文名为原版 `Config/Languages/en.zip` 的映射。`#` 前缀为原版语言标记，展示时去掉。
> 条件记号：`Reg(键\值 [类型] 比较 数据)`、`OS >= 10.0`、`SvcStart(Name==Type)`、`SvcExists(Name)`、`Exists(路径)`、`Arch=9`（x64）、`ImageFlags&位==位`。动作使用原版标签名。

## 处置类别

| 类别 | 含义 |
|---|---|
| REUSE | 与已实现的 `wa-feature-tweak`（44 项调优）同键值，复用现有实现，不重复开发 |
| AVOID | 与现有独立模块同质（M2 服务管理 / M2 上下文菜单 / Defender / M4 电源），交由现有模块 |
| OLD | 规则本身保留原样；按 2026 年 Win10/11 目标环境评估为过时/基本不适用，低优先或不移植 |
| NEW | 新候选（与现有功能不重叠，目标环境仍适用） |
| NEWH | 新候选但高风险（安全/更新/系统稳定性），必须独立风险门禁与二次确认 |

## 任务栏相关设置 / Taskbar settings（11 项）

### 001. 将任务栏中的Cortana调整为  /  Choose how the Cortana is shown on taskbar
- 所属分组：任务栏相关设置 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：Win10 有效，Win11 任务栏不再读取 SearchboxTaskbarMode（下拉 隐藏/仅图标/显示搜索框）
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - 选项「仅显示图标」 / Only show search icon：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - 选项「显示搜索框」 / Show search bar：判据 OR(NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode)), Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] == 2))
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] = 2 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] = 0
  - 选项「仅显示图标」 / Only show search icon：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] = 1
  - 选项「显示搜索框」 / Show search bar：判据 OR(NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode)), Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] == 2))
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Search\SearchboxTaskbarMode [REG_DWORD] = 2

### 002. 隐藏“任务视图”按钮  /  Hide "Task View" button
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**REUSE**（关联：ShowTaskViewButton）
- 避让/说明：同 HKCU\...\Advanced ShowTaskViewButton
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowTaskViewButton [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowTaskViewButton [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowTaskViewButton [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowTaskViewButton [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowTaskViewButton [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowTaskViewButton [REG_DWORD] = 1

### 003. 隐藏操作中心任务栏托盘（by Windows 10优化辅助工具）  /  Hide Action Center tray (by Windows 10 optimization aids)
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<10.0，Win10/11 不显示
- 项目适用条件：OS < 10.0 AND OS >= 6.1
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\HideSCAHealth [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\HideSCAHealth [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\HideSCAHealth
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\HideSCAHealth [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\HideSCAHealth [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\HideSCAHealth

### 004. 隐藏操作中心任务栏托盘（by 巧木）  /  Hide Action Center tray (by QiaoMu)
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：DisableNotificationCenter；平板手势会受影响（原数据有 Warning）
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Policies\Microsoft\Windows\Explorer\DisableNotificationCenter [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Policies\Microsoft\Windows\Explorer\DisableNotificationCenter [REG_DWORD] = 1
  - True 警告：开启此功能将导致平板模式下无法使用手势调出操作中心。
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Policies\Microsoft\Windows\Explorer\DisableNotificationCenter
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Policies\Microsoft\Windows\Explorer\DisableNotificationCenter [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Policies\Microsoft\Windows\Explorer\DisableNotificationCenter [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Policies\Microsoft\Windows\Explorer\DisableNotificationCenter

### 005. 始终在任务栏显示所有图标和通知  /  Always show all icons and notifications on the taskbar
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：EnableAutoTray=0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\EnableAutoTray [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\EnableAutoTray [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\EnableAutoTray [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\EnableAutoTray [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\EnableAutoTray [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\EnableAutoTray [REG_DWORD] = 1

### 006. 当任务栏被占满时  /  When the taskbar is filled
- 所属分组：任务栏相关设置 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：TaskbarGlomLevel 0/1/2；Win11 22H2+ 仅部分生效
- 项目适用条件：OS >= 6.1
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「始终合并」 / Always Merge：判据 OR(NOT(Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel)), Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] == 0))
    - 动作：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - 选项「被占满时合并」 / When the merger is filled：判据 Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - 选项「从不合并」 / Never merge：判据 Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] == 2)
    - 动作：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] = 2 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「始终合并」 / Always Merge：判据 OR(NOT(Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel)), Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] == 0))
    - 动作：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] = 0
  - 选项「被占满时合并」 / When the merger is filled：判据 Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] = 1
  - 选项「从不合并」 / Never merge：判据 Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] == 2)
    - 动作：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarGlomLevel [REG_DWORD] = 2

### 007. 锁定任务栏  /  Lock Taskbar
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：TaskbarSizeMove=0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSizeMove [REG_DWORD] == 1))
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSizeMove [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSizeMove [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSizeMove [REG_DWORD] == 1))
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSizeMove [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSizeMove [REG_DWORD] = 1

### 008. 任务栏使用小图标  /  Use small icons on the taskbar
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：TaskbarSmallIcons=1；Win11 忽略
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSmallIcons [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSmallIcons [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSmallIcons [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSmallIcons [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSmallIcons [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarSmallIcons [REG_DWORD] = 0

### 009. 隐藏任务栏上的人脉（by 、Cloud.）  /  Hide People on Task Bar (by 、Cloud)
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：People 任务栏人脉（Win10 1709–1809），Win10 1903+ 已移除
- 项目适用条件：OS >= 10.0.16199
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People\PeopleBand [REG_DWORD] == 0) AND Reg(HKEY_CURRENT_USER\Software\Policies\Microsoft\Windows\Explorer\HidePeopleBar [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People\PeopleBand [REG_DWORD] = 0 ; RegWrite HKEY_CURRENT_USER\Software\Policies\Microsoft\Windows\Explorer\HidePeopleBar [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People\PeopleBand ; RegDelete HKEY_CURRENT_USER\Software\Policies\Microsoft\Windows\Explorer\HidePeopleBar
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People\PeopleBand [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People\PeopleBand [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People\PeopleBand

### 010. *隐藏某些SATA硬盘任务栏图标（by 原罪）  /  *Hide taskbar icons of some SATA hard disks (by YZ)
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：仅 nvata 服务存在时（旧 NVIDIA IDE 驱动）
- 项目适用条件：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\nvata)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\nvata\DisableRemovable [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\nvata\DisableRemovable [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\nvata\DisableRemovable [REG_DWORD] = 0

### 011. 任务栏时钟精确到秒（by Luupw3d）  /  Taskbar clock did display seconds (by Luupw3d)
- 所属分组：任务栏相关设置 · 控件类型：CheckBox · 处置：**REUSE**（关联：SecondsInTrayClock）
- 避让/说明：同 HKCU\...\Advanced ShowSecondsInSystemClock
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSecondsInSystemClock [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSecondsInSystemClock [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSecondsInSystemClock
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSecondsInSystemClock [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSecondsInSystemClock [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSecondsInSystemClock

## Windows主题相关设置 / Windows theme settings（5 项）

### 012. 显示开始菜单、任务栏、操作中心和标题栏的颜色（by Rambin）  /  Show color on Start Menu, Taskbar, Action Center, and Title bar (by Rambin)
- 所属分组：Windows主题相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：ColorPrevalence 同时写 Themes\Personalize 与 DWM 两处 + 通知资源管理器
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\ColorPrevalence [REG_DWORD] == 1) AND Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\DWM\ColorPrevalence [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\ColorPrevalence [REG_DWORD] = 1 ; RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\DWM\ColorPrevalence [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\ColorPrevalence [REG_DWORD] = 0 ; RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\DWM\ColorPrevalence [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\ColorPrevalence [REG_DWORD] == 1) AND Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\DWM\ColorPrevalence [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\ColorPrevalence [REG_DWORD] = 1 ; RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\DWM\ColorPrevalence [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\ColorPrevalence [REG_DWORD] = 0 ; RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\DWM\ColorPrevalence [REG_DWORD] = 0

### 013. 使开始菜单、任务栏、操作中心透明  /  Make Start Menu, Taskbar, and Action Center transparent
- 所属分组：Windows主题相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：EnableTransparency
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency [REG_DWORD] = 0

### 014. 使任务栏更透明（by 518516.net）  /  Make taskbar more transparent (by 518516.net)
- 所属分组：Windows主题相关设置 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<10.0.17134，Win10 1803+ 不再生效
- 项目适用条件：OS >= 10.0 AND OS < 10.0.17134
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\UseOLEDTaskbarTransparency [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\UseOLEDTaskbarTransparency [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\UseOLEDTaskbarTransparency ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)

### 015. 优化非活动窗口标题栏颜色（by IT之家）  /  Optimize the color of the inactive window title bar (by IT Home)
- 所属分组：Windows主题相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：AccentColorInactive，Data 为动态 ?ColorDialog()，需颜色选择器
- 项目适用条件：OS == 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\DWM\AccentColorInactive)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\DWM\AccentColorInactive [REG_DWORD] = ?ColorDialog() (Fun=True) ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\DWM\AccentColorInactive ; ExplorerNotify(Type=Custom msg=1A lParam=TraySettings)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\DWM\AccentColorInactive)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\DWM\AccentColorInactive [REG_DWORD] = ?ColorDialog() (Fun=True)
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\DWM\AccentColorInactive

### 016. *桌面壁纸质量调整为（by IT之家）  /  *Change desktop wallpaper quality to (by ITHome)
- 所属分组：Windows主题相关设置 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：JPEGImportQuality 三选项 96/默认(删除)/256
- 项目适用条件：OS >= 6.0
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「低质量（更快）」 / Low (faster)：判据 Reg(HKEY_CURRENT_USER\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 96)
    - 动作：RegWrite HKEY_CURRENT_USER\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] = 96
    - 警告：将导致桌面壁纸质量降低，影响视觉效果。
  - 选项「默认（推荐）」 / Default：判据 NOT(OR(Reg(HKEY_CURRENT_USER\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 96), Reg(HKEY_CURRENT_USER\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 256)))
    - 动作：RegDelete HKEY_CURRENT_USER\Control Panel\Desktop\JPEGImportQuality
  - 选项「高质量（更清晰）」 / High (clearer)：判据 Reg(HKEY_CURRENT_USER\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 256)
    - 动作：RegWrite HKEY_CURRENT_USER\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] = 256
    - 警告：将增加系统资源消耗。
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「低质量（更快）」 / Low (faster)：判据 Reg(HKEY_USERS\DEFAULT\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 96)
    - 动作：RegWrite HKEY_USERS\DEFAULT\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] = 96
    - 警告：将导致桌面壁纸质量降低，影响视觉效果。
  - 选项「默认（推荐）」 / Default：判据 NOT(OR(Reg(HKEY_USERS\DEFAULT\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 96), Reg(HKEY_USERS\DEFAULT\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 256)))
    - 动作：RegDelete HKEY_USERS\DEFAULT\Control Panel\Desktop\JPEGImportQuality
  - 选项「高质量（更清晰）」 / High (clearer)：判据 Reg(HKEY_USERS\DEFAULT\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] == 256)
    - 动作：RegWrite HKEY_USERS\DEFAULT\Control Panel\Desktop\JPEGImportQuality [REG_DWORD] = 256
    - 警告：将增加系统资源消耗。

## 安全相关设置 / Security Settings（6 项）

### 017. 将用户账号控制程序（UAC）调整为  /  Change User Account Control (UAC) Behaviour
- 所属分组：安全相关设置 · 控件类型：Combo · 处置：**REUSE**（关联：UacProtection）
- 避让/说明：同 Policies\System 的 EnableLUA/PromptOnSecureDesktop/ConsentPromptBehaviorAdmin；Dism++ 选项含“从不通知（不推荐）”
- 项目适用条件：OS >= 6.0
- System（系统 HKLM）（下拉选项）：
  - 选项「从不通知（不推荐）」 / Never notify me (not recommended)：判据 OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableLUA [REG_DWORD] == 0), AND(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] == 0), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] == 0)))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] = 0 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] = 0 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableLUA [REG_DWORD] = 1
    - 警告：此选项将导致计算机面临安全风险！
  - 选项「提示我但不降低亮度」 / Notify me without diming the screen：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] == 0) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] == 5)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] = 0 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] = 5 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableLUA [REG_DWORD] = 1
  - 选项「提示我（推荐）」 / Notify me (recommended)：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] == 1) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] == 5)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] = 5 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableLUA [REG_DWORD] = 1
  - 选项「总是提示我」 / Always notify：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] == 1) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] == 2)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\PromptOnSecureDesktop [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\ConsentPromptBehaviorAdmin [REG_DWORD] = 2 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableLUA [REG_DWORD] = 1

### 018. 用于内置管理员帐户的管理员批准模式 (by 坏坏小生)  /  Administrator approval mode for built-in administrator account (by HuaiHuaiXiaoSheng)
- 所属分组：安全相关设置 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：FilterAdministratorToken=1（内置 Administrator 的 UAC 批准模式）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\FilterAdministratorToken [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\FilterAdministratorToken [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\FilterAdministratorToken

### 019. 关闭Smartscreen应用筛选器（by Windows 10优化辅助工具）  /  Disable Smartscreen Filters (by Windows 10 optimization aids)
- 所属分组：安全相关设置 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<=6.3（Win8.1 及以前）
- 项目适用条件：OS <= 6.3 AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SmartScreenEnabled)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SmartScreenEnabled [REG_SZ] == off)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SmartScreenEnabled [REG_SZ] = off
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SmartScreenEnabled [REG_SZ] = RequireAdmin

### 020. 关闭Smartscreen应用筛选器（by 、Cloud）  /  Disable Smartscreen Filters (by 、Cloud)
- 所属分组：安全相关设置 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：SmartScreen off + Edge PhishingFilter EnabledV9=0；降低安全防护
- 项目适用条件：OS >= 6.4
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SmartScreenEnabled [REG_SZ] == off) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\PhishingFilter\EnabledV9 [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SmartScreenEnabled [REG_SZ] = off ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\PhishingFilter\EnabledV9 [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SmartScreenEnabled [REG_SZ] = RequireAdmin ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\PhishingFilter\EnabledV9

### 021. 关闭打开程序的“安全警告”（by 莫失莫忘）  /  Disable safety warning when opening programs (by MoWangMoShi)
- 所属分组：安全相关设置 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：Policies\Associations ModRiskFileTypes 白名单；关闭“打开文件-安全警告”
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes [REG_SZ] = .bat;.exe;.reg;.vbs;.chm;.msi;.js;.cmd
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes [REG_SZ] = .bat;.exe;.reg;.vbs;.chm;.msi;.js;.cmd
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes [REG_SZ] = .bat;.exe;.reg;.vbs;.chm;.msi;.js;.cmd
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\Software\Microsoft\Windows\CurrentVersion\Policies\Associations\ModRiskFileTypes

### 022. 禁用Windows Defender（by Windows 10优化辅助工具）  /  Disable Windows Defender (by Windows 10 optimization aids)
- 所属分组：安全相关设置 · 控件类型：CheckBox · 处置：**AVOID**（关联：wa-feature-defender）
- 避让/说明：同质：Defender 由独立高风险模块处理（备份/预检/两阶段/还原）；不移植此策略开关
- System（系统 HKLM）：
  - State（勾选/开启 判据）：OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows Defender\DisableAntiSpyware [REG_DWORD] == 1), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection\DisableRealtimeMonitoring [REG_DWORD] == 1))
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows Defender\DisableAntiSpyware [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection\DisableRealtimeMonitoring [REG_DWORD] = 1
  - True 警告：关闭Windows Defender后可提高计算机响应速度，但是也将增加电脑被攻击的几率！
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows Defender\DisableAntiSpyware [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection\DisableRealtimeMonitoring [SkipError=2]

## 开始菜单以及Windows体验 / Start&Windows Experience（13 项）

### 023. 不允许在开始菜单显示建议  /  Disable suggestions in Start Menu
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<10.0.16299（旧 Win10）
- 项目适用条件：OS >= 10.0 AND OS < 10.0.16299
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SystemPaneSuggestionsEnabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SystemPaneSuggestionsEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SystemPaneSuggestionsEnabled [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SystemPaneSuggestionsEnabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SystemPaneSuggestionsEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SystemPaneSuggestionsEnabled [REG_DWORD] = 1

### 024. 不允许在开始菜单显示建议（by powerxing04）  /  Disable suggestions in Start Menu (by powerxing04)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：SubscribedContent-338388Enabled=0 + 338389Enabled=1；与 DisableSettingsSuggestions 相近但键不同
- 项目适用条件：OS >= 10.0.16299
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338388Enabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338388Enabled [REG_DWORD] = 0 ; RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338389Enabled [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338388Enabled ; RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338389Enabled [SkipError=2]
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338388Enabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338388Enabled [REG_DWORD] = 0 ; RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338389Enabled [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338388Enabled ; RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SubscribedContent-338389Enabled [SkipError=2]

### 025. 关闭在应用商店中查找关联应用（by Asoft）  /  Disable search for associated applications in Windows Store (by Asoft)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：NoUseStoreOpenWith=1
- 项目适用条件：OS >= 6.2
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Explorer\NoUseStoreOpenWith [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Explorer\NoUseStoreOpenWith [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Explorer\NoUseStoreOpenWith

### 026. 关闭商店应用推广（by 、Cloud.）  /  Disable ads from Windows Store (by 、Cloud.)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：PreInstalledAppsEnabled=0
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled)), Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled)), Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\PreInstalledAppsEnabled [REG_DWORD] = 1

### 027. 关闭锁屏时的Windows 聚焦推广（by 、Cloud.）  /  Disable Windows Focus on lock screen (by 、Cloud.)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：RotatingLockScreenEnable=0
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable)), Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable)), Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\RotatingLockScreenEnable [REG_DWORD] = 1

### 028. 关闭“使用Windows时获取技巧和建议”（by 、Cloud.）  /  Disable "Get suggestions when using Windows" (by 、Cloud.)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：SoftLandingEnabled=0
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SoftLandingEnabled)), Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SoftLandingEnabled [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SoftLandingEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SoftLandingEnabled [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SoftLandingEnabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SoftLandingEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SoftLandingEnabled [REG_DWORD] = 1

### 029. 关闭“突出显示新安装的程序”（by 溯汐潮）  /  Disable "Highlight newly installed programs" (by Hell Cabrite)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：Start_NotifyNewApps=0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Start_NotifyNewApps [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Start_NotifyNewApps [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Start_NotifyNewApps [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Start_NotifyNewApps [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Start_NotifyNewApps [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Start_NotifyNewApps [REG_DWORD] = 1

### 030. 禁止自动安装推荐的应用程序（by IT之家）  /  Disable automatic installation of recommended apps (by ITHome)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：SilentInstalledAppsEnabled=0
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled)), Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled)), Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager\SilentInstalledAppsEnabled [Type=REG_DWORD Data=1]

### 031. 关闭游戏录制工具（by 、Cloud.）  /  Disable game recorder (by 、Cloud.)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：AppCaptureEnabled=0 + GameDVR_Enabled=0
- 项目适用条件：OS >= 6.4
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled [REG_DWORD] == 0) AND Reg(HKEY_CURRENT_USER\System\GameConfigStore\GameDVR_Enabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled [REG_DWORD] = 0 ; RegWrite HKEY_CURRENT_USER\System\GameConfigStore\GameDVR_Enabled [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled ; RegDelete HKEY_CURRENT_USER\System\GameConfigStore\GameDVR_Enabled
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled [REG_DWORD] == 0) AND Reg(HKEY_USERS\DEFAULT\System\GameConfigStore\GameDVR_Enabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled [REG_DWORD] = 0 ; RegWrite HKEY_USERS\DEFAULT\System\GameConfigStore\GameDVR_Enabled [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR\AppCaptureEnabled ; RegDelete HKEY_USERS\DEFAULT\System\GameConfigStore\GameDVR_Enabled

### 032. 登录界面默认打开小键盘（by IT之家）  /  Enable keypad when login (by ITHome)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：InitialKeyboardIndicators=2（REG_SZ）/ 2147483648
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\.DEFAULT\Control Panel\Keyboard\InitialKeyboardIndicators [REG_SZ] == 2)
  - True（勾选时执行）：RegWrite HKEY_USERS\.DEFAULT\Control Panel\Keyboard\InitialKeyboardIndicators [REG_SZ] = 2
  - False（取消时执行）：RegWrite HKEY_USERS\.DEFAULT\Control Panel\Keyboard\InitialKeyboardIndicators [REG_SZ] = 2147483648

### 033. 关闭OneDrive（by Rambin）  /  Disable OneDrive (by Rambin)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**REUSE**（关联：DisableOneDriveSync）
- 避让/说明：同 Policies\Microsoft\Windows\OneDrive DisableFileSyncNGSC
- 项目适用条件：OS >= 6.2
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\OneDrive\DisableFileSyncNGSC [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\OneDrive\DisableFileSyncNGSC [REG_DWORD] = 1
  - True 警告：禁用OneDrive将导致某些Windows Store应用无法使用OneDrive存储。
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\OneDrive\DisableFileSyncNGSC [REG_DWORD] = 0

### 034. 关闭多嘴的小娜（by 朽木）  /  Disable Cortana (by XiuMu)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：AllowCortana=0；Win11 已无 Cortana，仅 Win10 有效
- 项目适用条件：OS >= 10.0
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Windows Search\AllowCortana [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Windows Search\AllowCortana [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Windows Search\AllowCortana

### 035. 显示首次登录动画（by intionwun & 组策略编辑器）  /  Show-Enable First Logon Animation (by intionwun & Group Policy Editor)
- 所属分组：开始菜单以及Windows体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：EnableFirstLogonAnimation 两处键
- 项目适用条件：OS >= 6.2
- System（系统 HKLM）：
  - State（勾选/开启 判据）：OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\EnableFirstLogonAnimation [REG_DWORD] == 1), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableFirstLogonAnimation [REG_DWORD] == 1))
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\EnableFirstLogonAnimation [REG_DWORD] = 1 ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableFirstLogonAnimation
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\EnableFirstLogonAnimation [REG_DWORD] = 0 ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System\EnableFirstLogonAnimation

## Explorer / Explorer（24 项）

### 036. 打开资源管理器时显示此电脑  /  Open File Explorer to This PC
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：LaunchThisPc）
- 避让/说明：同 LaunchTo（Dism++：1=此电脑，2=快速访问；tweak：1 / 删除）
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo) AND NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo [REG_DWORD] == 2))
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo [REG_DWORD] = 2
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo) AND NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo [REG_DWORD] == 2))
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo [REG_DWORD] = 2

### 037. 显示所有文件扩展名  /  Show extensions for all file types
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：ShowFileExtensions）
- 避让/说明：同 HideFileExt
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\HideFileExt [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\HideFileExt [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\HideFileExt [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\HideFileExt [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\HideFileExt [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\HideFileExt [REG_DWORD] = 1

### 038. 显示所有隐藏文件  /  Show all Hide files
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：ShowHiddenFiles + HideProtectedOsFiles）
- 避让/说明：Dism++ 一项同时写 Hidden 与 ShowSuperHidden；WinAtelier 拆成两个 tweak
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Hidden [REG_DWORD] == 1) AND Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSuperHidden [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Hidden [REG_DWORD] = 1 ; RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSuperHidden [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Hidden [REG_DWORD] = 2 ; RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSuperHidden [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Hidden [REG_DWORD] == 1) AND Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSuperHidden [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Hidden [REG_DWORD] = 1 ; RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSuperHidden [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\Hidden [REG_DWORD] = 2 ; RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\ShowSuperHidden [REG_DWORD] = 0

### 039. 隐藏快捷方式小箭头  /  Remove Arrows on Shortcut Icons
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：RemoveShortcutArrow）
- 避让/说明：同 Shell Icons\29
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\29)
  - True（勾选时执行）：FileCreateByZIP(Config\default.ui.zip/Data/Blank.ico -> %systemroot%\Blank.ico) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\29 [REG_EXPAND_SZ] = %systemroot%\Blank.ico
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\29

### 040. 隐藏可执行文件小盾牌  /  Hide UAC buckler
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：RemoveShieldOverlay）
- 避让/说明：同 Shell Icons\77
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\77)
  - True（勾选时执行）：FileCreateByZIP(Config\default.ui.zip/Data/Blank.ico -> %systemroot%\Blank.ico) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\77 [REG_EXPAND_SZ] = %systemroot%\Blank.ico ; ExplorerNotify(Type=AssocChanged)
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\77 ; ExplorerNotify(Type=AssocChanged)

### 041. 隐藏NTFS蓝色双箭头压缩标识（by IT之家）  /  Hide NTFS compression blue double arrow icon overlay (by IT Home)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：Shell Icons\179 + Blank.ico（与现有 RemoveShortcutArrow 同机制：写空图标覆写）
- 项目适用条件：OS >= 10.0
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\179)
  - True（勾选时执行）：FileCreateByZIP(Config\default.ui.zip/Data/Blank.ico -> %systemroot%\Blank.ico) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\179 [REG_EXPAND_SZ] = %systemroot%\Blank.ico
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons\179 ; ExplorerNotify(Type=AssocChanged) ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)

### 042. shift右击时显示在此处打开命令窗口（by sandtechnology）
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：cmd 的 HideBasedOnVelocityId ↔ ShowBasedOnVelocityId 改名（Shift 右键）
- 项目适用条件：OS >= 10.0.15063.0
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\Directory\Background\shell\cmd\ShowBasedOnVelocityId [REG_DWORD]), Reg(HKEY_CLASSES_ROOT\Directory\shell\cmd\ShowBasedOnVelocityId [REG_DWORD]))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Directory\shell\cmd\HideBasedOnVelocityId -> HKEY_CLASSES_ROOT\Directory\shell\cmd\ShowBasedOnVelocityId ; RegMove HKEY_CLASSES_ROOT\Directory\Background\shell\cmd\HideBasedOnVelocityId -> HKEY_CLASSES_ROOT\Directory\Background\shell\cmd\ShowBasedOnVelocityId
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Directory\shell\cmd\ShowBasedOnVelocityId -> HKEY_CLASSES_ROOT\Directory\shell\cmd\HideBasedOnVelocityId ; RegMove HKEY_CLASSES_ROOT\Directory\Background\shell\cmd\ShowBasedOnVelocityId -> HKEY_CLASSES_ROOT\Directory\Background\shell\cmd\HideBasedOnVelocityId

### 043. 创建快捷方式时不添"快捷方式"文字（by 518516.net）  /  Prevent adding the suffix "Shortcut" when you create a shortcut (by 518516.net)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：RemoveShortcutSuffix）
- 避让/说明：同 Explorer\Link REG_BINARY 00000000
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Link [REG_BINARY] == 00000000)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Link [REG_BINARY] = 00000000
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Link
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Link [REG_BINARY] == 00000000)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Link [REG_BINARY] = 00000000
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Explorer\Link

### 044. 隐藏此电脑中视频、图片、文档、下载、音乐、桌面六个文件夹  /  Hide Desktop, Documents, Downloads, Music, Pictures, Videos folders in This PC
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS==6.3（Win8.1 专用）
- 项目适用条件：OS == 6.3 AND Reg(HKEY_CLASSES_ROOT\CLSID\{1CF1260C-4DD0-4ebb-811F-33C572699FDE}) AND Reg(HKEY_CLASSES_ROOT\CLSID\{374DE290-123F-4565-9164-39C4925E467B}) AND Reg(HKEY_CLASSES_ROOT\CLSID\{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA}) AND Reg(HKEY_CLASSES_ROOT\CLSID\{A0953C92-50DC-43bf-BE83-3742FED03C9C}) AND Reg(HKEY_CLASSES_ROOT\CLSID\{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0}) AND Reg(HKEY_CLASSES_ROOT\CLSID\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641})
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{1CF1260C-4DD0-4ebb-811F-33C572699FDE}), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{374DE290-123F-4565-9164-39C4925E467B}), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA}), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A0953C92-50DC-43bf-BE83-3742FED03C9C}), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0}), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{1CF1260C-4DD0-4ebb-811F-33C572699FDE} wow64=True), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{374DE290-123F-4565-9164-39C4925E467B} wow64=True), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA} wow64=True), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A0953C92-50DC-43bf-BE83-3742FED03C9C} wow64=True), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0} wow64=True), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641} wow64=True)))
  - True（勾选时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{1CF1260C-4DD0-4ebb-811F-33C572699FDE} \(whole key) [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{374DE290-123F-4565-9164-39C4925E467B} \(whole key) [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA} \(whole key) [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A0953C92-50DC-43bf-BE83-3742FED03C9C} \(whole key) [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0} \(whole key) [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641} \(whole key) [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{1CF1260C-4DD0-4ebb-811F-33C572699FDE} \(whole key) [SkipError=2 wow64=True] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{374DE290-123F-4565-9164-39C4925E467B} \(whole key) [SkipError=2 wow64=True] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA} \(whole key) [SkipError=2 wow64=True] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A0953C92-50DC-43bf-BE83-3742FED03C9C} \(whole key) [SkipError=2 wow64=True] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0} \(whole key) [SkipError=2 wow64=True] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641} \(whole key) [SkipError=2 wow64=True] ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{1CF1260C-4DD0-4ebb-811F-33C572699FDE} \(default) [?] =  ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{374DE290-123F-4565-9164-39C4925E467B} \(default) [?] =  ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA} \(default) [?] =  ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A0953C92-50DC-43bf-BE83-3742FED03C9C} \(default) [?] =  ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0} \(default) [?] =  ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641} \(default) [?] =  ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{1CF1260C-4DD0-4ebb-811F-33C572699FDE} \(default) [?] =  (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{374DE290-123F-4565-9164-39C4925E467B} \(default) [?] =  (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{3ADD1653-EB32-4cb0-BBD7-DFA0ABB5ACCA} \(default) [?] =  (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A0953C92-50DC-43bf-BE83-3742FED03C9C} \(default) [?] =  (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{A8CDFF1C-4878-43be-B5FD-F8091C1C60D0} \(default) [?] =  (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641} \(default) [?] =  (wow64=True) ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)

### 045. 隐藏此电脑中视频、图片、文档、下载、音乐、桌面六个文件夹  /  Hide Desktop, Documents, Downloads, Music, Pictures, Videos folders in This PC
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：FolderDescriptions\*\PropertyBag ThisPCPolicy=Hide（Win10；含 Wow64 双写）
- 项目适用条件：OS == 10.0 AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}) AND NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)

### 046. 隐藏此电脑中视频、图片、文档、下载、音乐、桌面、3D对象七个文件夹（by 、Cloud.）  /  Hide 3D Objects, Desktop, Documents, Download, Music, Pictures, Videos in Computer (by 、Cloud)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：同上 + 3D Objects GUID（Win10）
- 项目适用条件：OS == 10.0 AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722})
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True) AND Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag\ThisPCPolicy [REG_SZ] == Hide wow64=True)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag\ThisPCPolicy [REG_SZ] = Hide (wow64=True) ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag\ThisPCPolicy [REG_SZ] = Show ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{7d83ee9b-2244-4e70-b1f5-5393042af1e4}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{f42ee2d3-909f-4907-8871-4c22fc0bf756}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{0ddd015d-b06c-45d5-8c4c-f59713854639}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{35286a68-3c57-41a1-bbb1-0eae73d76c95}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{a0c69a99-21c8-4671-8703-7934162fcf1d}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FolderDescriptions\{31C0DD25-9439-4F12-BF41-7FF4EDA38722}\PropertyBag\ThisPCPolicy [REG_SZ] = Show (wow64=True) ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)

### 047. *隐藏桌面右下角教育版水印  /  *Remove the watermark of Education Edition
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：PaintDesktopVersion=0；Applicable 仅 Education/EducationN
- 项目适用条件：OS == 10.0 AND OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\EditionID [REG_SZ] == EducationN), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\EditionID [REG_SZ] == Education))
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Control Panel\Desktop\PaintDesktopVersion [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Control Panel\Desktop\PaintDesktopVersion [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Control Panel\Desktop\PaintDesktopVersion [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Control Panel\Desktop\PaintDesktopVersion [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Control Panel\Desktop\PaintDesktopVersion [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Control Panel\Desktop\PaintDesktopVersion [REG_DWORD] = 1

### 048. 收起资源管理器功能区（by Rambin）  /  Minimize the Ribbon (by Rambin)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：Ribbon\MinimizedStateTabletModeOff=1
- 项目适用条件：OS >= 6.2
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff)), Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff [REG_DWORD] == 1))
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：OR(NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff)), Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff [REG_DWORD] == 1))
  - True（勾选时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Ribbon\MinimizedStateTabletModeOff [REG_DWORD] = 0

### 049. 禁止自动播放（by Rambin）  /  Disable AutoPlay (by Rambin)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：DisableAutoplay=1
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers\DisableAutoplay [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers\DisableAutoplay [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers\DisableAutoplay [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers\DisableAutoplay [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers\DisableAutoplay [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers\DisableAutoplay [REG_DWORD] = 0

### 050. 在单独的进程中打开文件夹窗口（by 一叶微风TM）  /  Launch folder windows in a separate process (by YiYieWeiFeng TM)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：SeparateProcess=1
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\SeparateProcess [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\SeparateProcess [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\SeparateProcess [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\SeparateProcess [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\SeparateProcess [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\SeparateProcess [REG_DWORD] = 0

### 051. 始终显示菜单栏（by 一叶微风TM）  /  Always show the menu bar (by YiYieWeiFeng TM)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<=6.1（Win7）
- 项目适用条件：OS <= 6.1
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\AlwaysShowMenus [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\AlwaysShowMenus [REG_DWORD] = 1 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\AlwaysShowMenus [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\AlwaysShowMenus [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\AlwaysShowMenus [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\AlwaysShowMenus [REG_DWORD] = 0

### 052. 资源管理器窗口最小化时显示完整路径（by 原罪）  /  Show the complete path if Windows Explorer is minimized (by YZ)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：ShowFullPathTitle）
- 避让/说明：同 CabinetState\FullPath
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState\FullPath [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState\FullPath [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState\FullPath [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\CabinetState\FullPath [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\CabinetState\FullPath [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\CabinetState\FullPath [REG_DWORD] = 0

### 053. 关闭视频文件预览，提高资源管理器响应速度（by ‍莫失莫忘）  /  Disable video file preview to improve the overall response time of Windows Explorer (by MoWangMoShi)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：12 种视频扩展的 .xxx\ShellEx 改名 -ShellEx（保留原键可逆）；影响预览/缩略图
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\.MP4\ShellEx), Reg(HKEY_CLASSES_ROOT\.3gp\ShellEx), Reg(HKEY_CLASSES_ROOT\.m4v\ShellEx), Reg(HKEY_CLASSES_ROOT\.mkv\ShellEx), Reg(HKEY_CLASSES_ROOT\.m4a\ShellEx), Reg(HKEY_CLASSES_ROOT\.mod\ShellEx), Reg(HKEY_CLASSES_ROOT\.avi\ShellEx), Reg(HKEY_CLASSES_ROOT\.wmv\ShellEx), Reg(HKEY_CLASSES_ROOT\.mpg\ShellEx), Reg(HKEY_CLASSES_ROOT\.mpeg\ShellEx), Reg(HKEY_CLASSES_ROOT\.rmvb\ShellEx), Reg(HKEY_CLASSES_ROOT\.mov\ShellEx), Reg(HKEY_CLASSES_ROOT\.MP4\-ShellEx), Reg(HKEY_CLASSES_ROOT\.3gp\-ShellEx), Reg(HKEY_CLASSES_ROOT\.m4v\-ShellEx), Reg(HKEY_CLASSES_ROOT\.mkv\-ShellEx), Reg(HKEY_CLASSES_ROOT\.m4a\-ShellEx), Reg(HKEY_CLASSES_ROOT\.mod\-ShellEx), Reg(HKEY_CLASSES_ROOT\.avi\-ShellEx), Reg(HKEY_CLASSES_ROOT\.wmv\-ShellEx), Reg(HKEY_CLASSES_ROOT\.mpg\-ShellEx), Reg(HKEY_CLASSES_ROOT\.mpeg\-ShellEx), Reg(HKEY_CLASSES_ROOT\.rmvb\-ShellEx), Reg(HKEY_CLASSES_ROOT\.mov\-ShellEx))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\.MP4\ShellEx), Reg(HKEY_CLASSES_ROOT\.3gp\ShellEx), Reg(HKEY_CLASSES_ROOT\.m4v\ShellEx), Reg(HKEY_CLASSES_ROOT\.mkv\ShellEx), Reg(HKEY_CLASSES_ROOT\.m4a\ShellEx), Reg(HKEY_CLASSES_ROOT\.mod\ShellEx), Reg(HKEY_CLASSES_ROOT\.avi\ShellEx), Reg(HKEY_CLASSES_ROOT\.wmv\ShellEx), Reg(HKEY_CLASSES_ROOT\.mpg\ShellEx), Reg(HKEY_CLASSES_ROOT\.mpeg\ShellEx), Reg(HKEY_CLASSES_ROOT\.rmvb\ShellEx), Reg(HKEY_CLASSES_ROOT\.mov\ShellEx)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\.mp4\ShellEx -> HKEY_CLASSES_ROOT\.mp4\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.3gp\ShellEx -> HKEY_CLASSES_ROOT\.3gp\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.m4v\ShellEx -> HKEY_CLASSES_ROOT\.m4v\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mkv\ShellEx -> HKEY_CLASSES_ROOT\.mkv\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.m4a\ShellEx -> HKEY_CLASSES_ROOT\.m4a\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mod\ShellEx -> HKEY_CLASSES_ROOT\.mod\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.avi\ShellEx -> HKEY_CLASSES_ROOT\.avi\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.wmv\ShellEx -> HKEY_CLASSES_ROOT\.wmv\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mpg\ShellEx -> HKEY_CLASSES_ROOT\.mpg\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mpeg\ShellEx -> HKEY_CLASSES_ROOT\.mpeg\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.rmvb\ShellEx -> HKEY_CLASSES_ROOT\.rmvb\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mov\ShellEx -> HKEY_CLASSES_ROOT\.mov\-ShellEx [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\.mp4\-ShellEx -> HKEY_CLASSES_ROOT\.mp4\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.3gp\-ShellEx -> HKEY_CLASSES_ROOT\.3gp\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.m4v\-ShellEx -> HKEY_CLASSES_ROOT\.m4v\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mkv\-ShellEx -> HKEY_CLASSES_ROOT\.mkv\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.m4a\-ShellEx -> HKEY_CLASSES_ROOT\.m4a\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mod\-ShellEx -> HKEY_CLASSES_ROOT\.mod\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.avi\-ShellEx -> HKEY_CLASSES_ROOT\.avi\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.wmv\-ShellEx -> HKEY_CLASSES_ROOT\.wmv\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mpg\-ShellEx -> HKEY_CLASSES_ROOT\.mpg\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mpeg\-ShellEx -> HKEY_CLASSES_ROOT\.mpeg\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.rmvb\-ShellEx -> HKEY_CLASSES_ROOT\.rmvb\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mov\-ShellEx -> HKEY_CLASSES_ROOT\.mov\ShellEx [SkipError=2]

### 054. 关闭音乐文件图片预览，提高资源管理器响应速度（by ‍莫失莫忘）  /  Disable audio file preview to improve the overall response time of Windows Explorer (by MoWangMoShi)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：.ape/.mp3/.flac 的 ShellEx 改名 -ShellEx
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\.ape\ShellEx), Reg(HKEY_CLASSES_ROOT\.mp3\ShellEx), Reg(HKEY_CLASSES_ROOT\.flac\ShellEx), Reg(HKEY_CLASSES_ROOT\.ape\-ShellEx), Reg(HKEY_CLASSES_ROOT\.mp3\-ShellEx), Reg(HKEY_CLASSES_ROOT\.flac\-ShellEx))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\.ape\ShellEx), Reg(HKEY_CLASSES_ROOT\.mp3\ShellEx), Reg(HKEY_CLASSES_ROOT\.flac\ShellEx)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\.ape\ShellEx -> HKEY_CLASSES_ROOT\.ape\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mp3\ShellEx -> HKEY_CLASSES_ROOT\.mp3\-ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.flac\ShellEx -> HKEY_CLASSES_ROOT\.flac\-ShellEx [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\.ape\-ShellEx -> HKEY_CLASSES_ROOT\.ape\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.mp3\-ShellEx -> HKEY_CLASSES_ROOT\.mp3\ShellEx [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.flac\-ShellEx -> HKEY_CLASSES_ROOT\.flac\ShellEx [SkipError=2]

### 055. 快速访问不显示常用文件夹（by 溯汐潮）  /  Do not display Frequently Used Folders in Quick Access (by Hell Cabrite)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：ShowFrequentFolders）
- 避让/说明：同 Explorer\ShowFrequent
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowFrequent [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowFrequent [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowFrequent ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowFrequent [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowFrequent [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowFrequent

### 056. 快速访问不显示最近使用的文件（by 溯汐潮）  /  Do not display Recently Used Files in Quick Access (by Hell Cabrite)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：ShowRecentFiles）
- 避让/说明：同 Explorer\ShowRecent
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowRecent [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowRecent [REG_DWORD] = 0 ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowRecent ; ExplorerNotify(Type=Custom msg=111 wParam=#A220 Explorer=True)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowRecent [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowRecent [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShowRecent

### 057. 将语言栏隐藏到任务栏（by 溯汐潮）  /  Hide Language Bar to taskbar (by Hell Cabrite)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：CTF\LangBar ShowStatus=4 + ExtraIconsOnMinimized=0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar\ShowStatus [REG_DWORD] == 4) AND Reg(HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar\ExtraIconsOnMinimized [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar\ShowStatus [REG_DWORD] = 4 ; RegWrite HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar\ExtraIconsOnMinimized [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar \(whole key)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar\ShowStatus [REG_DWORD] == 4) AND Reg(HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar\ExtraIconsOnMinimized [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar\ShowStatus [REG_DWORD] = 4 ; RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar\ExtraIconsOnMinimized [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar \(whole key)

### 058. 隐藏语言栏上的帮助按钮（by 溯汐潮）  /  Hide Help button on Language Bar (by Hell Cabrite)
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：CTF\LangBar\ItemState\{ED9D5450-...}\DemoteLevel=3
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}\DemoteLevel [REG_DWORD] == 3)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}\DemoteLevel [REG_DWORD] = 3
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}\DemoteLevel
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}\DemoteLevel [REG_DWORD] == 3)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}\DemoteLevel [REG_DWORD] = 3
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\CTF\LangBar\ItemState\{ED9D5450-EBE6-4255-8289-F8A31E687228}\DemoteLevel

### 059. 禁用Win11加入的新右键菜单，默认显示更多选项（by LittleCircleOO）
- 所属分组：Explorer · 控件类型：CheckBox · 处置：**REUSE**（关联：ClassicContextMenu）
- 避让/说明：同 HKCU\Software\Classes\CLSID\{86ca1aa0-...}\InprocServer32 空值；WinAtelier 另处理 51668040
- 项目适用条件：OS >= 10.0.22000
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32 \(default) [REG_SZ] = 
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2} \(whole key)
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32 \(default) [REG_SZ] = 
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2} \(whole key)

## Windows 7体验 / Windows 7 Experience（4 项）

**分组适用条件**：`OS >= 10.0`

### 060. 将桌面右键菜单“显示设置”调整为Windows 7模式（by 大胖子技术员）  /  Change "Display Settings" in desktop right click menu to Windows 7 mode (by dpzjsy)
- 所属分组：Windows 7体验 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<=10.0.10586（Win10 1507/1511）
- 分组适用条件：OS >= 10.0
- 项目适用条件：OS <= 10.0.10586 AND OR(Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\command\DelegateExecute [REG_SZ] == {06622D85-6856-4460-8DE1-A81921B41C4B}), Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\command\DelegateExecute [REG_SZ] == {556FF0D6-A1EE-49E5-9FA4-90AE116AD744}))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\command\DelegateExecute [REG_SZ] == {06622D85-6856-4460-8DE1-A81921B41C4B})
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\ControlPanelPage [REG_SZ] = Settings ; RegWrite HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\ControlPanelName [REG_SZ] = Microsoft.Display ; RegWrite HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\command\DelegateExecute [REG_SZ] = {06622D85-6856-4460-8DE1-A81921B41C4B}
  - False（取消时执行）：RegDelete HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\ControlPanelPage [SkipError=2] ; RegDelete HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\ControlPanelName [SkipError=2] ; RegWrite HKEY_CLASSES_ROOT\DesktopBackground\Shell\Display\command\DelegateExecute [REG_SZ] = {556FF0D6-A1EE-49E5-9FA4-90AE116AD744}

### 061. 将桌面右键菜单“个性化”调整为Windows 7模式（by 大胖子技术员）  /  Change "Personalize" in desktop right click menu to Windows 7 mode (by dpzjsy)
- 所属分组：Windows 7体验 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<=10.0.14393（Win10 1607 及以前）
- 分组适用条件：OS >= 10.0
- 项目适用条件：OS <= 10.0.14393 AND OR(Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Personalize\command\DelegateExecute [REG_SZ] == {06622D85-6856-4460-8DE1-A81921B41C4B}), Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Personalize\command\DelegateExecute [REG_SZ] == {556FF0D6-A1EE-49E5-9FA4-90AE116AD744}))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Personalize\command\DelegateExecute [REG_SZ] == {06622D85-6856-4460-8DE1-A81921B41C4B})
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\DesktopBackground\Shell\Personalize\ControlPanelName [REG_SZ] = Microsoft.Personalization ; RegWrite HKEY_CLASSES_ROOT\DesktopBackground\Shell\Personalize\command\DelegateExecute [REG_SZ] = {06622D85-6856-4460-8DE1-A81921B41C4B}
  - False（取消时执行）：RegDelete HKEY_CLASSES_ROOT\DesktopBackground\Shell\Personalize\ControlPanelName [SkipError=2] ; RegWrite HKEY_CLASSES_ROOT\DesktopBackground\Shell\Personalize\command\DelegateExecute [REG_SZ] = {556FF0D6-A1EE-49E5-9FA4-90AE116AD744}

### 062. 将“音量调节”调整为Windows 7模式（by 溯汐潮）  /  Change "Volume Adjustment" to Windows 7 mode (by Hell Cabrite)
- 所属分组：Windows 7体验 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：MTCUVC\EnableMtcUvc=0（旧式音量 OSD，Win10/11 可用）
- 分组适用条件：OS >= 10.0
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\MTCUVC\EnableMtcUvc [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\MTCUVC\EnableMtcUvc [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\MTCUVC \(whole key)

### 063. 将“右键菜单”调整为Windows 7模式（by Silence）  /  Change right click menu to Windows 7 mode (by Silence)
- 所属分组：Windows 7体验 · 控件类型：CheckBox · 处置：**AVOID**（关联：ClassicContextMenu（概念相关））
- 避让/说明：FlightedFeatures\ImmersiveContextMenu=0 与 ClassicContextMenu 同属“恢复经典右键菜单”，但键/机制不同；不新增重复入口
- 分组适用条件：OS >= 10.0
- 项目适用条件：OS >= 10.0.14393
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\FlightedFeatures\ImmersiveContextMenu [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\FlightedFeatures\ImmersiveContextMenu [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\FlightedFeatures\ImmersiveContextMenu

## 桌面图标管理 / Desktop icon management（6 项）

### 064. 在桌面显示我的电脑（by Rambin）  /  Display My Computer on the desktop (by Rambin)
- 所属分组：桌面图标管理 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：桌面图标（我的电脑）三选项：跟随系统/显示/隐藏；写 HideDesktopIcons\NewStartPanel
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D}))
    - 动作：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} ; ExplorerNotify(Type=AssocChanged)
  - 选项「显示」 / Show：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D}))
    - 动作：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D}
  - 选项「显示」 / Show：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] = 0
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] = 1
- System（系统 HKLM）（下拉选项）：
  - 选项「显示」 / Show：判据 NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] == 1))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{20D04FE0-3AEA-1069-A2D8-08002B30309D} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)

### 065. 在桌面显示回收站（by Rambin）  /  Display Recycle Bin on the desktop (by Rambin)
- 所属分组：桌面图标管理 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：桌面图标（回收站）
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E}))
    - 动作：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} ; ExplorerNotify(Type=AssocChanged)
  - 选项「显示」 / Show：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E}))
    - 动作：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E}
  - 选项「显示」 / Show：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] = 0
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] = 1
- System（系统 HKLM）（下拉选项）：
  - 选项「显示」 / Show：判据 NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] == 1))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{645FF040-5081-101B-9F08-00AA002F954E} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)

### 066. 在桌面显示控制面板（by Rambin）  /  Display Control Panel on the desktop (by Rambin)
- 所属分组：桌面图标管理 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：桌面图标（控制面板）
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}))
    - 动作：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} ; ExplorerNotify(Type=AssocChanged)
  - 选项「显示」 / Show：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}))
    - 动作：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}
  - 选项「显示」 / Show：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] = 0
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] = 1
- System（系统 HKLM）（下拉选项）：
  - 选项「显示」 / Show：判据 NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] == 1))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)

### 067. 在桌面显示用户文件夹（by Rambin）  /  Display User Folders on the desktop (by Rambin)
- 所属分组：桌面图标管理 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：桌面图标（用户文件夹）
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee}))
    - 动作：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} ; ExplorerNotify(Type=AssocChanged)
  - 选项「显示」 / Show：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee}))
    - 动作：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee}
  - 选项「显示」 / Show：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] = 0
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] = 1
- System（系统 HKLM）（下拉选项）：
  - 选项「显示」 / Show：判据 NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] == 1))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{59031a47-3f72-44a7-89c5-5595fe6b30ee} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)

### 068. 在桌面显示网络（by Rambin）  /  Display Network on the desktop (by Rambin)
- 所属分组：桌面图标管理 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：桌面图标（网络）
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}))
    - 动作：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} ; ExplorerNotify(Type=AssocChanged)
  - 选项「显示」 / Show：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}))
    - 动作：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}
  - 选项「显示」 / Show：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] = 0
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] = 1
- System（系统 HKLM）（下拉选项）：
  - 选项「显示」 / Show：判据 NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] == 1))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)

### 069. 在桌面显示库（by Rambin）  /  Display Library on the desktop (by Rambin)
- 所属分组：桌面图标管理 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：桌面图标（库）
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5}))
    - 动作：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} ; ExplorerNotify(Type=AssocChanged)
  - 选项「显示」 / Show：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)
- Default（新用户 HKEY_USERS\DEFAULT）（下拉选项）：
  - 选项「跟随系统」 / Follow System：判据 NOT(Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5}))
    - 动作：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5}
  - 选项「显示」 / Show：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] = 0
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] = 1
- System（系统 HKLM）（下拉选项）：
  - 选项「显示」 / Show：判据 NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] == 1))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] = 0 ; ExplorerNotify(Type=AssocChanged)
  - 选项「隐藏」 / Hidden：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel\{031E4825-7B94-4dc3-B131-E946B44C8DD5} [REG_DWORD] = 1 ; ExplorerNotify(Type=AssocChanged)

## 资源管理器导航窗口图标管理 / Icon management in navigation pane of Windows Explorer（7 项）

### 070. 隐藏资源管理器导航窗口中的库  /  Hide "Library" from Windows Explorer sidetab
- 所属分组：资源管理器导航窗口图标管理 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：导航窗格：库（ShellFolder Attributes |= 0x100000，两视图）
- 项目适用条件：Reg(HKEY_CLASSES_ROOT\CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder\Attributes [REG_DWORD])
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder\Attributes [REG_DWORD] & 100000), Reg(HKEY_CLASSES_ROOT\CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder\Attributes [REG_DWORD] & 100000 wow64=True))
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) (wow64=True)
  - False（取消时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{031E4825-7B94-4dc3-B131-E946B44C8DD5}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) (wow64=True)

### 071. 隐藏资源管理器导航窗口中的收藏夹  /  Hide "Quick Access" from Windows Explorer sidetab
- 所属分组：资源管理器导航窗口图标管理 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：导航窗格：收藏夹/Quick Access（Attributes |= 0x400000）
- 项目适用条件：Reg(HKEY_CLASSES_ROOT\CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder\Attributes [REG_DWORD])
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder\Attributes [REG_DWORD] & 400000), Reg(HKEY_CLASSES_ROOT\CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder\Attributes [REG_DWORD] & 400000 wow64=True))
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder\Attributes [REG_DWORD] = 400000 (op |) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder\Attributes [REG_DWORD] = 400000 (op |) (wow64=True)
  - False（取消时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder\Attributes [REG_DWORD] = FFBFFFFF (op &) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{323CA680-C24D-4099-B94D-446DD2D7249E}\ShellFolder\Attributes [REG_DWORD] = FFBFFFFF (op &) (wow64=True)

### 072. 隐藏资源管理器导航窗口中的家庭组  /  Hide "Family Group" from Windows Explorer sidetab
- 所属分组：资源管理器导航窗口图标管理 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：导航窗格：家庭组（要求 provsvc.dll）
- 项目适用条件：Exists(%SystemRoot%\System32\provsvc.dll) AND Reg(HKEY_CLASSES_ROOT\CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder\Attributes [REG_DWORD])
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder\Attributes [REG_DWORD] & 100000), Reg(HKEY_CLASSES_ROOT\CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder\Attributes [REG_DWORD] & 100000 wow64=True))
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) (wow64=True)
  - False（取消时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{B4FB3F98-C1EA-428d-A78A-D1F5659CBA93}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) (wow64=True)

### 073. 隐藏资源管理器导航窗口中的网络  /  Hide "Network" from Windows Explorer sidetab
- 所属分组：资源管理器导航窗口图标管理 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：导航窗格：网络
- 项目适用条件：Reg(HKEY_CLASSES_ROOT\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder\Attributes [REG_DWORD])
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder\Attributes [REG_DWORD] & 100000), Reg(HKEY_CLASSES_ROOT\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder\Attributes [REG_DWORD] & 100000 wow64=True))
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) (wow64=True)
  - False（取消时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) (wow64=True)

### 074. 隐藏资源管理器导航窗口中的可移动设备（by 莫失莫忘）  /  Hide removable devices in navigation pane of Windows Explorer (by MoWangMoShi)
- 所属分组：资源管理器导航窗口图标管理 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：导航窗格：可移动设备
- 项目适用条件：Reg(HKEY_CLASSES_ROOT\CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder\Attributes [REG_DWORD])
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder\Attributes [REG_DWORD] & 100000), Reg(HKEY_CLASSES_ROOT\CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder\Attributes [REG_DWORD] & 100000 wow64=True))
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) (wow64=True)
  - False（取消时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{F5FB2C77-0E2F-4A16-A381-3E560C68BC83}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) (wow64=True)

### 075. 隐藏资源管理器导航窗口中的OneDrive（by 莫失莫忘）  /  Hide OneDrive in navigation pane of Windows Explorer (by MoWangMoShi)
- 所属分组：资源管理器导航窗口图标管理 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：导航窗格：OneDrive
- 项目适用条件：Reg(HKEY_CLASSES_ROOT\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder\Attributes [REG_DWORD])
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder\Attributes [REG_DWORD] & 100000), Reg(HKEY_CLASSES_ROOT\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder\Attributes [REG_DWORD] & 100000 wow64=True))
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder\Attributes [REG_DWORD] = 100000 (op |) (wow64=True)
  - False（取消时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{018D5C66-4533-4307-9B53-224DE2ED1FE6}\ShellFolder\Attributes [REG_DWORD] = FFEFFFFF (op &) (wow64=True)

### 076. 隐藏资源管理器导航窗口中的快速访问（by starP）  /  Hide Quick Access in navigation pane of Windows Explorer (by starP)
- 所属分组：资源管理器导航窗口图标管理 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：导航窗格：快速访问（另写 HKCU LaunchTo=1，会与 LaunchThisPc 的状态/操作交叉，需联动）
- 项目适用条件：Reg(HKEY_CLASSES_ROOT\CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder\Attributes [REG_DWORD])
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_CLASSES_ROOT\CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder\Attributes [REG_DWORD] & 400000), Reg(HKEY_CLASSES_ROOT\CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder\Attributes [REG_DWORD] & 400000 wow64=True))
  - True（勾选时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder\Attributes [REG_DWORD] = 400000 (op |) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder\Attributes [REG_DWORD] = 400000 (op |) (wow64=True) ; RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced\LaunchTo [REG_DWORD] = 1
  - True 警告：启用此选项将导致导航窗口拖拽功能无法使用。
  - False（取消时执行）：RegWrite HKEY_CLASSES_ROOT\CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder\Attributes [REG_DWORD] = FFBFFFFF (op &) ; RegWrite HKEY_CLASSES_ROOT\CLSID\{679f85cb-0220-4080-b29b-5540cc05aab6}\ShellFolder\Attributes [REG_DWORD] = FFBFFFFF (op &) (wow64=True)

## 右键菜单管理 - 禁用不需要的菜单提高响应速度 / Context menu management: Disable un-necessary menu items to improve Widnows Explorer response（24 项）

### 077. 禁用桌面的英特尔集显右键菜单（by 莫失莫忘）  /  Disable Intel integrated graphics context menu (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：右键菜单管理 24 项（#77–#100）与 M2 上下文菜单管理器同质；Dism++ 用 -ShellEx/-ContextMenuHandlers/-shell 改名（可逆），M2 目前是整键删除；建议升级 M2 能力而非新建第二套
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxDTCM), Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxOSP), Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxcui), Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxDTCM), Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxOSP), Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxcui))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxDTCM), Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxOSP), Reg(HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxcui)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxDTCM -> HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxDTCM [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxOSP -> HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxOSP [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxcui -> HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxcui [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxDTCM -> HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxDTCM [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxOSP -> HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxOSP [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\ShellEx\-ContextMenuHandlers\igfxcui -> HKEY_CLASSES_ROOT\Directory\Background\ShellEx\ContextMenuHandlers\igfxcui [SkipError=2]

### 078. 禁用可执行文件的“兼容性疑难解答”右键菜单（by 莫失莫忘）  /  Disable "Compatibility troubleshooting" context menu on execuables (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\exefile\shellex\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\Msi.Package\ShellEx\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\lnkfile\shellex\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\batfile\ShellEx\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\cmdfile\ShellEx\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\exefile\shellex\-ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\Msi.Package\ShellEx\-ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\lnkfile\shellex\-ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\batfile\ShellEx\-ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\cmdfile\ShellEx\-ContextMenuHandlers\Compatibility))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\exefile\shellex\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\Msi.Package\ShellEx\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\lnkfile\shellex\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\batfile\ShellEx\ContextMenuHandlers\Compatibility), Reg(HKEY_CLASSES_ROOT\cmdfile\ShellEx\ContextMenuHandlers\Compatibility)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\exefile\shellex\ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\exefile\shellex\-ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Msi.Package\ShellEx\ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\Msi.Package\ShellEx\-ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\lnkfile\shellex\ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\lnkfile\shellex\-ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\batfile\ShellEx\ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\batfile\ShellEx\-ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\cmdfile\ShellEx\ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\cmdfile\ShellEx\-ContextMenuHandlers\Compatibility [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\exefile\shellex\-ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\exefile\shellex\ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Msi.Package\ShellEx\-ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\Msi.Package\ShellEx\ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\lnkfile\shellex\-ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\lnkfile\shellex\ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\batfile\ShellEx\-ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\batfile\ShellEx\ContextMenuHandlers\Compatibility [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\cmdfile\ShellEx\-ContextMenuHandlers\Compatibility -> HKEY_CLASSES_ROOT\cmdfile\ShellEx\ContextMenuHandlers\Compatibility [SkipError=2]

### 079. 禁用文件、文件夹以及磁盘的“使用Windows Defender扫描”右键菜单（by 莫失莫忘）  /  Disable "Scan by Windows Defender" context menu on files, folders and disks (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Drive\ShellEx\ContextMenuHandlers\EPP), Reg(HKEY_CLASSES_ROOT\Directory\ShellEx\ContextMenuHandlers\EPP), Reg(HKEY_CLASSES_ROOT\*\ShellEx\ContextMenuHandlers\EPP), Reg(HKEY_CLASSES_ROOT\Drive\ShellEx\-ContextMenuHandlers\EPP), Reg(HKEY_CLASSES_ROOT\Directory\ShellEx\-ContextMenuHandlers\EPP), Reg(HKEY_CLASSES_ROOT\*\ShellEx\-ContextMenuHandlers\EPP))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\Drive\ShellEx\ContextMenuHandlers\EPP), Reg(HKEY_CLASSES_ROOT\Directory\ShellEx\ContextMenuHandlers\EPP), Reg(HKEY_CLASSES_ROOT\*\ShellEx\ContextMenuHandlers\EPP)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Drive\ShellEx\ContextMenuHandlers\EPP -> HKEY_CLASSES_ROOT\Drive\ShellEx\-ContextMenuHandlers\EPP [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\ShellEx\ContextMenuHandlers\EPP -> HKEY_CLASSES_ROOT\Directory\ShellEx\-ContextMenuHandlers\EPP [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\*\ShellEx\ContextMenuHandlers\EPP -> HKEY_CLASSES_ROOT\*\ShellEx\-ContextMenuHandlers\EPP [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Drive\ShellEx\-ContextMenuHandlers\EPP -> HKEY_CLASSES_ROOT\Drive\ShellEx\ContextMenuHandlers\EPP [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\ShellEx\-ContextMenuHandlers\EPP -> HKEY_CLASSES_ROOT\Directory\ShellEx\ContextMenuHandlers\EPP [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\*\ShellEx\-ContextMenuHandlers\EPP -> HKEY_CLASSES_ROOT\*\ShellEx\ContextMenuHandlers\EPP [SkipError=2]

### 080. 禁用磁盘的“启用Bitlocker”右键菜单（by 莫失莫忘）  /  Disable the "Enable Bitlocker" context menu on disks (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde), Reg(HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde-elev), Reg(HKEY_CLASSES_ROOT\Drive\-shell\encrypt-bde), Reg(HKEY_CLASSES_ROOT\Drive\-shell\encrypt-bde-elev))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde), Reg(HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde-elev)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde -> HKEY_CLASSES_ROOT\Drive\-shell\encrypt-bde [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde-elev -> HKEY_CLASSES_ROOT\Drive\-shell\encrypt-bde-elev [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Drive\-shell\encrypt-bde -> HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\-shell\encrypt-bde-elev -> HKEY_CLASSES_ROOT\Drive\shell\encrypt-bde-elev [SkipError=2]

### 081. 禁用磁盘的“以便携式方式打开”右键菜单（by 莫失莫忘）  /  Disable the "Open as portable device" context menu on disks (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{D6791A63-E7E2-4fee-BF52-5DED8E86E9B8}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{D6791A63-E7E2-4fee-BF52-5DED8E86E9B8}))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{D6791A63-E7E2-4fee-BF52-5DED8E86E9B8}))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{D6791A63-E7E2-4fee-BF52-5DED8E86E9B8} -> HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{D6791A63-E7E2-4fee-BF52-5DED8E86E9B8}
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{D6791A63-E7E2-4fee-BF52-5DED8E86E9B8} -> HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{D6791A63-E7E2-4fee-BF52-5DED8E86E9B8}

### 082. 禁用磁盘的“复制磁盘”右键菜单  /  Disable the "Disk Copy" context menu on disks
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{59099400-57FF-11CE-BD94-0020AF85B590}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{59099400-57FF-11CE-BD94-0020AF85B590}))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{59099400-57FF-11CE-BD94-0020AF85B590}))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{59099400-57FF-11CE-BD94-0020AF85B590} -> HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{59099400-57FF-11CE-BD94-0020AF85B590}
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{59099400-57FF-11CE-BD94-0020AF85B590} -> HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{59099400-57FF-11CE-BD94-0020AF85B590}

### 083. 禁用新建的“联系人”右键菜单（by 莫失莫忘）  /  Disable "New contact" context menu (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\.contact\ShellNew), Reg(HKEY_CLASSES_ROOT\.contact\-ShellNew))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\.contact\ShellNew))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\.contact\ShellNew -> HKEY_CLASSES_ROOT\.contact\-ShellNew
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\.contact\-ShellNew -> HKEY_CLASSES_ROOT\.contact\ShellNew

### 084. 禁用新建、文件以及文件夹的“公文包”右键菜单  /  Disable "Briefcase" context menu on new, files and folders
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Briefcase\ShellNew), Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\BriefcaseMenu), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\BriefcaseMenu), Reg(HKEY_CLASSES_ROOT\Briefcase\-ShellNew), Reg(HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\BriefcaseMenu), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\BriefcaseMenu))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\Briefcase\ShellNew), Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\BriefcaseMenu), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\BriefcaseMenu)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Briefcase\ShellNew -> HKEY_CLASSES_ROOT\Briefcase\-ShellNew [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\BriefcaseMenu -> HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\BriefcaseMenu [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\BriefcaseMenu -> HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\BriefcaseMenu [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Briefcase\-ShellNew -> HKEY_CLASSES_ROOT\Briefcase\ShellNew [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\BriefcaseMenu -> HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\BriefcaseMenu [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\BriefcaseMenu -> HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\BriefcaseMenu [SkipError=2]

### 085. 禁用新建“ZIP/RAR文件”右键菜单（by 莫失莫忘）  /  Disable "New ZIP/RAR file" context menu (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\.rar\ShellNew), Reg(HKEY_CLASSES_ROOT\.zip\ShellNew), Reg(HKEY_CLASSES_ROOT\.rar\-ShellNew), Reg(HKEY_CLASSES_ROOT\.zip\-ShellNew))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\.rar\ShellNew), Reg(HKEY_CLASSES_ROOT\.zip\ShellNew)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\.rar\ShellNew -> HKEY_CLASSES_ROOT\.rar\-ShellNew [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.zip\ShellNew -> HKEY_CLASSES_ROOT\.zip\-ShellNew [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\.rar\-ShellNew -> HKEY_CLASSES_ROOT\.rar\ShellNew [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\.zip\-ShellNew -> HKEY_CLASSES_ROOT\.zip\ShellNew [SkipError=2]

### 086. 禁用文件、磁盘以及属性的“还原以前版本”右键菜单（by 莫失莫忘）  /  Disable "Revert to previous version" context menu on files, disks and properties (by MoWangMoShi)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Directory\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} wow64=True), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} wow64=True), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Directory\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} wow64=True), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} wow64=True))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Directory\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153}), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} wow64=True), Reg(HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} wow64=True)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Directory\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Drive\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2 wow64=True] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2 wow64=True]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Directory\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\Drive\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\ContextMenuHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2 wow64=True] ; RegMove HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\-PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} -> HKEY_CLASSES_ROOT\CLSID\{450D8FBA-AD25-11D0-98A8-0800361B1103}\shellex\PropertySheetHandlers\{596AB062-B4D2-4215-9F74-E9109B0A8153} [SkipError=2 wow64=True]

### 087. 禁用桌面的“小工具”右键菜单  /  Disable "Widget" context menu
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Gadgets), Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Gadgets), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Gadgets), Reg(HKEY_CLASSES_ROOT\DesktopBackground\-Shell\Gadgets))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Gadgets) AND Reg(HKEY_CLASSES_ROOT\DesktopBackground\Shell\Gadgets))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Gadgets -> HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Gadgets [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DesktopBackground\Shell\Gadgets -> HKEY_CLASSES_ROOT\DesktopBackground\-Shell\Gadgets [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Gadgets -> HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Gadgets [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DesktopBackground\-Shell\Gadgets -> HKEY_CLASSES_ROOT\DesktopBackground\Shell\Gadgets [SkipError=2]

### 088. 禁用文件、文件夹、桌面以及所有对象的“共享文件夹同步”右键菜单  /  Disable "Sync Shared Folders" context menu on files, folders, desktop and all objects
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\XXX Groove GFS Context Menu Handler XXX [SkipError=2]

### 089. 禁用磁盘的“刻录到光盘”右键菜单  /  Disable the "Burn to CD" context menu on disks
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{fbeb8a05-beee-4442-804e-409d6c4515e9}), Reg(HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{fbeb8a05-beee-4442-804e-409d6c4515e9}))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{fbeb8a05-beee-4442-804e-409d6c4515e9}))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{fbeb8a05-beee-4442-804e-409d6c4515e9} -> HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{fbeb8a05-beee-4442-804e-409d6c4515e9}
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\{fbeb8a05-beee-4442-804e-409d6c4515e9} -> HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\{fbeb8a05-beee-4442-804e-409d6c4515e9}

### 090. 禁用所有对象的“共享”右键菜单  /  Disable the "Share" context menu on all objects
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ModernSharing), Reg(HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\ModernSharing))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ModernSharing))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ModernSharing -> HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\ModernSharing
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\ModernSharing -> HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ModernSharing

### 091. 禁用文件、目录、桌面、磁盘以及库的“共享”右键菜单  /  Disable "Share" context menu on files, folders, desktop, disks and libraries
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：NOT(Reg(HKEY_CLASSES_ROOT\CLSID\{e2bf9676-5f8f-435c-97eb-11607a5bedf7})) AND OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\-ContextMenuHandlers\Sharing))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\-ContextMenuHandlers\Sharing [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing [SkipError=2]

### 092. 禁用文件、目录、桌面、磁盘以及库的“授予访问权限”右键菜单  /  Disable "Grant Access" context menu on files, folders, desktop, disks and libraries
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：Reg(HKEY_CLASSES_ROOT\CLSID\{e2bf9676-5f8f-435c-97eb-11607a5bedf7}) AND OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\-ContextMenuHandlers\Sharing))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing), Reg(HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\-ContextMenuHandlers\Sharing [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Drive\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\Drive\shellex\ContextMenuHandlers\Sharing [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\-ContextMenuHandlers\Sharing -> HKEY_CLASSES_ROOT\LibraryFolder\background\shellex\ContextMenuHandlers\Sharing [SkipError=2]

### 093. 禁用目录、文件夹、所有对象、的“始终脱机可用”右键菜单  /  Disable the "Enable off-line use" context menu on folders and all objects
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Offline Files), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\Offline Files), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{474C98EE-CF3D-41f5-80E3-4AAB0AB04301}), Reg(HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Offline Files), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\Offline Files), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\{474C98EE-CF3D-41f5-80E3-4AAB0AB04301}))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Offline Files), Reg(HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\Offline Files), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{474C98EE-CF3D-41f5-80E3-4AAB0AB04301})))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Offline Files -> HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Offline Files [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\Offline Files -> HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\Offline Files [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{474C98EE-CF3D-41f5-80E3-4AAB0AB04301} -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\{474C98EE-CF3D-41f5-80E3-4AAB0AB04301} [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Directory\shellex\-ContextMenuHandlers\Offline Files -> HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\Offline Files [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Folder\ShellEx\-ContextMenuHandlers\Offline Files -> HKEY_CLASSES_ROOT\Folder\ShellEx\ContextMenuHandlers\Offline Files [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\-ContextMenuHandlers\{474C98EE-CF3D-41f5-80E3-4AAB0AB04301} -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shellex\ContextMenuHandlers\{474C98EE-CF3D-41f5-80E3-4AAB0AB04301} [SkipError=2]

### 094. 禁用文件夹的“固定到快速访问”右键菜单  /  Disable "Pin To Quick Access" context menu on directory
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Folder\shell\pintohome), Reg(HKEY_CLASSES_ROOT\Folder\-shell\pintohome))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\Folder\shell\pintohome))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Folder\shell\pintohome -> HKEY_CLASSES_ROOT\Folder\-shell\pintohome
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Folder\-shell\pintohome -> HKEY_CLASSES_ROOT\Folder\shell\pintohome

### 095. 禁用文件的“OneDrive文件同步”右键菜单  /  Disable "OneDrive File Syncing" context menu on file
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ FileSyncEx), Reg(HKEY_CLASSES_ROOT\*\-shellex\ContextMenuHandlers\ FileSyncEx))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ FileSyncEx))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ FileSyncEx -> HKEY_CLASSES_ROOT\*\-shellex\ContextMenuHandlers\ FileSyncEx
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\*\-shellex\ContextMenuHandlers\ FileSyncEx -> HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\ FileSyncEx

### 096. 禁用文件、目录、桌面、所有对象的“工作文件夹”右键菜单  /  Disable "Working folder" context menu on file, directory, desktop, all objects 
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\Directory\background\shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shell\LaunchWorkfoldersControl), Reg(HKEY_CLASSES_ROOT\*\-shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\Directory\-shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\Directory\background\-shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\-shell\LaunchWorkfoldersControl))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\Directory\background\shellex\ContextMenuHandlers\WorkFolders), Reg(HKEY_CLASSES_ROOT\AllFilesystemObjects\shell\LaunchWorkfoldersControl)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\WorkFolders -> HKEY_CLASSES_ROOT\*\-shellex\ContextMenuHandlers\WorkFolders [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\WorkFolders -> HKEY_CLASSES_ROOT\Directory\-shellex\ContextMenuHandlers\WorkFolders [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\background\shellex\ContextMenuHandlers\WorkFolders -> HKEY_CLASSES_ROOT\Directory\background\-shellex\ContextMenuHandlers\WorkFolders [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\shell\LaunchWorkfoldersControl -> HKEY_CLASSES_ROOT\AllFilesystemObjects\-shell\LaunchWorkfoldersControl [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\*\-shellex\ContextMenuHandlers\WorkFolders -> HKEY_CLASSES_ROOT\*\shellex\ContextMenuHandlers\WorkFolders [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\-shellex\ContextMenuHandlers\WorkFolders -> HKEY_CLASSES_ROOT\Directory\shellex\ContextMenuHandlers\WorkFolders [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\Directory\background\-shellex\ContextMenuHandlers\WorkFolders -> HKEY_CLASSES_ROOT\Directory\background\shellex\ContextMenuHandlers\WorkFolders [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\AllFilesystemObjects\-shell\LaunchWorkfoldersControl -> HKEY_CLASSES_ROOT\AllFilesystemObjects\shell\LaunchWorkfoldersControl [SkipError=2]

### 097. 禁用文件的“View 3D”右键菜单（by Cloud）  /  Disable file context menu item "View 3D" (by Cloud)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\T3D Print), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\T3D Print), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\T3D Print), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.bmp\Shell\T3D Print), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpg\Shell\T3D Print), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.png\Shell\T3D Print))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\T3D Print), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\T3D Print), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\T3D Print)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\T3D Print -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.bmp\Shell\T3D Print [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\T3D Print -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpg\Shell\T3D Print [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\T3D Print -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.png\Shell\T3D Print [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.bmp\Shell\T3D Print -> HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\T3D Print [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpg\Shell\T3D Print -> HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\T3D Print [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.png\Shell\T3D Print -> HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\T3D Print [SkipError=2]

### 098. 禁用文件的“画图 3D”右键菜单（by Cloud）  /  Disable file context menu item "Paint 3D" (by Cloud)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.tiff\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.tif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpeg\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpe\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jfif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.gif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.fbx\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.3mf\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.tiff\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.tif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.png\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpg\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpeg\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpe\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jfif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.gif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.fbx\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.bmp\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.3mf\Shell\3D Edit))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(OR(Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.tiff\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.tif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpeg\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jpe\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.jfif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.gif\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.fbx\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\3D Edit), Reg(HKEY_CLASSES_ROOT\SystemFileAssociations\.3mf\Shell\3D Edit)))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.tiff\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.tiff\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.tif\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.tif\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.png\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpg\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.jpeg\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpeg\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.jpe\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpe\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.jfif\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jfif\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.gif\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.gif\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.fbx\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.fbx\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.bmp\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\SystemFileAssociations\.3mf\Shell\3D Edit -> HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.3mf\Shell\3D Edit [SkipError=2]
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.tiff\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.tiff\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.tif\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.tif\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.png\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.png\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpg\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.jpg\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpeg\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.jpeg\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jpe\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.jpe\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.jfif\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.jfif\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.gif\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.gif\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.fbx\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.fbx\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.bmp\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.bmp\Shell\3D Edit [SkipError=2] ; RegMove HKEY_CLASSES_ROOT\DismRegBackup\SystemFileAssociations\.3mf\Shell\3D Edit -> HKEY_CLASSES_ROOT\SystemFileAssociations\.3mf\Shell\3D Edit [SkipError=2]

### 099. 禁用文件夹的“包含到库中”右键菜单（by choyri）  /  Disable "Included in the library" context menu on directory (by choyri)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Folder\shellex\ContextMenuHandlers\Library Location), Reg(HKEY_CLASSES_ROOT\Folder\shellex\-ContextMenuHandlers\Library Location))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\Folder\shellex\ContextMenuHandlers\Library Location))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Folder\shellex\ContextMenuHandlers\Library Location -> HKEY_CLASSES_ROOT\Folder\shellex\-ContextMenuHandlers\Library Location
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Folder\shellex\-ContextMenuHandlers\Library Location -> HKEY_CLASSES_ROOT\Folder\shellex\ContextMenuHandlers\Library Location

### 100. 禁用桌面的“NVIDIA 控制面板”右键菜单（by choyri）  /  Disable "NVIDIA Control Panel" context menu on desktop (by choyri)
- 所属分组：右键菜单管理 - 禁用不需要的菜单提高响应速度 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 上下文菜单管理器）
- 避让/说明：同上
- 项目适用条件：OR(Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\NvCplDesktopContext), Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\NvCplDesktopContext))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：NOT(Reg(HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\NvCplDesktopContext))
  - True（勾选时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\NvCplDesktopContext -> HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\NvCplDesktopContext
  - False（取消时执行）：RegMove HKEY_CLASSES_ROOT\Directory\Background\shellex\-ContextMenuHandlers\NvCplDesktopContext -> HKEY_CLASSES_ROOT\Directory\Background\shellex\ContextMenuHandlers\NvCplDesktopContext

## Microsoft Edge（2 项）

**分组适用条件**：`OS >= 10.0 AND Exists(%SystemRoot%\SystemApps\Microsoft.MicrosoftEdge_8wekyb3d8bbwe\AppxManifest.xml)`

### 101. 阻止Microsoft Edge“首次运行”欢迎页面（by IT之家）  /  Prevent Microsoft Edge from opening "First Running" (by ITHome)
- 所属分组：Microsoft Edge · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：旧版 EdgeHTML 专用（Group 要求 MicrosoftEdge Appx 清单存在）；新版 Edge 不读 PreventFirstRunPage
- 分组适用条件：OS >= 10.0 AND Exists(%SystemRoot%\SystemApps\Microsoft.MicrosoftEdge_8wekyb3d8bbwe\AppxManifest.xml)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\PreventFirstRunPage [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\PreventFirstRunPage [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\PreventFirstRunPage

### 102. 关闭Adobe Flash即点即用  /  Disable Adobe Flash right click
- 所属分组：Microsoft Edge · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Adobe Flash 已 EOL（2020-12）
- 分组适用条件：OS >= 10.0 AND Exists(%SystemRoot%\SystemApps\Microsoft.MicrosoftEdge_8wekyb3d8bbwe\AppxManifest.xml)
- 项目适用条件：OS >= 10.0.15063
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\Security\FlashClickToRunMode [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\Security\FlashClickToRunMode [REG_DWORD] = 0
  - True 警告：此选项将降低计算机安全性，增加Adobe Flash的安全隐患！
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MicrosoftEdge\Security\FlashClickToRunMode

## Internet Explorer（15 项）

### 103. 关闭多个选项卡时不发出警告（by 一叶微风TM）  /  Don't warn me when closing multiple tabs (by YiYieWeiFeng TM)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置；Win10/11 已退役 IE（仅 IE 模式，不读该键）
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\WarnOnClose [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\WarnOnClose [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\WarnOnClose [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\WarnOnClose [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\WarnOnClose [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\WarnOnClose [REG_DWORD] = 1

### 104. 当创建新选项卡时，始终切换到新选项卡（by 一叶微风TM）  /  Always switch to new tabs when they are created (by YiYieWeiFeng TM)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\OpenInForeground [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\OpenInForeground [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\OpenInForeground [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\OpenInForeground [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\OpenInForeground [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\OpenInForeground [REG_DWORD] = 0

### 105. 其他程序从当前窗口的新选项卡打开连接（by 一叶微风TM）  /  Open links from other programs in a new tab in the current window (by YiYieWeiFeng TM)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\ShortcutBehavior [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\ShortcutBehavior [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\ShortcutBehavior [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\ShortcutBehavior [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\ShortcutBehavior [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\ShortcutBehavior [REG_DWORD] = 0

### 106. 以兼容性视图中显示所有网站（by 一叶微风TM）  /  Display all websites in Compatibility view (by YiYieWeiFeng TM)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\BrowserEmulation\AllSitesCompatibilityMode [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\BrowserEmulation\AllSitesCompatibilityMode [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\BrowserEmulation\AllSitesCompatibilityMode [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\BrowserEmulation\AllSitesCompatibilityMode [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\BrowserEmulation\AllSitesCompatibilityMode [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\BrowserEmulation\AllSitesCompatibilityMode [REG_DWORD] = 0

### 107. 启用表单的自动完成功能（by 原罪）  /  Enable AutoComplete (by YZ)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Use FormSuggest [REG_SZ] == yes)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Use FormSuggest [REG_SZ] = yes
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Use FormSuggest [REG_SZ] = no
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Use FormSuggest [REG_SZ] == yes)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Use FormSuggest [REG_SZ] = yes
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Use FormSuggest [REG_SZ] = no

### 108. 关闭建议的网站（by 原罪）  /  Turn off Suggested Sites (by YZ)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Suggested Sites\Enabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Suggested Sites\Enabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Suggested Sites\Enabled [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Suggested Sites\Enabled [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Suggested Sites\Enabled [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Suggested Sites\Enabled [REG_DWORD] = 1

### 109. 跳过IE首次运行自定义设置（by 原罪、恋人の共鸣）  /  Prevent running First Run wizard (by YZ, Lovers vibes)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\RunOnceHasShown [REG_DWORD] == 1) AND Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\RunOnceComplete [REG_DWORD] == 1) AND Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\DisableFirstRunCustomize [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\RunOnceHasShown [REG_DWORD] = 1 ; RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\RunOnceComplete [REG_DWORD] = 1 ; RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\DisableFirstRunCustomize [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\RunOnceHasShown [REG_DWORD] = 0 ; RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\RunOnceComplete [REG_DWORD] = 0 ; RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\DisableFirstRunCustomize [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\RunOnceHasShown [REG_DWORD] == 1) AND Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\RunOnceComplete [REG_DWORD] == 1) AND Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\DisableFirstRunCustomize [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\RunOnceHasShown [REG_DWORD] = 1 ; RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\RunOnceComplete [REG_DWORD] = 1 ; RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\DisableFirstRunCustomize [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\RunOnceHasShown [Type=REG_DWORD Data=0] ; RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\RunOnceComplete [Type=REG_DWORD Data=0] ; RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\DisableFirstRunCustomize [Type=REG_DWORD Data=0]

### 110. 不保存附件的区域信息（by 古畑任三郎）  /  Regional information does not save attachments (by niphor)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- 项目适用条件：OS > 6.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Attachments\SaveZoneInformation [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Attachments\SaveZoneInformation [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Attachments\SaveZoneInformation
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Attachments\SaveZoneInformation [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Attachments\SaveZoneInformation [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Attachments\SaveZoneInformation

### 111. 启用增强保护模式  /  Enable Enhanced Protected Mode
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置（增强保护模式）
- 项目适用条件：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation [REG_SZ])
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation [REG_SZ] == PMEM)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation [REG_SZ] = PMEM
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation [REG_SZ] = PMIL
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Isolation [REG_SZ] == PMEM)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Isolation [REG_SZ] = PMEM
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Isolation [Type=REG_SZ Data=PMIL]

### 112. 针对增强保护模式启用64位进程  /  Enable 64-bit processes for Enhanced Protected Mode
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置（64 位 EPM）
- 项目适用条件：Arch=9 AND Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation64Bit [REG_DWORD])
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation64Bit [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation64Bit [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\Isolation64Bit [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Isolation64Bit [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Isolation64Bit [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\Isolation64Bit [Type=REG_DWORD Data=0]

### 113. 锁定Internet Explorer工具栏（by 溯汐潮）  /  Lock Internet Explorer toolbar (by Hell Cabrite)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Toolbar\Locked [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Toolbar\Locked [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Toolbar\Locked [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Toolbar\Locked [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Toolbar\Locked [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Toolbar\Locked [REG_DWORD] = 0

### 114. 将同时可用下载数目调整到 10（by 溯汐潮）  /  Adjust number of simultaneous downloads to 10 (by Hell Cabrite)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPer1_0Server [REG_DWORD] == A) AND Reg(HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPerServer [REG_DWORD] == A)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPer1_0Server [REG_DWORD] = A ; RegWrite HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPerServer [REG_DWORD] = A
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPer1_0Server ; RegDelete HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPerServer
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPer1_0Server [REG_DWORD] == A) AND Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPerServer [REG_DWORD] == A)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPer1_0Server [REG_DWORD] = A ; RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPerServer [REG_DWORD] = A
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPer1_0Server ; RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Windows\CurrentVersion\Internet Settings\MaxConnectionsPerServer

### 115. 遇到弹出窗口时始终在新选项卡中打开弹出窗口（by 溯汐潮）  /  Always display pop-up windows in new tab (by Hell Cabrite)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\PopupsUseNewWindow [REG_DWORD] == 2)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\PopupsUseNewWindow [REG_DWORD] = 2
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\TabbedBrowsing\PopupsUseNewWindow
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\PopupsUseNewWindow [REG_DWORD] == 2)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\PopupsUseNewWindow [REG_DWORD] = 2
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\TabbedBrowsing\PopupsUseNewWindow

### 116. 关闭自动更新（by 溯汐潮）  /  Disable automatic updates (by Hell Cabrite)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\NoUpdateCheck [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\NoUpdateCheck [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Microsoft\Internet Explorer\Main\NoUpdateCheck
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\NoUpdateCheck [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\NoUpdateCheck [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Microsoft\Internet Explorer\Main\NoUpdateCheck

### 117. 隐藏Internet Explorer右上角的笑脸反馈按钮（by IT之家）  /  Hide feedback smile face top-right in Internet Explorer (by ITHome)
- 所属分组：Internet Explorer · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE 专属设置
- 项目适用条件：OS >= 10.0
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Policies\Microsoft\Internet Explorer\Restrictions\NoHelpItemSendFeedback [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Policies\Microsoft\Internet Explorer\Restrictions\NoHelpItemSendFeedback [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Policies\Microsoft\Internet Explorer\Restrictions\NoHelpItemSendFeedback
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Policies\Microsoft\Internet Explorer\Restrictions\NoHelpItemSendFeedback [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Policies\Microsoft\Internet Explorer\Restrictions\NoHelpItemSendFeedback [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Policies\Microsoft\Internet Explorer\Restrictions\NoHelpItemSendFeedback

## 微软拼音输入法 / Microsoft Pinyin IME（3 项）

**分组适用条件**：`Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\InputMethod\Chs)`

### 118. 微软拼音默认为英语输入（by Rambin）  /  Make IME default mode English (by Rambin)
- 所属分组：微软拼音输入法 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：微软拼音 Settings\CHS Default Mode=1（默认英文输入）；Win10/11 有效
- 分组适用条件：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\InputMethod\Chs)
- 项目适用条件：OS >= 6.4
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Default Mode [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Default Mode [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Default Mode [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Default Mode [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Default Mode [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Default Mode [REG_DWORD] = 0

### 119. 关闭微软拼音云计算（by Rambin）  /  Disable Cloud input method (by Rambin)
- 所属分组：微软拼音输入法 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：Enable Cloud Candidate=0
- 分组适用条件：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\InputMethod\Chs)
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Cloud Candidate [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Cloud Candidate [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Cloud Candidate [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Cloud Candidate [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Cloud Candidate [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Cloud Candidate [REG_DWORD] = 1

### 120. 开启模糊音（by 朽木）  /  Enable fuzzy support (by XiuMu)
- 所属分组：微软拼音输入法 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：Enable Fuzzy Input=1
- 分组适用条件：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\InputMethod\Chs)
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Fuzzy Input [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Fuzzy Input [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Fuzzy Input [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Fuzzy Input [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Fuzzy Input [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\SOFTWARE\Microsoft\InputMethod\Settings\CHS\Enable Fuzzy Input [REG_DWORD] = 0

## 微软注音输入法（1 项）

**分组适用条件**：`Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\IME\15.0\IMETC)`

### 121. 默认输入模式（by iliGPU）：
- 所属分组：微软注音输入法 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：微软注音 Default Input Mode（0 中文/1 英数）；仅 zh-TW 输入法存在时
- 分组适用条件：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\IME\15.0\IMETC)
- 项目适用条件：Reg(HKEY_CURRENT_USER\Software\Microsoft\IME\15.0\IMETC)
- Current（当前用户 HKCU）（下拉选项）：
  - 选项「中文模式」：判据 Reg(HKEY_CURRENT_USER\Software\Microsoft\IME\15.0\IMETC\Default Input Mode [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_CURRENT_USER\Software\Microsoft\IME\15.0\IMETC\Default Input Mode [REG_DWORD] = 0
  - 选项「英数模式」：判据 Reg(HKEY_CURRENT_USER\Software\Microsoft\IME\15.0\IMETC\Default Input Mode [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_CURRENT_USER\Software\Microsoft\IME\15.0\IMETC\Default Input Mode [REG_DWORD] = 1

## Windows Update（9 项）

### 122. 自动安装无需重启的更新（by Rambin）  /  Allow Automatic Updates immediate installation (by Rambin)
- 所属分组：Windows Update · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：Policies\...\WindowsUpdate\AU AutoInstallMinorUpdates=1
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AutoInstallMinorUpdates [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AutoInstallMinorUpdates [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AutoInstallMinorUpdates [REG_DWORD] = 0

### 123. 更新挂起时如果有用户登录不自动重启计算机（by Rambin）  /  No auto-restart when logged on users for scheduled automatic updates installations (by Rambin)
- 所属分组：Windows Update · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：NoAutoRebootWithLoggedOnUsers=1
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoRebootWithLoggedOnUsers [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoRebootWithLoggedOnUsers [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoRebootWithLoggedOnUsers [REG_DWORD] = 0

### 124. Windows更新不包括驱动程序  /  Windows Update don't include the drivers
- 所属分组：Windows Update · 控件类型：CheckBox · 处置：**REUSE**（关联：DriverUpdatesBlock）
- 避让/说明：同 Policies\...\WindowsUpdate ExcludeWUDriversInQualityUpdate
- 项目适用条件：OS >= 10.0.14328.1000
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\ExcludeWUDriversInQualityUpdate [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\ExcludeWUDriversInQualityUpdate [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\ExcludeWUDriversInQualityUpdate

### 125. Windows更新不包括恶意软件删除工具（by ‍Winaero）  /  Windows Update doesn't include malware removal tools (by ‍Winaero)
- 所属分组：Windows Update · 控件类型：CheckBox · 处置：**REUSE**（关联：DisableMrt）
- 避让/说明：同 Policies\Microsoft\MRT DontOfferThroughWUAU
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MRT\DontOfferThroughWUAU [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MRT\DontOfferThroughWUAU [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\MRT\DontOfferThroughWUAU

### 126. *将Windows Update自动更新调整为  /  *Windows Update will automatically adjust the update
- 所属分组：Windows Update · 控件类型：Combo · 处置：**OLD**
- 避让/说明：Applicable OS<6.4（Win7/8.0）；Win8.1+/10 不显示
- 项目适用条件：OS < 6.4 AND NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD]))
- System（系统 HKLM）（下拉选项）：
  - 选项「从不检查（不推荐）」 / Never check (not recommended)：判据 OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] == 1), NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD])))
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\CachedAUOptions [REG_DWORD] = 1
  - 选项「仅检查更新」 / Check update only：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] == 2)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] = 2 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\CachedAUOptions [REG_DWORD] = 2
  - 选项「检查并下载更新」 / Check&Download updates：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] == 3)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] = 3 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\CachedAUOptions [REG_DWORD] = 3
  - 选项「自动安装更新（推荐）」 / Auto Install (recommended)：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] == 4)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\AUOptions [REG_DWORD] = 4 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\CachedAUOptions [REG_DWORD] = 4

### 127. *将Windows Update自动更新调整为  /  *Windows Update will automatically adjust the update
- 所属分组：Windows Update · 控件类型：Combo · 处置：**NEWH**
- 避让/说明：Policies\...\AU AUOptions/NoAutoUpdate（修改自动更新策略；原数据带“从不检查（不推荐）”选项）
- 项目适用条件：OR(OS >= 6.4, Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD]))
- System（系统 HKLM）（下拉选项）：
  - 选项「从不检查（不推荐）」 / Never check (not recommended)：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD] == 1)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoUpdate [REG_DWORD] = 1
  - 选项「仅检查更新」 / Check update only：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD] == 2)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD] = 2 ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoUpdate [SkipError=2]
  - 选项「检查并下载更新」 / Check&Download updates：判据 Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD] == 3)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD] = 3 ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoUpdate [SkipError=2]
  - 选项「自动安装更新（推荐）」 / Auto Install (recommended)：判据 OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [REG_DWORD] == 4), NOT(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions)))
    - 动作：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\AUOptions [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU\NoAutoUpdate [SkipError=2]

### 128. 禁止自动更新到Internet Explorer 9  /  Disable the automatic update to Internet Explorer 9
- 所属分组：Windows Update · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE9 时代
- 项目适用条件：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\svcVersion [REG_SZ] N== 8.)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\9.0\DoNotAllowIE90 [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\9.0\DoNotAllowIE90 [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\9.0\DoNotAllowIE90

### 129. 禁止自动更新到Internet Explorer 10  /  Disable the automatic update to Internet Explorer 10
- 所属分组：Windows Update · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE10 时代
- 项目适用条件：OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\svcVersion [REG_SZ] N== 9.), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\svcVersion [REG_SZ] N== 8.))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\10.0\DoNotAllowIE10 [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\10.0\DoNotAllowIE10 [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\10.0\DoNotAllowIE10

### 130. 禁止自动更新到Internet Explorer 11（by Rambin）  /  Disable the automatic update to Internet Explorer 11 (by Rambin)
- 所属分组：Windows Update · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：IE11 时代
- 项目适用条件：OR(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\svcVersion [REG_SZ] N== 10.), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\svcVersion [REG_SZ] N== 9.), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\svcVersion [REG_SZ] N== 8.))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\11.0\DoNotAllowIE11 [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\11.0\DoNotAllowIE11 [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Internet Explorer\Setup\11.0\DoNotAllowIE11

## 记事本 / Notepad（2 项）

### 131. 启用自动换行（by 一叶微风TM）  /  Enable Word Wrap (by YiYieWeiFeng TM)
- 所属分组：记事本 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：记事本 fWrap=1（Win11 新版记事本为 Store 应用后不再读此键）
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Notepad\fWrap [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Notepad\fWrap [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Notepad\fWrap [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Notepad\fWrap [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Notepad\fWrap [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Notepad\fWrap [REG_DWORD] = 0

### 132. 始终显示状态栏（by 一叶微风TM）  /  Show Status Bar (by YiYieWeiFeng TM)
- 所属分组：记事本 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：记事本 StatusBar=1（同上）
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Microsoft\Notepad\StatusBar [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Notepad\StatusBar [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\Microsoft\Notepad\StatusBar [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Microsoft\Notepad\StatusBar [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Notepad\StatusBar [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Microsoft\Notepad\StatusBar [REG_DWORD] = 0

## 网络设置 / Network（4 项）

### 133. *关闭默认共享（by 518516.net）  /  *Turn off default sharing (by 518516.net)
- 所属分组：网络设置 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：LanmanServer AutoShareServer/AutoShareWks=0（关闭默认共享；需重启 Server 服务/重启）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\AutoShareServer [REG_DWORD] == 0) AND Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\AutoShareWks [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\AutoShareServer [REG_DWORD] = 0 ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\AutoShareWks [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\AutoShareServer ; RegDelete HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\AutoShareWks

### 134. *关闭防火墙（by 一叶微风TM）  /  *Turn off Windows Firewall (by YiYieWeiFeng TM)
- 所属分组：网络设置 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：关闭防火墙（三 Profile EnableFirewall=0）；原数据自带严重警告
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile\EnableFirewall [REG_DWORD] == 0) AND Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile\EnableFirewall [REG_DWORD] == 0) AND Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile\EnableFirewall [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile\EnableFirewall [REG_DWORD] = 0 ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile\EnableFirewall [REG_DWORD] = 0 ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile\EnableFirewall [REG_DWORD] = 0
  - True 警告：此选项将降低计算机安全性，请确保你已经安装第三方防火墙软件！
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile\EnableFirewall [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\PublicProfile\EnableFirewall [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\DomainProfile\EnableFirewall [REG_DWORD] = 1

### 135. *关闭远程协助（by 原罪）  /  *Disallow Remote Assistance connections (by YZ)
- 所属分组：网络设置 · 控件类型：CheckBox · 处置：**REUSE**（关联：DisableRemoteAssistance）
- 避让/说明：同 Remote Assistance fAllowToGetHelp
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Remote Assistance\fAllowToGetHelp [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Remote Assistance\fAllowToGetHelp [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Remote Assistance\fAllowToGetHelp [REG_DWORD] = 1

### 136. *禁用SMB1网络协议（by MS-PC2）  /  *Disallow SMB1 network protocol (by MS-PC2)
- 所属分组：网络设置 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：Applicable OS<=6.1（Win7）；SMB1 禁用由系统功能/策略另行处理
- 项目适用条件：OS <= 6.1
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\SMB1 [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\SMB1 [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters\SMB1 [REG_DWORD] = 1

## 服务优化 / Service（10 项）

### 137. 禁用程序兼容性助手（by 一叶微风TM）  /  Disable Program Compatibility Assistant Service (by YiYieWeiFeng TM)
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 PcaSvc 启动类型（Start=4/2）；交由 M2 服务管理
- 项目适用条件：SvcExists(PcaSvc)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：SvcStart(PcaSvc==4)
  - True（勾选时执行）：SetServiceStart(PcaSvc = 4)
  - False（取消时执行）：SetServiceStart(PcaSvc = 2)

### 138. 禁用远程修改注册表（by 一叶微风TM）  /  Disable Remote Registry Service (by YiYieWeiFeng TM)
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 RemoteRegistry
- 项目适用条件：SvcExists(RemoteRegistry)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：SvcStart(RemoteRegistry==4)
  - True（勾选时执行）：SetServiceStart(RemoteRegistry = 4)
  - False（取消时执行）：SetServiceStart(RemoteRegistry = 2)

### 139. 禁用诊断服务  /  Disable the Diagnostic Service
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 DPS（诊断策略服务）
- 项目适用条件：SvcExists(DPS)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：SvcStart(DPS==4)
  - True（勾选时执行）：SetServiceStart(DPS = 4)
  - False（取消时执行）：SetServiceStart(DPS = 2)

### 140. 禁用IPv6转换服务  /  Disable IP Helper Service
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 iphlpsvc（原数据自带 IPv6 受影响警告）
- 项目适用条件：SvcExists(iphlpsvc)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：SvcStart(iphlpsvc==4)
  - True（勾选时执行）：SetServiceStart(iphlpsvc = 4)
  - True 警告：禁用此服务将导致IPv6无法正常使用，请确保你不需要使用IPv6！
  - False（取消时执行）：SetServiceStart(iphlpsvc = 2)

### 141. 禁用Windows Search  /  Disable Windows Search
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 WSearch（恢复默认 Start=5 延迟自动）
- 项目适用条件：SvcExists(WSearch)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：SvcStart(WSearch==4)
  - True（勾选时执行）：SetServiceStart(WSearch = 4)
  - True 警告：禁用此服务将导致搜索文件变慢，并且某些Windows Store应用可能无法正常使用！
  - False（取消时执行）：SetServiceStart(WSearch = 5)

### 142. 禁用错误报告  /  Disable Windows Error Reporting
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 WerSvc
- 项目适用条件：SvcExists(WerSvc)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：SvcStart(WerSvc==4)
  - True（勾选时执行）：SetServiceStart(WerSvc = 4)
  - False（取消时执行）：SetServiceStart(WerSvc = 3)

### 143. 禁用家庭组  /  Disable Homegroup
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 HomeGroupProvider（要求 provsvc.dll；家庭组已弃用）
- 项目适用条件：Exists(%SystemRoot%\System32\provsvc.dll) AND SvcExists(HomeGroupProvider)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：SvcStart(HomeGroupProvider==4)
  - True（勾选时执行）：SetServiceStart(HomeGroupProvider = 4)
  - False（取消时执行）：SetServiceStart(HomeGroupProvider = 3)

### 144. 禁用客户体验改善计划（by Windows 10优化辅助工具）  /  Disable the Customer Experience Improvement Program (by Windows 10 optimization aids)
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**REUSE**（关联：CeipOff）
- 避让/说明：同 Policies\Microsoft\SQMClient\Windows CEIPEnable
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\SQMClient\Windows\CEIPEnable [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\SQMClient\Windows\CEIPEnable [REG_DWORD] = 0
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\SQMClient\Windows\CEIPEnable

### 145. 禁用NTFS链接跟踪服务（by 某宅）  /  Disable Homegroup NTFS Link Tracking Service (by Stotaku)
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**AVOID**（关联：M2 系统服务管理）
- 避让/说明：服务 TrkWks
- 项目适用条件：SvcExists(TrkWks)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：OR(SvcStart(TrkWks==3), SvcStart(TrkWks==4))
  - True（勾选时执行）：SetServiceStart(TrkWks = 3)
  - False（取消时执行）：SetServiceStart(TrkWks = 2)

### 146. 禁止自动维护计划（by Lux ferre）  /  Disable Auto Maintenance Task (by Lux ferre)
- 所属分组：服务优化 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：Policies\...\ScheduledDiagnostics EnabledExecution=0（禁止自动维护；原数据警告影响预读/性能）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\ScheduledDiagnostics\EnabledExecution [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\ScheduledDiagnostics\EnabledExecution [REG_DWORD] = 0
  - True 警告：禁用后系统将无法使用文件预读等功能，这可能导致系统性能下降！
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\ScheduledDiagnostics\EnabledExecution [Type=REG_DWORD]

## WinRAR（2 项）

**分组适用条件**：`Reg(HKEY_LOCAL_MACHINE\Software\WinRAR wow64=All)`

### 147. 锁定WinRAR工具栏（by 原罪）  /  Lock WinRAR's toolbar (by YZ)
- 所属分组：WinRAR · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：WinRAR 工具栏锁定（Group 要求 HKLM\Software\WinRAR 存在，第三方）
- 分组适用条件：Reg(HKEY_LOCAL_MACHINE\Software\WinRAR wow64=All)
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\WinRAR\General\Toolbar\Lock [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\WinRAR\General\Toolbar\Lock [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\WinRAR\General\Toolbar\Lock [REG_DWORD] = 0
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\WinRAR\General\Toolbar\Lock [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\WinRAR\General\Toolbar\Lock [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\WinRAR\General\Toolbar\Lock [REG_DWORD] = 0

### 148. 隐藏WinRAR 在右键菜单中添加的"压缩并 E-mail..."（by 原罪）  /  Hide "Compression and E-mail..." context menu which added by WinRAR (by YZ)
- 所属分组：WinRAR · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：WinRAR 右键“压缩并 E-mail”隐藏（同上）
- 分组适用条件：Reg(HKEY_LOCAL_MACHINE\Software\WinRAR wow64=All)
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\WinRAR\Setup\MenuItems\EmailArc [REG_DWORD] == 0) AND Reg(HKEY_CURRENT_USER\Software\WinRAR\Setup\MenuItems\EmailOpt [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\WinRAR\Setup\MenuItems\EmailArc [REG_DWORD] = 0 ; RegWrite HKEY_CURRENT_USER\Software\WinRAR\Setup\MenuItems\EmailOpt [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_CURRENT_USER\Software\WinRAR\Setup\MenuItems\EmailArc [REG_DWORD] = 1 ; RegWrite HKEY_CURRENT_USER\Software\WinRAR\Setup\MenuItems\EmailOpt [REG_DWORD] = 1
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\WinRAR\Setup\MenuItems\EmailArc [REG_DWORD] == 0) AND Reg(HKEY_USERS\DEFAULT\Software\WinRAR\Setup\MenuItems\EmailOpt [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\WinRAR\Setup\MenuItems\EmailArc [REG_DWORD] = 0 ; RegWrite HKEY_USERS\DEFAULT\Software\WinRAR\Setup\MenuItems\EmailOpt [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_USERS\DEFAULT\Software\WinRAR\Setup\MenuItems\EmailArc [REG_DWORD] = 1 ; RegWrite HKEY_USERS\DEFAULT\Software\WinRAR\Setup\MenuItems\EmailOpt [REG_DWORD] = 1

## Windows Media Player（1 项）

### 149. 不显示首次使用对话框（by 原罪）  /  Hide First Run Wizard (by YZ)
- 所属分组：Windows Media Player · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：WMP GroupPrivacyAcceptance（旧版组件，低优先）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\WindowsMediaPlayer\GroupPrivacyAcceptance [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\WindowsMediaPlayer\GroupPrivacyAcceptance [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\WindowsMediaPlayer\GroupPrivacyAcceptance [Type=REG_DWORD]

## Windows 照片查看器 / Windows Photo Viewer（1 项）

### 150. 启用 Windows 照片查看器（by 心之所向）  /  Enable Windows Photo Viewer (by XingZhiSuoXiang)
- 所属分组：Windows 照片查看器 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：恢复 Windows 照片查看器（FileAssociations 10 个扩展名 → PhotoViewer.FileAssoc.Tiff；Win10/11 常用）
- 项目适用条件：AND(OS >= 10.0, Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Classes\PhotoViewer.FileAssoc.Tiff))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：AND(Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpg [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.png [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpeg [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.bmp [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpe [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jfif [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.dib [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.ico [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.gif [REG_SZ] == PhotoViewer.FileAssoc.Tiff), Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.tga [REG_SZ] == PhotoViewer.FileAssoc.Tiff))
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpg [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.png [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpeg [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.bmp [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpe [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jfif [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.dib [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.ico [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.gif [REG_SZ] = PhotoViewer.FileAssoc.Tiff ; RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.tga [REG_SZ] = PhotoViewer.FileAssoc.Tiff
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpg [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.png [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpeg [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.bmp [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jpe [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.jfif [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.dib [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.ico [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.gif [SkipError=2] ; RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations\.tga [SkipError=2]

## 其他 / Others（13 项）

### 151. *隐藏Windows 10升级助手GWX  /  *Hide Windows 10 Upgrade Assistant (GWX)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**OLD**
- 避让/说明：GWX 仅 2015–2016 Win7/8.1 升级推广（Applicable 要求 System32\GWX 存在）
- 项目适用条件：Exists(%SystemDrive%\Windows\System32\GWX)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Gwx\DisableGwx [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Gwx\DisableGwx [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Gwx\DisableGwx [REG_DWORD] = 0

### 152. *VHD启动时不要将VHD动态文件扩展到最大（以节省空间）  /  *Do not expand VHD Dynamic to maximum size when initiating VHD (to use less storage)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：FsDepends VirtualDiskExpandOnMount=4（VHD 启动场景；原数据带性能警告）
- 项目适用条件：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\services\FsDepends\Parameters\VirtualDiskExpandOnMount)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\services\FsDepends\Parameters\VirtualDiskExpandOnMount [REG_DWORD] == 4)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\services\FsDepends\Parameters\VirtualDiskExpandOnMount [REG_DWORD] = 4
  - True 警告：此选项可能降低VHD文件性能。
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\services\FsDepends\Parameters\VirtualDiskExpandOnMount [REG_DWORD] = 1

### 153. 蓝屏时自动重启（by 原罪）  /  Automatically restart when BSOD (by YZ)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：CrashControl AutoReboot（蓝屏自动重启）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\AutoReboot [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\AutoReboot [REG_DWORD] = 1
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\AutoReboot [REG_DWORD] = 0

### 154. 关闭快速启动  /  Disable Hiberboot
- 所属分组：其他 · 控件类型：CheckBox · 处置：**REUSE**（关联：EnableFastStartup）
- 避让/说明：同 Session Manager\Power HiberbootEnabled；Dism++ 的 False 动作还执行 powercfg -hibernate on
- 项目适用条件：OS >= 6.2 AND NOT(OR(ImageFlags&40==40, ImageFlags&10==10))
- System（系统 HKLM）：
  - State（勾选/开启 判据）：OR(Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\HibernateEnabled [REG_DWORD] == 0), Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Session Manager\Power\HiberbootEnabled [REG_DWORD] == 0))
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Session Manager\Power\HiberbootEnabled [REG_DWORD] = 0
  - True 警告：关闭快速启动将导致系统启动速度变慢！
  - False（取消时执行）：ExplorerNotify(Type=Cmd Cmd=powercfg -hibernate on) ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\HibernateEnabled [REG_DWORD] = 1 ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Session Manager\Power\HiberbootEnabled [REG_DWORD] = 1

### 155. 关闭休眠（by powerxing04）  /  Disable Hibernate (by powerxing04)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**AVOID**（关联：M4 电源计划 + EnableFastStartup）
- 避让/说明：关闭休眠（powercfg -hibernate off + HibernateEnabled）；与 M4 电源计划相邻、与 EnableFastStartup 强相关，不另设重复入口
- 项目适用条件：NOT(ImageFlags&40==40 AND ImageFlags&10==10)
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\HibernateEnabled [REG_DWORD] == 0)
  - True（勾选时执行）：ExplorerNotify(Type=Cmd Cmd=powercfg -hibernate off) ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\HibernateEnabled [REG_DWORD] = 0
  - True 警告：关闭休眠后将导致快速启动以及混合休眠不可用，这样将增加断电丢失数据的风险！
  - False（取消时执行）：ExplorerNotify(Type=Cmd Cmd=powercfg -hibernate on) ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Power\HibernateEnabled [REG_DWORD] = 1

### 156. 禁用组件堆栈（Component Based Servicing）日志  /  Disable Component Based Servicing log
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：CBS EnableLog=0（影响更新排障日志）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\EnableLog [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\EnableLog [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\EnableLog [REG_DWORD] = 1

### 157. 禁用更新解压模块（Delta Package Expander）日志  /  Disable Delta Package Expander log
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：CBS EnableDpxLog=0
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\EnableDpxLog [REG_DWORD] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\EnableDpxLog [REG_DWORD] = 0
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\EnableDpxLog [REG_DWORD] = 1

### 158. 禁用系统日志（by Windows 10优化辅助工具）  /  Disable system log (by Windows 10 optimization aids)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：WER LoggingDisabled（HKCU/DEFAULT）+ Disabled（HKLM）
- Current（当前用户 HKCU）：
  - State（勾选/开启 判据）：Reg(HKEY_CURRENT_USER\Software\Policies\Microsoft\Windows\Windows Error Reporting\LoggingDisabled [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_CURRENT_USER\Software\Policies\Microsoft\Windows\Windows Error Reporting\LoggingDisabled [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_CURRENT_USER\Software\Policies\Microsoft\Windows\Windows Error Reporting\LoggingDisabled
- Default（新用户 HKEY_USERS\DEFAULT）：
  - State（勾选/开启 判据）：Reg(HKEY_USERS\DEFAULT\Software\Policies\Microsoft\Windows\Windows Error Reporting\LoggingDisabled [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_USERS\DEFAULT\Software\Policies\Microsoft\Windows\Windows Error Reporting\LoggingDisabled [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_USERS\DEFAULT\Software\Policies\Microsoft\Windows\Windows Error Reporting\LoggingDisabled
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting\Disabled [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting\Disabled [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting\Disabled

### 159. 禁用组件堆栈（Component Based Servicing）文件备份  /  Disable Component Based Servicing Backup
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEWH**
- 避让/说明：SideBySide\Configuration DisableComponentBackups=1（影响更新卸载/还原）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\SideBySide\Configuration\DisableComponentBackups [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\SideBySide\Configuration\DisableComponentBackups [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\SideBySide\Configuration\DisableComponentBackups

### 160. 崩溃时写入调试信息  /  Write debug info when the system crashes
- 所属分组：其他 · 控件类型：Combo · 处置：**NEW**
- 避让/说明：CrashControl CrashDumpEnabled 三选项：0 无 / 3 小内存转储 / 2 核心内存转储
- System（系统 HKLM）（下拉选项）：
  - 选项「无」 / None：判据 Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\CrashDumpEnabled [REG_DWORD] == 0)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\CrashDumpEnabled [REG_DWORD] = 0
  - 选项「小内存转储（256KB）」 / Mini memory dump (256KB)：判据 Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\CrashDumpEnabled [REG_DWORD] == 3)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\CrashDumpEnabled [REG_DWORD] = 3
  - 选项「核心内存转储」 / Core memory dump：判据 Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\CrashDumpEnabled [REG_DWORD] == 2)
    - 动作：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\CrashControl\CrashDumpEnabled [REG_DWORD] = 2

### 161. 禁用账号登录日志报告（by 溯汐潮）  /  Disable account login logging (by Hell Cabrite)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：Winlogon ReportBootOk（REG_SZ "0"/"1"，注意类型是字符串）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\ReportBootOk [REG_SZ] == 0)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\ReportBootOk [REG_SZ] = 0
  - False（取消时执行）：RegWrite HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon\ReportBootOk [REG_SZ] = 1

### 162. 禁用WfpDiag.ETL日志（by powerxing04）  /  Disable WfpDiag ETL log (by powerxing04)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：BFE CollectNetEvents=0 + netsh WFP SET OPTIONS NETEVENTS=OFF/ON（执行命令）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\BFE\Parameters\Policy\Options\CollectNetEvents [REG_DWORD] == 0)
  - True（勾选时执行）：ExplorerNotify(Type=Cmd Cmd=NETSH WFP SET OPTIONS NETEVENTS=OFF) ; RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\BFE\Parameters\Policy\Options\CollectNetEvents [REG_DWORD] = 0
  - False（取消时执行）：ExplorerNotify(Type=Cmd Cmd=NETSH WFP SET OPTIONS NETEVENTS=ON) ; RegDelete HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\BFE\Parameters\Policy\Options\CollectNetEvents

### 163. Windows To Go标记(关闭以允许大版本更新)(By 玩火)
- 所属分组：其他 · 控件类型：CheckBox · 处置：**NEW**
- 避让/说明：PortableOperatingSystem=1/删除（Windows To Go 标记；影响大版本更新）
- System（系统 HKLM）：
  - State（勾选/开启 判据）：Reg(HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\PortableOperatingSystem [REG_DWORD] == 1)
  - True（勾选时执行）：RegWrite HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\PortableOperatingSystem [REG_DWORD] = 1
  - False（取消时执行）：RegDelete HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\PortableOperatingSystem

