//! Data that comes from a file or goes into one.

use caliper_protocol::ApiError;
use serde_json::{json, Value};
use std::path::Path;

/// The request that brings a file in. A database is a copy of this app's own
/// data; anything else has to be the original's backup.
pub fn import(path: &Path) -> Result<(&'static str, Value), ApiError> {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("db")) {
        return Ok(("restore_backup", json!({ "file": path })));
    }
    let text = std::fs::read_to_string(path).map_err(|e| ApiError::new("read", format!("{}: {e}", path.display())))?;
    Ok(("import_backup", json!({ "text": text })))
}

/// The name of the file for the worklog of these days.
pub fn worklog_name(params: &Value) -> String {
    format!("{}-{}.csv", params["from"].as_str().unwrap_or("worklog"), params["to"].as_str().unwrap_or(""))
}

/// Starts with a mark that tells Excel the text is Unicode.
pub fn worklog_csv(log: &Value, header: &str) -> String {
    let cell = |v: &Value| {
        let text = v.as_str().unwrap_or_default();
        // A spreadsheet would run a title that starts like a formula.
        let safe = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
        format!("\"{safe}{}\"", text.replace('"', "\"\""))
    };
    let mut out = format!("\u{feff}{header}\r\n");
    for e in log["entries"].as_array().into_iter().flatten() {
        let minutes = e["spent_min"].as_f64().unwrap_or_default();
        let day = e["day"].as_str().unwrap_or_default();
        out += &format!("{day},{},{},{minutes}\r\n", cell(&e["project"]), cell(&e["task"]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_is_safe_to_open() {
        let log = json!({ "entries": [
            { "day": "2026-03-04", "project": null, "task": "Say \"hi\", twice", "spent_min": 12.5 },
            { "day": "2026-03-03", "project": "Home", "task": "=HYPERLINK(1)", "spent_min": 3.0 },
        ] });
        let lines: Vec<_> = worklog_csv(&log, "a,b,c,d").lines().map(String::from).collect();
        assert_eq!(lines[1], "2026-03-04,\"\",\"Say \"\"hi\"\", twice\",12.5");
        assert_eq!(lines[2], "2026-03-03,\"Home\",\"'=HYPERLINK(1)\",3");
    }
}
