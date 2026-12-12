//! Unix-socket IPC server for the GNOME Shell extension.
//!
//! The protocol is the line-based key=value format from
//! [`amo_hardware_gui_core::ipc`]. The server runs outside the GTK main thread,
//! forwards commands through a channel and broadcasts the latest aggregate
//! telemetry line to subscribed clients.

use amo_hardware_gui_core::ipc::{hello_line, ClientCommand, ServerReply, TelemetryLine};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Shared latest telemetry line (written by the UI thread).
pub type SharedTelemetry = Arc<Mutex<Option<TelemetryLine>>>;

/// Handle to the IPC server.
pub struct IpcServer {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl IpcServer {
    /// Start listening on `path`.
    pub fn spawn(
        path: PathBuf,
        commands: Sender<ClientCommand>,
        telemetry: SharedTelemetry,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let server_stop = Arc::clone(&stop);
        let handle = thread::Builder::new()
            .name("amo-hardware-ipc".into())
            .spawn(move || serve(path, commands, telemetry, server_stop))
            .ok();
        IpcServer { stop, handle }
    }

    /// Stop the server and join its thread.
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn serve(
    path: PathBuf,
    commands: Sender<ClientCommand>,
    telemetry: SharedTelemetry,
    stop: Arc<AtomicBool>,
) {
    // Remove a stale socket, but never a live one.
    if path.exists() {
        match UnixStream::connect(&path) {
            Ok(_) => return, // another instance is running
            Err(_) => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(listener) = UnixListener::bind(&path) else {
        return;
    };
    let _ = listener.set_nonblocking(true);
    let clients = Arc::new(AtomicUsize::new(0));
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                if clients.load(Ordering::Relaxed) >= 8 {
                    continue;
                }
                clients.fetch_add(1, Ordering::Relaxed);
                let commands = commands.clone();
                let telemetry = Arc::clone(&telemetry);
                let stop = Arc::clone(&stop);
                let clients = Arc::clone(&clients);
                let _ = thread::Builder::new()
                    .name("amo-hardware-ipc-client".into())
                    .spawn(move || {
                        handle_client(stream, commands, telemetry, stop);
                        clients.fetch_sub(1, Ordering::Relaxed);
                    });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(250));
            }
        }
    }
    let _ = std::fs::remove_file(&path);
}

fn handle_client(
    stream: UnixStream,
    commands: Sender<ClientCommand>,
    telemetry: SharedTelemetry,
    stop: Arc<AtomicBool>,
) {
    let Ok(writer_stream) = stream.try_clone() else {
        return;
    };
    let mut writer = writer_stream;
    let reader_stream = stream;
    let _ = reader_stream.set_read_timeout(Some(Duration::from_millis(200)));
    if writeln!(writer, "{}", hello_line()).is_err() {
        return;
    }
    let mut reader = BufReader::new(reader_stream);
    let mut subscribed = true;
    let mut last_send = Instant::now() - Duration::from_secs(2);
    let mut line = String::new();
    while !stop.load(Ordering::Relaxed) {
        if subscribed && last_send.elapsed() >= Duration::from_millis(500) {
            let payload = telemetry.lock().map(|t| *t).unwrap_or(None);
            if let Some(payload) = payload {
                if writeln!(writer, "{}", payload.encode()).is_err() {
                    break;
                }
            }
            last_send = Instant::now();
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let Some(command) = ClientCommand::parse(line.trim()) else {
                    let _ = writeln!(
                        writer,
                        "{}",
                        ServerReply::Err("unknown command".into()).encode()
                    );
                    continue;
                };
                if command == ClientCommand::Subscribe {
                    subscribed = true;
                    let _ = writeln!(writer, "{}", ServerReply::Ok("subscribe".into()).encode());
                    continue;
                }
                let reply = if commands.send(command).is_ok() {
                    ServerReply::Ok(format!("{command:?}"))
                } else {
                    ServerReply::Err("command channel closed".into())
                };
                let _ = writeln!(writer, "{}", reply.encode());
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue
            }
            Err(_) => break,
        }
    }
}
