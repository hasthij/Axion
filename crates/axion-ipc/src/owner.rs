//! Checks who is on the other end of a pipe. Any local account can create a pipe with
//! Discord's name, and Axion sends its Discord sign-in through it.

use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null_mut, NonNull},
};
use windows_sys::Win32::{
    Foundation::HANDLE,
    Security::{EqualSid, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
    System::{
        Pipes::GetNamedPipeServerProcessId,
        Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

/// Fails unless the pipe's server runs as the current Windows user.
pub fn require_same_user(pipe: &impl AsRawHandle) -> io::Result<()> {
    let mut pid = 0;
    // SAFETY: the pipe handle is open for the whole call and `pid` is writable.
    check(unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) })?;
    // SAFETY: no pointers are passed; the result is checked before use.
    let server = owned(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) })?;
    let theirs = User::of(server.as_raw_handle())?;
    // SAFETY: returns a pseudo handle that never needs closing.
    let ours = User::of(unsafe { GetCurrentProcess() })?;
    if theirs == ours {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "the pipe belongs to another Windows user"))
    }
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    let handle = NonNull::new(handle).ok_or_else(io::Error::last_os_error)?;
    // SAFETY: the caller has just opened this handle and nothing else closes it.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.as_ptr()) })
}

/// A `TOKEN_USER` with the SID it points to. `u64` keeps it aligned.
struct User(Vec<u64>);

impl User {
    fn of(process: HANDLE) -> io::Result<Self> {
        let mut token = null_mut();
        // SAFETY: `process` is a live process handle and `token` is writable.
        check(unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) })?;
        let token = owned(token)?;
        let mut len = 0;
        // SAFETY: a zero-sized buffer only asks for the length, so this call is meant to fail.
        unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, null_mut(), 0, &mut len) };
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut buf = vec![0u64; (len as usize).div_ceil(size_of::<u64>())];
        // SAFETY: `buf` holds at least `len` bytes.
        check(unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, buf.as_mut_ptr().cast(), len, &mut len) })?;
        Ok(Self(buf))
    }
}

impl PartialEq for User {
    fn eq(&self, other: &Self) -> bool {
        let sid = |u: &Self| {
            // SAFETY: the buffer was filled with a TOKEN_USER and is aligned for one.
            unsafe { (*u.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
        };
        // SAFETY: both SIDs point into buffers that outlive the call.
        unsafe { EqualSid(sid(self), sid(other)) != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};

    #[tokio::test]
    async fn accepts_a_pipe_from_the_same_user() {
        let name = format!(r"\\.\pipe\axion-owner-test-{}", std::process::id());
        let _server = ServerOptions::new().create(&name).unwrap();
        require_same_user(&ClientOptions::new().open(&name).unwrap()).unwrap();
    }

    /// The service manager's pipe is run by SYSTEM.
    #[tokio::test]
    async fn refuses_a_pipe_from_another_user() {
        let pipe = ClientOptions::new().open(r"\\.\pipe\ntsvcs").unwrap();
        assert!(require_same_user(&pipe).is_err());
    }
}
