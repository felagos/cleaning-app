# Builds the installer from the executable. It needs Inno Setup 6 or 7. Use it with "make installer", or with
# "make install" to install the application too.
#
# With the thumbprint of a certificate in SIGN_THUMBPRINT, it signs the application, the uninstaller and the installer.
# That needs signtool, of the Windows SDK, in its usual folder or in PATH.

param([switch]$Install)

$ErrorActionPreference = 'Stop'

# Some versions of make are of 32 bits and open a PowerShell of 32 bits, where ProgramFiles is the folder of those
# programs and Get-Process does not say the path of the others.
$programFiles = $env:ProgramW6432

# Its file cannot be replaced while it is in use. Copies opened from other folders do not matter.
$installed = Join-Path $programFiles 'WindowsCleaner\limpiador-windows.exe'
$open = Get-CimInstance Win32_Process -Filter "Name='limpiador-windows.exe'" | Where-Object ExecutablePath -eq $installed
if ($Install -and $open) {
    Write-Host 'The installed application is open. Close it and try again.'
    exit 1
}
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'target\installer'

# Runtime of Microsoft that the window needs, at least the version windows-reactor asks for.
# Address and hash come from the winget package Microsoft.WindowsAppRuntime.2.
$runtimeVersion = '2.7.2'
$runtimeUrl = "https://aka.ms/windowsappsdk/2.7/$runtimeVersion/windowsappruntimeinstall-x64.exe"
$runtimeHash = '868f590fb7c3d714f00de4131b2c2b7108147fe3f52e4c6cb00a343918305f4f'

$compiler = @((Get-Command iscc -ErrorAction SilentlyContinue).Source)
foreach ($folder in "$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $programFiles) {
    foreach ($version in 7, 6) { $compiler += "$folder\Inno Setup $version\ISCC.exe" }
}
$compiler = $compiler | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $compiler) {
    Write-Host 'Inno Setup is missing. Install it with: winget install JRSoftware.InnoSetup'
    exit 1
}

$program = Join-Path $root 'target\release\limpiador-windows.exe'
$version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?ms)^\[package\].*?^version = "([^"]+)"').Groups[1].Value
if (-not $version) { throw 'The version is not in Cargo.toml' }

$signing = @()
if ($env:SIGN_THUMBPRINT) {
    $thumbprint = $env:SIGN_THUMBPRINT -replace '\s'
    if ($thumbprint -notmatch '^[0-9a-fA-F]{40}$') {
        Write-Host 'SIGN_THUMBPRINT is not a thumbprint: it must have 40 hexadecimal digits.'
        exit 1
    }
    if (-not (Test-Path "Cert:\CurrentUser\My\$thumbprint")) {
        Write-Host 'The certificate of SIGN_THUMBPRINT is not available. If it is in the cloud, sign in to its application first.'
        exit 1
    }
    $signtool = (Get-Command signtool.exe -ErrorAction SilentlyContinue).Source
    if (-not $signtool) {
        $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" -ErrorAction SilentlyContinue |
            Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1 -ExpandProperty FullName
    }
    if (-not $signtool) {
        Write-Host 'signtool is missing. Install the Windows SDK, with its signing tools.'
        exit 1
    }
    # Inno Setup replaces $q with a quote and $f with the file. The time stamp keeps the signature valid after the
    # certificate expires.
    $signing = '/DSign', ('/Scodesign=$q' + $signtool + '$q sign /sha1 ' + $thumbprint +
        ' /fd SHA256 /tr http://time.certum.pl /td SHA256 $f')
}

function Test-Runtime($path) {
    (Test-Path $path) -and (Get-FileHash $path -Algorithm SHA256).Hash -eq $runtimeHash
}

New-Item -ItemType Directory -Force $out | Out-Null
$runtime = Join-Path $out "windowsappruntime-$runtimeVersion-x64.exe"
if (-not (Test-Runtime $runtime)) {
    Write-Host "Downloading Windows App Runtime $runtimeVersion"
    Invoke-WebRequest $runtimeUrl -OutFile "$runtime.tmp" -UseBasicParsing
    if (-not (Test-Runtime "$runtime.tmp")) {
        Remove-Item "$runtime.tmp"
        throw 'The downloaded Windows App Runtime is not the expected file'
    }
    Move-Item "$runtime.tmp" $runtime -Force
}

if ($signing) {
    # Inno Setup signs the file it is given. With a copy, that of cargo stays unsigned for the next build.
    $copy = Join-Path $out 'signed'
    New-Item -ItemType Directory -Force $copy | Out-Null
    Copy-Item $program $copy -Force
    $program = Join-Path $copy 'limpiador-windows.exe'
}

& $compiler /Q @signing "/DVersion=$version" "/DProgram=$program" "/DRuntime=$runtime" "$PSScriptRoot\setup.iss"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Installer: app/target/installer/windows-cleaner-$version-x64-setup.exe"
if (-not $signing) { Write-Host 'It is not signed: SIGN_THUMBPRINT is not set.' }

if ($Install) {
    Write-Host 'Installing. Accept the administrator permission when Windows asks.'
    try {
        # No questions, but the progress is shown. Installing over a previous version updates it.
        $setup = Start-Process "$out\windows-cleaner-$version-x64-setup.exe" '/SILENT /NORESTART' -PassThru -Wait
    } catch {
        Write-Host "Not installed: $($_.Exception.Message)"
        exit 1
    }
    if ($setup.ExitCode -ne 0) {
        Write-Host "Not installed. The installer ended with code $($setup.ExitCode)."
        exit $setup.ExitCode
    }
    Write-Host "Installed: $installed"
}
