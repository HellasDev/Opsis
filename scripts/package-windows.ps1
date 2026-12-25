[CmdletBinding()]
param(
    [string]$BinaryPath = 'target\release\opsis.exe',
    [string]$OutputDirectory = 'dist'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$binary = (Resolve-Path -LiteralPath $BinaryPath).Path
$version = (Select-String -LiteralPath (Join-Path $root 'Cargo.toml') -Pattern '^version = "([^"]+)"$').Matches[0].Groups[1].Value
$name = "opsis-v$version-x86_64-pc-windows-msvc"
$output = Join-Path $root $OutputDirectory
New-Item -ItemType Directory -Force -Path $output | Out-Null

$stage = Join-Path $env:TEMP ("opsis-package-$([guid]::NewGuid().ToString('N'))")
New-Item -ItemType Directory -Force -Path $stage | Out-Null
try {
    Copy-Item -LiteralPath $binary -Destination (Join-Path $stage 'opsis.exe')
    Copy-Item -LiteralPath (Join-Path $root 'README.md') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE-MIT') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE-APACHE') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $root 'scripts\install-windows.ps1') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $root 'scripts\Install.cmd') -Destination $stage

    $standalone = Join-Path $output "$name.exe"
    $archive = Join-Path $output "$name.zip"
    Copy-Item -LiteralPath $binary -Destination $standalone -Force
    if (Test-Path -LiteralPath $archive) { Remove-Item -LiteralPath $archive -Force }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -CompressionLevel Optimal
    Write-Host "Packaged $standalone"
    Write-Host "Packaged $archive"
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
