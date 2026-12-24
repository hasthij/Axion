use crate::codec::{FrameCodec, IpcError};
use std::io;
use tokio_util::codec::Framed;

pub const SLOTS: std::ops::Range<u8> = 0..10;

#[cfg(windows)]
type Stream = tokio::net::windows::named_pipe::NamedPipeClient;
#[cfg(unix)]
type Stream = tokio::net::UnixStream;

/// Framed duplex connection to one Discord IPC slot.
pub type Connection = Framed<Stream, FrameCodec>;

/// Try one slot (`discord-ipc-N`). Must be called inside a tokio runtime.
pub fn connect_slot(n: u8) -> io::Result<Connection> {
    #[cfg(windows)]
    let s = {
        let pipe = tokio::net::windows::named_pipe::ClientOptions::new()
            .open(format!(r"\\?\pipe\discord-ipc-{n}"))?;
        crate::owner::require_same_user(&pipe)?;
        pipe
    };
    #[cfg(unix)]
    let s = {
        let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .iter()
            .find_map(|k| std::env::var(k).ok())
            .unwrap_or_else(|| "/tmp".into());
        let std_s = std::os::unix::net::UnixStream::connect(format!("{base}/discord-ipc-{n}"))?;
        std_s.set_nonblocking(true)?;
        tokio::net::UnixStream::from_std(std_s)?
    };
    Ok(Framed::new(s, FrameCodec))
}

/// Scan slots 0..9, return first that opens, with its slot number.
pub fn connect() -> Result<(u8, Connection), IpcError> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no discord-ipc slot found");
    for n in SLOTS {
        match connect_slot(n) {
            Ok(c) => return Ok((n, c)),
            Err(e) => last = e,
        }
    }
    Err(last.into())
}
