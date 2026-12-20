#requires -Version 5.1
# Exercise the explicit, post-IMPORTA text operation in isolation. No Office
# process, window, VBA, disk project or top-level action is invoked here.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$problems=$null
$tree=[System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path "$PSScriptRoot/../KlimaHaus-Projekt.ps1"),[ref]$null,[ref]$problems)
if ($problems.Count) {throw $problems[0]}
foreach ($name in 'Test-SameValue','Assert-TextSession','Read-ImportTexts','Test-ImportText',
                  'Get-ImportErrorCode','Get-ImportErrors','Assert-ImportResults','Complete-ImportTexts','Confirm-ImportInputs') {
    $def=$tree.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$false)
    . ([scriptblock]::Create($def.Extent.Text))
}
function Write-TransferProgress {}
function Assert-ImportSource {
    $script:checks++
    if ($case -eq 'changed' -and $script:checks -gt 1) {throw 'source changed'}
}
function New-TestTextCell($key,$shape) {
    $c=[pscustomobject]@{Key=$key;Locked=$false;HasFormula=$false;MergeCells=$true;Raw=$null;Shape=$shape}
    $c | Add-Member ScriptProperty MergeArea {return $this}
    $c | Add-Member ScriptMethod Address {return $this.Shape}
    $c | Add-Member ScriptMethod ClearContents {$this.Raw=$null}
    $c | Add-Member ScriptProperty Value2 {return $this.Raw} {
        if ($case -eq 'write error' -and $this.Key -eq $last) {throw 'write failed'}
        if ($args[0] -ceq "'") {$this.Raw=''} else {$this.Raw=$args[0]}
        $script:writes++
    }
    return $c
}
function Get-ProjectCell($key) {
    if ($key -cmatch '^M!A[1-9][0-9]*$') {
        $script:reads++
        $wrong=($case -eq 'before' -or ($case -eq 'after' -and $script:reads -gt 154))
        return [pscustomobject]@{HasFormula=$true;Value2=$(if ($wrong) {[double]9} else {[double]7})}
    }
    if ($key -in 'Nature!B22','Wkw-idrico!G83','Other!B22') {
        $script:reads++
        $code=if ($key -ceq 'Wkw-idrico!G83') {-2146826246} else {-2146826281}
        if ($case -eq 'changed error' -or ($case -eq 'lost error' -and $script:reads -gt 154)) {$code=-2146826273}
        if ($case -eq 'numeric error') {$code=[double]$code}
        return [pscustomobject]@{HasFormula=($case -ne 'literal error');Value2=$code;IsError=($case -ne 'false error')}
    }
    if ($key -ceq '1!AG6') {return [pscustomobject]@{Value2=[double]12}}
    if (!$cells.ContainsKey($key)) {throw "unexpected value $key"}
    return $cells[$key]
}
$first='Allg. Daten - dati generali!C12'
$last='Allg. Daten - dati generali!F12'
$label='Example'
$target=[pscustomobject]@{FullName='copy'}
$sheet=[pscustomobject]@{}
$sheet | Add-Member ScriptMethod Range { param($area)
    if ($area -ceq 'K4') {return [pscustomobject]@{Value2='1.3.7'}}
    if ($area -ceq 'E13') {return [pscustomobject]@{Value2='Example A'}}
    if ($area -ceq 'B41') {return [pscustomobject]@{Value2=$label}}
    if ($area -cne 'A1:B2') {throw "unexpected range $area"}
    $values=[array]::CreateInstance([object],[int[]]@(2,2),[int[]]@(1,1))
    $values[1,1]=[double]12
    if ($case -eq 'direct') {$values[1,1]=[double]13}
    if ($case -eq 'unassigned') {$values[2,1]='unexpected'}
    return [pscustomobject]@{Value2=$values}
}
$sheets=[pscustomobject]@{}
$sheets | Add-Member ScriptMethod Item { param($name)
    if ($name -cnotin '1','Faktoren, Tabellen','Allg. Daten - dati generali') {throw "unexpected sheet $name"}
    return $sheet
}
$book=[pscustomobject]@{Worksheets=$sheets;ReadOnly=$false;VBASigned=$true;AutoSaveOn=$false;Saved=$false;FullName='copy'}
$count=[pscustomobject]@{}
$count | Add-Member ScriptMethod IsError {param($c) return $c.IsError}
$count | Add-Member ScriptMethod CountA {param($c) if ($null -eq $c.Raw) {return 0} else {return 1}}
$excel=[pscustomobject]@{ActiveWorkbook=$target;Ready=$true;Interactive=$true;EnableEvents=$true;DisplayAlerts=$true
    CalculationState=0;Calculation=-4105;WorksheetFunction=$count}
