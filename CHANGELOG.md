# Changelog

用户可见的变化记在这里。格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号与 git tag 对齐。

## [Unreleased]

## [0.1.5] - 2026-11-30

### 变更

- 升级 `wslc-rs` fork 到 `530a1c6`，适配 WSLC SDK 3.0.5（新增网络、capabilities、host loopback 等 API）。SDK 最低版本提升到 3.0.5，避免旧 DLL 缺少绑定所需的导出；缓存匹配与 NuGet 选择同步调整。
  - Update the `wslc-rs` fork to `530a1c6` for WSLC SDK 3.0.5 (network, capabilities, host loopback APIs). Minimum SDK version is now 3.0.5 so older DLLs missing required exports are not used; cache/version selection updated accordingly.
- 接入新增 API：新增 Networks 页面（列出 / 创建 / 删除会话网络，支持 IPv4 子网、网关、IPv6、内部网络）；创建容器可填写网络挂载（别名、静态 IPv4/IPv6）与 capabilities 增删；设置页可配置会话主机回环。模板兼容旧 JSON（新字段均为可选）。
  - Expose the new APIs: a Networks page (list/create/delete session networks), network attachments (aliases, static IPs) and Linux capabilities on the create-container form, and a host-loopback setting. Templates stay backward compatible.

## [0.1.4] - 2026-11-30

### 变更

- 界面布局与样式优化：容器行改为图标按钮（带 tooltip）并把多行信息压成三行，状态用统一徽章显示；工具栏长状态文字截断并可悬停查看全文；标题栏更新按钮改为图标；概览路径可悬停查看、引擎程序标签国际化；按钮组统一换行；弹窗与日志面板改为按比例限高，避免小屏溢出。
  - UI polish: container rows use icon buttons with tooltips and a compact three-line layout with a shared status badge; long toolbar status text truncates with a full-text tooltip; title-bar update button is icon-only; overview paths show tooltips; button groups wrap consistently; modals and log panes use relative max heights for small screens.
- 启动阶段不再显示主界面：SDK 连接与静默版本检查都完成后才切入主界面；期间只显示全屏加载视图（失败时仍展示详细日志与重试）。GitHub 版本检查增加 10 秒超时，避免卡住启动。
  - The main UI is no longer shown during startup: it appears only after the SDK connects and the silent version check finishes. A full-screen loading view is shown meanwhile (failures still expose detailed logs and retry). The GitHub check now has a 10s timeout so it cannot stall startup.
- 启动/SDK 安装弹窗默认只显示加载状态，不再平铺版本检查步骤与状态日志；后台发现 SDK 与 WSL 版本不匹配（缓存落后或 SDK 报告需更新）时才切回详细的检查步骤与日志视图。
  - The startup/SDK dialog now shows only a loading state by default instead of laying out probe steps and status logs. The detailed steps and logs return when the background detects a WSL/SDK version mismatch (stale cache or SDK-needs-update).


- 升级 GPUI Kit 到 0.11.0（含 gpui-component / gpui-base 0.11.0、gpui-pre 0.3.14）；适配 `WindowBounds::centered` 新增的 display 参数。托盘依赖 gpui-tray 0.1.4 仍兼容。
  - Upgrade GPUI Kit to 0.11.0 (with gpui-component / gpui-base 0.11.0 and gpui-pre 0.3.14); adapt to the new display argument of `WindowBounds::centered`. gpui-tray 0.1.4 remains compatible.

### 修复

- 切换界面语言后退出时进程崩溃（`STATUS_STACK_BUFFER_OVERRUN`）：托盘菜单原先在重绘时回读正在被更新的 `AppView`，导致 GPUI 在事件循环里因重复借用而中止。现在托盘使用独立的语言全局，并同步更新原生提示文本。
  - Fix a crash on exit after switching UI language: the tray menu builder read the `AppView` while it was being updated, re-entering an already mutably borrowed GPUI entity. The tray now keeps its own locale global and updates the native tooltip.
- 清理 3 个编译警告（Windows 下不可辩驳的 `if let`、单实例错误码未使用、按平台构造的 `SetupFault` 变体）。
  - Clear three compiler warnings (irrefutable `if let`, unused single-instance error code, platform-specific `SetupFault` variants).

### 新增

- 启动后静默检查 wslc-desktop 新版本（后台线程，界面无检查中提示）；发现新版本时在标题栏设置按钮左侧显示「下载更新」按钮，点击跳转到对应 Release 页。
  - Silently check for a newer wslc-desktop release on startup (background thread, no visible progress). When one is found, a "Download update" button appears left of the settings button in the title bar and opens the release page.
