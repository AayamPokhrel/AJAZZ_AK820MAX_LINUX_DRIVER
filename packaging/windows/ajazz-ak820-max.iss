#ifndef ProductVersion
  #define ProductVersion "2.3.0"
#endif
#ifndef TargetArch
  #define TargetArch "x64"
#endif

[Setup]
AppId={{7E8A3D91-2B4C-4F19-A92E-6F1C84B20A82}
AppName=Ajazz AK820 Max RGB Studio
AppVersion={#ProductVersion}
AppPublisher=Aayam Pokhrel
DefaultDirName={localappdata}\Programs\AjazzAK820Max
DefaultGroupName=Ajazz AK820 Max
PrivilegesRequired=lowest
#if TargetArch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
SourceDir=..\..
SetupIconFile=assets\icons\ajazz-ak820-max.ico
OutputDir={#DistDir}
OutputBaseFilename=AjazzAK820Max-{#ProductVersion}-{#TargetArch}-setup
LicenseFile=LICENSE-MIT
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
ChangesEnvironment=yes
UninstallDisplayIcon={app}\ak820-gui.exe

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "startup"; Description: "Start the background daemon (ak820d) when I sign in"; Flags: unchecked
Name: "path"; Description: "Add command-line tools (ak820ctl, ak820d) to my user PATH"

[Files]
Source: "{#BuildDir}\ak820-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\ak820ctl.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\ak820d.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE-MIT"; DestDir: "{app}\licenses"
Source: "LICENSE-APACHE"; DestDir: "{app}\licenses"
Source: "README.md"; DestDir: "{app}"

[Icons]
Name: "{group}\Ajazz AK820 Max RGB Studio"; Filename: "{app}\ak820-gui.exe"
Name: "{autodesktop}\Ajazz AK820 Max RGB Studio"; Filename: "{app}\ak820-gui.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AjazzAK820MaxDaemon"; ValueData: """{app}\ak820d.exe"""; Flags: uninsdeletevalue; Tasks: startup
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "AjazzAK820MaxDaemon"; Flags: deletevalue; Tasks: not startup; Check: InstalledStartup

[Run]
Filename: "{app}\ak820-gui.exe"; Description: "Open Ajazz AK820 Max RGB Studio"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\ak820ctl.exe"; Parameters: "daemon shutdown"; Flags: runhidden waituntilterminated; RunOnceId: "StopDaemon"

[Code]
function InstalledStartup: Boolean;
var
  Value: String;
begin
  Result := RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'AjazzAK820MaxDaemon', Value)
    and (CompareText(Value, ExpandConstant('"{app}\ak820d.exe"')) = 0);
end;

function WithoutAppPath(Value: String; var Found: Boolean): String;
var
  Part: String;
  Cut: Integer;
  First: Boolean;
begin
  Result := '';
  Found := False;
  First := True;
  Value := Value + ';';
  while Value <> '' do begin
    Cut := Pos(';', Value);
    Part := Copy(Value, 1, Cut - 1);
    Delete(Value, 1, Cut);
    if CompareText(RemoveBackslashUnlessRoot(RemoveQuotes(Trim(Part))), ExpandConstant('{app}')) = 0 then
      Found := True
    else begin
      if not First then Result := Result + ';';
      Result := Result + Part;
      First := False;
    end;
  end;
end;

procedure RemoveInstalledPath;
var
  Value: String;
  Added: Cardinal;
  Found: Boolean;
begin
  if not RegQueryDWordValue(HKCU, 'Software\AjazzAK820Max\Installer', 'AddedPath', Added) then Exit;
  if RegQueryStringValue(HKCU, 'Environment', 'Path', Value) then begin
    Value := WithoutAppPath(Value, Found);
    if Found then begin
      if (Added = 2) and (Value = '') then
        RegDeleteValue(HKCU, 'Environment', 'Path')
      else
        RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Value);
    end;
  end;
  RegDeleteValue(HKCU, 'Software\AjazzAK820Max\Installer', 'AddedPath');
  RegDeleteKeyIfEmpty(HKCU, 'Software\AjazzAK820Max\Installer');
  RegDeleteKeyIfEmpty(HKCU, 'Software\AjazzAK820Max');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Value, Unused: String;
  Added: Cardinal;
  Found: Boolean;
begin
  if CurStep <> ssPostInstall then Exit;
  if WizardIsTaskSelected('path') then begin
    Added := 1;
    if not RegQueryStringValue(HKCU, 'Environment', 'Path', Value) then begin
      if RegValueExists(HKCU, 'Environment', 'Path') then Exit;
      Added := 2;
    end;
    Unused := WithoutAppPath(Value, Found);
    if not Found then begin
      if Value <> '' then Value := Value + ';';
      if RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Value + ExpandConstant('{app}')) then
        RegWriteDWordValue(HKCU, 'Software\AjazzAK820Max\Installer', 'AddedPath', Added);
    end;
  end else
    RemoveInstalledPath;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then RemoveInstalledPath;
end;
