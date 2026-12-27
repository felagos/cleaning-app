; Installer. It is compiled by build.ps1, which passes Version and Program. To sign it, also Sign and the
; command called codesign.

#ifndef Version
  #error Run "make installer" instead of compiling this file directly
#endif

; The window needs this component of Microsoft. It is downloaded from Microsoft, and only where it is missing: with the
; GPL it cannot be distributed together with the application. Address and hash come from the winget package
; Microsoft.WindowsAppRuntime.2.
#define RuntimeUrl "https://aka.ms/windowsappsdk/2.7/2.7.2/windowsappruntimeinstall-x64.exe"
#define RuntimeHash "868f590fb7c3d714f00de4131b2c2b7108147fe3f52e4c6cb00a343918305f4f"
; The least that windows-reactor accepts, in its bootstrap.rs: 2.6.4, with 16 bits for each number.
#define RuntimeNeeded "$0002000600040000"

[Setup]
; It identifies the application on each machine: changing it would install a second copy.
AppId={{6E0C3C0B-6A0C-4B53-9C1E-5B0C1B7A9D42}
AppName={cm:AppName}
AppVersion={#Version}
AppPublisher=Felipe Lagos
AppCopyright=Copyright (C) 2026 Felipe Lagos
AppVerName={cm:AppName} {#Version}
UninstallDisplayName={cm:AppName}
UninstallDisplayIcon={app}\limpiador-windows.exe
VersionInfoVersion={#Version}
; The application asks for permission for its own file, so only an administrator may replace it.
PrivilegesRequired=admin
DefaultDirName={autopf}\WindowsCleaner
DisableDirPage=yes
DisableProgramGroupPage=yes
; It uses functions that first appeared in Windows 11.
MinVersion=10.0.22000
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
OutputDir=..\target\installer
OutputBaseFilename=windows-cleaner-{#Version}-x64-setup
SetupIconFile=..\assets\icon.ico
WizardSmallImageFile=..\assets\installer-58.png,..\assets\installer-87.png,..\assets\installer-116.png,..\assets\installer-145.png
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
#ifdef Sign
; The installer and the uninstaller. The application is signed by its line in [Files].
SignTool=codesign
SignedUninstaller=yes
  #define SignFlag " sign"
#else
  #define SignFlag ""
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.AppName=Windows Cleaner
es.AppName=Limpiador de Windows
en.RuntimeMemo=Windows App Runtime, by Microsoft%n%nThe application needs it and this PC does not have it.%nIt will be downloaded from Microsoft (about 125 MB).%n%nBy continuing you accept its terms, which are at:%nnuget.org/packages/Microsoft.WindowsAppSDK/2.7.2/License%n%nAccording to them, it may send data to Microsoft.%nWindows Cleaner does not send any data.
es.RuntimeMemo=Windows App Runtime, de Microsoft%n%nLa aplicación lo necesita y este equipo no lo tiene.%nSe descargará de Microsoft (unos 125 MB).%n%nAl continuar aceptas sus condiciones, que están en:%nnuget.org/packages/Microsoft.WindowsAppSDK/2.7.2/License%n%nSegún ellas, puede enviar datos a Microsoft.%nLimpiador de Windows no envía ningún dato.
en.DownloadTitle=Downloading Windows App Runtime
es.DownloadTitle=Descargando Windows App Runtime
en.DownloadText=It comes from Microsoft and takes about 125 MB.
es.DownloadText=Viene de Microsoft y ocupa unos 125 MB.
en.DownloadFailed=Windows App Runtime could not be downloaded. The application will be installed, but it needs it to open. When you open it, it will offer to download it.
es.DownloadFailed=No se ha podido descargar Windows App Runtime. La aplicación se instalará, pero lo necesita para abrirse. Al abrirla, te ofrecerá descargarlo.
en.InstallingRuntime=Installing Windows App Runtime, by Microsoft...
es.InstallingRuntime=Instalando Windows App Runtime, de Microsoft...
en.RuntimeFailed=Windows App Runtime could not be installed (code %1). The application needs it. When you open it, it will offer to download it.
es.RuntimeFailed=No se ha podido instalar Windows App Runtime (código %1). La aplicación lo necesita. Al abrirla, te ofrecerá descargarlo.
en.BeforeUninstall=The changes you made with this application will stay in Windows after you uninstall it.%n%nTo undo them, open History before uninstalling. If you install it again, the history will still be there.%n%nUninstall now?
es.BeforeUninstall=Los cambios que hiciste con esta aplicación seguirán en Windows después de desinstalarla.%n%nPara deshacerlos, abre Historial antes de desinstalar. Si la vuelves a instalar, el historial seguirá ahí.%n%n¿Desinstalar ahora?

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Program}"; DestDir: "{app}"; Flags: ignoreversion{#SignFlag}
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; The name depends on the language: installing in another one must not leave two.
Type: files; Name: "{autoprograms}\Windows Cleaner.lnk"
Type: files; Name: "{autoprograms}\Limpiador de Windows.lnk"
Type: files; Name: "{autodesktop}\Windows Cleaner.lnk"
Type: files; Name: "{autodesktop}\Limpiador de Windows.lnk"

[Icons]
Name: "{autoprograms}\{cm:AppName}"; Filename: "{app}\limpiador-windows.exe"
Name: "{autodesktop}\{cm:AppName}"; Filename: "{app}\limpiador-windows.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\limpiador-windows.exe"; Description: "{cm:LaunchProgram,{cm:AppName}}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[Code]
var
  DownloadPage: TDownloadWizardPage;
  RuntimeMissing, RuntimeDownloaded: Boolean;

{ User, LifetimeArtifact and Id are pointers: the installer is a program of 32 bits. }
function TryCreatePackageDependency(User: Cardinal; Family: String; MinVersion: Int64; Architectures, LifetimeKind: Integer;
  LifetimeArtifact: Cardinal; Options: Integer; var Id: Cardinal): Integer;
  external 'TryCreatePackageDependency@kernelbase.dll stdcall delayload';

{ The same question the application asks when it opens. In case of doubt, it is missing: installing it again does no harm. }
function IsRuntimeMissing: Boolean;
var
  Id: Cardinal;
begin
  try
    Id := 0;
    { x64 and neutral packages, while this process lasts. }
    Result := TryCreatePackageDependency(0, 'Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe', StrToInt64('{#RuntimeNeeded}'),
      5, 0, 0, 0, Id) <> 0;
  except
    Log(GetExceptionMessage);
    Result := True;
  end;
  if Result then
    Log('Windows App Runtime: missing')
  else
    Log('Windows App Runtime: present');
end;

procedure InitializeWizard;
begin
  RuntimeMissing := IsRuntimeMissing;
  DownloadPage := CreateDownloadPage(CustomMessage('DownloadTitle'), CustomMessage('DownloadText'), nil);
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo,
  MemoTasksInfo: String): String;
begin
  Result := MemoTasksInfo;
  if RuntimeMissing then
  begin
    if Result <> '' then
      Result := Result + NewLine + NewLine;
    Result := Result + CustomMessage('RuntimeMemo');
  end;
end;

{ Before installing, so that it can be cancelled. Without it, the application is installed all the same. }
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID <> wpReady) or not RuntimeMissing then
    Exit;
  DownloadPage.Clear;
  DownloadPage.Add('{#RuntimeUrl}', 'runtime.exe', '{#RuntimeHash}');
  DownloadPage.Show;
  try
    try
      { It fails if the hash is not the expected one. }
      DownloadPage.Download;
      RuntimeDownloaded := True;
    except
      Log(GetExceptionMessage);
      if DownloadPage.AbortedByUser then
        Result := False
      else
        SuppressibleMsgBox(CustomMessage('DownloadFailed'), mbError, MB_OK, IDOK);
    end;
  finally
    DownloadPage.Hide;
  end;
end;

procedure InstallRuntime;
var
  Code: Integer;
begin
  if not RuntimeDownloaded then
    Exit;
  WizardForm.StatusLabel.Caption := CustomMessage('InstallingRuntime');
  if not Exec(ExpandConstant('{tmp}\runtime.exe'), '--quiet', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
  begin
    Log(Format('Windows App Runtime: %d', [Code]));
    SuppressibleMsgBox(FmtMessage(CustomMessage('RuntimeFailed'), [IntToStr(Code)]), mbError, MB_OK, IDOK);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    InstallRuntime;
end;

{ Only if there is something to undo. The history is kept on purpose. }
function InitializeUninstall: Boolean;
begin
  Result := not RegKeyExists(HKLM64, 'SOFTWARE\LimpiadorWindows\Historial')
    or (SuppressibleMsgBox(CustomMessage('BeforeUninstall'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDYES) = IDYES);
end;
