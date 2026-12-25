//! Finds the computer in the same network when it is no longer where it was, or
//! when a new phone only has the code. The phone asks everyone; only the one
//! that is meant answers, with its port.

use crate::keys::unhex;
use blake2::{Blake2s256, Digest};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const QUESTION: &[u8; 8] = b"caliper?";
const ANSWER: &[u8; 8] = b"caliper!";

/// Only who knows the key can tell whom a question is for.
fn mark(nonce: &[u8], key: &str) -> [u8; 32] {
    let mut hash = Blake2s256::new();
    hash.update(nonce);
    hash.update(unhex(key));
    hash.finalize().into()
}

/// `key`: of the computer. None: any that shows a code at the moment.
pub fn ask(key: Option<&str>, port: u16, local: bool, patience: Duration) -> io::Result<Vec<SocketAddr>> {
    let socket = UdpSocket::bind((if local { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }, 0))?;
    socket.set_broadcast(true)?;
    let mut question = QUESTION.to_vec();
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|e| io::Error::other(e.to_string()))?;
    question.extend(nonce);
    question.extend(key.map_or([0; 32], |key| mark(&nonce, key)));
    let to = if local { Ipv4Addr::LOCALHOST } else { Ipv4Addr::BROADCAST };
    let end = Instant::now() + patience;
    let mut found = Vec::new();
    // Twice, as some of it gets lost.
    for part in 1..=2u32 {
        socket.send_to(&question, (to, port))?;
        let until = end - patience / 2 * (2 - part);
        while let Some(left) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
            socket.set_read_timeout(Some(left))?;
            let mut answer = [0; 64];
            let Ok((len, from)) = socket.recv_from(&mut answer) else { continue };
            if len == 26 && answer[..8] == *ANSWER && answer[8..24] == nonce {
                let at = SocketAddr::new(from.ip(), u16::from_be_bytes([answer[24], answer[25]]));
                if !found.contains(&at) {
                    found.push(at);
                }
                if key.is_some() {
                    return Ok(found);
                }
            }
        }
        if !found.is_empty() {
            break;
        }
    }
    Ok(found)
}

/// Answers until `stop` says so. `inviting`: a code is on the screen.
pub fn listen(socket: UdpSocket, key: &str, port: u16, inviting: impl Fn() -> bool, stop: impl Fn() -> bool) {
    loop {
        let mut question = [0; 64];
        let heard = socket.recv_from(&mut question);
        if stop() {
            return;
        }
        // Windows tells here of answers that did not get through.
        let Ok((len, from)) = heard else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if len != 56 || question[..8] != *QUESTION {
            continue;
        }
        let nonce = &question[8..24];
        let any = question[24..56] == [0; 32];
        if any && inviting() || !any && question[24..56] == mark(nonce, key) {
            let mut answer = ANSWER.to_vec();
            answer.extend(nonce);
            answer.extend(port.to_be_bytes());
            let _ = socket.send_to(&answer, from);
        }
    }
}

/// Gets [`listen`] to ask whether to stop.
pub fn wake(socket_at: SocketAddr) {
    if let Ok(socket) = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)) {
        let _ = socket.send_to(&[0], (Ipv4Addr::LOCALHOST, socket_at.port()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::hex;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn only_the_right_one_answers() {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = socket.local_addr().unwrap();
        let key = hex(&[7; 32]);
        let (inviting, stop) = (AtomicBool::new(false), AtomicBool::new(false));
        std::thread::scope(|s| {
            s.spawn(|| listen(socket, &key, 4321, || inviting.load(Ordering::SeqCst), || stop.load(Ordering::SeqCst)));
            let ask = |key: Option<&str>| ask(key, at.port(), true, Duration::from_millis(200)).unwrap();
            let there: SocketAddr = "127.0.0.1:4321".parse().unwrap();
            assert_eq!(ask(Some(&key)), [there]);
            assert_eq!(ask(Some(&hex(&[8; 32]))), []);
            assert_eq!(ask(None), []);
            inviting.store(true, Ordering::SeqCst);
            assert_eq!(ask(None), [there]);
            stop.store(true, Ordering::SeqCst);
            wake(at);
        });
    }
}
