mod launch;
mod mcp;
mod session;
mod tools;
mod update;

use caliper_protocol::{product, Actor, ActorKind};
use serde_json::{json, Value};
use session::Session;
use std::process::ExitCode;

const USAGE: &str = "\
{name} from the command line. The app starts by itself when it is closed.

  {cli} add <text>          Quick add: Call Sam @tomorrow 10:00 #work 30m p1
  {cli} today               Today's and overdue tasks
  {cli} search <words>      Find open tasks
  {cli} done <id>...        Complete tasks
  {cli} delete <id>...      Move tasks to the trash
  {cli} start <id>          Start the timer
  {cli} stop                Stop the timer
  {cli} undo                Take back the last change made here
  {cli} open                Show the window
  {cli} call <tool> [json]  Any tool, with JSON in and out; '-' reads stdin
  {cli} tools               List the tools and their parameters
  {cli} mcp                 Run as an MCP server, for AI apps";

fn usage() -> String {
    USAGE.replace("{name}", product::NAME).replace("{cli}", product::CLI)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (command, rest) = words.split_first().unwrap_or((&"help", &[]));
    let need = |what: &str| if rest.is_empty() { Err(format!("Missing {what}.")) } else { Ok(()) };
    match *command {
        "mcp" => {
            let resumed = rest.iter().position(|w| *w == update::RESUME).and_then(|i| rest.get(i + 1));
            mcp::run(resumed.copied()).map(|()| String::new()).map_err(|e| e.to_string())
        }
        "help" | "--help" | "-h" => Ok(usage()),
        "tools" => serde_json::to_string_pretty(&tools::list()).map_err(|e| e.to_string()),
        "open" => call("open_app", json!({})).map(|_| String::new()),
        "today" => {
            let v = call("get_overview", json!({}))?;
            let mut text = tasks(&v["overdue"], "! ");
            text += &tasks(&v["today"], "");
            Ok(if text.is_empty() { "Nothing for today.".into() } else { text.trim_end().into() })
        }
        "add" => {
            need("text")?;
            changed("add_tasks", json!({ "tasks": [{ "text": rest.join(" ") }] }))
        }
        "search" => {
            let v = call("search_tasks", json!({ "query": rest.join(" ") }))?;
            Ok(tasks(&v["tasks"], "").trim_end().into())
        }
        "done" => {
            need("a task id")?;
            let list: Vec<Value> = rest.iter().map(|id| json!({ "id": id, "done": true })).collect();
            changed("update_tasks", json!({ "tasks": list }))
        }
        "delete" => {
            need("a task id")?;
            call("delete_tasks", json!({ "ids": rest })).map(|_| String::new())
        }
        "start" => {
            need("a task id")?;
            call("timer", json!({ "action": "start", "task": rest[0] })).map(|_| String::new())
        }
        "stop" => call("timer", json!({ "action": "stop" })).map(|_| String::new()),
        "undo" => call("undo", json!({})).map(|_| String::new()),
        "call" => {
            need("a tool name")?;
            if !tools::exists(rest[0]) {
                return Err(format!("Unknown tool '{}'. See: {} tools", rest[0], product::CLI));
            }
            let text = match rest.get(1) {
                Some(&"-") => std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?,
                Some(text) => text.to_string(),
                None => "{}".into(),
            };
            let params = serde_json::from_str(&text).map_err(|e| format!("Invalid JSON: {e}"))?;
            serde_json::to_string_pretty(&call(rest[0], params)?).map_err(|e| e.to_string())
        }
        other => Err(format!("Unknown command '{other}'.\n\n{}", usage())),
    }
}

fn call(method: &str, params: Value) -> Result<Value, String> {
    let mut session = Session::new(Actor { kind: ActorKind::Cli, name: "cli".into() });
    session.call(method, params, None).map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

fn changed(method: &str, params: Value) -> Result<String, String> {
    call(method, params).map(|v| tasks(&v["tasks"], "").trim_end().to_string())
}

fn tasks(list: &Value, mark: &str) -> String {
    let mut out = String::new();
    for t in list.as_array().into_iter().flatten() {
        let text = |k: &str| t[k].as_str().unwrap_or_default();
        let done = if t["done"] == true { "[x]" } else { "[ ]" };
        out += &format!("{}  {done} {mark}{}", text("id"), text("title"));
        for part in [text("due"), text("project")].into_iter().filter(|p| !p.is_empty()) {
            out += &format!("  {part}");
        }
        out.push('\n');
    }
    out
}
