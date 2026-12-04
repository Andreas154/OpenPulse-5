//! Optional transport via an already trusted SSH host near the speaker. No
//! daemon, listener, remote shell input, host-key enrollment or credential UI.
use super::{address_bytes, native, Device, Direct};
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const LIMIT: usize = 16 * 1024;
const REPLY: u8 = 0x80;
const ERROR: u8 = 0xff;
const LIST: u8 = 1;
const CONNECT: u8 = 2;
const WRITE: u8 = 3;
const READ: u8 = 4;
const SLOW: Duration = Duration::from_secs(22);
const FAST: Duration = Duration::from_secs(8);
const HELP:&str="Check the SSH alias, existing trusted host key, noninteractive login, and that openpulse5 is on the remote PATH.";

pub(super) fn configured_host() -> Result<Option<String>, String> {
    match std::env::var("OPENPULSE_SSH_HOST"){
        Err(std::env::VarError::NotPresent)=>Ok(None),
        Ok(s) if s.is_empty()=>Ok(None),
        Ok(s) if valid_destination(&s)=>Ok(Some(s)),
        _=>Err("OPENPULSE_SSH_HOST must be an SSH config alias, hostname, or user@hostname (no options, spaces or shell characters).".into()),
    }
}

fn valid_destination(host: &str) -> bool {
    if host.is_empty() || host.len() > 255 {
        return false;
    }
    let mut parts = host.split('@');
    let one = parts.next().unwrap();
    let two = parts.next();
    fn token(v: &str) -> bool {
        v.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && v.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_'))
    }
    parts.next().is_none() && token(one) && two.is_none_or(token)
}

type Frame = (u8, Vec<u8>);
fn packet(mut output: impl Write, kind: u8, data: &[u8]) -> Result<(), String> {
    if data.len() > LIMIT {
        return Err("Bridge packet exceeds size limit".into());
    }
    let n = (data.len() as u16).to_be_bytes();
    output
        .write_all(&[b'O', b'P', 1, kind, n[0], n[1]])
        .and_then(|_| output.write_all(data))
        .and_then(|_| output.flush())
        .map_err(|e| format!("SSH bridge output: {e}"))
}
fn next(mut input: impl Read) -> Result<Option<Frame>, String> {
    let mut h = [0u8; 6];
    loop {
        match input.read(&mut h[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("SSH bridge input: {e}")),
        }
    }
    input
        .read_exact(&mut h[1..])
        .map_err(|e| format!("Incomplete bridge header: {e}"))?;
    if h[..3] != [b'O', b'P', 1] {
        return Err(
            "Not an OpenPulse bridge v1 stream. Check the remote version and shell startup output."
                .into(),
        );
    }
    let n = u16::from_be_bytes([h[4], h[5]]) as usize;
    if n > LIMIT {
        return Err("Bridge input exceeds size limit".into());
    }
    let mut data = vec![0; n];
    input
        .read_exact(&mut data)
        .map_err(|e| format!("Incomplete bridge message: {e}"))?;
    Ok(Some((h[3], data)))
}

