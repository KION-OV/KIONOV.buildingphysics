# Cross-check elementary functions in a new blank workbook in an owned process.
# No project or template is opened. Results are unsigned binary64 hex strings.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$OutputFile)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$path = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputFile)
if ($path -notmatch '^[A-Za-z]:\\' -or [IO.Path]::GetExtension($path) -ine '.txt' -or
    (Test-Path -LiteralPath $path) -or ([IO.DriveInfo]::new($path.Substring(0,3))).DriveType -ne [IO.DriveType]::Fixed) { throw 'New local output required' }
$p = Get-Item -LiteralPath (Split-Path -Parent $path)
while ($p) {
    if ($p.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Reparse point' }
    $p = $p.Parent
}
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class ArithmeticExcel {
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr handle, out uint pid);
 public static uint Pid(int hwnd){uint pid; GetWindowThreadProcessId(new IntPtr(hwnd),out pid); return pid;}
}
"@
$owner = $false
$book = $null
$sheet = $null
$known = @(Get-Process EXCEL -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
$now = [DateTime]::UtcNow
try {
    $excel = New-Object -ComObject Excel.Application
    $instance = [ArithmeticExcel]::Pid($excel.Hwnd)
    if (!$instance -or $instance -in $known -or $excel.Workbooks.Count -or $excel.Visible) { throw 'Isolated Excel required' }
    $proc = Get-Process -Id $instance
    if ($proc.ProcessName -ine 'EXCEL' -or $proc.StartTime.ToUniversalTime() -lt $now.AddSeconds(-1)) { throw 'New process required' }
    $owner = $true
    $excel.AutomationSecurity = 3
    $excel.DisplayAlerts = $false
    $excel.EnableEvents = $false
    if ($excel.AutomationSecurity -ne 3 -or $excel.EnableEvents) { throw 'Excel security' }
    $book = $excel.Workbooks.Add(-4167)
    if ($excel.Workbooks.Count -ne 1 -or $book.Path -or $book.HasVBProject) { throw 'Blank workbook required' }
    $sheet = $book.Worksheets.Item(1)
    $samples = @(0.0,1.0,0.5,0.125,0.01,0.001,0.00000000001,0.000000001,0.0000000000001,0.00000001,
                 0.0001,0.1,2.1,7.8,12.0,89.0,289.0,709.0,[math]::PI,([math]::PI/2))
    $samples += @(for ($n=1; $n -le 640; $n++) {
        $n / 101.0
        $n / 100003.0
        $n / 15.0
    })
    $m = $samples.Count * 2
    $inputData = [object[,]]::new($m,1)
    for ($i=0; $i -lt $samples.Count; $i++) {
        $inputData[($i*2),0] = [double]$samples[$i]
        $inputData[($i*2+1),0] = -[double]$samples[$i]
    }
    $sheet.Range("A1:A$m").Value2 = $inputData
    foreach ($row in @(
        @('B','=SIN(RC1)'), @('C','=COS(RC1)'), @('D','=SINH(RC1)'), @('E','=COSH(RC1)'),
        @('F','=EXP(RC1)'), @('G','=EXP(-RC1)')
    )) {
        $sheet.Range($row[0]+"1:"+$row[0]+$m).FormulaR1C1 = $row[1]
    }
    # CELL information type strings depend on the language of Excel.
    # An unsaved workbook returns empty text for the valid file name token.
    # Only emit error codes, never a path or any project data.
    $tokens = @('nomefile','Dateiname','filename')
    $sheet.Cells.Item(11,10).Value2 = 23.0
    for ($n=1; $n -le $tokens.Count; $n++) {
        $name = $tokens[$n-1]
        $sheet.Cells.Item($n,11).Formula = '=CELL("'+$name+'")'
        $sheet.Cells.Item($n,12).Formula = '=CELL("'+$name+'",J11)'
        $sheet.Cells.Item($n,13).Formula = '=IFERROR(ERROR.TYPE(K'+$n+'),0)'
        $sheet.Cells.Item($n,14).Formula = '=IFERROR(ERROR.TYPE(L'+$n+'),0)'
    }
    $excel.CalculateFullRebuild()
    if (!$excel.Ready -or $excel.CalculationState -ne 0 -or $excel.Workbooks.Count -ne 1 -or $excel.Visible -or
        $book.Path -or $book.HasVBProject -or [ArithmeticExcel]::Pid($excel.Hwnd) -ne $instance) { throw 'Session changed' }
    $codes = $sheet.Range("M1:N3").Value2
    for ($n=1; $n -le $tokens.Count; $n++) {
        if ($codes[$n,1] -isnot [double] -or $codes[$n,2] -isnot [double]) { throw 'CELL diagnostic' }
        Write-Output ("BP-EXCEL-CELL "+$excel.LanguageSettings.LanguageID(2)+" "+$tokens[$n-1]+" "+$codes[$n,1]+" "+$codes[$n,2])
    }
    $data = $sheet.Range("A1:G$m").Value2
    $lines = @(for ($r=1; $r -le $m; $r++) {
        @(for ($c=1; $c -le 7; $c++) {
            $v = $data[$r,$c]
            if ($v -isnot [double]) { throw "Non-numeric result $r $c" }
            [BitConverter]::DoubleToInt64Bits($v).ToString('X16')
        }) -join ' '
    })
    $bytes = [Text.Encoding]::ASCII.GetBytes(($lines -join [char]10)+[char]10)
    $file = [IO.File]::Open($path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
    try { $file.Write($bytes, 0, $bytes.Length) } finally { $file.Dispose() }
    Write-Output "BP-EXCEL-MATH $m $($excel.Version).$($excel.Build) OK"
} finally {
    if ($owner -and [ArithmeticExcel]::Pid($excel.Hwnd) -eq $instance -and !$excel.Visible) {
        if ($book -and !$book.Path -and !$book.HasVBProject -and $excel.Workbooks.Count -eq 1) {
            if ($sheet) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($sheet) }
            $book.Close($false)
            [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($book)
        }
        if (!$excel.Workbooks.Count) {
            $excel.Quit()
            [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($excel)
        }
    }
}
