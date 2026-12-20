<p align="center">
  <img src="assets/branding/banner.png" alt="Event Horizon banner" width="100%" />
</p>

<h1 align="center">Event Horizon</h1>

<p align="center">
  <strong>Turn your Recycle Bin into a living black hole.</strong>
</p>

<p align="center">
  <a href="https://github.com/altairflyy/EventHorizon/releases/tag/v0.3.0">
    <img src="https://img.shields.io/github/v/release/altairflyy/EventHorizon?include_prereleases&style=flat-square&color=d98a36&label=release" alt="Latest release" />
  </a>
  <a href="https://github.com/altairflyy/EventHorizon/actions/workflows/windows.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/altairflyy/EventHorizon/windows.yml?style=flat-square&label=windows%20ci" alt="Windows CI" />
  </a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-1f2328?style=flat-square" alt="Platform Windows x64" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-MIT-d98a36?style=flat-square" alt="MIT License" />
  </a>
</p>

<p align="center">
  <a href="https://github.com/altairflyy/EventHorizon/releases/download/v0.3.0/EventHorizon.exe">
    <img src="https://img.shields.io/badge/Download-EventHorizon.exe%20(v0.3.0)-d98a36?style=for-the-badge" alt="Download EventHorizon.exe v0.3.0" />
  </a>
  &nbsp;
  <a href="https://github.com/altairflyy/EventHorizon/releases/download/v0.3.0/EventHorizon-v0.3.0-windows-x64-portable.zip">
    <img src="https://img.shields.io/badge/Portable%20ZIP-Windows%20x64-2b3137?style=for-the-badge" alt="Download portable ZIP" />
  </a>
</p>

<p align="center">
  <img src="assets/previews/attraction.gif" alt="Real GPU-rendered gravitational attraction and capture animation" width="288" />
  <br />
  <sub><em>Actual Direct3D 11 GPU shader output — dark checkerboard illustrates premultiplied alpha transparency.</em></sub>
</p>

---

## Overview & Key Features

**Event Horizon** is a lightweight, native Rust desktop utility for Windows x64 that renders a real-time procedural black hole directly on your desktop and wires it to the Windows Recycle Bin.

- **Real-time procedural HLSL shader (precompiled via `fxc.exe`)** — gravitationally lensed accretion disk, orbiting plasma filaments, ambient inward tidal pull, Doppler beaming, photon ring, analytic glow, and orbiting sparks rendered via Direct3D 11 and DirectComposition with premultiplied alpha. No `d3dcompiler_47.dll` loaded at runtime.
- **Live desktop refraction & gravitational lensing** — optionally bends and swirls the desktop area immediately around the black hole in real time via GPU-to-GPU `IDXGIOutputDuplication` (`BitBlt` fallback) with `WDA_EXCLUDEFROMCAPTURE`, subtle chromatic dispersion, and horizon redshift. Disable anytime with `refraction = false`.
- **Dynamic mass scaling** — grows smoothly from `48 px` to `512 px` (configurable) on a logarithmic scale based on Recycle Bin size and item count.
- **Interactive gravitational pull** — dragging local files over the horizon triggers pointer-locked Archimedean inflow streams, followed by a capture shockwave on confirmed recycle.
- **Recycle-only Shell operations** — uses native `IFileOperation` with `FOFX_RECYCLEONDELETE` and explicitly vetoes permanent deletion.
- **Reversible desktop icon replacement** — optionally replaces the Windows Recycle Bin icons with multi-resolution GPU-rendered `.ico` assets and restores the exact prior Registry values on exit.
- **Optional RustyFiles integration** — keeps the black hole layered cleanly above RustyFiles' marked desktop window and refreshes dock icons through a PID-verified per-user named pipe.
- **Adaptive frame pacing & occlusion pause** — idles down when static, pauses automatically when covered by a maximized/fullscreen window, session-locked, suspended, or display-off.
- **Portable & dependency-free at runtime** — single standalone executable (`EventHorizon.exe`), no Rust runtime or administrator privileges required.

## Live Preview

<p align="center">
  <img src="assets/previews/states.png" alt="Event Horizon states rendered by the real D3D11 GPU shader" width="100%" />
  <br />
  <sub><em>All five frames are exported directly from the application's Direct3D 11 hardware renderer using controlled test states (zero mockups).</em></sub>
</p>

<p align="center">
  <img src="assets/previews/refraction.png" alt="Live gravitational lensing refraction over a synthetic high-contrast grid" width="320" />
  <br />
  <sub><em>Live refraction & frame-dragging shader pass over a synthetic test grid (GPU output).</em></sub>
</p>

