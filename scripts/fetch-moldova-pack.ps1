# Downloads the published Moldova pack into a folder and checks every file against
# web/app/packs/moldova.json (byte length and SHA-256). Point the server at the
# folder with PINPOINT_PACK_DIR, and the basemap and the search index are then
# served from this server's disk, so no tile request goes to the release host.
#
#   pwsh scripts/fetch-moldova-pack.ps1 -Dir C:\pinpoint\packs

param(
  [Parameter(Mandatory = $true)][string]$Dir,
  [string]$Base = "https://github.com/Prince-of-Nothing/Pinpoint/releases/download/data-moldova-20261116"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$manifest = Get-Content -Raw -Path (Join-Path $root "web/app/packs/moldova.json") | ConvertFrom-Json
New-Item -ItemType Directory -Force -Path $Dir | Out-Null

foreach ($file in $manifest.files) {
  $target = Join-Path $Dir $file.name
  $have = $false
  if (Test-Path $target) {
    $have = ((Get-Item $target).Length -eq [int64]$file.bytes) -and
      ((Get-FileHash $target -Algorithm SHA256).Hash.ToLower() -eq $file.sha256)
  }
  if (-not $have) {
    $part = "$target.part"
    Invoke-WebRequest -Uri "$Base/$($file.name)" -OutFile $part
    if ((Get-Item $part).Length -ne [int64]$file.bytes) {
      Remove-Item $part
      throw "$($file.name): size does not match the manifest"
    }
    if ((Get-FileHash $part -Algorithm SHA256).Hash.ToLower() -ne $file.sha256) {
      Remove-Item $part
      throw "$($file.name): SHA-256 does not match the manifest"
    }
    Move-Item -Force $part $target
  }
  Write-Output "ok  $($file.name)"
}

Write-Output "Pack ready in $Dir. Set PINPOINT_PACK_DIR to this folder for the server."
