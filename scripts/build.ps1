$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try {
 cargo fmt --check
 if($LASTEXITCODE){throw 'fmt'}
 cargo clippy --locked --all-targets -- -D warnings
 if($LASTEXITCODE){throw 'clippy'}
 cargo test --locked
 if($LASTEXITCODE){throw 'test'}
 cargo build --profile compact --locked
 if($LASTEXITCODE){throw 'build'}
} finally {Pop-Location}
