use super::{Channel, Device};
use std::time::Duration;
const WHY: &str = "Classic Bluetooth L2CAP is only available in OpenPulse5 on Linux and macOS.";
pub(super) fn discover() -> Result<Vec<Device>, String> {
    Err(WHY.into())
}
pub(super) struct Socket;
impl Channel for Socket {
    fn open(_: &str) -> Result<Self, String> {
        Err(WHY.into())
    }
    fn send(&mut self, _: &[u8]) -> Result<(), String> {
        Err(WHY.into())
    }
    fn recv(&mut self, _: Duration) -> Result<Option<Vec<u8>>, String> {
        Err(WHY.into())
    }
}
