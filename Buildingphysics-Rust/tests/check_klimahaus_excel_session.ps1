#requires -Version 5.1
# Exercise the in-tree checks with a simulated Excel object. No Office, user
# project, template or registration is required.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot

function Get-Definition([string]$File, [string]$Name) {
    $tokens=$null
    $errors=$null
    $tree=[Management.Automation.Language.Parser]::ParseFile((Join-Path $root $File),[ref]$tokens,[ref]$errors)
    if ($errors.Count) { throw $errors[0] }
    $definitions=@($tree.FindAll({
        param($item)
        $item -is [Management.Automation.Language.FunctionDefinitionAst] -and $item.Name -ceq $Name
    },$false))
    if ($definitions.Count -ne 1) {throw "$File / $Name"}
    [scriptblock]::Create($definitions[0].Extent.Text)
}

function Assert-Rejected([scriptblock]$Action,[string]$Message) {
    try { $null = & $Action }
    catch {
        if ($_.Exception.Message -notlike "*$Message*") { throw }
        return
    }
    throw "Accepted invalid input ($Message)"
}

$function = [pscustomobject]@{Answer=[double]137}
$function | Add-Member ScriptMethod XLookup {
    param($Key, $From, $To)
    if ($Key -ne 17 -or $From[0] -ne 17 -or $To[0] -ne 137) {throw 'Test vector'}
    if ($null -eq $this.Answer) {throw 'Not available'}
    $this.Answer
}
$session = [pscustomobject]@{WorksheetFunction=$function}
foreach ($file in 'KlimaHaus-Statik.ps1','KlimaHaus-Projekt.ps1','KlimaHaus-Pruefkopie.ps1') {
    . (Get-Definition $file 'Assert-KlimaHausLookup')
    $function.Answer = [double]137
    Assert-KlimaHausLookup $session
    foreach ($wrong in @($null,[double]0,'137',[int]-2146826259)) {
        $function.Answer = $wrong
        Assert-Rejected { Assert-KlimaHausLookup $session } 'XLOOKUP'
    }
}
# A partial worksheet calculation can leave other sheets pending (xlPending).
# A rebuild affects every open workbook, so never start it in a shared session.
. (Get-Definition 'KlimaHaus-Projekt.ps1' 'Assert-ProjectCalculationSession')
. (Get-Definition 'KlimaHaus-Projekt.ps1' 'Invoke-ProjectCalculation')
$target = [pscustomobject]@{FullName='sample.xlsm'}
$book = [pscustomobject]@{
    FullName=$target.FullName; ReadOnly=$false; AutoSaveOn=$false; VBASigned=$true
}
$excel = [pscustomobject]@{
    Workbooks=@($book); ProtectedViewWindows=@(); ActiveWorkbook=$book
    Interactive=$true; Ready=$true; EnableEvents=$true; DisplayAlerts=$true
    Calculation=-4105; CalculationState=2; Rebuilds=0; After=0; Swap=$false
}
$excel | Add-Member ScriptMethod CalculateFullRebuild {
    $this.Rebuilds++
    $this.CalculationState=$this.After
    if ($this.Swap) { $this.ActiveWorkbook=[pscustomobject]@{FullName='other.xlsm'} }
}
foreach ($change in @(
    @{Name='Workbooks'; Value=@($book,$book)}, @{Name='ProtectedViewWindows'; Value=@($book)},
    @{Name='ActiveWorkbook'; Value=[pscustomobject]@{FullName='other.xlsm'}},
    @{Name='Calculation'; Value=-4135}, @{Name='EnableEvents'; Value=$false},
    @{Name='DisplayAlerts'; Value=$false}, @{Name='Interactive'; Value=$false}
)) {
    $name=$change.Name
    $before=$excel.$name
    $excel.$name=$change.Value
    Assert-Rejected { Invoke-ProjectCalculation } 'Excel'
    $excel.$name=$before
}
if ($excel.Rebuilds) { throw 'Called rebuild in an unrelated session' }
Invoke-ProjectCalculation
Invoke-ProjectCalculation
if ($excel.CalculationState -ne 0 -or $excel.Rebuilds -ne 2) {throw 'Expected two complete rebuilds'}
$excel.After=2
Assert-Rejected { Invoke-ProjectCalculation -TimeoutSeconds 0 } 'Excel'
$excel.After=0
$excel.Swap=$true
Assert-Rejected { Invoke-ProjectCalculation } 'Excel'
if ($excel.Rebuilds -ne 4) {throw 'Rebuild count'}

# The ribbon callback and the sheet macro are distinct commands. Pick a
# single verified command. Never try the second one after an invocation.
. (Get-Definition 'KlimaHaus-Projekt.ps1' 'Select-ExportButton')
. (Get-Definition 'KlimaHaus-Projekt.ps1' 'Invoke-ProjectExport')
$control = [pscustomobject]@{Current=[pscustomobject]@{
    ClassName='NetUIRibbonButton'; ProcessId=23; IsOffscreen=$false; IsEnabled=$true; Name='Esporta'
}}
foreach ($label in 'Esporta','Exportieren','Export') {
    $control.Current.Name=$label
    $pick=Select-ExportButton @($control) 23
    if (![object]::ReferenceEquals($pick,$control)) {throw 'Expected export command'}
}
foreach ($change in @(
    @{Name='ClassName'; Value='NetUIAnchor'}, @{Name='Name'; Value='Importa'},
    @{Name='Name'; Value='Esporta dati'}, @{Name='ProcessId'; Value=74},
    @{Name='IsOffscreen'; Value=$true}
)) {
    $name=$change.Name
    $before=$control.Current.$name
    $control.Current.$name=$change.Value
    if ($null -ne (Select-ExportButton @($control) 23)) {throw 'Unexpected button'}
    $control.Current.$name=$before
}
Assert-Rejected { Select-ExportButton @($control,$control) 23 } 'Esporta'
$control.Current.IsEnabled=$false
Assert-Rejected { Select-ExportButton @($control) 23 } 'Esporta'
$control.Current.IsEnabled=$true

