# Windows PowerShell 5.1 and PowerShell 7. Pure checks on deterministic
# sample properties. No Excel instance or file is opened by the bridge.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$source = Join-Path (Split-Path -Parent $PSScriptRoot) 'KlimaHaus-Pruefkopie.ps1'
$tokens = $null
$parseErrors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($source, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw 'PowerShell syntax' }
foreach ($name in @('Assert-Session','Test-Session','Test-Busy','Read-Result','Read-Measurement','New-VerificationCopy')) {
    $parts = @($ast.FindAll({param($a)
        $a -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -ceq $name
    },$true))
    if ($parts.Count -ne 1) { throw "Bridge function $name" }
    . ([ScriptBlock]::Create($parts[0].Extent.Text))
}
class KhExcelInstance {
    static [uint32] Pid([int]$hwnd) {return [uint32]$hwnd}
}
function New-TestSession {
    $script:instance = 7
    $script:probe = [pscustomobject]@{FullName='Synthetic'}
    $script:excel = [pscustomobject]@{
        Hwnd=7;Workbooks=[pscustomobject]@{Count=1};Visible=$false
        EnableEvents=$false;AutomationSecurity=3
    }
    $script:book = [pscustomobject]@{
        ReadOnly=$true;FullName='Synthetic';VBASigned=$true
        Worksheets=[pscustomobject]@{Count=93};Sheets=[pscustomobject]@{Count=98}
    }
    $script:checkCopy=$false
    $script:owned=$true
    $script:reads=0
}
function Confirm-Rejection([string]$reason) {
    $failure=$null
    try { Test-Session } catch { $failure=$_.Exception.Message }
    if ($failure -cne "Session $reason") { throw "Expected $reason, got $failure" }
}
New-TestSession
Test-Session
foreach ($test in @(
    @{reason='ownership'; change={$script:owned=$false}}
    @{reason='process'; change={$excel.Hwnd=8}}
    @{reason='workbook count'; change={$excel.Workbooks.Count=2}}
    @{reason='visibility'; change={$excel.Visible=$true}}
    @{reason='events'; change={$excel.EnableEvents=$true}}
    @{reason='macro security'; change={$excel.AutomationSecurity=1}}
    @{reason='read-only'; change={$book.ReadOnly=$false}}
    @{reason='VBA signature flag'; change={$book.VBASigned=$false}}
    @{reason='path'; change={$book.FullName='synthetic'}}
    @{reason='worksheet count'; change={$book.Worksheets.Count=94}}
    @{reason='sheet count'; change={$book.Sheets.Count=97}}
)) {
    New-TestSession
    & $test.change
    Confirm-Rejection $test.reason
}
# The second opening reads Excel's signature indicator as data only.
New-TestSession
$checkCopy=$true
$book.VBASigned=$false
Test-Session
$book.ReadOnly=$false
Confirm-Rejection 'read-only'
New-TestSession
$book | Add-Member -Force ScriptProperty VBASigned {
    $script:reads++
    if ($script:reads -eq 1) { return $null }
    return $true
}
Test-Session
if ($reads -ne 2) { throw 'Missing property was not checked again' }
New-TestSession
$book | Add-Member -Force ScriptProperty VBASigned {
    $script:reads++
    if ($script:reads -eq 1) { return $false }
    return $true
}
Confirm-Rejection 'VBA signature flag'
if ($reads -ne 1) { throw 'Retried signature mismatch' }
New-TestSession
$book | Add-Member -Force ScriptProperty VBASigned {
    $script:reads++
    $excel.EnableEvents=$true
    return $null
}
Confirm-Rejection 'events'
if ($reads -ne 1) { throw 'Expected a full session recheck' }
New-TestSession
$book | Add-Member -Force ScriptProperty VBASigned { $script:reads++;return $null }
$failure=$null
try { Test-Session } catch { $failure=$_.Exception.Message }
if ($reads -ne 6 -or $failure -cne 'Pending COM read: signature flag') { throw 'Permanent missing flag' }
# Recalculate and read a synthetic set without entering the save routine.
New-TestSession
$measure=$true
$ReadRole='Original'
$expected='F'*64
$script:rebuilds=0
$excel | Add-Member NoteProperty Ready $true
$excel | Add-Member NoteProperty CalculationState 0
$excel | Add-Member ScriptMethod CalculateFullRebuild { $script:rebuilds++ }
function Wait-Calculation {Test-Session}
function Get-InputCell([string]$Address) {
    switch ($Address) {
        'Sheet!A1' { return [pscustomobject]@{HasFormula=$false;Value2=$null} }
        'Sheet!A2' { return [pscustomobject]@{HasFormula=$false;Value2=$false} }
        'Sheet!A3' { return [pscustomobject]@{HasFormula=$false;Value2=[double]0} }
        'Sheet!A4' { return [pscustomobject]@{HasFormula=$true;Value2=[string]''} }
        'Sheet!A5' { return [pscustomobject]@{HasFormula=$true;Value2=[int]-2146826246} }
        default { throw 'Address' }
    }
}
$info=[pscustomobject]@{inputs=@('Sheet!A1','Sheet!A2','Sheet!A3');results=@('Sheet!A4','Sheet!A5')}
$m=Read-Measurement
if ($rebuilds -ne 1 -or $m.role -cne 'Original' -or $m.sha256 -cne $expected -or
    $m.inputs.Count -ne 3 -or $m.results.Count -ne 2 -or $null -ne $m.inputs[0].value -or
    $m.inputs[1].value -isnot [bool] -or $m.inputs[1].value -or $m.inputs[2].value -isnot [double] -or
    $m.results[0].value -isnot [string] -or $m.results[1].error -cne '#N/A') { throw 'Measured types' }
$info.inputs=@()
$info.results=@('Sheet!A4')
$m=Read-Measurement
if ($m.inputs -isnot [array] -or $m.inputs.Count -or $m.results -isnot [array] -or $m.results.Count -ne 1) {throw 'Arrays'}
$failure=$null
try {New-VerificationCopy} catch {$failure=$_.Exception.Message}
if ($failure -cne 'Read-only action') {throw 'Write guard'}
$info.results=@('Sheet!A1')
$failure=$null
try {Read-Measurement} catch {$failure=$_.Exception.Message}
if ($failure -cne 'Expected a different cell type') {throw 'Wrong type'}
$info.results=@('Sheet!A4','Sheet!A4')
$failure=$null
try {Read-Measurement} catch {$failure=$_.Exception.Message}
if ($failure -cne 'Duplicate result') {throw 'Duplicate'}
Write-Output "BP-SESSION-OK"
