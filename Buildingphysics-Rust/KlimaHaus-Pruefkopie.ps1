# Windows bridge for explicit verification copies and read-only comparisons.
# Invoked only after Rust has compared the three files and vetted the package.
# Never attach to a running instance. Never save the input workbook.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Imported,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$Digest,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$ImportDigest,
    [ValidatePattern('^[0-9a-fA-F]{64}$')][string]$CopyDigest,
    [ValidateSet('Original','Imported')][string]$ReadRole
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$checkCopy = $PSBoundParameters.ContainsKey('CopyDigest')
$measure = $PSBoundParameters.ContainsKey('ReadRole')
if ($measure -and $checkCopy) { throw 'Conflicting actions' }
$expected = if ($checkCopy) { $CopyDigest } else { $ImportDigest }
$script:lastAddress = 'Input'
$script:phase = 'Preflight'
$owned = $false
$excel = $null
$book = $null
function Assert-Local([IO.FileSystemInfo]$Item) {
    if ($Item.FullName -notmatch '^[A-Za-z]:\\' -or
        ([IO.DriveInfo]::new($Item.FullName.Substring(0,3))).DriveType -ne [IO.DriveType]::Fixed) { throw 'Local disk required' }
    $p = $Item
    while ($null -ne $p) {
        if ($p.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Link' }
        if ($p -is [IO.FileInfo]) { $p = $p.Directory } else { $p = $p.Parent }
    }
}
function Read-Plan {
    if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') { throw 'STA' }
    Assert-Local $probe
    Assert-Local $manifest
    $volumes = @($manifest.Directory.Root.FullName, [IO.Path]::GetPathRoot([IO.Path]::GetTempPath()))
    foreach ($volume in $volumes) {
        if (([IO.DriveInfo]::new($volume)).AvailableFreeSpace -lt (6 * $probe.Length + 32MB)) { throw 'Free space for Excel' }
    }
    if ($probe.Extension -ine '.xlsm' -or $probe.Length -gt 64MB -or $manifest.Length -gt 8MB -or
        (Get-FileHash -LiteralPath $probe.FullName).Hash -ne $expected -or
        (Get-FileHash -LiteralPath $manifest.FullName).Hash -ne $Digest) { throw 'Input' }
    if ($checkCopy) {
        if ($probe.FullName -cne $dest -or $CopyDigest -eq $ImportDigest) { throw 'Verification copy' }
    } elseif (Test-Path -LiteralPath $dest) { throw 'Destination' }
    $streams = @(Get-Item -LiteralPath $probe.FullName -Stream '*')
    if (!$streams.Count -or @($streams | Where-Object { $_.Stream -ieq 'Zone.Identifier' }).Count) { throw 'File origin' }
    $data = Get-Content -LiteralPath $manifest.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($measure) {
        if ($data.schema -cne 'kionov.klimahaus.measure/1' -or $data.version -cne '1.3.7' -or
            $data.original_sha256 -eq $data.import_sha256 -or $data.results.Count -ne 154 -or
            $data.inputs.Count -gt 4096 -or $data.inputs -isnot [array] -or $data.results -isnot [array] -or
            $data.layout -cnotin 'launcher','excel' -or
            ($ReadRole -ceq 'Original' -and $data.original_sha256 -ne $expected) -or
            ($ReadRole -ceq 'Imported' -and $data.import_sha256 -ne $expected)) { throw 'Measurement' }
        if ($ReadRole -cnotin 'Original','Imported') { throw 'Role' }
        return $data
    }
    if ($data.schema -cne 'kionov.klimahaus.return-plan/1' -or $data.version -cne '1.3.7' -or
        $data.written -ne $false -or $data.approved -ne $false -or $data.import_sha256 -ne $ImportDigest -or
        $data.original_sha256 -eq $ImportDigest -or $data.entries.Count -lt 1 -or $data.entries.Count -gt 4096 -or $data.results.Count -ne 154) { throw 'Plan' }
    $direct = @($data.entries | Where-Object { $_.action -cin 'electric_off','clear_power' })
    if ($data.layout -ceq 'excel') {
        if ($data.export_version -cne 'versione: 1.3.7' -or
            ($direct.Count -and ($direct.Count -ne 2 -or $direct[0].action -cne 'electric_off' -or $direct[1].action -cne 'clear_power')) -or
            @($data.entries | Where-Object { $_.action -cnotin 'windows','types','auxiliary','ground','electric_off','clear_power','empty_text' }).Count) { throw '17 sheets' }
    } elseif ($data.layout -cne 'launcher' -or $data.export_version -cne '1.3.7' -or $direct.Count) { throw '16 sheets' }
    return $data
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class KhExcelInstance {
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr handle, out uint pid);
 public static uint Pid(int hwnd){uint pid; GetWindowThreadProcessId(new IntPtr(hwnd),out pid); return pid;}
}
"@
# A rejected read-only COM query may be retried. A positive mismatch never
# may. Do not retry an edit, the save, or an entire Excel session here.
function Assert-Session {
    if (!$owned) { throw 'Session ownership' }
    $hwnd = $excel.Hwnd
    if ($null -eq $hwnd) { throw 'Pending COM read: window' }
    if (!$hwnd -or [KhExcelInstance]::Pid($hwnd) -ne $instance) { throw 'Session process' }
    $count = $excel.Workbooks.Count
    if ($null -eq $count) { throw 'Pending COM read: workbook count' }
    if ($count -ne 1) { throw 'Session workbook count' }
    $visible = $excel.Visible
    if ($null -eq $visible) { throw 'Pending COM read: visibility' }
    if ($visible -isnot [bool] -or $visible) { throw 'Session visibility' }
    $events = $excel.EnableEvents
    if ($null -eq $events) { throw 'Pending COM read: events' }
    if ($events -isnot [bool] -or $events) { throw 'Session events' }
    $security = $excel.AutomationSecurity
    if ($null -eq $security) { throw 'Pending COM read: macro security' }
    if ($security -ne 3) { throw 'Session macro security' }
    $readOnly = $book.ReadOnly
    if ($null -eq $readOnly) { throw 'Pending COM read: read-only' }
    if ($readOnly -isnot [bool] -or !$readOnly) { throw 'Session read-only' }
    $path = $book.FullName
    if ($null -eq $path) { throw 'Pending COM read: path' }
    if ($path -cne $probe.FullName) { throw 'Session path' }
    if (!$checkCopy) {
        $signed = $book.VBASigned
        if ($null -eq $signed) { throw 'Pending COM read: signature flag' }
        if ($signed -isnot [bool] -or !$signed) { throw 'Session VBA signature flag' }
    }
    $worksheets = $book.Worksheets.Count
    if ($null -eq $worksheets) { throw 'Pending COM read: worksheet count' }
    if ($worksheets -ne 93) { throw 'Session worksheet count' }
    $sheets = $book.Sheets.Count
    if ($null -eq $sheets) { throw 'Pending COM read: sheet count' }
    if ($sheets -ne 98) { throw 'Session sheet count' }
}
function Test-Session {
    for ($attempt=0; $attempt -lt 6; $attempt++) {
        try {
            Assert-Session
            return
        } catch {
            if ($attempt -ge 5 -or ($_.Exception.Message -cnotlike 'Pending COM read: *' -and !(Test-Busy $_.Exception))) { throw }
            Start-Sleep -Milliseconds 650
        }
    }
}
function Get-InputCell([string]$Name) {
    $script:lastAddress=$Name
    $parts=$Name.Split('!')
    if($parts.Length -ne 2 -or $parts[0].Length -gt 31 -or $parts[1] -cnotmatch '^[A-Z]{1,3}[1-9][0-9]{0,6}$'){throw "Address $Name"}
    for($attempt=0;$attempt -lt 6;$attempt++){
        try {
            $sheet=$book.Worksheets.Item([string]$parts[0])
            if($sheet.Name -cne $parts[0]){throw 'Worksheet'}
            $r=$sheet.Range([string]$parts[1])
            if($null -eq $r -or $r.CountLarge -ne 1){throw 'Range'}
            $addr=[string]$r.Address()
            if($addr.Replace('$','') -cne $parts[1] -or $r.Parent.Name -cne $parts[0]){throw 'Adresse'}
            if($null -eq $r.HasFormula){throw 'Formula state'}
            return ,$r
        } catch {
            if($attempt -ge 5){throw}
            Start-Sleep -Milliseconds 650
        }
    }
    throw "Cell unavailable $Name"
}
function Test-Number([object]$Value,[object]$Expected) {
    return ($Value -is [double] -and ![double]::IsNaN($Value) -and ![double]::IsInfinity($Value) -and [math]::Abs($value-[double]$Expected) -le [math]::Max(1e-8,[math]::Abs([double]$Expected)*1e-10))
}
function Test-Match($Value, $Expected) {
    if ($null -eq $Expected){return $null -eq $Value}
    if ($Expected -is [bool]){return $Value -is [bool] -and $Value -eq $Expected}
    if ($Expected -is [string]){return $Value -is [string] -and $Value -ceq $Expected}
    return (Test-Number $Value $Expected)
}

# Windows PowerShell 5.1 uses Decimal for JSON fractions. Never coerce
# a string or boolean into a numeric declaration.
function Test-NumericInput($Value) {
    return (($Value -is [decimal] -or $Value -is [double] -or $Value -is [long] -or $Value -is [int]) -and [math]::Abs([double]$Value) -lt 1e15)
}
# Preserve the source binary64 value through Windows PowerShell 5.1.
function Get-ExactNumber($Entry) {
    $v = $Entry.value
    if (!(Test-NumericInput $v) -or $Entry.bits -isnot [string] -or $Entry.bits -cnotmatch '^[A-F0-9]{16}$') { throw 'Number' }
    $bytes = [BitConverter]::GetBytes([Convert]::ToUInt64($Entry.bits,16))
    $exact = [BitConverter]::ToDouble($bytes,0)
    if (!(Test-NumericInput $exact) -or
        [math]::Abs($exact-[double]$v) -gt [math]::Max(1e-28,1e-15*[math]::Abs($exact))) { throw 'Number does not match' }
    return $exact
}
# Check every address before the first edit and again immediately before use.
# Only the explicitly checked resets can affect a nonempty target.
# Only retry read-only validation when a busy Excel rejects a COM query.
# The assignment, ClearContents and SaveCopyAs are each issued at most once.
function Test-Busy([Exception]$Failure) {
    for ($cause = $Failure; $null -ne $cause; $cause = $cause.InnerException) {
        if ($cause.HResult -in @(-2147418111, -2147417846, -2146777998)) { return $true }
    }
    return $false
}
function Get-Target($Entry) {
    for ($attempt=0; $attempt -lt 6; $attempt++) {
        try {
            $checked = Read-Target $Entry
            if ($null -eq $checked) { throw 'Target unavailable' }
            return ,$checked
        } catch {
            if ($attempt -ge 5 -or !(Test-Busy $_.Exception)) { throw }
            Start-Sleep -Milliseconds 650
        }
    }
}
function Read-Target($Entry) {
    $key = [string]$Entry.xlsm
    $v = $Entry.value
    $cell = Get-InputCell $key
    if ($cell.HasFormula -ne $false -or $cell.Locked -ne $false) { throw 'Input protection' }
    if ($Entry.action -ceq 'auxiliary') {
        if ($key -cne 'Elektr Ener - Ausil elettrici!E85' -or $cell.MergeCells -ne $false -or
            $null -ne $v -or !(Test-Number $cell.Value2 3)) { throw 'E85' }
        return ,$cell
    }
    if ($Entry.action -ceq 'clear_power') {
        $raw = $cell.Value2
        if ($info.layout -cne 'excel' -or $key -cne 'Heizanlagen - Riscaldamento!J198' -or
            $Entry.xlsx -cne 'Heizanlagen - Riscaldamento!C99' -or $cell.MergeCells -ne $false -or
            $null -ne $v -or $raw -isnot [bool] -or $raw) { throw 'J198' }
        return ,$cell
    }
    if ($Entry.action -ceq 'ground') {
        if ($null -ne $v -or $key -cnotmatch '^calc boden-terr\(det\)!([G-M])(19|20)$') { throw 'Ground input' }
        $col = $Matches[1]
        $y = $Matches[2]
        $got = $cell.Value2
        if ($got -isnot [int] -or $got -ge -2146800000 -or ($got -band 65535) -ne 2042) { throw 'Expected #N/A' }
        if ($col -ceq 'M') {
            if ($cell.MergeCells -ne $true) { throw 'Ground merge' }
            $area = $cell.MergeArea
            if ($area.Locked -ne $false -or $area.HasFormula -ne $false -or $area.CountLarge -ne 2 -or
                $area.Address().Replace('$','') -cne ('M'+$y+':N'+$y) -or $excel.WorksheetFunction.CountA($area) -ne 1) { throw 'Ground area' }
            return ,$area
        }
        if ($cell.MergeCells -ne $false) { throw 'Ground merge' }
        return ,$cell
    }
    if ($null -ne $cell.Value2 -or $null -eq $v -or $excel.WorksheetFunction.CountA($cell) -ne 0) { throw 'Expected blank' }
    if ($Entry.action -ceq 'empty_text') {
        # Only a missing input which was the template's literal empty string.
        # Excel stores an apostrophe prefix separately from the cell value.
        $shape=$cell.MergeArea.Address().Replace('$','')
        $first=$key -ceq 'Allg. Daten - dati generali!C12' -and $Entry.xlsx -ceq 'Daten!C406' -and $shape -ceq 'C12:D12'
        $second=$key -ceq 'Allg. Daten - dati generali!F12' -and $Entry.xlsx -ceq 'Daten!C407' -and $shape -ceq 'F12:G12'
        if ($info.layout -cne 'excel' -or !($first -or $second) -or $v -isnot [string] -or $v.Length -ne 0 -or
            $cell.MergeCells -ne $true -or $excel.WorksheetFunction.CountA($cell.MergeArea) -ne 0) {throw 'Expected empty text'}
        return ,$cell
    }
    if ($v -is [string] -and ($v -match '^\s*[=+@''-]|[\x00-\x1f]' -or !$v.Trim().Length -or $v.Length -gt 2048)) { throw 'Unsafe text' }
    $numeric = Test-NumericInput $v
    if ($numeric) { $v = Get-ExactNumber $Entry }
    $ok = switch -CaseSensitive ($Entry.action) {
        'transfer' {
            $key -cmatch '^(Betrieb-Esercizio|Investition-Investimento|Daten-Dati|Gesamtkosten-Costi globali)![A-Z]{1,3}[1-9][0-9]{0,5}$' -and
            $key -cne 'Daten-Dati!D22' -and $Entry.xlsx -cmatch '^Costi-Benefici!B[1-9][0-9]{0,3}$' -and
            $Entry.xlsx -cne 'Costi-Benefici!B546' -and ($numeric -or $v -is [string] -or $v -is [bool])
        }
        'market_rate' { $key -ceq 'Daten-Dati!D22' -and $numeric }
        'area' { $key -ceq 'Solaranlage - Impianti solari!J40' -and $numeric -and $v -gt 0 }
        'renewable_factor' { $key -ceq 'Heizanlagen - Riscaldamento!K189' -and $numeric -and $v -ge 0 }
        'efficient_district' { $key -ceq 'Heizanlagen - Riscaldamento!L191' -and $v -is [bool] }
        'public_use' { $key -ceq "Objektdaten - dati dell'oggetto!J6" -and $v -is [bool] }
        'types' {
            $key -cmatch '^([1-9]|[12][0-9]|30)!P6$' -and $v -is [string] -and
            $cell.MergeCells -eq $true -and $cell.MergeArea.Address() -ceq '$P$6:$V$7'
        }
        'electric_off' {
            $info.layout -ceq 'excel' -and $key -ceq 'Heizanlagen - Riscaldamento!L197' -and
            $Entry.xlsx -ceq 'Heizanlagen - Riscaldamento!C98' -and $cell.MergeCells -eq $false -and $v -is [bool] -and !$v
        }
        'windows' { $key -cmatch '^Fenster-finestre!A[BC](19|34)$' -and $cell.MergeCells -eq $false -and $v -is [bool] -and !$v }
        default { $false }
    }
    if (!$ok) { throw 'Not an approved target' }
    return ,$cell
}
function Test-Value($Entry) {
    for ($attempt=0; $attempt -lt 6; $attempt++) {
        try { Assert-Value $Entry; return } catch {
            if ($attempt -ge 5 -or !(Test-Busy $_.Exception)) { throw }
            Start-Sleep -Milliseconds 650
        }
    }
}
function Assert-Value($Entry) {
    $cell = Get-InputCell $Entry.xlsm
    if ($Entry.action -ceq 'empty_text' -and ($cell.Value2 -isnot [string] -or $cell.Value2.Length -ne 0 -or
        $excel.WorksheetFunction.CountA($cell.MergeArea) -ne 1)) {throw 'Empty text read back'}
    if ($cell.HasFormula -ne $false -or $cell.Locked -ne $false -or !(Test-Match $cell.Value2 $Entry.value) -or
        ($null -eq $Entry.value -and $excel.WorksheetFunction.CountA($cell.MergeArea) -ne 0)) { throw 'Read back' }
}
# Test the running Excel engine, not its product name. Two sessions
# with the same build can expose different worksheet functions.
function Assert-KlimaHausLookup($Application) {
    $ok = $false
    try {
        $v = $Application.WorksheetFunction.XLookup(17, [double[]]@(17), [double[]]@(137))
        $ok = $v -is [double] -and $v -eq 137
    } catch { $ok = $false }
    if (!$ok) {
        throw 'XLOOKUP - XVERWEIS ist in dieser Excel-Sitzung nicht verfuegbar. Excel-Version und Aktivierung pruefen. / CERCA.X non disponibile in questa sessione di Excel. Verificare versione e attivazione.'
    }
}
function Wait-Calculation {
    Start-Sleep -Milliseconds 2400
    for ($i=0; $i -lt 60; $i++) {
        if ($excel.Ready -and $excel.CalculationState -eq 0) { Test-Session; return }
        Start-Sleep -Milliseconds 500
    }
    throw 'Recalculation'
}

function Read-Result([string]$Address, [bool]$inputCell = $false) {
    for ($attempt=0; $attempt -lt 6; $attempt++) {
        try {
            $cell = Get-InputCell $Address
            if ($cell.HasFormula -ne (!$inputCell)) { throw 'Expected a different cell type' }
            $v = $cell.Value2
            if ($null -eq $v -and $inputCell) { return [ordered]@{xlsm=$Address;value=$null} }
            if ($null -eq $v) { throw 'Missing result' }
            if ($v -is [int] -and $v -lt -2146800000) {
                $code = switch ($v -band 65535) {
                    2000 { '#NULL!' }
                    2007 { '#DIV/0!' }
                    2015 { '#VALUE!' }
                    2023 { '#REF!' }
                    2029 { '#NAME?' }
                    2036 { '#NUM!' }
                    2042 { '#N/A' }
                    default { throw 'Unrecognized Excel error' }
                }
                return [ordered]@{xlsm=$Address;value=$null;error=$code}
            }
            if ($v -isnot [double] -and $v -isnot [bool] -and $v -isnot [string]) { throw 'Result type' }
            return [ordered]@{xlsm=$Address;value=$v}
        } catch {
            if ($attempt -ge 5 -or !(Test-Busy $_.Exception)) { throw }
            Start-Sleep -Milliseconds 650
        }
    }
}

# The second instance checks only the copy just saved and locked by Rust.
# Only addresses are supplied for result cells. Compare actual Excel values
# to the original and the saved values in Rust, without writing the workbook.
function Read-SavedResults {
    $script:phase = 'Reopen'
    [void]$excel.CalculateFullRebuild()
    Wait-Calculation
    foreach ($entry in $info.entries) { Test-Value $entry }
    $values = @()
    $seen = @{}
    foreach ($address in $info.results) {
        if ($seen.ContainsKey($address)) { throw 'Duplicate result' }
        $seen[$address] = $true
        $values += (Read-Result $address)
    }
    Test-Session
    if (!$excel.Ready -or $excel.CalculationState -ne 0) { throw 'Excel calculation' }
    return [ordered]@{inputs=$info.entries.Count;vba_signed=[bool]$book.VBASigned;results=$values}
}

# Read each unchanged source independently. The address list contains
# no expected values. This branch has no editing or saving operation.
function Read-Measurement {
    $script:phase = 'Measure-'+$ReadRole
    [void]$excel.CalculateFullRebuild()
    Wait-Calculation
    $seen = @{}
    $fields = @(
        foreach ($address in $info.inputs) {
            if ($seen.ContainsKey($address)) { throw 'Duplicate input' }
            $seen[$address] = $true
            Read-Result $address $true
        }
    )
    $values = @(
        foreach ($address in $info.results) {
            if ($seen.ContainsKey($address)) { throw 'Duplicate result' }
            $seen[$address] = $true
            Read-Result $address
        }
    )
    Test-Session
    if (!$excel.Ready -or $excel.CalculationState -ne 0) { throw 'Excel calculation' }
    return [ordered]@{role=$ReadRole;sha256=$expected;inputs=$fields;results=$values}
}

function New-VerificationCopy {
    if ($measure -or $checkCopy) { throw 'Read-only action' }
    $excel.Calculation = -4135
    $excel.CalculateFull()
    Wait-Calculation
    $seen = @{}
    $n = 0
    foreach ($entry in $info.entries) {
        if ($seen.ContainsKey($entry.xlsm)) { throw 'Duplicate' }
        $seen[$entry.xlsm] = $true
        $null = Get-Target $entry
        if ($entry.action -ceq 'ground') { $n++ }
    }
    if ($n -ne 0 -and ($n -ne 14 -or !(Test-Number (Get-InputCell 'calc boden-terr(det)!G6').Value2 2) -or
        !(Test-Number (Get-InputCell 'calc boden-terr(det)!G7').Value2 2))) { throw 'Incomplete ground block' }
    Test-Session
    $script:phase = 'Apply'
    foreach ($entry in $info.entries) {
        $cell = Get-Target $entry
        $v = $entry.value
        if ($null -eq $v) { [void]$cell.ClearContents() }
        elseif ($entry.action -ceq 'empty_text') { $cell.Value2 = "'" }
        elseif ($v -is [string]) { $cell.Value2 = [string]$v }
        elseif ($v -is [bool]) { $cell.Value2 = [bool]$v }
        else { $cell.Value2 = [double](Get-ExactNumber $entry) }
        Test-Value $entry
    }
    Test-Session
    $script:phase = 'Calculate'
    $script:lastAddress = 'Excel'
    $excel.Calculation = -4105
    $excel.CalculateFull()
    Wait-Calculation
    foreach ($entry in $info.entries) { Test-Value $entry }
    Test-Session
    $script:lastAddress = 'SaveCopyAs'
    if ($excel.CalculationState -ne 0 -or !$excel.Ready -or $excel.Calculation -ne -4105 -or
        (Test-Path -LiteralPath $dest) -or (Get-FileHash -LiteralPath $probe.FullName).Hash -ne $ImportDigest) { throw 'Copy' }
    [void]$book.SaveCopyAs($dest)
    Test-Session
    $result = Get-Item -LiteralPath $dest
    Assert-Local $result
    if ($result.Length -lt 1MB -or $result.Length -gt 64MB -or $result.Directory.FullName -ne $manifest.Directory.FullName) { throw 'Output' }
}

try {
    $probe = Get-Item -LiteralPath $Imported
    $name = if ($measure) { 'Messadressen.json' } else { 'Ergaenzungsplan.json' }
    $manifest = Get-Item -LiteralPath (Join-Path $PSScriptRoot $name)
    $dest = Join-Path $PSScriptRoot 'Pruefkopie.xlsm'
    $info = Read-Plan
    $script:lastAddress = 'Excel'
    $existing = @(Get-Process EXCEL -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
    $started = [DateTime]::UtcNow
    try {
        $excel = New-Object -ComObject Excel.Application
        $instance = [KhExcelInstance]::Pid($excel.Hwnd)
        if (!$instance -or $instance -in $existing -or $excel.Workbooks.Count -ne 0 -or $excel.Visible) { throw 'Separate hidden Excel required' }
        $proc = Get-Process -Id $instance
        if ($proc.ProcessName -ine 'EXCEL' -or $proc.StartTime.ToUniversalTime() -lt $started.AddSeconds(-1)) { throw 'New process required' }
        $owned = $true
        $excel.EnableEvents = $false
        $excel.DisplayAlerts = $false
        $excel.ScreenUpdating = $false
        $excel.AutomationSecurity = 3
        if ($excel.AutomationSecurity -ne 3 -or $excel.EnableEvents -or $excel.Workbooks.Count -ne 0) { throw 'Macro security' }
        $missing = [Type]::Missing
        [void]$excel.Workbooks.Open($probe.FullName,0,$true,$missing,$missing,$missing,$true,$missing,$missing,$missing,$false,$missing,$false)
        for ($i=0; $i -lt 50; $i++) {
            Start-Sleep -Milliseconds 400
            if ($excel.Workbooks.Count -ne 1) { continue }
            $book = $excel.Workbooks.Item(1)
            if ($book.ReadOnly -and $book.Worksheets.Count -eq 93 -and $book.FullName -eq $probe.FullName) { break }
        }
        Test-Session
        if ((Get-InputCell 'Allg. Daten - dati generali!E13').Value2 -cne $info.project -or
            (Get-InputCell 'Allg. Daten - dati generali!K4').Value2 -ne '1.3.7') { throw 'Project or version' }
        $script:phase = 'XLOOKUP'
        Assert-KlimaHausLookup $excel
        if ($measure) { $readBack = Read-Measurement }
        elseif ($checkCopy) { $readBack = Read-SavedResults }
        else { New-VerificationCopy }
        $build = [string]$excel.Version + '.' + [string]$excel.Build
    } finally {
        if ($owned) {
            if (($null -ne $book) -and $book.ReadOnly -and $book.FullName -eq $probe.FullName -and
                [KhExcelInstance]::Pid($excel.Hwnd) -eq $instance -and !$excel.Visible -and $excel.Workbooks.Count -eq 1) {
                $book.Close($false)
                $book = $null
            }
            if ($excel.Workbooks.Count -eq 0 -and !$excel.Visible -and [KhExcelInstance]::Pid($excel.Hwnd) -eq $instance) {
                $excel.Quit()
                [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($excel)
            } else { throw 'Excel session changed' }
        }
    }
    if ((Get-FileHash -LiteralPath $probe.FullName).Hash -ne $expected) { throw 'Input SHA-256' }
    if ($measure) {
        Write-Output ("BP-MEASURE-OK "+$build+" "+$expected+" "+(ConvertTo-Json -InputObject $readBack -Depth 6 -Compress))
    } elseif ($checkCopy) {
        Write-Output ("BP-REOPEN-OK "+$build+" "+$expected+" "+(ConvertTo-Json -InputObject $readBack -Depth 6 -Compress))
    } else {
        Write-Output ("BP-COPY-OK "+$build+" "+(Get-FileHash -LiteralPath $dest).Hash)
    }
} catch {
    $detail = ($_.Exception.Message -replace '[\r\n]',' ')
    Write-Output ("BP-COPY-ERROR "+$script:phase+" "+$script:lastAddress+" / "+$_.InvocationInfo.ScriptLineNumber+" / "+$detail)
    exit 1
}
