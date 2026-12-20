#requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Projekt,
    [string]$Variante,
    [string]$Ausgabe,
    [string]$OffenesProjekt,
    [string]$Zusatzdaten,
    [switch]$Oeffnen,
    [switch]$NurPruefen,
    [switch]$Eingabeplan
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$Projekt = (Get-Item -LiteralPath $Projekt).FullName
$raw = [IO.File]::ReadAllText($Projekt)
$doc = [System.Text.Json.JsonDocument]::Parse($raw, [System.Text.Json.JsonDocumentOptions]::new())
try {
    $object = $doc.RootElement.GetProperty('data')
    $payload = $object.GetRawText()
    $indexSaved = $object.GetProperty('selected').GetInt32()
    $projectRaw = $object.GetProperty('project').GetRawText()
    $hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($payload)))
    if ($doc.RootElement.GetProperty('format').GetString() -ne 'KIONOV.buildingphysics/1' -or
        $doc.RootElement.GetProperty('sha256').GetString() -ne $hash) { throw 'Dateiformat oder Projektprüfsumme ungültig.' }
} finally { $doc.Dispose() }
$p = ConvertFrom-Json -InputObject $projectRaw -AsHashtable
$index = $indexSaved
if ($Variante) {
    $matchesByName = @(for ($n=0; $n -lt $p.cases.Count; $n++) { if ($p.cases[$n].name -eq $Variante) { $n } })
    if ($matchesByName.Count -ne 1) { throw 'Variante fehlt oder ist nicht eindeutig.' }
    $index = $matchesByName[0]
}
if ($index -lt 0 -or $index -ge $p.cases.Count) { throw 'Variante fehlt.' }
$case = $p.cases[$index]
$model = $case.model
if ($p.component -or !$model -or $model.stale -or $model.gaps.Count) { throw 'Ein aktuelles Gebäudemodell ohne Lücken ist erforderlich.' }
$walls = [ordered]@{}
$windows = @()
$doors = @()
$seen = @{}
function Assert-Positive([double]$Value) {
    if (![double]::IsFinite($Value) -or $Value -le 0) { throw "Ungültiges Maß $Value" }
}
foreach ($f in $model.faces) {
    if ($null -ne $f.to -or !$model.zones[$f.from].inside) { continue }
    $id = 'W-' + [long]$f.wall
    Assert-Positive $f.gross
    $direction = $null
    if ($f.Contains('azimuth') -and $p.site.oriented -and 'north' -notin $model.questions -and $null -ne $f.azimuth) {
        $angle = [double]$f.azimuth
        if (![double]::IsFinite($angle) -or $angle -lt 0 -or $angle -gt 360) { throw "Azimut ungültig bei $id" }
        $direction = [int][math]::Floor(($angle + 22.5) / 45) % 8
    }
    if (!$walls.Contains($id)) {
        $walls[$id] = [ordered]@{Id=$id; Brutto=0.0; Netto=0.0; Richtung=$direction; Aufbau=if ($case.Contains('parts')) { $case.parts.assignments[$id] }}
    }
    $wall = $walls[$id]
    if ($wall.Richtung -ne $direction) { throw "Widersprüchliche Ausrichtungen bei $id" }
    $area = [double]$f.gross
    foreach ($o in $f.openings) {
        $key = [long]$o.id
        if ($seen.ContainsKey($key)) { throw "Öffnung $key kommt doppelt vor." }
        $seen[$key] = $true
        Assert-Positive $o.height
        Assert-Positive $o.area
        $width = [math]::Sqrt([math]::Pow($o.a.x-$o.b.x,2) + [math]::Pow($o.a.y-$o.b.y,2))
        Assert-Positive $width
        if ([math]::Abs($width*$o.height-$o.area) -gt 0.0001) { throw "Fläche der Öffnung $key stimmt nicht." }
        $area -= $o.area
        $opening = [ordered]@{Id=$key; Wand=$id; Breite=$width; Hoehe=$o.height}
        switch ($o.kind) {
            'window' { $windows += $opening }
            'door' { $doors += $opening }
            default { throw "Unbekannte Öffnungsart $($o.kind)" }
        }
    }
    if ($area -lt -0.0001 -or [math]::Abs($area-$f.opaque) -gt 0.0001) { throw "Flächenbilanz bei $id stimmt nicht." }
    $wall.Brutto += $f.gross
    $wall.Netto += $area
}
if (!$walls.Count -or $walls.Count -gt 100 -or $windows.Count -gt 151 -or $doors.Count -gt 31) {
    throw 'Keine Außenwand oder zu viele Elemente für ProCasaClima 1.3.7.'
}
$root = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'CasaClima\ProCasaClima'
if (!(Test-Path -LiteralPath "$root\version.json")) { $root = "$HOME\Documents\CasaClima\ProCasaClima" }
$version = Get-Content -LiteralPath "$root\version.json" -Raw | ConvertFrom-Json
if ($version.proVersion -ne '1.3.7') { throw 'Die Zellzuordnung ist nur für ProCasaClima 1.3.7 geprüft.' }
$template = "$root\template\ProCasaClima 2022 V.1.3.7.xlsm"
$changes = [ordered]@{}
$extra=@{}
if ($Zusatzdaten) { $extra = Get-Content -Raw -LiteralPath $Zusatzdaten | ConvertFrom-Json -AsHashtable }
function Add-Input($Sheet,$Cell,$Value) { $changes["$Sheet!$Cell"] = $Value }
Add-Input 'Allg. Daten - dati generali' E13 ("KIONOV " + $p.name + " / " + $case.name)
$horizontal = @()
$parts = if ($case.Contains('parts')) { $case.parts } else { @{assignments=@{};products=@{}} }
$types = [ordered]@{}
$glazing = @{}
$doorTypes = @{}
$notes = [Collections.Generic.List[string]]::new()
function Add-Construction($sheet,$row,$ref,$kind) {
    if (!$ref) { $notes.Add("Keine Zuordnung für $sheet $row"); return }
    $product = $parts.products[$ref]
    if (!$product -or $product.part.kind -ne $kind) { throw "Aufbau $ref passt nicht zu $kind" }
    $name = 'BP ' + $ref
    if (!$types.Contains($ref)) {
        $num = $types.Count+1
        $layers = $product.part.layers
        if ($num -gt 30 -or $layers.Count -gt 12 -or !$layers.Count) { throw "Kapazität für $ref überschritten." }
        $types[$ref] = $num
        Add-Input $num B6 $name
        for ($j=0; $j -lt $layers.Count; $j++) {
            $layer = $layers[$layers.Count-1-$j]
            $m = $product.materials[$layer.material]
            $line = 15+$j
            $col = [char](69+$j)
            foreach ($value in @($m.lambda,$m.rho,$m.cp,$m.mu,$layer.mm)) { Assert-Positive $value }
            Add-Input $num "D$line" ("BP " + $m.name)
            Add-Input $num "K$line" $m.lambda
            Add-Input $num "L$line" $m.rho
            Add-Input $num "M$line" ($m.cp/1000.0)
            Add-Input $num "N$line" $m.mu
            Add-Input $num "${col}35" ($j+1)
            Add-Input $num "${col}43" ($layer.mm/10.0)
        }
        # Same nested strips as Product::opaque_u. Path a contains the base materials.
        $cuts = @(0.0,1.0)
        $alternates=@{}
        $nextMaterial=$layers.Count+1
        foreach ($layer in $layers) {
            if (!$layer.Contains('parallel') -or !$layer.parallel) { continue }
            $fraction=[double]$layer.parallel.fraction
            if ($fraction -le 0 -or $fraction -ge 1 -or ![double]::IsFinite($fraction)) { throw "Ungültiger Anteil bei $ref" }
            $cuts += $fraction
            $id=$layer.parallel.material
            if (!$alternates.ContainsKey($id)) {
                if ($nextMaterial -gt 13) { throw "Mehr als 13 Materialien bei $ref" }
                $alternates[$id]=$nextMaterial
                $line=14+$nextMaterial
                $nextMaterial++
                $m=$product.materials[$id]
                foreach ($value in @($m.lambda,$m.rho,$m.cp,$m.mu)) { Assert-Positive $value }
                Add-Input $num "D$line" ("BP " + $m.name)
                Add-Input $num "K$line" $m.lambda
                Add-Input $num "L$line" $m.rho
                Add-Input $num "M$line" ($m.cp/1000.0)
                Add-Input $num "N$line" $m.mu
            }
        }
        $cuts=@($cuts | Sort-Object -Descending -Unique)
        if ($cuts.Count -gt 5) { throw "Mehr als vier Wärmepfade bei $ref" }
        if ($cuts.Count -gt 2) {
            for ($k=0;$k -lt $cuts.Count-1;$k++) {
                $r=35+2*$k
                Add-Input $num "S$r" ([math]::Round(100*($cuts[$k]-$cuts[$k+1]),10))
                if (!$k) { continue }
                $position=($cuts[$k]+$cuts[$k+1])/2.0
                for ($j=0; $j -lt $layers.Count; $j++) {
                    $layer=$layers[$layers.Count-1-$j]
                    $id=$j+1
                    if ($layer.Contains('parallel') -and $layer.parallel -and $position -lt $layer.parallel.fraction) {
                        $id=$alternates[$layer.parallel.material]
                    }
                    Add-Input $num ("$([char](69+$j))$r") $id
                }
            }
        }
        # The model has no field for ventilated cavities or ground calculation mode.
        $typeCode = if ($extra.Contains('Typen') -and $extra.Typen.Contains($ref)) {
            $code=$extra.Typen[$ref]
            if ($code -notin (@{wall=@(1,2);roof=@(3,4);floor=@(12)}[$kind])) { throw "Unpassende Typologie $ref" }
            $code
        } elseif ($p.sample) { @{wall=1;roof=3;floor=12}[$kind] }
        if ($typeCode) {
            Add-Input $num P6 ("@Typ" + $typeCode)
            Add-Input $num AG6 $typeCode
        } else { $notes.Add("Typologie im Blatt $num bestätigen und $name zuordnen.") }
    }
    if ($changes.Contains("$($types[$ref])!AG6")) { Add-Input $sheet "D$row" $name }
}
$heatedArea=0.0
$heatedVolume=0.0
foreach ($zone in $model.zones) {
    if ($zone.inside) { $heatedArea += $zone.area; $heatedVolume += $zone.volume }
}
Assert-Positive $heatedArea
Assert-Positive $heatedVolume
Add-Input "Objektdaten - dati dell'oggetto" F10 $heatedArea
Add-Input "Objektdaten - dati dell'oggetto" F12 $heatedVolume
$notes.Add('Nettofläche und Volumen aus Innenzonen sowie die thermische Grenze prüfen. Bruttowerte ergänzen.')
if ($p.sample) { $notes.Add('Beispielannahmen: nicht hinterlüftete Wände, horizontales Dach, vereinfachte Bodenplatte.') }
$groundRow=8
$roofRow=8+$walls.Count
foreach ($face in $model.horizontal) {
    if ($null -ne $face.to -or $face.junction) { continue }
    $zone = $model.zones[$face.from]
    if (!$zone.inside) { continue }
    Assert-Positive $face.area
    if ($face.top) {
        $targetSheet='aussen-ext'; $n=$roofRow++; $ref='R-'+$zone.id; $kind='roof'
        if ($n -gt 107) { throw 'Zu viele Dachflächen.' }
        Add-Input $targetSheet "G$n" 0.0
        Add-Input $targetSheet "F$n" BH16
    } else {
        $targetSheet='T-diff'; $n=$groundRow++; $ref='B-'+$zone.id; $kind='floor'
        if ($n -gt 38) { throw 'Zu viele Bodenflächen.' }
    }
    $horizontal += @{Id=$ref;Flaeche=$face.area;Aufbau=$parts.assignments[$ref];Zeile=$n}
    Add-Input $targetSheet "C$n" ($kind + '-' + $n)
    Add-Input $targetSheet "E$n" $face.area
    Add-Construction $targetSheet $n $parts.assignments[$ref] $kind
}
$row = 8
foreach ($w in $walls.Values) {
    Add-Construction 'aussen-ext' $row $w.Aufbau 'wall'
    Add-Input aussen-ext "C$row" $w.Id
    Add-Input aussen-ext "E$row" $w.Brutto
    Add-Input aussen-ext "G$row" 90.0
    if ($null -ne $w.Richtung) { Add-Input aussen-ext "F$row" ('BH' + (8+$w.Richtung)) }
    $row++
}
$row = 47
foreach ($o in $windows) {
    $ref = $parts.assignments["F-$($o.Id)"]
    if ($ref) {
        if (!$glazing.ContainsKey($ref)) {
            $i = $glazing.Count+1
            if ($i -gt 6) { throw 'Mehr als sechs Abstandhaltertypen.' }
            $glazing[$ref]=$i
            $g = $parts.products[$ref].part.window
            foreach ($value in @($g.ug,$g.uf,$g.frame_mm)) { Assert-Positive $value }
            $r=7+$i
            Add-Input Fenster-finestre "D$r" "BP $ref"
            Add-Input Fenster-finestre "K$r" $g.g
            Add-Input Fenster-finestre "L$r" $g.ug
            $r=22+$i
            Add-Input Fenster-finestre "D$r" "BP $ref"
            Add-Input Fenster-finestre "J$r" ($g.frame_mm/10.0)
            Add-Input Fenster-finestre "L$r" $g.uf
            $r=37+$i
            Add-Input Fenster-finestre "D$r" "BP $ref"
            Add-Input Fenster-finestre "L$r" $g.edge_psi
        }
        $i=$glazing[$ref]
        Add-Input Fenster-finestre "D$row" "G$i"
        Add-Input Fenster-finestre "E$row" "F$i"
        Add-Input Fenster-finestre "F$row" "S$i"
    }
    foreach ($pair in @{B="F-$($o.Id)"; C=1.0; G=$o.Wand; H=$o.Breite; I=$o.Hoehe}.GetEnumerator()) {
        Add-Input Fenster-finestre "$($pair.Key)$row" $pair.Value
    }
    $row++
}
$row = 15
foreach ($o in $doors) {
    $ref = $parts.assignments["T-$($o.Id)"]
    if ($ref) {
        if (!$doorTypes.ContainsKey($ref)) {
            $i=$doorTypes.Count+1
            if ($i -gt 6) { throw 'Mehr als sechs Türtypen.' }
            $doorTypes[$ref]=$i
            $ud=$parts.products[$ref].part.ud
            Assert-Positive $ud
            Add-Input Türen-porte ("E"+(6+$i)) "BP $ref"
            Add-Input Türen-porte ("I"+(6+$i)) $ud
        }
        Add-Input Türen-porte "D$row" ("T"+$doorTypes[$ref])
    }
    foreach ($pair in @{B="T-$($o.Id)"; C=1.0; E=$o.Wand; F=$o.Breite; G=$o.Hoehe}.GetEnumerator()) {
        Add-Input Türen-porte "$($pair.Key)$row" $pair.Value
    }
    $row++
}
$obj = "Objektdaten - dati dell'oggetto"
if ($p.site.country -eq 'IT' -and $p.site.city.Trim() -in 'Bozen','Bolzano','Bolzano/Bozen','Bozen/Bolzano') {
    Add-Input $obj I15 2
    Add-Input $obj I17 9
    $notes.Add('Klimastation Bozen. Tatsächliche Meereshöhe, Katastergemeinde und Klimazone prüfen.')
}
if ($Zusatzdaten) {
    if ($extra.Projekt -cne $p.uid -or $extra.Variante -cne $case.name) { throw 'Zusatzdaten passen nicht zum Projekt oder zur Variante.' }
    $map = @{
        Bruttoflaeche_m2=@($obj,'F9',0.01,1e8)
        Bruttovolumen_m3=@($obj,'F11',0.01,1e9)
        Hoehe_m=@($obj,'G18',-500,9000)
        Personen=@($obj,'F13',0,1e6)
        WP_Heizung_Prozent=@('Heizanlagen - Riscaldamento','J118',0,100)
        WP_Warmwasser_Prozent=@('Heizanlagen - Riscaldamento','J119',0,100)
        WP_Strom_kW=@('Heizanlagen - Riscaldamento','J120',0.001,1e6)
        WP_Vorlauf_C=@('Heizanlagen - Riscaldamento','J126',1,100)
        WP_Warmwasser_C=@('Heizanlagen - Riscaldamento','J127',1,100)
        Separate_WW_WP_Prozent=@('Wasseranlagen-ACS','J41',0,100)
        Separate_WW_WP_Strom_kW=@('Wasseranlagen-ACS','J42',0.001,1e6)
        Separate_WW_WP_Vorlauf_C=@('Wasseranlagen-ACS','J48',1,100)
        Kaelte_Strom_kW=@('Kühlanlagen - Raffrescamento','J42',0.001,1e6)
        Anlagenzahl=@('Lüftung - ventilazione','D12',1,9999)
        Aussenluft_m3h=@('Lüftung - ventilazione','G13',0.01,1e7)
        WRG_Winter_Prozent=@('Lüftung - ventilazione','G14',0,100)
        WRG_Sommer_Prozent=@('Lüftung - ventilazione','G15',0,100)
        Strom_Wh_m3=@('Lüftung - ventilazione','G17',0,100)
        Belueftet_m3=@('Lüftung - ventilazione','G18',0.01,1e9)
        Stunden_Tag=@('Lüftung - ventilazione','G19',0,24)
        PV_m2=@('Solaranlage - Impianti solari','G40',0,1e7)
        PV_Wirkungsgrad_Prozent=@('Solaranlage - Impianti solari','G41',0,100)
        PV_kWp=@('Solaranlage - Impianti solari','G42',0,1e7)
        PV_Azimut_Sued=@('Solaranlage - Impianti solari','G43',-180,180)
        PV_Neigung=@('Solaranlage - Impianti solari','G44',0,90)
    }
    if (($extra['WP_Warmwasser_Prozent'] + $extra['Separate_WW_WP_Prozent']) -gt 100) { throw 'Warmwasserdeckung über 100 %.' }
    foreach ($field in $extra.Keys) {
        if ($field -in 'Projekt','Variante','Typen','Verschattung','Waermebruecken') { continue }
        if (!$map.ContainsKey($field)) { throw "Unbekanntes Feld $field" }
        $dest,$addr,$low,$high=$map[$field]
        $v=$extra[$field]
        if ($v -isnot [ValueType] -or $v -is [bool] -or ![double]::IsFinite($v) -or $v -lt $low -or $v -gt $high) { throw "Ungültiger Wert für $field" }
        if ($field -in 'Personen','Anlagenzahl' -and [math]::Truncate([double]$v) -ne $v) { throw "Ganzzahl erwartet für $field" }
        # Deckungsanteile sind Excel-Prozentzellen. WRG und PV erwarten Prozentpunkte.
        if ($field -in 'WP_Heizung_Prozent','WP_Warmwasser_Prozent','Separate_WW_WP_Prozent') {
            $v = [double]$v / 100.0
        }
        Add-Input $dest $addr $v
    }
    if ($extra.Contains('Verschattung')) {
        foreach ($key in $extra.Verschattung.Keys) {
            $i=[array]::IndexOf(@($windows | ForEach-Object {"F-$($_.Id)"}),$key)
            $v=$extra.Verschattung[$key]
            if ($i -lt 0 -or $v -isnot [ValueType] -or $v -is [bool] -or $v -lt 0 -or $v -gt 1) { throw "Ungültiger Gesamtenergiedurchlassgrad $key" }
            Add-Input Verschattung-ombreggiatura ("J"+(12+$i)) $v
        }
    }
    if ($extra.Contains('Waermebruecken')) {
        $r=12
        foreach ($b in $extra.Waermebruecken) {
            Assert-Positive $b.Laenge_m
            if ($r -gt 42 -or !$b.Name -or !$b.Quelle -or $b.Psi_W_mK -isnot [ValueType] -or $b.Psi_W_mK -is [bool] -or ![double]::IsFinite($b.Psi_W_mK)) { throw 'Außenanschlüsse prüfen.' }
            Add-Input WB-PT "C$r" ("BP "+$b.Name)
            Add-Input WB-PT "D$r" ([double]$b.Laenge_m)
            Add-Input WB-PT "E$r" $b.Psi_W_mK
            $r++
        }
    }
}
Write-Output "Variante $($case.name) / $($walls.Count) Außenwände / $($windows.Count) Fenster / $($doors.Count) Türen"
if ($null -in @($walls.Values | ForEach-Object {$_.Richtung})) { Write-Warning 'Nordrichtung ungeklärt. Ausrichtung in Excel prüfen.' }
Write-Output "$($horizontal.Count) horizontale Flächen / $($types.Count) Aufbauten / $($changes.Count) Eingaben"
if ($Eingabeplan) {
    return [pscustomobject]@{ Eingaben=$changes; SHA256=$hash; Variante=$case.name; Projekt=$p.uid; Zusatzdaten=$extra }
}
if ($NurPruefen) { return }
$liveArgs = @()
if ($OffenesProjekt) {
    $target = (Get-Item -LiteralPath $OffenesProjekt).FullName
    $dir = Split-Path $target
    if ((Split-Path $dir) -ne "$root\project" -or $target -notlike '*.xlsm') { throw 'Ziel muss ein ProCasaClima-Projekt sein.' }
    $info = Get-Content -LiteralPath "$dir\info.json" -Raw | ConvertFrom-Json
    if ($info.excelFile -ne $target -or $info.proVersion -ne '1.3.7' -or $info.isArchived) { throw 'Ungültiges Projektziel.' }
    $liveArgs = @('-Live',$target)
}
if (!$Ausgabe) { $Ausgabe = Join-Path (Split-Path $Projekt) ("KlimaHaus-" + [guid]::NewGuid().ToString('N').Substring(0,8)) }
$out = (New-Item -Path $Ausgabe -ItemType Directory).FullName
$label = if ($case.name -cmatch '^([A-Z]|V[0-9]+)$') { $case.name } else { 'V' + ($index+1) }
$copy = Join-Path $out ("KlimaHaus-"+$label+'-'+[guid]::NewGuid().ToString('N').Substring(0,8)+'.xlsm')
$json = Join-Path $out 'Eingaben.json'
$changes | ConvertTo-Json | Set-Content -LiteralPath $json -Encoding utf8
& "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -File "$PSScriptRoot\KlimaHaus-Excel.ps1" $template $copy $json @liveArgs
if ($LASTEXITCODE) { throw 'Excel-Übertragung fehlgeschlagen. Entwurf nicht verwenden.' }
if (!$OffenesProjekt) {
    $resultFile=Join-Path $out 'Ergebnisse.json'
    [IO.File]::WriteAllText($resultFile,[IO.File]::ReadAllText($resultFile),[Text.UTF8Encoding]::new($false))
}
$changes = Get-Content -LiteralPath $json -Raw | ConvertFrom-Json -AsHashtable
[ordered]@{
    Projekt=$p.name; Variante=$case.name; SHA256=$hash; Version=$version; Fragen=$model.questions
    Zusatzdaten=$extra; Aufbauten=$types; Horizontal=$horizontal; Hinweise=$notes; Standort=$p.site; Nutzung=$case.usage
    Waende=@($walls.Values); Fenster=$windows; Tueren=$doors; Eingaben=$changes
    Offen='Entwurf. Nutzung, thermische Grenze, Bruttowerte, Klima, Orientierung, Aufbauten, Verschattung, Wärmebrücken und Anlagen in ProCasaClima prüfen und vervollständigen.'
} | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath "$out\Uebergabe.json" -Encoding utf8
Write-Output "$($changes.Count) Eingaben zurückgelesen. Prüfprotokoll in $out"
if ($OffenesProjekt) { Write-Output 'Projekt in Excel prüfen und selbst speichern.' }
elseif ($Oeffnen) { Start-Process -FilePath $copy }
else { Write-Output "Unvollständiger Entwurf in $copy" }
