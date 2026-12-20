#requires -Version 5.1
# Exercise only the isolated number conversion from the two in-tree adapters.
# No workbook, installed program, Excel COM object or third-party code is used.
[CmdletBinding()]
param([string[]]$Plans=@())
Set-StrictMode -Version Latest
$ErrorActionPreference="Stop"

function Get-PlanConverter([string]$File) {
    $tokens=$null
    $errors=$null
    $path=Join-Path (Split-Path -Parent $PSScriptRoot) $File
    $tree=[Management.Automation.Language.Parser]::ParseFile($path,[ref]$tokens,[ref]$errors)
    if ($errors.Count) {throw $errors[0]}
    $definition=@($tree.FindAll({
        param($item)
        $item -is [Management.Automation.Language.FunctionDefinitionAst] -and
            $item.Name -ceq "Get-KlimaHausPlanNumber"
    },$false))
    if ($definition.Count -ne 1) {throw "Converter $File"}
    return $definition[0].Body.GetScriptBlock()
}

function Test-PlanNumbers($Document,[scriptblock]$Convert) {
    $count=0
    foreach ($item in $Document.Eingaben.PSObject.Properties) {
        if ($null -eq $item.Value -or $item.Value -is [string] -or $item.Value -is [bool]) {continue}
        $key=$item.Name
        $result=& $Convert $Document $key $item.Value
        if ($result -isnot [double] -or
            [BitConverter]::DoubleToInt64Bits($result).ToString("X16") -cne $Document.Zahlen64.PSObject.Properties[$key].Value) {
            throw "Double $key"
        }
        $count++
    }
    if ($count -ne @($Document.Zahlen64.PSObject.Properties).Count -or $count -eq 0) {throw "Field count"}
    return $count
}

$sample='{"Eingaben":{"A!B1":1.9999999999999998,"A!B2":-0.25,"A!B3":28.400000000000002,"A!B4":31.090400000000006,"A!B5":95.32959999999999,"A!B6":0.0,"A!B7":12.965399999999999,"A!B8":-2.5e-33,"A!B9":false,"A!B10":"2","A!B11":null},"Zahlen64":{"A!B1":"3FFFFFFFFFFFFFFF","A!B2":"BFD0000000000000","A!B3":"403C666666666667","A!B4":"403F172474538EF5","A!B5":"4057D5182A9930BD","A!B6":"0000000000000000","A!B7":"4029EE48E8A71DE6","A!B8":"B929F623D5A8A733"}}'
$reader=Get-PlanConverter "KlimaHaus-Projekt.ps1"
$copy=Get-PlanConverter "KlimaHaus-Statik.ps1"
if ($reader.ToString() -cne $copy.ToString()) {throw "Adapters differ"}
foreach ($convert in @($reader,$copy)) {
    $doc=$sample | ConvertFrom-Json
    if ((Test-PlanNumbers $doc $convert) -ne 8) {throw "Fixture"}
    $older='{"Eingaben":{"A!B2":-0.25}}' | ConvertFrom-Json
    if ((& $convert $older "A!B2" -0.25) -ne -0.25) {throw "Earlier plan"}
    foreach ($bad in @("3FD0000000000000","7FF0000000000000","7FF8000000000000","FFFF","XYZ",$null,1)) {
        $doc.Zahlen64.'A!B1'=$bad
        $rejected=$false
        try { $null=& $convert $doc "A!B1" 2.0 } catch { $rejected=$_.Exception.Message -like "Zahlen64 *" }
        if (!$rejected) {throw "Unexpected numeric payload accepted"}
    }
    $rejected=$false
    try { $null=& $convert $doc "A!C1" 2.0 } catch { $rejected=$_.Exception.Message -like "Zahlen64 *" }
    if (!$rejected) {throw "Missing address"}
    $total=0
    foreach ($plan in $Plans) {
        $source=Get-Item -LiteralPath $plan
        if ($source.Length -gt 32MB) {throw "Size"}
        $data=[IO.File]::ReadAllText($source.FullName,[Text.Encoding]::UTF8) | ConvertFrom-Json
        $total+=Test-PlanNumbers $data $convert
    }
}
"BP-PLAN-DOUBLE $($PSVersionTable.PSVersion) 2 8 $total OK"
