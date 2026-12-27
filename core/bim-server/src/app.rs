//! The server’s state, and the rules every request goes by.

use crate::data::*;
use crate::mail::{self, Mailbox};
use crate::room::Room;
use crate::secret::{self, Vault};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// The most a project may be, in bytes.
pub const MAX_BYTES: u64 = 50 * 1024 * 1024;

/// Why a request was turned down: the status to answer with, and the reason in words.
#[derive(Debug)]
pub struct Fail(pub u16, pub String);
pub type Answer = Result<Value, Fail>;
pub fn no<T>(status: u16, why: impl Into<String>) -> Result<T, Fail> {
    Err(Fail(status, why.into()))
}

/// Lock, whatever became of whoever held it last.
pub fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// An organisation being set up: kept until the first administrator proves the mailbox works by typing the code.
struct Pending {
    setup: Setup,
    admin: String,
    name: String,
}

pub struct App {
    dir: PathBuf,
    data: Mutex<Data>,
    unsaved: Mutex<bool>,
    vault: Vault,
    codes: Mutex<Codes>,
    pending: Mutex<Option<Pending>>,
    /// Asked for when the server is set up, so that only whoever started it can: it is in the link it prints.
    pub setup_code: String,
    rooms: Mutex<HashMap<String, Arc<Mutex<Room>>>>,
    pub agents: Mutex<HashMap<String, Arc<Mutex<crate::mcp::Agent>>>>,
    /// What each AI client last did, by its session.
    pub at_work: Mutex<HashMap<String, crate::mcp::AtWork>>,
    /// Where the server is reached on this machine, for individual use.
    pub local_url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrganisationAsk {
    name: String,
    domains: Vec<String>,
    url: String,
}

impl App {
    pub fn open(dir: impl Into<PathBuf>, secret: Option<&str>, local_url: String) -> std::io::Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(dir.join("projects"))?;
        let data: Data = match std::fs::read_to_string(dir.join("server.json")) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| std::io::Error::other(format!("{} is damaged: {e}", dir.join("server.json").display())))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(e),
        };
        let vault = Vault::open(&dir, secret)?;
        Ok(App { vault, data: Mutex::new(data), unsaved: Mutex::new(false), codes: Default::default(), pending: Default::default(), setup_code: secret::token()[..24].to_string(), rooms: Default::default(), agents: Default::default(), at_work: Default::default(), dir, local_url })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Look at the records.
    pub fn read<T>(&self, f: impl FnOnce(&Data) -> T) -> T {
        f(&hold(&self.data))
    }

    /// Change the records, and keep them at once. What `f` turns down must be left unchanged.
    pub fn write<T>(&self, f: impl FnOnce(&mut Data) -> Result<T, Fail>) -> Result<T, Fail> {
        let mut data = hold(&self.data);
        let out = f(&mut data)?;
        self.keep(&data)?;
        Ok(out)
    }

    fn keep(&self, data: &Data) -> Result<(), Fail> {
        let text = serde_json::to_string_pretty(data).map_err(|e| Fail(500, e.to_string()))?;
        secret::write_private(&self.dir.join("server.json"), text.as_bytes()).map_err(|e| {
            eprintln!("The server's records could not be written: {e}");
            Fail(500, "The server could not save that.".into())
        })
    }

    /// Note something that need not be kept this instant, such as when somebody was last seen.
    pub fn note(&self, f: impl FnOnce(&mut Data)) {
        f(&mut hold(&self.data));
        *hold(&self.unsaved) = true;
    }

    // ---- setting up ------------------------------------------------------

    pub fn individual(&self) -> bool {
        self.read(|d| d.setup == Some(Setup::Individual))
    }

    /// Where people reach this server.
    pub fn url(&self) -> String {
        self.read(|d| match &d.setup {
            Some(Setup::Organisation { url, .. }) => url.clone(),
            _ => self.local_url.clone(),
        })
    }

    pub fn set_up_individual(&self) -> Answer {
        self.write(|d| {
            if d.setup.is_some() {
                return no(409, "This server is set up already.");
            }
            d.setup = Some(Setup::Individual);
            d.users.insert(SOLO.into(), User { name: "You".into(), admin: true, blocked: false, joined: now(), seen: now() });
            Ok(json!({ "ok": true }))
        })
    }

    /// The first half of setting up an organisation: everything is checked, and a code is sent to the first
    /// administrator through the no-reply mailbox. That it arrives proves both.
    pub fn set_up_organisation(&self, ask: &Value, from: &str) -> Answer {
        if self.read(|d| matches!(d.setup, Some(Setup::Organisation { .. }))) {
            return no(409, "This server is set up already.");
        }
        let (name, domains, url) = organisation(ask)?;
        let mailbox = self.mailbox(ask.get("mailbox").unwrap_or(&Value::Null), None)?;
        let admin = mail::address(text(ask, "adminEmail")).ok_or_else(|| Fail(400, "Give the first administrator's email address.".into()))?;
        if !domains.contains(admin.split('@').nth(1).unwrap_or("")) {
            return no(400, "The first administrator's email has to be at one of the organisation's domains.");
        }
        let code = hold(&self.codes).make(&admin, from, now()).map_err(|e| Fail(429, e))?;
        let sent = mail::send(&mailbox, &name, &admin, &format!("{code} is your code to set up OpenBIM Editor"), &code_text(&code, &name));
        if let Err(why) = sent {
            hold(&self.codes).forget(&admin);
            return no(502, why);
        }
        let mailbox = Mailbox { password: self.vault.lock(&mailbox.password), ..mailbox };
        *hold(&self.pending) = Some(Pending { setup: Setup::Organisation { name, domains, url, mailbox }, admin: admin.clone(), name: clean(text(ask, "adminName")) });
        Ok(json!({ "sent": admin }))
    }

    /// The second half. Returns the administrator's sign-in.
    pub fn confirm_organisation(&self, code: &str) -> Result<String, Fail> {
        let mut pending = hold(&self.pending);
        let Some(p) = pending.as_ref() else { return no(409, "Start the setup again.") };
        hold(&self.codes).check(&p.admin, code, now()).map_err(|e| Fail(401, e))?;
        let token = self.write(|d| {
            if matches!(d.setup, Some(Setup::Organisation { .. })) {
                return no(409, "This server is set up already.");
            }
            d.setup = Some(p.setup.clone());
            // Coming from individual use, that person's projects are the administrator's now.
            d.users.remove(SOLO);
            d.keys.retain(|_, k| k.email != SOLO);
            for meta in d.projects.values_mut().filter(|m| m.owner == SOLO) {
                meta.owner = p.admin.clone();
            }
            d.users.insert(p.admin.clone(), User { name: p.name.clone(), admin: true, blocked: false, joined: now(), seen: now() });
            Ok(sign_in(d, &p.admin))
        })?;
        *pending = None;
        drop(pending);
        self.refresh_rooms();
        Ok(token)
    }

    /// A mailbox as asked for, its password plain. `was` supplies the password when none is typed.
    fn mailbox(&self, ask: &Value, was: Option<&Mailbox>) -> Result<Mailbox, Fail> {
        let mut m: Mailbox = serde_json::from_value(ask.clone()).map_err(|_| Fail(400, "Give the mail server, its port and the no-reply address.".into()))?;
        m.host = m.host.trim().to_ascii_lowercase();
        if m.host.is_empty() || m.host.len() > 253 || !m.host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.:".contains(&b)) || m.port == 0 {
            return no(400, "Give the mail server's name, such as smtp.example.com, and its port.");
        }
        if !["tls", "starttls", "none"].contains(&m.security.as_str()) {
            return no(400, "Choose how the connection to the mail server is encrypted.");
        }
        m.address = mail::address(&m.address).ok_or_else(|| Fail(400, "The no-reply address is not an email address.".into()))?;
        if m.username.contains(['\r', '\n', '\0']) || m.password.contains(['\r', '\n', '\0']) {
            return no(400, "The mailbox's user name or password has a character it cannot have.");
        }
        if m.password.is_empty() {
            if let Some(was) = was {
                // Kept only for the same server and account, so that a kept password is never sent somewhere new.
                if (&was.host, was.port, &was.security, &was.address, &was.username) != (&m.host, m.port, &m.security, &m.address, &m.username) {
                    return no(400, "Type the mailbox password again: the mail server or account has changed.");
                }
                m.password = self.vault.unlock(&was.password).unwrap_or_default();
            }
        }
        Ok(m)
    }

    /// Send a mail in the organisation's name.
    fn send(&self, to: &str, subject: &str, body: &str) -> Result<(), Fail> {
        let Some(Setup::Organisation { name, mailbox, .. }) = self.read(|d| d.setup.clone()) else { return no(409, "This server sends no email.") };
        let password = self.vault.unlock(&mailbox.password).ok_or_else(|| Fail(500, "The mailbox password cannot be read any more. An administrator has to type it again.".into()))?;
        mail::send(&Mailbox { password, ..mailbox }, &name, to, subject, body).map_err(|e| {
            eprintln!("Mail to {to} was not sent: {e}");
            Fail(502, e)
        })
    }

    // ---- signing in ------------------------------------------------------

    pub fn login(&self, email: &str, from: &str) -> Answer {
        let Some(email) = mail::address(email) else { return no(400, "Type your work email address.") };
        let (known, admitted, name) = self.read(|d| match &d.setup {
            Some(Setup::Organisation { domains, name, .. }) => (domains.contains(email.split('@').nth(1).unwrap_or("")), d.admitted(&email), name.clone()),
            _ => (false, false, String::new()),
        });
        if !known {
            return no(403, "Use your organisation's email address: this one cannot sign in here.");
        }
        let code = hold(&self.codes).make(&email, from, now()).map_err(|e| Fail(429, e))?;
        // Somebody who was blocked is not told so here; the code simply never comes.
        if admitted {
            if let Err(e) = self.send(&email, &format!("{code} is your sign-in code"), &code_text(&code, &name)) {
                hold(&self.codes).forget(&email);
                return Err(Fail(e.0, "The code could not be sent. Try again, or tell your administrator that the no-reply mailbox is not working.".into()));
            }
        }
        Ok(json!({ "sent": email }))
    }

    /// Returns the token for the person's browser.
    pub fn verify(&self, email: &str, code: &str) -> Result<String, Fail> {
        let email = mail::address(email).ok_or_else(|| Fail(400, "Type your work email address.".into()))?;
        hold(&self.codes).check(&email, code, now()).map_err(|e| Fail(401, e))?;
        self.write(|d| {
            if !d.admitted(&email) {
                return no(403, "This account cannot sign in. Ask your administrator.");
            }
            d.users.entry(email.clone()).or_insert_with(|| User { name: String::new(), admin: false, blocked: false, joined: now(), seen: now() });
            Ok(sign_in(d, &email))
        })
    }

    /// A code for an administrator who cannot get mail, shown only where the server was started.
    pub fn recover(&self) -> Option<(String, String)> {
        let admin = self.read(|d| d.users.iter().find(|(e, u)| u.admin && d.admitted(e)).map(|(e, _)| e.clone()))?;
        let code = hold(&self.codes).make(&admin, "here", now()).ok()?;
        Some((admin, code))
    }

    /// Who a browser belongs to.
    pub fn person(&self, token: Option<&str>) -> Option<String> {
        if self.individual() {
            return Some(SOLO.into());
        }
        let print = secret::fingerprint(token?);
        let at = now();
        let (email, stale) = self.read(|d| {
            let s = d.sessions.get(&print).filter(|s| at < s.used + SIGNED_IN && d.admitted(&s.email) && d.users.contains_key(&s.email))?;
            Some((s.email.clone(), at > s.used + 3600))
        })?;
        if stale {
            self.note(|d| {
                if let Some(s) = d.sessions.get_mut(&print) {
                    s.used = at;
                }
                if let Some(u) = d.users.get_mut(&email) {
                    u.seen = at;
                }
            });
        }
        Some(email)
    }

    pub fn sign_out(&self, token: Option<&str>, email: &str, everywhere: bool) -> Answer {
        let print = token.map(secret::fingerprint).unwrap_or_default();
        self.write(|d| {
            d.sessions.retain(|k, s| if everywhere { s.email != email } else { *k != print });
            Ok(json!({ "ok": true }))
        })
    }

    pub fn rename_me(&self, email: &str, name: &str) -> Answer {
        let name = clean(name);
        if name.is_empty() {
            return no(400, "Type your name.");
        }
        self.write(|d| {
            if let Some(u) = d.users.get_mut(email) {
                u.name = name;
            }
            Ok(json!({ "ok": true }))
        })
    }

    pub fn status(&self, person: Option<&str>) -> Value {
        self.read(|d| {
            let (mode, organisation) = match &d.setup {
                None => (Value::Null, ""),
                Some(Setup::Individual) => (json!("individual"), ""),
                Some(Setup::Organisation { name, .. }) => (json!("organisation"), name.as_str()),
            };
            let me = person.map(|e| json!({ "email": e, "name": d.users.get(e).map_or("", |u| u.name.as_str()), "admin": d.is_admin(e) }));
            let mut out = json!({ "server": "openbim", "version": env!("CARGO_PKG_VERSION"), "mode": mode, "organisation": organisation, "me": me });
            if person.is_some() {
                out["mcp"] = json!({ "enabled": d.mcp.enabled, "port": d.mcp.port, "url": self.mcp_url(d) });
            }
            out
        })
    }

    fn mcp_url(&self, d: &Data) -> String {
        let base = match &d.setup {
            Some(Setup::Organisation { url, .. }) => url.as_str(),
            _ => self.local_url.as_str(),
        };
        match d.mcp.port {
            None => format!("{base}/mcp"),
            Some(port) => {
                let (scheme, host) = base.split_once("://").unwrap_or(("http", base));
                format!("{scheme}://{}:{port}/mcp", host_name(host))
            }
        }
    }

    // ---- administration --------------------------------------------------

    pub fn admin(&self) -> Value {
        self.read(|d| {
            let people: Vec<Value> = d.users.iter().map(|(e, u)| json!({ "email": e, "name": u.name, "admin": u.admin, "blocked": u.blocked, "admitted": d.admitted(e), "seen": u.seen, "projects": d.projects.values().filter(|p| p.owner == *e).count() })).collect();
            let organisation = match &d.setup {
                Some(Setup::Organisation { name, domains, url, mailbox }) => json!({ "name": name, "domains": domains, "url": url, "mailbox": { "host": mailbox.host, "port": mailbox.port, "security": mailbox.security, "address": mailbox.address, "username": mailbox.username } }),
                _ => Value::Null,
            };
            json!({ "organisation": organisation, "people": people, "mcp": { "enabled": d.mcp.enabled, "port": d.mcp.port } })
        })
    }

    pub fn change_organisation(&self, me: &str, ask: &Value) -> Answer {
        let (new_name, new_domains, new_url) = organisation(ask)?;
        if !new_domains.contains(me.split('@').nth(1).unwrap_or("")) {
            return no(400, "Your own email's domain has to stay in the list, or you could not sign in again.");
        }
        let out = self.write(|d| match &mut d.setup {
            Some(Setup::Organisation { name, domains, url, .. }) => {
                (*name, *domains, *url) = (new_name, new_domains, new_url);
                Ok(json!({ "ok": true }))
            }
            _ => no(409, "This server is set up for individual use."),
        });
        self.refresh_rooms();
        out
    }

    /// Change the mailbox. It is kept only once a mail has gone out through it, to the administrator asking.
    pub fn change_mailbox(&self, me: &str, ask: &Value) -> Answer {
        let Some(Setup::Organisation { name, mailbox: was, .. }) = self.read(|d| d.setup.clone()) else { return no(409, "This server is set up for individual use.") };
        let new = self.mailbox(ask, Some(&was))?;
        mail::send(&new, &name, me, "The no-reply mailbox works", &format!("OpenBIM Editor of {name} sends its sign-in codes from this address.\n")).map_err(|e| Fail(502, e))?;
        let new = Mailbox { password: self.vault.lock(&new.password), ..new };
        self.write(|d| {
            if let Some(Setup::Organisation { mailbox, .. }) = &mut d.setup {
                *mailbox = new;
            }
            Ok(json!({ "ok": true }))
        })
    }

    pub fn change_person(&self, me: &str, ask: &Value) -> Answer {
        let email = text(ask, "email").to_string();
        let flag = |k: &str| ask.get(k).and_then(Value::as_bool);
        if email == me {
            return no(400, "You cannot change your own rights. Another administrator can.");
        }
        let heir = ask.get("giveProjectsTo").and_then(Value::as_str).map(str::to_string);
        self.write(|d| {
            if !d.users.contains_key(&email) {
                return no(404, "Nobody with that email has signed in.");
            }
            if let Some(heir) = &heir {
                if !d.users.contains_key(heir) || !d.admitted(heir) || *heir == email {
                    return no(400, "Choose somebody who can sign in to give the projects to.");
                }
                for p in d.projects.values_mut().filter(|p| p.owner == email) {
                    p.owner = heir.clone();
                    p.people.remove(heir);
                }
            }
            if let Some(u) = d.users.get_mut(&email) {
                u.admin = flag("admin").unwrap_or(u.admin);
                u.blocked = flag("blocked").unwrap_or(u.blocked);
                if u.blocked {
                    u.admin = false;
                    d.sessions.retain(|_, s| s.email != email);
                    d.keys.retain(|_, k| k.email != email);
                }
            }
            Ok(())
        })?;
        self.refresh_rooms();
        Ok(json!({ "ok": true }))
    }

    pub fn change_mcp(&self, enabled: bool, port: Option<u16>) -> Answer {
        self.write(|d| {
            d.mcp = Mcp { enabled, port };
            Ok(json!({ "ok": true, "url": self.mcp_url(d) }))
        })
    }

    // ---- projects --------------------------------------------------------

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join("projects").join(format!("{id}.json"))
    }

    /// The exact shapes of the file a project was imported from, as the editor packs them. None if it has none.
    pub fn shapes(&self, me: &str, id: &str) -> Result<Option<String>, Fail> {
        self.role(me, id)?;
        match std::fs::read_to_string(self.shapes_file(id)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => {
                eprintln!("{}: {e}", self.shapes_file(id).display());
                no(500, "The project's shapes could not be read.")
            }
        }
    }

    pub fn keep_shapes(&self, me: &str, id: &str, shapes: &Value) -> Answer {
        if self.role(me, id)? < Role::Edit {
            return no(403, "You may only view this project.");
        }
        let good = shapes["v"] == 1 && shapes["positions"].is_string() && shapes["items"].is_array() && shapes["sources"].is_object() && shapes["project"].is_object();
        if !good {
            return no(400, "Those are not the shapes of an imported file.");
        }
        secret::write_private(&self.shapes_file(id), shapes.to_string().as_bytes()).map_err(|_| Fail(500, "The server could not save the shapes.".into()))?;
        hold(&*self.room(id)?).say_shapes();
        Ok(json!({ "ok": true }))
    }

    fn shapes_file(&self, id: &str) -> PathBuf {
        self.dir.join("projects").join(format!("{id}.shapes"))
    }

    pub fn projects(&self, me: &str) -> Vec<Value> {
        self.read(|d| {
            let mut list: Vec<(&String, &Meta, Role)> = d
                .projects
                .iter()
                .filter_map(|(id, m)| Some((id, m, m.role(me)?)))
                // One open to all by its link is listed only for those who have been given it.
                .filter(|(_, m, _)| m.owner == me || m.people.contains_key(me) || m.visited.contains(me))
                .collect();
            list.sort_by(|a, b| b.1.changed.cmp(&a.1.changed));
            list.iter().map(|(id, m, role)| json!({ "id": id, "name": m.name, "owner": m.owner, "ownerName": d.name_of(&m.owner), "role": role, "changed": m.changed, "by": m.by, "live": m.live, "people": m.people.len() })).collect()
        })
    }

    pub fn create(&self, me: &str, project: &str) -> Answer {
        let project = bim_core::parse::parse_project(project).map_err(|e| Fail(400, e))?;
        let id = secret::id();
        let json = serde_json::to_string(&project).map_err(|e| Fail(500, e.to_string()))?;
        secret::write_private(&self.file(&id), json.as_bytes()).map_err(|_| Fail(500, "The server could not save the project.".into()))?;
        let by = self.read(|d| d.name_of(me));
        self.write(|d| {
            d.projects.insert(id.clone(), Meta { name: project.name.clone(), owner: me.into(), made: now(), changed: now(), by, people: BTreeMap::new(), link: None, visited: BTreeSet::new(), live: false });
            Ok(json!({ "id": id, "name": project.name }))
        })
    }

    /// What somebody may do with a project. One they may not open is as if it were not there.
    pub fn role(&self, me: &str, id: &str) -> Result<Role, Fail> {
        self.read(|d| d.projects.get(id).and_then(|m| m.role(me))).ok_or_else(|| Fail(404, "There is no such project, or it is not shared with you. Ask its owner.".into()))
    }

    pub fn details(&self, me: &str, id: &str) -> Answer {
        let role = self.role(me, id)?;
        self.read(|d| {
            let m = d.projects.get(id).ok_or(Fail(404, "There is no such project.".into()))?;
            let people: Vec<Value> = m.people.iter().map(|(e, r)| json!({ "email": e, "name": d.name_of(e), "role": r })).collect();
            Ok(json!({ "id": id, "name": m.name, "owner": m.owner, "ownerName": d.name_of(&m.owner), "role": role, "people": people, "link": m.link, "url": format!("{}/?project={id}", match &d.setup { Some(Setup::Organisation { url, .. }) => url.as_str(), _ => self.local_url.as_str() }) }))
        })
    }

    pub fn delete(&self, me: &str, id: &str) -> Answer {
        if self.role(me, id)? != Role::Owner {
            return no(403, "Only its owner can delete a project.");
        }
        self.write(|d| {
            d.projects.remove(id);
            d.keys.retain(|_, k| k.project.as_deref() != Some(id));
            Ok(())
        })?;
        if let Some(room) = hold(&self.rooms).remove(id) {
            let mut room = hold(&room);
            room.dirty = false;
            room.admit(|_| None);
        }
        let _ = std::fs::remove_file(self.file(id));
        let _ = std::fs::remove_file(self.shapes_file(id));
        Ok(json!({ "ok": true }))
    }

    /// Share a project: `{people: {email: "view" | "edit" | null}, link: "view" | "edit" | null, notify}`.
    pub fn share(&self, me: &str, id: &str, ask: &Value) -> Answer {
        if self.role(me, id)? != Role::Owner {
            return no(403, "Only its owner can share a project.");
        }
        if self.individual() {
            return no(409, "This server is set up for individual use. Set up an organisation in Settings to share projects.");
        }
        let role = |v: &Value| -> Result<Option<Role>, Fail> {
            match v.as_str() {
                Some("view") => Ok(Some(Role::View)),
                Some("edit") => Ok(Some(Role::Edit)),
                None if v.is_null() => Ok(None),
                _ => no(400, "Somebody can view a project or edit it."),
            }
        };
        let mut changes: Vec<(String, Option<Role>)> = vec![];
        for (email, r) in ask.get("people").and_then(Value::as_object).into_iter().flatten() {
            let email = mail::address(email).ok_or_else(|| Fail(400, format!("{email} is not an email address.")))?;
            let r = role(r)?;
            if email == me {
                return no(400, "The project is yours already.");
            }
            if r.is_some() && !self.read(|d| d.admitted(&email)) {
                return no(400, format!("{email} is not in your organisation, so the project cannot be shared with them."));
            }
            changes.push((email, r));
        }
        if changes.len() > 50 {
            return no(400, "Share with at most 50 people at a time.");
        }
        let link = ask.get("link").map(role).transpose()?;
        let (new, name, from) = self.write(|d| {
            let from = d.name_of(me);
            let m = d.projects.get_mut(id).ok_or(Fail(404, "There is no such project.".into()))?;
            let mut new = vec![];
            for (email, r) in changes {
                match r {
                    Some(r) => {
                        if m.people.insert(email.clone(), r).is_none() {
                            new.push(email);
                        }
                    }
                    None => {
                        m.people.remove(&email);
                    }
                }
            }
            if let Some(link) = link {
                m.link = link;
            }
            Ok((new, m.name.clone(), from))
        })?;
        self.refresh_room(id);
        let mut out = self.details(me, id)?;
        if ask.get("notify").and_then(Value::as_bool) == Some(true) {
            let link = out["url"].as_str().unwrap_or("").to_string();
            let missed: Vec<&String> = new.iter().filter(|to| self.send(to, &format!("{from} shared \"{name}\" with you"), &format!("{from} ({me}) shared the project \"{name}\" with you in OpenBIM Editor.\n\nOpen it here:\n{link}\n\nSign in with this email address.\n")).is_err()).collect();
            out["notTold"] = json!(missed);
        }
        Ok(out)
    }

    // ---- open projects ---------------------------------------------------

    pub fn room(&self, id: &str) -> Result<Arc<Mutex<Room>>, Fail> {
        let mut rooms = hold(&self.rooms);
        if let Some(room) = rooms.get(id) {
            return Ok(Arc::clone(room));
        }
        let live = self.read(|d| d.projects.get(id).map(|m| m.live)).ok_or(Fail(404, "There is no such project.".into()))?;
        let text = std::fs::read_to_string(self.file(id)).map_err(|e| {
            eprintln!("{}: {e}", self.file(id).display());
            Fail(500, "The project's file could not be read.".into())
        })?;
        let room = Arc::new(Mutex::new(Room::new(text, live, now()).map_err(|e| Fail(500, e))?));
        rooms.insert(id.into(), Arc::clone(&room));
        Ok(room)
    }

    /// After sharing changed: whoever is in the project is let go on, held back or sent away.
    fn refresh_room(&self, id: &str) {
        let room = hold(&self.rooms).get(id).cloned();
        if let Some(room) = room {
            let meta = self.read(|d| d.projects.get(id).cloned());
            hold(&room).admit(|e| meta.as_ref().filter(|_| self.read(|d| d.admitted(e))).and_then(|m| m.role(e)));
        }
    }

    fn refresh_rooms(&self) {
        let ids: Vec<String> = hold(&self.rooms).keys().cloned().collect();
        ids.iter().for_each(|id| self.refresh_room(id));
    }

    pub fn visit(&self, me: &str, id: &str) {
        if self.read(|d| d.projects.get(id).is_some_and(|m| m.owner != me && !m.people.contains_key(me) && !m.visited.contains(me))) {
            self.note(|d| {
                if let Some(m) = d.projects.get_mut(id) {
                    m.visited.insert(me.into());
                }
            });
        }
    }

    /// The AI client that was last at work on a project, if one is still about, for a screen that has just opened it.
    pub fn agent_on(&self, id: &str) -> Value {
        let all = hold(&self.at_work);
        all.values().filter(|w| w.project == id).max_by_key(|w| w.at).map_or(Value::Null, |w| json!({ "by": w.by, "tool": w.tool, "looks": w.looks, "ago": now().saturating_sub(w.at) }))
    }

    /// An AI client is done with its session. Whoever has its project open is told, unless another one is there.
    pub fn agent_left(&self, session: &str) {
        hold(&self.agents).remove(session);
        let Some(was) = hold(&self.at_work).remove(session) else { return };
        if self.agent_on(&was.project).is_null() {
            if let Ok(room) = self.room(&was.project) {
                hold(&room).say_agent_left();
            }
        }
    }

    pub fn set_live(&self, me: &str, id: &str, conn: &str, on: bool) -> Answer {
        if self.individual() {
            return no(409, "This server is set up for individual use. Set up an organisation in Settings to work together.");
        }
        if self.role(me, id)? < Role::Edit {
            return no(403, "Only people who can edit this project can start or stop collaboration.");
        }
        let name = self.write(|d| {
            if let Some(m) = d.projects.get_mut(id) {
                m.live = on;
            }
            Ok(d.name_of(me))
        })?;
        hold(&*self.room(id)?).set_live(on, conn, &name);
        Ok(json!({ "ok": true }))
    }

    /// Every second: write what changed, free what nobody is working on, and put away what nobody has open.
    pub fn tend(&self) {
        let at = now();
        let rooms: Vec<(String, Arc<Mutex<Room>>)> = hold(&self.rooms).iter().map(|(k, v)| (k.clone(), Arc::clone(v))).collect();
        for (id, room) in rooms {
            let to_write = {
                let mut r = hold(&room);
                r.sweep(at);
                std::mem::take(&mut r.dirty).then(|| (r.json.clone(), r.project.name.clone()))
            };
            if let Some((json, name)) = to_write {
                if self.read(|d| d.projects.contains_key(&id)) {
                    if let Err(e) = secret::write_private(&self.file(&id), json.as_bytes()) {
                        eprintln!("{} could not be saved: {e}", self.file(&id).display());
                        hold(&room).dirty = true;
                    } else {
                        self.note(|d| {
                            if let Some(m) = d.projects.get_mut(&id) {
                                (m.changed, m.name) = (at, name);
                            }
                        });
                    }
                }
            }
        }
        hold(&self.rooms).retain(|_, room| {
            // One that somebody has in hand is in use.
            Arc::strong_count(room) > 1 || {
                let r = hold(room);
                !r.empty() || r.dirty || at < r.used + 300
            }
        });
        hold(&self.at_work).retain(|_, w| at < w.at + crate::mcp::STAYS);
        hold(&self.agents).retain(|_, a| Arc::strong_count(a) > 1 || at < hold(a).used + 6 * 3600);
        if std::mem::take(&mut *hold(&self.unsaved)) {
            let mut data = hold(&self.data);
            data.sessions.retain(|_, s| at < s.used + SIGNED_IN);
            if self.keep(&data).is_err() {
                *hold(&self.unsaved) = true;
            }
        }
    }

    // ---- access keys -----------------------------------------------------

    /// Somebody's own keys, or with `everyone`, which is for administrators, all there are. Never a secret.
    pub fn keys(&self, me: &str, everyone: bool) -> Vec<Value> {
        self.read(|d| d.keys.iter().filter(|(_, k)| everyone || k.email == me).map(|(id, k)| json!({ "id": id, "email": k.email, "person": d.name_of(&k.email), "name": k.name, "made": k.made, "until": k.until, "used": k.used, "write": k.write, "project": k.project, "projectName": k.project.as_ref().and_then(|p| d.projects.get(p)).map(|p| p.name.clone()) })).collect())
    }

    /// Make an access key. This is the only time its secret is shown.
    pub fn make_key(&self, me: &str, ask: &Value) -> Answer {
        let name = clean(text(ask, "name"));
        let name = if name.is_empty() { "AI client".to_string() } else { name };
        let days = ask.get("days").and_then(Value::as_u64).filter(|d| *d > 0).map(|d| d.min(3650));
        let write = ask.get("write").and_then(Value::as_bool).unwrap_or(false);
        let project = ask.get("project").and_then(Value::as_str).filter(|p| !p.is_empty()).map(str::to_string);
        if let Some(p) = &project {
            self.role(me, p)?;
        }
        let (id, secret) = (secret::id(), secret::token());
        self.write(|d| {
            if d.keys.values().filter(|k| k.email == me).count() >= 20 {
                return no(400, "You have 20 access keys. Remove one you no longer use first.");
            }
            d.keys.insert(id.clone(), Key { email: me.into(), name, secret: secret::fingerprint(&secret), made: now(), until: days.map(|d| now() + d * DAY), used: 0, write, project });
            Ok(json!({ "id": id, "key": format!("obe_{id}_{secret}") }))
        })
    }

    pub fn remove_key(&self, me: &str, id: &str) -> Answer {
        self.write(|d| {
            // One's own; an administrator can remove anybody's.
            let admin = d.is_admin(me);
            if !d.keys.get(id).is_some_and(|k| k.email == me || admin) {
                return no(404, "There is no such key.");
            }
            d.keys.remove(id);
            Ok(json!({ "ok": true }))
        })
    }
}

