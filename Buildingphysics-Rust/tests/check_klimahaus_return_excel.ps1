# Read-only regression for the synthetic Haus am Hof cases. No VBA or external links.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Report,
    [Parameter(Mandatory)][ValidateSet("A","B")][string]$Variant,
    [Parameter(Mandatory)][string]$Original,
    [Parameter(Mandatory)][string]$Imported,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$Trial,
    [switch]$CheckInputs,
    [switch]$CheckElevations,
    [switch]$NoCopies
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$doc = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $Report 'Importvergleich.json') | ConvertFrom-Json
$homeCase = $doc.layout -eq 'launcher' -and $doc.project -ceq "KIONOV Hof Wohnen $Variant"
$kwk = $doc.layout -eq 'launcher' -and $doc.project -ceq "KIONOV Hof KWK Solar $Variant"
$elevation = $doc.layout -eq 'launcher' -and $doc.project -ceq "KIONOV Hof Hoehe Solar $Variant"
$network = $elevation -or ($doc.layout -eq 'launcher' -and $doc.project -ceq "KIONOV Hof Netz Solar $Variant")
$electric = $doc.layout -eq 'launcher' -and $Variant -ceq 'A' -and $doc.project -ceq "KIONOV Hof Strom Solar A"
$nature = $doc.layout -eq 'launcher' -and $doc.project -ceq "KIONOV Hof Nature Solar $Variant"
$renovation = $doc.layout -eq 'launcher' -and $doc.project -ceq "KIONOV Hof R Solar $Variant"
$declared = $kwk -or $network -or $electric -or $nature -or $renovation
$public = $electric -or (($nature -or $renovation) -and $Variant -ceq 'A')
$expected = if ($homeCase) { "KIONOV Hof Wohnen $Variant" }
            elseif ($kwk) { "KIONOV Hof KWK Solar $Variant" }
            elseif ($elevation) { "KIONOV Hof Hoehe Solar $Variant" }
            elseif ($network) { "KIONOV Hof Netz Solar $Variant" }
            elseif ($electric) { 'KIONOV Hof Strom Solar A' }
            elseif ($nature) { "KIONOV Hof Nature Solar $Variant" }
            elseif ($renovation) { "KIONOV Hof R Solar $Variant" }
            elseif ($doc.layout -eq 'launcher') { "KIONOV Hof Kosten $Variant" }
            else { "KIONOV Haus am Hof $Variant" }
