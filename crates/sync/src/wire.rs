//! A private line between two devices: the Noise protocol over TCP. Known ones
//! prove who they are with their keys, new ones with the code on the screen.

use crate::keys::{hex, unhex, Keys};
use caliper_core::sync::{Batch, Hello};
use serde::{Deserialize, Serialize};
use snow::{Builder, HandshakeState, StatelessTransportState};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

pub const KNOWN: &str = "Noise_IK_25519_ChaChaPoly_BLAKE2s";
const NEW: &str = "Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s";
/// Sent first, with [`MODE_KNOWN`] or [`MODE_NEW`] behind it.
const GREETING: &[u8; 8] = b"caliper1";
pub const MODE_KNOWN: u8 = b'k';
pub const MODE_NEW: u8 = b'n';

const FRAME: usize = 65535;
/// What fits into one, beside the mark and the seal.
const PART: usize = FRAME - 17;
/// Batches are far smaller. More than this is no batch.
const LONGEST: usize = 64 << 20;
/// For the first messages. Later ones may take as long as nothing happens.
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Debug, Serialize, Deserialize)]
pub enum Message {
    /// The first from both sides. `addresses`: where to find the computer.
    Me { name: String, device: String, addresses: Vec<String> },
    Hello(Hello),
    Batch(Batch),
    /// Has taken everything up to there.
    Have(i64),
    /// Still here. The other side says the same.
    Ping,
    /// To a new device: the user has agreed, or not.
    Welcome(bool),
    /// Is not or no longer one of those known here.
    Stranger,
}

fn broken(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

fn write_frame(stream: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    let mut frame = Vec::with_capacity(bytes.len() + 2);
    frame.extend((bytes.len() as u16).to_be_bytes());
    frame.extend(bytes);
    stream.write_all(&frame)
}

fn read_frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut len = [0; 2];
    stream.read_exact(&mut len)?;
    let mut bytes = vec![0; u16::from_be_bytes(len) as usize];
    stream.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub struct Channel {
    pub tx: Sender,
    pub rx: Receiver,
    /// The public key of the other side.
    pub peer: String,
}

pub struct Sender {
    stream: TcpStream,
    state: Arc<StatelessTransportState>,
    count: u64,
}

pub struct Receiver {
    stream: TcpStream,
    state: Arc<StatelessTransportState>,
    count: u64,
}

impl Sender {
    pub fn send(&mut self, message: &Message) -> io::Result<()> {
        let text = serde_json::to_vec(message).map_err(broken)?;
        let mut parts = text.chunks(PART).peekable();
        while let Some(part) = parts.next() {
            let mut plain = Vec::with_capacity(part.len() + 1);
            plain.push(parts.peek().is_some() as u8);
            plain.extend(part);
            let mut sealed = vec![0; plain.len() + 16];
            let len = self.state.write_message(self.count, &plain, &mut sealed).map_err(broken)?;
            self.count += 1;
            write_frame(&mut self.stream, &sealed[..len])?;
        }
        Ok(())
    }

    pub fn stream(&self) -> io::Result<TcpStream> {
        self.stream.try_clone()
    }
}

impl Receiver {
    /// Whether the other side has left while it is not its turn to speak.
    pub fn is_gone(&self, wait: Duration) -> bool {
        let _ = self.stream.set_read_timeout(Some(wait));
        match self.stream.peek(&mut [0]) {
            Ok(n) => n == 0,
            Err(e) => !matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut),
        }
    }

    pub fn receive(&mut self, patience: Duration) -> io::Result<Message> {
        self.stream.set_read_timeout(Some(patience))?;
        let mut text = Vec::new();
        loop {
            let sealed = read_frame(&mut self.stream)?;
            let mut plain = vec![0; sealed.len()];
            let len = self.state.read_message(self.count, &sealed, &mut plain).map_err(broken)?;
            self.count += 1;
            text.extend(plain.get(1..len).ok_or_else(|| broken("empty"))?);
            if plain[0] == 0 {
                return serde_json::from_slice(&text).map_err(broken);
            }
            if text.len() > LONGEST {
                return Err(broken("too long"));
            }
        }
    }
}

fn psk(code: &str) -> [u8; 32] {
    let mut key = [0; 32];
    key[..code.len()].copy_from_slice(code.as_bytes());
    key
}

