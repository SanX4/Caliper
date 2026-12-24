//! Named pipe transport, readable and writable only by the current user.

use crate::product::ID;
use crate::{dir_id, Actor, ApiError, Request, Response};
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::Path;
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenUser, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// A request larger than this is refused rather than buffered.
const MAX_LINE: u64 = 8 * 1024 * 1024;

fn current_user_sid() -> io::Result<String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        // u64 storage keeps the TOKEN_USER header aligned.
        let mut buf = [0u64; 32];
        let mut len = 0;
        let size = std::mem::size_of_val(&buf) as u32;
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), size, &mut len);
        let err = io::Error::last_os_error();
        CloseHandle(token);
        if ok == 0 {
            return Err(err);
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut text = null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        Ok(sid)
    }
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
}

pub fn pipe_name(data_dir: &Path) -> io::Result<String> {
    Ok(format!(r"\\.\pipe\{ID}-{}-{}", current_user_sid()?, dir_id(data_dir)))
}

pub struct Server {
    name: Vec<u16>,
    descriptor: *mut core::ffi::c_void,
    pending: Option<File>,
}

// The descriptor is written once in `bind` and only read afterwards.
unsafe impl Send for Server {}

impl Server {
    /// Claims the pipe. Fails when another instance already owns it, which makes
    /// this double as the single-instance check.
    pub fn bind(data_dir: &Path) -> io::Result<Server> {
        let sddl = wide(&format!("D:P(A;;GA;;;{})", current_user_sid()?));
        let mut descriptor = null_mut();
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descriptor,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut server = Server { name: wide(&pipe_name(data_dir)?), descriptor, pending: None };
        server.pending = Some(server.create(true)?);
        Ok(server)
    }

    fn create(&self, first: bool) -> io::Result<File> {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.descriptor,
            bInheritHandle: 0,
        };
        let first = if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        unsafe {
            let handle = CreateNamedPipeW(
                self.name.as_ptr(),
                PIPE_ACCESS_DUPLEX | first,
                PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                4096,
                0,
                &attributes,
            );
            if handle == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            Ok(File::from_raw_handle(handle))
        }
    }

    /// Blocks until a client connects.
    pub fn accept(&mut self) -> io::Result<File> {
        let pipe = match self.pending.take() {
            Some(p) => p,
            None => self.create(false)?,
        };
        unsafe {
            if ConnectNamedPipe(pipe.as_raw_handle(), null_mut()) == 0
                && GetLastError() != ERROR_PIPE_CONNECTED
            {
                return Err(io::Error::last_os_error());
            }
        }
        // Have the next instance ready so a client never sees a missing pipe.
        self.pending = self.create(false).ok();
        Ok(pipe)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        unsafe { LocalFree(self.descriptor) };
    }
}

/// Answers requests from one client until it disconnects.
pub fn serve(pipe: File, mut handle: impl FnMut(Request) -> Response) -> io::Result<()> {
    let mut writer = pipe.try_clone()?;
    let mut reader = BufReader::new(pipe);
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = io::Read::take(&mut reader, MAX_LINE).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        if line.last() != Some(&b'\n') {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "request too large"));
        }
        let response = match serde_json::from_slice::<Request>(&line) {
            Ok(request) => handle(request),
            Err(e) => Response::new(0, Err(ApiError::new("bad_request", e.to_string()))),
        };
        let mut out = serde_json::to_vec(&response)?;
        out.push(b'\n');
        writer.write_all(&out)?;
    }
}

pub struct Client {
    reader: BufReader<File>,
    writer: File,
    next_id: u64,
    pub actor: Actor,
}

impl Client {
    /// `NotFound` means the app is not running.
    pub fn connect(data_dir: &Path, actor: Actor) -> io::Result<Client> {
        let name = pipe_name(data_dir)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let opened = OpenOptions::new()
                .read(true)
                .write(true)
                .security_qos_flags(SECURITY_IDENTIFICATION)
                .open(&name);
            match opened {
                Ok(file) => {
                    let writer = file.try_clone()?;
                    return Ok(Client { reader: BufReader::new(file), writer, next_id: 1, actor });
                }
                Err(e)
                    if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                        && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(15));
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub fn server_pid(&self) -> Option<u32> {
        let mut pid = 0;
        let ok = unsafe { GetNamedPipeServerProcessId(self.writer.as_raw_handle(), &mut pid) };
        (ok != 0).then_some(pid)
    }

    /// Outer error: the connection broke. Inner error: the app refused.
    pub fn call(
        &mut self,
        method: &str,
        params: Value,
        key: Option<&str>,
    ) -> io::Result<Result<Value, ApiError>> {
        let id = self.next_id;
        self.next_id += 1;
        let request = Request {
            id,
            method: method.into(),
            params,
            actor: self.actor.clone(),
            key: key.map(String::from),
        };
        let mut out = serde_json::to_vec(&request)?;
        out.push(b'\n');
        self.writer.write_all(&out)?;
        let mut line = String::new();
        if self.reader.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let response: Response = serde_json::from_str(&line)?;
        Ok(response.into_result())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("pipe-test-{tag}-{}", std::process::id()))
    }

    #[test]
    fn missing_app_is_not_found() {
        let err = Client::connect(&temp_dir("none"), Actor::user()).err().unwrap();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn second_bind_fails_and_calls_round_trip() {
        let dir = temp_dir("echo");
        let mut server = Server::bind(&dir).unwrap();
        assert!(Server::bind(&dir).is_err());
        std::thread::spawn(move || {
            while let Ok(pipe) = server.accept() {
                std::thread::spawn(move || {
                    serve(pipe, |r| Response::new(r.id, Ok(json!({"m": r.method, "p": r.params}))))
                });
            }
        });
        // Several clients at once, with a payload larger than the pipe buffer and
        // of characters that take more than one byte.
        let big = "\u{633}".repeat(80_000);
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let (dir, big) = (dir.clone(), big.clone());
                std::thread::spawn(move || {
                    let mut c = Client::connect(&dir, Actor::ai("test")).unwrap();
                    assert_eq!(c.server_pid(), Some(std::process::id()));
                    for _ in 0..3 {
                        let v = c.call("echo", json!({ "big": big }), None).unwrap().unwrap();
                        assert_eq!(v["p"]["big"], json!(big));
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    }
}
