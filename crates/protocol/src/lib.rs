//! Contract shared by the app, the CLI and the MCP server.
//!
//! Transport is newline-delimited JSON over a named pipe that only the current
//! Windows user can open. No network port is ever involved.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub mod pipe;
pub mod product;

/// Who asked for a change. Recorded with every change so it can be reviewed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    pub kind: ActorKind,
    /// Display name, for example the MCP client name ("claude-code").
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActorKind {
    User,
    Ai,
    Cli,
    System,
}

impl Actor {
    pub fn user() -> Self {
        Actor { kind: ActorKind::User, name: "user".into() }
    }
    pub fn system() -> Self {
        Actor { kind: ActorKind::System, name: "system".into() }
    }
    pub fn ai(name: impl Into<String>) -> Self {
        Actor { kind: ActorKind::Ai, name: name.into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
    pub actor: Actor,
    /// Sending the same key again returns the first answer and does nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ApiError>,
}

impl Response {
    pub fn new(id: u64, outcome: Result<Value, ApiError>) -> Self {
        match outcome {
            Ok(v) => Response { id, result: Some(v), error: None },
            Err(e) => Response { id, result: None, error: Some(e) },
        }
    }
    pub fn into_result(self) -> Result<Value, ApiError> {
        match self.error {
            Some(e) => Err(e),
            None => Ok(self.result.unwrap_or(Value::Null)),
        }
    }
}

/// An error a person or an AI can act on. `options` lists valid choices when a
/// name was ambiguous or unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

impl ApiError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        ApiError { code: code.into(), message: message.into(), options: vec![] }
    }
    pub fn with_options(mut self, options: Vec<String>) -> Self {
        self.options = options;
        self
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        if !self.options.is_empty() {
            write!(f, " Options: {}", self.options.join(", "))?;
        }
        Ok(())
    }
}
impl std::error::Error for ApiError {}

/// Directory that holds the database and the WebView profile.
///
/// Deliberately not under AppData: AI clients shipped as MSIX packages (Claude
/// Desktop is one) get a private, redirected copy of AppData, and so do the
/// processes they start. The app and the AI would then see different databases.
pub fn data_dir(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if let Some(p) = std::env::var_os(product::DATA_DIR_ENV).filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(p) = std::env::current_exe().ok().and_then(|e| portable_dir(e.parent()?)) {
        return p;
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    PathBuf::from(home.unwrap_or_default()).join(product::DATA_FOLDER)
}

/// Portable mode: `portable.txt`, or a `data` folder, next to the programs wins
/// over the profile.
fn portable_dir(programs: &Path) -> Option<PathBuf> {
    let data = programs.join("data");
    (data.is_dir() || programs.join("portable.txt").is_file()).then_some(data)
}

/// Short stable id of a data directory, so each directory gets its own pipe.
pub fn dir_id(dir: &Path) -> String {
    let text = dir.to_string_lossy().replace('/', "\\").to_lowercase();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.trim_end_matches('\\').bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_id_ignores_case_and_separators() {
        let a = dir_id(Path::new(r"C:\Users\Me\.App"));
        assert_eq!(a, dir_id(Path::new("c:/users/me/.app/")));
        assert_ne!(a, dir_id(Path::new(r"C:\Users\Me\other")));
    }

    #[test]
    fn a_portable_copy_keeps_its_data_beside_it() {
        let dir = std::env::temp_dir().join(format!("portable-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(portable_dir(&dir), None);
        std::fs::write(dir.join("portable.txt"), "").unwrap();
        assert_eq!(portable_dir(&dir), Some(dir.join("data")));
        std::fs::remove_file(dir.join("portable.txt")).unwrap();
        std::fs::create_dir(dir.join("data")).unwrap();
        assert_eq!(portable_dir(&dir), Some(dir.join("data")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn response_round_trip_keeps_error_options() {
        let err = ApiError::new("ambiguous", "Which one?").with_options(vec!["A".into()]);
        let text = serde_json::to_string(&Response::new(7, Err(err.clone()))).unwrap();
        let back: Response = serde_json::from_str(&text).unwrap();
        assert_eq!(back.into_result().unwrap_err(), err);
    }
}
