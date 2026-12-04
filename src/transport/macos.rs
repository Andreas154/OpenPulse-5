use super::{address_bytes, is_pulse, Channel, Device};
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::NonNull;
use std::time::Duration;

extern "C" {
    fn op_devices(ctx: *mut c_void, cb: extern "C" fn(*mut c_void, *const c_char, *const c_char));
    fn op_open(address: *const c_char, status: *mut i32) -> *mut c_void;
    fn op_send(ctx: *mut c_void, bytes: *const u8, n: u16) -> i32;
    fn op_read(ctx: *mut c_void, out: *mut u8, cap: usize, ms: u32) -> i32;
    fn op_close(ctx: *mut c_void);
}

pub(super) fn discover() -> Result<Vec<Device>, String> {
    let mut list = Vec::<Device>::new();
    extern "C" fn add(ctx: *mut c_void, addr: *const c_char, name: *const c_char) {
        if ctx.is_null() || addr.is_null() || name.is_null() {
            return;
        }
        // SAFETY: op_devices calls back synchronously, with two NUL-terminated
        // UTF-8 strings and the exclusive Vec borrow held below.
        let (list, addr, name) = unsafe {
            (
                &mut *ctx.cast::<Vec<Device>>(),
                CStr::from_ptr(addr),
                CStr::from_ptr(name),
            )
        };
        let Ok(address) = addr.to_str() else { return };
        let name = name.to_string_lossy();
        if address_bytes(address).is_ok() && is_pulse(&name) {
            list.push(Device {
                address: address.to_ascii_uppercase(),
                name: name.into_owned(),
            });
        }
    }
    unsafe {
        op_devices((&mut list as *mut Vec<Device>).cast(), add);
    }
    Ok(list)
}

pub(super) struct Socket(NonNull<c_void>);
impl Channel for Socket {
    fn open(address: &str) -> Result<Self, String> {
        let address = CString::new(address).map_err(|_| "Invalid Bluetooth address")?;
        let mut status = 0;
        let handle = unsafe { op_open(address.as_ptr(), &mut status) };
        NonNull::new(handle).map(Self).ok_or_else(||format!("Cannot open classic Bluetooth channel (IOBluetooth {:#010x}). Pair the speaker and allow Bluetooth access in System Settings.",status as u32))
    }
    fn send(&mut self, bytes: &[u8]) -> Result<(), String> {
        let len = u16::try_from(bytes.len()).map_err(|_| "Bluetooth packet too large")?;
        let status = unsafe { op_send(self.0.as_ptr(), bytes.as_ptr(), len) };
        if status == 0 {
            Ok(())
        } else {
            Err(format!(
                "Bluetooth write failed (IOBluetooth {:#010x})",
                status as u32
            ))
        }
    }
    fn recv(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        let mut out = [0u8; 1024];
        let ms = timeout.as_millis().min(u32::MAX as u128) as u32;
        let n = unsafe { op_read(self.0.as_ptr(), out.as_mut_ptr(), out.len(), ms) };
        match n {
            0 => Ok(None),
            n if n > 0 && n as usize <= out.len() => Ok(Some(out[..n as usize].to_vec())),
            _ => Err("Bluetooth channel closed or invalid packet".into()),
        }
    }
}
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe {
            op_close(self.0.as_ptr());
        }
    }
}
