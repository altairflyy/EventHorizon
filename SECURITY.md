# Security Policy

## Reporting a Vulnerability

If you discover a security issue in **Event Horizon** (for example, related to drag-and-drop file handling, Windows Shell operations, Registry restoration, or the optional RustyFiles named-pipe refresh), please report it privately via GitHub Security Advisories on this repository rather than opening a public issue:

`https://github.com/altairflyy/EventHorizon/security/advisories/new`

Please include:
- Windows version and GPU model.
- Event Horizon version (`vX.Y.Z`).
- Steps to reproduce and observed impact.

## Safety Scope

- Event Horizon never permanently deletes dropped files; it uses `IFileOperation` with `FOFX_RECYCLEONDELETE` and vetoes deletions that lack the recycle flag.
- Per-user Registry icon changes are recorded in `%LOCALAPPDATA%\EventHorizon\restore.toml` and restored on clean exit or via `--restore-icons`.
- RustyFiles refresh verifies that the named pipe server PID matches the owning marked desktop window process before sending size updates.
- When `refraction = true` (default), Event Horizon samples only the local circumscribed desktop patch in memory (GPU-to-GPU via `IDXGIOutputDuplication` with `BitBlt` fallback) using `WDA_EXCLUDEFROMCAPTURE`. Captured frames are never persisted, logged, or transmitted. Set `refraction = false` in `event-horizon.toml` to disable desktop capture completely.
- Event Horizon does not require administrator privileges and makes no network requests.

## Supported Versions

Only the latest published release is actively maintained.
