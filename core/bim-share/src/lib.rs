//! The worksharing server's rules, apart from the network: where central
//! projects are kept, when a write is accepted, who may ask.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The most a project may be, in bytes.
pub const MAX_BYTES: u64 = 50 * 1024 * 1024;

/// A project's name on the server: letters, digits, dashes and underscores, at most 64, so that it is a safe file name.
pub fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Whether two strings are the same, taking the same time wherever they differ: for comparing a password.
pub fn same_secret(given: &str, wanted: &str) -> bool {
    let (a, b) = (given.as_bytes(), wanted.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The people who may use the server, from a list such as `asha:s3cret,ben:other`: each a name and that
/// person's own password. Empty when there is no such list.
pub fn accounts(list: &str) -> std::collections::BTreeMap<String, String> {
    list.split(',').filter_map(|pair| pair.split_once(':')).map(|(name, secret)| (name.trim().to_string(), secret.trim().to_string())).filter(|(n, s)| !n.is_empty() && !s.is_empty()).collect()
}

/// Whether a request may go ahead. With accounts, the password given must be an account's own: any account's
/// to read, and the named person's to write or to check out, so that nobody acts under another's name.
/// Without accounts, the one shared password is asked for, if there is one.
pub fn authorised(accounts: &std::collections::BTreeMap<String, String>, shared: &str, given: &str, acting_as: Option<&str>) -> bool {
    if accounts.is_empty() {
        return shared.is_empty() || same_secret(given, shared);
    }
    match acting_as {
        Some(name) => accounts.get(name).is_some_and(|secret| same_secret(given, secret)),
        None => accounts.values().any(|secret| same_secret(given, secret)),
    }
}

/// The origin a browser page may call from: pages served from this machine, and any listed in `extra`.
pub fn allowed_origin(origin: &str, extra: &[String]) -> bool {
    if extra.iter().any(|e| e == origin) {
        return true;
    }
    // scheme://host[:port]
    let Some((_, rest)) = origin.split_once("://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    let host = if host.starts_with('[') { host.split(']').next().map(|h| &h[1..]).unwrap_or("") } else { host.rsplit_once(':').map_or(host, |(h, port)| if port.bytes().all(|b| b.is_ascii_digit()) { h } else { host }) };
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

/// What became of a write.
#[derive(Debug, PartialEq)]
pub enum Written {
    /// Accepted, as this revision.
    Saved(u64),
    /// Someone else synchronised first: the central copy as it now stands, for the sender to take in.
    Stale(String),
    /// It changes or removes what someone else has checked out: the reason, naming them.
    Held(String),
}

/// What came of asking for check-outs.
pub enum Taken {
    /// Done: every check-out of the project as it now stands, each with who holds it.
    Done(std::collections::BTreeMap<String, String>),
    /// Refused, and nothing taken: someone else holds these. With every check-out as it stands.
    Held(std::collections::BTreeMap<String, String>, Vec<String>),
}

/// What can be checked out: a workset or one element, by id.
pub fn valid_lock(key: &str) -> bool {
    let id = key.strip_prefix("workset:").or_else(|| key.strip_prefix("element:")).unwrap_or("");
    !id.is_empty() && key.len() <= 200 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Every element of a project by id: whatever in its lists has an id.
fn elements(project: &serde_json::Value) -> std::collections::BTreeMap<&str, &serde_json::Value> {
    let mut out = std::collections::BTreeMap::new();
    for list in project.as_object().into_iter().flat_map(|o| o.values()).filter_map(|v| v.as_array()) {
        for item in list {
            if let Some(id) = item.get("id").and_then(|i| i.as_str()) {
                out.insert(id, item);
            }
        }
    }
    out
}

/// Whether `sent` changes or removes an element of `central` that someone other than `user` holds, by its own
/// check-out or its workset's: the reason to refuse it, or None.
pub fn touches_held(central: &serde_json::Value, sent: &serde_json::Value, locks: &std::collections::BTreeMap<String, String>, user: &str) -> Option<String> {
    let (was, now) = (elements(central), elements(sent));
    let workset_of = central.get("worksetOf").and_then(|w| w.as_object());
    let mut held: Vec<(&str, &str)> = vec![];
    for (id, item) in &was {
        let workset = workset_of.and_then(|w| w.get(*id)).and_then(|w| w.as_str());
        let holder = locks.get(&format!("element:{id}")).or_else(|| workset.and_then(|w| locks.get(&format!("workset:{w}"))));
        if let Some(by) = holder.filter(|by| by.as_str() != user) {
            if now.get(id) != Some(item) {
                held.push((id, by.as_str()));
            }
        }
    }
    let (_, by) = *held.first()?;
    Some(format!(
        "{} element{} you changed {} checked out by {}{}. Open the central project to get {} back as {} now, then synchronise.",
        held.len(),
        if held.len() == 1 { "" } else { "s" },
        if held.len() == 1 { "is" } else { "are" },
        by,
        if held.iter().any(|(_, other)| *other != by) { " and others" } else { "" },
        if held.len() == 1 { "it" } else { "them" },
        if held.len() == 1 { "it is" } else { "they are" },
    ))
}

/// The central copies, one file a project, and beside each who has checked out what.
pub struct Store {
    dir: PathBuf,
    /// Held while check-outs are read and rewritten, so that two people asking at once are answered in turn.
    turn: std::sync::Mutex<()>,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Store { dir: dir.into(), turn: std::sync::Mutex::new(()) }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    /// A project's central copy as it is kept (`{"revision", "project", "user", "saved"}`), or None if there is none.
    pub fn read(&self, name: &str) -> io::Result<Option<String>> {
        match fs::read_to_string(self.file(name)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Who has checked out what in a project: a workset or an element, each with the name of who holds it.
    pub fn locks(&self, name: &str) -> io::Result<std::collections::BTreeMap<String, String>> {
        match fs::read_to_string(self.dir.join(format!("{name}.locks.json"))) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(e),
        }
    }

    /// Check out and give back, for one person. All of `take` is taken or none of it: if someone else holds
    /// any, nothing changes. Only what that person holds is given back.
    pub fn change_locks(&self, name: &str, user: &str, take: &[String], give: &[String]) -> Result<Taken, String> {
        let user: String = user.trim().chars().take(80).collect();
        if user.is_empty() {
            return Err("Give your name in the Worksharing dialog first: a check-out is held under it.".into());
        }
        if take.iter().chain(give).any(|k| !valid_lock(k)) {
            return Err("A check-out is of a workset or an element.".into());
        }
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let mut locks = self.locks(name).map_err(|e| e.to_string())?;
        let held: Vec<String> = take.iter().filter(|k| locks.get(*k).is_some_and(|by| by != &user)).cloned().collect();
        if !held.is_empty() {
            return Ok(Taken::Held(locks, held));
        }
        for key in give {
            if locks.get(key) == Some(&user) {
                locks.remove(key);
            }
        }
        for key in take {
            locks.insert(key.clone(), user.clone());
        }
        if locks.len() > 20_000 {
            return Err("Too much is checked out of this project: give some of it back.".into());
        }
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let temporary = self.dir.join(format!("{name}.locks.json.{}.tmp", std::process::id()));
        fs::write(&temporary, serde_json::to_string(&locks).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        fs::rename(&temporary, self.dir.join(format!("{name}.locks.json"))).map_err(|e| e.to_string())?;
        Ok(Taken::Done(locks))
    }

    /// Take a project as the central copy, if it was made on top of the revision the server holds.
    /// `body` is the request: `{"base": revision, "project": {...}, "user": "..."}`. `saved` is the time, as text.
    pub fn write(&self, name: &str, body: &str, saved: &str) -> Result<Written, String> {
        /// A write as it arrives. The project is kept as the text that was sent, so that what is stored is
        /// exactly what the editor wrote: its fields in the same order, its numbers written the same way.
        #[derive(serde::Deserialize)]
        struct Request<'a> {
            base: Option<u64>,
            #[serde(borrow)]
            project: Option<&'a serde_json::value::RawValue>,
            user: Option<String>,
        }
        /// Enough of a project to know it is one.
        #[derive(serde::Deserialize)]
        struct Shape {
            #[allow(dead_code)]
            levels: Vec<serde::de::IgnoredAny>,
        }
        #[derive(serde::Deserialize)]
        struct Held {
            revision: u64,
        }
        let request: Request = serde_json::from_str(body).map_err(|_| "The request was not JSON.".to_string())?;
        let project = request.project.filter(|p| serde_json::from_str::<Shape>(p.get()).is_ok()).ok_or("That is not a project.")?;
        let central = self.read(name).map_err(|e| e.to_string())?;
        let revision = central.as_deref().and_then(|text| serde_json::from_str::<Held>(text).ok()).map_or(0, |h| h.revision);
        if request.base != Some(revision) {
            return Ok(Written::Stale(central.unwrap_or_else(|| r#"{"revision":0,"project":null}"#.into())));
        }
        let user: String = request.user.as_deref().unwrap_or("someone").chars().take(80).collect();
        // What someone else has checked out must arrive as the central copy has it.
        let locks = self.locks(name).map_err(|e| e.to_string())?;
        if locks.values().any(|by| by != &user) {
            if let Some(central) = central.as_deref().and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok()) {
                let sent: serde_json::Value = serde_json::from_str(project.get()).map_err(|_| "That is not a project.".to_string())?;
                if let Some(reason) = touches_held(&central["project"], &sent, &locks, &user) {
                    return Ok(Written::Held(reason));
                }
            }
        }
        let next = format!(
            r#"{{"revision":{},"project":{},"user":{},"saved":{}}}"#,
            revision + 1,
            project.get(),
            serde_json::Value::from(user),
            serde_json::Value::from(saved)
        );
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        // Written beside and moved into place, so that a crash never leaves half a file.
        let temporary = self.dir.join(format!("{name}.json.{}.tmp", std::process::id()));
        fs::write(&temporary, next).map_err(|e| e.to_string())?;
        fs::rename(&temporary, self.file(name)).map_err(|e| e.to_string())?;
        Ok(Written::Saved(revision + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("bim-share-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    #[test]
    fn a_check_out_is_held_until_it_is_given_back() {
        let s = store("locks");
        let keys = |list: &[&str]| -> Vec<String> { list.iter().map(|k| k.to_string()).collect() };
        assert!(s.locks("p").unwrap().is_empty());
        assert!(matches!(s.change_locks("p", "Asha", &keys(&["workset:structure", "element:w1"]), &[]), Ok(Taken::Done(l)) if l.len() == 2));
        // Someone else asking for one of them, with another, gets neither.
        match s.change_locks("p", "Ben", &keys(&["element:w2", "element:w1"]), &[]) {
            Ok(Taken::Held(all, held)) => assert!(held == keys(&["element:w1"]) && !all.contains_key("element:w2")),
            _ => panic!("it should have been refused"),
        }
        // Nor can they give back what is not theirs.
        assert!(matches!(s.change_locks("p", "Ben", &[], &keys(&["element:w1"])), Ok(Taken::Done(l)) if l.get("element:w1").map(String::as_str) == Some("Asha")));
        // Asking again for one's own is fine; given back, it is free for the other.
        assert!(matches!(s.change_locks("p", "Asha", &keys(&["element:w1"]), &keys(&["workset:structure"])), Ok(Taken::Done(l)) if l.len() == 1));
        assert!(matches!(s.change_locks("p", "Ben", &keys(&["workset:structure"]), &[]), Ok(Taken::Done(l)) if l.len() == 2));
        assert!(s.change_locks("p", " ", &keys(&["element:w1"]), &[]).is_err());
        assert!(s.change_locks("p", "Asha", &keys(&["../etc"]), &[]).is_err());
        assert!(valid_lock("element:wall-my1_2") && !valid_lock("element:") && !valid_lock("workset:a b"));
    }

    #[test]
    fn a_write_that_changes_what_someone_else_holds_is_refused() {
        let s = store("held");
        let project = |h0: f64, h1: f64, extra: &str| {
            format!(r#"{{"levels":[{{"id":"l"}}],"walls":[{{"id":"w0","height":{h0}}},{{"id":"w1","height":{h1}}}{extra}],"worksetOf":{{"w1":"shell"}}}}"#)
        };
        let write = |base: u64, body: &str, user: &str| s.write("p", &format!(r#"{{"base":{base},"project":{body},"user":"{user}"}}"#), "now").unwrap();
        assert!(matches!(write(0, &project(3.0, 3.0, ""), "Asha"), Written::Saved(1)));
        s.change_locks("p", "Ben", &["element:w0".to_string(), "workset:shell".to_string()], &[]).unwrap();
        // Asha may add a wall, but not change the one Ben holds, nor one in the workset he holds, nor remove either.
        assert!(matches!(write(1, &project(3.0, 3.0, r#",{"id":"w2","height":3}"#), "Asha"), Written::Saved(2)));
        assert!(matches!(write(2, &project(4.0, 3.0, ""), "Asha"), Written::Held(why) if why.contains("Ben")));
        assert!(matches!(write(2, &project(3.0, 4.0, ""), "Asha"), Written::Held(_)));
        assert!(matches!(write(2, r#"{"levels":[{"id":"l"}],"walls":[]}"#, "Asha"), Written::Held(why) if why.starts_with("2 elements")));
        // Ben may change what he holds; fields in another order are not a change.
        assert!(matches!(write(2, r#"{"levels":[{"id":"l"}],"walls":[{"height":3.0,"id":"w0"},{"id":"w1","height":3.5}],"worksetOf":{"w1":"shell"}}"#, "Asha"), Written::Held(_)));
        assert!(matches!(write(2, &project(5.0, 3.5, ""), "Ben"), Written::Saved(3)));
        // Given back, they are free again.
        s.change_locks("p", "Ben", &[], &["element:w0".to_string(), "workset:shell".to_string()]).unwrap();
        assert!(matches!(write(3, &project(6.0, 6.0, ""), "Asha"), Written::Saved(4)));
    }

    #[test]
    fn with_accounts_nobody_acts_under_anothers_name() {
        let people = accounts("asha:s3cret, ben:other,broken,:x");
        assert_eq!(people.len(), 2);
        // Anyone with an account may read; to write, the password must be the named person's own.
        assert!(authorised(&people, "", "other", None));
        assert!(authorised(&people, "", "s3cret", Some("asha")));
        assert!(!authorised(&people, "", "other", Some("asha")), "Ben cannot write as Asha");
        assert!(!authorised(&people, "", "s3cret", Some("carol")) && !authorised(&people, "shared", "shared", None));
        // Without accounts the shared password stands, or nothing is asked.
        let none = accounts("");
        assert!(authorised(&none, "", "", None) && authorised(&none, "pw", "pw", Some("anyone")) && !authorised(&none, "pw", "no", None));
    }

    #[test]
    fn a_name_is_a_safe_file_name() {
        assert!(valid_name("tower-2_east"));
        for bad in ["", "../x", "a/b", "a.b", "a b", &"x".repeat(65)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_write_must_be_made_on_the_revision_held() {
        let s = store("revisions");
        let body = |base: u64, name: &str| format!(r#"{{"base":{base},"project":{{"name":"{name}","levels":[]}},"user":"Asha"}}"#);
        assert_eq!(s.read("p").unwrap(), None);
        assert_eq!(s.write("p", &body(0, "one"), "now").unwrap(), Written::Saved(1));
        // A second person, still on nothing, is told what is there instead.
        let Written::Stale(central) = s.write("p", &body(0, "two"), "now").unwrap() else { panic!("a stale write was taken") };
        assert!(central.contains(r#""revision":1"#) && central.contains(r#""name":"one""#));
        assert_eq!(s.write("p", &body(1, "two"), "now").unwrap(), Written::Saved(2));
        // The project is kept as it was sent: the same fields in the same order.
        s.write("q", r#"{"base":0,"project":{"zeta":1,"levels":[],"alpha":2.50},"user":"A"}"#, "now").unwrap();
        assert!(s.read("q").unwrap().unwrap().contains(r#""project":{"zeta":1,"levels":[],"alpha":2.50}"#));
        let kept: serde_json::Value = serde_json::from_str(&s.read("p").unwrap().unwrap()).unwrap();
        assert_eq!((kept["revision"].as_u64(), kept["project"]["name"].as_str(), kept["user"].as_str()), (Some(2), Some("two"), Some("Asha")));
        let _ = fs::remove_dir_all(s.dir());
    }

    #[test]
    fn what_is_not_a_project_is_refused() {
        let s = store("refusals");
        assert!(s.write("p", "not json", "now").is_err());
        assert!(s.write("p", r#"{"base":0,"project":{"name":"x"}}"#, "now").is_err());
        assert_eq!(s.read("p").unwrap(), None);
        let _ = fs::remove_dir_all(s.dir());
    }

    #[test]
    fn passwords_and_origins() {
        assert!(same_secret("open sesame", "open sesame"));
        assert!(!same_secret("open sesame", "open sesamf") && !same_secret("", "x") && !same_secret("longer", "long"));
        for ok in ["http://localhost:5184", "http://127.0.0.1", "https://localhost", "http://[::1]:3000"] {
            assert!(allowed_origin(ok, &[]), "{ok}");
        }
        for bad in ["http://evil.example", "http://localhost.evil.example", "localhost", "http://127.0.0.1.evil.example:80"] {
            assert!(!allowed_origin(bad, &[]), "{bad}");
        }
        assert!(allowed_origin("https://bim.example", &["https://bim.example".to_string()]));
    }
}
