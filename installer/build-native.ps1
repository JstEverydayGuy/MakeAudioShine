param([string] $MakeNsis = 'makensis.exe')
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo build --locked --release --bin make-audio-shine
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    New-Item dist -ItemType Directory -Force | Out-Null
    & $MakeNsis /DNATIVE_PAYLOAD installer/setup.nsi
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    cargo build --locked --release --bin make-audio-shine-setup --features native-setup
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    Copy-Item target/release/make-audio-shine-setup.exe dist/MakeAudioShine-Native-Setup-x64.exe
} finally {
    Pop-Location
}
