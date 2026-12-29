# Read only. Report the numeric bug check and dump name, never the dump contents.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$filter = @{
    LogName = 'System'
    ProviderName = 'Microsoft-Windows-WER-SystemErrorReporting', 'Microsoft-Windows-Kernel-Power'
    Id = 1001, 41
}
try {
    $events = Get-WinEvent -FilterHashtable $filter -MaxEvents 8
} catch {
    if ($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*') {
        Write-Output 'No hay eventos de reinicio 41 o 1001 de estos proveedores en Sistema.'
        return
    }
    throw
}
foreach ($entry in $events) {
    $date = $entry.TimeCreated.ToString('yyyy-MM-dd HH:mm:ss')
    if ($entry.Id -eq 1001 -and $entry.ProviderName -eq 'Microsoft-Windows-WER-SystemErrorReporting') {
        $code = [regex]::Match([string]$entry.Properties[0].Value, '(?i)0x[0-9a-f]+(?:\s*\([0-9a-fx, ]+\))?').Value
        if (-not $code) { $code = 'sin codigo legible' }
        $file = [regex]::Match([string]$entry.Properties[1].Value, '(?i)(?:[0-9-]+|MEMORY)\.dmp').Value
        Write-Output ('{0}  BugCheck 1001  {1}  {2}' -f $date, $code, $file)
    } elseif ($entry.Id -eq 41 -and $entry.ProviderName -eq 'Microsoft-Windows-Kernel-Power') {
        $number = [uint32]$entry.Properties[0].Value
        $code = if ($number) { '0x{0:X8}' -f $number } else { 'sin codigo registrado' }
        Write-Output ('{0}  Kernel-Power 41  {1}' -f $date, $code)
    }
}
