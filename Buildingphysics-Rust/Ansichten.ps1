[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Lauf)
$ErrorActionPreference='Stop'
if ($Lauf -notmatch '^[A-Za-z0-9_-]+$') { throw 'Laufbezeichnung' }
Push-Location -LiteralPath $PSScriptRoot
try {
    $from=Join-Path $PWD ('Testlaeufe\'+$Lauf)
    $log=Get-Content -LiteralPath (Join-Path $from 'Bedienpruefung.txt') -Raw -Encoding utf8
    if ($log -notmatch 'Ende\s*.\s*OK\s*$') { throw 'Bedienpruefung unvollstaendig.' }
    $html=Get-Content -LiteralPath 'Einblick.html' -Raw -Encoding utf8
    $data=[regex]::Match($html, '(?s)const data=(.+?);\s*const names=').Groups[1].Value|ConvertFrom-Json
    if ($data.Count -lt 1) {throw 'Ansichten fehlen.'}
    $list=foreach($view in $data) {
        $base=[string]$view[1]
        if ($base -notmatch '^[A-Za-z0-9_-]+$') { throw 'Ungueltige Ansicht.' }
        $file=$base+'.png'
        $main=Join-Path $from $file
        $de=Join-Path (Join-Path $from 'DE') $file
        $it=Join-Path (Join-Path $from 'IT') $file
        if ((Test-Path -LiteralPath $de) -eq (Test-Path -LiteralPath $it)) { throw ("Sprache "+$base) }
        if (Test-Path -LiteralPath $de) {$it=$main} else {$de=$main}
        if (((Get-FileHash -LiteralPath $de).Hash) -eq ((Get-FileHash -LiteralPath $it).Hash)) {throw ("Gleiches Bild "+$base)}
        [pscustomobject]@{File=$file;Deutsch=$de;Italiano=$it}
    }
    $gallery=Join-Path $PWD 'Einblick'
    $italian=Join-Path $gallery 'IT'
    [IO.Directory]::CreateDirectory($italian)|Out-Null
    foreach($item in $list) {
        Copy-Item -LiteralPath $item.Deutsch -Destination (Join-Path $gallery $item.File) -Force
        Copy-Item -LiteralPath $item.Italiano -Destination (Join-Path $italian $item.File) -Force
    }
    Write-Output "$($list.Count) Ansichten je Sprache."
} finally {
    Pop-Location
}
