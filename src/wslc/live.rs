//! Windows-only WSL Containers SDK worker thread.

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};

use super::catalog::{Catalog, PersistedContainer};
use super::cli;
use super::errors::is_already_exists_error;
use super::prefs::SessionPrefs;
use super::{
    split_ref, BackendKind, ContainerInfo, CreateContainerRequest, CreateNetworkRequest,
    EngineStatus, ImageInfo, NetworkInfo, PortMapping, PullEvent, VolumeInfo, VolumeMapping,
};

const DEFAULT_VOLUME_BYTES: u64 = 1024 * 1024 * 1024; // 1 GiB
const STOP_TIMEOUT: Duration = Duration::from_secs(10);

pub enum Cmd {
    Status(Sender<EngineStatus>),
    ListContainers {
        all: bool,
        reply: Sender<Result<Vec<ContainerInfo>>>,
    },
    ListImages {
        reply: Sender<Result<Vec<ImageInfo>>>,
    },
    ListVolumes {
        reply: Sender<Result<Vec<VolumeInfo>>>,
    },
    ListNetworks {
        reply: Sender<Result<Vec<NetworkInfo>>>,
    },
    CreateNetwork {
        request: CreateNetworkRequest,
        reply: Sender<Result<NetworkInfo>>,
    },
    RemoveNetwork {
        name: String,
        reply: Sender<Result<()>>,
    },
    StartContainer {
        key: String,
        reply: Sender<Result<()>>,
    },
    StopContainer {
        key: String,
        reply: Sender<Result<()>>,
    },
    RestartContainer {
        key: String,
        reply: Sender<Result<()>>,
    },
    RemoveContainer {
        key: String,
        reply: Sender<Result<()>>,
    },
    RemoveImage {
        reference: String,
        reply: Sender<Result<()>>,
    },
    CreateContainer {
        request: CreateContainerRequest,
        reply: Sender<Result<String>>,
    },
    CreateVolume {
        name: String,
        size_bytes: u64,
        reply: Sender<Result<()>>,
    },
    RemoveVolume {
        name: String,
        reply: Sender<Result<()>>,
    },
    StartPull {
        reference: String,
        events: Sender<PullEvent>,
    },
    ContainerInspect {
        key: String,
        reply: Sender<Result<String>>,
    },
    /// Terminate the VM and start a new session with the latest prefs.
    RestartSession {
        reply: Sender<Result<()>>,
    },
    Shutdown,
}

pub fn call<T>(
    tx: &Sender<Cmd>,
    build: impl FnOnce(Sender<Result<T>>) -> Cmd,
) -> Result<T> {
    let (reply_tx, reply_rx) = mpsc::channel();
    tx.send(build(reply_tx))
        .map_err(|_| anyhow!("SDK worker disconnected"))?;
    reply_rx
        .recv()
        .map_err(|_| anyhow!("SDK worker disconnected"))?
}

/// Start the SDK worker. Returns `(cmd_tx, version)` on success.
pub fn spawn_worker() -> Result<(Sender<Cmd>, String), String> {
    let (ready_tx, ready_rx) = mpsc::channel();
    let (cmd_tx, cmd_rx) = mpsc::channel();

    thread::Builder::new()
        .name("wslc-sdk".into())
        .spawn(move || match LiveState::boot() {
            Ok(state) => {
                let version = state.version.clone();
                let _ = ready_tx.send(Ok(version));
                live_worker(state, cmd_rx);
            }
            Err(err) => {
                let _ = ready_tx.send(Err(err.to_string()));
            }
        })
        .map_err(|e| format!("failed to spawn SDK worker: {e}"))?;

    match ready_rx.recv() {
        Ok(Ok(version)) => Ok((cmd_tx, version)),
        Ok(Err(detail)) => Err(detail),
        Err(_) => Err("SDK worker failed to start".into()),
    }
}

