# Instala la última versión de Tinta en Windows sin clonar el repositorio:
#   irm https://raw.githubusercontent.com/Jmezas/notepad/HEAD/install.ps1 | iex
$ErrorActionPreference = 'Stop'

$repo = if ($env:TINTA_REPO) { $env:TINTA_REPO } else { 'Jmezas/notepad' }
$setup = Join-Path $env:TEMP 'Tinta-windows-setup.exe'

Write-Host 'Descargando Tinta para Windows...'
Invoke-WebRequest "https://github.com/$repo/releases/latest/download/Tinta-windows-setup.exe" -OutFile $setup
Start-Process $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
Remove-Item $setup
Write-Host 'Listo: Tinta está en el menú Inicio.'