- 主题默认跟随系统深浅色：设置页新增「跟随系统 / 深色 / 浅色」三选一，选择写入 `prefs.json`；选中跟随系统时，系统主题变化会实时同步到界面。
  - Theme now follows the OS light/dark appearance by default. Settings offers System / Dark / Light; the choice is saved to `prefs.json` and system changes are applied live while System is selected.
- 创建容器可填环境变量（逗号分隔 `KEY=VALUE`），通过启动进程传给容器；不写入模板，避免密钥明文落盘；因 SDK 只支持在启动进程上设置 env，需同时填写命令。
  - Container create accepts env vars (`KEY=VALUE`, comma-separated) applied to the init process. They are never saved to templates (may contain secrets), and require an explicit command because the SDK only exposes env on process settings.
- 设置页「交流群」：展示微信号 `JavaScript2`，可一键复制；README 补充加群说明与二维码。
  - Settings → Community: WeChat ID `JavaScript2` with copy; README adds join instructions and QR.

## [0.1.3] - 2026-10-18

### 修复

- 创建卷遇到 `HRESULT=0x800700B7`（已存在）时给出中文说明，并把会话里已有、列表缺失的卷重新同步进列表。
  - Map volume-create `0x800700B7` (already exists) to a clear message and re-list orphan session VHDs.
- 程序已在运行时再次点桌面图标：不再弹「不能多开」，直接显示并前置已有窗口（含最小化 / 托盘隐藏）。
  - A second launch focuses the existing window (including tray-hidden) instead of showing an already-running dialog.

### 新增

- 删除容器时可单独确认是否同时删除关联命名卷（默认不删，避免误清数据库等数据）。
  - Removing a container can optionally delete attached named volumes; off by default.
- 关闭窗口首次提示：最小化到系统托盘（容器继续运行）或退出并停止本会话所有运行中容器；选择会写入设置，可随时改。托盘图标常驻，可显示窗口 / 退出并保留容器 / 退出并停止容器。
  - First close asks minimize-to-tray vs quit-and-stop; preference is saved. Resident tray icon for show / quit-keep / quit-stop.
- 设置页底部「关于」：版本号、GitHub / 网站链接；对照 GitHub Releases 检查更新，有新版本时跳转到对应 Release 页。
  - Settings → About: version, GitHub/website links, and a GitHub Releases update check that opens the release page.

### 变更

- 启动门禁只读注册表 `HKLM\...\Lxss\Msi\Version`（与 WSL 自身一致），不再调用 `wsl --version`。缺键即视为未安装。SDK 加载后的版本仍用 `wslc::Service::version()`。
  - First-launch WSL check reads only the MSI registry version; no CLI. Live SDK version still comes from `Service::version()`.
- 拆分 SDK 安装逻辑：`wsl_probe`（版本探测）、`sdk_cache`（本地 stamp/DLL）、`sdk_fetch`（NuGet 下载解压），主路径只保留「缓存命中 / 列包 / 下载」。
  - Split SDK install into probe / cache / fetch modules so the download path stays short.
- 删除面向 `wsl --version` 的 UTF-16 / 多行文本解析；`sdk_version` 只保留 SemVer 与 NuGet 匹配。
  - Drop CLI text/UTF-16 parsing; `sdk_version` keeps SemVer + NuGet matching only.
- 移除未使用的 `session_stats` / `SessionStats` / `Cmd::Stats` 路径。
  - Remove unused session-stats plumbing.

- 补齐界面文案国际化（引擎徽章、关于 / 更新检查、Inspect·Exec 标题、内存/卷容量单位、卷删除部分失败提示等）；统一卡片 / 徽章 / 日志面板 / 模态框宽度等可复用样式。
  - Complete remaining UI i18n and share card / badge / log-pane / modal helpers across screens.

## [0.1.2] - 2026-10-11

### 修复

- 首次启动读取 `wsl --version` 时按 UTF-16LE 解码。以前按 UTF-8 读，版本号被空字节拆开（日志里像 `W S L   Hr,g:   3 . 0 . 1 . 0`），已安装的 WSL 3.0.1.0 会被当成未检测到。3.0.1.0 满足 2.9.3+。
  - First-launch `wsl --version` is decoded as UTF-16LE, so WSL 3.0.1.0 counts as 2.9.3 or newer.
