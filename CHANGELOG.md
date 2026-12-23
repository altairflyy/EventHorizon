# Changelog

All notable changes to **Event Horizon** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.2] - 2026-12-23

### Fixed
- Keep the black hole visible during repositioning and save its final on-screen position after release.
- Restore the widget above the desktop and below normal applications after a drag. Recheck visibility when the shell changes window order.
- Improve file drag and drop with RustyFiles and renew Recycle Bin notifications after a shell restart.

## [0.3.1] - 2026-12-20

### Changed
- Localized the entire application UI (context menu, dialogs, error notices, settings window, buttons, and auto-start prompts) into English.
- Translated `docs/VERIFICA.md`, `scripts/measure.ps1`, and remaining test fixture strings into English so the whole repository is consistently English.

## [0.3.0] - 2026-12-20

### Added
- Live circumscribed gravitational lensing and desktop refraction (`refraction = true`, `refraction_strength = 1.0` in `event-horizon.toml`), using `WDA_EXCLUDEFROMCAPTURE` to avoid feedback loops.
- GPU-to-GPU desktop capture via `IDXGIOutputDuplication` with a cached monitor texture and automatic `BitBlt` fallback (multi-monitor aware, edge-clamped, released immediately when hidden or disabled).
- Ambient inward tidal inflow filaments, frame-dragging swirl, subtle chromatic dispersion, horizon redshift darkening, and Einstein caustic shimmer in `src/blackhole.hlsl`.
- Coalesced immediate redraw on window drag (`WM_APP + 11`) so the lensing zone follows the cursor without stutter.
- Synthetic high-contrast grid lensing preview check inside `hardware_preview` (`target/refraction-preview.bmp`).

### Changed
- Precompiled `src/blackhole.hlsl` at build time using Windows SDK `fxc.exe` (`build.rs`) and removed `Win32_Graphics_Direct3D_Fxc` / `d3dcompiler_47.dll` (`4.50 MiB`) from runtime imports.
- Removed redundant per-frame `ClearRenderTargetView` (clears only when allocating/resizing back buffers).
- Called `IDXGIDevice3::Trim()` and released the backdrop capture cache whenever hidden or blocked.
- Dropped global `EVENT_OBJECT_LOCATIONCHANGE` from the WinEvent hook and added `CHECK_QUEUED` debounce to reduce background wake-ups.
- Kept live refraction smoothly paced (`s.fps.min(30)` idle, `60 FPS` on hover/drag/move unless paused, hidden, or in `eco` mode).

## [0.2.1] - 2026-12-20

### Fixed
- Fixed `INVALID_FILE_ATTRIBUTES` handling in `recycle()` so real `GetFileAttributesW` errors are reported directly instead of being masked as `E_ACCESSDENIED`.
- Fixed a potential `size = 0` draw state when a drag (`GRAB`) overlaps a settings reload, display change, or Explorer restart by replacing the reset with a dedicated `needs_resize` flag.
- Cleaned up temporary recovery journal (`pending-{pid}.tmp`) and settings (`*.toml.tmp`) files on failure paths.
- Guarded `SHChangeNotifyDeregister`, `UnhookWinEvent`, and the `visibility()` WinEvent hook against invalid handles and self-events.
- Added `sync_all()` before atomic `event-horizon.toml` replacement.

### Changed
- Added strict fixed-drive path validation (`is_safe_fixed_drive_path`), `gpu` setting sanitization (trimmed, 128-byte UTF-8-safe cap), inline TOML comment stripping in RustyFiles `dock_size` parsing, and `USERNAME` validation before constructing the named-pipe path.
- Deduplicated `WM_MOUSEMOVE` hover transitions with a `HOVERING` flag to eliminate redundant `TrackMouseEvent` calls and `WM_APP + 5` message flooding.
- Replaced per-window heap `String` allocation in `covered()` with stack-only UTF-16 shell class matching.
- Bound static Direct3D 11 pipeline state once during renderer initialization and removed redundant per-frame COM `AddRef`/`Release` clones.
- Added safe early-outs in `src/blackhole.hlsl` for negligible plasma/arc/inflow contributions and low-detail scales.
- Added unit tests for fixed-drive path validation, RustyFiles `dock_size` parsing, shell class matching, and GPU setting clamping.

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
