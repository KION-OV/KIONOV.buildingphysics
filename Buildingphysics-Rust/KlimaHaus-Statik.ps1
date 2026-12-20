#requires -Version 5.1
# One new, unregistered Excel work copy. No changes to the installed template,
# an open user session, the registered projects or the Excel Trust Center.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Vorlage,
    [Parameter(Mandatory)][string]$Plan,
    [Parameter(Mandatory)][string]$PlanSHA256,
    [Parameter(Mandatory)][string]$Ausgabe
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
# Windows PowerShell 5.1 can round a JSON decimal a second time on the way
# to Excel. New plans carry the original binary64 bits inside the verified
# SHA-256 payload. Always check the numeric token before using those bits.
function Get-KlimaHausPlanNumber {
    param($Document,[string]$Address,[double]$Value)
    if ([double]::IsNaN($Value) -or [math]::Abs($Value) -ge 1e15) {throw "Zahl / Numero $Address"}
    $column=$Document.PSObject.Properties['Zahlen64']
    if ($null -eq $column) {return $Value} # prior plans
    if ($null -eq $column.Value) {throw 'Zahlen64'}
    $item=$column.Value.PSObject.Properties[$Address]
    if ($null -eq $item -or $item.Name -cne $Address -or $item.Value -isnot [string] -or
        $item.Value -cnotmatch '^[0-9A-F]{16}$') {throw "Zahlen64 $Address"}
    $bytes=[BitConverter]::GetBytes([Convert]::ToUInt64($item.Value,16))
    $exact=[BitConverter]::ToDouble($bytes,0)
    if ([double]::IsNaN($exact) -or [math]::Abs($exact) -ge 1e15 -or
        [math]::Abs($exact-$Value) -gt [math]::Max(1e-28, 1e-15*[math]::Abs($exact))) {
        throw "Zahlen64 $Address"
    }
    return $exact
}
# Both adapters resolve the same local resource. Only the macro-disabled
# read-only draft needs a write to E:F. In the Launcher, VBA loads the hours.
function Get-KlimaHausStationHours($Document,[string]$Directory) {
    $record=$Document.PSObject.Properties['Stundenklima']
    if ($null -eq $record) {return}
    $name=$record.Value.source.station
    $digest=$record.Value.source.sha256
    $height=[double]$record.Value.correction_m
    if ($name -isnot [string] -or $name.Length -gt 100 -or $name -cne $name.Trim() -or
        $name -cnotmatch "^[\p{L} '-]+$" -or $name -eq 'User' -or
        $digest -cnotmatch '^[a-f0-9]{64}$' -or [double]::IsNaN($height) -or
        [math]::Abs($height) -gt 19000 -or $Directory.StartsWith('\\')) {throw 'Klima / Clima'}
    $file=Get-Item -LiteralPath (Join-Path $Directory "clima_$name.csv")
    if ($file.Length -gt 2MB -or $file.Attributes -band [IO.FileAttributes]::ReparsePoint -or
        $file.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Klima / Clima'}
    $raw=[IO.File]::ReadAllBytes($file.FullName)
    $sha=[Security.Cryptography.SHA256]::Create()
    try { $actual=[BitConverter]::ToString($sha.ComputeHash($raw)).Replace('-','') } finally { $sha.Dispose() }
    if ($actual -ne $digest) {throw 'Klima / Clima - SHA256'}
    $rows=[Array]::CreateInstance([object],[int[]]@(8760,2))
    $reader=[IO.StringReader]::new([Text.Encoding]::UTF8.GetString($raw).TrimStart([char]0xfeff))
    $culture=[Globalization.CultureInfo]::InvariantCulture
    $month=1
    try {
        for ($i=0;$i -lt 8760;$i++) {
            $line=$reader.ReadLine()
            $n=$i+1
            if ($n -in 744,1440,2184,2904,3648,4368,5112,5856,6576,7320,8040) {$month++}
            if ($null -eq $line) {throw 'Klima / Clima - 8760'}
            $v=$line.Split(';')
            if ($v.Length -ne 26 -or $v[0] -cne [string]$month -or $v[1] -cne [string]$n) {throw "Klima / Clima - $n"}
            $a=[double]::Parse($v[2].Replace(',','.'),[Globalization.NumberStyles]::Float,$culture)
            $b=[double]::Parse($v[3].Replace(',','.'),[Globalization.NumberStyles]::Float,$culture)
            if ([double]::IsNaN($a) -or [double]::IsNaN($b) -or [math]::Abs($a) -gt 100 -or
                $b -lt -0.01 -or $b -gt 0.1) {throw "Klima / Clima - $n"}
            $rows[$i,0]=$a-0.0065*$height
            $rows[$i,1]=$b
        }
        if ($null -ne $reader.ReadLine()) {throw 'Klima / Clima - 8760'}
    } finally { $reader.Dispose() }
    return ,$rows
}
function Assert-KlimaHausStationHours($Expected,$Cells) {
    if ($Cells.CountLarge -ne 17520 -or $Cells.Locked -ne $false -or
        $Cells.HasFormula -ne $false -or $Cells.MergeCells -ne $false) {throw 'Klima / Clima - E34:F8793'}
    $values=$Cells.Value2
    for ($i=0;$i -lt 8760;$i++) {
        for ($j=0;$j -lt 2;$j++) {
            $v=$values.GetValue(($i+1),($j+1))
            if ($v -isnot [double] -or [double]::IsNaN($v) -or [math]::Abs(($v - $Expected.GetValue($i,$j))) -gt 1e-11) {
                throw "Klima / Clima - $($i+1) / 8760 - Standort und Makros pruefen / Verificare localita e macro"
            }
        }
    }
}
$Vorlage = (Get-Item -LiteralPath $Vorlage).FullName
$Plan = (Get-Item -LiteralPath $Plan).FullName
$Ausgabe = [IO.Path]::GetFullPath($Ausgabe)
if ($Ausgabe.StartsWith('\\') -or $Vorlage.StartsWith('\\') -or $Plan.StartsWith('\\')) { throw 'Lokale Pfade / Percorsi locali' }
if (Test-Path -LiteralPath $Ausgabe) { throw 'Neues Ziel erforderlich / Destinazione occupata' }
$data = [IO.File]::ReadAllBytes($Plan)
$sha = [Security.Cryptography.SHA256]::Create()
try { $digest = [BitConverter]::ToString($sha.ComputeHash($data)).Replace('-','') } finally { $sha.Dispose() }
if ($digest -ne $PlanSHA256) { throw 'Eingabeplan / Piano dati' }
$planDoc = [Text.Encoding]::UTF8.GetString($data) | ConvertFrom-Json
if ($planDoc.Version -ne '1.3.7' -or $Vorlage -notlike '*.xlsm' -or
    $planDoc.Vorlage -ne (Get-FileHash -LiteralPath $Vorlage -Algorithm SHA256).Hash) { throw 'Vorlage / Modello 1.3.7' }
$changes = [ordered]@{}
foreach ($p in $planDoc.Eingaben.PSObject.Properties) {
    $id = $p.Name
    if ($id -cnotmatch '^[^!\[\]?:*\\/]{1,31}![A-Z]{1,3}[1-9][0-9]{0,6}$') { throw "Adresse / Indirizzo $id" }
    $value = $p.Value
    if ($value -is [string]) {
        if ($value -match '^\s*[=+@-]' -or $value.Length -gt 2048 -or $value -match '[\x00-\x09\x0b-\x1f]') { throw "Text / Testo $id" }
    } elseif ($null -ne $value -and $value -isnot [bool]) {
        if ($value -isnot [int] -and $value -isnot [double] -and $value -isnot [long] -and $value -isnot [decimal]) { throw "Zahl / Numero $id" }
        $value = Get-KlimaHausPlanNumber $planDoc $id $value
    }
    $changes.Add($id,$value)
}
if ($changes.Count -gt 50000 -or $changes.Count -lt 1) { throw 'Felder / Campi' }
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
$copy = Join-Path $Ausgabe 'KIONOV-Entwurf.xlsm'
$excel = $null
$book = $null
$owner = $false
$hours=Get-KlimaHausStationHours $planDoc (Join-Path (Split-Path -Parent $Vorlage) 'clima')
$filter = $null
# Office sometimes rejects a call before it has entered Excel. Let OLE wait
# for a bounded time instead of replaying the PowerShell assignment or save.
# This is a calling-thread filter. Restore the prior one on every exit path.
function New-DraftMessageFilter {
    if (-not ('Kionov.KlimaHaus.DraftCalls' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
namespace Kionov.KlimaHaus {
    [ComImport, Guid("00000016-0000-0000-C000-000000000046")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ICalls {
        [PreserveSig] int HandleInComingCall(int kind, IntPtr caller, uint elapsed, IntPtr info);
        [PreserveSig] int RetryRejectedCall(IntPtr callee, uint elapsed, int reason);
        [PreserveSig] int MessagePending(IntPtr callee, uint elapsed, int kind);
    }

    [ComVisible(true), ClassInterface(ClassInterfaceType.None)]
    public sealed class DraftCalls : ICalls, IDisposable {
        [DllImport("ole32.dll")]
        private static extern int CoRegisterMessageFilter(ICalls next, out ICalls prior);
        private ICalls prior;
        private bool installed;
        public int Delays { get; private set; }

        public DraftCalls() {
            if (Thread.CurrentThread.GetApartmentState() != ApartmentState.STA)
                throw new InvalidOperationException("Excel COM STA");
            installed = CoRegisterMessageFilter(this, out prior) == 0;
            if (!installed) throw new InvalidOperationException("Excel COM filter");
        }

        public int HandleInComingCall(int kind, IntPtr caller, uint elapsed, IntPtr info) {
            return 0;
        }
        public int RetryRejectedCall(IntPtr callee, uint elapsed, int reason) {
            if (elapsed >= 8000 || (reason != 1 && reason != 2)) return -1;
            Delays++;
            return 350;
        }
        public int MessagePending(IntPtr callee, uint elapsed, int kind) {
            return 2;
        }
        public void Dispose() {
            if (!installed) return;
            ICalls removed;
            if (CoRegisterMessageFilter(prior, out removed) != 0)
                throw new InvalidOperationException("Excel COM restore");
            installed = false;
            prior = null;
        }
    }
}
'@
    }
    return [Kionov.KlimaHaus.DraftCalls]::new()
}
# Only repeat COM reads rejected while Excel is busy. No cell assignment,
# save or workbook open is retried.
function Test-Busy([Exception]$Failure) {
    for ($cause = $Failure; $null -ne $cause; $cause = $cause.InnerException) {
        if ($cause.HResult -in @(-2147418111, -2147417846, -2146777998)) { return $true }
    }
    return $false
}
function Get-Cell([string]$key) {
    $name,$address = $key.Split('!')
    for ($attempt=0; $attempt -lt 6; $attempt++) {
        try {
            $sheet = $book.Worksheets.Item([string]$name)
            $range = $sheet.Range([string]$address)
            if ($sheet.Name -cne $name -or $null -eq $range -or $range.CountLarge -ne 1 -or
                ([string]$range.Address()).Replace('$','') -cne $address -or
                $range.Parent.Name -cne $name -or $range.HasFormula -ne $false -or $range.Locked -ne $false) {
                throw "Zelladresse oder Schutz / Indirizzo o protezione $key"
            }
            return ,$range
        } catch {
            if ($attempt -ge 5 -or !(Test-Busy $_.Exception)) { throw }
            Start-Sleep -Milliseconds 650
        }
    }
}
function Wait-Calculation([string]$source) {
    for ($i=0; $i -lt 90; $i++) {
        Start-Sleep -Milliseconds 500
        try {
            if (!$excel.Ready -or $excel.CalculationState -ne 0) { continue }
            if ($excel.Workbooks.Count -ne 1 -or $excel.Visible -or $excel.EnableEvents -or $excel.AutomationSecurity -ne 3) {
                throw 'Separate Excel-Instanz / Istanza Excel separata'
            }
            $target = $excel.Workbooks.Item(1)
            if ($target.FullName -ne $source -or $target.Worksheets.Count -ne 93 -or !$target.ReadOnly -or
                $target.Worksheets.Item('Allg. Daten - dati generali').Range('K4').Value2 -ne '1.3.7') {
                throw 'Excel 1.3.7'
            }
            return ,$target
        } catch {
            if (!(Test-Busy $_.Exception)) { throw }
        }
    }
    throw 'Excel 1.3.7 - Berechnung / Calcolo'
}
function Open-Calculation([string]$source) {
    [void]$excel.Workbooks.Open($source,0,$true)
    Wait-Calculation $source
}
try {
    $excel = New-Object -ComObject Excel.Application
    if ($excel.Workbooks.Count -ne 0 -or $excel.Visible) { throw 'Separate Excel-Instanz / Istanza Excel separata' }
    $owner = $true
    $filter = New-DraftMessageFilter
    $excel.AutomationSecurity = 3
    $excel.EnableEvents = $false
    $excel.DisplayAlerts = $false
    Assert-KlimaHausLookup $excel
    if (Test-Path -LiteralPath $Ausgabe) { throw 'Neues Ziel erforderlich / Destinazione occupata' }
    [void][IO.Directory]::CreateDirectory($Ausgabe)
    $book = Open-Calculation $Vorlage
    $excel.Calculation = -4135
    foreach ($key in $changes.Keys) {
        $cell = Get-Cell $key
        $v = $changes[$key]
        if ($null -eq $v) { $cell.Value2 = $null }
        elseif ($v -is [string]) { $cell.Value2 = [string]$v }
        elseif ($v -is [bool]) { $cell.Value2 = [bool]$v }
        else { $cell.Value2 = [double]$v }
        if ($cell.HasFormula -ne $false) { throw "Formel / Formula $key" }
    }
    if ($null -ne $hours) {
        $range=$book.Worksheets.Item('Clima Provinz (h)').Range('E34:F8793')
        if ($range.CountLarge -ne 17520 -or $range.Locked -ne $false -or
            $range.HasFormula -ne $false -or $range.MergeCells -ne $false) {throw 'Klima / Clima'}
        $range.Value2=$hours
        Assert-KlimaHausStationHours $hours $range
    }
    $excel.Calculation = -4105
    $excel.CalculateFullRebuild()
    [void](Wait-Calculation $Vorlage)
    if (Test-Path -LiteralPath $copy) { throw 'Excel CalculateFullRebuild' }
    $book.SaveCopyAs($copy)
    $book.Close($false)
    $book = $null
    $book = Open-Calculation $copy
    if ($null -ne $hours) {
        Assert-KlimaHausStationHours $hours $book.Worksheets.Item('Clima Provinz (h)').Range('E34:F8793')
    }
    foreach ($key in $changes.Keys) {
        $cell = Get-Cell $key
        $expected = $changes[$key]
        $actual = $cell.Value2
        $ok = if ($null -eq $expected) { $null -eq $actual }
            elseif ($null -eq $actual) { $false }
            elseif ($expected -is [string]) { ($actual -is [string]) -and $actual -ceq $expected }
            elseif ($expected -is [bool]) { ($actual -is [bool]) -and $actual -eq $expected }
            else { ($actual -is [double]) -and [math]::Abs($actual - $expected) -le 1e-8 }
        if (!$ok) { throw "Ruecklesen / Rilettura $key" }
    }
    if ($planDoc.Vorlage -ne (Get-FileHash -LiteralPath $Vorlage -Algorithm SHA256).Hash) { throw 'Vorlage / Modello' }
    Write-Output ("Excel 1.3.7 - " + $planDoc.Variante + " - " + $changes.Count)
} finally {
    try {
        if ($owner) {
            try {
                if ($book) { $book.Close($false) }
            } finally {
                try { $excel.Quit() } finally { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($excel) }
            }
        }
    } finally {
        if ($filter) {
            $filter.Dispose()
            Write-Output ("Excel COM - " + $filter.Delays)
        }
    }
}
