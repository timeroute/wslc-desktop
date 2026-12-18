# WSLc Desktop

[English](README.md)

面向 Windows **WSL Containers（WSLc）** 的轻量级桌面管理器，基于 [GPUI Kit](https://gpui-kit.com) 构建。

网站：<https://timeroute.github.io/wslc-desktop-website/>

下载：[Releases](https://github.com/timeroute/wslc-desktop/releases) 中的 `WSLc.Desktop-<version>-windows-x86_64-setup.exe`。

| 主题 | 主界面 | 容器界面 | 镜像拉取 |
|------|--------|----------|----------|
| 浅色 | ![主界面（浅色）](docs/screenshots/main-light.png) | ![容器界面（浅色）](docs/screenshots/container-light.png) | ![镜像拉取（浅色）](docs/screenshots/pull-light.png) |
| 深色 | ![主界面（深色）](docs/screenshots/main-dark.png) | ![容器界面（深色）](docs/screenshots/container-dark.png) | ![镜像拉取（深色）](docs/screenshots/pull-dark.png) |

用独立会话 `wslc-desktop`（`%LOCALAPPDATA%\WSLcDesktop\`）管理容器、镜像与 VHD 卷，与默认 `wslc` CLI 会话隔离。Rust 绑定使用自维护 fork [`timeroute/wslc-rs`](https://github.com/timeroute/wslc-rs)（OpenContainer / Logs / named volumes）。安装包 **不捆绑** `wslcsdk.dll`：首次启动以阻塞弹窗安装/更新 SDK，之后复用 `%LOCALAPPDATA%\WSLcDesktop\sdk\` 缓存（仅在版本不兼容或手动重试时再下载）。启动门禁只读注册表 `Lxss\Msi\Version`（与 WSL 一致），SDK 连上后版本来自 `Service::version()`。同一用户会话只允许一个实例。

## 安装（推荐）

1. 打开 [Releases](https://github.com/timeroute/wslc-desktop/releases)
2. 下载最新 `WSLc.Desktop-<version>-windows-x86_64-setup.exe` 并安装（Inno Setup，默认当前用户，无需管理员）
3. 确保本机 [WSL 2.9.3+](https://learn.microsoft.com/windows/wsl/install)（`wsl --update`）
4. 首次启动按提示完成 SDK 安装；之后即可拉取镜像、创建容器

若曾安装过旧版 **MSI**，请先在「应用和功能」中卸载，再安装 setup.exe（两种安装器不会互相覆盖）。

需要 VC++ 运行库时，安装 [VC++ Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist)。

## 功能

| 页面 | 能力 |
|------|------|
| **总览**（默认） | 引擎 / SDK / 应用版本、会话 CPU·内存、容器·镜像·卷摘要 |
| **Containers** | 创建（端口 / bind / 命名卷 / 环境变量）；行内 Start / Stop / Restart / Logs（follow） / Inspect / Shell（内嵌终端） / Remove；catalog + CLI list 收养 + `OpenContainer` 跨重启恢复 |
| **Images** | 拉取弹窗；行内创建容器 / 删除 |
| **Volumes** | 弹窗创建（1/2/5/10 GiB）；行内删除 |
| **Networks** | 列出 / 创建 / 删除会话网络（IPv4 子网、网关、IPv6、内部网络）；容器可挂载网络并指定别名、静态 IP 与 capabilities |
| **设置** | 可滚动；语言、主题、关闭窗口行为、会话 CPU / 内存、主机回环；**重启会话以应用**资源限额；关于（版本 / GitHub / 检查更新）；交流群（微信号） |

交互 Shell 内嵌 vendored [`gpui_xterm`](https://github.com/Modolet/gpui_xterm)（`alacritty_terminal`），经 ConPTY 跑 `wslc --session wslc-desktop exec -it … /bin/sh`。Logs 为 `wslc … container logs --follow`。关闭窗口可最小化到托盘（容器继续运行），或退出并停止运行中的容器；删除容器时命名卷需单独确认。日常退出不 `terminate` 会话；仅设置页「重启会话以应用」会 terminate 并重建。

## 从源码构建

**要求：** Windows 10/11 x64 · WSL 2.9.3+ · Rust **1.100.1+** MSVC · VS 2022 C++ + Windows SDK + CMake  
（GPUI Kit 1.0 / `gpui` 0.3 需要 `str::trim_prefix`，低于 1.100 无法编译。仓库 `rust-toolchain.toml` 会自动选用 1.100.1。）

```powershell
wsl --update
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc
cargo run                 # 开发
cargo build --release     # 发布二进制
cargo test
```

### 打 setup.exe（Inno Setup）

另需 [Inno Setup 6](https://jrsoftware.org/isinfo.php)（`ISCC.exe` 在 PATH 或默认安装路径）：

```powershell
cargo build --release --target x86_64-pc-windows-msvc
$env:ASSET = "windows-x86_64"
$env:VERSION = "0.1.6"   # 与 Cargo.toml 对齐
$env:TARGET = "x86_64-pc-windows-msvc"
powershell -ExecutionPolicy Bypass -File scripts/package-release-windows.ps1
# 产物：dist\WSLc.Desktop-<version>-windows-x86_64-setup.exe
```

### 发布到 GitHub Release

打 `v*` tag 会触发 [Windows Release](.github/workflows/windows-release.yml) 工作流：构建 setup.exe 并创建 Release 挂载安装包。

```powershell
# 版本与 Cargo.toml 对齐，例如 0.1.6 → v0.1.6
git tag v0.1.6
git push origin v0.1.6
```

也可：push / PR 到 `main` 仅上传 artifact；或 Actions → **Windows Release** → **Run workflow**。

## 依赖 `wslc-rs` fork

```toml
[target.'cfg(windows)'.dependencies]
wslc = { git = "https://github.com/timeroute/wslc-rs", rev = "<commit>" }
```

在 fork 打补丁并 push 后，更新这里的 `rev`，再 `cargo build` / 提交 `Cargo.lock`。可用 `WSLC_CLI_PATH` 覆盖日志用的 `wslc.exe`。

## 架构

```text
UI (GPUI Kit)
  ├─ SDK 安装弹窗 → NuGet 缓存 wslcsdk.dll
  ├─ Session "wslc-desktop"（与 CLI 隔离，退出不 terminate）
  └─ 拉取 / 创建 / 日志 → 阻塞弹窗或行内操作
```

| 资源 | 持久化 |
|------|--------|
| Containers | `%LOCALAPPDATA%\WSLcDesktop\catalog.json` + `OpenContainer` |
| Volumes | catalog |
| 会话 prefs | `%LOCALAPPDATA%\WSLcDesktop\prefs.json` |

```text
.github/workflows/   Windows setup.exe CI / Release
packaging/windows/   Inno Setup 模板
scripts/             打包脚本（package-release-windows.ps1）
wix/                 产品图标（Product.ico，供安装包使用）
src/app/             界面（overview / containers / images / volumes / settings）
src/wslc/            SDK 封装与 Live 会话
```

## 交流群

添加微信 **JavaScript2**（备注「WSLc」）即可入群，也可扫码加好友。

<img src="docs/wechat-qr-code.png" alt="微信二维码" height="200">

## 许可

Apache-2.0
