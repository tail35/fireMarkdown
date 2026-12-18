; 烈火Markdown / FireMarkdown —— Inno Setup 安装包脚本
; 编译命令：ISCC.exe installer\setup.iss
; 产物：installer\output\FireMarkdown-setup.exe

#define MyAppName "烈火Markdown"
#define MyAppNameEn "FireMarkdown"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "FireMarkdown Team"
#define MyAppExeName "firemarkdown.exe"
#define MyAppAssocName "FireMarkdown 文档"

[Setup]
AppId={{8F3C2A10-7B4E-4C9D-A1F2-6E5D8C0B9A77}
AppName={#MyAppName} ({#MyAppNameEn})
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\FireMarkdown
DefaultGroupName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName} {#MyAppVersion}
SetupIconFile=..\assets\app.ico
Compression=lzma2/max
SolidCompression=yes
OutputDir=output
OutputBaseFilename=FireMarkdown-setup-{#MyAppVersion}
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DisableProgramGroupPage=yes
WizardStyle=modern

[Languages]
; Inno Setup 官方发行版不含中文语言包，安装向导用英文；
; 程序本体界面完全支持中文（59 种语言，安装后可切换）。
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式 / Desktop shortcut"; GroupDescription: "快捷方式 / Shortcuts:"
Name: "assocmd"; Description: "关联 .md/.markdown/.txt 文件"; GroupDescription: "文件关联 / File association:"
Name: "explorermenu"; Description: "添加资源管理器右键菜单「用烈火Markdown打开」"; GroupDescription: "文件关联 / File association:"

[Files]
Source: "..\target\release\firemarkdown.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
Name: "{group}\卸载 {#MyAppName}"; Filename: "{uninstallexe}"

[Registry]
; .md / .markdown / .txt 文件关联（用户级 HKCU）
Root: HKCU; Subkey: "Software\Classes\FireMarkdown.md"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocName}"; Flags: uninsdeletekey; Tasks: assocmd
Root: HKCU; Subkey: "Software\Classes\FireMarkdown.md\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Flags: uninsdeletekey; Tasks: assocmd
Root: HKCU; Subkey: "Software\Classes\FireMarkdown.md\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Flags: uninsdeletekey; Tasks: assocmd
Root: HKCU; Subkey: "Software\Classes\.md"; ValueType: string; ValueName: ""; ValueData: "FireMarkdown.md"; Flags: uninsdeletevalue; Tasks: assocmd
Root: HKCU; Subkey: "Software\Classes\.markdown"; ValueType: string; ValueName: ""; ValueData: "FireMarkdown.md"; Flags: uninsdeletevalue; Tasks: assocmd
Root: HKCU; Subkey: "Software\Classes\.txt"; ValueType: string; ValueName: ""; ValueData: "FireMarkdown.md"; Flags: uninsdeletevalue; Tasks: assocmd
; 资源管理器右键菜单（所有文件的「用烈火Markdown打开」）
Root: HKCU; Subkey: "Software\Classes\*\shell\FireMarkdown"; ValueType: string; ValueName: ""; ValueData: "用烈火Markdown打开 / Open with FireMarkdown"; Flags: uninsdeletekey; Tasks: explorermenu
Root: HKCU; Subkey: "Software\Classes\*\shell\FireMarkdown\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Flags: uninsdeletekey; Tasks: explorermenu
; 应用路径（供命令行与单实例使用）
Root: HKCU; Subkey: "Software\FireMarkdown"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "立即启动 / Launch FireMarkdown"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--uninstall-cleanup"; Flags: nowait runhidden; RunOnceId: "FMCleanup"

[Messages]
; 安装向导消息保持 Inno Setup 默认英文；程序界面语言在应用内设置。
