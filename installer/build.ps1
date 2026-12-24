# Builds the installer from the executable. It needs Inno Setup 6 or 7. Use it with "make installer".

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'target\installer'

# Runtime of Microsoft that the window needs, at least the version windows-reactor asks for.
# Address and hash come from the winget package Microsoft.WindowsAppRuntime.2.
$runtimeVersion = '2.7.2'
$runtimeUrl = "https://aka.ms/windowsappsdk/2.7/$runtimeVersion/windowsappruntimeinstall-x64.exe"
$runtimeHash = '868f590fb7c3d714f00de4131b2c2b7108147fe3f52e4c6cb00a343918305f4f'

$compiler = @((Get-Command iscc -ErrorAction SilentlyContinue).Source)
foreach ($folder in "$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles) {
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

& $compiler /Qp "/DVersion=$version" "/DProgram=$program" "/DRuntime=$runtime" "$PSScriptRoot\setup.iss"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Installer: target/installer/windows-cleaner-$version-x64-setup.exe"
