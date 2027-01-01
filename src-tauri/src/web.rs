//! Fetches a file over HTTPS with what Windows brings along, by the proxy that
//! Windows is set to.

use crate::registry::wide;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Option<Self> {
        (!handle.is_null()).then_some(Handle(handle))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn number(request: &Handle, what: u32) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4;
    let info = what | WINHTTP_QUERY_FLAG_NUMBER;
    let ok = unsafe { WinHttpQueryHeaders(request.0, info, null(), (&raw mut value).cast(), &mut size, null_mut()) };
    (ok != 0).then_some(value)
}

/// Hands on what comes, a piece at a time, with the size of it all where the
/// server says one. `take` stops it with false. None: it did not come in full.
pub fn get(url: &str, agent: &str, mut take: impl FnMut(&[u8], Option<u32>) -> bool) -> Option<()> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(rest) => (true, rest),
        None => (false, url.strip_prefix("http://")?),
    };
    let (host, path) = rest.split_at(rest.find('/')?);
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (host, if secure { 443 } else { 80 }),
    };
    unsafe {
        let session = Handle::new(WinHttpOpen(wide(agent).as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 15_000, 15_000, 15_000, 30_000);
        let server = Handle::new(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
        // Redirects are followed, but never from HTTPS to HTTP.
        let request =
            Handle::new(WinHttpOpenRequest(server.0, wide("GET").as_ptr(), wide(path).as_ptr(), null(), null(), null(), flags))?;
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return None;
        }
        if number(&request, WINHTTP_QUERY_STATUS_CODE) != Some(200) {
            return None;
        }
        let size = number(&request, WINHTTP_QUERY_CONTENT_LENGTH);
        let mut piece = vec![0u8; 64 << 10];
        let mut all = 0;
        loop {
            let mut length = 0;
            if WinHttpReadData(request.0, piece.as_mut_ptr().cast(), piece.len() as u32, &mut length) == 0 {
                return None;
            }
            if length == 0 {
                return size.is_none_or(|size| size == all).then_some(());
            }
            all = all.checked_add(length)?;
            if !take(&piece[..length as usize], size) {
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caliper_shell::updates::{newer, Kind, LIST, RELEASES};

    /// Needs the internet: cargo test -p caliper -- --ignored
    #[test]
    #[ignore]
    fn the_list_of_the_latest_release_comes_from_github() {
        let mut list = vec![];
        let came = get(&format!("{RELEASES}/latest/download/{LIST}"), "Caliper", |piece, _| {
            list.extend_from_slice(piece);
            true
        });
        assert!(came.is_some());
        let list = String::from_utf8(list).unwrap();
        for kind in [Kind::Setup, Kind::Portable, Kind::Phone] {
            assert!(newer(&list, kind, "0.0.1").is_some(), "{list}");
        }
        assert!(get(&format!("{RELEASES}/latest/download/nothing"), "Caliper", |_, _| true).is_none());
    }
}
