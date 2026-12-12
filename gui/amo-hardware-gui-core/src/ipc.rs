//! Local IPC between the GTK application and the GNOME Shell extension.
//!
//! A newline-delimited, key=value text protocol over a Unix domain socket in
//! `$XDG_RUNTIME_DIR`. It carries only aggregate numbers for the panel; no
//! hardware document is serialized and no JSON is involved.

use crate::settings::WindowMode;
use amo_hardware::models::telemetry::Snapshot;
use std::path::{Path, PathBuf};

/// Protocol version exchanged in the handshake.
pub const PROTOCOL_VERSION: u32 = 1;
/// Socket file name inside the runtime directory.
pub const SOCKET_FILE: &str = "amo-hardware-gui.sock";

/// Socket path for a runtime directory (usually `$XDG_RUNTIME_DIR`).
pub fn socket_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join(SOCKET_FILE)
}

/// Handshake line sent by the server on connect.
pub fn hello_line() -> String {
    format!("HELLO {PROTOCOL_VERSION}")
}

/// Commands accepted from the Shell extension or other clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientCommand {
    /// Show the dashboard window.
    Show,
    /// Hide the dashboard window.
    Hide,
    /// Toggle visibility.
    Toggle,
    /// Stop the application.
    Quit,
    /// Start receiving telemetry lines (default after connect).
    Subscribe,
    /// Liveness check.
    Ping,
    /// Switch presentation mode.
    SetMode(WindowMode),
    /// Pin (lock) the widget layout.
    SetPinned(bool),
    /// Enable click-through.
    SetClickThrough(bool),
}

impl ClientCommand {
    /// Encode as one protocol line (without the trailing newline).
    pub fn encode(&self) -> String {
        match self {
            ClientCommand::Show => "CMD show".into(),
            ClientCommand::Hide => "CMD hide".into(),
            ClientCommand::Toggle => "CMD toggle".into(),
            ClientCommand::Quit => "CMD quit".into(),
            ClientCommand::Subscribe => "CMD subscribe".into(),
            ClientCommand::Ping => "CMD ping".into(),
            ClientCommand::SetMode(mode) => format!(
                "CMD mode {}",
                match mode {
                    WindowMode::Normal => "normal",
                    WindowMode::FloatingWidget => "floating",
                    WindowMode::CompactPanel => "compact",
                }
            ),
            ClientCommand::SetPinned(pinned) => format!("CMD pin {}", u8::from(*pinned)),
            ClientCommand::SetClickThrough(enabled) => {
                format!("CMD clickthrough {}", u8::from(*enabled))
            }
        }
    }

