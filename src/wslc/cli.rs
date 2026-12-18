//! Resolve and invoke the `wslc` CLI (logs / list / interactive exec).
//!
//! Public C SDK still lacks Logs and container enumeration; those go through
//! `wslc.exe` with `--session wslc-desktop`, same pattern as `wslc-rs` Logs.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{anyhow, Result};

pub const SESSION_NAME: &str = "wslc-desktop";

/// Absolute path to `wslc.exe` / `wslc`, or the bare name for PATH lookup.
pub fn wslc_program() -> OsString {
    if let Some(override_path) = std::env::var_os("WSLC_CLI_PATH") {
        if !override_path.is_empty() {
            return override_path;
        }
    }
    which("wslc.exe")
        .or_else(|| which("wslc"))
        .map(|p| p.into_os_string())
        .unwrap_or_else(|| OsString::from("wslc"))
}

fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    // Common WSL install layouts when PATH is thin (e.g. GUI apps).
    for base in [
        std::env::var_os("SystemRoot").map(|s| PathBuf::from(s).join("System32")),
        std::env::var_os("ProgramFiles").map(|s| PathBuf::from(s).join("WSL")),
        std::env::var_os("ProgramFiles").map(|s| PathBuf::from(s).join("WSL").join("bin")),
    ]
    .into_iter()
    .flatten()
    {
        let candidate = base.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn base_command() -> Command {
    let mut cmd = Command::new(wslc_program());
    cmd.arg("--session").arg(SESSION_NAME);
    cmd
}

pub fn map_spawn_err(context: &str, err: std::io::Error) -> anyhow::Error {
    if err.kind() == std::io::ErrorKind::NotFound {
        anyhow!("could not find `wslc`; install WSL containers CLI or set WSLC_CLI_PATH")
    } else {
        anyhow!("{context}: {err}")
    }
}

/// `wslc --session … container list --all --format json`
pub fn list_containers_json() -> Result<String> {
    let output = base_command()
        .args(["container", "list", "--all", "--format", "json"])
        .output()
        .map_err(|e| map_spawn_err("wslc container list", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(anyhow!(
            "wslc container list failed: {}",
            if stderr.is_empty() {
                format!("exit {}", output.status)
            } else {
                stderr
            }
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
