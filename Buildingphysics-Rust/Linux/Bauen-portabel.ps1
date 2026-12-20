[CmdletBinding()]
param([int]$Jobs = 2, [switch]$MitPlanReader, [switch]$NurPlanReader, [switch]$MitPlanWriter, [switch]$NurPlanWriter)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$wasPath=$env:Path
$wasTarget=$env:CARGO_TARGET_DIR
$wasLinker=$env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER
$wasRust=$env:RUSTUP_TOOLCHAIN
$cross=@{}
foreach ($k in @('CC_x86_64_unknown_linux_musl','AR_x86_64_unknown_linux_musl','CFLAGS_x86_64_unknown_linux_musl','CRATE_CC_NO_DEFAULTS','ZIG_GLOBAL_CACHE_DIR','ZIG_LOCAL_CACHE_DIR')) {
    $cross[$k]=[Environment]::GetEnvironmentVariable($k)
}
try {
    $hostName='x86_64-pc-windows-gnu'
    $env:RUSTUP_TOOLCHAIN="stable-$hostName"
    $rust=Join-Path $HOME ".rustup\toolchains\stable-$hostName\lib\rustlib\$hostName\bin"
    $tools=Join-Path $PSScriptRoot '..\..\Plan-Rust\target\tools\ucrt64\bin'
    if ($env:KIONOV_MINGW_BIN) { $tools=$env:KIONOV_MINGW_BIN }
    $env:PATH="$rust;$tools;$rust\self-contained;$HOME\.cargo\bin;$wasPath"
    $env:CARGO_TARGET_DIR=Join-Path $PSScriptRoot '..\target\linux'
    $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER='rust-lld'
    # SQLite in the read-only Plan working-copy importer needs a musl C compiler.
    # Honor an explicitly configured target toolchain.
    if (!$env:CC_x86_64_unknown_linux_musl) {
        $base=Join-Path $PSScriptRoot '..\..\Plan-Rust\target\tools'
        if ($env:KIONOV_ZIG_BIN) { $zigBin=$env:KIONOV_ZIG_BIN }
        else { $zigBin=Join-Path $base 'zig\ziglang' }
        $env:PATH="$zigBin;$base;$env:PATH"
        if (!(Get-Command zig.exe -ErrorAction SilentlyContinue)) {
            throw 'KIONOV_ZIG_BIN oder CC_x86_64_unknown_linux_musl festlegen'
        }
        $env:CC_x86_64_unknown_linux_musl='zig cc -target x86_64-linux-musl'
        if (!$env:AR_x86_64_unknown_linux_musl) {
            if (Get-Command kplan-ar.exe -ErrorAction SilentlyContinue) { $env:AR_x86_64_unknown_linux_musl='kplan-ar.exe' }
            elseif (Get-Command llvm-ar.exe -ErrorAction SilentlyContinue) { $env:AR_x86_64_unknown_linux_musl='llvm-ar.exe' }
            else { throw 'AR_x86_64_unknown_linux_musl festlegen' }
        }
        # cc's default --target=x86_64-unknown-linux-musl is not a Zig triple.
        $env:CRATE_CC_NO_DEFAULTS='1'
        $env:CFLAGS_x86_64_unknown_linux_musl="-O2 -ffunction-sections -fdata-sections -fPIC $env:CFLAGS_x86_64_unknown_linux_musl"
        if (!$env:ZIG_GLOBAL_CACHE_DIR) { $env:ZIG_GLOBAL_CACHE_DIR=Join-Path $PSScriptRoot '..\target\zig-cache' }
        if (!$env:ZIG_LOCAL_CACHE_DIR) { $env:ZIG_LOCAL_CACHE_DIR=Join-Path $PSScriptRoot '..\target\zig-local' }
    }
    $target='x86_64-unknown-linux-musl'
    function Copy-KionovLinuxProgram([string]$SourceName, [string]$Name) {
        $program=Join-Path $env:CARGO_TARGET_DIR "$target\release\$SourceName"
        $dest=Join-Path $PSScriptRoot $Name
        $sum=(Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash.ToLowerInvariant()
        Copy-Item -LiteralPath $program -Destination $dest -Force
        if ((Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash -ne $sum) { throw "Kopie · $Name" }
        [IO.File]::WriteAllText("$dest.sha256", "$sum  $Name"+[char]10, [Text.Encoding]::ASCII)
        Write-Output "$sum  $Name"
    }
    if (!$NurPlanReader -and !$NurPlanWriter) {
        cargo build --manifest-path Portable/Cargo.toml --release --locked --offline --target $target --jobs $Jobs
        if ($LASTEXITCODE -ne 0) { throw "Cargo Linux $LASTEXITCODE" }
        Copy-KionovLinuxProgram 'kionov-buildingphysics' 'KIONOV-buildingphysics'
    }
    if ($MitPlanReader -or $NurPlanReader) {
        $env:CARGO_TARGET_DIR=Join-Path $PSScriptRoot '..\target\plan-linux'
        cargo build --manifest-path PlanReader/Cargo.toml --release --locked --offline --target $target --jobs $Jobs
        if ($LASTEXITCODE -ne 0) { throw "Cargo PlanReader $LASTEXITCODE" }
        Copy-KionovLinuxProgram 'kionov-plan' 'KIONOV-PlanReader'
    }
    if ($MitPlanWriter -or $NurPlanWriter) {
        $env:CARGO_TARGET_DIR=Join-Path $PSScriptRoot '..\target\plan-linux'
        python -B -X utf8 PlanReader/build_writer.py --target-dir $env:CARGO_TARGET_DIR --jobs $Jobs --linux
        if ($LASTEXITCODE -ne 0) { throw "Cargo PlanWriter $LASTEXITCODE" }
        Copy-KionovLinuxProgram 'kionov-planwriter' 'KIONOV-PlanWriter'
    }
} finally {
    $env:Path=$wasPath
    $env:CARGO_TARGET_DIR=$wasTarget
    $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=$wasLinker
    $env:RUSTUP_TOOLCHAIN=$wasRust
    foreach ($k in $cross.Keys) { [Environment]::SetEnvironmentVariable($k, $cross[$k]) }
    Pop-Location
}
