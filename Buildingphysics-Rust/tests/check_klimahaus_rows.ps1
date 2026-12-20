#requires -Version 5.1
# Exercise the exact Excel block builder with a mock and one-based COM
# arrays. Never opens Excel or runs the bridge's top-level actions.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$problems=$null
$tree=[System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path "$PSScriptRoot/../KlimaHaus-Projekt.ps1"),[ref]$null,[ref]$problems)
if ($problems.Count) {throw $problems[0]}
foreach ($name in 'Test-SameValue','Set-ProjectRows','Set-ProjectRuns','Get-ProjectWriteKeys',
                  'Set-ProjectValue','Assert-StructureName','Assert-StructureSelection','Assert-StructureDisplay',
                  'Get-StructureAddress','Select-ProjectHeight') {
    $def=$tree.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$false)
    if (!$def) {throw "missing $name"}
    . ([scriptblock]::Create($def.Extent.Text))
}
$changes=[ordered]@{
    '1!P6'='a';'T-diff!C10'='floor-10';'T-diff!C8'='floor-8';'T-diff!C9'='floor-9'
    'T-diff!D10'='floor';'T-diff!D8'='floor';'T-diff!D9'='floor'
    'T-diff!E10'=3;'T-diff!E8'=1;'T-diff!E9'=2;'T-diff!F8'=0;'aussen-ext!C10'='end'
}
$original=@($changes.Keys)
$expected=@('1!P6','T-diff!C8','T-diff!D8','T-diff!E8','T-diff!F8',
    'T-diff!C9','T-diff!D9','T-diff!E9','T-diff!C10','T-diff!D10','T-diff!E10','aussen-ext!C10')
if (((Get-ProjectWriteKeys) -join ',') -cne ($expected -join ',') -or
    ($changes.Keys -join ',') -cne ($original -join ',')) {throw 'T-diff rows'}
$changes=[ordered]@{'sample!E20'=0;'sample!E8'=1;'T-diff!F38'=2;'T-diff!D9'=3}
if (((Get-ProjectWriteKeys) -join ',') -cne 'sample!E20,sample!E8,T-diff!D9,T-diff!F38') {throw 'sparse'}
$location="Objektdaten - dati dell'oggetto!"
$changes=[ordered]@{}
foreach ($key in 'F9','G18','I15','I16','I17','I6') {$changes[$location+$key]=1}
$names=@(Get-ProjectWriteKeys)|ForEach-Object {$_.Split('!')[1]}
if (($names -join ',') -cne 'F9,I15,I16,I17,G18,I6') {throw 'site before height'}
$changes.Remove($location+'I16')
$names=@(Get-ProjectWriteKeys)|ForEach-Object {$_.Split('!')[1]}
if (($names -join ',') -cne 'F9,I15,I17,G18,I6') {throw 'site without province'}
$changes=[ordered]@{'sample!E20'=1;'aussen-ext!C10'='W3';'aussen-ext!C107'='W100'
    'aussen-ext!C8'='W1';'aussen-ext!C9'='W2';'aussen-ext!D8'='BP3';'sample!E8'=5}
if (((Get-ProjectWriteKeys) -join ',') -cne
    'sample!E20,aussen-ext!D8,aussen-ext!C8,aussen-ext!C9,aussen-ext!C10,aussen-ext!C107,sample!E8') {throw 'wall names'}
$changes=[ordered]@{'1!B6'='Wall';'Fenster-finestre!B47'='W2';'Fenster-finestre!C47'=1
    'sample!E8'=5;'aussen-ext!C9'='W2';'aussen-ext!C8'='W1';'aussen-ext!E8'=1
    'aussen-ext!D9'='BP3';'aussen-ext!D8'='BP2'}
