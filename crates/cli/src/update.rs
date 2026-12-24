//! Hands an MCP connection over to a newer version of this program.
//!
//! AI apps keep the server running for days. An update moves the running file
//! aside and puts the new one in its place. From then on this process only
//! passes the messages on, so the AI gets the new tools without a restart.

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::SystemTime;

/// Tells the new version whose connection it takes over.
pub const RESUME: &str = "--resume";

type Print = (u64, Option<SystemTime>);

fn print_of(path: &PathBuf) -> Option<Print> {
    let file = fs::metadata(path).ok()?;
    Some((file.len(), file.modified().ok()))
}

pub struct Update {
    exe: PathBuf,
    now: Option<Print>,
    next: Option<(Child, ChildStdin)>,
}

impl Update {
    pub fn watch() -> Self {
        // Windows keeps the name a program was started with, also when the
        // file has been renamed since.
        let exe = std::env::current_exe().unwrap_or_default();
        Update { now: print_of(&exe), exe, next: None }
    }

    /// Passes a message to the newer version, if there is one.
    pub fn pass(&mut self, client: &str, line: &str) -> bool {
        if self.next.is_none() {
            let new = print_of(&self.exe);
            if new.is_none() || new == self.now {
                return false;
            }
            // One try per file: a broken one must not be started for every message.
            self.now = new;
            self.next = self.start(client).ok();
        }
        let Some((_, input)) = &mut self.next else { return false };
        if send(input, line).is_err() {
            self.next = None;
            return false;
        }
        true
    }

    fn start(&self, client: &str) -> io::Result<(Child, ChildStdin)> {
        let mut child =
            Command::new(&self.exe).args(["mcp", RESUME, client]).stdin(Stdio::piped()).spawn()?;
        let input = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        Ok((child, input))
    }

    /// The AI app has closed the connection.
    pub fn finish(self) {
        if let Some((mut child, input)) = self.next {
            drop(input);
            let _ = child.wait();
        }
    }
}

fn send(input: &mut ChildStdin, line: &str) -> io::Result<()> {
    input.write_all(line.as_bytes())?;
    input.write_all(b"\n")?;
    input.flush()
}
