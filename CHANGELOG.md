# Changelog

All notable changes to **Event Horizon** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-20

### Added
- Windows Recycle Bin desktop icon replacement with reversible per-user Registry journaling (`%LOCALAPPDATA%\EventHorizon\restore.toml`) and `--restore-icons` recovery flag.
- Optional, reversible RustyFiles dock refresh integration via verified per-user named pipe.
- Multi-resolution GPU-rendered `.ico` icons (`16`–`256` px) embedded into both the Windows executable resources and Shell icon replacements.
- Windows executable `VERSIONINFO` metadata and `asInvoker` Per-Monitor-V2 DPI manifest via `build.rs` with zero extra Cargo dependencies.
- Pointer-locked Archimedean gravitational inflow and capture shockwave animations (`Attraction` model + HLSL shader updates).
- `replace_bin` configuration toggle in `event-horizon.toml`.
- Reproducible CI workflow for formatting, Clippy, unit/integration tests, Windows x64 compact build, packaging, and SHA-256 checksums.
- MIT license, `SECURITY.md`, English `README.md`, and real GPU-rendered preview assets.

### Fixed
- Preserved desktop layer visibility during movement and resizing (`SetWindowPos` / z-order handling).
- Updated drag-over handling to pass live pointer coordinates into the gravitational inflow shader.
- Remapped local filesystem paths out of release builds (`--remap-path-prefix`) so user directories do not leak into panic strings.

### Changed
- Upgraded HLSL accretion disk and gravitational lensing shader with improved filament detail and pixel-size anti-aliasing fade.
- Adopted the `compact` release profile (`thin` LTO, `codegen-units = 1`, stripped symbols) for smaller standalone binaries.

## [0.1.0-preview] - 2026-12-20

### Added
- Initial Windows x64 Direct3D 11 + DirectComposition black hole Recycle Bin preview.
- Native `IFileOperation` recycle-only drag-and-drop target and Shell change notifications.
- Logarithmic dynamic mass scaling, adaptive frame pacing, and TOML configuration editor.
