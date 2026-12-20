#requires -Version 7.2
param([switch]$MitExcel,[string]$Pruefordner)
$ErrorActionPreference = 'Stop'
$project = Join-Path $PSScriptRoot 'Beispiel\Bauteile.kionovbp'
foreach ($variant in 'A','B') {
    $out = Join-Path ([IO.Path]::GetTempPath()) ("KlimaHaus-" + [guid]::NewGuid())
    if ($Pruefordner) {
        $out=Join-Path $Pruefordner "ProCasaClima-$variant"
    } else {
        & "$PSScriptRoot\KlimaHaus.ps1" -Projekt $project -Variante $variant -Ausgabe $out -NurPruefen:(!$MitExcel)
        if (!$MitExcel) { continue }
    }
    $report = Get-Content -LiteralPath "$out\Uebergabe.json" -Raw | ConvertFrom-Json -AsHashtable
    $count = if ($variant -eq 'A') {466} else {579}
    if ($variant -eq 'B' -and ($report.Eingaben['3!S35'] -ne 86 -or $report.Eingaben['3!S37'] -ne 4 -or
        $report.Eingaben['3!S39'] -ne 10 -or $report.Eingaben['3!H39'] -ne 10)) { throw 'Holzanteile prüfen.' }
    $results = Get-Content -LiteralPath "$out\Ergebnisse.json" -Raw | ConvertFrom-Json -AsHashtable
    if ($report.Version.proVersion -ne '1.3.7' -or $report.Horizontal.Count -ne 9 -or
        $results.U_W_m2K.Count -ne $report.Aufbauten.Count -or
        $report.Eingaben['1!E43'] -ne 1.2 -or $report.Eingaben['1!E35'] -ne 1 -or
        $report.Eingaben['T-diff!D8'] -ne 'BP BP01@1') { throw 'Aufbau oder horizontale Flächen prüfen.' }
    if ($report.Eingaben.Count -ne $count -or $report.Waende.Count -ne 12 -or
        $report.Fenster.Count -ne 15 -or $report.Tueren.Count -ne 1) { throw 'Elementzahl weicht ab.' }
    $net = 0.0
    foreach ($wall in $report.Waende) {
        $area = $wall.Brutto
        foreach ($o in ($report.Fenster + $report.Tueren)) {
            if ($o.Wand -eq $wall.Id) { $area -= $o.Breite * $o.Hoehe }
        }
        if ([math]::Abs($area - $wall.Netto) -gt 1e-6) { throw "Flächendifferenz bei $($wall.Id)" }
        $net += $area
    }
    $expected = if ($variant -eq 'A') { 183.7575 } else { 183.4575 }
    if ([math]::Abs($net - $expected) -gt 1e-6) { throw "Falsche Nettofläche in $variant" }
    Write-Output "OK $variant · $count Eingaben · $net m²"
}
