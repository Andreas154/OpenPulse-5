//! Linux BlueZ discovery and the documented AF_BLUETOOTH/L2CAP socket ABI.
use super::{address_bytes, is_pulse, Channel, Device};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::Command;
use std::time::{Duration, Instant};

pub(super) fn discover() -> Result<Vec<Device>, String> {
    // Read BlueZ's object tree once. Device1.Name survives a user-set Alias.
    // Avoid starting discovery, activating audio, or asking for pairing here.
    if let Ok(out) = Command::new("busctl")
        .args([
            "--system",
            "--timeout=3s",
            "--json=short",
            "call",
            "org.bluez",
            "/",
            "org.freedesktop.DBus.ObjectManager",
            "GetManagedObjects",
        ])
        .output()
    {
        if out.status.success() {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                if let Some(tree) = value.pointer("/data/0").and_then(|v| v.as_object()) {
                    let mut devices = Vec::new();
                    for entry in tree.values() {
                        let Some(p) = entry.get("org.bluez.Device1") else {
                            continue;
                        };
                        let get = |key: &str| p.get(key).and_then(|v| v.get("data"));
                        let connected = get("Connected").and_then(|v| v.as_bool()).unwrap_or(false);
                        let paired = get("Paired").and_then(|v| v.as_bool()).unwrap_or(false);
                        if !paired {
                            continue;
                        }
                        let original = get("Name").and_then(|v| v.as_str()).unwrap_or("");
                        let alias = get("Alias").and_then(|v| v.as_str()).unwrap_or(original);
                        let Some(address) = get("Address").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if address_bytes(address).is_ok() && (is_pulse(original) || is_pulse(alias))
                        {
                            devices.push((
                                !connected,
                                Device {
                                    address: address.to_ascii_uppercase(),
                                    name: alias.into(),
                                },
                            ));
                        }
                    }
                    devices.sort_by(|a, b| (&a.0, &a.1.address).cmp(&(&b.0, &b.1.address)));
                    return Ok(devices.into_iter().map(|(_, d)| d).collect());
                }
            }
        }
    }

    let out=Command::new("bluetoothctl").env("LC_ALL","C").args(["--timeout","3","devices","Paired"]).output()
        .map_err(|e|format!("Cannot list paired speakers: {e}. Install BlueZ/bluetoothctl and enable Bluetooth."))?;
    if !out.status.success() {
        return Err(
            "Cannot list paired speakers. Make sure Bluetooth is enabled and BlueZ is running."
                .into(),
        );
    }
    let mut devices = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some((address, name)) = line
            .trim()
            .strip_prefix("Device ")
            .and_then(|s| s.split_once(' '))
        else {
            continue;
        };
        if address_bytes(address).is_ok() && is_pulse(name) {
            devices.push(Device {
                address: address.to_ascii_uppercase(),
                name: name.into(),
            });
        }
    }
    Ok(devices)
}

// include/net/bluetooth/l2cap.h user-space sockaddr_l2, exactly matching
// /usr/include/bluetooth/l2cap.h; bdaddr_t is a packed 6-byte array.
#[repr(C)]
struct SockAddrL2 {
    family: libc::sa_family_t,
    psm: u16,
    bdaddr: [u8; 6],
    cid: u16,
    address_type: u8,
    pad: u8,
}
const _: [(); 14] = [(); std::mem::size_of::<SockAddrL2>()];

pub(super) struct Socket(OwnedFd);
fn io_error(action: &str, e: io::Error) -> String {
    format!("Bluetooth {action}: {e}")
}

