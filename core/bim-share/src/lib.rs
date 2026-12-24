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
}

/// The central copies, one file a project.
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Store { dir: dir.into() }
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
