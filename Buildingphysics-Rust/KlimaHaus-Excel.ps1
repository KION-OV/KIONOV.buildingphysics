param([string]$template,[string]$copy,[string]$json,[string]$Live)
$ErrorActionPreference = 'Stop'
$changes = [ordered]@{}
(Get-Content -LiteralPath $json -Encoding UTF8 -Raw | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $changes[$_.Name] = $_.Value }

function Open-ReadOnlyBook($path) {
    [void]$excel.Workbooks.Open($path,0,$true)
    for ($i=0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 500
        $candidate = $excel.Workbooks.Item(1)
        if ($candidate.FullName -eq $path -and $candidate.Worksheets.Count -eq 93) { return $candidate }
    }
    throw "Excel konnte $path nicht vollständig öffnen."
}

function Test-EmptyEnvelope {
    foreach ($area in 'aussen-ext!C8:L107','T-diff!C8:F38','Fenster-finestre!B47:I197','Türen-porte!B15:G45') {
        $sheet,$address = $area.Split('!')
        $range = $book.Worksheets.Item($sheet).Range($address)
        foreach ($v in $range.Value2) {
            if ($null -ne $v -and $v -ne '') { throw "Bereich $area ist bereits belegt." }
        }
    }
}

$book = $null
$written = @()
$excel = if ($Live) { [Runtime.InteropServices.Marshal]::GetActiveObject('Excel.Application') } else { New-Object -ComObject Excel.Application }
try {
    if ($Live) {
        $book = $excel.ActiveWorkbook
        if (!$book -or $book.FullName -ne $Live -or $book.ReadOnly -or !$book.Saved -or $book.AutoSaveOn) {
            throw 'Das Ziel muss die aktive, gespeicherte und beschreibbare Excel-Mappe ohne AutoSpeichern sein.'
        }
    } else {
        $excel.Visible = $false
        $excel.AutomationSecurity = 3
        $excel.DisplayAlerts = $false
        $excel.EnableEvents = $false
        $book = Open-ReadOnlyBook $template
    }
    if ($book.Worksheets.Item('Allg. Daten - dati generali').Range('K4').Value2 -ne '1.3.7') { throw 'Unerwartete Vorlage.' }
    Test-EmptyEnvelope
    foreach ($key in @($changes.Keys)) {
        if ($key -cnotmatch '^(Allg\. Daten - dati generali!E13|aussen-ext![CDEFG][0-9]+|T-diff![CDE][0-9]+|Objektdaten - dati dell.oggetto!(F(9|1[0-3])|I1[57]|G18)|Heizanlagen - Riscaldamento!J(118|119|120|126|127)|Wasseranlagen-ACS!J4[128]|Kühlanlagen - Raffrescamento!J42|Lüftung - ventilazione!(D12|G1[345789])|Solaranlage - Impianti solari!G4[0-4]|WB-PT![CDE]([123][0-9]|4[012])|Verschattung-ombreggiatura!J[0-9]+|Fenster-finestre![BCDEFGHIJKL][0-9]+|Türen-porte![BCDEFGI][0-9]+|([1-9]|[12][0-9]|30)!(B6|P6|AG6|[DKLMN](1[5-9]|2[0-6])|[E-P](35|37|39|41|43)|S(35|37|39|41)))$') { throw "Unbekanntes Feld $key" }
        $sheet,$address = $key.Split('!')
        $ws = $book.Worksheets.Item($sheet)
        $cell = $ws.Range($address)
        if ($cell.Locked -or $cell.HasFormula -or ($null -ne $cell.Value2 -and !($address -eq "S35" -and $sheet -match "^[0-9]+$" -and $cell.Value2 -eq 100))) { throw "Kein leeres Eingabefeld $key" }
        if ($address -eq 'P6' -and $changes[$key] -match '^@Typ(1|2|3|4|12)$') {
            $changes[$key] = $book.Worksheets.Item('Faktoren, Tabellen').Range('B'+(29+[int]$Matches[1])).Value2
        }
        if ($key -like 'aussen-ext!F*') {
            if ($changes[$key] -notmatch '^BH(8|9|1[0-6])$') { throw "Richtung ungültig bei $key" }
            $changes[$key] = $ws.Range($changes[$key]).Value2
            if (!$changes[$key]) { throw "Richtung fehlt bei $key" }
        }
        if ($changes[$key] -is [string] -and $changes[$key] -match '^\s*[=+@-]') { throw "Ungültiger Text bei $key" }
    }
    if (!$Live) { $excel.Calculation = -4135 }
    foreach ($key in $changes.Keys) {
        $sheet,$address = $key.Split('!')
        $cell = $book.Worksheets.Item($sheet).Range($address)
        if ($cell.HasFormula -or ($null -ne $cell.Value2 -and !($address -eq "S35" -and $sheet -match "^[0-9]+$" -and $cell.Value2 -eq 100))) { throw "Feld $key inzwischen belegt." }
        if ($changes[$key] -is [string]) { $cell.Value2 = [string]$changes[$key] } else { $cell.Value2 = [double]$changes[$key] }
        $written += $key
    }
    if (!$Live) {
        $excel.Calculation = -4105
        $book.SaveCopyAs($copy)
        $book.Close($false)
        $book = $null
        $book = Open-ReadOnlyBook $copy
    }
    foreach ($key in $changes.Keys) {
        $sheet,$address = $key.Split('!')
        $actual = $book.Worksheets.Item($sheet).Range($address).Value2
        $expected = $changes[$key]
        $ok = if ($expected -is [string]) { $actual -ceq $expected } else { [math]::Abs($actual-$expected) -le 1e-8 }
        if ($null -eq $actual -or !$ok) { throw "Rücklesefehler bei $key" }
    }
    if (!$Live) {
        $results=[ordered]@{}
        foreach ($k in $changes.Keys) {
            if ($k -match '^([0-9]+)!B6$') {
                $cell=$book.Worksheets.Item([string]$Matches[1]).Range('Z19')
                if ($cell.Value2 -is [double] -and $cell.Value2 -gt 0) { $results[$changes[$k]]=$cell.Value2 }
            }
        }
        $lt=$book.Worksheets.Item('HWB-Qh').Range('J17').Value2
        if ($lt -isnot [double] -or $lt -le 0) { $lt=$null }
        [ordered]@{Status='Entwurf';LT_Teilwert_W_K=$lt;U_W_m2K=$results} | ConvertTo-Json | Set-Content -Encoding UTF8 -LiteralPath (Join-Path (Split-Path $copy) 'Ergebnisse.json')
    }
    $changes | ConvertTo-Json | Set-Content -Encoding UTF8 -LiteralPath $json
} catch {
    if ($Live -and $written.Count) { Write-Warning 'Teilübertragung. Ziel ohne Speichern schließen und neu öffnen.' }
    throw
} finally {
    if (!$Live) {
        if ($book) { $book.Close($false) }
        $excel.Quit()
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($excel)
    }
}
