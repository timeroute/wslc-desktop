# WSLc Desktop

[简体中文](README.zh-CN.md)

A lightweight desktop manager for Windows **WSL Containers (WSLc)**, built on [GPUI Kit](https://gpui-kit.com).

Website: <https://timeroute.github.io/wslc-desktop-website/>

Download: `WSLc.Desktop-<version>-x86_64.msi` from [Releases](https://github.com/timeroute/wslc-desktop/releases).

| Theme | Main | Containers | Image pull |
|------|--------|----------|----------|
| Light | ![Main (light)](docs/screenshots/main-light.png) | ![Containers (light)](docs/screenshots/container-light.png) | ![Image pull (light)](docs/screenshots/pull-light.png) |
| Dark | ![Main (dark)](docs/screenshots/main-dark.png) | ![Containers (dark)](docs/screenshots/container-dark.png) | ![Image pull (dark)](docs/screenshots/pull-dark.png) |

It manages containers, images, and VHD volumes in a dedicated session `wslc-desktop` (`%LOCALAPPDATA%\WSLcDesktop\`), isolated from the default `wslc` CLI session. The Rust bindings use our own fork, [`timeroute/wslc-rs`](https://github.com/timeroute/wslc-rs) (OpenContainer / Logs / named volumes). The MSI **does not bundle** `wslcsdk.dll`. On first launch, a blocking dialog installs or updates the SDK; afterwards the cache in `%LOCALAPPDATA%\WSLcDesktop\sdk\` is reused (it is only downloaded again when the version is incompatible or retry is triggered manually). The startup gate reads only the registry value `Lxss\Msi\Version` (consistent with WSL); once the SDK connects, the version comes from `Service::version()`. Only one instance is allowed per user session.

## Installation (recommended)

1. Open [Releases](https://github.com/timeroute/wslc-desktop/releases)
2. Download the latest `WSLc.Desktop-<version>-x86_64.msi` and install it
3. Make sure [WSL 2.9.3+](https://learn.microsoft.com/windows/wsl/install) is installed (`wsl --update`)
4. On first launch, follow the prompts to complete the SDK installation; after that you can pull images and create containers

An MSI of the same version overwrites the existing installation (fixed `UpgradeCode` + `AllowSameVersionUpgrades`). If duplicate entries appear under "Apps & features", uninstall them all before installing the new package.

If the VC++ runtime is required, install the [VC++ Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist).

## Features

| Page | Capabilities |
|------|------|
| **Overview** (default) | Engine / SDK / app versions, session CPU and memory, container, image, and volume summary |
| **Containers** | Create (ports / bind mounts / named volumes / environment variables); inline Start / Stop / Restart / Logs / Inspect / Exec / Remove; catalog + `OpenContainer` restores state across restarts |
| **Images** | Pull dialog; inline create container / delete |
| **Volumes** | Create dialog (1 / 2 / 5 / 10 GiB); inline delete |
| **Networks** | List / create / delete session networks (IPv4 subnet, gateway, IPv6, internal networks); containers can attach networks with aliases, static IPs, and capabilities |
| **Settings** | Scrollable; language, theme, close-window behavior, session CPU / memory, host loopback (takes effect when a new session is created); About (version / GitHub / check for updates); Community (WeChat ID) |

Logs use the fork's `LogsOptions` (under the hood, `wslc --session wslc-desktop container logs`). Closing the window can minimize the app to the tray (containers keep running), or quit and stop running containers. Deleting a container asks for separate confirmation before removing its named volumes. The session itself is not `terminate`d on exit, so it can be reconnected next time.

## Building from source

**Requirements:** Windows 10/11 x64 · WSL 2.9.3+ · Rust stable-MSVC · VS 2022 C++ + Windows SDK + CMake

```powershell
wsl --update
rustup default stable-x86_64-pc-windows-msvc
cargo run                 # development
cargo build --release     # release binary
cargo test
```

### Building the MSI

Additionally requires [WiX Toolset 3.14+](https://wixtoolset.org/) and `cargo install cargo-wix`:

```powershell
cargo wix
# Output: target\wix\WSLc.Desktop-<version>-x86_64.msi
# Current 0.1.5: WSLc.Desktop-0.1.5-x86_64.msi
```

Optional: `cargo wix --no-build` (when a release artifact already exists), `cargo wix --sign` (requires `signtool`).

### Publishing to GitHub Release

Pushing a `v*` tag triggers the [Windows MSI](.github/workflows/windows-msi.yml) workflow, which builds the MSI and creates a Release with the installer attached.

```powershell
# Keep the version aligned with Cargo.toml, e.g. 0.1.5 → v0.1.5
git tag v0.1.5
git push origin v0.1.5
```

Alternatively, a push or PR to `main` only uploads the artifact, or you can run **Windows MSI** → **Run workflow** from Actions.

## Depending on the `wslc-rs` fork

```toml
[target.'cfg(windows)'.dependencies]
wslc = { git = "https://github.com/timeroute/wslc-rs", rev = "<commit>" }
```

After patching the fork and pushing, update `rev` here, then run `cargo build` and commit `Cargo.lock`. You can set `WSLC_CLI_PATH` to override the `wslc.exe` used for logs.

## Architecture

```text
UI (GPUI Kit)
  ├─ SDK install dialog → NuGet cache wslcsdk.dll
  ├─ Session "wslc-desktop" (isolated from the CLI, not terminated on exit)
  └─ Pull / create / logs → blocking dialog or inline action
```

| Resource | Persistence |
|------|------|
| Containers | `%LOCALAPPDATA%\WSLcDesktop\catalog.json` + `OpenContainer` |
| Volumes | catalog |
| Session preferences | `%LOCALAPPDATA%\WSLcDesktop\prefs.json` |

```text
.github/workflows/   Windows MSI CI / Release
wix/                 MSI shortcuts and icon
src/app/             UI (overview / containers / images / volumes / settings)
src/wslc/            SDK wrapper and live session
```

## Community

Add WeChat **JavaScript2** (note: "WSLc") to join the group, or scan the QR code to add as a friend.

<img src="docs/wechat-qr-code.png" alt="WeChat QR code" height="200">

## License

Apache-2.0
