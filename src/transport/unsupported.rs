use super::{Channel, Device};
use std::time::Duration;
const WHY: &str = "Direct classic L2CAP control is not available on this platform. For live control, set OPENPULSE_SSH_HOST to a trusted SSH host running the Linux or macOS build near your paired speaker.";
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
