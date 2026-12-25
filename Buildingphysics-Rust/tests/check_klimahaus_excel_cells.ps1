# Run the cell lookup without Excel. Only a read may be retried.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$problems=$null
$tree=[System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path "$PSScriptRoot/../KlimaHaus-Projekt.ps1"),[ref]$null,[ref]$problems)
if ($problems.Count) {throw $problems[0]}
$def=$tree.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Get-ProjectCell'},$false)
. ([scriptblock]::Create($def.Extent.Text))
$target=[pscustomobject]@{FullName='F2.xlsm'}
$book=[pscustomobject]@{FullName=$target.FullName; Worksheets=[pscustomobject]@{}}
$excel=[pscustomobject]@{ActiveWorkbook=$book;Ready=$true}
$script:attempts=0
$script:page=[pscustomobject]@{}
$script:page|Add-Member -MemberType ScriptMethod -Name Range -Value {
    param($addr)
    if ($addr -eq 'G7') {return $null}
    return [pscustomobject]@{Value2=$addr}
}
$book.Worksheets|Add-Member -MemberType ScriptMethod -Name Item -Value {
    param($tab)
    $script:attempts++
    if ($tab -ne 'Boden' -or $script:attempts -eq 1){return $null}
    return $script:page
}
if ((Get-ProjectCell 'Boden!G6').Value2 -ne 'G6' -or $script:attempts -ne 2){throw 'retry'}
foreach ($key in 'Boden!G7','Unbekannt!C5') {
    $msg=''
    try { [void](Get-ProjectCell $key) } catch { $msg=$_.Exception.Message }
    if (!$msg.Contains($key)) {throw "Address missing - $key"}
}
$script:attempts=0
$excel.ActiveWorkbook=[pscustomobject]@{FullName='Different.xlsm'}
$msg=''
try {[void](Get-ProjectCell 'Boden!G6')} catch {$msg=$_.Exception.Message}
if (!$msg.Contains('Boden!G6') -or $script:attempts -ne 1) {throw 'Other project'}
Write-Output 'BP-EXCEL-CELL-LOOKUP OK'
