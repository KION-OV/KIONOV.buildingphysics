# Install per-user entry points, or refresh an existing project shortcut.
[CmdletBinding()]
param([string[]]$Shortcut)
$ErrorActionPreference = 'Stop'
$app = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'KIONOV-buildingphysics.exe')).Path
$shell = New-Object -ComObject WScript.Shell
if (!$Shortcut) {
    $Shortcut = foreach ($folder in 'DesktopDirectory','Programs') {
        Join-Path ([Environment]::GetFolderPath($folder)) 'KIONOV.buildingphysics.lnk'
    }
}
foreach ($file in $Shortcut) {
    $path = [IO.Path]::GetFullPath($file)
    if ([IO.Path]::GetExtension($path) -ne '.lnk') { throw "Windows .lnk required: $path" }
    $link = $shell.CreateShortcut($path)
    if (Test-Path -LiteralPath $path) {
        if ($link.TargetPath -ne $app) { throw "Different application: $path" }
    } else {
        $link.TargetPath = $app
        $link.WorkingDirectory = $PSScriptRoot
        $link.Description = 'KIONOV.buildingphysics'
    }
    $argumentsBefore = $link.Arguments
    if ($link.IconLocation -ne "$app,0") {
        $link.IconLocation = "$app,0"
        $link.Save()
    }
    $saved = $shell.CreateShortcut($path)
    if ($saved.TargetPath -ne $app -or $saved.IconLocation -ne "$app,0" -or
        $saved.Arguments -cne $argumentsBefore) { throw "Verification failed: $path" }
    $path
}
