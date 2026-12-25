//! `bim-mcp [folder] [--live [port]]`: serve the Model Context Protocol on standard input and output for the
//! project files in a folder (the current one if none is given). Each line in is one JSON-RPC message; each
//! line out is its answer.
//!
//! With `--live`, it also listens on this machine only (127.0.0.1, port 5186 unless another is given) so that
//! an editor open in a browser here can show each change as it is made, and hand back what is drawn by hand.

use bim_mcp::{local_origin, Server};
use std::io::{BufRead, Read, Write};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Response};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let live = args.iter().position(|a| a == "--live").map(|at| args.get(at + 1).and_then(|p| p.parse::<u16>().ok()).unwrap_or(5186));
    let root = args.iter().find(|a| !a.starts_with("--") && a.parse::<u16>().is_err()).map_or_else(|| std::env::current_dir().unwrap_or_default(), std::path::PathBuf::from);
    if !root.is_dir() {
        eprintln!("bim-mcp: {} is not a folder", root.display());
        std::process::exit(2);
    }
    eprintln!("bim-mcp: serving project files in {}", root.display());
    let server = Arc::new(Mutex::new(Server::new(root)));
    if let Some(port) = live {
        match tiny_http::Server::http(("127.0.0.1", port)) {
            Ok(http) => {
                eprintln!("bim-mcp: live link on http://127.0.0.1:{port} (this machine only)");
                let shared = Arc::clone(&server);
                std::thread::spawn(move || {
                    for request in http.incoming_requests() {
                        answer(&shared, request);
                    }
                });
            }
            // Another session may hold the port; the tools still work, only without the live view.
            Err(e) => eprintln!("bim-mcp: no live link, port {port} could not be opened: {e}"),
        }
    }
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(message) => server.lock().unwrap_or_else(|e| e.into_inner()).handle(&message),
            Err(e) => Some(serde_json::json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": format!("Not valid JSON: {e}") } })),
        };
        if let Some(reply) = reply {
            if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    }
}

/// One request on the live link: where the project stands, the project itself, or the editor's copy of it.
fn answer(server: &Mutex<Server>, mut request: tiny_http::Request) {
    let header = |name: &str, value: &str| Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("a valid header");
    let origin = request.headers().iter().find(|h| h.field.equiv("Origin")).map(|h| h.value.as_str().to_string());
    // A page from anywhere but this machine is turned away, whatever it asks.
    if origin.as_deref().is_some_and(|o| !local_origin(o)) {
        let _ = request.respond(Response::from_string("This page may not use the live link.").with_status_code(403));
        return;
    }
    let mut headers = vec![header("Cache-Control", "no-store"), header("Content-Type", "application/json")];
    if let Some(origin) = &origin {
        headers.extend([header("Access-Control-Allow-Origin", origin), header("Vary", "Origin"), header("Access-Control-Allow-Methods", "GET, PUT, OPTIONS"), header("Access-Control-Allow-Headers", "Content-Type")]);
    }
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let (status, body) = match (request.method(), path.as_str()) {
        (Method::Options, _) => (204, String::new()),
        (Method::Get, "/live") => (200, server.lock().unwrap_or_else(|e| e.into_inner()).live_state().to_string()),
        (Method::Get, "/project") => (200, server.lock().unwrap_or_else(|e| e.into_inner()).project_json()),
        (Method::Put, "/project") => {
            let mut json = String::new();
            // A project is a few megabytes at most; more than that is not one.
            match request.as_reader().take(64 << 20).read_to_string(&mut json) {
                Ok(_) => match server.lock().unwrap_or_else(|e| e.into_inner()).take_from_editor(&json) {
                    Ok(version) => (200, serde_json::json!({ "version": version }).to_string()),
                    Err(e) => (400, serde_json::json!({ "error": e }).to_string()),
                },
                Err(e) => (400, serde_json::json!({ "error": e.to_string() }).to_string()),
            }
        }
        _ => (404, serde_json::json!({ "error": "Not found." }).to_string()),
    };
    let mut response = Response::from_string(body).with_status_code(status);
    for h in headers {
        response.add_header(h);
    }
    let _ = request.respond(response);
}
