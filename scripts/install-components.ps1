param([string]$Destination)
$ErrorActionPreference='Stop'
if (-not $Destination) {
    $Destination = if (Test-Path -LiteralPath (Join-Path $PSScriptRoot '../rockykit.exe') -PathType Leaf) {
        Join-Path $PSScriptRoot '../components'
    } else {
        Join-Path $PSScriptRoot '../target/release/components'
    }
}
$packages=@(
    @{Name='qpdf'; Url='https://github.com/qpdf/qpdf/releases/download/v12.4.2/qpdf-12.4.2-mingw64.zip'; Hash='773d2fa0c7d161e2271430734338e560a07b25d0edf11ceee8e53de435012766'}
    @{Name='ffmpeg'; Url='https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip'; Hash='b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd'}
    @{Name='poppler'; Url='https://github.com/oschwartz10612/poppler-windows/releases/download/v26.09.0-0/Release-26.09.0-0.zip'; Hash='7a6f256a0ddf7536182246a5733331bf4677cbcc34f4663774947ad34556c8d0'}
)
New-Item -ItemType Directory -Force -Path $Destination | Out-Null
foreach($package in $packages){
    $dest=Join-Path $Destination $package.Name
    if(Test-Path -LiteralPath $dest){continue}
    $stage=Join-Path $Destination ([Guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $stage | Out-Null
    $zip=Join-Path $stage 'package.zip'
    Invoke-WebRequest $package.Url -OutFile $zip
    if((Get-FileHash $zip -Algorithm SHA256).Hash -ne $package.Hash){throw 'Component checksum mismatch'}
    Expand-Archive -LiteralPath $zip -DestinationPath $stage
    $dirs=@(Get-ChildItem -LiteralPath $stage -Directory)
    if($dirs.Count -ne 1){throw 'Unexpected package layout'}
    Move-Item -LiteralPath $dirs[0].FullName -Destination $dest
    Remove-Item -LiteralPath $zip
    Remove-Item -LiteralPath $stage
    Write-Output "Installed $($package.Name)"
}
