# Changelog

[简体中文](CHANGELOG.zh-CN.md)

User-visible changes are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and version numbers are aligned with git tags.

## [Unreleased]

## [0.1.6] - 2026-12-18

### Changed

- Switch the Windows installer to Inno Setup per-user `WSLc.Desktop-<version>-windows-x86_64-setup.exe` (same approach as scidata-studio); WiX MSI is no longer published. Uninstall any previous MSI before installing the setup.exe.
- Upgrade GPUI Kit to 1.0.0 (official GPUI 0.3.0); minimum Rust is now 1.100.1. Tray uses a local vendored `gpui-tray` on official `gpui` 0.3 until an upstream-compatible crate is available.
- Interactive Shell: Containers row gains Shell, embedding vendored `gpui_xterm` + ConPTY via `wslc exec -it`; the one-shot Exec entry is removed.
- Container logs stream with `wslc … logs --follow` (stop on close) and no longer block the SDK worker.
- Settings adds “Restart session to apply”, which terminates and recreates the session so CPU / memory / host loopback take effect.
- Refreshing the container list adopts out-of-catalog session containers via `wslc container list --format json`.

## [0.1.5] - 2026-11-30

### Changed

- Update the `wslc-rs` fork to `530a1c6` for WSLC SDK 3.0.5 (network, capabilities, host loopback APIs). Minimum SDK version is now 3.0.5 so older DLLs missing required exports are not used; cache/version selection updated accordingly.
- Expose the new APIs: a Networks page (list/create/delete session networks), network attachments (aliases, static IPs) and Linux capabilities on the create-container form, and a host-loopback setting. Templates stay backward compatible.

## [0.1.4] - 2026-11-30

### Changed

- UI polish: container rows use icon buttons with tooltips and a compact three-line layout with a shared status badge; long toolbar status text truncates with a full-text tooltip; title-bar update button is icon-only; overview paths show tooltips; button groups wrap consistently; modals and log panes use relative max heights for small screens.
- The main UI is no longer shown during startup: it appears only after the SDK connects and the silent version check finishes. A full-screen loading view is shown meanwhile (failures still expose detailed logs and retry). The GitHub check now has a 10s timeout so it cannot stall startup.
- The startup/SDK dialog now shows only a loading state by default instead of laying out probe steps and status logs. The detailed steps and logs return when the background detects a WSL/SDK version mismatch (stale cache or SDK-needs-update).
- Upgrade GPUI Kit to 0.11.0 (with gpui-component / gpui-base 0.11.0 and gpui-pre 0.3.14); adapt to the new display argument of `WindowBounds::centered`. gpui-tray 0.1.4 remains compatible.

### Fixed

- Fix a crash on exit after switching UI language: the tray menu builder read the `AppView` while it was being updated, re-entering an already mutably borrowed GPUI entity. The tray now keeps its own locale global and updates the native tooltip.
- Clear three compiler warnings (irrefutable `if let`, unused single-instance error code, platform-specific `SetupFault` variants).

### Added

- Silently check for a newer wslc-desktop release on startup (background thread, no visible progress). When one is found, a "Download update" button appears left of the settings button in the title bar and opens the release page.
- Theme now follows the OS light/dark appearance by default. Settings offers System / Dark / Light; the choice is saved to `prefs.json` and system changes are applied live while System is selected.
- Container create accepts env vars (`KEY=VALUE`, comma-separated) applied to the init process. They are never saved to templates (may contain secrets), and require an explicit command because the SDK only exposes env on process settings.
- Settings → Community: WeChat ID `JavaScript2` with copy; README adds join instructions and QR.

## [0.1.3] - 2026-10-18

### Fixed

- Map volume-create `0x800700B7` (already exists) to a clear message and re-list orphan session VHDs.
- A second launch focuses the existing window (including tray-hidden) instead of showing an already-running dialog.

### Added

- Removing a container can optionally delete attached named volumes; off by default.
- First close asks minimize-to-tray vs quit-and-stop; preference is saved. Resident tray icon for show / quit-keep / quit-stop.
- Settings → About: version, GitHub/website links, and a GitHub Releases update check that opens the release page.

### Changed

- First-launch WSL check reads only the MSI registry version; no CLI. Live SDK version still comes from `Service::version()`.
- Split SDK install into probe / cache / fetch modules so the download path stays short.
- Drop CLI text/UTF-16 parsing; `sdk_version` keeps SemVer + NuGet matching only.
- Remove unused session-stats plumbing.
- Complete remaining UI i18n and share card / badge / log-pane / modal helpers across screens.

## [0.1.2] - 2026-10-11

### Fixed

- First-launch `wsl --version` is decoded as UTF-16LE, so WSL 3.0.1.0 counts as 2.9.3 or newer.
- Cached SDK is reused across launches when the host version string drifts; re-download only if the cache is major-behind or Retry is used.
- Single-instance lock: a second launch shows a notice and exits.

## [0.1.1] - 2026-10-11

### Added

- First-launch setup shows a WSL version step and an SDK install step, with the error on the failed step plus View logs and Retry.
- Setup logs are copyable in-app and appended under the app data `logs` folder.
- Container create can save, fill, rename, and delete local JSON templates. No import/export yet.

## [0.1.0] - 2026-10-10

### Added

- Overview of engine, versions, session resources, and resource counts.
- Create containers (ports, bind mounts, named volumes) and operate on each row. Catalog survives app restart.
- Pull images in a dialog; create a container or remove an image from the row.
- Create 1/2/5/10 GiB VHD volumes and remove them from the row.
- Settings for ZH/EN, theme, and session CPU/memory (applied on the next new session).
- First run installs a version-matched SDK in a blocking dialog. The `wslc-desktop` session is left running on exit.
- UI strings in Chinese and English, chosen from the system locale.
- MSI installer with same-version upgrade, desktop shortcut, sidebar, and title bar.
- Container logs use the `wslc-rs` fork rather than a separate CLI path.

[Unreleased]: https://github.com/timeroute/wslc-desktop/compare/v0.1.6...HEAD
[0.1.6]: https://github.com/timeroute/wslc-desktop/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/timeroute/wslc-desktop/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/timeroute/wslc-desktop/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/timeroute/wslc-desktop/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/timeroute/wslc-desktop/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/timeroute/wslc-desktop/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/timeroute/wslc-desktop/releases/tag/v0.1.0