fn prepare(stream: &TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    // Nobody waits forever for one that has gone without a word.
    stream.set_write_timeout(Some(Duration::from_secs(20)))
}

fn say(noise: &mut HandshakeState, stream: &mut TcpStream) -> io::Result<()> {
    let mut out = vec![0; 1024];
    let len = noise.write_message(&[], &mut out).map_err(broken)?;
    write_frame(stream, &out[..len])
}

fn hear(noise: &mut HandshakeState, stream: &mut TcpStream) -> io::Result<()> {
    noise.read_message(&read_frame(stream)?, &mut vec![0; 1024]).map(|_| ()).map_err(broken)
}

fn finish(noise: HandshakeState, stream: TcpStream) -> io::Result<Channel> {
    let peer = hex(noise.get_remote_static().ok_or_else(|| broken("no key"))?);
    let state = Arc::new(noise.into_stateless_transport_mode().map_err(broken)?);
    Ok(Channel {
        tx: Sender { stream: stream.try_clone()?, state: state.clone(), count: 0 },
        rx: Receiver { stream, state, count: 0 },
        peer,
    })
}

/// Calls a computer whose key is known.
pub fn call_known(mut stream: TcpStream, keys: &Keys, peer: &str) -> io::Result<Channel> {
    prepare(&stream)?;
    stream.write_all(GREETING)?;
    stream.write_all(&[MODE_KNOWN])?;
    let (secret, peer) = (keys.secret(), unhex(peer));
    let mut noise = Builder::new(KNOWN.parse().map_err(broken)?)
        .prologue(GREETING)
        .and_then(|b| b.local_private_key(&secret))
        .and_then(|b| b.remote_public_key(&peer))
        .and_then(Builder::build_initiator)
        .map_err(broken)?;
    say(&mut noise, &mut stream)?;
    hear(&mut noise, &mut stream)?;
    finish(noise, stream)
}

/// Calls a computer that shows this code.
pub fn call_new(mut stream: TcpStream, keys: &Keys, code: &str) -> io::Result<Channel> {
    prepare(&stream)?;
    stream.write_all(GREETING)?;
    stream.write_all(&[MODE_NEW])?;
    let (secret, psk) = (keys.secret(), psk(code));
    let mut noise = Builder::new(NEW.parse().map_err(broken)?)
        .prologue(GREETING)
        .and_then(|b| b.local_private_key(&secret))
        .and_then(|b| b.psk(0, &psk))
        .and_then(Builder::build_initiator)
        .map_err(broken)?;
    say(&mut noise, &mut stream)?;
    hear(&mut noise, &mut stream)?;
    say(&mut noise, &mut stream)?;
    finish(noise, stream)
}

/// Which of the two the caller wants.
pub fn answer(stream: &mut TcpStream) -> io::Result<u8> {
    prepare(stream)?;
    let mut greeting = [0; 9];
    stream.read_exact(&mut greeting)?;
    if &greeting[..8] != GREETING {
        return Err(broken("not Caliper"));
    }
    Ok(greeting[8])
}

pub fn answer_known(mut stream: TcpStream, keys: &Keys) -> io::Result<Channel> {
    let secret = keys.secret();
    let mut noise = Builder::new(KNOWN.parse().map_err(broken)?)
        .prologue(GREETING)
        .and_then(|b| b.local_private_key(&secret))
        .and_then(Builder::build_responder)
        .map_err(broken)?;
    hear(&mut noise, &mut stream)?;
    say(&mut noise, &mut stream)?;
    finish(noise, stream)
}

pub fn answer_new(mut stream: TcpStream, keys: &Keys, code: &str) -> io::Result<Channel> {
    let (secret, psk) = (keys.secret(), psk(code));
    let mut noise = Builder::new(NEW.parse().map_err(broken)?)
        .prologue(GREETING)
        .and_then(|b| b.local_private_key(&secret))
        .and_then(|b| b.psk(0, &psk))
        .and_then(Builder::build_responder)
        .map_err(broken)?;
    hear(&mut noise, &mut stream)?;
    say(&mut noise, &mut stream)?;
    hear(&mut noise, &mut stream)?;
    finish(noise, stream)
}
