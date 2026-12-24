//! Finds AI apps on this computer and adds this one to their MCP settings, when
//! the user asks for it.

use caliper_protocol::product::{CLI_EXE, ID};
use caliper_protocol::ApiError;
use serde_json::{json, Map, Value};
use std::io;
use std::path::{Path, PathBuf};

struct Client {
    id: &'static str,
    title: &'static str,
    file: PathBuf,
    /// Exists when the AI app is installed.
    sign: PathBuf,
    toml: bool,
}

fn env_dir(name: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_default()
}

/// The Store edition of Claude Desktop keeps its settings in a private copy of
/// AppData that other programs only see under `Packages`.
fn claude_desktop_dir() -> PathBuf {
    let packages = env_dir("LOCALAPPDATA").join("Packages");
    let private = std::fs::read_dir(packages)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("Claude_"))
        .map(|e| e.path().join(r"LocalCache\Roaming\Claude"))
        .find(|p| p.is_dir());
    private.unwrap_or_else(|| env_dir("APPDATA").join("Claude"))
}

fn all() -> [Client; 4] {
    let home = env_dir("USERPROFILE");
    let desktop = claude_desktop_dir();
    let client = |id, title, file, sign, toml| Client { id, title, file, sign, toml };
    [
        client(
            "claude-desktop",
            "Claude Desktop",
            desktop.join("claude_desktop_config.json"),
            desktop,
            false,
        ),
        client(
            "claude-code",
            "Claude Code",
            home.join(".claude.json"),
            home.join(".claude.json"),
            false,
        ),
        client("cursor", "Cursor", home.join(r".cursor\mcp.json"), home.join(".cursor"), false),
        client("codex", "Codex", home.join(r".codex\config.toml"), home.join(".codex"), true),
    ]
}

fn cli_exe() -> String {
    let exe = std::env::current_exe().unwrap_or_default().with_file_name(CLI_EXE);
    exe.to_string_lossy().into_owned()
}

fn entry(exe: &str) -> Value {
    json!({ "command": exe, "args": ["mcp"] })
}

/// TOML literal strings take a Windows path as it is.
fn toml_section(exe: &str) -> String {
    format!("[mcp_servers.{ID}]\ncommand = '{exe}'\nargs = [\"mcp\"]\n")
}

/// A `[section]` of a TOML file, or what stands before the first one.
struct Section<'a> {
    name: String,
    lines: &'a str,
    /// Empty lines and comments at its end, which may belong to the next one.
    rest: &'a str,
}

fn toml_sections(text: &str) -> Vec<Section<'_>> {
    let mut starts = vec![0];
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if at > 0 && line.trim_start().starts_with('[') {
            starts.push(at);
        }
        at += line.len();
    }
    starts.push(text.len());
    let section = |range: &[usize]| {
        let all = &text[range[0]..range[1]];
        let name = all.trim_start().strip_prefix('[').and_then(|s| s.split(']').next()).unwrap_or_default();
        let is_rest = |line: &&str| line.trim().is_empty() || line.trim_start().starts_with('#');
        let rest: usize = all.split_inclusive('\n').rev().take_while(is_rest).map(str::len).sum();
        let (lines, rest) = all.split_at(all.len() - rest);
        Section { name: name.replace(['"', '\'', ' '], ""), lines, rest }
    };
    starts.windows(2).map(section).collect()
}

impl Section<'_> {
    fn is_server(&self, id: &str) -> bool {
        self.name.strip_prefix("mcp_servers.") == Some(id)
    }
}

fn is_connected(c: &Client, exe: &str) -> bool {
    let text = std::fs::read_to_string(&c.file).unwrap_or_default();
    if c.toml {
        return toml_sections(&text).iter().any(|s| s.is_server(ID) && s.lines.contains(exe));
    }
    let config: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
    config["mcpServers"][ID]["command"].as_str() == Some(exe)
}

pub fn list() -> Vec<Value> {
    let exe = cli_exe();
    all()
        .iter()
        .map(|c| {
            let snippet = if c.toml {
                toml_section(&exe)
            } else {
                let config = json!({ "mcpServers": { ID: entry(&exe) } });
                serde_json::to_string_pretty(&config).unwrap_or_default()
            };
            json!({ "id": c.id, "title": c.title, "file": c.file, "installed": c.sign.exists(),
                    "connected": is_connected(c, &exe), "snippet": snippet })
        })
        .collect()
}

