; Scribble's setup wizard (Inno Setup 6). Build it with installer\build.ps1.

#define AppName "Scribble"
#define AppExe "scribble.exe"
#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
; never change AppId: it is how a new setup recognizes and upgrades an older install
AppId={{6C1C9C0E-3E0B-4D0A-9C57-5C7B1B5A9E21}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppName}
; installs just for you without admin rights; the first page also offers "all users"
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableWelcomePage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; the app's Panda theme: near-black panels, white text, bamboo behind everything
WizardStyle=modern dark hidebevels
WizardBackColor=#101011
WizardImageBackColor=#101011
WizardImageFile=..\dist\wizard-side.bmp
WizardSmallImageFile=..\dist\wizard-small.bmp
WizardBackImageFile=..\dist\wizard-back.bmp
SetupIconFile=..\dist\scribble.ico
UninstallDisplayIcon={app}\scribble.ico
UninstallDisplayName={#AppName}
OutputDir=..\dist
OutputBaseFilename=ScribbleSetup
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "contextmenu"; Description: "Add ""Open with Scribble"" to the right-click menu"; GroupDescription: "Windows integration:"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\scribble.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\UICONS-LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\scribble.ico"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\scribble.ico"; Tasks: desktopicon

[Registry]
; files, folders, and the empty background of an open folder
Root: HKA; Subkey: "Software\Classes\*\shell\Scribble"; ValueType: string; ValueData: "Open with Scribble"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\*\shell\Scribble"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\scribble.ico"; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\*\shell\Scribble\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\shell\Scribble"; ValueType: string; ValueData: "Open with Scribble"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\shell\Scribble"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\scribble.ico"; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\shell\Scribble\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Scribble"; ValueType: string; ValueData: "Open with Scribble"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Scribble"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\scribble.ico"; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Scribble\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%V"""; Tasks: contextmenu
; the earlier script installer listed itself here; drop that entry so Scribble isn't listed twice
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\Scribble"; ValueType: none; Flags: deletekey dontcreatekey

[InstallDelete]
Type: files; Name: "{app}\uninstall.ps1"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
