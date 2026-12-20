#requires -Version 5.1
# Synthetic cross-name comparison only. Never contacts Excel or opens projects.
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$errors=$null
$tree=[System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path "$PSScriptRoot/../KlimaHaus-Projekt.ps1"),[ref]$null,[ref]$errors)
if ($errors.Count) {throw $errors[0]}
foreach ($name in 'Test-SameValue','Assert-RegisteredComparison','Assert-RegisteredSession','Confirm-RegisteredInputs') {
    $parts=@($tree.FindAll({param($n)
        $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name
    },$false))
    if ($parts.Count -ne 1) {throw $name}
    . ([ScriptBlock]::Create($parts[0].Extent.Text))
}
$count=0
function Assert-Rejection([scriptblock]$Operation) {
    try {& $Operation}
    catch {
        if ($_.Exception.Message -notmatch '^(XLSM|Eingabe|Reihenfolge|Blatt|Bereich|E13)') {throw}
        $script:count++
        return
    }
    throw "Accepted unexpected state $Operation"
}
$Aktion='Pruefen'
$fill=$false
$ProjektSHA256='a'*64
$disk=$ProjektSHA256
function Get-ProjectHash {return $disk}
$target=[pscustomobject]@{BaseName='Empty B';FullName='Empty B.xlsm'}
$pageName='Allg. Daten - dati generali'
$title='House B'
$inputDoc=[pscustomobject]@{Eingaben=[pscustomobject]@{'Allg. Daten - dati generali!E13'=$title};Vorlage=('b'*64)}
$total=[pscustomobject]@{evaluated=811598;changed=0;additional_formula=0;missing_formula=0;missing_cache=0;engine_errors=0}
$check=[pscustomobject]@{
    source_sha256=$ProjektSHA256;model_sha256=('c'*64);template_sha256=$inputDoc.Vorlage
    input_sha256=('d'*64);project='Test';variant='B';annual_complete=$true
    extra=@();deviations=0;results=@(1)
    structure=[pscustomobject]@{sheets_equal=$true;date_system_equal=$true}
    cells=[pscustomobject]@{total=$total}
}
$group=[pscustomobject]@{name=$pageName;last='E29752';cells=[object[]]::new(29752)}
$state=[pscustomobject]@{
    schema='kionov.klimahaus.registered/1';source_sha256=$ProjektSHA256
    launcher=$target.BaseName;title=$title;project=$check.project;variant=$check.variant
    input_sha256=$check.input_sha256;template_sha256=$check.template_sha256;model_sha256=$check.model_sha256
    areas=@($group);values=[object[]]::new(29752)
}
foreach ($key in 'schema','launcher','title','project','variant','source_sha256','template_sha256','model_sha256','input_sha256'){
    $old=$state.$key
    $state.$key='wrong'
    Assert-Rejection {Assert-RegisteredComparison $state}
    $state.$key=$old
}
foreach($Aktion in 'Import','ImportMitText','Eintragen','LeerPruefen') {
    Assert-Rejection {Assert-RegisteredComparison $state}
}
$Aktion='Export'
Assert-RegisteredComparison $state
$Aktion='Pruefen'
Assert-RegisteredComparison $state
$fill=$true
Assert-Rejection {Assert-RegisteredComparison $state}
$fill=$false
$check.annual_complete=$false
Assert-Rejection {Assert-RegisteredComparison $state}
$check.annual_complete=$true
$check.extra=@('Other')
Assert-Rejection {Assert-RegisteredComparison $state}
$check.extra=@()
$check.deviations=1
Assert-Rejection {Assert-RegisteredComparison $state}
$check.deviations=0
foreach ($key in 'evaluated','changed','additional_formula','missing_formula','missing_cache','engine_errors') {
    $old=$total.$key
    $total.$key=1
    Assert-Rejection {Assert-RegisteredComparison $state}
    $total.$key=$old
}
$state.launcher=$title
$target.BaseName=$title
Assert-Rejection {Assert-RegisteredComparison $state}
$state.launcher=$target.BaseName='Empty B'
Assert-RegisteredComparison $state

$excel=[pscustomobject]@{Ready=$true;EnableEvents=$true;DisplayAlerts=$true;Interactive=$true;CalculationState=0;Calculation=-4105}
$sheet=[pscustomobject]@{Name=$pageName;Letter=$title;Formula=$false}
$sheet | Add-Member ScriptMethod Range {
    param([string]$Address)
    switch($Address) {
        'K4' {return [pscustomobject]@{Value2='1.3.7'}}
        'E13' {return [pscustomobject]@{Value2=$this.Letter;HasFormula=$this.Formula}}
        'A1:E29752' {return [pscustomobject]@{Value2=$cells;CountLarge=148760}}
        default {throw 'Address'}
    }
}
$mockCell=[pscustomobject]@{Name='E1'}
$mockCell | Add-Member ScriptMethod Address {return $this.Name}
$sheet | Add-Member NoteProperty Cells ([pscustomobject]@{Grid=$mockCell})
$sheet.Cells | Add-Member ScriptMethod Item {return $this.Grid}
$worksheets=[pscustomobject]@{Count=93;Page=$sheet}
$worksheets | Add-Member ScriptMethod Item {return $this.Page}
$windows=[pscustomobject]@{Count=1;Visible=$true}
$windows | Add-Member ScriptMethod Item {return $this}
$book=[pscustomobject]@{FullName=$target.FullName;VBASigned=$true;ReadOnly=$false;AutoSaveOn=$false
    Worksheets=$worksheets;Sheets=[pscustomobject]@{Count=98};Windows=$windows}
foreach($key in 'VBASigned','ReadOnly','AutoSaveOn') {
    $book.$key=!$book.$key
    Assert-Rejection {Assert-RegisteredSession $state}
    $book.$key=!$book.$key
}
$sheet.Letter='House A'
Assert-Rejection {Assert-RegisteredSession $state}
$sheet.Letter=$title
$sheet.Formula=$true
Assert-Rejection {Assert-RegisteredSession $state}
$sheet.Formula=$false
$disk='changed'
Assert-Rejection {Assert-RegisteredSession $state}
$disk=$ProjektSHA256
$excel.CalculationState=1
Assert-Rejection {Assert-RegisteredSession $state}
$excel.CalculationState=0
$windows.Visible=$false
Assert-Rejection {Assert-RegisteredSession $state}
$windows.Visible=$true
Assert-RegisteredSession $state

$cells=[object[,]]::new(29753,6)
for($i=0;$i -lt 29752;$i++) {$group.cells[$i]=@(($i+1),5)}
$cells[13,5]=$title
$state.values[12]=$title
$cells[2,5]=[double]0
$state.values[1]=0
$cells[3,5]=$false
$state.values[2]=$false
Confirm-RegisteredInputs $state
foreach ($value in '',0.0,$false,'0') {
    $cells[1,5]=$value
    Assert-Rejection {Confirm-RegisteredInputs $state}
}
$cells[1,5]=$null
$cells[2,5]=$false
Assert-Rejection {Confirm-RegisteredInputs $state}
$cells[2,5]=[double]0
$group.cells[1]=@(1,5)
Assert-Rejection {Confirm-RegisteredInputs $state}
if ($count -ne 38) {throw $count}
"BP-REGISTERED $count OK"
