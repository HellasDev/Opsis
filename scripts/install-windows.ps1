[CmdletBinding()]
param(
    [string]$BinaryPath = (Join-Path $PSScriptRoot 'opsis.exe'),
    [string]$InstallDirectory = (Join-Path $env:LOCALAPPDATA 'Programs\Opsis'),
    [string]$StartMenuDirectory = (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Opsis')
)

$ErrorActionPreference = 'Stop'
$source = (Resolve-Path -LiteralPath $BinaryPath).Path
if ([IO.Path]::GetExtension($source) -ne '.exe') {
    throw "Expected the Opsis Windows executable: $source"
}

New-Item -ItemType Directory -Force -Path $InstallDirectory | Out-Null
New-Item -ItemType Directory -Force -Path $StartMenuDirectory | Out-Null

$target = Join-Path $InstallDirectory 'opsis.exe'
if (-not [string]::Equals($source, $target, [StringComparison]::OrdinalIgnoreCase)) {
    Copy-Item -LiteralPath $source -Destination $target -Force
}

$shortcutPath = Join-Path $StartMenuDirectory 'Opsis.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $target
$shortcut.WorkingDirectory = $InstallDirectory
$shortcut.Description = 'Opsis terminal host inspection'
$shortcut.IconLocation = "$target,0"
$shortcut.Save()

Write-Host "Installed Opsis to $target"
Write-Host "Created Start Menu shortcut: $shortcutPath"