## Download & Getting Started

1. Download **[EventHorizon.exe](https://github.com/altairflyy/EventHorizon/releases/download/v0.3.0/EventHorizon.exe)** or **[EventHorizon-v0.3.0-windows-x64-portable.zip](https://github.com/altairflyy/EventHorizon/releases/download/v0.3.0/EventHorizon-v0.3.0-windows-x64-portable.zip)** from the [v0.3.0 release](https://github.com/altairflyy/EventHorizon/releases/tag/v0.3.0).
2. Place the executable in a writable folder (so it can store `event-horizon.toml` and optional logs alongside itself).
3. Double-click `EventHorizon.exe` — no installer, no console window, no admin prompt.
4. Drag files from Windows Explorer onto the black hole to recycle them, double-click to open the Recycle Bin, or right-click to access menu actions (Open, Empty, Properties, Settings, Lock Position, Pause Animations, Export Diagnostics, Exit).

**Requirements:** Windows 10/11 x64 and a hardware Direct3D 11 GPU supporting Shader Model 5.0.

> **Note:** Release binaries are currently unsigned, so Windows SmartScreen may display an unrecognized-app prompt on first launch. Always verify the download against `SHA256SUMS.txt`.

### Useful CLI Flags

| Flag | Purpose |
| --- | --- |
| `--settings` | Opens the TOML settings window (useful if the window moved off-screen). |
| `--restore-icons` | Restores original Recycle Bin Registry icon entries from `%LOCALAPPDATA%\EventHorizon\restore.toml`. |
| `--preview` | Renders a single `640×640` `preview.bmp` snapshot and exits. |
| `--benchmark` / `--bench-visible` | Runs a 15-second sampling pass for local diagnostics. |

## How It Works

Event Horizon creates a non-activating tool window (`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`) with an elliptical hit-test region at the bottom of the z-order (never reparented into `WorkerW` or `Progman`, and never replacing the Windows Shell).

- **Rendering pipeline:** Direct3D 11 draws a single fullscreen triangle using an embedded HLSL pixel shader (`src/blackhole.hlsl`) into a two-buffer `FLIP_SEQUENTIAL` premultiplied BGRA swap chain composed via DirectComposition.
- **Dynamic mass:** `growth()` in `src/model.rs` maps Recycle Bin byte size and item count through logarithmic interpolation against reference diameters (`0 B → 48 px`, `100 MB → 64 px`, `1 GB → 96 px`, `10 GB → 144 px`, `50 GB → 192 px`, `100 GB → 256 px`, `500 GB → 384 px`, `1 TB → 512 px`), smoothed exponentially over time. Setting `capacity` scales full mass relative to your chosen threshold.
- **Visual effects:** Bitmask-controlled accretion disk, gravitational lensing arcs, photon ring, Doppler beaming, analytic glow, orbiting sparks, and transient inflow/evaporation bursts.
- **Adaptive pacing:** Drops to `0 FPS` when paused or occluded, caps idle updates to `≤ 8 FPS`, raises smoothness during hover/drag (`60 FPS`, capped at `15 FPS` in `eco` GPU mode), and boosts to monitor refresh rate during shell bursts.

## RustyFiles Integration

When a visible RustyFiles desktop window (`Zed::Window` carrying the `rustyfiles.DesktopCover` property) is detected:

- Event Horizon places its window immediately above the RustyFiles desktop layer and below normal application windows.
- Multi-resolution static `.ico` icons (`empty.ico` and `full.ico`) are installed for the Recycle Bin so the dock reflects empty/full states.
- To reload RustyFiles' cached dock icons without editing its settings or restarting it, Event Horizon sends a temporary live size ping over the per-user named pipe `\\.\pipe\rustyfiles-dock-<USER>` only after confirming via `GetNamedPipeServerProcessId` that the pipe belongs to the owning desktop process.

## Performance

Sample measurements recorded during development on **Windows 11 x64, NVIDIA RTX 4070 Ti** at `74 px` diameter (`10 s` middle window of `15 s` runs; CPU normalized across all logical processors; see [docs/VERIFICA.md](docs/VERIFICA.md) for raw Italian development notes):

| Condition | CPU | Working Set | Private Bytes | Threads | Handles (start/end) | Frames |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Covered (incl. Shell notification) | 0.016% | 49.85 MiB | 54.93 MiB | 28 | 488 / 488 | 1 initial |
| Forced rendering (8 FPS) | 0.047% | 52.92 MiB | 55.86 MiB | 29 | 493 / 493 | 117 |

In the `compact` profile, draw + `Present` CPU duration measured P50/P95/P99 of `0.998 / 2.435 / 2.932 ms` with a first frame around `374 ms`. These are development samples, not guarantees across all GPUs or configurations.

## Configuration

Settings live in `event-horizon.toml` next to `EventHorizon.exe` and can be edited directly or via the built-in TOML panel (five presets: *Minimal*, *Realistic*, *Interstellar*, *Cinematic*, *Performance*).

| Key | Default | Description |
| --- | --- | --- |
| `min` / `max` | `48.0` / `512.0` | Minimum and maximum black hole diameter in pixels (scaled by DPI). |
| `alpha` / `beta` | `1.0` / `0.25` | Weights for byte size vs. item count in the mass formula. |
| `b0` / `n0` | `1e9` / `100.0` | Reference byte and item count denominators. |
| `capacity` | `0.0` | Optional manual capacity in bytes (`0` uses `b0`). |
| `sensitivity` | `1.0` | Global growth multiplier. |
| `brightness`, `rotation`, `particles`, `bloom`, `lens`, `opacity`, `quality` | `1.0` | Shader visual tuning parameters (`opacity` clamped to `0.1..=1.0`). |
| `refraction` / `refraction_strength` | `true` / `1.0` | Toggle live desktop lensing and scale distortion strength (`0.0..=3.0`). |
| `effects` | `255.0` | Feature bitmask controlling shader layers. |
| `color` | `[1.0, 0.55, 0.2]` | RGB tint for the accretion disk plasma. |
| `gpu` | `"auto"` | `"auto"`, `"eco"`, `"integrated"`, `"dedicated"`, or adapter name substring. |
| `fps` | `30` | Target active animation frame rate (`1..=240`). |
| `replace_bin` | `true` | Replace Windows Recycle Bin desktop icons while running. |
| `locked` / `paused` / `gaming` | `false` / `false` / `true` | Lock position, pause animation, and pause when foreground app covers the icon. |
| `log_level` | `1` | `0` disables `horizon.log`; `1..=4` increases detail. |

## Privacy & Safety

- **No permanent deletion:** Drop operations enforce `FOFX_RECYCLEONDELETE`, veto any item lacking the recycle flag in `PreDeleteItem`, verify results in `PostDeleteItem`, and return `DROPEFFECT_NONE` so Explorer never performs a second delete. Shift/Ctrl drops are rejected.
- **Reversible Registry journal:** Prior per-user icon values (including `REG_EXPAND_SZ` raw bytes) are saved atomically to `%LOCALAPPDATA%\EventHorizon\restore.toml` before replacement and restored on clean exit.
- **Local-only live refraction:** When `refraction = true`, Event Horizon reads only the circumscribed desktop patch in memory (never written to disk, logged, or transmitted) using `WDA_EXCLUDEFROMCAPTURE` so the widget does not capture itself. Set `refraction = false` to disable screen capture completely.
- **Zero telemetry or network access:** Everything runs strictly locally; diagnostic exports (`diagnostic.txt`) are created only when explicitly triggered.
- **Explicit startup consent:** Auto-start modifies only the current user's `Run` key for `EventHorizon` after confirmation.

## Building from Source & Troubleshooting

Prerequisites: Rust stable toolchain (MSVC target) and the Windows SDK (`fxc.exe` and `rc.exe` are used by `build.rs` to precompile HLSL shaders and embed the icon, `VERSIONINFO`, and manifest).

```powershell
git clone https://github.com/altairflyy/EventHorizon.git
cd EventHorizon
./scripts/package.ps1 -OutDir staging
```

Output is written to `staging/` (`EventHorizon.exe`, portable ZIP, `SHA256SUMS.txt`, and `THIRD-PARTY.txt`).

**Common issues:**
- **Original Recycle Bin icon still replaced after a crash:** Run `EventHorizon.exe --restore-icons` to replay the recovery journal.
- **Black hole moved off-screen:** Run `EventHorizon.exe --settings`, click defaults, and apply.
- **Startup fails without a hardware GPU:** Ensure a Direct3D 11 Shader Model 5.0 hardware adapter is available (`gpu = "auto"` in `event-horizon.toml`).

## Roadmap

- Localize the built-in context menu, dialogs, and settings window to English (currently Italian).
- Dedicated GUI sliders/controls alongside the TOML editor.
- Dynamic resolution scaling and real GPU load adaptation.
- Broad qualification across Windows 10, integrated GPUs, HDR composition, multi-monitor hotplug, and Explorer restarts.
- Optional code signing for release binaries.

## License

Released under the [MIT License](LICENSE). Third-party Rust crate licenses are bundled in `THIRD-PARTY.txt` on every release.
