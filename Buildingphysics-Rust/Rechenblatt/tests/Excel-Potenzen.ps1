# Generate only synthetic arithmetic in a new Excel workbook. Save no workbook.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$OutputFile)
$ErrorActionPreference = 'Stop'
$path = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputFile)
if ([IO.Path]::GetExtension($path) -ine '.txt' -or (Test-Path -LiteralPath $path)) {
    throw 'Select a new local .txt file.'
}
$owner = $false
$book = $null
try {
    $excel = New-Object -ComObject Excel.Application
    if ($excel.Workbooks.Count -or $excel.Visible) { throw 'Expected an isolated Excel instance.' }
    $owner = $true
    $excel.AutomationSecurity = 3
    $excel.DisplayAlerts = $false
    $excel.EnableEvents = $false
    $book = $excel.Workbooks.Add(-4167)
    if ($excel.Workbooks.Count -ne 1 -or $book.Path -or $book.HasVBProject) { throw 'Expected a blank workbook.' }
    $sh = $book.Worksheets.Item(1)
    $xs = @(
        0.000000233, 0.008, 0.1, 0.125, 0.577, 1.001, 1.7, 2.0, 2.01, 3.8, 4.0, 7.712, 16.0,
        39.6, 1500.1, 2501.35, 3005.7, 150000.32, 185211.14, 345312.41, 410226.43, 810123.45)
    $ys = @(
        -5.0, -4.0, -3.0, -2.0, -1.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 12.0, 13.0, 15.0, 30.0, 31.0,
        0.25, 0.3333333333333333, 0.5, -0.5, 1.5, 2.5, 4.5, -1.23, 1.1532, 4.2, 4.435146028790288,
        5.435146028790288, 9.264821, 10.264821, 2.123456789123456)
    $m = $xs.Count * $ys.Count
    $vars = [object[,]]::new($m, 2)
    $n = 0
    foreach ($x in $xs) {
        foreach ($y in $ys) {
            $vars[$n,0] = [double]$x
            $vars[$n,1] = [double]$y
            $n++
        }
    }
    $sh.Range("A1:B$m").Value2 = $vars
    foreach ($row in @(
        @('C','=RC1^RC2'), @('D','=POWER(RC1,RC2)'), @('E','=EXP(LN(RC1)*RC2)'),
        @('F','=1/EXP(LN(RC1)*-RC2)'), @('G','=LN(RC1)'), @('H','=EXP(RC2)'),
        @('I','=RC1^(RC2+1)'), @('J','=RC2+1')
    )) {
        $sh.Range($row[0]+"1:"+$row[0]+$m).FormulaR1C1 = $row[1]
    }
    $excel.CalculateFullRebuild()
    if ($excel.CalculationState -ne 0) { throw 'Recalculation in progress.' }
    $values = $sh.Range("A1:J$m").Value2
    $lines = @(for ($r=1; $r -le $m; $r++) {
        @(for ($c=1; $c -le 10; $c++) {
            $v = $values[$r,$c]
            if ($v -isnot [double]) { throw 'Expected a numeric result.' }
            $v.ToString("R", [CultureInfo]::InvariantCulture)
        }) -join ' '
    })
    $data = [Text.Encoding]::ASCII.GetBytes(($lines -join "`n")+"`n")
    $file = [IO.File]::Open($path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
    try { $file.Write($data, 0, $data.Length) } finally { $file.Dispose() }
    Write-Output "BP-EXCEL-POWERS $m OK"
} finally {
    if ($owner) {
        if ($book) { $book.Close($false) }
        $excel.Quit()
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($excel)
    }
}
