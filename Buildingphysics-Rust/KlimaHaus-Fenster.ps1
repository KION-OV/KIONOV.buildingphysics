# Windows PowerShell 5.1. Read two workbooks that the operator already
# opened. No new instance, workbook, activation, recalculation, or save.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Original,
    [Parameter(Mandatory=$true)][string]$Imported,
    [Parameter(Mandatory=$true)][ValidatePattern('^[0-9a-f]{64}$')][string]$Digest,
    [Parameter(Mandatory=$true)][ValidatePattern('^[0-9a-f]{64}$')][string]$AreaDigest
)
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
Set-StrictMode -Version Latest
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$phase='Dateien / File'
function Read-LocalHash([string]$Path) {
    $stream=[IO.File]::Open($Path,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite)
    $sha=[Security.Cryptography.SHA256]::Create()
    try {return [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','').ToLowerInvariant()}
    finally {$sha.Dispose(); $stream.Dispose()}
}
function Confirm-Local([string]$Path,[string]$Pin,[string]$Ext) {
    $file=Get-Item -LiteralPath $Path
    if ($file.FullName -ine $Path -or $file.FullName -notmatch '^[A-Za-z]:\\' -or
        $file.PSIsContainer -or $file.Extension -ine $Ext -or $file.Length -gt 64MB -or
        $file.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or (Read-LocalHash $Path) -cne $Pin) {throw 'SHA-256'}
    return $file
}
function Confirm-Books {
    if (!$app.Visible -or !$app.Interactive -or !$app.Ready -or !$app.EnableEvents -or
        !$app.DisplayAlerts -or $app.Calculation -ne -4105 -or $app.CalculationState -ne 0 -or
        $app.CalculationVersion -ne $calculation -or $app.ActiveWindow.Hwnd -ne $active) {throw 'Excel'}
    foreach($side in $sides) {
        $bk=$side.book
        if ($bk.FullName -ine $side.file.FullName -or $bk.Windows.Count -ne 1 -or
            !$bk.Windows.Item(1).Visible -or $bk.Windows.Item(1).Hwnd -ne $side.hwnd -or
            $bk.Saved -ne $side.saved -or $bk.AutoSaveOn -or $bk.Worksheets.Count -ne 93 -or $bk.Sheets.Count -ne 98) {
            throw 'Projekt / Progetto'
        }
        $general=$bk.Worksheets.Item('Allg. Daten - dati generali')
        if ($general.Range('K4').Value2 -ne '1.3.7' -or $general.Range('E13').Value2 -cne $plan.project) {throw 'ID'}
    }
}
function Read-Point($Book,[string]$Name,[bool]$InputCell) {
    if ($Name -cnotmatch '^[^!\[\]?:*\\/]{1,31}![A-Z]{1,3}[1-9][0-9]{0,6}$') {throw 'Adresse / Indirizzo'}
    $page,$address=$Name.Split('!')
    $sheet=$Book.Worksheets.Item([string]$page)
    $cell=$sheet.Range([string]$address)
    if ($sheet.Name -cne $page -or $cell.CountLarge -ne 1 -or $cell.Address().Replace('$','') -cne $address -or
        $null -eq $cell.HasFormula -or $cell.HasFormula -ne (!$InputCell)) {throw 'Zelle / Cella'}
    $v=$cell.Value2
    if ($null -eq $v -and $InputCell) {return [ordered]@{xlsm=$Name;value=$null}}
    if ($v -is [int] -and $v -lt -2146800000) {
        $code=switch ($v -band 65535) {
            2000 { '#NULL!' }
            2007 { '#DIV/0!' }
            2015 { '#VALUE!' }
            2023 { '#REF!' }
            2029 { '#NAME?' }
            2036 { '#NUM!' }
            2042 { '#N/A' }
            default {throw 'Excel'}
        }
        return [ordered]@{xlsm=$Name;value=$null;error=$code}
    }
    if ($v -isnot [double] -and $v -isnot [bool] -and $v -isnot [string]) {throw 'Excel'}
    return [ordered]@{xlsm=$Name;value=$v}
}
function Read-Window($Side) {
    $script:phase='Eingaben / Dati'
    $bk=$Side.book
    $all=[Collections.Generic.List[object]]::new()
    foreach ($area in $areas) {
        $sheet=$bk.Worksheets.Item([string]$area.name)
        if ($sheet.Name -cne $area.name -or $area.last -cnotmatch '^[A-Z]{1,3}[1-9][0-9]{0,6}$') {throw 'Blatt / Foglio'}
        $range=$sheet.Range(('A1:'+$area.last))
        if ($range.CountLarge -gt 2000000 -or $range.CountLarge -lt 2) {throw 'Bereich / Intervallo'}
        $cells=$range.Value2
        foreach ($index in $area.cells) {
            $value=$cells.GetValue([int]$index[0],[int]$index[1])
            if ($null -ne $value -and $value -isnot [double] -and $value -isnot [string] -and $value -isnot [bool]) {throw 'Eingabe / Dato'}
            $all.Add($value)
        }
    }
    if ($all.Count -ne 29752) {throw 'Eingaben / Dati'}
    $script:phase='Kennwerte / Risultati'
    $inputs=@(foreach($name in $plan.inputs){Read-Point $bk $name $true})
    $results=@(foreach($name in $plan.results){Read-Point $bk $name $false})
    $obs=[ordered]@{role=$Side.role;sha256=$Side.pin;inputs=$inputs;results=$results}
    return [ordered]@{saved=$Side.saved;values=$all.ToArray();observation=$obs}
}
try {
    $request=Confirm-Local (Join-Path $PSScriptRoot 'Messadressen.json') $Digest '.json'
    $list=Confirm-Local (Join-Path $PSScriptRoot 'Eingabebereiche.json') $AreaDigest '.json'
    $plan=Get-Content -LiteralPath $request.FullName -Encoding UTF8 -Raw | ConvertFrom-Json
    $areas=Get-Content -LiteralPath $list.FullName -Encoding UTF8 -Raw | ConvertFrom-Json
    if ($plan.schema -cne 'kionov.klimahaus.measure/1' -or $plan.version -cne '1.3.7' -or
        $plan.layout -cnotin 'launcher','excel' -or $plan.original_sha256 -eq $plan.import_sha256 -or
        $plan.inputs -isnot [array] -or $plan.inputs.Count -gt 4096 -or
        $plan.results -isnot [array] -or $plan.results.Count -ne 154 -or $areas.Count -gt 93) {throw 'Adressen / Indirizzi'}
    $left=Confirm-Local $Original $plan.original_sha256 '.xlsm'
    $right=Confirm-Local $Imported $plan.import_sha256 '.xlsm'
    if ($left.Name -ieq $right.Name) {throw 'Dateinamen / Nomi file'}
    $phase='Beide Projekte im selben Excel oeffnen / Aprire i due progetti nello stesso Excel'
    $app=[Runtime.InteropServices.Marshal]::GetActiveObject('Excel.Application')
    $active=$app.ActiveWindow.Hwnd
    $calculation=$app.CalculationVersion
    $sides=@(
        foreach ($file in @($left,$right)) {
            $book=$app.Workbooks.Item($file.Name)
            $originalSide=($file.FullName -ieq $left.FullName)
            $role=if($originalSide){'Original'}else{'Imported'}
            $pin=if($originalSide){$plan.original_sha256}else{$plan.import_sha256}
            @{file=$file;book=$book;role=$role;pin=$pin;saved=$book.Saved;hwnd=$book.Windows.Item(1).Hwnd}
        }
    )
    if ($sides[0].hwnd -eq $sides[1].hwnd) {throw 'Excel'}
    $phase='Excel auf automatische Berechnung stellen und ruhen lassen / Calcolo automatico e Excel a riposo'
    Confirm-Books
    $phase='XVERWEIS / CERCA.X'
    if ($app.WorksheetFunction.XLookup(17,[double[]]@(17),[double[]]@(137)) -ne 137) {throw 'XLOOKUP'}
    $version=[string]$app.Version+'.'+[string]$app.Build
    $out=[ordered]@{build=$version;calculation_version=$calculation}
    foreach($side in $sides) {
        $out[$side.role.ToLowerInvariant()]=Read-Window $side
        Confirm-Books
    }
    # Re-read all values so edits or volatile results cannot silently mix two states.
    foreach($side in $sides) {
        $next=Read-Window $side
        $phase='Projektstand geaendert / Progetto modificato'
        Confirm-Books
        $previous=$out[$side.role.ToLowerInvariant()]
        if ((ConvertTo-Json -InputObject $next -Compress -Depth 9) -cne
            (ConvertTo-Json -InputObject $previous -Compress -Depth 9)) {throw 'Excel'}
    }
    foreach($side in $sides) {
        if ((Read-LocalHash $side.file.FullName) -cne $side.pin) {throw 'SHA-256'}
    }
    Confirm-Books
    Write-Output ('BP-OPEN-OK '+(ConvertTo-Json -InputObject $out -Compress -Depth 9))
} catch {
    Write-Output ('BP-COPY-ERROR '+$phase)
    exit 1
}