- 已缓存的 SDK 在 host 版本探测字符串漂移时不再重复下载；仅当缓存包 major 落后于本机 WSL，或用户点「重试」时才会重新拉取。
  - Cached SDK is reused across launches when the host version string drifts; re-download only if the cache is major-behind or Retry is used.
- 禁止多开：同一用户会话只允许一个 WSLc Desktop 实例；再次启动会提示已在运行。
  - Single-instance lock: a second launch shows a notice and exits.

## [0.1.1] - 2026-10-11

### 新增

- 首次启动分成两步，并显示等待 / 检查中 / 通过 / 失败：先检查 WSL（要求 2.9.3+，过低或缺失时提示 `wsl --update`），再下载安装 SDK。失败原因写在对应步骤上，并提供「查看日志」和「重试」。WSL 检查未通过时不继续下载 SDK。
  - First-launch setup shows a WSL version step and an SDK install step, with the error on the failed step plus View logs and Retry.
- 安装日志可在应用内复制，并追加写入 `%LOCALAPPDATA%\WSLcDesktop\logs\sdk-setup.log`，可打开日志文件夹。
  - Setup logs are copyable in-app and appended under the app data `logs` folder.
- 创建容器可「存为模板」（镜像、名称、端口、绑定挂载、命名卷、退出后删除、命令），打开对话框时可「从模板填充」，字段仍可改。模板可重命名、删除，保存在 `%LOCALAPPDATA%\WSLcDesktop\templates.json`。这一版没有导入/导出。
  - Container create can save, fill, rename, and delete local JSON templates. No import/export yet.

## [0.1.0] - 2026-10-10

### 新增

- 总览（默认页）：引擎状态、SDK 与应用版本、会话 CPU·内存，以及容器 / 镜像 / 卷数量。
  - Overview of engine, versions, session resources, and resource counts.
- 容器：按镜像创建，可填端口、绑定挂载、命名卷、退出后删除和可选命令。行内启动、停止、重启、日志、检查、执行、删除。列表写入 `%LOCALAPPDATA%\WSLcDesktop\catalog.json`，重启后用 `OpenContainer` 恢复。
  - Create containers (ports, bind mounts, named volumes) and operate on each row. Catalog survives app restart.
- 镜像：弹窗拉取；行内用该镜像创建容器，或删除镜像。
  - Pull images in a dialog; create a container or remove an image from the row.
- 卷：弹窗创建 1/2/5/10 GiB 的 VHD；行内删除。卷与容器一起记在 catalog 里。
  - Create 1/2/5/10 GiB VHD volumes and remove them from the row.
- 设置：界面语言（中文 / 英文，默认跟系统区域）、深色 / 浅色主题、会话 CPU 与内存。资源偏好马上写入 `prefs.json`，只在下次新建会话时生效。
  - Settings for ZH/EN, theme, and session CPU/memory (applied on the next new session).
- 首次启动用阻塞弹窗下载并缓存与本机 WSL 版本匹配的 `wslcsdk.dll`（NuGet `Microsoft.WSL.Containers`）。MSI 不捆绑该 DLL。会话名为 `wslc-desktop`，与默认 `wslc` CLI 隔离；退出应用不 `terminate` 会话。
  - First run installs a version-matched SDK in a blocking dialog. The `wslc-desktop` session is left running on exit.
- 界面文案中英双语，系统语言以 `zh` 开头时用中文，否则英文。
  - UI strings in Chinese and English, chosen from the system locale.
- Windows x64 MSI（`WSLc.Desktop-<version>-x86_64.msi`），由 tag `v*` 的 GitHub Actions 构建并挂到 Release。同版本安装沿用固定 `UpgradeCode` 覆盖旧包。安装程序带桌面快捷方式；主窗口为侧栏加标题栏。
  - MSI installer with same-version upgrade, desktop shortcut, sidebar, and title bar.
- 容器日志走 [`timeroute/wslc-rs`](https://github.com/timeroute/wslc-rs) 的 `LogsOptions`（`wslc --session wslc-desktop container logs`）。
  - Container logs use the `wslc-rs` fork rather than a separate CLI path.

[Unreleased]: https://github.com/timeroute/wslc-desktop/compare/v0.1.5...HEAD
[0.1.5]: https://github.com/timeroute/wslc-desktop/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/timeroute/wslc-desktop/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/timeroute/wslc-desktop/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/timeroute/wslc-desktop/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/timeroute/wslc-desktop/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/timeroute/wslc-desktop/releases/tag/v0.1.0
