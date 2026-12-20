param(
    [string]$OutDir = "dist",
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
if (-not $SkipBuild) {
    & "$PSScriptRoot/build.ps1"
}
Push-Location "$PSScriptRoot/.."
try {
    $meta = cargo metadata --locked --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'cargo metadata failed' }
    $rootPkg = $meta.packages | Where-Object { !$_.source -and $_.name -eq 'event-horizon' } | Select-Object -First 1
    $version = $rootPkg.version
    $zipName = "EventHorizon-v$version-windows-x64-portable.zip"

    $stage = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path (Get-Location).Path $OutDir }
    New-Item -ItemType Directory -Force $stage | Out-Null

    $exeOut = Join-Path $stage 'EventHorizon.exe'
    Copy-Item target/compact/EventHorizon.exe $exeOut -Force

    $texts = foreach ($pkg in $meta.packages) {
        if (!$pkg.source) { continue }
        "=== $($pkg.name) $($pkg.version) ($($pkg.license)) ==="
        $licenses = Get-ChildItem (Split-Path $pkg.manifest_path) -File | Where-Object Name -Match '^LICEN[CS]E($|[-._](MIT|APACHE|UNICODE|BSD|TXT|MD))'
        if (!$licenses) { throw "Missing license file for dependency: $($pkg.name)" }
        foreach ($file in $licenses) {
            Get-Content $file.FullName -Raw -Encoding utf8
        }
    }
    $thirdParty = Join-Path $stage 'THIRD-PARTY.txt'
    $texts | Set-Content $thirdParty -Encoding utf8

    $zipOut = Join-Path $stage $zipName
    if (Test-Path $zipOut) { Remove-Item $zipOut -Force }
    Compress-Archive -LiteralPath $exeOut, $thirdParty, 'LICENSE', 'README.md', 'CHANGELOG.md' -DestinationPath $zipOut -Force

    $sumsOut = Join-Path $stage 'SHA256SUMS.txt'
    Get-FileHash $exeOut, $zipOut, $thirdParty -Algorithm SHA256 |
        ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path $_.Path -Leaf)" } |
        Set-Content $sumsOut -Encoding ascii

    Write-Host "Packaged Event Horizon v$version in $stage"
    Get-ChildItem $stage -File | Select-Object Name, Length | Format-Table -AutoSize
} finally {
    Pop-Location
}
