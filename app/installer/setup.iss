; Installer. It is compiled by build.ps1, which passes Version, Program and Runtime. To sign it, also Sign and the
; command called codesign.

#ifndef Version
  #error Run "make installer" instead of compiling this file directly
#endif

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
Source: "{#Runtime}"; DestName: "runtime.exe"; Flags: dontcopy nocompression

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
{ It does nothing if that version or a later one is already there. }
procedure InstallRuntime;
var
  Code: Integer;
begin
  WizardForm.StatusLabel.Caption := CustomMessage('InstallingRuntime');
  ExtractTemporaryFile('runtime.exe');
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
