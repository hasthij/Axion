//! Discord local IPC transport: binary framing + pipe/socket connect.
//! Frame = [opcode u32 LE][len u32 LE][UTF-8 JSON payload].

mod codec;
mod connect;
#[cfg(windows)]
mod owner;

pub use codec::{Frame, FrameCodec, IpcError, Op, MAX_PAYLOAD};
pub use connect::{connect, connect_slot, Connection, SLOTS};
