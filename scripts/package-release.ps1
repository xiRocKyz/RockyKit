#Requires -Version 7.0
# Run after the locked Windows x64 release build and tests.
param(
    [string]$VerifiedComponents,
    [string]$Runtime,
    [string]$Dumpbin
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$exe = Get-Item -LiteralPath (Join-Path $root 'target/release/rockykit.exe')
$version = $exe.VersionInfo.ProductVersion
$metadata = & "$PSScriptRoot/cargo.ps1" metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -Depth 100
if ($LASTEXITCODE -ne 0 -or $version -notmatch '^\d+\.\d+\.\d+$' -or
    $version -ne ($metadata.packages | Where-Object name -eq rockykit).version) {
    throw 'Build the Windows x64 release from the current manifest first.'
}
$vs = "$env:ProgramFiles\Microsoft Visual Studio\*\*\VC"
if (!$Runtime) {
    $Runtime = (Get-ChildItem "$vs\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll" | Sort-Object FullName -Descending | Select-Object -First 1).FullName
}
if (!$Dumpbin) {
    $Dumpbin = (Get-ChildItem "$vs\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" | Sort-Object FullName -Descending | Select-Object -First 1).FullName
}
if (!$Runtime -or !$Dumpbin) { throw 'Specify the x64 Visual C++ runtime and dumpbin.exe paths.' }
if (!(& $Dumpbin /headers $exe.FullName | Select-String '8664 machine')) { throw 'Expected a Windows x64 executable.' }

$work = Join-Path $root "target/package-$([Guid]::NewGuid().ToString('N'))"
$app = Join-Path $work RockyKit
$dist = Join-Path $work dist
foreach ($dir in @($dist, "$app/licenses", "$app/docs", "$app/scripts")) {
    New-Item -ItemType Directory -Path $dir | Out-Null
}
Copy-Item -LiteralPath $exe.FullName, $Runtime, "$root/README.md", "$root/THIRD-PARTY-NOTICES.md" -Destination $app
Copy-Item -LiteralPath "$root/licenses/Huedra-Apache-2.0.txt" -Destination "$app/licenses"
Copy-Item -LiteralPath "$root/docs/system-hdr.md" -Destination "$app/docs"
Copy-Item -LiteralPath "$root/docs/system-tools.md" -Destination "$app/docs"
Copy-Item -LiteralPath "$PSScriptRoot/install-components.ps1" -Destination "$app/scripts"
@"
RockyKit $version for Windows x64

Extract this whole folder and open rockykit.exe. To upgrade, save your work,
close RockyKit and choose Restore HDR and Quit in the tray before replacing it.
Use Ctrl+K to find a tool. Settings includes Check for updates.

For automatic switching, turn on Auto HDR in System. The Steam catalog and
video detection are enabled by default. For compatible built-in players,
Auto HDR sets a Windows user environment variable to load a bundled reader.
Reopen the player once after changing it. If upgrading with Auto HDR already on,
enable Built-in player HDR reader once. Turn it off before deleting RockyKit.
See docs/system-hdr.md for supported players and removal instructions.

The full package includes optional PDF and media components. To add these
to the smaller package, run .\scripts\install-components.ps1 in PowerShell
from this folder. Auto HDR works without them.

https://github.com/xiRocKyz/RockyKit/releases/latest
"@ | Set-Content -LiteralPath "$app/START-HERE.txt" -Encoding utf8

# Group identical license texts, keeping the associated crate names and versions.
$texts = [ordered]@{}
$index = foreach ($pkg in ($metadata.packages | Sort-Object name, version)) {
    if ($pkg.name -eq 'rockykit') { continue }
    $base = Split-Path $pkg.manifest_path -Parent
    $refs = foreach ($file in (Get-ChildItem -LiteralPath $base -File | Sort-Object Name)) {
        if ($file.Name -notmatch '^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT)([-.].*)?$') { continue }
        $body = [IO.File]::ReadAllText($file.FullName).Trim()
        if (!$body) { continue }
        if (!$texts.Contains($body)) { $texts[$body] = $texts.Count + 1 }
        "[$($texts[$body])]"
    }
    if ($pkg.name -eq 'slint') {
        Copy-Item -LiteralPath "$base/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md" -Destination "$app/licenses"
    }
    $source = if ($pkg.source -like 'registry+*') {
        "https://crates.io/crates/$($pkg.name)/$($pkg.version)"
    } else { $pkg.repository }
    "$($pkg.name) $($pkg.version)  $($pkg.license)  $refs  $source"
}
$notices = @('Rust dependency notices, including build and test dependencies', '') + $index
$notices += foreach ($entry in $texts.GetEnumerator()) { "`n[$($entry.Value)]" + [Environment]::NewLine + $entry.Key }
$notices | Set-Content -LiteralPath "$app/licenses/Rust-dependencies.txt" -Encoding utf8

function Write-RockyKitArchive([string]$Suffix) {
    $zip = Join-Path $dist "RockyKit-$version-windows-x64$Suffix.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory($app, $zip, [IO.Compression.CompressionLevel]::Optimal, $true)
    $hash = Get-FileHash -LiteralPath $zip -Algorithm SHA256
    "$($hash.Hash.ToLowerInvariant())  $(Split-Path $zip -Leaf)" | Add-Content -LiteralPath "$dist/SHA256SUMS.txt" -Encoding ascii
}
Write-RockyKitArchive ''

if (!$VerifiedComponents) {
    $VerifiedComponents = Join-Path $work 'verified'
    & "$PSScriptRoot/install-components.ps1" -Destination $VerifiedComponents
}
$components = Join-Path $app 'components'
function Copy-RockyKitBinaries([string]$Folder, [string[]]$Programs) {
    $src = Join-Path $VerifiedComponents $Folder
    $dest = Join-Path $components $Folder
    New-Item -ItemType Directory -Path $dest | Out-Null
    # Include only local transitive dependencies of commands used by the exporter.
    for ($i = 0; $i -lt $Programs.Count; $i++) {
        $path = Join-Path $src $Programs[$i]
        Copy-Item -LiteralPath $path -Destination $dest
        $imports = & $Dumpbin /dependents $path
        if ($LASTEXITCODE -ne 0) { throw "Cannot inspect $path" }
        foreach ($line in $imports) {
            if ($line -match '^\s+([\w.+-]+\.dll)\s*$' -and $Matches[1] -notin $Programs -and
                (Test-Path -LiteralPath (Join-Path $src $Matches[1]) -PathType Leaf)) {
                $Programs += $Matches[1]
            }
        }
    }
}
Copy-RockyKitBinaries 'ffmpeg/bin' @('ffmpeg.exe', 'ffprobe.exe')
Copy-RockyKitBinaries 'qpdf/bin' @('qpdf.exe')
Copy-RockyKitBinaries 'poppler/Library/bin' @('pdftoppm.exe', 'pdftotext.exe', 'pdffonts.exe', 'pdfimages.exe', 'pdfinfo.exe')
Copy-Item -LiteralPath "$VerifiedComponents/ffmpeg/LICENSE", "$VerifiedComponents/ffmpeg/README.txt" -Destination "$components/ffmpeg"
Copy-Item -LiteralPath "$VerifiedComponents/qpdf/share/doc/qpdf/manual-html/_sources/license.rst.txt" -Destination "$components/qpdf"
Copy-Item -LiteralPath "$VerifiedComponents/poppler/share" -Destination "$components/poppler" -Recurse
foreach ($bin in (Get-ChildItem -LiteralPath $components -Recurse -File -Filter '*.exe')) {
    $versionFlag = if ($bin.Name -eq 'qpdf.exe') { '--version' } elseif ($bin.Name -like 'ff*.exe') { '-version' } else { '-v' }
    & $bin.FullName $versionFlag *> $null
    if ($LASTEXITCODE -ne 0) { throw "Packaged $($bin.Name) failed to start." }
}
Write-RockyKitArchive '-full'
Write-Output "Release assets in $dist"
