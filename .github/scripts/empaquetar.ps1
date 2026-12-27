# GitHub Actions runs this on Windows and Linux x64. Neo verifies every
# archive and GGA source against the same checksums used for online installs.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $root 'target/portatil'
$packages = Join-Path $out 'paquetes-neo'
$curl = (Get-Command curl -CommandType Application | Select-Object -First 1).Source
$raw = 'https://raw.githubusercontent.com/Gentleman-Programming'
$release = 'https://github.com/Gentleman-Programming'
$exe = if ($IsWindows) { 'neo.exe' } else { 'neo' }
$neo = Join-Path $out $exe

function Save-NeoPackage([string]$Url, [string]$Name, [string]$LicenseHash = '') {
    $dest = Join-Path $packages $Name
    [void](New-Item -ItemType Directory -Path (Split-Path -Parent $dest) -Force)
    & $curl --disable --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --max-redirs 5 --connect-timeout 10 --max-time 120 --max-filesize 33554432 --retry 5 --retry-max-time 60 --output $dest -- $Url
    if ($LASTEXITCODE -ne 0) { throw "No se pudo descargar $Name" }
    if ($LicenseHash -and (Get-FileHash -Algorithm SHA256 -LiteralPath $dest).Hash -ne $LicenseHash) {
        throw "La licencia de $Name cambió."
    }
}

[void](New-Item -ItemType Directory -Path $out)
Copy-Item -LiteralPath (Join-Path $root "target/release/$exe") -Destination $neo
Copy-Item -LiteralPath (Join-Path $root 'docs/LEEME.txt') -Destination $out
$engram = if ($IsWindows) { 'engram_3.9.0_windows_amd64.zip' } else { 'engram_3.9.0_linux_amd64.tar.gz' }
Save-NeoPackage "$release/engram/releases/download/v3.9.0/$engram" $engram
Save-NeoPackage "$raw/engram/v3.9.0/LICENSE" 'LICENSE-engram.txt' '09608597ddda4e5f9033ac407a0d401986d96376c47f6d46789ca38db672dc15'
if ($IsWindows) {
    Get-Content -LiteralPath (Join-Path $root 'windows/neo.ps1') -Raw -Encoding utf8 | Set-Content -LiteralPath (Join-Path $out 'Neo-WSL.ps1') -Encoding utf8BOM -NoNewline
    Copy-Item -LiteralPath (Join-Path $root 'windows/Configurar-Neo.cmd') -Destination $out
    $scriptErrors = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile((Join-Path $out 'Neo-WSL.ps1'), [ref]$null, [ref]$scriptErrors)
    if ($scriptErrors) { throw $scriptErrors[0] }
} else {
    $gentle = 'gentle-ai_5.4.0_linux_amd64.tar.gz'
    Save-NeoPackage "$release/gentle-ai/releases/download/v5.4.0/$gentle" $gentle
    Save-NeoPackage "$raw/gentle-ai/v5.4.0/LICENSE" 'LICENSE-gentle-ai.txt' '2806e215dd306b614fe3211e24186652c7d56c1a57340537fc8f2f6822bc74f5'
    $gga = "$raw/gentleman-guardian-angel/1124c3672f082c56b033c4e23a30e95d0e8cd593"
    foreach ($item in @('LICENSE', 'bin/gga', 'lib/providers.sh', 'lib/cache.sh', 'lib/pr_mode.sh')) {
        Save-NeoPackage "$gga/$item" "guardian-2.10.1/$item"
    }
}

# Use a separate profile. First prove that the packaged release selects its
# own directory, then run the user's actual install path before publishing.
$env:NEO_HOME = Join-Path $env:RUNNER_TEMP 'neo sin conexion'
$plan = & $neo instalar --automatico | Out-String
if ($LASTEXITCODE -ne 0 -or -not $plan.Contains('paquetes-neo') -or $plan.Contains('GitHub por HTTPS')) {
    throw "Neo no encontró los paquetes locales. $plan"
}
if ($IsWindows) {
    & (Join-Path $out 'Configurar-Neo.cmd') --aplicar
} else {
    & $neo instalar --automatico --aplicar
}
if ($LASTEXITCODE -ne 0) { throw 'Falló la instalación desde el ZIP.' }
$state = & $neo automatico | Out-String
if ($LASTEXITCODE -ne 0 -or -not $state.Contains('habilitado') -or -not $state.Contains('Web')) {
    throw "Engram o la web no están listos. $state"
}
Get-FileHash -Algorithm SHA256 -LiteralPath $neo | ForEach-Object { "$($_.Hash.ToLowerInvariant())  $exe" } | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS') -Encoding ascii