if (((Get-ProjectWriteKeys) -join ',') -cne
    '1!B6,aussen-ext!D8,aussen-ext!E8,aussen-ext!D9,aussen-ext!C8,aussen-ext!C9,Fenster-finestre!B47,Fenster-finestre!C47,sample!E8') {
    throw 'wall data and names before windows'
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
# Only the merged name on a numbered structure sheet goes through Excel's
# edit buffer. The rollback must use the same path and refuse user edits.
function Send-StructureName($cell,[string]$nameKey,$value) {
    if ($nameKey -cne $key) {throw 'wrong structure'}
    $script:count++
    if ($case -ne 'no edit') {$cell.Value2=$value}
    if ($case -eq 'formula after') {$cell.HasFormula=$true}
}
$cell=[pscustomobject]@{Value2=$null}
foreach ($key in '1!P6','1!D15','T-diff!B6','WB-PT!D10') {
    $count=0
    Set-ProjectValue $cell 'floor-1' $key
    if ($count -or $cell.Value2 -cne 'floor-1') {throw "unexpected edit $key"}
    Set-ProjectValue $cell $null $key
    if ($count -or $null -ne $cell.Value2) {throw "unexpected rollback $key"}
}
foreach ($sheetName in '1','9','12','30') {
    $key="$sheetName!B6"
    foreach ($case in 'valid','moved','locked','formula','not merged','blank','number','formula text',
                         'control','apostrophe','line','original','changed','no edit','formula after','bad selection') {
        $count=0
        $mockArea=[pscustomobject]@{Shape='$B$6:$O$7'}
        $mockArea | Add-Member ScriptMethod Address {return $this.Shape}
        $cell=[pscustomobject]@{Value2=$null;Locked=$false;HasFormula=$false;MergeCells=$true;MergeArea=$mockArea}
        $active=[pscustomobject]@{Name=$sheetName}
        $active | Add-Member ScriptMethod Address {return '$B$6'}
        $choice=[pscustomobject]@{Shape='$B$6:$O$7'}
        $choice | Add-Member ScriptMethod Address {return $this.Shape}
        $excel=[pscustomobject]@{ActiveSheet=$active;ActiveCell=$active;Selection=$choice;CutCopyMode=0}
        $old=@{$key=$null}
        $changes=[ordered]@{$key='BP BP01@2'}
        switch ($case) {
            'moved' {$mockArea.Shape='$B$6:$P$7'}
            'locked' {$cell.Locked=$true}
            'formula' {$cell.HasFormula=$true}
            'not merged' {$cell.MergeCells=$false}
            'blank' {$changes[$key]=' '}
            'number' {$changes[$key]=2}
            'formula text' {$changes[$key]=' =F3'}
            'control' {$changes[$key]='BP'+[char]9+'label'}
            'apostrophe' {$changes[$key]="'BP"}
            'line' {$changes[$key]='BP'+[char]13+'line'}
            'original' {$old[$key]='old'}
            'changed' {$cell.Value2='user'}
            'bad selection' {$choice.Shape='$B$6:$P$7'}
        }
        $rejected=$false
        try {
            Assert-StructureSelection $key
            Set-ProjectValue $cell $changes[$key] $key
        } catch {
            if ($_.Exception.Message -notmatch 'Excel - (B6|[0-9]+!B6)') {throw}
            $rejected=$true
        }
        if ($rejected -eq ($case -eq 'valid')) {throw "guard $key $case"}
        if ($case -eq 'valid') {
            if ($count -ne 1 -or $cell.Value2 -cne $changes[$key]) {throw 'name'}
            Set-ProjectValue $cell $null $key
            if ($count -ne 2 -or $null -ne $cell.Value2) {throw 'name rollback'}
            $cell.Value2='manual'
            try {Set-ProjectValue $cell $null $key;throw 'lost edit'} catch {
                if ($_.Exception.Message -notmatch 'Excel - (B6|[0-9]+!B6)') {throw}
            }
            if ($count -ne 2 -or $cell.Value2 -cne 'manual') {throw 'unexpected user edit'}
        } elseif ($count -and $case -notin 'no edit','formula after') {throw "unexpected write $case"}
    }
}
foreach ($case in 'ready','minimized','bar','copy','window') {
    $excel=[pscustomobject]@{Ready=$true;DisplayFormulaBar=$true;CutCopyMode=0
        ActiveWindow=[pscustomobject]@{Hwnd=123;WindowState=-4143}}
    switch ($case) {
        'minimized' {$excel.ActiveWindow.WindowState=-4140}
        'bar' {$excel.DisplayFormulaBar=$false}
        'copy' {$excel.CutCopyMode=1}
        'window' {$excel.ActiveWindow.Hwnd=456}
    }
    $rejected=$false
    try {Assert-StructureDisplay 123} catch {
        if ($_.Exception.Message -notmatch 'Excel - B6') {throw}
        $rejected=$true
    }
    if ($rejected -eq ($case -eq 'ready')) {throw $case}
}
$excel=[pscustomobject]@{ActiveSheet=$active;ActiveCell=$active;Selection=$choice;CutCopyMode=0}
foreach ($key in 'T-diff!C8','T-diff!C9','T-diff!C10','T-diff!C38',
                 'aussen-ext!C8','aussen-ext!C99','aussen-ext!C100','aussen-ext!C107') {
    $absolute='$C$'+$key.Split('!')[1].Substring(1)
    if ((Get-StructureAddress $key) -cne $absolute) {throw 'floor cell'}
    $mockArea.Shape=$absolute
    $cell.MergeCells=$false
    $cell.Value2=$null
    $case='valid'
    $count=0
    $old=@{$key=$null}
    $changes=[ordered]@{$key='floor-8'}
    $active.Name=$key.Split('!')[0]
    $active | Add-Member -Force ScriptMethod Address {return $absolute}
    $choice.Shape=$absolute
    Assert-StructureSelection $key
    Set-ProjectValue $cell $changes[$key] $key
    Set-ProjectValue $cell $null $key
    if ($count -ne 2 -or $null -ne $cell.Value2) {throw 'floor rollback'}
    $cell.MergeCells=$true
    try {Set-ProjectValue $cell $changes[$key] $key;throw 'merged name'} catch {
        if ($_.Exception.Message -notmatch 'Excel - (B6|T-diff|aussen-ext)') {throw}
    }
}
foreach ($k in '0!B6','31!B6','x!B6','T-diff!C7','T-diff!C39','T-diff!C80','T-diff!X8',
               'aussen-ext!C7','aussen-ext!D8','aussen-ext!C108','aussen-ext!C008') {
    if (Get-StructureAddress $k) {throw "unexpected edit $k"}
}
function Assert-ProjectCalculationSession {}
$active.Name="Objektdaten - dati dell'oggetto"
$active | Add-Member -Force ScriptMethod Activate {$script:activated=$true}
$choice.Shape='$G$18'
$absolute=$choice.Shape
$cell | Add-Member NoteProperty Worksheet $active
$cell | Add-Member ScriptMethod Select {$script:selected=$true}
$selected=$false
$activated=$false
$cell.MergeCells=$false
Select-ProjectHeight $cell
if (!$selected -or !$activated) {throw 'height'}
$choice.Shape='$G$19'
try {Select-ProjectHeight $cell;throw 'wrong height accepted'} catch {
    if ($_.Exception.Message -notmatch 'G18') {throw}
}
'Project rows, structure names, walls, floors and height OK'
