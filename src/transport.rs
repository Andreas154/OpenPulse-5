//! Transport for the paired Pulse 5. All I/O runs on the caller's worker thread.
//! The speaker's documented capture uses ATT over *classic* L2CAP, not BLE.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

mod bridge;
#[cfg(target_os = "linux")]
#[path = "transport/linux.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "transport/macos.rs"]
mod native;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[path = "transport/unsupported.rs"]
mod native;
pub use bridge::bridge_stdio;

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Device {
    pub address: String,
    pub name: String,
}

fn address_bytes(address: &str) -> Result<[u8; 6], String> {
    let invalid = || "Invalid Bluetooth address (expected 01:23:45:67:89:AB)".to_owned();
    let mut fields = address.split(':');
    let mut out = [0; 6];
    for byte in &mut out {
        let field = fields.next().ok_or_else(invalid)?;
        if field.len() != 2 || !field.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return Err(invalid());
        }
        *byte = u8::from_str_radix(field, 16).map_err(|_| invalid())?;
    }
    if fields.next().is_some() {
        return Err(invalid());
    }
    Ok(out)
}

#[cfg(any(test, target_os = "macos", target_os = "linux"))]
fn is_pulse(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("pulse 5") || name.contains("pulse5")
}

pub fn discover() -> Result<Vec<Device>, String> {
    match bridge::configured_host()? {
        Some(host) => bridge::discover(&host),
        None => native::discover(),
    }
}

enum Route {
    Direct(Direct),
    Ssh(bridge::Session),
}

pub struct Connection(Route);
impl Connection {
    pub fn connect(address: &str) -> Result<Self, String> {
        address_bytes(address)?;
        Ok(Self(match bridge::configured_host()? {
            Some(host) => Route::Ssh(bridge::Session::connect(&host, address)?),
            None => Route::Direct(Direct::connect(address)?),
        }))
    }
    /// Write a JBL characteristic value, not an ATT or L2CAP frame.
    pub fn write(&mut self, value: &[u8]) -> Result<(), String> {
        check_value(value)?;
        match &mut self.0 {
            Route::Direct(d) => d.write(value),
            Route::Ssh(s) => s.write(value),
        }
    }
    /// Read one characteristic notification; timeout is not a disconnect.
    pub fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        match &mut self.0 {
            Route::Direct(d) => d.read(timeout),
            Route::Ssh(s) => s.read(timeout),
        }
    }
}

// BlueZ, IOBluetooth and the capture use little-endian ATT handles.
// No automatic pairing, scanning unpaired devices, or unrelated characteristics.
const SUBSCRIBE: &[u8] = &[0x12, 0x14, 0x02, 0x01, 0x00];
const NOTIFY: &[u8] = &[0x1b, 0x12, 0x02];
const WRITE: &[u8] = &[0x52, 0x22, 0x02];

fn check_value(value: &[u8]) -> Result<(), String> {
    if !(3..=512).contains(&value.len()) || value.first() != Some(&0xaa) {
        return Err("Invalid Pulse 5 lighting command".into());
    }
    Ok(())
}

trait Channel: Sized {
    fn open(address: &str) -> Result<Self, String>;
    fn send(&mut self, packet: &[u8]) -> Result<(), String>;
    fn recv(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String>;
}

struct Direct<C: Channel = native::Socket> {
    socket: C,
    pending: VecDeque<Vec<u8>>,
}
impl<C: Channel> Direct<C> {
    fn connect(address: &str) -> Result<Self, String> {
        address_bytes(address)?;
        Self::subscribe(C::open(address)?)
    }
    fn subscribe(mut socket: C) -> Result<Self, String> {
        socket.send(SUBSCRIBE)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut pending = VecDeque::new();
        while Instant::now() < deadline {
            let Some(frame) = socket.recv(deadline.saturating_duration_since(Instant::now()))?
            else {
                break;
            };
            if frame == [0x13] {
                return Ok(Self { socket, pending });
            }
            if frame.starts_with(&[0x01, 0x12]) && frame.len() >= 5 {
                return Err(format!("Speaker refused notifications (ATT error 0x{:02x}); check pairing and disconnect other controller apps.", frame[4]));
            }
            if let Some(value) = frame.strip_prefix(NOTIFY) {
                if pending.len() < 16 {
                    pending.push_back(value.to_vec());
                }
            }
        }
        Err("Speaker did not acknowledge notification setup. Check pairing or close the phone controller.".into())
    }
    fn write(&mut self, value: &[u8]) -> Result<(), String> {
        check_value(value)?;
        let mut packet = WRITE.to_vec();
        packet.extend_from_slice(value);
        self.socket.send(&packet)
    }
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        if let Some(v) = self.pending.pop_front() {
            return Ok(Some(v));
        }
        let deadline = Instant::now() + timeout;
        loop {
            let Some(frame) = self
                .socket
                .recv(deadline.saturating_duration_since(Instant::now()))?
            else {
                return Ok(None);
            };
            if let Some(value) = frame.strip_prefix(NOTIFY) {
                return Ok(Some(value.to_vec()));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Mock {
        sent: Vec<Vec<u8>>,
        incoming: VecDeque<Vec<u8>>,
    }
    impl Channel for Mock {
        fn open(_: &str) -> Result<Self, String> {
            unreachable!()
        }
        fn send(&mut self, v: &[u8]) -> Result<(), String> {
            self.sent.push(v.to_vec());
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Option<Vec<u8>>, String> {
            Ok(self.incoming.pop_front())
        }
    }
    #[test]
    fn strict_addresses() {
        assert_eq!(
            address_bytes("01:23:45:67:89:ab").unwrap(),
            [1, 35, 69, 103, 137, 171]
        );
        for s in [
            "1:23:45:67:89:ab",
            "++:02:03:04:05:06",
            "01:02:03:04:05:06:07",
            "01-02-03-04-05-06",
            "",
        ] {
            assert!(address_bytes(s).is_err());
        }
        assert!(is_pulse("JBL Pulse 5"));
        assert!(!is_pulse("JBL Pulse 4"));
    }
    #[test]
    fn subscribes_preserves_early_notifications_and_rejects_other_handles() {
        let mock = Mock {
            incoming: [
                vec![0x1b, 0x12, 2, 7],
                vec![0x13],
                vec![0x1b, 0x13, 2, 8],
                vec![0x1b, 0x12, 2, 9],
            ]
            .into(),
            ..Mock::default()
        };
        let mut d = Direct::subscribe(mock).unwrap();
        d.write(&[0xaa, 0x13, 2, 0, 0x44]).unwrap();
        assert_eq!(
            d.socket.sent,
            [
                SUBSCRIBE.to_vec(),
                vec![0x52, 0x22, 2, 0xaa, 0x13, 2, 0, 0x44]
            ]
        );
        assert_eq!(d.read(Duration::ZERO).unwrap(), Some(vec![7]));
        assert_eq!(d.read(Duration::from_secs(1)).unwrap(), Some(vec![9]));
        assert_eq!(d.read(Duration::ZERO).unwrap(), None);
    }
    #[test]
    fn ack_required() {
        assert!(Direct::subscribe(Mock::default()).is_err());
        let err = Direct::subscribe(Mock {
            incoming: [vec![1, 0x12, 0x14, 2, 5]].into(),
            ..Mock::default()
        });
        assert!(err.err().unwrap().contains("0x05"));
    }
}
