# Uploads the installer of the current code to GitHub, as a draft. Use it with "make release". It needs gh, signed in.
#
# A version is published when its tag exists. If the application has changed since then, it raises the last number of
# the version first. To raise another one, change it by hand before.

$ErrorActionPreference = 'Stop'
$repository = Split-Path (Split-Path $PSScriptRoot)
Set-Location $repository

function Stop-Release($message) {
    Write-Host $message
    exit 1
}

function Assert-Done($action) {
    if ($LASTEXITCODE -ne 0) { Stop-Release "Not uploaded: $action failed." }
}

function Test-Published($version) {
    $tag = git ls-remote --tags origin "refs/tags/v$version"
    Assert-Done 'reading the tags of GitHub'
    [bool]$tag
}

function Get-Version {
    $manifest = [IO.File]::ReadAllText("$repository\app\Cargo.toml")
    $version = [regex]::Match($manifest, '(?ms)^\[package\].*?^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
    if (-not $version) { Stop-Release 'The version is not in app/Cargo.toml, or is not like 1.2.3.' }
    $version
}

$versioned = 'app/Cargo.toml', 'app/crates/core/Cargo.toml', 'app/crates/i18n/Cargo.toml',
    'app/crates/windows/Cargo.toml', 'app/Cargo.lock', 'docs/CONTEXT.md'

function Set-Version($old, $new) {
    $old = [regex]::Escape($old)
    foreach ($file in $versioned) {
        $pattern = switch -Wildcard ($file) {
            # Other packages may have the same version.
            '*.lock' { '(?<=name = "(?:limpiador-windows|cleaner-core|cleaner-i18n|cleaner-windows)"\r?\nversion = ")' + $old }
            '*.toml' { '(?m)(?<=^version = ")' + $old + '(?=")' }
            '*.md' { '(?<=Versi.n )' + $old + '(?=, licencia)' }
        }
        $path = Join-Path $repository $file
        $text = [IO.File]::ReadAllText($path)
        # Without a BOM, as they are.
        [IO.File]::WriteAllText($path, [regex]::Replace($text, $pattern, $new))
    }
}

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    Stop-Release 'gh is missing. Install it with: winget install GitHub.cli'
}
if ((git branch --show-current) -ne 'master') { Stop-Release 'Switch to master first.' }
if (git status --porcelain --untracked-files=no) {
    Stop-Release 'There are changes without a commit. The installer must match the code on GitHub.'
}
git fetch --quiet --tags origin
Assert-Done 'git fetch'
git merge-base --is-ancestor origin/master HEAD
if ($LASTEXITCODE -ne 0) { Stop-Release 'GitHub has commits that are not here. Run git pull first.' }

$version = Get-Version
$previous = $null
if (Test-Published $version) {
    # What the installer is made of.
    git diff --quiet "v$version" HEAD -- app LICENSE
    if ($LASTEXITCODE -eq 0) {
        Write-Host "Nothing to upload: $version is already published and the application has not changed."
        exit 0
    }
    if ($LASTEXITCODE -ne 1) { Stop-Release "Not uploaded: the code of v$version could not be compared." }
    $previous = $version
    do {
        $numbers = $version.Split('.')
        $version = '{0}.{1}.{2}' -f $numbers[0], $numbers[1], ([int]$numbers[2] + 1)
    } while (Test-Published $version)
    Write-Host "$previous is already published and the application has changed. New version: $version"
} else {
    Write-Host "$version is not published: the version does not need to change."
}

# Before anything changes, so that a problem with gh leaves everything as it was.
$releases = gh release list --limit 1000 --json 'tagName,isDraft' | Out-String
Assert-Done 'reading the releases of GitHub'
$tag = "v$version"
$draft = $releases | ConvertFrom-Json | ForEach-Object { $_ } | Where-Object tagName -eq $tag

$built = $false
try {
    if ($previous) { Set-Version $previous $version }
    make installer
    $built = $LASTEXITCODE -eq 0
} finally {
    # They had no changes: it was checked at the beginning.
    if ($previous -and -not $built) { git checkout --quiet -- $versioned }
}
if (-not $built) { Stop-Release 'Not uploaded: the installer could not be built.' }
$installer = "app/target/installer/windows-cleaner-$version-x64-setup.exe"
if (-not (Test-Path $installer)) { Stop-Release "Not uploaded: $installer is missing." }

if ($previous) {
    git commit --quiet -m "Version $version" -- $versioned
    Assert-Done 'git commit'
}
git push --quiet origin master
Assert-Done 'git push'

# The tag is created when it is published, on this commit even if master has moved on.
$commit = git rev-parse HEAD
if ($draft) {
    gh release upload $tag $installer --clobber
    Assert-Done 'gh release upload'
    gh release edit $tag --target $commit
    Assert-Done 'gh release edit'
} else {
    gh release create $tag $installer --target $commit --title "Windows Cleaner $version" --generate-notes --draft
    Assert-Done 'gh release create'
}
Write-Host "Uploaded as a draft: $version. To publish it: gh release edit $tag --draft=false"
