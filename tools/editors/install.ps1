# Copies the release build to bin\, where VS Code uses it (rharbour.path).
# Windows does not overwrite a running program but renames it, so the editor
# may stay open; it takes the new one after "Developer: Reload Window".
$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$source = Join-Path $root "source\rharbour\target\release\rharbour.exe"
$bin = Join-Path $root "bin"
$target = Join-Path $bin "rharbour.exe"

New-Item -ItemType Directory -Force $bin | Out-Null
# Older copies that no program uses any more.
Get-ChildItem $bin -Filter "rharbour-old-*.exe" | Remove-Item -ErrorAction SilentlyContinue
if (Test-Path $target) {
    Rename-Item $target ("rharbour-old-{0:yyyyMMddHHmmss}.exe" -f (Get-Date))
}
Copy-Item $source $target
Write-Host "$target"
& $target --version
