$ErrorActionPreference = 'Stop'
Push-Location "$PSScriptRoot/.."
try {
    $repoRoot = (Get-Location).Path
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $remap = @(
        "--remap-path-prefix=$repoRoot=/src",
        "--remap-path-prefix=$cargoHome=/cargo"
    )
    if ($env:RUSTUP_HOME) {
        $remap += "--remap-path-prefix=$($env:RUSTUP_HOME)=/rustup"
    } elseif ($env:USERPROFILE) {
        $remap += "--remap-path-prefix=$(Join-Path $env:USERPROFILE '.rustup')=/rustup"
    }
    if ($env:USERPROFILE) {
        $remap += "--remap-path-prefix=$($env:USERPROFILE)=/user"
    }
    $sep = [char]0x1f
    $prevEncoded = $env:CARGO_ENCODED_RUSTFLAGS
    $existing = if ($prevEncoded) { $prevEncoded -split $sep } elseif ($env:RUSTFLAGS) { $env:RUSTFLAGS -split '\s+' | Where-Object { $_ } } else { @() }
    $env:CARGO_ENCODED_RUSTFLAGS = (@($existing) + $remap) -join $sep

    cargo fmt --check
    if ($LASTEXITCODE) { throw 'cargo fmt --check failed' }
    cargo clippy --locked --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'cargo clippy failed' }
    cargo test --locked
    if ($LASTEXITCODE) { throw 'cargo test failed' }
    cargo build --profile compact --locked
    if ($LASTEXITCODE) { throw 'cargo build --profile compact failed' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $prevEncoded
    Pop-Location
}