if ($doc.project -cne $expected -or $doc.roundtrip.results.Count -ne 154) { throw 'Synthetic project required' }
$dir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
[void][IO.Directory]::CreateDirectory($dir)
$jobs = @(
    @{ name='Original'; path=$Original; hash=$doc.roundtrip.original_sha256 },
    @{ name='Import'; path=$Imported; hash=$doc.import_sha256 }
)
foreach ($task in $jobs) {
    $task.path = (Get-Item -LiteralPath $task.path).FullName
    $task.out = Join-Path $dir "$Variant-$($task.name).json"
    if ((Test-Path -LiteralPath $task.out) -or [IO.Path]::GetExtension($task.path) -ine '.xlsm' -or
        (Get-FileHash -LiteralPath $task.path).Hash -ne $task.hash) { throw 'Check report, workbook and output' }
}
if ($jobs[0].hash -eq $jobs[1].hash) { throw 'Expected separate import' }
# All assignments in the optional trial are made in memory in the read-only
# imported workbook. Read every proposed value again from the original XLSM.
$trialValues = [ordered]@{}
$rate = 'Daten-Dati!D22'
$area = 'Solaranlage - Impianti solari!J40'
$factor = 'Heizanlagen - Riscaldamento!K189'
$efficient = 'Heizanlagen - Riscaldamento!L191'
$publicUse = "Objektdaten - dati dell'oggetto!J6"
$declarations = [ordered]@{}
if ($network) {
    $declarations.Add($factor,'Factor')
    $declarations.Add($efficient,'Efficient')
}
if ($declared) { $declarations.Add($publicUse,'Public') }
if ($Trial -and ($doc.layout -ne 'launcher' -or $homeCase)) { throw 'Cost example required' }
function Read-TrialInput([string]$key) {
    $parts = $key.Split('!')
    if ($parts.Length -ne 2 -or $parts[1] -cnotmatch '^[A-Z]{1,3}[1-9][0-9]{0,6}$' -or
        ($parts[0] -cnotin 'Daten-Dati','Investition-Investimento','Betrieb-Esercizio' -and $key -cne $area -and $key -cnotin $declarations.Keys)) {
        throw 'Trial address'
    }
    $cell = $book.Worksheets.Item($parts[0]).Range($parts[1])
    if ($cell.HasFormula -or $cell.Locked -or $cell.Cells.Count -ne 1) { throw "Editable input expected $key" }
    return $cell
}
function Test-TrialValue($actual, $wanted) {
    if ($null -eq $wanted -or $null -eq $actual) { return $false }
    if ($wanted -is [string]) {
        return $actual -is [string] -and $actual -ceq $wanted -and $actual -notmatch '^\s*[=+@-]|[\x00-\x1f]' -and $actual.Length -le 2048
    }
    if ($wanted -is [bool]) { return $actual -is [bool] -and $actual -eq $wanted }
    return $actual -is [double] -and [math]::Abs($actual) -lt 1e15 -and [math]::Abs($actual-[double]$wanted) -le 1e-8
}
function Read-TrialSource {
    foreach ($row in $doc.roundtrip.fields) {
        $key = [string]$row.xlsm
        if ($key -cnotmatch '^(Daten-Dati|Investition-Investimento|Betrieb-Esercizio)!' -and $key -cne $area -and $key -cnotin $declarations.Keys) { continue }
        $cell = Read-TrialInput $key
        $actual = $cell.Value2
        if (!(Test-TrialValue $actual $row.original.value) -or $null -ne $row.received.value -or $row.state -ne 'different') {
            throw "Check original $key"
        }
        if ($key -ceq $area) {
            if ($row.xlsx -cne 'Solaranlage - Impianti solari!C19' -or $null -ne $row.sent.value -or $actual -le 0) { throw 'J40' }
        } elseif ($key -ceq $rate) {
            if ($null -ne $row.xlsx -or $null -ne $row.sent) { throw 'D22' }
        } elseif ($key -cin $declarations.Keys) {
            if ($null -ne $row.xlsx -or $null -ne $row.sent -or $null -ne $row.export_status) { throw "Unmapped $key" }
            if ($key -ceq $factor) {
                if ($actual -isnot [double] -or $actual -lt 0) { throw "Factor $key" }
            } elseif ($actual -isnot [bool] -or
                ($key -ceq $efficient -and $actual -ne ($Variant -ceq 'A')) -or
                ($key -ceq $publicUse -and $actual -ne $public)) { throw "Declaration $key" }
        } elseif ($row.export_status -ne 'equal' -or !(Test-TrialValue $actual $row.sent.value)) {
            throw "Export $key"
        }
        $trialValues.Add($key,$actual)
    }
    foreach ($key in $declarations.Keys) { if (!$trialValues.Contains($key)) { throw "Required $key" } }
    if ($trialValues.Count -ne (110 + $declarations.Count) -or !$trialValues.Contains($rate) -or !$trialValues.Contains($area)) { throw 'Trial count' }
}
function Set-TrialValues([string[]]$keys) {
    if (!$book.ReadOnly -or $excel.Workbooks.Count -ne 1 -or $excel.AutomationSecurity -ne 3 -or $excel.EnableEvents) { throw 'Session' }
    $excel.Calculation = -4135
    foreach ($key in $keys) {
        $cell = Read-TrialInput $key
        if ($null -ne $cell.Value2) { throw "Occupied $key" }
        $v = $trialValues[$key]
        if ($v -is [string]) { $cell.Value2 = [string]$v }
        elseif ($v -is [bool]) { $cell.Value2 = [bool]$v }
        else { $cell.Value2 = [double]$v }
        if ($cell.HasFormula -or !(Test-TrialValue $cell.Value2 $v)) { throw "Read-back $key" }
    }
    $excel.Calculation = -4105
}
# Tests only. Compare the remaining addresses of these particular synthetic
# projects in a private Excel instance. No general rule for other projects.
$otherInputs = [ordered]@{}
$launcher = $doc.layout -eq 'launcher'
$types = if ($Variant -eq 'A') { 5 } else { 6 }
if ($CheckInputs -and ($Trial.IsPresent -ne ($launcher -and !$homeCase))) { throw 'Use -Trial only for the cost projects' }

