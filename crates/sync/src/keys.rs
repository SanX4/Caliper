//! Who this device is and which others it knows. In a file of its own beside
//! the database: a copy of the data must not contain keys.

use caliper_protocol::ApiError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where a computer is looked for first. Nothing else is known to use it.
pub const PORT: u16 = 47315;
const FILE: &str = "devices.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keys {
    secret: String,
    pub public: String,
    #[serde(default = "port")]
    pub port: u16,
    /// Also now and then while the app is closed. For phones.
    #[serde(default = "yes")]
    pub away: bool,
    #[serde(default)]
    pub peers: Vec<Peer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    /// Its public key.
    pub key: String,
    pub name: String,
    /// Where it was last, with the port.
    #[serde(default)]
    pub addresses: Vec<String>,
    /// When both last had the same.
    #[serde(default)]
    pub last_ms: Option<i64>,
}

fn port() -> u16 {
    PORT
}

fn yes() -> bool {
    true
}

impl Keys {
    fn new() -> Result<Self, ApiError> {
        let pair = snow::Builder::new(crate::wire::KNOWN.parse().expect("a known pattern"))
            .generate_keypair()
            .map_err(|e| ApiError::new("keys", e.to_string()))?;
        Ok(Keys { secret: hex(&pair.private), public: hex(&pair.public), port: PORT, away: true, peers: vec![] })
    }

    /// Nothing is written before there is something to keep.
    pub fn read(dir: &Path) -> Result<(Self, PathBuf), ApiError> {
        let path = dir.join(FILE);
        let kept = std::fs::read(&path).ok().and_then(|text| serde_json::from_slice(&text).ok());
        Ok((kept.map_or_else(Keys::new, Ok)?, path))
    }

    pub fn write(&self, path: &Path) -> Result<(), ApiError> {
        let failed = |e: std::io::Error| ApiError::new("write", format!("{}: {e}", path.display()));
        let new = path.with_extension("new");
        std::fs::write(&new, serde_json::to_vec_pretty(self).unwrap_or_default()).map_err(failed)?;
        std::fs::rename(&new, path).map_err(failed)
    }

    pub fn secret(&self) -> Vec<u8> {
        unhex(&self.secret)
    }

    pub fn peer(&self, key: &str) -> Option<&Peer> {
        self.peers.iter().find(|p| p.key == key)
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok())
        .collect()
}

/// Letters and digits that are not taken for one another.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Good for one connection. 60 bits, so that whoever listens in cannot find it
/// by trying all of them.
pub fn new_code() -> Result<String, ApiError> {
    let mut random = [0u8; 12];
    getrandom::fill(&mut random).map_err(|e| ApiError::new("keys", e.to_string()))?;
    Ok(random.iter().map(|b| LETTERS[(b & 31) as usize] as char).collect())
}

/// However a person has typed it.
pub fn read_code(typed: &str) -> Option<String> {
    let code: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect();
    (code.len() == 12 && code.bytes().all(|b| LETTERS.contains(&b))).then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_read_as_typed() {
        let code = new_code().unwrap();
        assert_eq!(read_code(&code).as_deref(), Some(code.as_str()));
        assert_eq!(read_code(" abcd-efgh 1O2l ").as_deref(), Some("ABCDEFGH1021"));
        assert_eq!(read_code("ABCD-EFGH"), None);
        assert_eq!(read_code("ABCD-EFGH-JKM!"), None);
        assert_eq!(unhex(&hex(&[0, 7, 255])), [0, 7, 255]);
    }
}