fn sign_in(d: &mut Data, email: &str) -> String {
    let token = secret::token();
    d.sessions.insert(secret::fingerprint(&token), Session { email: email.into(), used: now() });
    token
}

fn code_text(code: &str, organisation: &str) -> String {
    format!("Your code for OpenBIM Editor of {organisation} is:\n\n    {code}\n\nIt works once, for the next 10 minutes. If you did not ask for it, you can ignore this email. Nobody from {organisation} will ask you for this code.\n")
}

pub fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// A name for people to read: on one line and not endless.
fn clean(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_string()
}

/// The host of `host[:port]`, without its port.
pub fn host_name(host: &str) -> &str {
    if host.starts_with('[') {
        return host.split_inclusive(']').next().unwrap_or(host);
    }
    host.split(':').next().unwrap_or(host)
}

/// An address people reach the server at: scheme and host, nothing after.
fn web_address(given: &str) -> Option<String> {
    let g = given.trim().trim_end_matches('/').to_ascii_lowercase();
    let (scheme, host) = g.split_once("://")?;
    let ok = ["http", "https"].contains(&scheme) && !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.:[]".contains(&b));
    ok.then_some(g)
}

fn organisation(ask: &Value) -> Result<(String, BTreeSet<String>, String), Fail> {
    let ask: OrganisationAsk = serde_json::from_value(ask.clone()).map_err(|_| Fail(400, "Give the organisation's name, its email domains and the address of this server.".into()))?;
    let name = clean(&ask.name);
    if name.is_empty() {
        return no(400, "Give the organisation's name.");
    }
    let mut domains = BTreeSet::new();
    for given in ask.domains.iter().filter(|d| !d.trim().is_empty()) {
        let d = mail::domain(given).ok_or_else(|| Fail(400, format!("{} is not an email domain. Write it like easykey.com.", given.trim())))?;
        // Anybody at all can have an address there, so it says nothing about who belongs.
        if ["gmail.com", "googlemail.com", "outlook.com", "hotmail.com", "live.com", "yahoo.com", "yahoo.co.in", "icloud.com", "proton.me", "protonmail.com", "aol.com", "rediffmail.com", "zoho.com", "yandex.com", "mail.com", "gmx.com"].contains(&d.as_str()) {
            return no(400, format!("Anyone can get an address at {d}, so it cannot be an organisation's domain."));
        }
        domains.insert(d);
    }
    if domains.is_empty() {
        return no(400, "Give at least one email domain, such as easykey.com.");
    }
    let url = web_address(&ask.url).ok_or_else(|| Fail(400, "Give the address people open the editor at, such as https://bim.easykey.com.".into()))?;
    Ok((name, domains, url))
}