function Read-OtherCell([string]$key) {
    $parts = $key.Split('!')
    $cell = $book.Worksheets.Item($parts[0]).Range($parts[1])
    if ($cell.HasFormula -or $cell.Locked -or $cell.Cells.Count -ne 1) { throw "Editable benchmark input expected $key" }
    return $cell
}
function Read-OtherInputs {
    foreach ($row in $doc.roundtrip.fields) {
        $key = [string]$row.xlsm
        if ($row.state -ne 'different' -or $trialValues.Contains($key)) { continue }
        $group = switch -CaseSensitive -Regex ($key) {
            '^[1-6]!P6$' { 'construction' }
            '^Fenster-finestre!A[BC](19|34)$' { 'window' }
            '^Elektr Ener - Ausil elettrici!E85$' { 'electric' }
            '^calc boden-terr\(det\)![G-M](19|20)$' { 'ground' }
            '^Heizanlagen - Riscaldamento!J198$' { 'reset' }
            '^Heizanlagen - Riscaldamento!L197$' { 'heating' }
            default { throw "Unexpected difference $key" }
        }
        $cell = Read-OtherCell $key
        $actual = $cell.Value2
        if ($null -eq $row.original.value) {
            if ($null -ne $actual -or $group -notin 'electric','ground','reset') { throw "Original blank $key" }
        } elseif (!(Test-TrialValue $actual $row.original.value)) { throw "Original $key" }
        switch ($group) {
            'construction' {
                if ($row.export_status -ne 'equal' -or $actual -isnot [string] -or $actual -cne $row.type_label.value -or
                    [int]$key.Split('!')[0] -gt $types) { throw "Type code $key" }
            }
            { $_ -in 'window','heating' } {
                if ($actual -isnot [bool] -or $actual) { throw "Original false $key" }
            }
            'ground' { if ($row.received.error -cne '#N/A') { throw "Error expected $key" } }
        }
        $otherInputs.Add($key,@{ value=$actual; group=$group })
    }
    $expectedOther = $types + 4 + 1 + 14
    if (!$launcher) { $expectedOther += 2 }
    if ($otherInputs.Count -ne $expectedOther) { throw "Unexpected number of residual fields $($otherInputs.Count)" }
}
function Set-OtherInputs {
    if (!$book.ReadOnly -or $excel.Workbooks.Count -ne 1 -or $excel.AutomationSecurity -ne 3 -or $excel.EnableEvents) { throw 'Session' }
    $excel.Calculation = -4135
    foreach ($key in $otherInputs.Keys) {
        $cell = Read-OtherCell $key
        $v = $otherInputs[$key].value
        $got = $cell.Value2
        switch ($otherInputs[$key].group) {
            'ground' {
                if ($got -isnot [int] -or $got -ge -2146800000 -or ($got -band 65535) -ne 2042) { throw "Ground #N/A required $key" }
            }
            'reset' { if ($got -isnot [bool] -or $got) { throw "Heating false required $key" } }
            'electric' { if ($got -isnot [double] -or $got -ne 3) { throw "Electric 3 required $key" } }
            default { if ($null -ne $got) { throw "Blank required $key" } }
        }
        # The additional resets are restricted to this in-memory experiment.
        if ($null -eq $v) { $cell.Value2 = $null }
        elseif ($v -is [string]) { $cell.Value2 = [string]$v }
        elseif ($v -is [bool]) { $cell.Value2 = [bool]$v }
        else { throw "Unexpected benchmark input $key" }
        if ($cell.HasFormula -or ($null -eq $v -and $null -ne $cell.Value2) -or
            ($null -ne $v -and !(Test-TrialValue $cell.Value2 $v))) { throw "Other cells $key" }
    }
    $excel.Calculation = -4105
}

