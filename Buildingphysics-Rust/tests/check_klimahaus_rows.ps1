#requires -Version 5.1
# Exercise the exact Excel block builder with a mock and one-based COM
# arrays. Never opens Excel or runs the bridge's top-level actions.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$problems=$null
$tree=[System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path "$PSScriptRoot/../KlimaHaus-Projekt.ps1"),[ref]$null,[ref]$problems)
if ($problems.Count) {throw $problems[0]}
foreach ($name in 'Test-SameValue','Set-ProjectRows','Set-ProjectRuns') {
    $def=$tree.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$false)
    . ([scriptblock]::Create($def.Extent.Text))
}
$target=[pscustomobject]@{FullName='sample'}
$excel=[pscustomobject]@{ActiveWorkbook=$target}
$sheet=[pscustomobject]@{}
$sheet | Add-Member ScriptMethod Range { param($area)
    if ($area -cne 'C8:E9') {throw "unexpected range $area"}
    return $mock
}
$sheets=[pscustomobject]@{}
$sheets | Add-Member ScriptMethod Item { param($tab)
    if ($tab -cne 'sample') {throw "unexpected sheet $tab"}
    return $sheet
}
$book=[pscustomobject]@{Worksheets=$sheets}
foreach ($case in 'full','partial','first','later','merged','mixed','locked','formula','unchanged','blank','changed','inactive') {
    $changes=[ordered]@{}
    $old=@{}
    $packed=@{}
    $written=[Collections.Generic.List[string]]::new()
    $mock=[pscustomobject]@{Value2=[array]::CreateInstance([object],[int[]]@(2,3),[int[]]@(1,1))
        CountLarge=6;MergeCells=$false;Locked=$false;HasFormula=$false}
    foreach ($r in 8,9) {
        $changes["sample!C$r"]="item $r"
        $changes["sample!D$r"]=$r
        $changes["sample!E$r"]=($r -eq 8)
    }
    foreach ($key in $changes.Keys) {$old[$key]=$null}
    $excel.ActiveWorkbook=$target
    switch ($case) {
        'partial' {$changes.Remove('sample!D9')}
        'first' {$changes.Remove('sample!E8')}
        'later' {$changes['sample!C10']='later'}
        'merged' {$mock.MergeCells=$true}
        'mixed' {$mock.MergeCells=$null}
        'locked' {$mock.Locked=$true}
        'formula' {$mock.HasFormula=$true}
        'unchanged' {$old['sample!C8']='item 8'}
        'blank' {$changes['sample!D9']=$null}
        'changed' {$mock.Value2.SetValue('edited',2,3)}
        'inactive' {$excel.ActiveWorkbook=[pscustomobject]@{FullName='other'}}
    }
    $failed=$false
    try {Set-ProjectRows 'sample' 'CDE' 8 11}
    catch {
        if ($_.Exception.Message -notmatch '^(Stand / Revisione sample!E9|Projekt / Progetto)$') {throw}
        $failed=$true
    }
    if ($failed -ne ($case -in 'changed','inactive')) {throw "guard $case"}
    if ($case -in 'full','later') {
        if ($packed.Count -ne 6 -or $written.Count -ne 6 -or $packed.ContainsKey('sample!C10')) {throw "journal $case"}
        $i=0
        foreach($key in $written) {
            $value=$mock.Value2.GetValue([int][math]::Floor($i/3),($i%3))
            if (!(Test-SameValue $value $changes[$key] 0)) {throw "matrix $case $key"}
            $i++
        }
    } elseif ($written.Count -or $packed.Count -or $mock.Value2.GetLowerBound(0) -ne 1) {throw "partial write $case"}
}
$excel.ActiveWorkbook=$target
$packed=@{}
$written.Clear()
$sheet | Add-Member -Force ScriptMethod Range { param($area)
    if ($area -notin 'I9:I10','I13:I14') {throw "unexpected strip $area"}
    return [pscustomobject]@{Value2=[array]::CreateInstance([object],[int[]]@(2,1),[int[]]@(1,1))
        CountLarge=2;MergeCells=$false;Locked=$false;HasFormula=$false}
}
$changes=[ordered]@{'sample!I9'=20;'sample!I10'=30;'sample!I13'=25;'sample!I14'=35}
$old=@{}
Set-ProjectRuns sample 'I' 7 17
if ($written.Count -ne 4 -or $packed.Count -ne 4 -or $packed.ContainsKey('sample!I11')) {throw 'strips'}
'Project rows OK'