struct Link {
    child: Child,
    input: ChildStdin,
    replies: Receiver<Result<Frame, String>>,
}
impl Link {
    fn open(host: &str) -> Result<Self, String> {
        if !valid_destination(host) {
            return Err("Invalid SSH destination".into());
        }
        let mut ssh = Command::new("ssh");
        ssh.args([
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            "ConnectTimeout=6",
            "-o",
            "ConnectionAttempts=1",
            "-o",
            "ServerAliveInterval=4",
            "-o",
            "ServerAliveCountMax=2",
            "-o",
            "ClearAllForwardings=yes",
            "-o",
            "ForwardAgent=no",
            "-o",
            "ForwardX11=no",
            "--",
            host,
            "openpulse5 --bridge-stdio",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            ssh.creation_flags(0x0800_0000); // CREATE_NO_WINDOW for Windows GUI.
        }
        let mut child = ssh
            .spawn()
            .map_err(|e| format!("Cannot start OpenSSH client: {e}. {HELP}"))?;
        let input = child.stdin.take().unwrap();
        let mut output = child.stdout.take().unwrap();
        // Drain stdout independently so the caller can bound waits on all OSes.
        let (tx, replies) = mpsc::sync_channel(2);
        let spawn = std::thread::Builder::new()
            .name("openpulse-ssh".into())
            .spawn(move || loop {
                match next(&mut output) {
                    Ok(Some(frame)) => {
                        if tx.send(Ok(frame)).is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        break;
                    }
                }
            });
        if let Err(e) = spawn {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Cannot start bridge reader: {e}"));
        }
        Ok(Self {
            child,
            input,
            replies,
        })
    }
    fn request(&mut self, kind: u8, data: &[u8], timeout: Duration) -> Result<Vec<u8>, String> {
        packet(&mut self.input, kind, data)?;
        let (tag, data) = self
            .replies
            .recv_timeout(timeout)
            .map_err(|e| format!("No reply from SSH bridge ({e}). {HELP}"))??;
        if tag == ERROR {
            return Err(String::from_utf8_lossy(&data).into_owned());
        }
        if tag != kind | REPLY {
            return Err("Unexpected SSH bridge reply".into());
        }
        Ok(data)
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(super) fn discover(host: &str) -> Result<Vec<Device>, String> {
    let mut link = Link::open(host)?;
    let raw = link.request(LIST, &[], SLOW)?;
    let list: Vec<Device> =
        serde_json::from_slice(&raw).map_err(|_| "Invalid device list from SSH bridge")?;
    if list.len() > 64
        || list
            .iter()
            .any(|d| address_bytes(&d.address).is_err() || d.name.len() > 512)
    {
        return Err("Invalid device details from SSH bridge".into());
    }
    Ok(list)
}

pub(super) struct Session(Link);
impl Session {
    pub(super) fn connect(host: &str, address: &str) -> Result<Self, String> {
        address_bytes(address)?;
        let mut link = Link::open(host)?;
        if !link.request(CONNECT, address.as_bytes(), SLOW)?.is_empty() {
            return Err("Invalid bridge connection reply".into());
        }
        Ok(Self(link))
    }
    pub(super) fn write(&mut self, v: &[u8]) -> Result<(), String> {
        if !self.0.request(WRITE, v, FAST)?.is_empty() {
            return Err("Invalid bridge write reply".into());
        }
        Ok(())
    }
    pub(super) fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        let ms = timeout.as_millis().min(1000) as u16;
        let v = self.0.request(READ, &ms.to_be_bytes(), FAST)?;
        if v.len() > 1024 {
            return Err("Oversize bridge notification".into());
        }
        Ok(if v.is_empty() { None } else { Some(v) })
    }
}

// Limit this helper to the operations the app itself implements. In particular,
// no arbitrary ATT requests, other handles, pairing, shell commands or files.
fn lighting_command(v: &[u8]) -> bool {
    match v {
        [0xaa, 0x13, 2, 0, 0x44]
        | [0xaa, 0x67, 1, 0..=1]
        | [0xaa, 0x8d, 1, 1..=3]
        | [0xaa, 0x90, 1, 1..=5 | 0xc1]
        | [0xaa, 0x91, 2, 1..=5, _]
        | [0xaa, 0x8a, 3, 20..=80, 0..=1, 0..=1] => true,
        [0xaa, 0x92, 1, 0xc2, 0xc1, 0, 0..=4, pixels @ ..] => pixels.len() == 447,
        [0xaa, 0x85, n, 1..=5, 1, count, tail @ ..] => {
            (1..=5).contains(count)
                && tail.len() == *count as usize + 4
                && *n as usize == v.len() - 3
        }
        _ => false,
    }
}

trait Peer {
    fn list(&mut self) -> Result<Vec<Device>, String>;
    fn connect(&mut self, addr: &str) -> Result<(), String>;
    fn write(&mut self, data: &[u8]) -> Result<(), String>;
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String>;
}
struct Local(Option<Direct>);
impl Peer for Local {
    fn list(&mut self) -> Result<Vec<Device>, String> {
        native::discover()
    }
    fn connect(&mut self, addr: &str) -> Result<(), String> {
        self.0 = None;
        self.0 = Some(Direct::connect(addr)?);
        Ok(())
    }
    fn write(&mut self, v: &[u8]) -> Result<(), String> {
        self.0
            .as_mut()
            .ok_or("Connect a paired Pulse 5 first")?
            .write(v)
    }
    fn read(&mut self, d: Duration) -> Result<Option<Vec<u8>>, String> {
        self.0
            .as_mut()
            .ok_or("Connect a paired Pulse 5 first")?
            .read(d)
    }
}

fn handle(peer: &mut impl Peer, kind: u8, v: &[u8]) -> Result<Vec<u8>, String> {
    match kind {
        LIST if v.is_empty() => {
            let list = peer.list()?;
            serde_json::to_vec(&list).map_err(|e| e.to_string())
        }
        CONNECT => {
            let addr = std::str::from_utf8(v).map_err(|_| "Invalid device address")?;
            address_bytes(addr)?;
            if !peer
                .list()?
                .iter()
                .any(|d| d.address.eq_ignore_ascii_case(addr))
            {
                return Err(
                    "Select a paired Pulse 5 from the remote host's Bluetooth devices".into(),
                );
            }
            peer.connect(addr)?;
            Ok(vec![])
        }
        WRITE if lighting_command(v) => {
            peer.write(v)?;
            Ok(vec![])
        }
        READ if v.len() == 2 => {
            let ms = u16::from_be_bytes([v[0], v[1]]);
            if ms > 1000 {
                return Err("Invalid bridge polling interval".into());
            }
            Ok(peer
                .read(Duration::from_millis(ms as u64))?
                .unwrap_or_default())
        }
        _ => Err("Invalid or unsupported OpenPulse bridge request".into()),
    }
}
fn serve(mut input: impl Read, mut out: impl Write, mut peer: impl Peer) -> Result<(), String> {
    while let Some((kind, value)) = next(&mut input)? {
        match handle(&mut peer, kind, &value) {
            Ok(reply) => packet(&mut out, kind | REPLY, &reply)?,
            Err(e) => packet(&mut out, ERROR, e.as_bytes())?,
        }
    }
    Ok(())
}
/// Headless helper: an SSH client supplies stdio; no port is opened.
pub fn bridge_stdio() -> Result<(), String> {
    serve(io::stdin().lock(), io::stdout().lock(), Local(None))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ssh_destinations_are_not_options_or_shell() {
        for d in ["desk", "andreas@desk", "192.168.3.2", "jbl-box.local"] {
            assert!(valid_destination(d));
        }
        for d in [
            "",
            "-oProxyCommand=foo",
            "@desk",
            "a@@b",
            "a@-b",
            "foo;id",
            "a b",
            "a/b",
            "a:%n",
            "user@",
        ] {
            assert!(!valid_destination(d));
        }
    }
    #[test]
    fn malformed_streams_are_bounded() {
        for data in [
            &b"OP"[..],
            &b"OP\x01\x03\xff\xff"[..],
            &b"OP\x01\x03\x00\x02A"[..],
            &b"nope!!"[..],
        ] {
            assert!(next(data).is_err());
        }
        assert!(next(&b""[..]).unwrap().is_none());
    }
    #[derive(Default)]
    struct Mock {
        connected: bool,
    }
    impl Peer for Mock {
        fn list(&mut self) -> Result<Vec<Device>, String> {
            Ok(vec![Device {
                address: "01:02:03:04:05:06".into(),
                name: "JBL Pulse 5".into(),
            }])
        }
        fn connect(&mut self, _: &str) -> Result<(), String> {
            self.connected = true;
            Ok(())
        }
        fn write(&mut self, v: &[u8]) -> Result<(), String> {
            assert!(self.connected);
            assert_eq!(v, [0xaa, 0x13, 2, 0, 0x44]);
            Ok(())
        }
        fn read(&mut self, _: Duration) -> Result<Option<Vec<u8>>, String> {
            Ok(Some(vec![0xaa, 0x12, 3, 0, 0x44, 80]))
        }
    }
    #[test]
    fn bridge_accepts_all_client_operations() {
        use crate::protocol::{Command, THEMES};
        let mut commands = vec![
            Command::QueryBattery,
            Command::RestoreWeather,
            Command::FeedbackTone(true),
            Command::FeedbackTone(false),
            Command::Zones {
                brightness: 48,
                body: true,
                bottom: false,
            },
            Command::Tempo(2),
            Command::Ambient {
                enabled: true,
                restore_theme: 1,
            },
            Command::Ambient {
                enabled: false,
                restore_theme: 1,
            },
        ];
        for t in THEMES {
            commands.push(Command::Theme(t.id));
            commands.push(Command::Color {
                theme: t.id,
                rgb: [123, 45, 67],
                color_loop: false,
            });
            for &(_, pattern) in t.patterns {
                commands.push(Command::Subpattern {
                    theme: t.id,
                    pattern,
                });
                if t.id == crate::protocol::CANVAS {
                    commands.push(Command::CanvasSolid {
                        pattern,
                        rgb: [1, 2, 3],
                    });
                }
            }
        }
        for command in commands {
            for frame in command.frames().unwrap() {
                assert!(lighting_command(&frame), "{command:?} rejected by bridge");
            }
        }
    }

    #[test]
    fn stdio_round_trip_no_radio_or_daemon() {
        let mut input = vec![];
        for (c, v) in [
            (LIST, &b""[..]),
            (CONNECT, &b"FF:FF:FF:FF:FF:FF"[..]),
            (CONNECT, &b"01:02:03:04:05:06"[..]),
            (WRITE, &[0xaa, 0x13, 2, 0, 0x44][..]),
            (READ, &[0, 25][..]),
            (WRITE, &[0xaa, 0xf0, 0][..]),
        ] {
            packet(&mut input, c, v).unwrap();
        }
        let mut out = vec![];
        serve(&input[..], &mut out, Mock::default()).unwrap();
        let mut r = &out[..];
        assert_eq!(next(&mut r).unwrap().unwrap().0, LIST | REPLY);
        assert_eq!(next(&mut r).unwrap().unwrap().0, ERROR);
        assert_eq!(next(&mut r).unwrap().unwrap(), (CONNECT | REPLY, vec![]));
        assert_eq!(next(&mut r).unwrap().unwrap(), (WRITE | REPLY, vec![]));
        assert_eq!(
            next(&mut r).unwrap().unwrap(),
            (READ | REPLY, vec![0xaa, 0x12, 3, 0, 0x44, 80])
        );
        assert_eq!(next(&mut r).unwrap().unwrap().0, ERROR);
        assert!(next(&mut r).unwrap().is_none());
    }
}