function Save-Benchmark([string]$stage) {
    if (!$book.ReadOnly -or $excel.Workbooks.Count -ne 1 -or $excel.AutomationSecurity -ne 3 -or $excel.EnableEvents -or
        $excel.CalculationState -ne 0 -or $book.FullName -ne $jobs[1].path -or $book.Worksheets.Count -ne 93 -or !$book.VBASigned -or
        $dir.StartsWith('\\') -or (Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint -or
        $stage -notin 'Restored','Inputs') { throw 'Benchmark copy' }
    $dest = Join-Path $dir "$Variant-$stage"
    [void](New-Item -Path $dest -ItemType Directory -ErrorAction Stop)
    $copy = Join-Path $dest 'KIONOV-Pruefung.xlsm'
    if (Test-Path -LiteralPath $copy) { throw 'New path required' }
    $book.SaveCopyAs($copy)
    if (!$book.ReadOnly -or $book.FullName -ne $task.path -or (Get-FileHash -LiteralPath $task.path).Hash -ne $task.hash) {
        throw 'Workbook changed'
    }
    Write-Output "BP-EXCEL-COPY $Variant $stage $((Get-FileHash -LiteralPath $copy).Hash)"
}

function Write-Observation([string]$label, [string]$out) {
        $excel.CalculateFullRebuild()
        if ($excel.CalculationState -ne 0) { throw 'Calculation incomplete' }
        $values = [ordered]@{}
        $errors = [ordered]@{}
        foreach ($row in $doc.roundtrip.results) {
            $sheet, $address = $row.xlsm.Split('!')
            if ($address -cnotmatch '^[A-Z]{1,3}[1-9][0-9]*$') { throw 'Excel address' }
            $cell = $book.Worksheets.Item($sheet).Range($address)
            if (!$cell.HasFormula -or $cell.Cells.Count -ne 1) { throw "Formula expected $($row.id)" }
            $v = $cell.Value2
            if ($v -is [int] -and $v -lt -2146800000) {
                $kind = switch ($v -band 65535) {
                    2007 { '#DIV/0!' }
                    2042 { '#N/A' }
                    default { throw "Unexpected Excel error $v" }
                }
                $errors[$row.id] = $kind
            } else {
                $values[$row.id] = $v
            }
        }
        $json = [ordered]@{source_sha256=$task.hash; version='1.3.7'; variant=$Variant; file=$label;
                           values=$values; errors=$errors} | ConvertTo-Json -Depth 6
        $data = [Text.Encoding]::UTF8.GetBytes($json)
        $stream = [IO.File]::Open($out, [IO.FileMode]::CreateNew)
        try { $stream.Write($data, 0, $data.Length) } finally { $stream.Dispose() }
        Write-Output "BP-EXCEL-REBUILD $Variant $($label) $($values.Count) $($errors.Count)"
}
# Read the five locations at three signed offsets in the isolated read-only
# original, after all unchanged values needed by the import check were read.
function Write-ElevationChecks {
    if (!$elevation -or !$NoCopies -or $task.name -cne 'Original') { throw 'Elevation study required' }
    $sheet = $book.Worksheets.Item("Objektdaten - dati dell'oggetto")
    $month = $book.Worksheets.Item('monatliche Berechnung')
    $heat = $book.Worksheets.Item('HWB-Qh').Range('J37')
    $cool = $book.Worksheets.Item('KB+Entf-Qc+deum').Range('J37')
    $g = $sheet.Range('I15')
    $p = $sheet.Range('I16')
    $t = $sheet.Range('I17')
    $d = $sheet.Range('G18')
    foreach ($cell in @($g,$p,$t,$d)) {
        if ($cell.HasFormula -or $cell.Locked -or $cell.Cells.Count -ne 1) { throw 'Expected an editable location' }
    }
    $groups = if ($Variant -ceq 'A') { 1,2,3,4 } else { 2 }
    $records = @()
    foreach ($group in $groups) {
        $town = if ($group -ne 2) { 1 } elseif ($Variant -ceq 'A') { 9 } else { 25 }
        foreach ($delta in @(-100,0,100)) {
            if (!$book.ReadOnly -or $excel.Workbooks.Count -ne 1 -or $excel.AutomationSecurity -ne 3 -or
                $excel.EnableEvents -or $book.FullName -ne $task.path -or $excel.Visible) { throw 'Session' }
            $excel.Calculation = -4135
            $g.Value2 = [double]$group
            if ($group -in 1,4) { $p.Value2 = [double]1 } else { [void]$p.ClearContents() }
            $t.Value2 = [double]$town
            $d.Value2 = [double]$delta
            $excel.Calculation = -4105
            $excel.CalculateFullRebuild()
            if ($excel.CalculationState -ne 0 -or $d.Value2 -ne $delta) { throw 'Calculation incomplete' }
            $values = [ordered]@{
                reference = $sheet.Range('F18').Value2
                january = $month.Range('C158').Value2
                july = $month.Range('C164').Value2
                design = $sheet.Range('G30').Value2
                heat = $heat.Value2
                cool = $cool.Value2
            }
            foreach ($value in $values.Values) {
                if ($value -isnot [double] -or [math]::Abs($value) -gt 1e7) { throw 'Expected numeric results' }
            }
            $records += [ordered]@{group=$group; town=$town; delta=$delta; values=$values}
        }
    }
    $docOut = [ordered]@{source_sha256=$task.hash; version='1.3.7'; variant=$Variant; rows=$records}
    $bytes = [Text.Encoding]::UTF8.GetBytes(($docOut | ConvertTo-Json -Depth 6))
    $stream = [IO.File]::Open((Join-Path $dir "$Variant-Elevation.json"), [IO.FileMode]::CreateNew)
    try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
    Write-Output "BP-EXCEL-ELEVATION $Variant $($records.Count) OK"
}
$owner = $false
$book = $null
$excel = $null
try {
    $excel = New-Object -ComObject Excel.Application
    if ($excel.Workbooks.Count -or $excel.Visible) { throw 'Use an isolated Excel instance' }
    $owner = $true
    $excel.AutomationSecurity = 3
    $excel.EnableEvents = $false
    $excel.DisplayAlerts = $false
    foreach ($task in $jobs) {
        if ($excel.Workbooks.Count -or $excel.AutomationSecurity -ne 3 -or $excel.EnableEvents) { throw 'Excel session' }
        [void]$excel.Workbooks.Open([string]$task.path,0,$true)
        # Excel may still return the transient loading object after Open.
        for ($i=0; $i -lt 40; $i++) {
            Start-Sleep -Milliseconds 500
            if ($excel.Workbooks.Count -ne 1) { continue }
            $book = $excel.Workbooks.Item(1)
            if ($book.ReadOnly -and $book.FullName -eq $task.path -and $book.Worksheets.Count -eq 93) { break }
        }
        if (!$book -or !$book.ReadOnly -or $book.FullName -ne $task.path -or $book.Worksheets.Count -ne 93 -or
            $excel.Workbooks.Count -ne 1) {
            $count = $excel.Workbooks.Count
            if (!$book) { throw "Read-only workbook expected ($count)" }
            throw "Check read-only workbook ($count / $($book.ReadOnly) / $($book.Worksheets.Count) / $($book.FullName -eq $task.path))"
        }
        $general = $book.Worksheets.Item('Allg. Daten - dati generali')
        if ($general.Range('K4').Value2 -ne '1.3.7' -or $general.Range('E13').Value2 -cne $expected) {
            throw 'Unexpected Excel project or version'
        }
        if ($elevation -or $homeCase -or $nature -or $renovation) {
            $obj = $book.Worksheets.Item("Objektdaten - dati dell'oggetto")
            $reference = if ($elevation -and $Variant -ceq 'B') { 1520 } else { 262 }
            $offset = $obj.Range('G18').Value2
            if ($offset -isnot [double] -or $offset -ne 0 -or $obj.Range('F18').Value2 -ne $reference) {
                throw 'Expected an explicit zero relative to the selected municipality'
            }
        }
        Write-Observation $task.name $task.out
        if ($Trial -and $task.name -eq 'Original') { Read-TrialSource }
        if ($Trial -and $task.name -eq 'Import') {
            Set-TrialValues @($trialValues.Keys | Where-Object { $_ -cne $rate -and $_ -cne $area -and $_ -cnotin $declarations.Keys })
            Write-Observation 'Transfer' (Join-Path $dir "$Variant-Transfer.json")
            Set-TrialValues @($rate)
            Write-Observation 'Costs' (Join-Path $dir "$Variant-Costs.json")
            Set-TrialValues @($area)
            Write-Observation 'Restored' (Join-Path $dir "$Variant-Restored.json")
            foreach ($key in $declarations.Keys) {
                Set-TrialValues @($key)
                $label = $declarations[$key]
                Write-Observation $label (Join-Path $dir "$Variant-$label.json")
            }
            foreach ($key in $trialValues.Keys) {
                if (!(Test-TrialValue (Read-TrialInput $key).Value2 $trialValues[$key])) { throw "Rebuild $key" }
            }
        }
        if ($CheckInputs -and $task.name -eq 'Original') { Read-OtherInputs }
        if ($CheckElevations -and $task.name -eq 'Original') { Write-ElevationChecks }
        if ($CheckInputs -and $task.name -eq 'Import') {
            if ($Trial -and !$NoCopies) { Save-Benchmark 'Restored' }
            Set-OtherInputs
            Write-Observation 'Inputs' (Join-Path $dir "$Variant-Inputs.json")
            if (!$NoCopies) { Save-Benchmark 'Inputs' }
        }
        $book.Close($false)
        $book = $null
        if ((Get-FileHash -LiteralPath $task.path).Hash -ne $task.hash) { throw 'Source changed' }
    }
} finally {
    if ($owner) {
        if ($book) { $book.Close($false) }
        $excel.Quit()
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($excel)
    }
}
