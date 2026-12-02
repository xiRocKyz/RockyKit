# Use the project-local Windows toolchain when it is installed.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$toolDir = Join-Path $root '.toolchain'
$localCargo = Join-Path $toolDir 'cargo/bin/cargo.exe'
Push-Location $root
try {
    if (Test-Path -LiteralPath $localCargo) {
        $env:CARGO_HOME = Join-Path $toolDir 'cargo'
        $env:RUSTUP_HOME = Join-Path $toolDir 'rustup'
        $env:TEMP = Join-Path $toolDir 'temp'
        $env:TMP = $env:TEMP
        $env:Path = "$toolDir\cargo\bin;$toolDir\w64devkit\bin;$env:Path"
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = '-C link-self-contained=yes'
        & $localCargo @args
    } else {
        & cargo @args
    }
    $result = $LASTEXITCODE
} finally {
    Pop-Location
}
exit $result
