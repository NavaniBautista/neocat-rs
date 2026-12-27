# Abre el mismo Neo de Linux desde PowerShell. No cambia el perfil ni requiere administrador.
$ErrorActionPreference = 'Stop'
$wsl = Join-Path $env:SystemRoot 'System32\wsl.exe'
if (-not (Test-Path -LiteralPath $wsl -PathType Leaf)) {
    throw 'Necesitas WSL con una distribución de Linux para usar este lanzador.'
}
$linuxHome = & $wsl --exec /usr/bin/printenv HOME
if ($LASTEXITCODE -ne 0 -or -not $linuxHome -or -not $linuxHome.StartsWith('/')) {
    throw 'No pude abrir tu distribución predeterminada de WSL.'
}
foreach ($program in @("$linuxHome/.local/bin/neo", "$linuxHome/.cargo/bin/neo")) {
    & $wsl --exec /usr/bin/test -x $program
    if ($LASTEXITCODE -eq 0) {
        & $wsl --exec $program @args
        exit $LASTEXITCODE
    }
}
throw 'Instala Neo en tu distribución de WSL con cargo install --locked --path .'
