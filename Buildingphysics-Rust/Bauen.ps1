[CmdletBinding()]
param(
    [switch]$Tests,
    [switch]$SolverTests,
    [switch]$Bedienpruefung,
    [switch]$MitSolver,
    [switch]$MitPlanWriter,
    [int]$Jobs = 3
)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$wasPath = $env:PATH
$wasRust = $env:RUSTUP_TOOLCHAIN
$wasOffline = $env:CARGO_NET_OFFLINE
$wasJobs = $env:CARGO_BUILD_JOBS
$nativeVars = @{}
foreach ($name in 'CC_x86_64_pc_windows_gnu','AR_x86_64_pc_windows_gnu','ZIG_GLOBAL_CACHE_DIR','ZIG_LOCAL_CACHE_DIR') {
    $nativeVars[$name] = [Environment]::GetEnvironmentVariable($name)
}
try {
    $triple = 'x86_64-pc-windows-gnu'
    $env:RUSTUP_TOOLCHAIN = "stable-$triple"
    $env:CARGO_BUILD_JOBS = [Math]::Max(1, $Jobs)
    $env:CARGO_NET_OFFLINE = 'true'
    $cargoDir = Join-Path $HOME '.cargo\bin'
    $runtime = Join-Path $HOME ".rustup\toolchains\stable-$triple\lib\rustlib\$triple\bin\self-contained"
    $tools = Join-Path $PSScriptRoot '..\Plan-Rust\target\tools\ucrt64\bin'
    if ($env:KIONOV_MINGW_BIN) { $tools = $env:KIONOV_MINGW_BIN }
    $env:PATH = "$tools;$runtime;$cargoDir;$wasPath"
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Cargo fehlt.' }
    $zig = Join-Path $PSScriptRoot '..\Plan-Rust\target\tools'
    if ((Test-Path -LiteralPath "$zig\kplan-cc.exe") -and !$env:CC_x86_64_pc_windows_gnu) {
        $env:PATH = "$zig;$env:PATH"
        $env:CC_x86_64_pc_windows_gnu = 'kplan-cc.exe'
        $env:AR_x86_64_pc_windows_gnu = 'kplan-ar.exe'
        $env:ZIG_GLOBAL_CACHE_DIR = Join-Path $PSScriptRoot 'target\zig-cache'
        $env:ZIG_LOCAL_CACHE_DIR = Join-Path $PSScriptRoot 'target\zig-local'
    }
    cargo build --offline --locked --release
    if ($LASTEXITCODE -ne 0) { throw "Cargo build $LASTEXITCODE" }
    if ($MitPlanWriter) {
        python -B -X utf8 Linux/PlanReader/build_writer.py --target-dir target --jobs $env:CARGO_BUILD_JOBS
        if ($LASTEXITCODE -ne 0) { throw "Cargo PlanWriter $LASTEXITCODE" }
        $writer = Join-Path $PSScriptRoot 'KIONOV-PlanWriter.exe'
        $built = Join-Path $PSScriptRoot 'target\release\kionov-planwriter.exe'
        $sum = (Get-FileHash -LiteralPath $built -Algorithm SHA256).Hash.ToLowerInvariant()
        Copy-Item -LiteralPath $built -Destination $writer -Force
        if ((Get-FileHash -LiteralPath $writer -Algorithm SHA256).Hash -ne $sum) { throw 'KIONOV-PlanWriter' }
        [IO.File]::WriteAllText("$writer.sha256", "$sum  KIONOV-PlanWriter.exe" + [char]10, [Text.Encoding]::ASCII)
    }
    if ($Tests -or $SolverTests) {
        $testArgs = @('test','--offline','--locked','--release')
        if ($SolverTests) { $testArgs += @('--','--include-ignored','--test-threads=2') }
        cargo @testArgs
        if ($LASTEXITCODE -ne 0) { throw "Cargo test $LASTEXITCODE" }
    }
    $app = Join-Path $PSScriptRoot 'KIONOV-buildingphysics.exe'
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'target\release\kionov-buildingphysics.exe') -Destination $app -Force
    Get-FileHash -LiteralPath $app -Algorithm SHA256
    if ($Bedienpruefung -or $MitSolver) {
        $test = Join-Path $PSScriptRoot ('Testlaeufe\Desktop-' + (Get-Date -Format 'yyyyMMdd-HHmmssfff'))
        $argument = if ($MitSolver) { '--probe-solver' } else { '--probe' }
        & $app $argument $test | Out-Null
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath "$test\Bedienpruefung.txt")) {
            throw "Desktop-Test $LASTEXITCODE. Details in Lokal\Fehler.txt"
        }
        Get-Content -LiteralPath "$test\Bedienpruefung.txt" -Encoding utf8
    }
} finally {
    foreach ($name in $nativeVars.Keys) { [Environment]::SetEnvironmentVariable($name,$nativeVars[$name]) }
    $env:PATH = $wasPath
    $env:RUSTUP_TOOLCHAIN = $wasRust
    $env:CARGO_NET_OFFLINE = $wasOffline
    $env:CARGO_BUILD_JOBS = $wasJobs
    Pop-Location
}
