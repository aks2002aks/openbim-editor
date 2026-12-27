//! The whole server over HTTP: set up with a mailbox, two people signing in with codes, a project shared and
//! drawn on together, and an AI client let in by an access key.

use bim_server::{app::App, web::Web};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A mail server that takes everything and hands over what it was given.
fn mail_server() -> (u16, Receiver<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut out = stream.try_clone().unwrap();
            let mut lines = BufReader::new(stream).lines().map_while(Result::ok);
            let mut to = String::new();
            out.write_all(b"220 test\r\n").unwrap();
            while let Some(line) = lines.next() {
                let answer = if line.starts_with("EHLO") {
                    "250-test\r\n250 AUTH PLAIN LOGIN"
                } else if line.starts_with("AUTH PLAIN ") {
                    use base64::Engine;
                    let said = base64::engine::general_purpose::STANDARD.decode(&line[11..]).unwrap();
                    if said == b"\0no-reply@easykey.com\0right" { "235 ok" } else { "535 bad credentials" }
                } else if line.starts_with("DATA") {
                    out.write_all(b"354 go\r\n").unwrap();
                    let message: Vec<String> = lines.by_ref().take_while(|l| l != ".").collect();
                    use base64::Engine;
                    let at = message.iter().position(|l| l.is_empty()).unwrap();
                    let text = base64::engine::general_purpose::STANDARD.decode(message[at + 1..].concat()).unwrap();
                    tx.send((to.clone(), String::from_utf8(text).unwrap())).unwrap();
                    "250 taken"
                } else {
                    if let Some(t) = line.strip_prefix("RCPT TO:") {
                        to = t.trim_matches(['<', '>']).to_string();
                    }
                    "250 ok"
                };
                if out.write_all(format!("{answer}\r\n").as_bytes()).is_err() || line == "QUIT" {
                    break;
                }
            }
        }
    });
    (port, rx)
}

struct Browser {
    port: u16,
    cookie: Mutex<String>,
}

impl Browser {
    fn new(port: u16) -> Self {
        Browser { port, cookie: Mutex::new(String::new()) }
    }
    fn raw(&self, method: &str, path: &str, more: &str, body: &str) -> (u16, String, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let cookie = self.cookie.lock().unwrap().clone();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: localhost:{}\r\nConnection: close\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{more}\r\n{body}", self.port, body.len()).unwrap();
        let mut all = String::new();
        s.read_to_string(&mut all).unwrap();
        let (head, body) = all.split_once("\r\n\r\n").unwrap();
        if let Some(c) = head.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")) {
            assert!(c.contains("HttpOnly") && c.contains("SameSite=Lax"));
            *self.cookie.lock().unwrap() = c.split(';').next().unwrap().to_string();
        }
        (head[9..12].parse().unwrap(), head.to_string(), body.to_string())
    }
    fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let (status, _, text) = self.raw(method, &format!("/api/{path}"), "", &if body.is_null() { String::new() } else { body.to_string() });
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }
    fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, answer) = self.call(method, path, body);
        assert_eq!(status, 200, "{method} {path}: {answer}");
        answer
    }
    /// Open a project and hear what happens to it.
    fn follow(&self, id: &str) -> (Value, Receiver<Value>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(s, "GET /api/live/{id} HTTP/1.1\r\nHost: localhost:{}\r\nCookie: {}\r\n\r\n", self.port, self.cookie.lock().unwrap()).unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(s).lines().map_while(Result::ok) {
                if let Some(event) = line.strip_prefix("data: ") {
                    if tx.send(serde_json::from_str(event).unwrap()).is_err() {
                        return;
                    }
                }
            }
        });
        (wait(&rx, "hello"), rx)
    }
}

fn wait(rx: &Receiver<Value>, kind: &str) -> Value {
    loop {
        let e: Value = rx.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| panic!("no {kind} came"));
        if e["t"] == kind {
            return e;
        }
    }
}

fn code_in(text: &str) -> String {
    text.lines().map(str::trim).find(|l| l.len() == 6 && l.bytes().all(|b| b.is_ascii_digit())).unwrap().to_string()
}

fn start(tag: &str) -> (u16, Arc<App>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("bim-server-{tag}-{}", bim_server::secret::id()));
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let port = server.server_addr().to_ip().unwrap().port();
    let app = Arc::new(App::open(&dir, None, format!("http://localhost:{port}")).unwrap());
    let web = Web::new(Arc::clone(&app), None, "127.0.0.1".into(), port, false);
    std::thread::spawn(move || web.serve(server));
    (port, app, dir)
}

fn rpc(b: &Browser, key: &str, session: &str, method: &str, params: Value) -> (u16, String, Value) {
    let more = format!("Authorization: Bearer {key}\r\n{}", if session.is_empty() { String::new() } else { format!("Mcp-Session-Id: {session}\r\n") });
    let (status, head, text) = b.raw("POST", "/mcp", &more, &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string());
    (status, head, serde_json::from_str(&text).unwrap_or(Value::Null))
}

#[test]
fn an_organisation_from_setup_to_working_together() {
    let (port, app, dir) = start("org");
    let (smtp, mail) = mail_server();
    let asha = Browser::new(port);
    assert_eq!(asha.ok("GET", "status", Value::Null)["mode"], Value::Null);
    let mut ask = json!({ "name": "EasyKey", "domains": ["@easykey.com", "ssg.com"], "url": format!("http://localhost:{port}"), "adminEmail": "asha@easykey.com", "adminName": "Asha",
        "mailbox": { "host": "127.0.0.1", "port": smtp, "security": "none", "address": "no-reply@easykey.com", "password": "wrong" } });
    assert_eq!(asha.call("POST", "setup/organisation", ask.clone()).0, 403, "it takes the setup code");
    ask["setupCode"] = json!(app.setup_code);
    let (status, why) = asha.call("POST", "setup/organisation", ask.clone());
    assert!(status == 502 && why["error"].as_str().unwrap().contains("password"), "{why}");
    ask["mailbox"]["password"] = json!("right");
    let mut public = ask.clone();
    public["domains"] = json!(["gmail.com"]);
    assert_eq!(asha.call("POST", "setup/organisation", public).0, 400);
    asha.ok("POST", "setup/organisation", ask);
    let (to, text) = mail.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(to, "asha@easykey.com");
    assert_eq!(asha.call("GET", "projects", Value::Null).0, 401, "not set up until the code is typed");
    asha.ok("POST", "setup/confirm", json!({ "setupCode": app.setup_code, "code": code_in(&text) }));
    assert_eq!(asha.ok("GET", "status", Value::Null)["me"]["admin"], true);
    assert_eq!(asha.call("POST", "setup/individual", json!({ "setupCode": app.setup_code })).0, 409, "only once");
    // The password is neither shown nor kept as it is.
    assert!(!asha.ok("GET", "admin", Value::Null).to_string().contains("right") && !std::fs::read_to_string(dir.join("server.json")).unwrap().contains("\"right\""));

    // Ben, of the other domain, signs in; somebody from outside cannot.
    let ben = Browser::new(port);
    assert_eq!(ben.call("POST", "login", json!({ "email": "eve@elsewhere.com" })).0, 403);
    ben.ok("POST", "login", json!({ "email": "Ben@ssg.com" }));
    let (_, text) = mail.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(ben.call("POST", "verify", json!({ "email": "asha@easykey.com", "code": code_in(&text) })).0, 401);
    ben.ok("POST", "verify", json!({ "email": "ben@ssg.com", "code": code_in(&text) }));
    ben.ok("POST", "me", json!({ "name": "Ben" }));
    assert_eq!(ben.call("GET", "admin", Value::Null).0, 403);
    // A page of another site cannot act for him.
    assert_eq!(ben.raw("POST", "/api/me", "Origin: https://evil.example\r\n", r#"{"name":"X"}"#).0, 403);

    // A project of Asha's: Ben sees it only once it is shared.
    let mut house = bim_core::Editor::new("house");
    let level = house.project.levels[0].id.clone();
    let p = bim_core::model::Point::new;
    let (a, b) = (house.add_wall(&level, p(0.0, 0.0), p(5.0, 0.0), None), house.add_wall(&level, p(0.0, 4.0), p(5.0, 4.0), None));
    let id = asha.ok("POST", "projects", json!({ "project": house.project }))["id"].as_str().unwrap().to_string();
    assert_eq!(ben.call("GET", &format!("projects/{id}"), Value::Null).0, 404);
    assert_eq!(asha.call("POST", &format!("projects/{id}/share"), json!({ "people": { "eve@elsewhere.com": "edit" } })).0, 400);
    assert_eq!(asha.call("POST", &format!("projects/{id}/share"), json!({ "people": { "ben@ssg.com": "owner" } })).0, 400);
    asha.ok("POST", &format!("projects/{id}/share"), json!({ "people": { "ben@ssg.com": "edit" }, "notify": true }));
    let (to, text) = mail.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(to == "ben@ssg.com" && text.contains(&format!("/?project={id}")));
    assert_eq!(ben.ok("GET", "projects", Value::Null)[0]["role"], "edit");
    assert_eq!(ben.call("POST", &format!("projects/{id}/share"), json!({ "link": "edit" })).0, 403);

    // The shapes of the file it came from go with it, for those who may open it.
    let shapes = json!({ "v": 1, "project": {}, "sources": {}, "items": [], "positions": "" });
    assert_eq!(asha.ok("GET", &format!("projects/{id}/shapes"), Value::Null), Value::Null);
    assert_eq!(asha.call("POST", &format!("projects/{id}/shapes"), json!({ "v": 2 })).0, 400);
    asha.ok("POST", &format!("projects/{id}/shapes"), shapes.clone());
    assert_eq!(ben.ok("GET", &format!("projects/{id}/shapes"), Value::Null), shapes);
    assert_eq!(Browser::new(port).call("GET", &format!("projects/{id}/shapes"), Value::Null).0, 401);

    // Both open it. Until collaboration starts, only Asha, who came first, can draw.
    let (hello_a, hears_a) = asha.follow(&id);
    let (hello_b, hears_b) = ben.follow(&id);
    let raise = |wall: &str, height: f64| {
        let mut w = serde_json::to_value(house.project.wall(wall).unwrap()).unwrap();
        w["height"] = height.into();
        json!({ "set": { "walls": [w] } })
    };
    let change = |who: &Browser, hello: &Value, patch: Value| who.call("POST", &format!("live/{id}/change"), json!({ "conn": hello["conn"], "patch": patch }));
    assert_eq!(change(&ben, &hello_b, raise(&b, 3.2)).0, 409);
    assert_eq!(change(&asha, &hello_a, raise(&a, 3.1)).0, 200);
    assert_eq!(wait(&hears_b, "patch")["patch"]["set"]["walls"][0]["height"], 3.1);
    assert_eq!(change(&ben, &hello_a, raise(&b, 3.2)).0, 410, "not over somebody else's line");
    asha.ok("POST", &format!("live/{id}/mode"), json!({ "conn": hello_a["conn"], "on": true }));
    assert_eq!(wait(&hears_b, "mode")["live"], true);
    assert_eq!(change(&ben, &hello_b, raise(&b, 3.2)).0, 200);
    let (status, why) = change(&asha, &hello_a, raise(&b, 5.0));
    assert!(status == 409 && why["error"].as_str().unwrap().contains("Ben"), "{why}");

    // Ben's key is his to see and Asha's, as administrator, to see and remove; hers is not his to touch.
    let bens = ben.ok("POST", "keys", json!({ "name": "Codex", "write": true }));
    let hers = asha.ok("POST", "keys", json!({ "name": "Old" }))["id"].as_str().unwrap().to_string();
    assert_eq!(ben.ok("GET", "keys", Value::Null).as_array().unwrap().len(), 1);
    assert_eq!((ben.call("GET", "admin/keys", Value::Null).0, ben.call("DELETE", &format!("keys/{hers}"), Value::Null).0), (403, 404));
    let all = asha.ok("GET", "admin/keys", Value::Null);
    assert!(all.as_array().unwrap().len() == 2 && all.to_string().contains("ben@ssg.com") && !all.to_string().contains(bens["key"].as_str().unwrap().rsplit('_').next().unwrap()));
    for id in [bens["id"].as_str().unwrap(), &hers] {
        asha.ok("DELETE", &format!("keys/{id}"), Value::Null);
    }
    assert!(ben.ok("GET", "keys", Value::Null).as_array().unwrap().is_empty());

    // Asha's AI client: MCP is off at first, and a key is needed.
    let key = asha.ok("POST", "keys", json!({ "name": "Claude", "days": 30, "write": true }))["key"].as_str().unwrap().to_string();
    let cli = Browser::new(port);
    assert_eq!(rpc(&cli, &key, "", "initialize", json!({})).0, 403);
    assert_eq!(asha.call("POST", "admin/mcp", json!({ "enabled": true, "port": 80 })).0, 400);
    asha.ok("POST", "admin/mcp", json!({ "enabled": true, "port": null }));
    assert_eq!(rpc(&cli, "obe_nope_nope", "", "initialize", json!({})).0, 401);
    let (status, head, hi) = rpc(&cli, &key, "", "initialize", json!({ "protocolVersion": "2025-06-18" }));
    assert!(status == 200 && hi["result"]["serverInfo"]["name"] == "openbim-editor");
    let session = head.lines().find_map(|l| l.strip_prefix("Mcp-Session-Id: ")).unwrap().to_string();
    let tool = |name: &str, args: Value| {
        let r = rpc(&cli, &key, &session, "tools/call", json!({ "name": name, "arguments": args })).2["result"].clone();
        (r["isError"] == false, r["content"][0]["text"].as_str().unwrap().to_string())
    };
    let names: Vec<String> = rpc(&cli, &key, &session, "tools/list", json!({})).2["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    assert!(names.contains(&"add_walls".into()) && names.iter().filter(|n| *n == "open_project").count() == 1 && !names.contains(&"save_project".into()));
    assert!(!tool("add_column", json!({ "at": [1, 1] })).0, "no project is open");
    assert!(tool("list_projects", json!({})).1.contains(&id));
    assert!(tool("open_project", json!({ "project": "untitled house" })).0);
    // Everyone who has the project open is told that an AI is at work, and on what, before it is done.
    let opens = wait(&hears_b, "agent");
    assert_eq!((opens["tool"].as_str(), opens["looks"].as_bool(), opens["by"].as_str()), (Some("open_project"), Some(true), Some("Asha (AI)")));
    let (fine, said) = tool("add_window", json!({ "wall": a, "offset": 2.5 }));
    assert_eq!(wait(&hears_b, "agent")["tool"], "add_window");
    assert!(fine, "{said}");
    let seen = loop {
        let e = wait(&hears_b, "patch");
        if e["patch"]["set"]["openings"].is_array() { break e }
    };
    assert_eq!((seen["by"].as_str(), seen["patch"]["set"]["openings"][0]["kind"].as_str()), (Some("Asha (AI)"), Some("window")));
    // Somebody who opens the project between its tools sees that it is there, and hears when it goes.
    assert_eq!((app.agent_on(&id)["tool"].as_str(), app.agent_on(&id)["by"].as_str()), (Some("add_window"), Some("Asha (AI)")));
    let hi = rpc(&cli, &key, "", "initialize", json!({})).2;
    assert!(hi["result"]["instructions"].as_str().unwrap().contains("Do not open the editor in a browser"));
    let seen = rpc(&cli, &key, &session, "tools/call", json!({ "name": "view_project", "arguments": { "from": "top" } })).2;
    assert_eq!(seen["result"]["content"][0]["mimeType"], "image/png");
    // It keeps off what Ben is working on, as Asha has to.
    let (fine, said) = tool("update_element", json!({ "kind": "wall", "id": b, "changes": { "height": 9 } }));
    assert!(!fine && said.contains("Ben"), "{said}");
    assert!(tool("undo", json!({})).0);
    assert!(app.room(&id).unwrap().lock().unwrap().project.openings.is_empty());

    cli.raw("DELETE", "/mcp", &format!("Authorization: Bearer {key}\r\nMcp-Session-Id: {session}\r\n"), "");
    while wait(&hears_b, "agent")["gone"] != true {}
    assert!(app.agent_on(&id).is_null());

    // It is all on disk within a moment, and Ben is sent away when the sharing ends.
    app.tend();
    assert!(std::fs::read_to_string(dir.join(format!("projects/{id}.json"))).unwrap().contains("3.2"));
    asha.ok("POST", &format!("projects/{id}/share"), json!({ "people": { "ben@ssg.com": null } }));
    wait(&hears_b, "gone");
    assert_eq!(change(&ben, &hello_b, raise(&b, 3.3)).0, 404);
    drop(hears_a);

    // Blocked, he is out at once, and his codes no longer come.
    asha.ok("POST", "admin/person", json!({ "email": "ben@ssg.com", "blocked": true }));
    assert_eq!(ben.call("GET", "projects", Value::Null).0, 401);
    assert_eq!(asha.call("POST", "admin/person", json!({ "email": "asha@easykey.com", "blocked": true })).0, 400);
    // A removed key stops working.
    let kid = asha.ok("GET", "keys", Value::Null)[0]["id"].as_str().unwrap().to_string();
    asha.ok("DELETE", &format!("keys/{kid}"), Value::Null);
    assert_eq!(rpc(&cli, &key, &session, "tools/list", json!({})).0, 401);

    // Started again from its files, everybody and everything is still there.
    let again = App::open(&dir, None, String::new()).unwrap();
    assert_eq!(again.projects("asha@easykey.com").len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn one_person_needs_no_sign_in_but_only_on_their_own_computer() {
    let (port, app, dir) = start("solo");
    let me = Browser::new(port);
    assert_eq!(me.call("POST", "setup/individual", json!({ "setupCode": "guess" })).0, 403);
    me.ok("POST", "setup/individual", json!({ "setupCode": app.setup_code }));
    assert_eq!(me.ok("GET", "status", Value::Null)["me"]["email"], "you");
    let project = bim_core::Editor::new("x").project;
    let id = me.ok("POST", "projects", json!({ "project": project }))["id"].as_str().unwrap().to_string();
    assert_eq!(me.call("POST", &format!("projects/{id}/share"), json!({ "link": "edit" })).0, 409);
    // Under another name, as through a tunnel or a page that points its own name here, nothing answers.
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET /api/projects HTTP/1.1\r\nHost: evil.example\r\nConnection: close\r\n\r\n").unwrap();
    let mut all = String::new();
    s.read_to_string(&mut all).unwrap();
    assert!(all.starts_with("HTTP/1.1 403"));
    // Later an organisation: the projects go to its first administrator, and signing in is needed.
    let (smtp, mail) = mail_server();
    me.ok("POST", "setup/organisation", json!({ "name": "SSG", "domains": ["ssg.com"], "url": format!("http://localhost:{port}"), "adminEmail": "asha@ssg.com", "adminName": "Asha",
        "mailbox": { "host": "127.0.0.1", "port": smtp, "security": "none", "address": "no-reply@easykey.com", "password": "right" } }));
    let (_, text) = mail.recv_timeout(Duration::from_secs(5)).unwrap();
    me.ok("POST", "setup/confirm", json!({ "code": code_in(&text) }));
    assert_eq!(me.ok("GET", "projects", Value::Null)[0]["id"], id.as_str());
    assert_eq!(Browser::new(port).call("GET", "projects", Value::Null).0, 401);
    let _ = std::fs::remove_dir_all(dir);
}
