//! Bridge between the legacy GTK layout and the Rust protocol/transport.
//! GTK owns all presentation state. The I/O thread owns the connection, including
//! construction and drop, so no UI callback ever blocks on Bluetooth.
use crate::{
    protocol::{self, Command, Notification},
    transport::{self, Connection},
};
use std::{
    cell::Cell,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
        Arc,
    },
    time::Duration,
};

pub(super) use crate::transport::Device;

#[derive(Debug)]
enum Request {
    Find,
    Open(Device),
    Write(Command),
    #[cfg(target_os = "linux")]
    Alias(String),
}

#[derive(Debug)]
pub(super) enum Event {
    Finding,
    Choose(Vec<Device>),
    Connecting(String),
    Online(Device),
    Offline(String),
    State(Notification),
    Note(String),
}

pub(super) struct Worker {
    tx: Sender<(u64, Request)>,
    rx: Receiver<(u64, Event)>,
    generation: Arc<AtomicU64>,
    online: Cell<bool>,
    stopped: Cell<bool>,
}

const WORKER_STOPPED: &str = "Bluetooth worker stopped. Relaunch OpenPulse5 to retry.";

impl Worker {
    pub fn spawn() -> Self {
        let (tx, requests) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        let generation = Arc::new(AtomicU64::new(0));
        let current = Arc::clone(&generation);
        // If spawning fails, the receiver observes the dropped sender and
        // displays an Offline state rather than a hung "Connecting..." label.
        let _ = std::thread::Builder::new()
            .name("openpulse-bluetooth".into())
            .spawn(move || run(requests, events, &current));
        Self {
            tx,
            rx,
            generation,
            online: Cell::new(false),
            stopped: Cell::new(false),
        }
    }

    pub fn find(&self) {
        self.change_connection(Request::Find);
    }

    pub fn open(&self, device: Device) {
        self.change_connection(Request::Open(device));
    }

    fn change_connection(&self, req: Request) {
        self.online.set(false);
        let id = self
            .generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        let _ = self.tx.send((id, req));
    }

    pub fn write(&self, command: Command) -> bool {
        self.online.get()
            && self
                .tx
                .send((
                    self.generation.load(Ordering::Acquire),
                    Request::Write(command),
                ))
                .is_ok()
    }

    /// The caller always saves the app display name. Only a connected local
    /// BlueZ device supports the additional system alias update.
    pub fn rename(&self, name: &str) -> bool {
        #[cfg(target_os = "linux")]
        {
            let name = name.trim();
            self.online.get()
                && !std::env::var_os("OPENPULSE_SSH_HOST").is_some_and(|s| !s.is_empty())
                && !name.is_empty()
                && name.len() <= 248
                && !name.chars().any(char::is_control)
                && self
                    .tx
                    .send((
                        self.generation.load(Ordering::Acquire),
                        Request::Alias(name.to_owned()),
                    ))
                    .is_ok()
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = name;
            false
        }
    }

    /// Called by a short GLib timer on the UI thread, not by the I/O thread.
    pub fn drain(&self) -> Vec<Event> {
        let generation = self.generation.load(Ordering::Acquire);
        let mut batch = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok((id, event)) if id == generation => {
                    match &event {
                        Event::Online(_) => self.online.set(true),
                        Event::Finding
                        | Event::Choose(_)
                        | Event::Connecting(_)
                        | Event::Offline(_) => self.online.set(false),
                        // A disconnected or pending session must not change
                        // the current battery/light widgets.
                        Event::State(_) if !self.online.get() => continue,
                        _ => (),
                    }
                    batch.push(event);
                }
                Ok(_) => (),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.online.set(false);
                    if !self.stopped.replace(true) {
                        batch.push(Event::Offline(WORKER_STOPPED.into()));
                    }
                    break;
                }
            }
        }
        batch
    }
}