fn with_json_entry(text: &str, exe: &str) -> Result<String, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let mut config: Value = match text {
        "" => json!({}),
        _ => serde_json::from_str(text).map_err(|e| e.to_string())?,
    };
    let servers = config
        .as_object_mut()
        .ok_or("not a JSON object")?
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("'mcpServers' is not an object")?;
    servers.insert(ID.into(), entry(exe));
    serde_json::to_string_pretty(&config).map_err(|e| e.to_string())
}

fn with_toml_entry(text: &str, exe: &str) -> String {
    let section = toml_section(exe);
    let all = toml_sections(text);
    if !all.iter().any(|s| s.is_server(ID)) {
        return if text.trim().is_empty() { section } else { format!("{}\n\n{section}", text.trim_end()) };
    }
    let mut new = String::new();
    for s in &all {
        new += if s.is_server(ID) { &section } else { s.lines };
        new += s.rest;
    }
    new
}

/// Never leaves a half-written file, and keeps the old one next to it.
fn replace_file(file: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let beside = |suffix: &str| {
        let mut name = file.file_name().unwrap_or_default().to_os_string();
        name.push(suffix);
        file.with_file_name(name)
    };
    if file.exists() {
        std::fs::copy(file, beside(&format!(".before-{ID}")))?;
    }
    let new = beside(&format!(".{ID}-new"));
    std::fs::write(&new, text)?;
    std::fs::rename(&new, file)
}

pub fn connect(id: &str) -> Result<(), ApiError> {
    let clients = all();
    let Some(c) = clients.iter().find(|c| c.id == id) else {
        return Err(ApiError::new("not_found", format!("Unknown AI app '{id}'.")));
    };
    let fail = |e: String| {
        ApiError::new("config", format!("Could not change {}: {e}", c.file.display()))
    };
    let text = match std::fs::read_to_string(&c.file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(fail(e.to_string())),
    };
    let exe = cli_exe();
    let new = if c.toml { with_toml_entry(&text, &exe) } else { with_json_entry(&text, &exe).map_err(fail)? };
    replace_file(&c.file, &new).map_err(|e| fail(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"F:\Apps\New app\app-cli.exe";

    #[test]
    fn json_keeps_everything_else_in_order() {
        let old = r#"{"z": 1, "mcpServers": {"other": {"command": "x"}}, "a": [true]}"#;
        let new = with_json_entry(old, EXE).unwrap();
        let v: Value = serde_json::from_str(&new).unwrap();
        assert_eq!(v["mcpServers"][ID]["command"], EXE);
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert!(new.find("\"z\"") < new.find("\"a\""));
        assert_eq!(new, with_json_entry(&new, EXE).unwrap());
    }

    #[test]
    fn json_that_cannot_be_read_is_left_alone() {
        assert!(with_json_entry("{ // comment\n}", EXE).is_err());
        assert!(with_json_entry("[]", EXE).is_err());
        assert!(with_json_entry("", EXE).is_ok());
    }

    #[test]
    fn toml_section_is_added_or_replaced() {
        let old = format!("model = \"x\"\n\n[mcp_servers.{ID}]\ncommand = 'old'\n\n[other]\na = 1\n");
        let new = with_toml_entry(&old, EXE);
        assert!(new.contains(EXE) && !new.contains("'old'") && new.ends_with("[other]\na = 1\n"));
        assert_eq!(new, with_toml_entry(&new, EXE));
        let added = with_toml_entry("model = \"x\"\n", EXE);
        assert!(added.starts_with(&format!("model = \"x\"\n\n[mcp_servers.{ID}]\n")));
    }

    #[test]
    fn toml_around_the_section_stays() {
        for header in [format!("[mcp_servers.{ID}]"), format!("[mcp_servers.\"{ID}\"] # tasks")] {
            let old = format!(
                "[mcp_servers.a]\ncommand = 'a'\n\n{header}\ncommand = 'old'\nargs = [\n  \"mcp\",\n]\n\n\
                 # The other one.\n[mcp_servers.{ID}-notes]\ncommand = 'b'\n",
            );
            let new = with_toml_entry(&old, EXE);
            let expected = format!(
                "[mcp_servers.a]\ncommand = 'a'\n\n{}\n# The other one.\n[mcp_servers.{ID}-notes]\ncommand = 'b'\n",
                toml_section(EXE),
            );
            assert_eq!(new, expected);
        }
    }
}
