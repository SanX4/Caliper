//! Model Context Protocol server over stdio.
//!
//! Hand-written because it needs only a handful of messages, and an async
//! runtime would triple the size of this binary.

use crate::session::Session;
use crate::tools;
use crate::update::Update;
use caliper_protocol::{product, Actor};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// `resumed`: the AI app whose connection an older version hands over.
pub fn run(resumed: Option<&str>) -> io::Result<()> {
    let mut session = Session::new(Actor::ai(resumed.unwrap_or("mcp")));
    let mut update = Update::watch();
    let mut out = io::stdout();
    if resumed.is_some() {
        write(&mut out, &json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}))?;
    }
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if update.pass(&session.actor.name, &line) {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => handle(&mut session, &message),
            Err(e) => Some(rpc_error(Value::Null, -32700, &e.to_string())),
        };
        if let Some(reply) = reply {
            write(&mut out, &reply)?;
        }
    }
    update.finish();
    Ok(())
}

/// In one piece: a version that takes over writes to the same place.
fn write(out: &mut io::Stdout, message: &Value) -> io::Result<()> {
    let mut line = message.to_string();
    line.push('\n');
    out.write_all(line.as_bytes())?;
    out.flush()
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn handle(session: &mut Session, message: &Value) -> Option<Value> {
    // Messages without an id are notifications and get no answer.
    let id = message.get("id")?.clone();
    let method = message["method"].as_str()?;
    let params = &message["params"];
    let result = match method {
        "initialize" => {
            if let Some(name) = params["clientInfo"]["name"].as_str() {
                session.actor = Actor::ai(name);
            }
            let asked = params["protocolVersion"].as_str().unwrap_or(VERSIONS[0]);
            let version = if VERSIONS.contains(&asked) { asked } else { VERSIONS[0] };
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": true}},
                "serverInfo": {"name": product::ID, "title": product::NAME, "version": env!("CARGO_PKG_VERSION")},
                "instructions": tools::instructions(),
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools::list() }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            if !tools::exists(name) {
                return Some(rpc_error(id, -32602, &format!("Unknown tool: {name}")));
            }
            call_tool(session, name, params["arguments"].clone())
        }
        _ => return Some(rpc_error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn call_tool(session: &mut Session, name: &str, mut arguments: Value) -> Value {
    let key = arguments
        .as_object_mut()
        .and_then(|a| a.remove("request_id"))
        .and_then(|k| k.as_str().map(|k| format!("{}:{k}", session.actor.name)));
    let (text, failed) = match session.call(name, arguments, key) {
        Ok(Ok(v)) => (v.to_string(), false),
        Ok(Err(e)) => (e.to_string(), true),
        Err(e) => (e.to_string(), true),
    };
    json!({"content": [{"type": "text", "text": text}], "isError": failed})
}