fn run(requests: Receiver<(u64, Request)>, events: Sender<(u64, Event)>, current: &AtomicU64) {
    let selected = |id| current.load(Ordering::Acquire) == id;
    let emit = |id, event| {
        if selected(id) {
            let _ = events.send((id, event));
        }
    };
    let mut active: Option<(u64, Connection, Device)> = None;
    loop {
        if active.as_ref().is_some_and(|(id, _, _)| !selected(*id)) {
            active.take();
        }
        let request = if active.is_none() {
            match requests.recv() {
                Ok(value) => Some(value),
                Err(_) => break,
            }
        } else {
            match requests.try_recv() {
                Ok(value) => Some(value),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => break,
            }
        };
        match request {
            Some((id, _)) if !selected(id) => continue,
            Some((id, req @ (Request::Find | Request::Open(_)))) => {
                drop(active.take());
                let device = match req {
                    Request::Find => {
                        emit(id, Event::Finding);
                        match transport::discover() {
                            Ok(mut devices) if devices.len() == 1 => devices.remove(0),
                            Ok(devices) if devices.is_empty() => {
                                emit(id, Event::Offline("No paired Pulse 5 found. Pair it in your system Bluetooth settings.".into()));
                                continue;
                            }
                            Ok(devices) => {
                                emit(id, Event::Choose(devices));
                                continue;
                            }
                            Err(e) => {
                                emit(id, Event::Offline(e));
                                continue;
                            }
                        }
                    }
                    Request::Open(d) => d,
                    _ => unreachable!(),
                };
                if !selected(id) {
                    continue;
                }
                emit(id, Event::Connecting(device.address.clone()));
                match Connection::connect(&device.address) {
                    Ok(mut conn) if selected(id) => match send(&mut conn, Command::QueryBattery) {
                        Ok(()) => {
                            emit(id, Event::Online(device.clone()));
                            active = Some((id, conn, device));
                        }
                        Err(e) => emit(id, Event::Offline(e)),
                    },
                    Ok(_) => (), // a newer reconnect replaced the request
                    Err(e) => emit(id, Event::Offline(e)),
                }
            }
            Some((id, Request::Write(command))) => {
                if let Some((_, conn, _)) = active.as_mut() {
                    match command.frames() {
                        Ok(frames) => {
                            // A command may have multiple ordered writes. Do
                            // not apply later frames after a new session starts.
                            for frame in frames.iter().take_while(|_| selected(id)) {
                                if let Err(e) = conn.write(frame) {
                                    active.take();
                                    emit(id, Event::Offline(e));
                                    break;
                                }
                            }
                        }
                        Err(e) => emit(id, Event::Note(e.into())),
                    }
                }
            }
            #[cfg(target_os = "linux")]
            Some((id, Request::Alias(name))) => {
                if let Some((_, _, device)) = &active {
                    if let Err(e) = bluez_alias(&device.address, &name) {
                        emit(
                            id,
                            Event::Note(format!(
                                "Name saved in OpenPulse5; Bluetooth alias unchanged: {e}"
                            )),
                        );
                    }
                }
            }
            None => {
                if let Some((id, conn, _)) = &mut active {
                    let id = *id;
                    match conn.read(Duration::from_millis(32)) {
                        Ok(Some(bytes)) => {
                            if let Some(state) = protocol::decode_notification(&bytes) {
                                emit(id, Event::State(state));
                            }
                        }
                        Ok(None) => (),
                        Err(e) => {
                            active.take();
                            emit(id, Event::Offline(e));
                        }
                    }
                }
            }
        }
    }
}

