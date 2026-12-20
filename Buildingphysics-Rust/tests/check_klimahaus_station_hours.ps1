#requires -Version 5.1
# Synthetic station only. This test never opens Excel.
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$folder=[IO.Directory]::CreateDirectory((Join-Path ([IO.Path]::GetTempPath()) ('kh-weather-'+[guid]::NewGuid().ToString('N'))))
$path=Join-Path $folder.FullName 'clima_Test.csv'
try {
    $data=[Text.StringBuilder]::new()
    $month=1
    foreach($n in 1..8760) {
        if ($n -in 744,1440,2184,2904,3648,4368,5112,5856,6576,7320,8040) {$month++}
        [void]$data.AppendLine("$month;$n;-1,25;-0,0007"+(';0'*22))
    }
    [IO.File]::WriteAllText($path,$data.ToString())
    $source=[pscustomobject]@{station='Test';sha256=(Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant()}
    $doc=[pscustomobject]@{Stundenklima=[pscustomobject]@{source=$source;correction_m=-50.0}}
    $first=$null
    foreach ($file in 'KlimaHaus-Statik.ps1','KlimaHaus-Projekt.ps1') {
        $errors=$null
        $program=Join-Path (Split-Path -Parent $PSScriptRoot) $file
        $tree=[Management.Automation.Language.Parser]::ParseFile($program,[ref]$null,[ref]$errors)
        if ($errors.Count) {throw $errors[0]}
        $methods=foreach ($name in 'Get-KlimaHausStationHours','Assert-KlimaHausStationHours') {
            $found=@($tree.FindAll({param($item)
                $item -is [Management.Automation.Language.FunctionDefinitionAst] -and $item.Name -ceq $name
            },$false))
            if ($found.Count -ne 1) {throw "Missing $name in $file"}
            $found[0].Extent.Text
        }
        $code=$methods -join [Environment]::NewLine
        if ($first -and $first -cne $code) {throw 'Unequal Excel adapters'}
        $first=$code
    }
    . ([scriptblock]::Create($first))
    if ($null -ne (Get-KlimaHausStationHours ([pscustomobject]@{}) $folder.FullName)) {throw 'legacy'}
    $expected=Get-KlimaHausStationHours $doc $folder.FullName
    if ($expected.Length -ne 17520 -or $expected[0,0] -ne -0.925 -or $expected[8759,1] -ne -0.0007) {throw 'hours'}
    $actual=[Array]::CreateInstance([object],[int[]]@(8760,2),[int[]]@(1,1))
    [array]::Copy($expected,$actual,$actual.Length)
    $cells=[pscustomobject]@{Value2=$actual;CountLarge=17520;HasFormula=$false;Locked=$false;MergeCells=$false}
    Assert-KlimaHausStationHours $expected $cells
    # IMPORTA can leave a pristine 1.3.7 template series under the right
    # city name. Only an unchanged pre-import range may trigger a reload.
    $choose=$tree.Find({param($item)
        $item -is [Management.Automation.Language.FunctionDefinitionAst] -and $item.Name -ceq 'Test-ImportStationReload'
    },$false)
    if (!$choose) {throw 'No check of the station left by IMPORTA'}
    . ([scriptblock]::Create($choose.Extent.Text))
    $initial=$actual.Clone()
    $initial[1,1]=7.5
    $initial[8760,2]=0.005
    if (Test-ImportStationReload $expected $initial $cells) {throw 'already valid'}
    $cells.Value2=$initial.Clone()
    if (!(Test-ImportStationReload $expected $initial $cells)) {throw 'template not reloaded'}
    foreach ($case in 'outside','partial','formula','humidity','blank') {
        $cells.Value2=$initial.Clone()
        $cells.HasFormula=$false
        switch ($case) {
            'outside' {$cells.Value2[2,1]=17.8}
            'partial' {$cells.Value2[1,1]=$expected[0,0]}
            'formula' {$cells.HasFormula=$true}
            'humidity' {$cells.Value2[8760,2]=0.004}
            'blank' {$cells.Value2[13,1]=$null}
        }
        try {
            [void](Test-ImportStationReload $expected $initial $cells)
            throw "Unexpected reload $case"
        } catch {if ($_.Exception.Message -notmatch 'Klima') {throw}}
    }
    $cells.Value2=$actual
    $cells.HasFormula=$false
    foreach ($case in 'value','formula','path','sha','row') {
        $cells.HasFormula=$false
        $actual[8760,2]=-0.0007
        $source.station='Test'
        $source.sha256=(Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant()
        $rejected=$false
        switch ($case) {
            'value' {$actual[8760,2]=0.}
            'formula' {$cells.HasFormula=$true}
            'path' {$source.station='../Test'}
            'sha' {$source.sha256='0'*64}
            'row' {
                [IO.File]::WriteAllText($path,$data.ToString().Replace('12;8760;', '12;8759;'))
                $source.sha256=(Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant()
            }
        }
        try {
            if ($case -in 'value','formula') {Assert-KlimaHausStationHours $expected $cells}
            else {$null=Get-KlimaHausStationHours $doc $folder.FullName}
        } catch {if ($_.Exception.Message -notmatch '8760|Klima') {throw};$rejected=$true}
        if (!$rejected) {throw $case}
    }
    'Station hours OK'
} finally {
    if (Test-Path -LiteralPath $path) {Remove-Item -LiteralPath $path}
    [IO.Directory]::Delete($folder.FullName)
}
