# Windows-only diagnostic. Use a new, empty Excel instance, never a project.
# A supported file-name query in an unsaved workbook returns an empty string.
[CmdletBinding()]
param([ValidateSet("filename", "nomefile", "dateiname")][string]$Expected)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (-not ('KionovCellTest' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class KionovCellTest {
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr handle, out uint pid);
}
'@
}
$running = @(Get-Process EXCEL -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
$start = Get-Date
$excel = $null
$book = $null
$own = $false
try {
    $excel = New-Object -ComObject Excel.Application
    [uint32]$excelId = 0
    $null = [KionovCellTest]::GetWindowThreadProcessId([IntPtr]$excel.Hwnd, [ref]$excelId)
    if (-not $excelId -or $running -contains $excelId) { throw 'New Excel instance required' }
    $process = Get-Process -Id $excelId
    if ($process.Name -ne 'EXCEL' -or $process.StartTime -lt $start.AddSeconds(-1) -or
        $excel.Visible -or $excel.Workbooks.Count -ne 0) { throw 'Expected an empty private Excel instance' }
    $own = $true
    $book = $excel.Workbooks.Add(-4167)
    if ($book.Path -or $excel.Workbooks.Count -ne 1) { throw 'Expected one new workbook' }
    $sheet = $book.Sheets.Item(1)
    $accepted = @()
    foreach ($key in @('nomefile', 'filename', 'dateiname')) {
        $cell = $sheet.Range('B1')
        $cell.Formula = '=CELL("' + $key + '",A1)'
        $null = $cell.Calculate()
        if ($excel.WorksheetFunction.IsError($cell)) {
            $result = 'ERROR'
        } elseif ([string]$cell.Value2 -eq '') {
            $result = 'EMPTY'
            $accepted += $key
        } else {
            throw 'Unexpected result in the new workbook'
        }
        Write-Output "CELL $key $result"
    }
    if ($Expected -and $accepted -notcontains $Expected) { throw "Expected $Expected" }
    Write-Output ("BP-CELL-LANGUAGE UI {0} OK" -f $excel.LanguageSettings.LanguageID(2))
} finally {
    if ($own) {
        if ($null -ne $book) { $book.Close($false) }
        if ($excel.Workbooks.Count -eq 0) { $excel.Quit() }
    }
    if ($null -ne $excel) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($excel) }
}