fn send(conn: &mut Connection, command: Command) -> Result<(), String> {
    for frame in command.frames()? {
        conn.write(&frame)?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn bluez_alias(address: &str, name: &str) -> Result<(), String> {
    use std::process::Command;
    // Use the active device's address, not a hard-coded hci0, and do not
    // invoke a shell (the alias is data). Only change a unique paired object.
    let bus = |args: &[&str]| -> Result<Vec<u8>, String> {
        let out = Command::new("busctl")
            .args(["--system", "--timeout=3s", "--no-pager", "--"])
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
        }
    };
    let raw = Command::new("busctl")
        .args([
            "--system",
            "--timeout=3s",
            "--no-pager",
            "--json=short",
            "call",
            "org.bluez",
            "/",
            "org.freedesktop.DBus.ObjectManager",
            "GetManagedObjects",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !raw.status.success() {
        return Err(String::from_utf8_lossy(&raw.stderr).trim().to_owned());
    }
    let tree: serde_json::Value = serde_json::from_slice(&raw.stdout).map_err(|e| e.to_string())?;
    let path = select_alias_target(&tree, address)?;
    bus(&[
        "set-property",
        "org.bluez",
        path,
        "org.bluez.Device1",
        "Alias",
        "s",
        name,
    ])
    .map(|_| ())
}

#[cfg(target_os = "linux")]
fn select_alias_target<'a>(tree: &'a serde_json::Value, address: &str) -> Result<&'a str, String> {
    let devices = tree
        .pointer("/data/0")
        .and_then(|v| v.as_object())
        .ok_or("Malformed BlueZ device list")?;
    let mut paired = devices.iter().filter_map(|(path, entry)| {
        let props = entry.get("org.bluez.Device1")?;
        let addr = props.pointer("/Address/data")?.as_str()?;
        (path.starts_with("/org/bluez/hci")
            && addr.eq_ignore_ascii_case(address)
            && props.pointer("/Paired/data")?.as_bool()?)
        .then(|| {
            (
                path.as_str(),
                props
                    .pointer("/Connected/data")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            )
        })
    });
    let first = paired
        .next()
        .ok_or("Paired device path no longer available")?;
    let mut all = vec![first];
    all.extend(paired);
    if all.len() == 1 {
        return Ok(first.0);
    }
    let mut connected = all.into_iter().filter(|(_, online)| *online);
    match (connected.next(), connected.next()) {
        (Some((path, _)), None) => Ok(path),
        _ => Err("Speaker address is present on multiple Bluetooth adapters".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type Fixture = (Worker, Receiver<(u64, Request)>, Sender<(u64, Event)>);

    fn channel_worker() -> Fixture {
        let (tx, requests) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        let worker = Worker {
            tx,
            rx,
            generation: Arc::new(AtomicU64::new(0)),
            online: Cell::new(false),
            stopped: Cell::new(false),
        };
        (worker, requests, events)
    }
    fn device() -> Device {
        Device {
            address: "01:02:03:04:05:06".into(),
            name: "JBL Pulse 5".into(),
        }
    }
    #[test]
    fn reconnect_drops_old_status_battery_and_actions_while_pending() {
        let (worker, requests, events) = channel_worker();
        assert!(!worker.write(Command::QueryBattery));
        worker.find();
        let (old, Request::Find) = requests.recv().unwrap() else {
            panic!("find request")
        };
        // Go through the UI's multi-device selection path as well as reconnect.
        events.send((old, Event::Choose(vec![device()]))).unwrap();
        assert!(matches!(worker.drain().as_slice(), [Event::Choose(found)] if found.len() == 1));
        worker.open(device());
        let (fresh, Request::Open(_)) = requests.recv().unwrap() else {
            panic!("open request")
        };
        assert_ne!(old, fresh);
        events.send((old, Event::Online(device()))).unwrap();
        events
            .send((old, Event::State(Notification::Battery(5))))
            .unwrap();
        events
            .send((fresh, Event::State(Notification::Battery(8))))
            .unwrap();
        assert!(worker.drain().is_empty());
        assert!(!worker.write(Command::QueryBattery));
        events.send((fresh, Event::Online(device()))).unwrap();
        events
            .send((fresh, Event::State(Notification::Battery(74))))
            .unwrap();
        assert!(matches!(
            worker.drain().as_slice(),
            [Event::Online(_), Event::State(Notification::Battery(74))]
        ));
        assert!(worker.write(Command::QueryBattery));
        assert!(
            matches!(requests.recv().unwrap(), (id,Request::Write(Command::QueryBattery)) if id==fresh)
        );
        worker.find();
        assert!(!worker.write(Command::QueryBattery));
    }

    #[test]
    fn thread_shutdown_is_reported_once_and_disables_writes() {
        let (worker, _, events) = channel_worker();
        drop(events);
        assert!(
            matches!(worker.drain().as_slice(), [Event::Offline(message)] if message==WORKER_STOPPED)
        );
        assert!(worker.drain().is_empty());
        assert!(!worker.write(Command::QueryBattery));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn renames_only_a_paired_and_unambiguous_bluez_object() {
        let tree = serde_json::json!({"data":[{
            "/org/bluez/hci4/dev_01_02_03_04_05_06":{"org.bluez.Device1":{
                "Address":{"data":"01:02:03:04:05:06"},
                "Paired":{"data":true},
                "Connected":{"data":true}
            }},
            "/org/bluez/hci3/dev_01_02_03_04_05_06":{"org.bluez.Device1":{
                "Address":{"data":"01:02:03:04:05:06"},
                "Paired":{"data":true},
                "Connected":{"data":false}
            }}
        }]});
        assert!(select_alias_target(&tree, "01:02:03:04:05:06")
            .unwrap()
            .contains("/hci4/"));
        assert!(select_alias_target(&tree, "01:02:03:04:05:07").is_err());
    }
}
