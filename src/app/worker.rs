//! The Bluetooth connection lives exclusively on this thread (including creation/drop).
//! Session numbers prevent old notifications and queued writes crossing a reconnect.
use crate::{
    protocol::{self, Command, Notification},
    transport::{self, Connection, Device},
};
use eframe::egui;
use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    time::Duration,
};

pub(super) enum Request {
    Find,
    Open(Device),
    Write(Command),
    #[cfg(target_os = "linux")]
    Alias(String),
}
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
    pub tx: Sender<(u64, Request)>,
    pub rx: Receiver<(u64, Event)>,
}

impl Worker {
    pub fn spawn(ctx: egui::Context) -> Self {
        let (tx, requests) = mpsc::channel::<(u64, Request)>();
        let (events, rx) = mpsc::channel();
        let emit = move |id, event| {
            let _ = events.send((id, event));
            ctx.request_repaint();
        };
        std::thread::spawn(move || {
            let mut active: Option<(Connection, Device)> = None;
            let mut generation = 0;
            loop {
                let request = if active.is_none() {
                    match requests.recv() {
                        Ok(r) => Some(r),
                        Err(_) => break,
                    }
                } else {
                    match requests.try_recv() {
                        Ok(r) => Some(r),
                        Err(TryRecvError::Disconnected) => break,
                        Err(TryRecvError::Empty) => None,
                    }
                };
                if let Some((id, req)) = request {
                    match req {
                        Request::Find | Request::Open(_) => {
                            active.take();
                            generation = id;
                            let dev = match req {
                                Request::Find => {
                                    emit(id, Event::Finding);
                                    match transport::discover() {
                                        Ok(mut list) if list.len() == 1 => list.pop().unwrap(),
                                        Ok(list) if list.is_empty() => {
                                            emit(id, Event::Offline("No paired Pulse 5 found. Pair your speaker in Bluetooth settings, then reconnect.".into()));
                                            continue;
                                        }
                                        Ok(list) => {
                                            emit(id, Event::Choose(list));
                                            continue;
                                        }
                                        Err(err) => {
                                            emit(id, Event::Offline(err));
                                            continue;
                                        }
                                    }
                                }
                                Request::Open(d) => d,
                                _ => unreachable!(),
                            };
                            emit(id, Event::Connecting(dev.name.clone()));
                            match Connection::connect(&dev.address) {
                                Ok(mut conn) => match write_cmd(&mut conn, Command::QueryBattery) {
                                    Ok(()) => {
                                        emit(id, Event::Online(dev.clone()));
                                        active = Some((conn, dev));
                                    }
                                    Err(err) => emit(id, Event::Offline(err)),
                                },
                                Err(err) => emit(id, Event::Offline(err)),
                            }
                        }
                        Request::Write(cmd) if id == generation => {
                            if let Some((conn, _)) = active.as_mut() {
                                match cmd.frames() {
                                    Err(reason) => emit(id, Event::Note(reason.into())),
                                    Ok(frames) => {
                                        if let Err(e) =
                                            frames.iter().try_for_each(|frame| conn.write(frame))
                                        {
                                            active.take();
                                            emit(id, Event::Offline(e));
                                        }
                                    }
                                }
                            }
                        }
                        #[cfg(target_os = "linux")]
                        Request::Alias(name) if id == generation => {
                            if let Some((_, dev)) = active.as_ref() {
                                if std::env::var_os("OPENPULSE_SSH_HOST")
                                    .is_some_and(|v| !v.is_empty())
                                {
                                    continue;
                                }
                                if let Err(e) = bluez_alias(&dev.address, &name) {
                                    emit(id,Event::Note(format!("Name saved in OpenPulse. System Bluetooth alias unchanged: {e}")));
                                }
                            }
                        }
                        _ => (),
                    }
                } else if let Some((conn, _)) = &mut active {
                    match conn.read(Duration::from_millis(32)) {
                        Ok(Some(bytes)) => {
                            if let Some(n) = protocol::decode_notification(&bytes) {
                                emit(generation, Event::State(n));
                            }
                        }
                        Ok(None) => (),
                        Err(err) => {
                            active.take();
                            emit(generation, Event::Offline(err));
                        }
                    }
                }
            }
        });
        Self { tx, rx }
    }
}
fn write_cmd(conn: &mut Connection, cmd: Command) -> Result<(), String> {
    for frame in cmd.frames()? {
        conn.write(&frame)?;
    }
    Ok(())
}
#[cfg(target_os = "linux")]
fn bluez_alias(address: &str, name: &str) -> Result<(), String> {
    // Avoid assuming hci0: dual adapters and USB dongles may be hci1, etc.
    use std::process::Command;
    let run = |args: &[&str]| -> Result<String, String> {
        let out = Command::new("busctl")
            .args(["--system", "--timeout=3s", "--no-pager"])
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
        }
    };
    let paths = run(&["--list", "tree", "org.bluez"])?;
    let suffix = format!("/dev_{}", address.replace(':', "_").to_ascii_uppercase());
    let path = paths
        .lines()
        .map(str::trim)
        .find(|p| p.starts_with("/org/bluez/") && p.ends_with(&suffix))
        .ok_or_else(|| "device path not found".to_owned())?;
    run(&[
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
