$ErrorActionPreference='Stop'
& "$PSScriptRoot/build.ps1"
Push-Location "$PSScriptRoot/.."
try {
 New-Item -ItemType Directory -Force dist | Out-Null
 Copy-Item target/compact/EventHorizon.exe dist/
 $meta=cargo metadata --locked --format-version 1 | ConvertFrom-Json
 if($LASTEXITCODE){throw 'metadata'}
 $texts=foreach($pkg in $meta.packages){
 if(!$pkg.source){continue}
 "$($pkg.name) $($pkg.version)   $($pkg.license)"
 $licenses=Get-ChildItem (Split-Path $pkg.manifest_path) -File | Where-Object Name -Match '^LICEN[CS]E($|[-._](MIT|UNICODE|TXT|MD))'
 if(!$licenses){throw "Missing license: $($pkg.name)"}
 foreach($file in $licenses){Get-Content $file.FullName -Raw -Encoding utf8}
 }
 $texts | Set-Content dist/THIRD-PARTY.txt -Encoding utf8
 Compress-Archive -LiteralPath dist/EventHorizon.exe,dist/THIRD-PARTY.txt,README.md,docs/VERIFICA.md -DestinationPath dist/EventHorizon-portable.zip -Force
 Get-FileHash dist/EventHorizon.exe,dist/EventHorizon-portable.zip | ForEach-Object {"$($_.Hash)  $(Split-Path $_.Path -Leaf)"} | Set-Content dist/SHA256SUMS.txt -Encoding ascii
} finally {Pop-Location}
