//! Background telemetry worker.
//!
//! Hardware collection runs on its own thread using the `amo-hardware` engine
//! and is delivered to the GTK main thread through a channel. The GTK thread
//! never blocks on hardware I/O.

use amo_hardware::access::AccessPolicy;
use amo_hardware::exec::ExternalTools;
use amo_hardware::models::inventory::Inventory;
use amo_hardware::models::telemetry::Snapshot;
use amo_hardware::HardwareEngine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Message sent from the worker to the UI.
#[derive(Debug)]
pub enum TelemetryUpdate {
    /// Static inventory (sent once, and after a refresh request).
    Inventory(Box<Inventory>),
    /// Live telemetry sample.
    Snapshot(Box<Snapshot>),
    /// Non-fatal worker error.
    Error(String),
}

/// Worker configuration.
#[derive(Debug, Clone)]
pub struct TelemetryConfig {
    /// Sampling interval.
    pub interval: Duration,
    /// Read access policy.
    pub access: AccessPolicy,
    /// External read-only tools.
    pub external_tools: ExternalTools,
    /// Optional network probe.
    pub network_probe: Option<amo_hardware::collectors::network::NetworkProbeConfig>,
}

impl TelemetryConfig {
    /// Defaults: 1 s interval, normal access, no external tools.
    pub fn new(interval: Duration) -> Self {
        TelemetryConfig {
            interval: interval.max(Duration::from_millis(100)),
            access: AccessPolicy::normal(),
            external_tools: ExternalTools::disabled(),
            network_probe: None,
        }
    }
}

/// Handle to the running worker.
pub struct TelemetryWorker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl TelemetryWorker {
    /// Start collecting in the background.
    pub fn spawn(config: TelemetryConfig, sender: Sender<TelemetryUpdate>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("amo-hardware-telemetry".into())
            .spawn(move || run(config, sender, worker_stop))
            .ok();
        TelemetryWorker { stop, handle }
    }

    /// Ask the worker to stop and join it.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for TelemetryWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(config: TelemetryConfig, sender: Sender<TelemetryUpdate>, stop: Arc<AtomicBool>) {
    let engine = HardwareEngine::builder()
        .access_policy(config.access)
        .external_tools(config.external_tools)
        .network_probe(config.network_probe)
        .build();
    match engine.discover() {
        Ok(inventory) => {
            if sender
                .send(TelemetryUpdate::Inventory(Box::new(inventory)))
                .is_err()
            {
                return;
            }
        }
        Err(e) => {
            let _ = sender.send(TelemetryUpdate::Error(e.to_string()));
        }
    }
    while !stop.load(Ordering::Relaxed) {
        match engine.collect() {
            Ok(snapshot) => {
                if sender
                    .send(TelemetryUpdate::Snapshot(Box::new(snapshot)))
                    .is_err()
                {
                    break;
                }
            }
            Err(e) => {
                if sender.send(TelemetryUpdate::Error(e.to_string())).is_err() {
                    break;
                }
            }
        }
        let deadline = Instant::now() + config.interval;
        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            thread::sleep((deadline - now).min(Duration::from_millis(50)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_is_clamped() {
        assert_eq!(
            TelemetryConfig::new(Duration::ZERO).interval,
            Duration::from_millis(100)
        );
    }

    #[test]
    fn worker_sends_inventory_and_snapshot() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut worker =
            TelemetryWorker::spawn(TelemetryConfig::new(Duration::from_millis(100)), tx);
        let mut saw_inventory = false;
        let mut saw_snapshot = false;
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline && !(saw_inventory && saw_snapshot) {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(TelemetryUpdate::Inventory(_)) => saw_inventory = true,
                Ok(TelemetryUpdate::Snapshot(_)) => saw_snapshot = true,
                Ok(TelemetryUpdate::Error(_)) => {}
                Err(_) => break,
            }
        }
        worker.stop();
        assert!(saw_inventory, "worker must deliver the inventory");
        assert!(saw_snapshot, "worker must deliver at least one snapshot");
    }
}
