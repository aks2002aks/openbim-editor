//! What the server keeps: how it was set up, the people, their sign-ins and access keys, and who may open what.

use crate::mail::Mailbox;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub const DAY: u64 = 86_400;
/// How long a sign-in lasts without being used.
pub const SIGNED_IN: u64 = 30 * DAY;
/// The one person of a server set up for individual use.
pub const SOLO: &str = "you";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "mode")]
pub enum Setup {
    /// One person on their own computer: nobody signs in.
    Individual,
    /// An organisation: people sign in with a code sent to their work email.
    #[serde(rename_all = "camelCase")]
    Organisation {
        name: String,
        /// The email domains whose people may sign in, such as `easykey.com`.
        domains: BTreeSet<String>,
        /// Where people reach this server: what links in emails and the AI set-up start with.
        url: String,
        mailbox: Mailbox,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub name: String,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub blocked: bool,
    pub joined: u64,
    #[serde(default)]
    pub seen: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub email: String,
    pub used: u64,
}

/// Lets an AI client in on somebody's behalf. Only the secret's fingerprint is kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Key {
    pub email: String,
    pub name: String,
    pub secret: String,
    pub made: u64,
    /// When it stops working. None: when it is removed.
    pub until: Option<u64>,
    #[serde(default)]
    pub used: u64,
    /// Whether it may change projects, or only read them.
    pub write: bool,
    /// The one project it opens. None: every project its owner can open.
    #[serde(default)]
    pub project: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    View,
    Edit,
    Owner,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub name: String,
    pub owner: String,
    pub made: u64,
    pub changed: u64,
    #[serde(default)]
    pub by: String,
    /// The people it is shared with, by email.
    #[serde(default)]
    pub people: BTreeMap<String, Role>,
    /// What anyone in the organisation who has the link may do. None: nothing.
    #[serde(default)]
    pub link: Option<Role>,
    /// Those who came by the link, so that it is in their list from then on.
    #[serde(default)]
    pub visited: BTreeSet<String>,
    /// Whether live collaboration is on: everyone who may edit edits at once.
    #[serde(default)]
    pub live: bool,
}