$check=[pscustomobject]@{sheets=[pscustomobject]@{
    '1'=[pscustomobject]@{area='A1:B2'; cells=@(@('AG6',1,1,0),@('P6',1,2,$null),@('D6',2,1,$null))}
    'Allg. Daten - dati generali'=[pscustomobject]@{area='A1:B2';cells=@(@('C12',1,2,''),@('F12',2,2,''))}
}}
$changes=[ordered]@{'1!AG6'=[double]12}
$ProjektSHA256='a'*64
$tests=0
foreach ($case in 'valid','previous','before','after','changed','wrong project','wrong hash','existing',
                  'formula','locked','merge','wrong code','invalid','wrong address','disabled','write error',
                  'unassigned','direct','not active','saved','incomplete','unavailable','wrong error','changed error',
                  'false error','numeric error','literal error','unknown error','extra error','lost error') {
    $tests++
    $script:checks=0
    $script:reads=0
    $script:writes=0
    $cells=@{'1!P6'=New-TestTextCell '1!P6' 'P6:V7'}
    $cells[$first]=New-TestTextCell $first 'C12:D12'
    $cells[$last]=New-TestTextCell $last 'F12:G12'
    $book.Saved=($case -eq 'saved')
    $excel.ActiveWorkbook=if ($case -eq 'not active') {[pscustomobject]@{FullName='other'}} else {$target}
    $textImport=($case -ne 'disabled')
    $results=[ordered]@{}
    foreach ($n in 1..154) {$results["M!A$n"]=7}
    $data=[ordered]@{project='Example A';export_sha256='e'*64;original_sha256='f'*64
        labels=[ordered]@{'1!P6'=$label};empty=@($first,$last);results=$results}
    if ($case -in 'unavailable','wrong error','changed error','false error','numeric error','literal error',
                  'unknown error','extra error','lost error') {
        $data.errors=[ordered]@{'Nature!B22'='#DIV/0!';'Wkw-idrico!G83'='#N/A'}
        $data.results.Remove('M!A154')
        if ($case -ne 'extra error') {$data.results.Remove('M!A153')}
        if ($case -eq 'wrong error') {$data.errors['Nature!B22']='#N/A'}
        if ($case -eq 'unknown error') {
            $data.errors.Remove('Nature!B22')
            $data.errors['Other!B22']='#DIV/0!'
        }
    }
    switch ($case) {
        'previous' {$cells['1!P6'].Raw=$label}
        'existing' {$cells[$last].Raw='retain'}
        'formula' {$cells[$last].HasFormula=$true}
        'locked' {$cells[$first].Locked=$true}
        'merge' {$cells[$first].Shape='C12:E12'}
        'wrong code' {$data.labels['1!P6']='Other'}
        'invalid' {$data.labels['1!P6']='=1'}
        'wrong address' {$data.empty[1]='1!C12'}
        'wrong project' {$data.project='Different'}
        'wrong hash' {$data.export_sha256='c'*64}
        'incomplete' {$data.results.Remove('M!A147')}
    }
    $inputDoc=ConvertFrom-Json (ConvertTo-Json -InputObject ([ordered]@{Variante='Example A';Modell='e'*64;Texte=$data}) -Depth 7)
    $success=$false
    $detail=''
    try {
        $texts=Read-ImportTexts
        [void](Confirm-ImportInputs $false)
        $message=Complete-ImportTexts
        $success=$true
    } catch { $detail=$_.Exception.Message }
    if ($case -in 'valid','previous','unavailable') {
        $expected=if ($case -eq 'previous') {2} else {3}
        if (!$success -or $message -cne "IMPORTA-TEXT 3 $expected 154" -or $script:writes -ne $expected -or
            $script:reads -ne 308 -or $cells[$first].Value2 -isnot [string] -or $cells[$last].Value2 -isnot [string] -or
            $cells['1!P6'].Value2 -cne $label) {throw "expected success $case / $detail"}
    } else {
        if ($success -or $null -ne $cells['1!P6'].Raw -or $null -ne $cells[$first].Raw) {throw "unexpected edit $case"}
        if ($case -eq 'existing') {
            if ($cells[$last].Raw -cne 'retain') {throw 'overwritten'}
        } elseif ($null -ne $cells[$last].Raw) {throw "extra edit $case"}
        if ($case -in 'after','changed','write error','lost error') {
            if ($script:writes -lt 2) {throw "rollback not reached $case / $detail"}
        } elseif ($script:writes) {throw "premature edit $case / $detail"}
    }
}
Write-Output "BP-IMPORTA-TEXT $tests OK"