fn poll(fd: &OwnedFd, events: libc::c_short, timeout: Duration) -> Result<bool, String> {
    let deadline = Instant::now() + timeout;
    loop {
        let mut p = libc::pollfd {
            fd: fd.as_raw_fd(),
            events,
            revents: 0,
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        let ms = remaining
            .as_nanos()
            .div_ceil(1_000_000)
            .min(i32::MAX as u128) as i32;
        // SAFETY: p is live and initialized for the one entry being polled.
        let rc = unsafe { libc::poll(&mut p, 1, ms) };
        if rc > 0 {
            return Ok(true);
        } // recv/send or SO_ERROR reports exact cause.
        if rc == 0 {
            return Ok(false);
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(io_error("poll", e));
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
    }
}

impl Channel for Socket {
    fn open(address: &str) -> Result<Self, String> {
        let mut bytes = address_bytes(address)?;
        bytes.reverse(); // bdaddr_t byte order as in BlueZ str2ba().
        let addr = SockAddrL2 {
            family: libc::AF_BLUETOOTH as _,
            psm: 0x001fu16.to_le(),
            bdaddr: bytes,
            cid: 0,
            address_type: 0,
            pad: 0,
        };
        // SAFETY: socket() returns a new file descriptor or -1. Protocol 0 is
        // BTPROTO_L2CAP. BR/EDR, never the LE fixed channel.
        let raw = unsafe {
            libc::socket(
                libc::AF_BLUETOOTH,
                libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
                0,
            )
        };
        if raw < 0 {
            return Err(io_error("socket", io::Error::last_os_error()));
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        let rc = unsafe {
            libc::connect(
                raw,
                (&addr as *const SockAddrL2).cast(),
                std::mem::size_of_val(&addr) as _,
            )
        };
        if rc < 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(libc::EINPROGRESS) {
                return Err(io_error("connect", e));
            }
            if !poll(&fd, libc::POLLOUT, Duration::from_secs(8))? {
                return Err("Bluetooth connection timed out. Check pairing and close other controller apps.".into());
            }
            let mut err: libc::c_int = 0;
            let mut len = std::mem::size_of_val(&err) as libc::socklen_t;
            let rc = unsafe {
                libc::getsockopt(
                    raw,
                    libc::SOL_SOCKET,
                    libc::SO_ERROR,
                    (&mut err as *mut libc::c_int).cast(),
                    &mut len,
                )
            };
            if rc < 0 {
                return Err(io_error("connect", io::Error::last_os_error()));
            }
            if err != 0 {
                return Err(io_error("connect", io::Error::from_raw_os_error(err)));
            }
        }
        Ok(Self(fd))
    }
    fn send(&mut self, packet: &[u8]) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let n = unsafe {
                libc::send(
                    self.0.as_raw_fd(),
                    packet.as_ptr().cast(),
                    packet.len(),
                    libc::MSG_NOSIGNAL,
                )
            };
            if n == packet.len() as isize {
                return Ok(());
            }
            if n >= 0 {
                return Err("Incomplete Bluetooth packet write".into());
            }
            let e = io::Error::last_os_error();
            if !matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) {
                return Err(io_error("write", e));
            }
            if Instant::now() >= deadline
                || !poll(
                    &self.0,
                    libc::POLLOUT,
                    deadline.saturating_duration_since(Instant::now()),
                )?
            {
                return Err("Bluetooth write timed out".into());
            }
        }
    }
    fn recv(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        let deadline = Instant::now() + timeout;
        loop {
            if !poll(
                &self.0,
                libc::POLLIN,
                deadline.saturating_duration_since(Instant::now()),
            )? {
                return Ok(None);
            }
            let mut buf = [0u8; 1024];
            // MSG_TRUNC returns the true datagram size on Linux, so oversized
            // packets can never be mistaken for a complete notification.
            let n = unsafe {
                libc::recv(
                    self.0.as_raw_fd(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    libc::MSG_TRUNC,
                )
            };
            if n > buf.len() as isize {
                return Err("Oversize Bluetooth packet".into());
            }
            if n > 0 {
                return Ok(Some(buf[..n as usize].to_vec()));
            }
            if n == 0 {
                return Err("Speaker disconnected".into());
            }
            let e = io::Error::last_os_error();
            if !matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) {
                return Err(io_error("read", e));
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
    #[test]
    fn os_packet_boundaries_and_timeout() {
        // Exercise the same seqpacket path without pairing or using a radio.
        let mut fds = [-1; 2];
        assert_eq!(
            unsafe {
                libc::socketpair(
                    libc::AF_UNIX,
                    libc::SOCK_SEQPACKET | libc::SOCK_NONBLOCK,
                    0,
                    fds.as_mut_ptr(),
                )
            },
            0
        );
        let mut a = Socket(unsafe { OwnedFd::from_raw_fd(fds[0]) });
        let mut b = Socket(unsafe { OwnedFd::from_raw_fd(fds[1]) });
        assert_eq!(b.recv(Duration::ZERO).unwrap(), None);
        a.send(&[1, 2, 3]).unwrap();
        a.send(&[4]).unwrap();
        assert_eq!(b.recv(Duration::ZERO).unwrap(), Some(vec![1, 2, 3]));
        assert_eq!(b.recv(Duration::ZERO).unwrap(), Some(vec![4]));
        drop(a);
        assert!(b.recv(Duration::from_secs(1)).is_err());
    }
}
