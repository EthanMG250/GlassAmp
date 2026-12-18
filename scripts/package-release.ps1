<#
 Builds (unless -SkipBuild) and packages a release into ./dist:
   GlassAmp-<tag>-windows-x64.zip   (exe + README + LICENSE + CHANGELOG + branding images)
   GlassAmp-<tag>-windows-x64.exe   (standalone)
   SHA256SUMS.txt
 Usage:  ./scripts/package-release.ps1 -Tag v1.0
#>
param(
  [string]$Tag = "v1.0",
  [switch]$SkipBuild
)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path -Parent $PSScriptRoot)

if (-not $SkipBuild) {
  cargo build --release
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}
$exe = "target\release\glassamp.exe"
if (-not (Test-Path $exe)) { throw "$exe not found. Run cargo build --release first." }

$name  = "GlassAmp-$Tag-windows-x64"
$stage = Join-Path "dist" $name
Remove-Item "dist" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item $exe (Join-Path $stage "GlassAmp.exe")
Copy-Item README.md, LICENSE, CHANGELOG.md $stage
New-Item -ItemType Directory -Force (Join-Path $stage "assets") | Out-Null
Copy-Item "assets\branding" (Join-Path $stage "assets") -Recurse

Compress-Archive -Path (Join-Path $stage "*") -DestinationPath "dist\$name.zip" -Force
Copy-Item $exe "dist\$name.exe"
Remove-Item $stage -Recurse -Force

Get-ChildItem dist -File | ForEach-Object {
  $h = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
  "$h  $($_.Name)"
} | Set-Content "dist\SHA256SUMS.txt" -Encoding ascii

Write-Host "Done:" -ForegroundColor Green
Get-ChildItem dist | Format-Table Name, Length
