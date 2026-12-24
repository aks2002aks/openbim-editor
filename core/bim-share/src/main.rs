//! The worksharing server: it keeps each shared project's central copy and
//! tells the editors working on it when someone has synchronised.
//!
//! By default it listens on this machine alone (127.0.0.1). To let other
//! machines on the network reach it, start it with HOST=0.0.0.0 and a
//! PASSWORD: without one, anyone who can reach the port can read and replace
//! the shared projects. The password travels unencrypted unless the server
//! is put behind HTTPS.
//!
//!   cargo run --release -p bim-share        (or: npm run share)
//!   PORT=5185 HOST=127.0.0.1 DATA=server/data PASSWORD=... bim-share
//!
//! With USERS=asha:s3cret,ben:other each person has a password of their own, and
//! nobody can synchronise or check out under another's name.

use bim_share::{accounts, allowed_origin, authorised, valid_name, Store, Taken, Written, MAX_BYTES};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server};

/// What every request handler shares.
struct Shared {
    store: Store,
    password: String,
    /// People with a password of their own, if the server was given a list of them.
    users: std::collections::BTreeMap<String, String>,
    origins: Vec<String>,
    /// The editors listening for each project, by name.
    listeners: Mutex<HashMap<String, Vec<Sender<String>>>>,
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("a header this server writes is plain text")
}

/// Send a JSON answer.
fn send(request: Request, status: u16, body: String, cors: &[Header]) {
    let mut response = Response::from_string(body).with_status_code(status).with_header(header("Content-Type", "application/json")).with_header(header("Cache-Control", "no-store"));
    for h in cors {
        response.add_header(h.clone());
    }
    // A client that has gone away is not an error worth stopping for.
    let _ = request.respond(response);
}

fn error(request: Request, status: u16, message: &str, cors: &[Header]) {
    send(request, status, serde_json::json!({ "error": message }).to_string(), cors);
}