fn format_bytes(bytes: i64) -> String {
    if bytes < 0 {
        return "—".into();
    }
    let b = bytes as f64;
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = b;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn format_unix_time(ts: u64) -> String {
    if ts == 0 {
        return String::new();
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(ts);
    let age = now.saturating_sub(ts);
    if age < 60 {
        "Just now".into()
    } else if age < 3600 {
        format!("{} minutes ago", age / 60)
    } else if age < 86400 {
        format!("{} hours ago", age / 3600)
    } else {
        format!("{} days ago", age / 86400)
    }
}

fn sha256_id(digest: &[u8; 32]) -> String {
    let mut hex = String::with_capacity(16);
    for byte in digest.iter().take(8) {
        hex.push_str(&format!("{byte:02x}"));
    }
    format!("sha256:{hex}")
}

fn map_sdk_image(image: wslc::ImageInfo) -> ImageInfo {
    let (repository, tag) = split_ref(&image.name);
    ImageInfo {
        repository,
        tag,
        id: sha256_id(&image.sha256),
        size: format_bytes(image.size_bytes),
        created: format_unix_time(image.created_unix_time),
    }
}

fn state_label(state: wslc::ContainerState) -> String {
    match state {
        wslc::ContainerState::Running => "running".into(),
        wslc::ContainerState::Created => "created".into(),
        wslc::ContainerState::Exited => "exited".into(),
        wslc::ContainerState::Deleted => "deleted".into(),
        wslc::ContainerState::Invalid => "invalid".into(),
    }
}

/// Prefer inspect JSON status when present (closer to CLI wording).
fn status_from_handle(handle: &wslc::Container) -> String {
    if let Ok(raw) = handle.inspect() {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
            for path in [
                &["State", "Status"][..],
                &["state", "status"][..],
                &["Status"][..],
                &["status"][..],
            ] {
                let mut cur = &value;
                let mut ok = true;
                for key in path {
                    match cur.get(*key) {
                        Some(next) => cur = next,
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    if let Some(s) = cur.as_str() {
                        let trimmed = s.trim();
                        if !trimmed.is_empty() {
                            return trimmed.to_ascii_lowercase();
                        }
                    }
                }
            }
        }
    }
    match handle.state() {
        Ok(state) => state_label(state),
        Err(err) => format!("error ({err})"),
    }
}

fn progress_percent(current: u64, total: u64) -> Option<f32> {
    if total == 0 {
        return None;
    }
    Some(((current as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32)
}

fn now_label() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    // Full epoch seconds + monotonic seq: unique within a process, and
    // collision-resistant across restarts (unlike secs % 10_000).
    format!("ctr-{secs}-{seq}")
}

fn format_ports(ports: &[PortMapping]) -> String {
    ports
        .iter()
        .map(|p| format!("0.0.0.0:{}->{}/tcp", p.host, p.container))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_volumes(volumes: &[VolumeMapping]) -> String {
    volumes
        .iter()
        .map(|v| {
            let prefix = if v.named { "vol:" } else { "" };
            if v.read_only {
                format!("{prefix}{}:{}:ro", v.host, v.container)
            } else {
                format!("{prefix}{}:{}", v.host, v.container)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn split_command_line(cmd: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in cmd.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

struct TrackedContainer {
    id: String,
    name: String,
    image: String,
    created: String,
    ports: String,
    volumes: String,
    auto_remove: bool,
    handle: wslc::Container,
}

struct LiveState {
    session: wslc::Session,
    version: String,
    prefs: SessionPrefs,
    containers: Vec<TrackedContainer>,
    volumes: Vec<VolumeInfo>,
}

impl LiveState {
    fn boot() -> Result<Self> {
        wslc::Service::ensure_available().map_err(|e| anyhow!("{e}"))?;
        let version = wslc::Service::version().map_err(|e| anyhow!("{e}"))?;
        let version = format!("{}.{}.{}", version.major, version.minor, version.revision);

        let prefs = SessionPrefs::load().clamp();

        // Dedicated desktop session — CLI ops use the same `--session` name.
        let session = start_session_with_prefs(&prefs)?;

        let mut state = Self {
            session,
            version,
            prefs,
            containers: Vec::new(),
            volumes: Vec::new(),
        };
        state.restore_catalog();
        Ok(state)
    }

    fn restore_catalog(&mut self) {
        let catalog = Catalog::load();
        self.volumes = catalog.volumes;
        let mut restored = Vec::new();
        for entry in catalog.containers {
            let key = if !entry.id.is_empty() {
                entry.id.as_str()
            } else {
                entry.name.as_str()
            };
            if key.is_empty() {
                continue;
            }
            match self.session.open_container(key) {
                Ok(handle) => {
                    let id = handle.id().unwrap_or_else(|_| entry.id.clone());
                    restored.push(TrackedContainer {
                        id,
                        name: entry.name,
                        image: entry.image,
                        created: entry.created,
                        ports: entry.ports,
                        volumes: entry.volumes,
                        auto_remove: entry.auto_remove,
                        handle,
                    });
                }
                Err(_) => {
                    // Gone from the session (auto-remove, deleted outside, etc.)
                }
            }
        }
        self.containers = restored;
        let _ = self.persist_catalog();
    }

    fn persist_catalog(&self) -> Result<()> {
        let catalog = Catalog {
            version: super::catalog::CATALOG_VERSION,
            containers: self
                .containers
                .iter()
                .map(|c| PersistedContainer {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    image: c.image.clone(),
                    ports: c.ports.clone(),
                    volumes: c.volumes.clone(),
                    auto_remove: c.auto_remove,
                    created: c.created.clone(),
                })
                .collect(),
            volumes: self.volumes.clone(),
        };
        catalog.save().map_err(|e| anyhow!("{e}"))
    }

    fn status(&self) -> EngineStatus {
        EngineStatus {
            backend: BackendKind::Live,
            binary: "wslcsdk".into(),
            version: self.version.clone(),
            message: format!("Connected via WSL Containers SDK {}", self.version),
            cpu_count: self.prefs.cpu_count,
            memory_mb: self.prefs.memory_mb,
        }
    }

    fn find_container_mut(&mut self, key: &str) -> Result<&mut TrackedContainer> {
        self.containers
            .iter_mut()
            .find(|c| container_key_matches(&c.id, &c.name, key))
            .ok_or_else(|| anyhow!("container not found: {key}"))
    }

    fn find_container(&self, key: &str) -> Result<&TrackedContainer> {
        self.containers
            .iter()
            .find(|c| container_key_matches(&c.id, &c.name, key))
            .ok_or_else(|| anyhow!("container not found: {key}"))
    }

    fn list_containers(&mut self, all: bool) -> Result<Vec<ContainerInfo>> {
        // Merge containers that exist in the session but not in our catalog
        // (created via CLI / other tools). C SDK has no ListContainers.
        self.adopt_containers_from_cli();

        let mut rows = Vec::new();
        let mut keep = Vec::new();
        let prior_len = self.containers.len();
        for mut tracked in self.containers.drain(..) {
            match tracked.handle.state() {
                Ok(wslc::ContainerState::Deleted) => {
                    let _ = tracked
                        .handle
                        .delete(wslc::DeleteContainerOptions::default().force(true));
                }
                Ok(state) => {
                    let _ = state; // status comes from inspect when possible
                    let status = status_from_handle(&tracked.handle);
                    let inspect_ports = parse_ports_from_inspect(&tracked.handle);
                    if !inspect_ports.is_empty() {
                        tracked.ports = inspect_ports;
                    }
                    let inspect_vols = parse_volumes_from_inspect(&tracked.handle);
                    if !inspect_vols.is_empty() {
                        tracked.volumes = inspect_vols;
                    }
                    let info = ContainerInfo {
                        id: tracked.id.clone(),
                        name: tracked.name.clone(),
                        image: tracked.image.clone(),
                        status,
                        ports: tracked.ports.clone(),
                        volumes: tracked.volumes.clone(),
                        auto_remove: tracked.auto_remove,
                        created: tracked.created.clone(),
                    };
                    if all || info.is_running() {
                        rows.push(info);
                    }
                    keep.push(tracked);
                }
                Err(err) => {
                    // Handle gone after restart / external delete — drop from catalog.
                    let msg = err.to_string();
                    if msg.to_ascii_lowercase().contains("not found") {
                        continue;
                    }
                    rows.push(ContainerInfo {
                        id: tracked.id.clone(),
                        name: tracked.name.clone(),
                        image: tracked.image.clone(),
                        status: format!("Error ({err})"),
                        ports: tracked.ports.clone(),
                        volumes: tracked.volumes.clone(),
                        auto_remove: tracked.auto_remove,
                        created: tracked.created.clone(),
                    });
                    keep.push(tracked);
                }
            }
        }
        let pruned = keep.len() != prior_len;
        self.containers = keep;
        if pruned {
            let _ = self.persist_catalog();
        }
        Ok(rows)
    }

    fn list_images(&self) -> Result<Vec<ImageInfo>> {
        let images = self.session.list_images().map_err(|e| anyhow!("{e}"))?;
        Ok(images.into_iter().map(map_sdk_image).collect())
    }

    fn list_volumes(&self) -> Result<Vec<VolumeInfo>> {
        Ok(self.volumes.clone())
    }

    fn start_container(&mut self, key: &str) -> Result<()> {
        let c = self.find_container_mut(key)?;
        c.handle.start().map_err(|e| anyhow!("{e}"))
    }

    fn stop_container(&mut self, key: &str) -> Result<()> {
        let c = self.find_container_mut(key)?;
        c.handle
            .stop(wslc::Signal::Sigterm, STOP_TIMEOUT)
            .map_err(|e| anyhow!("{e}"))
    }

    fn restart_container(&mut self, key: &str) -> Result<()> {
        {
            let c = self.find_container_mut(key)?;
            let _ = c.handle.stop(wslc::Signal::Sigterm, STOP_TIMEOUT);
        }
        let c = self.find_container_mut(key)?;
        c.handle.start().map_err(|e| anyhow!("{e}"))
    }

    fn container_inspect(&self, key: &str) -> Result<String> {
        let tracked = self.find_container(key)?;
        let raw = tracked.handle.inspect().map_err(|e| anyhow!("{e}"))?;
        if let Ok(pretty) = serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(serde_json::to_string_pretty(&pretty).unwrap_or(raw))
        } else {
            Ok(raw)
        }
    }

    fn remove_container(&mut self, key: &str) -> Result<()> {
        let idx = self
            .containers
            .iter()
            .position(|c| container_key_matches(&c.id, &c.name, key))
            .ok_or_else(|| anyhow!("container not found: {key}"))?;
        let tracked = self.containers.remove(idx);
        let _ = tracked
            .handle
            .stop(wslc::Signal::Sigkill, Duration::from_secs(1));
        tracked
            .handle
            .delete(wslc::DeleteContainerOptions::default().force(true))
            .map_err(|e| anyhow!("{e}"))?;
        let _ = self.persist_catalog();
        Ok(())
    }

    fn remove_image(&self, reference: &str) -> Result<()> {
        self.session
            .delete_image(reference)
            .map_err(|e| anyhow!("{e}"))
    }

    fn create_container(&mut self, request: CreateContainerRequest) -> Result<String> {
        let image = request.image.trim();
        if image.is_empty() {
            return Err(anyhow!("image reference is empty"));
        }
        let name = request
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(now_label);

        let ports_label = format_ports(&request.ports);
        let volumes_label = format_volumes(&request.volumes);

        let mut builder = self
            .session
            .container(wslc::ContainerOptions::new(image))
            .name(&name)
            .auto_remove(request.auto_remove);

        for port in &request.ports {
            builder = builder.port(port.host, port.container);
        }
        for net in &request.networks {
            let mut attachment = wslc::ContainerNetwork::new(&net.name)
                .aliases(net.aliases.iter().map(String::as_str));
            if let Some(ip) = &net.ipv4 {
                attachment = attachment.ipv4_address(
                    ip.parse().map_err(|e| anyhow!("invalid IPv4 address `{ip}`: {e}"))?,
                );
            }
            if let Some(ip) = &net.ipv6 {
                attachment = attachment.ipv6_address(
                    ip.parse().map_err(|e| anyhow!("invalid IPv6 address `{ip}`: {e}"))?,
                );
            }
            builder = builder.network(attachment);
        }
        for cap in &request.capability_additions {
            builder = builder.capability_addition(cap);
        }
        for cap in &request.capability_drops {
            builder = builder.capability_drop(cap);
        }

        for vol in &request.volumes {
            builder = if vol.named {
                if vol.read_only {
                    builder.named_volume_read_only(vol.host.clone(), vol.container.clone())
                } else {
                    builder.named_volume(vol.host.clone(), vol.container.clone())
                }
            } else {
                let host = PathBuf::from(&vol.host);
                if vol.read_only {
                    builder.volume_read_only(host, vol.container.clone())
                } else {
                    builder.volume(host, vol.container.clone())
                }
            };
        }

        // Only override init when the user supplies a command. Otherwise keep
        // the image ENTRYPOINT/CMD (e.g. nginx) so the container actually serves.
        if let Some(cmd) = request
            .command
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let args = split_command_line(cmd);
            if args.is_empty() {
                return Err(anyhow!("command is empty"));
            }
            let mut process = wslc::ProcessOptions::new(args);
            for var in &request.env {
                process = process.env(&var.key, &var.value);
            }
            builder = builder.init_process(process);
        } else if !request.env.is_empty() {
            // The SDK only exposes env on process settings, and its Rust
            // wrapper rejects an empty cmdline. The UI blocks this case too.
            return Err(anyhow!("environment variables require an explicit command"));
        }

        let handle = builder.create().map_err(|e| anyhow!("{e}"))?;
        handle.start().map_err(|e| anyhow!("{e}"))?;
        let id = handle.id().unwrap_or_else(|_| name.clone());

        let mut ports = ports_label;
        let inspect_ports = parse_ports_from_inspect(&handle);
        if !inspect_ports.is_empty() {
            ports = inspect_ports;
        }
        let mut volumes = volumes_label;
        let inspect_vols = parse_volumes_from_inspect(&handle);
        if !inspect_vols.is_empty() {
            volumes = inspect_vols;
        }

        self.containers.push(TrackedContainer {
            id,
            name: name.clone(),
            image: image.to_string(),
            created: "Just now".into(),
            ports,
            volumes,
            auto_remove: request.auto_remove,
            handle,
        });
        let _ = self.persist_catalog();
        Ok(name)
    }

    fn map_network(info: wslc::NetworkInfo) -> NetworkInfo {
        fn net_str(addr: Option<impl std::fmt::Display>, prefix: u8) -> String {
            match addr {
                Some(addr) if prefix > 0 => format!("{addr}/{prefix}"),
                Some(addr) => addr.to_string(),
                None => "—".into(),
            }
        }
        let raw_flags = format!("{:?}", info.flags);
        let flags = raw_flags
            .strip_prefix("NetworkFlags(")
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(&raw_flags)
            .to_string();
        NetworkInfo {
            id: info.id,
            name: info.name,
            driver: info.driver,
            created: format_unix_time(info.created_unix_time as u64),
            flags,
            subnet: net_str(info.ipv4_subnet, info.ipv4_prefix_length),
            gateway: net_str(info.ipv4_gateway, 0),
        }
    }

    fn list_networks(&self) -> Result<Vec<NetworkInfo>> {
        self.session
            .list_networks()
            .map(|rows| rows.into_iter().map(Self::map_network).collect())
            .map_err(|e| anyhow!("{e}"))
    }

    fn create_network(&self, request: CreateNetworkRequest) -> Result<NetworkInfo> {
        let name = request.name.trim();
        if name.is_empty() {
            return Err(anyhow!("network name is empty"));
        }
        let mut settings = wslc::NetworkSettings::new(name)
            .ipv6(request.ipv6)
            .internal(request.internal);
        if !request.ipv4_subnet.trim().is_empty() {
            let (addr, prefix) = request
                .ipv4_subnet
                .trim()
                .split_once('/')
                .ok_or_else(|| anyhow!("expected IPv4 subnet a.b.c.d/prefix"))?;
            let addr: std::net::Ipv4Addr = addr
                .trim()
                .parse()
                .map_err(|e| anyhow!("invalid IPv4 subnet: {e}"))?;
            let prefix: u8 = prefix
                .trim()
                .parse()
                .map_err(|e| anyhow!("invalid IPv4 prefix: {e}"))?;
            settings = settings.ipv4_subnet(prefix, addr);
        }
        if !request.ipv4_gateway.trim().is_empty() {
            let gateway: std::net::Ipv4Addr = request
                .ipv4_gateway
                .trim()
                .parse()
                .map_err(|e| anyhow!("invalid IPv4 gateway: {e}"))?;
            settings = settings.ipv4_gateway(gateway);
        }
        let info = self
            .session
            .create_network(settings)
            .map_err(|e| anyhow!("{e}"))?;
        Ok(Self::map_network(info))
    }

    fn remove_network(&self, name: &str) -> Result<()> {
        self.session
            .delete_network(name)
            .map_err(|e| anyhow!("{e}"))
    }

    fn create_volume(&mut self, name: &str, size_bytes: u64) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("volume name is empty"));
        }
        if self.volumes.iter().any(|v| v.name == name) {
            return Err(anyhow!("__VOLUME_EXISTS__\0{name}"));
        }
        let size_bytes = if size_bytes == 0 {
            DEFAULT_VOLUME_BYTES
        } else {
            size_bytes.max(64 * 1024 * 1024)
        };
        match self.session.create_vhd_volume(
            wslc::VhdOptions::new(name, size_bytes).vhd_type(wslc::VhdType::Dynamic),
        ) {
            Ok(()) => {}
            Err(err) => {
                let msg = err.to_string();
                // HRESULT 0x800700B7 = Win32 ERROR_ALREADY_EXISTS. The VHD can
                // already live in the session while our local catalog is empty
                // (partial create, cleared catalog, etc.). Adopt it so the UI
                // shows the volume again instead of a raw HRESULT.
                if is_already_exists_error(&msg) {
                    self.ensure_volume_listed(name, size_bytes);
                    return Err(anyhow!("__VOLUME_EXISTS__\0{name}"));
                }
                return Err(anyhow!("{msg}"));
            }
        }
        self.ensure_volume_listed(name, size_bytes);
        Ok(())
    }

    fn ensure_volume_listed(&mut self, name: &str, size_bytes: u64) {
        if self.volumes.iter().any(|v| v.name == name) {
            return;
        }
        self.volumes.insert(
            0,
            VolumeInfo {
                name: name.to_string(),
                driver: "vhd".into(),
                mountpoint: format!("session:{name}"),
                created: "Just now".into(),
                size: format_bytes(size_bytes as i64),
            },
        );
        let _ = self.persist_catalog();
    }

    fn remove_volume(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("volume name is empty"));
        }
        self.session
            .delete_vhd_volume(name)
            .map_err(|e| anyhow!("{e}"))?;
        self.volumes.retain(|v| v.name != name);
        let _ = self.persist_catalog();
        Ok(())
    }

    fn pull(&self, reference: &str, events: &Sender<PullEvent>) {
        let reference = reference.trim();
        if reference.is_empty() {
            let _ = events.send(PullEvent::Finished(Err("image reference is empty".into())));
            return;
        }

        let _ = events.send(PullEvent::Status(format!("Pulling {reference}…")));
        let _ = events.send(PullEvent::Progress(0.0));
        let _ = events.send(PullEvent::Log(format!("pull {reference} via wslcsdk")));

        let events_cb = events.clone();
        let result = self
            .session
            .pull_image(wslc::ImagePullOptions::new(reference))
            .on_progress(move |p| {
                let status = format!("{:?} {}", p.status, p.id);
                let _ = events_cb.send(PullEvent::Log(status.clone()));
                let _ = events_cb.send(PullEvent::Status(status));
                if let Some(pct) = progress_percent(p.current_bytes, p.total_bytes) {
                    let _ = events_cb.send(PullEvent::Progress(pct));
                } else if matches!(p.status, wslc::ImageProgressStatus::Complete) {
                    let _ = events_cb.send(PullEvent::Progress(100.0));
                }
            })
            .run();

        match result {
            Ok(()) => {
                let _ = events.send(PullEvent::Progress(100.0));
                let _ = events.send(PullEvent::Status("Pull complete".into()));
                let _ = events.send(PullEvent::Finished(Ok(())));
            }
            Err(err) => {
                let _ = events.send(PullEvent::Finished(Err(err.to_string())));
            }
        }
    }

    fn adopt_containers_from_cli(&mut self) {
        let Ok(raw) = cli::list_containers_json() else {
            return;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return;
        };
        let items = match value {
            serde_json::Value::Array(items) => items,
            serde_json::Value::Object(map) => map
                .get("containers")
                .or_else(|| map.get("Containers"))
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default(),
            _ => return,
        };

        let mut adopted = false;
        for item in items {
            let id = json_str(&item, &["Id", "ID", "id", "ContainerId"]).unwrap_or_default();
            let name = json_str(&item, &["Names", "Name", "names", "name"]).unwrap_or_default();
            let name = name
                .trim_start_matches('/')
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            let key = if !id.is_empty() {
                id.as_str()
            } else if !name.is_empty() {
                name.as_str()
            } else {
                continue;
            };
            if self.containers.iter().any(|c| {
                container_key_matches(&c.id, &c.name, key)
                    || (!name.is_empty() && c.name == name)
            }) {
                continue;
            }
            match self.session.open_container(key) {
                Ok(handle) => {
                    let resolved_id = handle.id().unwrap_or_else(|_| id.clone());
                    let resolved_name = if name.is_empty() {
                        resolved_id.clone()
                    } else {
                        name
                    };
                    let image =
                        json_str(&item, &["Image", "image"]).unwrap_or_else(|| "unknown".into());
                    self.containers.push(TrackedContainer {
                        id: resolved_id,
                        name: resolved_name,
                        image,
                        ports: String::new(),
                        volumes: String::new(),
                        auto_remove: false,
                        created: "adopted".into(),
                        handle,
                    });
                    adopted = true;
                }
                Err(_) => continue,
            }
        }
        if adopted {
            let _ = self.persist_catalog();
        }
    }

    fn restart_session(&mut self) -> Result<()> {
        let prefs = SessionPrefs::load().clamp();
        let _ = self.persist_catalog();
        // Drop OpenContainer handles before tearing down the VM.
        self.containers.clear();
        self.session
            .terminate()
            .map_err(|e| anyhow!("terminate session: {e}"))?;
        self.session = start_session_with_prefs(&prefs)
            .map_err(|e| anyhow!("restart session: {e}"))?;
        self.prefs = prefs;
        self.restore_catalog();
        Ok(())
    }

    fn shutdown(self) {
        // Do not terminate the session: keep the VM + containers alive so the
        // next launch can reopen handles via OpenContainer + the local catalog.
        let _ = self.persist_catalog();
    }
}

fn container_key_matches(id: &str, name: &str, key: &str) -> bool {
    if name == key || id == key {
        return true;
    }
    // Short-ID prefixes only — avoid matching on tiny accidental substrings.
    key.len() >= 12 && id.starts_with(key)
}

fn json_str(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        let Some(v) = value.get(*key) else {
            continue;
        };
        if let Some(s) = v.as_str() {
            let s = s.trim();
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
        // Docker / wslc may emit Names as ["foo"] rather than a string.
        if let Some(items) = v.as_array() {
            for item in items {
                if let Some(s) = item.as_str() {
                    let s = s.trim();
                    if !s.is_empty() {
                        return Some(s.to_string());
                    }
                }
            }
        }
    }
    None
}

fn start_session_with_prefs(prefs: &SessionPrefs) -> Result<wslc::Session> {
    let path = storage_path();
    std::fs::create_dir_all(&path)
        .map_err(|e| anyhow!("failed to create session storage {}: {e}", path.display()))?;
    let mut builder = wslc::Session::builder(cli::SESSION_NAME, &path)
        .cpu_count(prefs.cpu_count)
        .memory_mb(prefs.memory_mb);
    if let Some(host) = prefs
        .host_loopback
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        builder = builder.host_loopback(host);
    }
    builder.start().map_err(|e| anyhow!("{e}"))
}

fn storage_path() -> PathBuf {
    // Dedicated directory: WSLC rejects non-empty storage roots.
    // SDK downloads live under `%LOCALAPPDATA%\WSLcDesktop\sdk\` — keep session data apart.
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\WslcData"));
    base.join("WSLcDesktop").join("session")
}

fn parse_ports_from_inspect(container: &wslc::Container) -> String {
    let Ok(raw) = container.inspect() else {
        return String::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return String::new();
    };
    for key in ["Ports", "ports", "PortMappings", "portMappings"] {
        if let Some(ports) = value.get(key) {
            match ports {
                serde_json::Value::String(s) => return s.clone(),
                serde_json::Value::Array(items) => {
                    let rendered: Vec<String> = items
                        .iter()
                        .filter_map(|item| {
                            if let Some(s) = item.as_str() {
                                return Some(s.to_string());
                            }
                            let host = item
                                .get("HostPort")
                                .or_else(|| item.get("windowsPort"))
                                .or_else(|| item.get("WindowsPort"))
                                .and_then(|v| {
                                    v.as_u64()
                                        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                                });
                            let cont = item
                                .get("ContainerPort")
                                .or_else(|| item.get("containerPort"))
                                .and_then(|v| {
                                    v.as_u64()
                                        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                                });
                            match (host, cont) {
                                (Some(h), Some(c)) => Some(format!("0.0.0.0:{h}->{c}/tcp")),
                                _ => None,
                            }
                        })
                        .collect();
                    if !rendered.is_empty() {
                        return rendered.join(", ");
                    }
                }
                _ => {}
            }
        }
    }
    String::new()
}

fn parse_volumes_from_inspect(container: &wslc::Container) -> String {
    let Ok(raw) = container.inspect() else {
        return String::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return String::new();
    };
    for key in ["Mounts", "mounts", "Volumes", "volumes", "VolumeMounts"] {
        if let Some(vols) = value.get(key) {
            match vols {
                serde_json::Value::String(s) => return s.clone(),
                serde_json::Value::Array(items) => {
                    let rendered: Vec<String> = items
                        .iter()
                        .filter_map(|item| {
                            if let Some(s) = item.as_str() {
                                return Some(s.to_string());
                            }
                            let host = item
                                .get("Source")
                                .or_else(|| item.get("windowsPath"))
                                .or_else(|| item.get("WindowsPath"))
                                .or_else(|| item.get("HostPath"))
                                .and_then(|v| v.as_str());
                            let cont = item
                                .get("Destination")
                                .or_else(|| item.get("containerPath"))
                                .or_else(|| item.get("ContainerPath"))
                                .or_else(|| item.get("Target"))
                                .and_then(|v| v.as_str());
                            match (host, cont) {
                                (Some(h), Some(c)) => Some(format!("{h}:{c}")),
                                _ => None,
                            }
                        })
                        .collect();
                    if !rendered.is_empty() {
                        return rendered.join(", ");
                    }
                }
                _ => {}
            }
        }
    }
    String::new()
}

fn live_worker(mut state: LiveState, rx: mpsc::Receiver<Cmd>) {
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Status(reply) => {
                let _ = reply.send(state.status());
            }
            Cmd::ListContainers { all, reply } => {
                let _ = reply.send(state.list_containers(all));
            }
            Cmd::ListImages { reply } => {
                let _ = reply.send(state.list_images());
            }
            Cmd::ListVolumes { reply } => {
                let _ = reply.send(state.list_volumes());
            }
            Cmd::ListNetworks { reply } => {
                let _ = reply.send(state.list_networks());
            }
            Cmd::CreateNetwork { request, reply } => {
                let _ = reply.send(state.create_network(request));
            }
            Cmd::RemoveNetwork { name, reply } => {
                let _ = reply.send(state.remove_network(&name));
            }
            Cmd::StartContainer { key, reply } => {
                let _ = reply.send(state.start_container(&key));
            }
            Cmd::StopContainer { key, reply } => {
                let _ = reply.send(state.stop_container(&key));
            }
            Cmd::RestartContainer { key, reply } => {
                let _ = reply.send(state.restart_container(&key));
            }
            Cmd::RemoveContainer { key, reply } => {
                let _ = reply.send(state.remove_container(&key));
            }
            Cmd::RemoveImage { reference, reply } => {
                let _ = reply.send(state.remove_image(&reference));
            }
            Cmd::CreateContainer { request, reply } => {
                let _ = reply.send(state.create_container(request));
            }
            Cmd::CreateVolume {
                name,
                size_bytes,
                reply,
            } => {
                let _ = reply.send(state.create_volume(&name, size_bytes));
            }
            Cmd::RemoveVolume { name, reply } => {
                let _ = reply.send(state.remove_volume(&name));
            }
            Cmd::StartPull { reference, events } => {
                state.pull(&reference, &events);
            }
            Cmd::ContainerInspect { key, reply } => {
                let _ = reply.send(state.container_inspect(&key));
            }
            Cmd::RestartSession { reply } => {
                let _ = reply.send(state.restart_session());
            }
            Cmd::Shutdown => break,
        }
    }
    state.shutdown();
}
