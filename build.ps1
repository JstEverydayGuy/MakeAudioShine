param([switch]$SkipInstaller, [string]$VbCableDir)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo test --locked
if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
cargo build --locked --release
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
New-Item -ItemType Directory -Force dist | Out-Null
$stage = Join-Path $PWD 'dist\MakeAudioShine-portable'
if (Test-Path $stage) { throw 'Portable staging directory exists. Move it out of dist before rebuilding.' }
New-Item -ItemType Directory -Force $stage, (Join-Path $stage 'Collections') | Out-Null
Copy-Item 'target\release\make-audio-shine.exe', 'README.md', 'LICENSE', 'THIRD-PARTY-NOTICES.md' $stage
Copy-Item 'DEPENDENCY-LICENSES.txt' $stage
Copy-Item 'assets\fonts\OFL.txt' (Join-Path $stage 'Encode-Sans-OFL.txt')
Copy-Item 'assets\lucide\LICENSE' (Join-Path $stage 'Lucide-LICENSE.txt')
Compress-Archive -Path $stage -DestinationPath 'dist\MakeAudioShine-portable-x64.zip' -Force
if (!$SkipInstaller) {
    $nsis = Get-Command makensis.exe -ErrorAction SilentlyContinue
    $exe = if ($nsis) { $nsis.Source } else { Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe' }
    if (!(Test-Path $exe)) { Write-Warning 'NSIS not found. Portable ZIP built; install NSIS to build installer.' }
    else {
        $nsisArgs = @()
        if ($VbCableDir) {
            $vendor = (Resolve-Path -LiteralPath $VbCableDir).Path
            if (!(Test-Path -LiteralPath (Join-Path $vendor 'VBCABLE_Setup_x64.exe'))) {
                throw 'VbCableDir must contain the complete, extracted official VB-Cable package.'
            }
            $nsisArgs += "/DVBCABLE_DIR=$vendor"
        }
        Push-Location installer
        try {
            & $exe @nsisArgs setup.nsi
            if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
        } finally { Pop-Location }
    }
}