fn handle(mut request: Request, shared: &Shared) {
    let value = |name: &'static str| request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string());
    // Only pages served from this machine may call the server from a browser, unless ORIGINS lists others.
    let origin = value("Origin");
    let cors: Vec<Header> = match origin.as_deref().filter(|o| allowed_origin(o, &shared.origins)) {
        Some(o) => vec![
            header("Access-Control-Allow-Origin", o),
            header("Vary", "Origin"),
            header("Access-Control-Allow-Methods", "GET, PUT, OPTIONS"),
            header("Access-Control-Allow-Headers", "Content-Type, Authorization"),
        ],
        None => vec![],
    };
    if origin.is_some() && cors.is_empty() {
        return error(request, 403, "This page may not use the worksharing server.", &cors);
    }
    if *request.method() == Method::Options {
        let mut response = Response::empty(204);
        for h in &cors {
            response.add_header(h.clone());
        }
        let _ = request.respond(response);
        return;
    }
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let parts: Vec<&str> = path.split('/').collect();
    let (kind, name) = match parts.as_slice() {
        ["", "api", kind, name] if valid_name(name) => (*kind, name.to_string()),
        _ => return error(request, 404, "Not found. A project name is letters, digits, dashes and underscores.", &cors),
    };

    if kind == "events" && *request.method() == Method::Get {
        // A stream that says when the central copy changes. It carries no project data, so it asks for no password.
        let (tx, rx) = channel::<String>();
        shared.listeners.lock().unwrap().entry(name).or_default().push(tx);
        let mut out = request.into_writer();
        let mut head = String::from("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n");
        for h in &cors {
            head += &format!("{}: {}\r\n", h.field.as_str(), h.value);
        }
        head += "\r\n: connected\n\n";
        if out.write_all(head.as_bytes()).and_then(|_| out.flush()).is_err() {
            return;
        }
        loop {
            // A word every so often keeps the connection from being dropped as idle, and finds out when the editor has gone.
            let line = match rx.recv_timeout(Duration::from_secs(25)) {
                Ok(event) => format!("data: {event}\n\n"),
                Err(RecvTimeoutError::Timeout) => ": still here\n\n".to_string(),
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if out.write_all(line.as_bytes()).and_then(|_| out.flush()).is_err() {
                return;
            }
        }
    }

    if kind != "project" && kind != "locks" {
        return error(request, 404, "Not found.", &cors);
    }
    // With a password set, reading and writing projects needs it.
    let given = value("Authorization").unwrap_or_default();
    let given = given.strip_prefix("Bearer ").unwrap_or(&given).to_string();
    // To read, any account's password (or the shared one) will do; who is writing is checked once the request is read.
    if !authorised(&shared.users, &shared.password, &given, None) {
        return error(request, 401, if shared.users.is_empty() { "This server needs its password. Give it in the Worksharing dialog." } else { "This server needs your own password. Give your name and password in the Worksharing dialog." }, &cors);
    }
    let may_act = |user: &str| authorised(&shared.users, &shared.password, &given, Some(user));
    if kind == "locks" {
        // Who has checked out what: read by everyone, changed by taking and giving back.
        let answer = |locks: &std::collections::BTreeMap<String, String>, held: &[String]| serde_json::json!({ "locks": locks, "held": held }).to_string();
        return match request.method() {
            Method::Get => match shared.store.locks(&name) {
                Ok(locks) => send(request, 200, answer(&locks, &[]), &cors),
                Err(e) => {
                    eprintln!("{e}");
                    error(request, 500, "The server could not do that.", &cors)
                }
            },
            Method::Put => {
                #[derive(serde::Deserialize)]
                struct Ask {
                    #[serde(default)]
                    user: String,
                    #[serde(default)]
                    take: Vec<String>,
                    #[serde(default)]
                    give: Vec<String>,
                }
                let mut body = String::new();
                if request.as_reader().take(1_000_000).read_to_string(&mut body).is_err() {
                    return error(request, 400, "The request was not JSON.", &cors);
                }
                let Ok(ask) = serde_json::from_str::<Ask>(&body) else { return error(request, 400, "The request was not JSON.", &cors) };
                if !may_act(&ask.user) {
                    return error(request, 403, "That password is not that person's: nobody checks out under another's name.", &cors);
                }
                match shared.store.change_locks(&name, &ask.user, &ask.take, &ask.give) {
                    Ok(Taken::Done(locks)) => {
                        let event = serde_json::json!({ "locks": true, "user": ask.user }).to_string();
                        if let Some(list) = shared.listeners.lock().unwrap().get_mut(&name) {
                            list.retain(|tx| tx.send(event.clone()).is_ok());
                        }
                        send(request, 200, answer(&locks, &[]), &cors)
                    }
                    Ok(Taken::Held(locks, held)) => send(request, 409, answer(&locks, &held), &cors),
                    Err(message) => error(request, 400, &message, &cors),
                }
            }
            _ => error(request, 405, "Not supported.", &cors),
        };
    }
    match request.method() {
        Method::Get => match shared.store.read(&name) {
            Ok(Some(central)) => send(request, 200, central, &cors),
            Ok(None) => error(request, 404, &format!("There is no shared project called {name}."), &cors),
            Err(e) => {
                eprintln!("{e}");
                error(request, 500, "The server could not do that.", &cors)
            }
        },
        Method::Put => {
            let mut body = String::new();
            match request.as_reader().take(MAX_BYTES + 1).read_to_string(&mut body) {
                Ok(n) if n as u64 > MAX_BYTES => return error(request, 413, "The project is larger than this server accepts.", &cors),
                Ok(_) => {}
                Err(_) => return error(request, 400, "The request was not JSON.", &cors),
            }
            let writer = serde_json::from_str::<serde_json::Value>(&body).ok().and_then(|v| v.get("user").and_then(|u| u.as_str()).map(str::to_string)).unwrap_or_default();
            if !may_act(&writer) {
                return error(request, 403, "That password is not that person's: nobody synchronises under another's name.", &cors);
            }
            let saved = httpdate::fmt_http_date(std::time::SystemTime::now());
            match shared.store.write(&name, &body, &saved) {
                Ok(Written::Saved(revision)) => {
                    let user = serde_json::from_str::<serde_json::Value>(&body).ok().and_then(|v| v.get("user").and_then(|u| u.as_str()).map(str::to_string)).unwrap_or_else(|| "someone".into());
                    let event = serde_json::json!({ "revision": revision, "user": user }).to_string();
                    // Tell everyone listening; those who have gone are forgotten.
                    if let Some(list) = shared.listeners.lock().unwrap().get_mut(&name) {
                        list.retain(|tx| tx.send(event.clone()).is_ok());
                    }
                    send(request, 200, serde_json::json!({ "revision": revision }).to_string(), &cors)
                }
                // Someone else synchronised first: the sender must take their work in before sending its own.
                Ok(Written::Stale(central)) => send(request, 409, central, &cors),
                // It changes what someone else has checked out.
                Ok(Written::Held(reason)) => error(request, 423, &reason, &cors),
                Err(message) => error(request, 400, &message, &cors),
            }
        }
        _ => error(request, 405, "Not supported.", &cors),
    }
}

fn main() {
    let env = |name: &str, fallback: &str| std::env::var(name).unwrap_or_else(|_| fallback.to_string());
    let (host, port) = (env("HOST", "127.0.0.1"), env("PORT", "5185"));
    let shared = Arc::new(Shared {
        store: Store::new(env("DATA", "server/data")),
        password: env("PASSWORD", ""),
        users: accounts(&env("USERS", "")),
        origins: env("ORIGINS", "").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        listeners: Mutex::new(HashMap::new()),
    });
    let server = match Server::http(format!("{host}:{port}")) {
        Ok(server) => server,
        Err(e) => {
            eprintln!("The worksharing server could not start on {host}:{port}: {e}");
            std::process::exit(1);
        }
    };
    println!("Worksharing server on http://{host}:{port}, projects kept in {}", shared.store.dir().display());
    if host != "127.0.0.1" && host != "localhost" {
        println!("{}", if !shared.users.is_empty() { "It is reachable from other machines; each person needs their own password." } else if shared.password.is_empty() { "It is reachable from other machines and has no password: set PASSWORD to require one." } else { "It is reachable from other machines; projects need the password." });
    }
    for request in server.incoming_requests() {
        // A thread a request: a listening editor holds its own for as long as it listens.
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || handle(request, &shared));
    }
}
