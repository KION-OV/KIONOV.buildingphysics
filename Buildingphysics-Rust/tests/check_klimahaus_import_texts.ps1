#requires -Version 5.1
# Exercise IMPORTA and its text operation in memory. No Office
# process, window, VBA, disk project or top-level action is invoked here.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$problems=$null
$tree=[System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path "$PSScriptRoot/../KlimaHaus-Projekt.ps1"),[ref]$null,[ref]$problems)
if ($problems.Count) {throw $problems[0]}
foreach ($name in 'Test-SameValue','Assert-TextSession','Read-ImportTexts','Test-ImportText',
                  'Get-ImportErrorCode','Get-ImportErrors','Assert-ImportResults','Complete-ImportTexts','Confirm-ImportInputs',
                  'Test-ImportStationReload','Assert-KlimaHausStationHours','Assert-ProjectCalculationSession',
                  'Read-ImportSlab','Test-ImportSlabCell','Test-ImportSlabComplete','Get-KlimaHausPlanNumber',
                  'Set-ProjectValue','Get-StructureAddress',
                  'Invoke-ProjectCalculation','Confirm-ImportStation','Invoke-ProjectImport') {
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
        if ($case -in 'late weather','existing label' -and $this.Key -eq $last) {
            $weather.Value2[8760,2]=[double]0.003
        }
    }
    return $c
}
function Get-ProjectCell($key) {
    if ($key -cmatch '^M!A[1-9][0-9]*$') {
        $script:reads++
        if ($case -like 'slab *') {
            # Model a raw IMPORTA with template soil and two missing
            # bridge inputs. Their values affect the first result.
            $firstResult=$key -ceq 'M!A1'
            $original=$cells["$soil!G6"].Value2 -eq 1.713 -and $cells["$soil!L14"].Value2 -eq 38.9
            $value=if ($firstResult -and !$original) {[double]6} else {[double]7}
            if ($firstResult -and $case -eq 'slab late' -and $script:reads -gt 154) {$value=[double]8}
            return [pscustomobject]@{HasFormula=$true;Value2=$value}
        }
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
$script:imported=$true
$sheet=[pscustomobject]@{}
$sheet | Add-Member ScriptMethod Range { param($area)
    if ($area -ceq 'K4') {return [pscustomobject]@{Value2='1.3.7'}}
    if ($area -ceq 'E13') {return [pscustomobject]@{Value2=$(if ($script:imported) {'Example A'})}}
    if ($area -ceq 'E34:F8793') {return $weather}
    if ($area -ceq 'A1:N14') {
        $values=[array]::CreateInstance([object],[int[]]@(14,14),[int[]]@(1,1))
        foreach ($row in $soilCells) {
            $values.SetValue($cells["$soil!$($row[0])"].Value2,[int]$row[1],[int]$row[2])
        }
        return [pscustomobject]@{Value2=$values}
    }
    if ($area -ceq 'A1:G18') {
        $values=[array]::CreateInstance([object],[int[]]@(18,7),[int[]]@(1,1))
        $values[18,7]=$height.Value2
        return [pscustomobject]@{Value2=$values}
    }
    if ($area -ceq 'B41') {return [pscustomobject]@{Value2=$script:label}}
    if ($area -cne 'A1:B2') {throw "unexpected range $area"}
    $values=[array]::CreateInstance([object],[int[]]@(2,2),[int[]]@(1,1))
    $values[1,1]=[double]12
    if ($case -eq 'direct') {$values[1,1]=[double]13}
    if ($case -eq 'unassigned') {$values[2,1]='unexpected'}
    return [pscustomobject]@{Value2=$values}
}
$sheets=[pscustomobject]@{}
$sheets | Add-Member ScriptMethod Item { param($name)
    if ($name -cnotin '1','Faktoren, Tabellen','Allg. Daten - dati generali','calc boden-terr(det)',
                       "Objektdaten - dati dell'oggetto",'Clima Provinz (h)') {throw "unexpected sheet $name"}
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
# Cross the IMPORTA boundary with an in-memory workbook. The raw import can
# leave template hours even when the station and height are both correct.
$caption=[pscustomobject]@{}
$caption | Add-Member ScriptMethod Characters { return [pscustomobject]@{Text=' IMPORTA '} }
$sheet | Add-Member NoteProperty Shapes @([pscustomobject]@{TextFrame=$caption;OnAction="'copy.xlsm'!Import_Click"})
$book | Add-Member NoteProperty Name 'copy.xlsm'
$excel | Add-Member NoteProperty Workbooks @($book)
$excel | Add-Member NoteProperty ProtectedViewWindows @()
$excel | Add-Member ScriptMethod Run { param($macro)
    if ($macro -cne "'copy.xlsm'!Import_Click") {throw 'wrong button'}
    $script:imports++
    $script:imported=$true
    if ($case -eq 'loaded') {$weather.Value2=$validHours.Clone()}
    if ($case -eq 'partial') {
        $weather.Value2=$weather.Value2.Clone()
        $weather.Value2[1,1]=$validHours[1,1]
    }
}
function Select-ProjectHeight($Cell) {
    if ($Cell -ne $height -or $Cell.Value2 -ne 0) {throw 'wrong G18'}
    $script:selections++
}
$excel | Add-Member ScriptMethod CalculateFullRebuild {
    if ($case -like 'slab *') {return}
    if (!$script:imported -or $script:selections -ne 1 -or $height.Value2 -ne 0) {throw 'wrong reload'}
    $script:calculations++
    if ($case -ne 'stale') {$weather.Value2=$validHours.Clone()}
}
$heightKey="Objektdaten - dati dell'oggetto!G18"
$height=[pscustomobject]@{Value2=[double]0}
$changes.Add($heightKey,[double]0)
$check.sheets | Add-Member NoteProperty "Objektdaten - dati dell'oggetto" ([pscustomobject]@{
    area='A1:G18';cells=,@('G18',18,7,0)
})
$validHours=[array]::CreateInstance([object],[int[]]@(8760,2),[int[]]@(1,1))
$templateHours=$validHours.Clone()
$hours=New-Object 'double[,]' 8760,2
for ($n=1;$n -le 8760;$n++) {
    $templateHours[$n,1]=[double]7
    $templateHours[$n,2]=[double]0.0085
    $validHours[$n,1]=$hours[($n-1),0]=[double](-3.5+$n/1000)
    $validHours[$n,2]=$hours[($n-1),1]=[double]0.0021
}
$textImport=$true
$results=[ordered]@{}
foreach ($n in 1..152) {$results["M!A$n"]=7}
$data=[ordered]@{project='Example A';export_sha256='e'*64;original_sha256='f'*64
    labels=[ordered]@{'1!P6'=$label};empty=@($first,$last);results=$results
    errors=[ordered]@{'Nature!B22'='#DIV/0!';'Wkw-idrico!G83'='#N/A'}
    weather=@{source=@{station='Bolzano'}}}
$inputDoc=ConvertFrom-Json (ConvertTo-Json -InputObject ([ordered]@{Variante='Example A';Modell='e'*64;Texte=$data}) -Depth 7)
$texts=Read-ImportTexts
foreach ($case in 'loaded','reload','partial','stale','late weather','existing label') {
    $weather=[pscustomobject]@{Value2=$templateHours.Clone();CountLarge=17520;Locked=$false;HasFormula=$false;MergeCells=$false}
    $cells=@{'1!P6'=New-TestTextCell '1!P6' 'P6:V7'}
    $cells[$first]=New-TestTextCell $first 'C12:D12'
    $cells[$last]=New-TestTextCell $last 'F12:G12'
    $cells[$heightKey]=$height
    $cells["Objektdaten - dati dell'oggetto!AA37"]=[pscustomobject]@{HasFormula=$true;Value2='Bolzano'}
    if ($case -eq 'existing label') {$cells['1!P6'].Raw=$label}
    $script:imports=$script:selections=$script:calculations=$script:writes=$script:reads=$script:checks=0
    $script:imported=$false
    $detail=''
    $messages=@()
    try {$messages=@(Invoke-ProjectImport)} catch {$detail=$_.Exception.Message}
    $reload=[int]($case -notin 'loaded','partial')
    if ($script:imports -ne 1 -or $script:selections -ne $reload -or $script:calculations -ne $reload) {
        throw "$case / wrong macro or recalculation count / $detail"
    }
    if ($case -in 'partial','stale','late weather','existing label') {
        $expected=if ($case -eq 'partial' -or $case -eq 'stale') {0} elseif ($case -eq 'existing label') {2} else {3}
        if ($detail -notmatch 'Klima / Clima' -or $script:writes -ne $expected -or $messages.Count -ne 0 -or
            $null -ne $cells[$first].Raw -or $null -ne $cells[$last].Raw -or
            ($case -eq 'existing label' -and $cells['1!P6'].Raw -cne $label) -or
            ($case -ne 'existing label' -and $null -ne $cells['1!P6'].Raw)) {
            throw "$case / incomplete rollback / $detail"
        }
    } else {
        $mode=if ($reload) {'RELOADED'} else {'MATCHED'}
        if ($detail -or $messages.Count -ne 3 -or $messages[0] -cne 'IMPORTA-TEXT 3 3 154' -or
            $messages[1] -cne "IMPORTA-CLIMA 8760 $mode" -or
            $messages[2] -cne 'IMPORTA - 2 Eingaben geprueft / dati verificati' -or
            $script:reads -ne 308 -or $script:writes -ne 3) {
            throw "$case / missing import receipt / $detail"
        }
    }
    $tests++
}
# The two Excel round trips lose G6/G7/M14 in the file and K14/L14
# in IMPORTA itself. Exercise both sources and an all-or-nothing rollback.
$soil='calc boden-terr(det)'
$soilCells=@(@('B14',14,2,$null),@('C14',14,3,$null),@('D14',14,4,$null),
    @('G6',6,7,2),@('G7',7,7,2),@('K14',14,11,$null),@('L14',14,12,$null),@('M14',14,13,$null))
$check.sheets | Add-Member NoteProperty $soil ([pscustomobject]@{area='A1:N14';cells=$soilCells})
$changes["$soil!B14"]='BP-A'
$changes["$soil!C14"]=[double]41.44
$changes["$soil!D14"]=[double]0.36
$changes["$soil!K14"]=[double]1
$changes["$soil!L14"]=[double]38.9
$hours=$null
$book.Saved=$false
foreach ($case in 'slab valid','slab late','slab before','slab occupied','slab foreign','slab locked',
                  'slab broken pair','slab code','slab result key','slab wrong source','slab partial',
                  'slab number','slab bits','slab already','slab formula','slab raw only') {
    $script:imports=$script:reads=$script:writes=$script:checks=0
    $script:imported=$false
    $textImport=$case -ne 'slab raw only'
    $cells=@{'1!P6'=New-TestTextCell '1!P6' 'P6:V7'}
    $cells[$first]=New-TestTextCell $first 'C12:D12'
    $cells[$last]=New-TestTextCell $last 'F12:G12'
    $cells[$heightKey]=$height
    $values=[ordered]@{"$soil!G6"=1.713;"$soil!G7"=1.947;"$soil!K14"=1;"$soil!L14"=38.9;"$soil!M14"='BP 14'}
    $bits=[ordered]@{}
    foreach ($row in $soilCells) {
        $addr=$row[0]
        $key="$soil!$addr"
        $shape=if ($addr -ceq 'M14') {'M14:N14'} else {$addr}
        $cell=New-TestTextCell $key $shape
        $cell.MergeCells=$addr -ceq 'M14'
        if ($addr -in 'B14','C14','D14') {$cell.Raw=$changes[$key]}
        if ($addr -in 'G6','G7') {$cell.Raw=[double]2}
        if ($values.Contains($key)) {
            if ($addr -cne 'M14') {$bits[$key]=[BitConverter]::DoubleToInt64Bits([double]$values[$key]).ToString('X16')}
            if ($case -eq 'slab already') {
                $cell.Raw=if ($addr -ceq 'M14') {$values[$key]} else {[double]$values[$key]}
            }
        }
        $cells[$key]=$cell
    }
    $results=[ordered]@{}
    $before=[ordered]@{}
    foreach ($n in 1..154) {$results["M!A$n"]=7;$before["M!A$n"]=7}
    $before['M!A1']=6
    switch ($case) {
        'slab before' {$before['M!A1']=5}
        'slab occupied' {$cells["$soil!G7"].Raw=[double]1.3}
        'slab foreign' {$values["$soil!M15"]='other'}
        'slab locked' {$cells["$soil!K14"].Locked=$true}
        'slab broken pair' {$values.Remove("$soil!L14")}
        'slab code' {$values["$soil!M14"]='=2'}
        'slab result key' {$before.Remove('M!A154');$before['M!A155']=7}
        'slab wrong source' {$values["$soil!L14"]=40;$bits["$soil!L14"]=[BitConverter]::DoubleToInt64Bits(40).ToString('X16')}
        'slab partial' {$cells["$soil!L14"].Raw=[double]38.9}
        'slab number' {$values["$soil!G6"]='1.713'}
        'slab bits' {$bits["$soil!G6"]='7FF0000000000000'}
        'slab formula' {$cells["$soil!G7"].HasFormula=$true}
    }
    $data=[ordered]@{project='Example A';export_sha256='e'*64;original_sha256='f'*64
        labels=[ordered]@{'1!P6'=$label};empty=@($first,$last);results=$results
        slab=[ordered]@{values=$values;Zahlen64=$bits;before=$before}}
    $inputDoc=ConvertFrom-Json (ConvertTo-Json -InputObject ([ordered]@{Variante='Example A';Modell='e'*64;Texte=$data}) -Depth 7)
    $original=@{}
    foreach ($row in $soilCells) {$k="$soil!$($row[0])"; $original[$k]=$cells[$k].Value2}
    $texts=Read-ImportTexts
    $detail=''
    $messages=@()
    try {$messages=@(Invoke-ProjectImport)} catch {$detail=$_.Exception.Message}
    if ($case -in 'slab valid','slab already') {
        $count=if ($case -eq 'slab valid') {5} else {0}
        if ($detail -or $messages.Count -ne 3 -or $messages -cnotcontains "IMPORTA-SLAB 5 $count 154" -or
            $messages -cnotcontains 'IMPORTA-TEXT 3 3 154' -or $script:imports -ne 1 -or
            $script:reads -ne 308 -or $script:writes -ne (3+$count)) {throw "$case / missing F2 receipt / $detail"}
        foreach ($k in $values.Keys) {if (!(Test-SameValue $cells[$k].Value2 $values[$k] 0)) {throw "$case / $k"}}
    } else {
        if (!$detail -or $messages.Count -or $null -ne $cells['1!P6'].Raw -or $null -ne $cells[$first].Raw -or
            $null -ne $cells[$last].Raw) {throw "$case / expected rejection"}
        foreach ($k in $original.Keys) {
            if (!(Test-SameValue $cells[$k].Value2 $original[$k] 0)) {throw "$case / rollback / $k"}
        }
        if ($case -eq 'slab late') {
            if ($script:writes -lt 8) {throw "$case / missing rollback / $detail"}
        } elseif ($script:writes) {throw "$case / unexpected edit"}
    }
    $tests++
}
Write-Output "BP-IMPORTA-TEXT $tests OK"
