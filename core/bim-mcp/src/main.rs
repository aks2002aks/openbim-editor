//! `bim-mcp [folder]`: serve the Model Context Protocol on standard input and output for the project files in
//! a folder (the current one if none is given). Each line in is one JSON-RPC message; each line out is its answer.

use std::io::{BufRead, Write};

fn main() {
    let root = std::env::args().nth(1).map_or_else(|| std::env::current_dir().unwrap_or_default(), std::path::PathBuf::from);
    if !root.is_dir() {
        eprintln!("bim-mcp: {} is not a folder", root.display());
        std::process::exit(2);
    }
    eprintln!("bim-mcp: serving project files in {}", root.display());
    let mut server = bim_mcp::Server::new(root);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(message) => server.handle(&message),
            Err(e) => Some(serde_json::json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": format!("Not valid JSON: {e}") } })),
        };
        if let Some(answer) = answer {
            if writeln!(out, "{answer}").and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    }
}
