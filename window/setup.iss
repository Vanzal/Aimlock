; Makes dist\Aimlock-Setup.exe from the other files in dist, with Inno Setup 6.6 or newer. BUILD.md shows how.
#define App "..\dist\aimlock.exe"
#define Name "io.github.vanzal.aimlock"

[Setup]
; Windows and later setups know the installed app by this. Never change it.
AppId={#Name}
AppMutex={#Name}
AppName=Aimlock
AppVersion={#GetStringFileInfo(App, "ProductVersion")}
AppVerName=Aimlock
AppPublisher=Vanzal
AppPublisherURL=https://github.com/Vanzal/Aimlock
VersionInfoVersion={#GetVersionNumbersString(App)}
; Only for the person installing it, so Windows doesn't ask for an administrator.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Aimlock
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern dynamic
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\aimlock.exe
OutputDir=..\dist
OutputBaseFilename=Aimlock-Setup

[Messages]
ConfirmUninstall=Remove %1 from this PC?%n%nDeadlock stays as it is now, with your mods, Aimlock's look and any FPS settings. To take those out too, choose No, open Aimlock and use "Remove pack", "Game default" on the Performance page and the Mods library first.%n%nYour Aimlock settings are kept, in case you install it again.

[Tasks]
Name: desktop; Description: "Desktop shortcut"

[Files]
Source: "..\dist\*"; Excludes: "Aimlock-Setup.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Aimlock"; Filename: "{app}\aimlock.exe"
Name: "{autodesktop}\Aimlock"; Filename: "{app}\aimlock.exe"; Tasks: desktop

[Run]
Filename: "{app}\aimlock.exe"; Description: "Open Aimlock"; Flags: postinstall nowait skipifsilent
