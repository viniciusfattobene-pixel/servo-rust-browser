; Servo Rust Browser Windows installer (Inno Setup 7)
; Build the Rust executable first. No network download or updater runs at install time.
#define AppName "Servo Rust Browser"
#define AppVersion "0.1.1"
#define AppExe "servo-rust-browser.exe"
#ifndef BuildDir
  #define BuildDir "..\target\release"
#endif

[Setup]
AppId={{DBC65DB5-AAA8-4698-8570-51140C033299}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Vinicius Fattobene
AppPublisherURL=https://github.com/viniciusfattobene-pixel/servo-rust-browser
AppSupportURL=https://github.com/viniciusfattobene-pixel/servo-rust-browser/issues
DefaultDirName={localappdata}\Programs\Servo Rust Browser
DefaultGroupName={#AppName}
PrivilegesRequired=lowest
SetupArchitecture=x64
OutputDir=..\dist
OutputBaseFilename=ServoRustBrowser-Setup-{#AppVersion}-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#AppExe}
LicenseFile=..\LICENSE

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na área de trabalho"; GroupDescription: "Atalhos:"; Flags: unchecked

[Files]
Source: "{#BuildDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\*.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon
