//! Requests in, answers out: which address does what, and who may ask.

use crate::app::{hold, host_name, no, text, Answer, App, Fail, MAX_BYTES};
use crate::data::{now, Role};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server};

pub struct Web {
    pub app: Arc<App>,
    /// The built editor. None: only the server's own addresses answer.
    pub pages: Option<PathBuf>,
    /// The address on this machine to listen on.
    pub host: String,
    pub port: u16,
    /// Whether a proxy in front of the server says who is asking, in X-Forwarded-For.
    pub proxied: bool,
    /// The ports the MCP server has, or had until a moment ago, of its own.
    mcp: Mutex<HashMap<u16, Arc<Door>>>,
}

/// A port of the MCP server's own. One that was shut goes on answering for a minute that it is, so that a
/// client whose connection is still open is told and not left waiting.
struct Door {
    server: Server,
    /// When it was shut, in seconds; 0 while it is open.
    shut: AtomicU64,
}

const COOKIE: &str = "openbim_session";

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("a header this server writes is plain text")
}

fn value(request: &Request, name: &'static str) -> Option<String> {
    request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string())
}

fn send(request: Request, status: u16, kind: &str, body: Vec<u8>, more: &[(&str, String)]) {
    let mut response = Response::from_data(body).with_status_code(status).with_header(header("Content-Type", kind));
    for (name, value) in [("X-Content-Type-Options", "nosniff"), ("X-Frame-Options", "DENY"), ("Referrer-Policy", "same-origin")] {
        response.add_header(header(name, value));
    }
    for (name, value) in more {
        response.add_header(header(name, value));
    }
    // A client that has gone away is not an error worth stopping for.
    let _ = request.respond(response);
}

fn body(request: &mut Request, most: u64) -> Result<String, Fail> {
    let mut out = String::new();
    match request.as_reader().take(most + 1).read_to_string(&mut out) {
        Ok(n) if n as u64 > most => no(413, "That is larger than this server accepts."),
        Ok(_) => Ok(out),
        Err(_) => no(400, "The request could not be read."),
    }
}

impl Web {
    pub fn new(app: Arc<App>, pages: Option<PathBuf>, host: String, port: u16, proxied: bool) -> Arc<Self> {
        Arc::new(Web { app, pages, host, port, proxied, mcp: Default::default() })
    }

    /// Answer everything that comes to `server`, each request on a thread of its own: somebody with a project
    /// open keeps one for as long as it is.
    pub fn serve(self: &Arc<Self>, server: Arc<Server>) {
        for request in server.incoming_requests() {
            let web = Arc::clone(self);
            std::thread::spawn(move || web.handle(request, false));
        }
    }

    fn mind(self: &Arc<Self>, port: u16, door: &Door) {
        loop {
            match door.server.recv_timeout(Duration::from_secs(2)) {
                Ok(Some(request)) if door.shut.load(Ordering::SeqCst) > 0 => self.fail(request, Fail(404, "The MCP server is no longer here. See Settings, MCP server.".into())),
                Ok(Some(request)) => {
                    let web = Arc::clone(self);
                    std::thread::spawn(move || web.handle(request, true));
                }
                Ok(None) | Err(_) => {}
            }
            // Looked at again with the list in hand, since it may just have been opened anew.
            let mut doors = hold(&self.mcp);
            let shut = door.shut.load(Ordering::SeqCst);
            if shut > 0 && now() >= shut + 60 {
                doors.remove(&port);
                return;
            }
        }
    }

    /// Open, move or close the MCP server's own port, as the settings say.
    pub fn place_mcp(self: &Arc<Self>, enabled: bool, port: Option<u16>) -> Result<(), Fail> {
        let wanted = port.filter(|p| enabled && *p != self.port);
        let mut doors = hold(&self.mcp);
        // The new port first: if it cannot be had, the old one stays.
        if let Some(port) = wanted {
            if let Some(door) = doors.get(&port) {
                door.shut.store(0, Ordering::SeqCst);
            } else {
                let server = Server::http((self.host.as_str(), port)).map_err(|e| Fail(409, format!("Port {port} could not be opened: {e}.")))?;
                let door = Arc::new(Door { server, shut: AtomicU64::new(0) });
                doors.insert(port, Arc::clone(&door));
                let web = Arc::clone(self);
                std::thread::spawn(move || web.mind(port, &door));
            }
        }
        for (_, door) in doors.iter().filter(|(p, _)| Some(**p) != wanted) {
            let _ = door.shut.compare_exchange(0, now(), Ordering::SeqCst, Ordering::SeqCst);
        }
        Ok(())
    }

    fn handle(self: &Arc<Self>, mut request: Request, only_mcp: bool) {
        let path = request.url().split('?').next().unwrap_or("").to_string();
        let host = value(&request, "Host").unwrap_or_default().to_ascii_lowercase();
        let local = matches!(host_name(&host), "localhost" | "127.0.0.1" | "[::1]");
        // For one person nobody signs in, so only this machine, under its own name, may ask at all. That also
        // stops a web page elsewhere that has had its name pointed here.
        if self.app.individual() && !local {
            return self.fail(request, Fail(403, "This server is set up for individual use, on its own computer only.".into()));
        }
        // A page from another site may not act here in the name of whoever is signed in.
        if let Some(origin) = value(&request, "Origin").filter(|_| *request.method() != Method::Get) {
            let own = origin.split_once("://").is_some_and(|(_, h)| h.eq_ignore_ascii_case(&host)) || origin.eq_ignore_ascii_case(&self.app.url());
            if !own {
                return self.fail(request, Fail(403, "This page may not use the server.".into()));
            }
        }
        if path == "/mcp" {
            return self.mcp(request);
        }
        if only_mcp {
            return self.fail(request, Fail(404, "Only the MCP server is here, at /mcp.".into()));
        }
        let Some(api) = path.strip_prefix("/api/") else { return self.page(request, &path) };
        let token = value(&request, "Cookie").and_then(|c| c.split(';').find_map(|p| p.trim().strip_prefix(COOKIE)?.strip_prefix('=').map(str::to_string)));
        let from = self.asker(&request);
        let me = self.app.person(token.as_deref());
        let parts: Vec<&str> = api.split('/').collect();
        if let (Method::Get, ["live", id], Some(me)) = (request.method(), parts.as_slice(), &me) {
            return self.follow(request, me, id);
        }
        // Several megabytes, sent as they are kept.
        if let (Method::Get, ["projects", id, "shapes"], Some(me)) = (request.method(), parts.as_slice(), &me) {
            return match self.app.shapes(me, id) {
                Ok(found) => send(request, 200, "application/json", found.unwrap_or_else(|| "null".into()).into_bytes(), &[("Cache-Control", "no-store".into())]),
                Err(f) => self.fail(request, f),
            };
        }
        let ask = if matches!(request.method(), Method::Post) {
            // A form on another site cannot send this kind of content.
            if !value(&request, "Content-Type").is_some_and(|t| t.starts_with("application/json")) {
                return self.fail(request, Fail(415, "Send JSON.".into()));
            }
            // Only somebody who is signed in may send something large.
            match body(&mut request, if me.is_some() { MAX_BYTES } else { 64 * 1024 }).map(|b| if b.is_empty() { Ok(Value::Null) } else { serde_json::from_str::<Value>(&b) }) {
                Ok(Ok(v)) => v,
                Ok(Err(_)) => return self.fail(request, Fail(400, "That is not JSON.".into())),
                Err(f) => return self.fail(request, f),
            }
        } else {
            Value::Null
        };
        let method = request.method().clone();
        let mut signs_in: Option<String> = None;
        match self.route(&method, &parts, me.as_deref(), token.as_deref(), &from, &ask, &mut signs_in) {
            Ok(answer) => {
                let mut more = vec![("Cache-Control", "no-store".to_string())];
                let secure = if self.app.url().starts_with("https://") { "; Secure" } else { "" };
                if let Some(token) = signs_in {
                    more.push(("Set-Cookie", format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000{secure}")));
                } else if parts == ["logout"] {
                    more.push(("Set-Cookie", format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure}")));
                }
                send(request, 200, "application/json", answer.to_string().into_bytes(), &more)
            }
            Err(f) => self.fail(request, f),
        }
    }

    fn fail(&self, request: Request, f: Fail) {
        let mut more = vec![("Cache-Control", "no-store".to_string())];
        if f.0 == 401 {
            more.push(("WWW-Authenticate", "Bearer".to_string()));
        }
        send(request, f.0, "application/json", json!({ "error": f.1 }).to_string().into_bytes(), &more)
    }

    /// Where a request comes from, for counting how many codes are asked for.
    fn asker(&self, request: &Request) -> String {
        let forwarded = if self.proxied { value(request, "X-Forwarded-For").and_then(|f| f.rsplit(',').next().map(|s| s.trim().chars().take(64).collect())) } else { None };
        forwarded.unwrap_or_else(|| request.remote_addr().map(|a| a.ip().to_string()).unwrap_or_default())
    }

    #[allow(clippy::too_many_arguments)]
    fn route(self: &Arc<Self>, method: &Method, parts: &[&str], me: Option<&str>, token: Option<&str>, from: &str, ask: &Value, signs_in: &mut Option<String>) -> Answer {
        let app = &self.app;
        let done = || Ok(json!({ "ok": true }));
        match (method, parts) {
            (Method::Get, ["status"]) => return Ok(app.status(me)),
            (Method::Post, ["setup", step]) => {
                let fresh = app.read(|d| d.setup.is_none());
                if !fresh && !app.individual() {
                    return no(409, "This server is set up already.");
                }
                // On a server that is still open to whoever comes first, the code in the link it printed is needed.
                if fresh && !crate::secret::same(text(ask, "setupCode"), &app.setup_code) {
                    return no(403, "Open the setup link shown where the server was started: it carries the setup code.");
                }
                return match *step {
                    "check" => done(),
                    "individual" if self.host != "127.0.0.1" && self.host != "localhost" && self.host != "::1" => no(400, "This server is open to other machines, and individual use has no sign-in. Choose organisation, or start it without HOST."),
                    "individual" => app.set_up_individual(),
                    "organisation" => app.set_up_organisation(ask, from),
                    "confirm" => {
                        *signs_in = Some(app.confirm_organisation(text(ask, "code"))?);
                        done()
                    }
                    _ => no(404, "Not found."),
                };
            }
            (Method::Post, ["login"]) => return app.login(text(ask, "email"), from),
            (Method::Post, ["verify"]) => {
                *signs_in = Some(app.verify(text(ask, "email"), text(ask, "code"))?);
                return done();
            }
            _ => {}
        }
        let Some(me) = me else { return no(401, "Sign in first.") };
        let list = |k: &str| -> Vec<String> { ask.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect() };
        match (method, parts) {
            (Method::Post, ["logout"]) => app.sign_out(token, me, ask.get("everywhere").and_then(Value::as_bool) == Some(true)),
            (Method::Post, ["me"]) => app.rename_me(me, text(ask, "name")),
            (Method::Get, ["people"]) => Ok(app.read(|d| json!(d.users.iter().filter(|(e, _)| d.admitted(e)).map(|(e, u)| json!({ "email": e, "name": u.name })).collect::<Vec<_>>()))),
            (Method::Get, ["projects"]) => Ok(json!(app.projects(me))),
            (Method::Post, ["projects"]) => app.create(me, &ask.get("project").unwrap_or(&Value::Null).to_string()),
            (Method::Get, ["projects", id]) => app.details(me, id),
            (Method::Delete, ["projects", id]) => app.delete(me, id),
            (Method::Post, ["projects", id, "shapes"]) => app.keep_shapes(me, id, ask),
            (Method::Post, ["projects", id, "share"]) => app.share(me, id, ask),
            (Method::Get, ["keys"]) => Ok(json!(app.keys(me, false))),
            (Method::Post, ["keys"]) => app.make_key(me, ask),
            (Method::Delete, ["keys", id]) => app.remove_key(me, id),
            (Method::Post, ["live", id, what]) => {
                let role = app.role(me, id)?;
                let conn = text(ask, "conn");
                let room = app.room(id)?;
                let name_of = |e: &str| app.read(|d| d.name_of(e));
                if !hold(&room).is_here(conn, me) {
                    return no(410, "The connection was lost.");
                }
                let refuse = |r: crate::room::Refused| Fail(409, r.0);
                match *what {
                    // The window is closing or loading afresh: its place and its turn to edit are free at once.
                    "bye" => {
                        hold(&room).leave(conn, now());
                        done()
                    }
                    "at" => {
                        let level: String = text(ask, "level").chars().take(200).collect();
                        let mut room = hold(&room);
                        match (ask.get("x").and_then(Value::as_f64), ask.get("y").and_then(Value::as_f64)) {
                            (Some(x), Some(y)) => room.pointer(conn, &level, x, y),
                            _ => room.at(conn, level, list("selection").into_iter().take(500).collect()),
                        }
                        done()
                    }
                    _ if role < Role::Edit => no(403, "You may only view this project. Ask its owner to let you edit it."),
                    "change" => {
                        let patch = serde_json::from_value(ask.get("patch").cloned().unwrap_or(Value::Null)).map_err(|e| Fail(400, format!("That change could not be read: {e}.")))?;
                        let rev = hold(&room).change(me, Some(conn), &name_of(me), &patch, now(), name_of).map_err(refuse)?;
                        Ok(json!({ "rev": rev }))
                    }
                    "mode" => {
                        let on = ask.get("on").and_then(Value::as_bool).unwrap_or(false);
                        app.set_live(me, id, conn, on)
                    }
                    "pen" => hold(&room).give_pen(conn, text(ask, "to")).map_err(refuse).and_then(|()| done()),
                    "check-out" => hold(&room).check_out(me, &list("take"), &list("give"), now(), name_of).map_err(refuse).and_then(|()| done()),
                    "ask" => hold(&room).ask(me, &name_of(me), text(ask, "id")).map_err(refuse).and_then(|()| done()),
                    "answer" => {
                        hold(&room).answer(me, &name_of(me), text(ask, "id"), text(ask, "to"), ask.get("yes").and_then(Value::as_bool) == Some(true), now());
                        done()
                    }
                    _ => no(404, "Not found."),
                }
            }
            (_, ["admin", ..]) if !app.read(|d| d.is_admin(me)) => no(403, "Only an administrator can do that."),
            (Method::Get, ["admin", "keys"]) => Ok(json!(app.keys(me, true))),
            (Method::Get, ["admin"]) => Ok(app.admin()),
            (Method::Post, ["admin", "organisation"]) => app.change_organisation(me, ask),
            (Method::Post, ["admin", "mailbox"]) => app.change_mailbox(me, ask),
            (Method::Post, ["admin", "person"]) => app.change_person(me, ask),
            (Method::Post, ["admin", "mcp"]) => {
                let enabled = ask.get("enabled").and_then(Value::as_bool).unwrap_or(false);
                let port = match ask.get("port") {
                    None | Some(Value::Null) => None,
                    Some(p) => match p.as_u64().filter(|p| (1024..=65535).contains(p)) {
                        Some(p) => Some(p as u16).filter(|p| *p != self.port),
                        None => return no(400, "A port is a number from 1024 to 65535."),
                    },
                };
                self.place_mcp(enabled, port)?;
                app.change_mcp(enabled, port)
            }
            _ => no(404, "Not found."),
        }
    }

    /// Keep somebody up to date with a project, for as long as they have it open.
    fn follow(&self, request: Request, me: &str, id: &str) {
        let joined = self.app.role(me, id).and_then(|role| Ok((role, self.app.room(id)?)));
        let (role, room) = match joined {
            Ok(j) => j,
            Err(f) => return self.fail(request, f),
        };
        self.app.visit(me, id);
        let name = self.app.read(|d| d.name_of(me));
        let agent = self.app.agent_on(id);
        let (conn, events) = hold(&room).join(me, &name, role, agent, now());
        let mut out = request.into_writer();
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nX-Accel-Buffering: no\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n";
        let mut well = out.write_all(head.as_bytes()).is_ok();
        while well {
            // A word every so often keeps the line open, and finds out when somebody has gone.
            let line = match events.recv_timeout(Duration::from_secs(8)) {
                Ok(event) => format!("data: {event}\n\n"),
                Err(RecvTimeoutError::Timeout) => {
                    // A sign-in that has ended ends this too.
                    if !self.app.read(|d| d.admitted(me)) { break }
                    ": still here\n\n".to_string()
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            well = out.write_all(line.as_bytes()).and_then(|()| out.flush()).is_ok();
        }
        hold(&room).leave(&conn, now());
    }

    fn mcp(&self, mut request: Request) {
        if *request.method() == Method::Delete {
            // The client is done with its session.
            if let (Some(s), Some(key)) = (value(&request, "Mcp-Session-Id"), value(&request, "Authorization")) {
                let good = self.app.read(|d| d.key(key.strip_prefix("Bearer ").unwrap_or(""), now()).is_some());
                if good {
                    self.app.agent_left(&s);
                }
            }
            return send(request, 204, "text/plain", vec![], &[]);
        }
        if *request.method() != Method::Post {
            return send(request, 405, "application/json", json!({ "error": "This is the MCP server. AI clients POST to it." }).to_string().into_bytes(), &[("Allow", "POST, DELETE".into())]);
        }
        let bearer = value(&request, "Authorization").and_then(|a| a.strip_prefix("Bearer ").map(|b| b.trim().to_string())).unwrap_or_default();
        let session = value(&request, "Mcp-Session-Id");
        let out = body(&mut request, 4 * 1024 * 1024).and_then(|b| crate::mcp::answer(&self.app, &bearer, session.as_deref(), &b));
        match out {
            Ok((status, text, given)) => {
                let more: Vec<(&str, String)> = std::iter::once(("Cache-Control", "no-store".to_string())).chain(given.map(|g| ("Mcp-Session-Id", g))).collect();
                send(request, status, "application/json", text.into_bytes(), &more)
            }
            Err(f) => self.fail(request, f),
        }
    }

    /// The editor itself.
    fn page(&self, request: Request, path: &str) {
        if !matches!(request.method(), Method::Get | Method::Head) {
            return self.fail(request, Fail(405, "Not supported.".into()));
        }
        let Some(pages) = &self.pages else {
            return send(request, 404, "text/plain; charset=utf-8", b"The editor has not been built. Run: npm run build".to_vec(), &[]);
        };
        // Only plain names, so that no path leads out of the folder.
        let safe = path.split('/').filter(|p| !p.is_empty()).all(|p| !p.starts_with('.') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)));
        let file = if safe && path != "/" { pages.join(path.trim_start_matches('/')) } else { pages.join("index.html") };
        match std::fs::read(&file) {
            Ok(bytes) if safe => {
                // The build gives these files a new name whenever they change.
                let keeps = if path.starts_with("/assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
                send(request, 200, kind(&file), bytes, &[("Cache-Control", keeps.into())])
            }
            _ => send(request, 404, "text/plain; charset=utf-8", b"Not found.".to_vec(), &[]),
        }
    }
}

fn kind(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}