$book=[pscustomobject]@{Name='sample.xlsm'}
$excel=[pscustomobject]@{Calls=0}
$excel | Add-Member ScriptMethod Run {
    param($Macro)
    if ($Macro -cne "'sample.xlsm'!Run_Project_Sofware") {throw 'Unexpected macro'}
    $this.Calls++
}
$invoke=[pscustomobject]@{Calls=0; Fail=$false}
$invoke | Add-Member ScriptMethod Invoke {
    $this.Calls++
    if ($this.Fail) { throw 'busy' }
}
$exportMacro="'sample.xlsm'!Run_Project_Sofware"
Invoke-ProjectExport $invoke $exportMacro
if ($invoke.Calls -ne 1 -or $excel.Calls -ne 0) {throw 'Ribbon not preferred'}
$invoke.Fail=$true
Assert-Rejected { Invoke-ProjectExport $invoke $exportMacro } 'Esporta'
if ($invoke.Calls -ne 2 -or $excel.Calls -ne 0) {throw 'Duplicate invocation'}
Invoke-ProjectExport $null $exportMacro
Assert-Rejected { Invoke-ProjectExport $null "'other.xlsm'!Run_Project_Sofware" } 'Esporta'
if ($excel.Calls -ne 1) {throw 'Sheet action'}

. (Get-Definition 'KlimaHaus-Statik.ps1' 'Test-Busy')
. (Get-Definition 'KlimaHaus-Statik.ps1' 'Get-Cell')
foreach ($code in @(-2147418111,-2147417846,-2146777998)) {
    $failure = [Runtime.InteropServices.COMException]::new('Busy', $code)
    if (!(Test-Busy ([Exception]::new('Wrapper',$failure)))) {throw 'Busy'}
}
if (Test-Busy ([ArgumentException]::new('Value'))) {throw 'Permanent failure'}
$sheet = [pscustomobject]@{Name='Plan'; Reject=0; Calls=0; Cell=$null}
$cell = [pscustomobject]@{CountLarge=1; Locked=$false; HasFormula=$false; Parent=$sheet; Coordinates='$K$14'}
$cell | Add-Member ScriptMethod Address { $this.Coordinates }
$sheet.Cell = $cell
$sheet | Add-Member ScriptMethod Range {
    param($Address)
    $this.Calls++
    if ($this.Reject -gt 0) {
        $this.Reject--
        throw [Runtime.InteropServices.COMException]::new('Busy', -2147418111)
    }
    return $this.Cell
}
$sheets = [pscustomobject]@{Sheet=$sheet}
$sheets | Add-Member ScriptMethod Item { param($Name) $this.Sheet }
$book = [pscustomobject]@{Worksheets=$sheets}
$sheet.Reject=1
$read = Get-Cell 'Plan!K14'
if (![object]::ReferenceEquals($read,$cell) -or $sheet.Calls -ne 2) {throw 'Read-only retry'}
foreach ($change in @(
    @{Name='HasFormula'; Value=$true},@{Name='HasFormula'; Value=$null},
    @{Name='Locked'; Value=$true},@{Name='CountLarge'; Value=2},
    @{Name='Coordinates'; Value='$K$15'}
)) {
    $name=$change.Name
    $before=$cell.$name
    $cell.$name=$change.Value
    $calls=$sheet.Calls
    Assert-Rejected { Get-Cell 'Plan!K14' } 'Zelladresse'
    if ($sheet.Calls -ne $calls + 1) {throw 'Retried permanent error'}
    $cell.$name=$before
}
Assert-Rejected { Get-Cell 'Other!K14' } 'Zelladresse'
if ($PSVersionTable.PSEdition -eq 'Desktop' -or $IsWindows) {
    . (Get-Definition 'KlimaHaus-Statik.ps1' 'New-DraftMessageFilter')
    $first = New-DraftMessageFilter
    try {
        $filter = New-DraftMessageFilter
        try {
            if ($filter.RetryRejectedCall([IntPtr]::Zero,0,1) -ne 350 -or
                $filter.RetryRejectedCall([IntPtr]::Zero,7900,2) -ne 350 -or
                $filter.RetryRejectedCall([IntPtr]::Zero,8000,2) -ne -1 -or
                $filter.RetryRejectedCall([IntPtr]::Zero,0,3) -ne -1 -or $filter.Delays -ne 2) {
                throw 'COM wait limit'
            }
        } finally {
            $filter.Dispose()
            $filter.Dispose()
        }
    } finally { $first.Dispose() }
}
"BP-EXCEL-SESSION $($PSVersionTable.PSVersion) 3 12 1 6 OK"
