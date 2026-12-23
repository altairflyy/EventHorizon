# Technical Verification · v0.1.0 Preview Baseline

> Historical development verification notes originally recorded for the `v0.1.0` preview. For later changes (`v0.2.0`–`v0.3.2`), see [CHANGELOG.md](../CHANGELOG.md).

## Architecture Decisions

Single-package Rust workspace with a library crate for model, configuration, Shell integration, and renderer (`rustc 1.100.1`, exact versions pinned in `Cargo.lock`). Evaluated `wgpu 31.0.1` and `windows 0.101.0`; `wgpu`'s `CompositionVisual` path requires explicit COM lifetime management. The chosen stack uses `windows 0.62.2` directly with [DXGI for DirectComposition](https://learn.microsoft.com/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgifactory2-createswapchainforcomposition), avoiding an extra runtime and interop layer. No advantage over DX12 was measured.

At the `v0.1.0` baseline, HLSL was embedded and compiled at startup; rendering uses premultiplied SDR BGRA, two swap-chain buffers, and a reused render-target view. (Since `v0.3.0`, HLSL is precompiled at build time with `fxc.exe` and live desktop refraction is optionally supported via `IDXGIOutputDuplication` with `BitBlt` fallback.)

Non-activating tool window at the bottom of the z-order with an elliptical hit-test region. No reparenting into `WorkerW` or `Progman`, and no replacement of the Windows Shell. Corners are excluded; the circular interior remains interactive even in nearly transparent regions. Possible edge cases exist with Show Desktop, alternate shells, virtual desktops, overlapping windows, or HDR composition. Occlusion checks look for a single covering window. WinEvent hooks run out-of-process without injection. Handles WTS session, power, DPI, `TaskbarCreated`, and Shell notifications. Device loss during draw triggers a recovery rebuild.

Logarithmic mass interpolates reference diameters with exponential time damping. Manual `capacity` scales full mass to 1 TB before weights. Aggregate Recycle Bin deltas distinguish growth vs. shrinkage without attributing a specific cause. `auto` and `eco` prefer the monitor's owning adapter at creation time; `integrated`/`dedicated` select VRAM extremes as a heuristic. If a requested adapter name is missing, automatic selection is attempted as a fallback. No cross-adapter power estimation is performed.

## Local Checks (`v0.1.0` Baseline)

Windows 11 x64, RTX 4070 Ti. Nine standard tests including a 1,000-cycle regression test, shader compilation, TOML serialization, monotonicity, and simulated GPU selection. Three opt-in tests run separately via `cargo test --lib <NAME> -- --ignored --nocapture`. The two recycle tests leave temporary files in the Recycle Bin if repeated.

- `hardware_preview` produced a BMP via hardware GPU; executable preview was also checked.
- `temporary_recycle` caught a false negative caused by `COPYENGINE_S_DONT_PROCESS_CHILDREN`. Fixed by verifying a successful `HRESULT` and resulting item. Repeat passed.
- `ole_roundtrip` exercised a real `IDataObject` and direct target calls, Shift rejection, and recycling of 8,192 bytes. Shell notifications updated the running app from 19 to 20 items. Only the four test files were restored via Shell and deleted from the temporary path; count returned to 16 with a negative burst observed. The real Recycle Bin was never emptied.

The drop target uses [`FOFX_RECYCLEONDELETE`](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags), vetoes `PreDeleteItem` without the recycle flag, verifies `PostDeleteItem`, checks cancellation, and returns `DROPEFFECT_NONE` so Explorer never triggers a second delete. There is no permanent-delete branch. Path checks do not eliminate concurrent modification races. Remaining edge cases to qualify in an isolated environment with disposable data: exhausted quota, policies disabling the Recycle Bin, very large files, long paths, complex folders, locked files, cancellations, and partial successes.

## Observed Development Performance (`v0.1.0` Baseline)

Development samples at `74 px` diameter. CPU normalized across all logical processors over the central 10 s of 15 s runs. Development samples only — not guarantees for every GPU/configuration.

| Condition | CPU | Working Set | Private Bytes | Threads | Handles (start/end) | Frames |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Covered (incl. Shell notification) | 0.016% | 49.85 MiB | 54.93 MiB | 28 | 488 / 488 | 1 initial |
| Forced rendering (8 FPS) | 0.047% | 52.92 MiB | 55.86 MiB | 29 | 493 / 493 | 117 |

Compact profile: 117 frames in 15 s, first frame at 374 ms. CPU duration for draw including `Present` P50/P95/P99: `0.998 / 2.435 / 2.932 ms` (does not measure display latency). GPU Process Memory counters: 10,289,152 bytes dedicated, 704,512 shared. GPU Engine 3D samples: `0.0267–0.0269%` (forced render, no game running). During one transition, 83 frames ran in 1.29 s against a 165 FPS request because `SetTimer` caps cadence. `release` profile produced 620,032 bytes vs. `compact` 553,472 bytes at the same intermediate revision; `compact` (thin LTO, 1 codegen unit, stripped symbols) was selected.

## Remaining Qualification Coverage

Not yet qualified: Windows 10, real integrated GPUs, HDR composition, physical drag-and-drop from Explorer across scenarios, interactive Explorer restarts, session lock, sleep/resume, monitor hotplug, GPU device loss recovery, startup Registry toggles, and long-duration gaming sessions. Not yet measured: ETW traces, CPU wake-ups, power draw, P-state residency, game frame times, and extended soak stability. Short handle samples do not rule out leaks. Still planned: dynamic resolution scaling, GPU load adaptation, dedicated GUI slider panel, global recovery tooling, full diagnostics, and gaming benchmarks.
