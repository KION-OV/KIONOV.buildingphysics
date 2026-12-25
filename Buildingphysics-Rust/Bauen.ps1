[CmdletBinding()]
param(
    [switch]$Tests,
    [switch]$SolverTests,
    [switch]$Bedienpruefung,
    [switch]$MitSolver,
    [switch]$MitPlanReader,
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
    $planRoot = if ($env:KIONOV_PLAN_ROOT) { $env:KIONOV_PLAN_ROOT } else { Join-Path $PSScriptRoot '..\..\KIONOV-plan' }
    $zig = Join-Path $planRoot 'Plan-Rust\target\tools'
    $tools = Join-Path $zig 'ucrt64\bin'
    if ($env:KIONOV_MINGW_BIN) { $tools = $env:KIONOV_MINGW_BIN }
    $env:PATH = "$tools;$runtime;$cargoDir;$wasPath"
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Cargo fehlt.' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
    if ((Test-Path -LiteralPath "$zig\kplan-cc.exe") -and !$env:CC_x86_64_pc_windows_gnu) {
        $env:PATH = "$zig;$env:PATH"
        $env:CC_x86_64_pc_windows_gnu = 'kplan-cc.exe'
        $env:AR_x86_64_pc_windows_gnu = 'kplan-ar.exe'
        $env:ZIG_GLOBAL_CACHE_DIR = Join-Path $PSScriptRoot 'target\zig-cache'
        $env:ZIG_LOCAL_CACHE_DIR = Join-Path $PSScriptRoot 'target\zig-local'
    }
    cargo build --offline --locked --release
    if ($LASTEXITCODE -ne 0) { throw "Cargo build $LASTEXITCODE" }
    function Build-KionovPlanHelper([string]$SourceName, [string]$Name, [switch]$Reader) {
        $params = @('--target-dir', $target, '--jobs', $env:CARGO_BUILD_JOBS)
        if ($Reader) { $params += '--reader' }
        python -B -X utf8 Linux/PlanReader/build_writer.py @params
        if ($LASTEXITCODE -ne 0) { throw "Cargo $Name $LASTEXITCODE" }
        $destination = Join-Path $PSScriptRoot $Name
        $built = Join-Path $target "release\$SourceName"
        $sum = (Get-FileHash -LiteralPath $built -Algorithm SHA256).Hash.ToLowerInvariant()
        Copy-Item -LiteralPath $built -Destination $destination -Force
        if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -ne $sum) { throw $Name }
        [IO.File]::WriteAllText("$destination.sha256", "$sum  $Name" + [char]10, [Text.Encoding]::ASCII)
    }
    if ($MitPlanReader) { Build-KionovPlanHelper 'kionov-plan.exe' 'KIONOV-PlanReader.exe' -Reader }
    if ($MitPlanWriter) { Build-KionovPlanHelper 'kionov-planwriter.exe' 'KIONOV-PlanWriter.exe' }
    if ($Tests -or $SolverTests) {
        $testArgs = @('test','--offline','--locked','--release')
        if ($SolverTests) { $testArgs += @('--','--include-ignored','--test-threads=2') }
        cargo @testArgs
        if ($LASTEXITCODE -ne 0) { throw "Cargo test $LASTEXITCODE" }
    }
    $app = Join-Path $PSScriptRoot 'KIONOV-buildingphysics.exe'
    Copy-Item -LiteralPath (Join-Path $target 'release\kionov-buildingphysics.exe') -Destination $app -Force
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
