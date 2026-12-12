# Builds dist\ScribbleSetup.exe: release build, icon, then the setup wizard.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$iscc = "$root\tools\innosetup\ISCC.exe"
if (-not (Test-Path $iscc)) { throw "Inno Setup not found at $iscc (get it from https://jrsoftware.org/isdl.php)" }

Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
} finally { Pop-Location }

New-Item -ItemType Directory -Force "$root\dist" | Out-Null
Remove-Item "$root\dist\scribble.ico", "$root\dist\wizard-*.bmp" -ErrorAction SilentlyContinue
# the app is a windows program, so wait for it explicitly
$art = Start-Process "$root\target\release\scribble.exe" -ArgumentList '--write-installer-art', "`"$root\dist`"" -Wait -PassThru
if ($art.ExitCode -ne 0) { throw "Could not draw the installer pictures" }

$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"(.+)"').Matches[0].Groups[1].Value
& $iscc "/DAppVersion=$version" /Qp "$PSScriptRoot\scribble.iss"
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed" }
Write-Host "Built $root\dist\ScribbleSetup.exe"
