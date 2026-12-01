//! Files in $XDG_RUNTIME_DIR shared between the tray app and the CLI.

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::core::{Status, clock_remaining, describe};

fn runtime_dir() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/tmp/stehauf-{}", unsafe { libc::getuid() })));
    let dir = base.join("stehauf");
    let _ = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir);
    dir
}

fn pid_file() -> PathBuf {
    runtime_dir().join("pid")
}

fn status_file() -> PathBuf {
    runtime_dir().join("status.json")
}

pub fn process_alive(pid: i32) -> bool {
    // Signal 0 only checks whether the process exists.
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

pub fn running_pid() -> Option<i32> {
    let pid: i32 = fs::read_to_string(pid_file()).ok()?.trim().parse().ok()?;
    process_alive(pid).then_some(pid)
}

pub fn write_pid() -> std::io::Result<()> {
    fs::write(pid_file(), std::process::id().to_string())
}

pub fn cleanup() {
    let _ = fs::remove_file(pid_file());
    let _ = fs::remove_file(status_file());
}

/// Writes a synthesized sound once per version and returns its path.
pub fn sound_file(name: &str, render: fn() -> Vec<u8>) -> std::io::Result<PathBuf> {
    let path = runtime_dir().join(format!("{name}-{}.wav", env!("CARGO_PKG_VERSION")));
    if !path.exists() {
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, render())?;
        fs::rename(&tmp, &path)?;
    }
    Ok(path)
}

/// Waybar custom module payload (return-type: json).
pub fn waybar_json(status: &Status) -> Value {
    let text = if status.phase.is_running() {
        format!(
            "{} {}",
            status.phase.label(),
            clock_remaining(status.remaining)
        )
    } else {
        status.phase.label().to_string()
    };
    json!({
        "text": text,
        "tooltip": describe(status),
        "class": status.phase.id(),
        "alt": status.phase.id(),
    })
}

pub fn write_status(status: &Status) -> std::io::Result<()> {
    let path = status_file();
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, waybar_json(status).to_string())?;
    fs::rename(tmp, path)
}

pub fn read_status() -> Value {
    if running_pid().is_none() {
        return json!({"text": "", "tooltip": "stehauf läuft nicht", "class": "stopped", "alt": "stopped"});
    }
    fs::read_to_string(status_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(
            || json!({"text": "…", "tooltip": "stehauf startet", "class": "idle", "alt": "idle"}),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Phase;

    #[test]
    fn waybar_payload() {
        let v = waybar_json(&Status {
            phase: Phase::Stand,
            remaining: 125.0,
        });
        assert_eq!(v["text"], "Stehen 02:05");
        assert_eq!(v["class"], "stand");
        let v = waybar_json(&Status {
            phase: Phase::Idle,
            remaining: 0.0,
        });
        assert_eq!(v["text"], "Bereit");
    }
}
