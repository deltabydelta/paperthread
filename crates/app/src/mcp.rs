//! Offers the tools over the Model Context Protocol on standard input and output, which Claude Code, Codex, Gemini CLI
//! and many others speak. Both forms of the protocol are answered: the one that begins with `initialize`, and the newer
//! one in which every request stands alone (https://modelcontextprotocol.io/specification/2026-07-28).
use crate::desk::Desk;
use crate::tools::{self, Output};
use base64::Engine;
use paperthread_core::{Library, Result};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const NEW: &str = "2026-07-28";
const OLD: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// `patience`: so long `wait` waits before it answers that there is nothing yet.
pub fn serve(library: &Library, reading: &str, patience: Duration) -> Result<()> {
    Desk::new(library.clone(), reading)?; // a wrong name is said at once
    let out = Arc::new(Mutex::new(std::io::stdout()));
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(request) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = request.get("id").filter(|id| !id.is_null()).cloned() else { continue }; // a notification
        if request.get("method").is_none() {
            continue; // an answer to something that was never asked
        }
        let (out, library, reading) = (Arc::clone(&out), library.clone(), reading.to_owned());
        // waiting for the reader must not keep other requests waiting
        std::thread::spawn(move || {
            let mut answer = json!({"jsonrpc": "2.0", "id": id});
            match respond(&library, &reading, &request, patience) {
                Ok(result) => answer["result"] = result,
                Err(error) => answer["error"] = error,
            }
            let mut out = out.lock().unwrap_or_else(PoisonError::into_inner);
            if writeln!(out, "{answer}").and_then(|()| out.flush()).is_err() {
                std::process::exit(0);
            }
        });
    }
    std::process::exit(0); // the model has gone, and nobody needs a tool that still waits
}

fn respond(library: &Library, reading: &str, request: &Value, patience: Duration) -> std::result::Result<Value, Value> {
    let nothing = Value::Null;
    let params = request.get("params").unwrap_or(&nothing);
    let alone = params["_meta"]["io.modelcontextprotocol/protocolVersion"].as_str();
    if let Some(version) = alone.filter(|v| *v != NEW && !OLD.contains(v)) {
        let data = json!({"supported": [NEW], "requested": version});
        return Err(json!({"code": -32022, "message": "Unsupported protocol version", "data": data}));
    }
    let failed = |e: String| json!({"code": -32603, "message": e});
    let about = json!({"name": "paperthread", "version": env!("CARGO_PKG_VERSION")});
    let mut result = match request["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let wanted = params["protocolVersion"].as_str().unwrap_or_default();
            let version = OLD.into_iter().find(|v| *v == wanted).unwrap_or(OLD[0]);
            json!({"protocolVersion": version, "capabilities": {"tools": {}}, "serverInfo": about})
        }
        "server/discover" => json!({"supportedVersions": [NEW], "capabilities": {"tools": {}}, "ttlMs": 0,
            "cacheScope": "private", "_meta": {"io.modelcontextprotocol/serverInfo": about}}),
        "ping" => json!({}),
        "tools/list" => {
            let desk = Desk::new(library.clone(), reading).map_err(|e| failed(e.to_string()))?;
            let tools: Vec<Value> = tools::all(desk.reading.info.shelf)
                .into_iter()
                .map(|t| json!({"name": t.name, "description": t.about, "inputSchema": t.arguments}))
                .collect();
            let mut list = json!({"tools": tools});
            if alone.is_some() {
                list["ttlMs"] = json!(0);
                list["cacheScope"] = json!("private");
            }
            list
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let done = Desk::new(library.clone(), reading)
                .and_then(|desk| tools::run(&desk, name, &params["arguments"], Some(patience)));
            match done {
                Ok(Output::Text(text)) => json!({"content": [{"type": "text", "text": text}], "isError": false}),
                Ok(Output::Picture(file)) => {
                    let bytes = std::fs::read(&file).map_err(|e| failed(e.to_string()))?;
                    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
                    json!({"content": [{"type": "image", "data": data, "mimeType": "image/png"}], "isError": false})
                }
                Err(e) => json!({"content": [{"type": "text", "text": format!("REFUSED: {e}")}], "isError": true}),
            }
        }
        other => return Err(json!({"code": -32601, "message": format!("Method not found: {other}")})),
    };
    if alone.is_some() {
        result["resultType"] = json!("complete");
    }
    Ok(result)
}