impl Meta {
    /// What this person may do with the project, if they may open it at all.
    pub fn role(&self, email: &str) -> Option<Role> {
        if self.owner == email {
            return Some(Role::Owner);
        }
        self.people.get(email).copied().max(self.link)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mcp {
    pub enabled: bool,
    /// A port of its own. None: at the same address as the editor, under /mcp.
    pub port: Option<u16>,
}
impl Default for Mcp {
    fn default() -> Self {
        Mcp { enabled: false, port: None }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub setup: Option<Setup>,
    pub users: BTreeMap<String, User>,
    /// By the fingerprint of the token in the person's browser.
    pub sessions: BTreeMap<String, Session>,
    pub keys: BTreeMap<String, Key>,
    pub projects: BTreeMap<String, Meta>,
    pub mcp: Mcp,
}

impl Data {
    /// Whether an email belongs to the organisation and is not blocked.
    pub fn admitted(&self, email: &str) -> bool {
        match &self.setup {
            Some(Setup::Individual) => email == SOLO,
            Some(Setup::Organisation { domains, .. }) => email.split_once('@').is_some_and(|(_, d)| domains.contains(d)) && !self.users.get(email).is_some_and(|u| u.blocked),
            None => false,
        }
    }

    pub fn name_of(&self, email: &str) -> String {
        self.users.get(email).map(|u| u.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| email.split('@').next().unwrap_or(email).to_string())
    }

    pub fn is_admin(&self, email: &str) -> bool {
        self.setup == Some(Setup::Individual) || self.users.get(email).is_some_and(|u| u.admin && !u.blocked)
    }

    /// The person whose key this is, if it still works.
    pub fn key(&self, given: &str, at: u64) -> Option<(String, Key)> {
        let (id, secret) = given.strip_prefix("obe_")?.split_once('_')?;
        let key = self.keys.get(id)?;
        let good = crate::secret::same(&key.secret, &crate::secret::fingerprint(secret)) && key.until.is_none_or(|u| at < u) && self.admitted(&key.email);
        good.then(|| (id.to_string(), key.clone()))
    }
}

/// A code sent to somebody who is signing in.
pub struct Code {
    pub fingerprint: String,
    pub until: u64,
    pub tries: u8,
    pub sent: u64,
}

/// Codes on their way, and how many were asked for lately, so that nobody can guess one or flood a mailbox.
#[derive(Default)]
pub struct Codes {
    pub waiting: BTreeMap<String, Code>,
    /// When codes were asked for, by email and by address on the network.
    asked: BTreeMap<String, Vec<u64>>,
}

pub const CODE_LASTS: u64 = 600;

impl Codes {
    /// Make a code for an email, or say why not yet.
    pub fn make(&mut self, email: &str, from: &str, at: u64) -> Result<String, String> {
        if let Some(c) = self.waiting.get(email).filter(|c| at < c.sent + 45) {
            return Err(format!("A code was just sent. Ask for another in {} seconds.", c.sent + 45 - at));
        }
        self.asked.retain(|_, times| {
            times.retain(|t| at < t + 3600);
            !times.is_empty()
        });
        for (key, most) in [(format!("to {email}"), 6), (format!("from {from}"), 60)] {
            if self.asked.get(&key).is_some_and(|t| t.len() >= most) {
                return Err("Too many codes were asked for. Try again in an hour.".into());
            }
            self.asked.entry(key).or_default().push(at);
        }
        let code = crate::secret::code();
        self.waiting.retain(|_, c| at < c.until);
        self.waiting.insert(email.into(), Code { fingerprint: crate::secret::fingerprint(&format!("{email} {code}")), until: at + CODE_LASTS, tries: 0, sent: at });
        Ok(code)
    }

    /// Take a code back in. It works once, for a few minutes and a few tries.
    pub fn check(&mut self, email: &str, given: &str, at: u64) -> Result<(), String> {
        const NO: &str = "That code is not right, or it has run out. Ask for a new one if you need to.";
        let code = self.waiting.get_mut(email).ok_or(NO)?;
        code.tries += 1;
        let digits: String = given.chars().filter(|c| c.is_ascii_digit()).collect();
        let right = crate::secret::same(&code.fingerprint, &crate::secret::fingerprint(&format!("{email} {digits}")));
        let dead = at >= code.until || code.tries > 5;
        if dead || right {
            self.waiting.remove(email);
        }
        if right && !dead { Ok(()) } else { Err(NO.into()) }
    }

    /// Forget a code whose email could not be sent, so that another can be asked for at once.
    pub fn forget(&mut self, email: &str) {
        self.waiting.remove(email);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_works_once_for_its_own_email_and_not_for_long() {
        let mut c = Codes::default();
        let code = c.make("a@x.com", "ip", 1000).unwrap();
        assert!(c.make("a@x.com", "ip", 1010).is_err(), "not twice in a row");
        assert!(c.check("b@x.com", &code, 1010).is_err());
        assert!(c.check("a@x.com", &format!(" {} {}", &code[..3], &code[3..]), 1010).is_ok());
        assert!(c.check("a@x.com", &code, 1011).is_err(), "only once");
        let code = c.make("a@x.com", "ip", 2000).unwrap();
        assert!(c.check("a@x.com", &code, 2000 + CODE_LASTS).is_err(), "too late");
        let code = c.make("a@x.com", "ip", 3000).unwrap();
        let wrong = if code == "000000" { "000001" } else { "000000" };
        for _ in 0..5 {
            assert!(c.check("a@x.com", wrong, 3001).is_err());
        }
        assert!(c.check("a@x.com", &code, 3001).is_err(), "guessing uses it up");
        let mut c = Codes::default();
        let made = (0..10).filter(|i| c.make("a@x.com", "ip", 5000 + i * 60).is_ok()).count();
        assert_eq!(made, 6, "a mailbox is not flooded");
    }

    #[test]
    fn roles_and_domains() {
        let mut d = Data { setup: Some(Setup::Organisation { name: "E".into(), domains: ["easykey.com".to_string(), "ssg.com".to_string()].into(), url: String::new(), mailbox: Mailbox { host: "h".into(), port: 1, security: "tls".into(), address: "n@easykey.com".into(), username: String::new(), password: String::new() } }), ..Default::default() };
        assert!(d.admitted("a@easykey.com") && d.admitted("a@ssg.com"));
        assert!(!d.admitted("a@evil-easykey.com") && !d.admitted("a@easykey.com.evil.com") && !d.admitted("a@sub.easykey.com") && !d.admitted(SOLO));
        d.users.insert("a@ssg.com".into(), User { name: "A".into(), admin: false, blocked: true, joined: 0, seen: 0 });
        assert!(!d.admitted("a@ssg.com"));
        let mut m = Meta { name: "P".into(), owner: "o@x".into(), made: 0, changed: 0, by: String::new(), people: [("e@x".to_string(), Role::Edit)].into(), link: None, visited: Default::default(), live: false };
        assert_eq!((m.role("o@x"), m.role("e@x"), m.role("z@x")), (Some(Role::Owner), Some(Role::Edit), None));
        m.link = Some(Role::View);
        assert_eq!((m.role("e@x"), m.role("z@x")), (Some(Role::Edit), Some(Role::View)));
        // A key stops with its time, and with its owner.
        d.keys.insert("k".into(), Key { email: "a@easykey.com".into(), name: "n".into(), secret: crate::secret::fingerprint("s"), made: 0, until: Some(10), used: 0, write: true, project: None });
        assert!(d.key("obe_k_s", 9).is_some() && d.key("obe_k_s", 10).is_none() && d.key("obe_k_t", 9).is_none() && d.key("k_s", 9).is_none());
        d.users.insert("a@easykey.com".into(), User { name: "A".into(), admin: false, blocked: true, joined: 0, seen: 0 });
        assert!(d.key("obe_k_s", 9).is_none());
    }
}
