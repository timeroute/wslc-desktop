# WSLc Desktop

[简体中文](README.zh-CN.md)

A lightweight desktop manager for Windows **WSL Containers (WSLc)**, built on [GPUI Kit](https://gpui-kit.com).

Website: <https://timeroute.github.io/wslc-desktop-website/>

Download: `WSLc.Desktop-<version>-windows-x86_64-setup.exe` from [Releases](https://github.com/timeroute/wslc-desktop/releases).

| Theme | Main | Containers | Image pull |
|------|--------|----------|----------|
| Light | ![Main (light)](docs/screenshots/main-light.png) | ![Containers (light)](docs/screenshots/container-light.png) | ![Image pull (light)](docs/screenshots/pull-light.png) |
| Dark | ![Main (dark)](docs/screenshots/main-dark.png) | ![Containers (dark)](docs/screenshots/container-dark.png) | ![Image pull (dark)](docs/screenshots/pull-dark.png) |

It manages containers, images, and VHD volumes in a dedicated session `wslc-desktop` (`%LOCALAPPDATA%\WSLcDesktop\`), isolated from the default `wslc` CLI session. The Rust bindings use our own fork, [`timeroute/wslc-rs`](https://github.com/timeroute/wslc-rs) (OpenContainer / Logs / named volumes). The installer **does not bundle** `wslcsdk.dll`. On first launch, a blocking dialog installs or updates the SDK; afterwards the cache in `%LOCALAPPDATA%\WSLcDesktop\sdk\` is reused (it is only downloaded again when the version is incompatible or retry is triggered manually). The startup gate reads only the registry value `Lxss\Msi\Version` (consistent with WSL); once the SDK connects, the version comes from `Service::version()`. Only one instance is allowed per user session.

## Installation (recommended)

1. Open [Releases](https://github.com/timeroute/wslc-desktop/releases)
2. Download the latest `WSLc.Desktop-<version>-windows-x86_64-setup.exe` and install it (Inno Setup; per-user by default, no admin required)
3. Make sure [WSL 2.9.3+](https://learn.microsoft.com/windows/wsl/install) is installed (`wsl --update`)
4. On first launch, follow the prompts to complete the SDK installation; after that you can pull images and create containers

If you previously installed the **MSI**, uninstall it from Apps & features before installing the setup.exe (the two installers do not replace each other).

If the VC++ runtime is required, install the [VC++ Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist).

## Features

| Page | Capabilities |
|------|------|
| **Overview** (default) | Engine / SDK / app versions, session CPU and memory, container, image, and volume summary |
| **Containers** | Create (ports / bind mounts / named volumes / environment variables); inline Start / Stop / Restart / Logs (follow) / Inspect / Shell (embedded terminal) / Remove; catalog + CLI list adopt + `OpenContainer` restores state across restarts |
| **Images** | Pull dialog; inline create container / delete |
| **Volumes** | Create dialog (1 / 2 / 5 / 10 GiB); inline delete |
| **Networks** | List / create / delete session networks (IPv4 subnet, gateway, IPv6, internal networks); containers can attach networks with aliases, static IPs, and capabilities |
| **Settings** | Scrollable; language, theme, close-window behavior, session CPU / memory, host loopback; **Restart session to apply** resource limits; About (version / GitHub / check for updates); Community (WeChat ID) |

Interactive Shell embeds vendored [`gpui_xterm`](https://github.com/Modolet/gpui_xterm) (`alacritty_terminal`) and runs `wslc --session wslc-desktop exec -it … /bin/sh` via ConPTY. Logs use `wslc … container logs --follow`. Closing the window can minimize the app to the tray (containers keep running), or quit and stop running containers. Deleting a container asks for separate confirmation before removing its named volumes. Everyday exit does not `terminate` the session; only Settings → Restart session to apply terminates and recreates it.

## Building from source

**Requirements:** Windows 10/11 x64 · WSL 2.9.3+ · Rust **1.100.1+** MSVC · VS 2022 C++ + Windows SDK + CMake  
(GPUI Kit 1.0 / `gpui` 0.3 needs `str::trim_prefix`; older toolchains will not compile. The repo `rust-toolchain.toml` pins 1.100.1.)

```powershell
wsl --update
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc
cargo run                 # development
cargo build --release     # release binary
cargo test
```

### Building the setup.exe (Inno Setup)

Additionally requires [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe` on PATH or in the default install location):

```powershell
cargo build --release --target x86_64-pc-windows-msvc
$env:ASSET = "windows-x86_64"
$env:VERSION = "0.1.6"   # keep aligned with Cargo.toml
$env:TARGET = "x86_64-pc-windows-msvc"
powershell -ExecutionPolicy Bypass -File scripts/package-release-windows.ps1
# Output: dist\WSLc.Desktop-<version>-windows-x86_64-setup.exe
```

### Publishing to GitHub Release

Pushing a `v*` tag triggers the [Windows Release](.github/workflows/windows-release.yml) workflow, which builds the setup.exe and creates a Release with the installer attached.

```powershell
# Keep the version aligned with Cargo.toml, e.g. 0.1.6 → v0.1.6
git tag v0.1.6
git push origin v0.1.6
```

Alternatively, a push or PR to `main` only uploads the artifact, or you can run **Windows Release** → **Run workflow** from Actions.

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
.github/workflows/   Windows setup.exe CI / Release
packaging/windows/   Inno Setup template
scripts/             packaging script (package-release-windows.ps1)
wix/                 product icon (Product.ico for the installer)
src/app/             UI (overview / containers / images / volumes / settings)
src/wslc/            SDK wrapper and live session
```

## Community

Add WeChat **JavaScript2** (note: "WSLc") to join the group, or scan the QR code to add as a friend.

<img src="docs/wechat-qr-code.png" alt="WeChat QR code" height="200">

## License

Apache-2.0