    /// Parse one protocol line.
    pub fn parse(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace();
        if parts.next()? != "CMD" {
            return None;
        }
        let command = parts.next()?;
        match command {
            "show" => Some(ClientCommand::Show),
            "hide" => Some(ClientCommand::Hide),
            "toggle" => Some(ClientCommand::Toggle),
            "quit" => Some(ClientCommand::Quit),
            "subscribe" => Some(ClientCommand::Subscribe),
            "ping" => Some(ClientCommand::Ping),
            "mode" => match parts.next()? {
                "normal" => Some(ClientCommand::SetMode(WindowMode::Normal)),
                "floating" => Some(ClientCommand::SetMode(WindowMode::FloatingWidget)),
                "compact" => Some(ClientCommand::SetMode(WindowMode::CompactPanel)),
                _ => None,
            },
            "pin" => match parts.next()? {
                "0" => Some(ClientCommand::SetPinned(false)),
                "1" => Some(ClientCommand::SetPinned(true)),
                _ => None,
            },
            "clickthrough" => match parts.next()? {
                "0" => Some(ClientCommand::SetClickThrough(false)),
                "1" => Some(ClientCommand::SetClickThrough(true)),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Aggregate telemetry sent to panel clients.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetryLine {
    /// Sampling time (Unix ms).
    pub timestamp_ms: u64,
    /// CPU usage (%).
    pub cpu: Option<f64>,
    /// Memory used (%).
    pub memory: Option<f64>,
    /// Highest GPU utilization (%).
    pub gpu: Option<f64>,
    /// Highest temperature (°C).
    pub temperature: Option<f64>,
    /// Total download rate (bytes/s).
    pub net_rx: Option<f64>,
    /// Total upload rate (bytes/s).
    pub net_tx: Option<f64>,
}

impl TelemetryLine {
    /// Build from an engine snapshot, using only values that are available.
    pub fn from_snapshot(snapshot: &Snapshot) -> Self {
        let cpu = snapshot.cpu.usage.value;
        let memory = match (snapshot.memory.used.value, snapshot.memory.total.value) {
            (Some(used), Some(total)) if total > 0 => Some(used as f64 / total as f64 * 100.0),
            _ => None,
        };
        let gpu = snapshot
            .gpus
            .iter()
            .filter_map(|g| g.utilization.value)
            .reduce(f64::max);
        let mut temps: Vec<f64> = Vec::new();
        temps.extend(snapshot.cpu.package_temperature.value);
        temps.extend(snapshot.gpus.iter().filter_map(|g| g.temperature.value));
        temps.extend(
            snapshot
                .sensors
                .iter()
                .filter(|s| s.kind == amo_hardware::models::sensors::SensorKind::Temperature)
                .filter_map(|s| s.value.value),
        );
        let temperature = temps.into_iter().reduce(f64::max);
        let net_rx = sum_available(snapshot.network.iter().map(|n| n.download_rate.value));
        let net_tx = sum_available(snapshot.network.iter().map(|n| n.upload_rate.value));
        TelemetryLine {
            timestamp_ms: snapshot.captured_at.unix_ms,
            cpu,
            memory,
            gpu,
            temperature,
            net_rx,
            net_tx,
        }
    }

    /// Encode as one protocol line (without trailing newline).
    pub fn encode(&self) -> String {
        let mut out = format!("T {}", self.timestamp_ms);
        let mut push = |key: &str, value: Option<f64>| {
            if let Some(v) = value.filter(|v| v.is_finite()) {
                out.push_str(&format!(" {key}={v:.2}"));
            }
        };
        push("cpu", self.cpu);
        push("mem", self.memory);
        push("gpu", self.gpu);
        push("temp", self.temperature);
        push("net_rx", self.net_rx);
        push("net_tx", self.net_tx);
        out
    }

    /// Parse one protocol line; unknown keys are ignored.
    pub fn parse(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace();
        if parts.next()? != "T" {
            return None;
        }
        let timestamp_ms = parts.next()?.parse().ok()?;
        let mut line = TelemetryLine {
            timestamp_ms,
            cpu: None,
            memory: None,
            gpu: None,
            temperature: None,
            net_rx: None,
            net_tx: None,
        };
        for pair in parts {
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            let Ok(value) = value.parse::<f64>() else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            match key {
                "cpu" => line.cpu = Some(value),
                "mem" => line.memory = Some(value),
                "gpu" => line.gpu = Some(value),
                "temp" => line.temperature = Some(value),
                "net_rx" => line.net_rx = Some(value),
                "net_tx" => line.net_tx = Some(value),
                _ => {}
            }
        }
        Some(line)
    }
}

fn sum_available(values: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    let collected: Vec<f64> = values.flatten().filter(|v| v.is_finite()).collect();
    if collected.is_empty() {
        None
    } else {
        Some(collected.iter().sum())
    }
}

/// A reply from the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerReply {
    /// Protocol greeting.
    Hello(u32),
    /// Command accepted.
    Ok(String),
    /// Command rejected.
    Err(String),
}

impl ServerReply {
    /// Encode as one line.
    pub fn encode(&self) -> String {
        match self {
            ServerReply::Hello(v) => format!("HELLO {v}"),
            ServerReply::Ok(cmd) => format!("OK {cmd}"),
            ServerReply::Err(reason) => format!("ERR {reason}"),
        }
    }

    /// Parse one line.
    pub fn parse(line: &str) -> Option<Self> {
        let (tag, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        match tag {
            "HELLO" => Some(ServerReply::Hello(rest.parse().ok()?)),
            "OK" => Some(ServerReply::Ok(rest.to_string())),
            "ERR" => Some(ServerReply::Err(rest.to_string())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::SnapshotBuilder;

    #[test]
    fn command_roundtrip() {
        for cmd in [
            ClientCommand::Show,
            ClientCommand::Hide,
            ClientCommand::Toggle,
            ClientCommand::Quit,
            ClientCommand::Subscribe,
            ClientCommand::Ping,
            ClientCommand::SetMode(WindowMode::FloatingWidget),
            ClientCommand::SetMode(WindowMode::CompactPanel),
            ClientCommand::SetPinned(true),
            ClientCommand::SetClickThrough(false),
        ] {
            assert_eq!(ClientCommand::parse(&cmd.encode()), Some(cmd));
        }
    }

    #[test]
    fn malformed_commands_are_rejected() {
        assert_eq!(ClientCommand::parse("show"), None);
        assert_eq!(ClientCommand::parse("CMD nope"), None);
        assert_eq!(ClientCommand::parse("CMD mode turbo"), None);
        assert_eq!(ClientCommand::parse("CMD pin maybe"), None);
        assert_eq!(ClientCommand::parse(""), None);
    }

    #[test]
    fn telemetry_roundtrip() {
        let line = TelemetryLine {
            timestamp_ms: 1_700_000_000_000,
            cpu: Some(12.5),
            memory: Some(44.0),
            gpu: None,
            temperature: Some(55.25),
            net_rx: Some(1024.0),
            net_tx: None,
        };
        let encoded = line.encode();
        assert!(encoded.starts_with("T 1700000000000"));
        assert!(!encoded.contains("gpu="));
        assert_eq!(TelemetryLine::parse(&encoded), Some(line));
    }

    #[test]
    fn telemetry_ignores_unknown_and_bad_fields() {
        let parsed = TelemetryLine::parse("T 42 cpu=10.0 bogus=1 xyz future=99").unwrap();
        assert_eq!(parsed.cpu, Some(10.0));
        assert_eq!(parsed.timestamp_ms, 42);
        assert_eq!(TelemetryLine::parse("T notanumber"), None);
        assert_eq!(TelemetryLine::parse("X 1 cpu=1"), None);
    }

    #[test]
    fn snapshot_conversion_keeps_only_available_values() {
        let snap = SnapshotBuilder::new()
            .cpu_usage(25.0)
            .memory(500, 1000)
            .gpu(40.0, 70.0)
            .cpu_temp(60.0)
            .build();
        let line = TelemetryLine::from_snapshot(&snap);
        assert_eq!(line.cpu, Some(25.0));
        assert_eq!(line.memory, Some(50.0));
        assert_eq!(line.gpu, Some(40.0));
        assert_eq!(line.temperature, Some(70.0));
        // No network entries: no fabricated zero.
        assert_eq!(line.net_rx, None);
    }

    #[test]
    fn replies_roundtrip() {
        for reply in [
            ServerReply::Hello(1),
            ServerReply::Ok("show".into()),
            ServerReply::Err("unknown command".into()),
        ] {
            assert_eq!(ServerReply::parse(&reply.encode()), Some(reply));
        }
        assert_eq!(ServerReply::parse("WHAT 1"), None);
    }

    #[test]
    fn socket_path_is_in_runtime_dir() {
        assert_eq!(
            socket_path(Path::new("/run/user/1000")),
            PathBuf::from("/run/user/1000/amo-hardware-gui.sock")
        );
        assert_eq!(hello_line(), "HELLO 1");
    }
}
