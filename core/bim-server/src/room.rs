//! One open project, and everyone who has it open.
//!
//! Every change comes here first, element by element, and goes out to all in the same order, so every screen
//! ends up the same. Two people do not change one element at once: changing it borrows it, as in Revit's
//! worksharing. The borrower keeps it while they work on it and a minute after; a workset or element checked
//! out on purpose is kept until it is given back. Somebody else can ask for it, and the holder answers.
//!
//! While live collaboration is off, one person at a time has the pen and the rest look on.

use crate::data::Role;
use bim_core::patch::{apply_all, diff, Patch};
use bim_core::Project;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

/// Seconds a borrowed element is kept after it was last changed, once it is no longer selected.
const LINGERS: u64 = 60;
/// Seconds it is kept while it stays selected but nothing is done to it.
const FORGOTTEN: u64 = 600;
/// Seconds somebody may be cut off before what they hold is free.
const AWAY: u64 = 20;

struct Conn {
    out: SyncSender<String>,
    email: String,
    name: String,
    role: Role,
    selection: Vec<String>,
    level: String,
}

struct Hold {
    email: String,
    /// Checked out on purpose, not only borrowed by a change.
    pinned: bool,
    at: u64,
}

pub struct Room {
    pub project: Project,
    /// The project as it is written to disk.
    pub json: String,
    pub dirty: bool,
    pub rev: u64,
    pub live: bool,
    conns: HashMap<String, Conn>,
    /// Who may draw while collaboration is off: a connection.
    pen: Option<String>,
    holds: BTreeMap<String, Hold>,
    /// Who was last here when.
    left: HashMap<String, u64>,
    pub used: u64,
}

/// Why a change was not taken.
#[derive(Debug)]
pub struct Refused(pub String);

impl Room {
    pub fn new(json: String, live: bool, at: u64) -> Result<Self, String> {
        let project = bim_core::parse::parse_project(&json)?;
        Ok(Room { json, project, dirty: false, rev: 0, live, conns: HashMap::new(), pen: None, holds: BTreeMap::new(), left: HashMap::new(), used: at })
    }

    pub fn empty(&self) -> bool {
        self.conns.is_empty()
    }

    fn tell(&mut self, event: &str, but: Option<&str>) {
        // A screen that has stopped reading is let go: it will ask for everything again when it is back.
        self.conns.retain(|id, c| Some(id.as_str()) == but || c.out.try_send(event.to_string()).is_ok());
    }

    fn holds_json(&self) -> Value {
        json!(self.holds.iter().map(|(k, h)| (k.clone(), json!({ "email": h.email, "pinned": h.pinned }))).collect::<BTreeMap<_, _>>())
    }

    fn people_json(&self) -> Value {
        let mut people: Vec<(&String, &Conn)> = self.conns.iter().collect();
        people.sort_by(|a, b| (&a.1.name, a.0).cmp(&(&b.1.name, b.0)));
        json!(people.iter().map(|(id, c)| json!({ "conn": id, "email": c.email, "name": c.name, "role": c.role, "level": c.level, "selection": c.selection })).collect::<Vec<_>>())
    }

    fn tell_people(&mut self) {
        let event = json!({ "t": "people", "people": self.people_json(), "live": self.live, "pen": self.pen, "holds": self.holds_json() }).to_string();
        self.tell(&event, None);
    }

    /// Give the pen to somebody who is here, if nobody has it.
    fn hand_pen(&mut self) {
        if self.live {
            self.pen = None;
        } else if self.pen.as_ref().is_none_or(|p| !self.conns.get(p).is_some_and(|c| c.role >= Role::Edit)) {
            let mut able: Vec<&String> = self.conns.iter().filter(|(_, c)| c.role >= Role::Edit).map(|(id, _)| id).collect();
            able.sort();
            self.pen = able.first().map(|s| s.to_string());
        }
    }

    /// Somebody opens the project: what they are sent from now on starts with all of it.
    pub fn join(&mut self, email: &str, name: &str, role: Role, agent: Value, at: u64) -> (String, Receiver<String>) {
        let id = crate::secret::id();
        let (out, events) = sync_channel(2000);
        self.used = at;
        self.left.remove(email);
        self.conns.insert(id.clone(), Conn { out: out.clone(), email: email.into(), name: name.into(), role, selection: vec![], level: String::new() });
        self.hand_pen();
        // The project goes in as the text that is kept, not read and written again.
        let head = json!({ "t": "hello", "conn": id, "rev": self.rev, "role": role, "live": self.live, "pen": self.pen, "holds": self.holds_json(), "people": self.people_json(), "agent": agent }).to_string();
        let _ = out.try_send(format!("{},\"project\":{}}}", &head[..head.len() - 1], self.json));
        self.tell_people();
        (id, events)
    }

    /// The shapes kept with the project have changed: everyone fetches them again.
    pub fn say_shapes(&mut self) {
        self.tell(&json!({ "t": "shapes" }).to_string(), None);
    }

    /// An AI client is at work on the project: which tool it has just taken up, and for whom.
    pub fn say_agent(&mut self, by: &str, tool: &str, looks: bool) {
        self.tell(&json!({ "t": "agent", "by": by, "tool": tool, "looks": looks }).to_string(), None);
    }

    /// The AI client has gone.
    pub fn say_agent_left(&mut self) {
        self.tell(&json!({ "t": "agent", "gone": true }).to_string(), None);
    }

    pub fn leave(&mut self, conn: &str, at: u64) {
        let Some(gone) = self.conns.remove(conn) else { return };
        self.used = at;
        if !self.conns.values().any(|c| c.email == gone.email) {
            self.left.insert(gone.email, at);
        }
        self.hand_pen();
        self.tell_people();
    }

    /// Bring what people may do up to date after sharing changed. Whoever may no longer open it is sent away.
    pub fn admit(&mut self, role_of: impl Fn(&str) -> Option<Role>) {
        let gone: Vec<String> = self.conns.iter().filter(|(_, c)| role_of(&c.email).is_none()).map(|(id, _)| id.clone()).collect();
        for id in &gone {
            if let Some(c) = self.conns.remove(id) {
                let _ = c.out.try_send(json!({ "t": "gone" }).to_string());
            }
        }
        for c in self.conns.values_mut() {
            c.role = role_of(&c.email).unwrap_or(Role::View);
        }
        let allowed: Vec<String> = self.holds.values().map(|h| h.email.clone()).filter(|e| role_of(e) >= Some(Role::Edit)).collect();
        self.holds.retain(|_, h| allowed.contains(&h.email));
        self.hand_pen();
        self.tell_people();
    }

    pub fn is_here(&self, conn: &str, email: &str) -> bool {
        self.conns.get(conn).is_some_and(|c| c.email == email)
    }

    /// Start or stop live collaboration. When it stops, whoever stopped it keeps the pen.
    pub fn set_live(&mut self, on: bool, conn: &str, name: &str) {
        self.live = on;
        self.holds.clear();
        self.pen = (!on && self.conns.get(conn).is_some_and(|c| c.role >= Role::Edit)).then(|| conn.to_string());
        self.hand_pen();
        self.tell(&json!({ "t": "mode", "live": on, "by": name }).to_string(), None);
        self.tell_people();
    }

    /// Hand the pen on, while collaboration is off. Only who has it, or the owner, can.
    pub fn give_pen(&mut self, conn: &str, to: &str) -> Result<(), Refused> {
        let owner = self.conns.get(conn).is_some_and(|c| c.role == Role::Owner);
        if self.live || !(owner || self.pen.as_deref() == Some(conn)) {
            return Err(Refused("Only the person editing, or the project's owner, can hand over editing.".into()));
        }
        if !self.conns.get(to).is_some_and(|c| c.role >= Role::Edit) {
            return Err(Refused("That person cannot edit this project.".into()));
        }
        self.pen = Some(to.into());
        self.tell_people();
        Ok(())
    }

    /// Who other than `email` holds an element, by itself or through its workset.
    fn holder(&self, id: &str, email: &str) -> Option<&str> {
        let own = self.holds.get(&format!("element:{id}"));
        let set = self.project.workset_of.get(id).and_then(|w| self.holds.get(&format!("workset:{w}")));
        [own, set].into_iter().flatten().map(|h| h.email.as_str()).find(|e| *e != email)
    }

    fn may_draw(&self, email: &str, conn: Option<&str>) -> Result<(), Refused> {
        if self.live {
            return Ok(());
        }
        let Some(pen) = &self.pen else { return Ok(()) };
        let same = match conn {
            Some(conn) => pen == conn,
            // An AI client draws for its owner, whichever screen of theirs has the pen.
            None => self.conns.get(pen).is_some_and(|c| c.email == email),
        };
        if same {
            return Ok(());
        }
        let name = self.conns.get(pen).map_or("Somebody", |c| c.name.as_str());
        Err(Refused(format!("{name} is editing this project. Start collaboration to work on it at the same time.")))
    }

    /// Take a change in, or say why not. `name_of` turns an email into a name to show.
    pub fn change(&mut self, email: &str, conn: Option<&str>, by: &str, patch: &Patch, at: u64, name_of: impl Fn(&str) -> String) -> Result<u64, Refused> {
        self.used = at;
        self.may_draw(email, conn)?;
        if patch.is_empty() {
            return Ok(self.rev);
        }
        let touched = patch.touched(&self.project);
        if self.live {
            let held: Vec<(&String, &str)> = touched.iter().filter_map(|id| Some((id, self.holder(id, email)?))).collect();
            if let Some((_, who)) = held.first() {
                let n = held.len();
                return Err(Refused(format!("{} is working on {}, so that change was put back. Ask for {} in Collaborate, or work on something else.", name_of(who), if n == 1 { "that element".to_string() } else { format!("{n} of those elements") }, if n == 1 { "it" } else { "them" })));
            }
        }
        let mut next = self.project.clone();
        apply_all(&mut [&mut next], patch).map_err(Refused)?;
        // Read as a saved project is, so that nothing is taken that would not open again.
        let checked = serde_json::to_string(&next).map_err(|e| e.to_string()).and_then(|j| bim_core::parse::parse_project(&j)).map_err(|e| Refused(format!("That change does not fit the project as it now is ({e}), so it was put back.")))?;
        let put_right = diff(&next, &checked);
        self.json = serde_json::to_string(&checked).map_err(|e| Refused(e.to_string()))?;
        self.project = checked;
        self.dirty = true;
        self.rev += 1;
        let event = json!({ "t": "patch", "rev": self.rev, "conn": conn, "email": email, "by": by, "patch": patch }).to_string();
        self.tell(&event, None);
        if !put_right.is_empty() {
            self.rev += 1;
            let event = json!({ "t": "patch", "rev": self.rev, "conn": null, "email": "", "by": "", "patch": put_right }).to_string();
            self.tell(&event, None);
        }
        if self.live {
            for gone in patch.del.values().flatten() {
                self.holds.remove(&format!("element:{gone}"));
            }
            for id in touched {
                if patch.del.values().flatten().any(|d| *d == id) {
                    continue;
                }
                let hold = self.holds.entry(format!("element:{id}")).or_insert(Hold { email: email.into(), pinned: false, at });
                hold.at = at;
            }
            self.tell_people();
        }
        Ok(self.rev)
    }

    /// Where somebody is: the level they look at and what they have selected. The pointer goes straight on.
    pub fn at(&mut self, conn: &str, level: String, selection: Vec<String>) {
        let Some(c) = self.conns.get_mut(conn) else { return };
        if c.level != level || c.selection != selection {
            (c.level, c.selection) = (level, selection);
            self.tell_people();
        }
    }

    pub fn pointer(&mut self, conn: &str, level: &str, x: f64, y: f64) {
        if self.conns.len() > 1 && self.conns.contains_key(conn) && x.is_finite() && y.is_finite() {
            self.tell(&json!({ "t": "pointer", "conn": conn, "level": level, "x": x, "y": y }).to_string(), Some(conn));
        }
    }

    /// Check out and give back. All of `take` is taken or none.
    pub fn check_out(&mut self, email: &str, take: &[String], give: &[String], at: u64, name_of: impl Fn(&str) -> String) -> Result<(), Refused> {
        if !self.live && !take.is_empty() {
            return Err(Refused("Start collaboration first: until then only one person edits.".into()));
        }
        for key in take {
            let id = key.strip_prefix("element:");
            let set = key.strip_prefix("workset:");
            let known = id.is_some_and(|i| !i.is_empty() && i.len() < 200) || set.is_some_and(|s| self.project.worksets.iter().any(|w| w.id == s));
            if !known {
                return Err(Refused("There is nothing like that to check out.".into()));
            }
            // A workset is free only if nobody else holds something in it.
            let other = match (id, set) {
                (Some(id), _) => self.holder(id, email).map(str::to_string),
                (_, Some(set)) => self
                    .holds
                    .iter()
                    .find(|(k, h)| h.email != email && (*k == key || k.strip_prefix("element:").is_some_and(|e| self.project.workset_of.get(e).is_some_and(|w| w == set))))
                    .map(|(_, h)| h.email.clone()),
                _ => None,
            };
            if let Some(other) = other {
                return Err(Refused(format!("{} is working on {}. Nothing was checked out.", name_of(&other), if id.is_some() { "that" } else { "something in that workset" })));
            }
        }
        if self.holds.len() + take.len() > 50_000 {
            return Err(Refused("Too much is checked out of this project. Give some of it back.".into()));
        }
        for key in give {
            if self.holds.get(key).is_some_and(|h| h.email == email) {
                self.holds.remove(key);
            }
        }
        for key in take {
            self.holds.insert(key.clone(), Hold { email: email.into(), pinned: true, at });
        }
        self.tell_people();
        Ok(())
    }

    /// Ask whoever holds something to let it go.
    pub fn ask(&mut self, email: &str, name: &str, id: &str) -> Result<(), Refused> {
        let Some(holder) = self.holder(id, email).map(str::to_string) else { return Err(Refused("Nobody holds it any more: go ahead.".into())) };
        let event = json!({ "t": "ask", "id": id, "email": email, "name": name }).to_string();
        for c in self.conns.values().filter(|c| c.email == holder) {
            let _ = c.out.try_send(event.clone());
        }
        Ok(())
    }

    /// Answer such a request: the element changes hands, or it does not.
    pub fn answer(&mut self, email: &str, name: &str, id: &str, to: &str, yes: bool, at: u64) {
        let key = format!("element:{id}");
        let own = self.holds.get(&key).is_some_and(|h| h.email == email);
        let set = self.project.workset_of.get(id).map(|w| format!("workset:{w}")).filter(|k| self.holds.get(k).is_some_and(|h| h.email == email));
        if yes && (own || set.is_some()) && self.conns.values().any(|c| c.email == to && c.role >= Role::Edit) {
            // Held through its workset, the whole workset is let go: an element cannot be held by two.
            if let Some(set) = set {
                self.holds.remove(&set);
            }
            self.holds.insert(key, Hold { email: to.into(), pinned: false, at });
        }
        let event = json!({ "t": "answer", "id": id, "name": name, "yes": yes }).to_string();
        for c in self.conns.values().filter(|c| c.email == to) {
            let _ = c.out.try_send(event.clone());
        }
        self.tell_people();
    }

    /// Let go what nobody is working on any more.
    pub fn sweep(&mut self, at: u64) {
        let before = self.holds.len();
        let selected: HashMap<&str, Vec<&str>> = self.conns.values().fold(HashMap::new(), |mut m, c| {
            m.entry(c.email.as_str()).or_insert_with(Vec::new).extend(c.selection.iter().map(String::as_str));
            m
        });
        let left = &self.left;
        self.holds.retain(|key, h| {
            let Some(selected) = selected.get(h.email.as_str()) else {
                // Not here: a short cut in the line keeps it, going away does not.
                return at < left.get(&h.email).copied().unwrap_or(h.at).max(h.at) + AWAY;
            };
            let id = key.strip_prefix("element:").unwrap_or("");
            h.pinned || at < h.at + if selected.contains(&id) { FORGOTTEN } else { LINGERS }
        });
        if self.holds.len() != before {
            self.tell_people();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bim_core::model::Point;
    use bim_core::Editor;

    fn setting() -> (Room, String, String) {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let a = e.add_wall(&level, Point::new(0.0, 0.0), Point::new(5.0, 0.0), None);
        let b = e.add_wall(&level, Point::new(0.0, 4.0), Point::new(5.0, 4.0), None);
        (Room::new(serde_json::to_string(&e.project).unwrap(), false, 0).unwrap(), a, b)
    }
    fn raise(room: &Room, id: &str, height: f64) -> Patch {
        let mut p = room.project.clone();
        p.walls.iter_mut().find(|w| w.id == id).unwrap().height = height;
        diff(&room.project, &p)
    }
    fn events(rx: &Receiver<String>) -> Vec<Value> {
        rx.try_iter().map(|e| serde_json::from_str(&e).unwrap()).collect()
    }
    const NAME: fn(&str) -> String = |e| e.to_string();

    #[test]
    fn one_edits_until_collaboration_starts_then_all_do_on_different_elements() {
        let (mut r, a, b) = setting();
        let (asha, ra) = r.join("asha", "Asha", Role::Owner, Value::Null, 0);
        let (ben, rb) = r.join("ben", "Ben", Role::Edit, Value::Null, 0);
        let (eve, _re) = r.join("eve", "Eve", Role::View, Value::Null, 0);
        assert!(events(&rb)[0]["project"]["walls"].as_array().unwrap().len() == 2);
        let p = raise(&r, &a, 3.5);
        assert!(r.change("ben", Some(&ben), "Ben", &p, 1, NAME).unwrap_err().0.contains("Asha is editing"));
        r.change("asha", Some(&asha), "Asha", &p, 1, NAME).unwrap();
        r.set_live(true, &asha, "Asha");
        events(&ra);
        // Ben takes wall b by changing it; Asha is kept off that one only.
        let p = raise(&r, &b, 3.2);
        r.change("ben", Some(&ben), "Ben", &p, 2, NAME).unwrap();
        assert!(events(&ra).iter().any(|e| e["t"] == "patch" && e["by"] == "Ben"));
        let p = raise(&r, &b, 9.0);
        assert!(r.change("asha", Some(&asha), "Asha", &p, 3, NAME).is_err());
        assert_eq!(r.project.wall(&b).unwrap().height, 3.2);
        let p = raise(&r, &a, 3.3);
        r.change("asha", Some(&asha), "Asha", &p, 3, NAME).unwrap();
        // Asha asks and Ben gives.
        r.ask("asha", "Asha", &b).unwrap();
        assert!(events(&rb).iter().any(|e| e["t"] == "ask" && e["name"] == "Asha"));
        r.answer("ben", "Ben", &b, "asha", true, 4);
        let p = raise(&r, &b, 9.0);
        r.change("asha", Some(&asha), "Asha", &p, 4, NAME).unwrap();
        assert!(r.change("ben", Some(&ben), "Ben", &raise(&r, &b, 2.0), 4, NAME).is_err());
        // Nobody can answer for what they do not hold.
        r.answer("ben", "Ben", &b, "ben", true, 5);
        assert!(r.change("ben", Some(&ben), "Ben", &raise(&r, &b, 2.0), 5, NAME).is_err());
        assert!(r.give_pen(&eve, &eve).is_err());
    }

    #[test]
    fn what_is_held_comes_free_in_time_and_when_people_go() {
        let (mut r, a, b) = setting();
        let (asha, _ra) = r.join("asha", "Asha", Role::Owner, Value::Null, 0);
        let (ben, _rb) = r.join("ben", "Ben", Role::Edit, Value::Null, 0);
        r.set_live(true, &asha, "Asha");
        r.change("ben", Some(&ben), "Ben", &raise(&r, &b, 3.2), 10, NAME).unwrap();
        r.at(&ben, "l".into(), vec![b.clone()]);
        r.sweep(10 + LINGERS + 1);
        assert_eq!(r.holds.len(), 1, "kept while it is selected");
        r.at(&ben, "l".into(), vec![]);
        r.sweep(10 + LINGERS + 1);
        assert!(r.holds.is_empty());
        r.check_out("ben", &[format!("element:{a}")], &[], 100, NAME).unwrap();
        assert!(r.check_out("asha", &[format!("element:{b}"), format!("element:{a}")], &[], 100, NAME).is_err() && r.holds.len() == 1);
        r.sweep(100_000);
        assert_eq!(r.holds.len(), 1, "checked out on purpose, it stays");
        r.leave(&ben, 100_000);
        r.sweep(100_000 + 1);
        assert_eq!(r.holds.len(), 1, "a short cut in the line");
        r.sweep(100_000 + AWAY);
        assert!(r.holds.is_empty());
    }

    #[test]
    fn a_change_that_would_break_the_project_is_put_back() {
        let (mut r, a, _) = setting();
        let was = r.json.clone();
        for bad in [
            format!(r#"{{"set":{{"openings":[{{"id":"o","kind":"door","wallId":"nowhere","offset":1,"width":1,"height":2,"sill":0}}]}}}}"#),
            format!(r#"{{"del":{{"levels":["{}"]}}}}"#, r.project.levels[0].id),
            r#"{"set":{"walls":[{"id":"x"}]}}"#.into(),
        ] {
            assert!(r.change("asha", None, "AI", &serde_json::from_str(&bad).unwrap(), 1, NAME).is_err(), "{bad}");
        }
        assert!(r.json == was && !r.dirty && r.project.wall(&a).is_some());
    }

    #[test]
    fn sharing_that_ends_sends_people_away() {
        let (mut r, ..) = setting();
        let (_, _ra) = r.join("asha", "Asha", Role::Owner, Value::Null, 0);
        let (ben, rb) = r.join("ben", "Ben", Role::Edit, Value::Null, 0);
        r.admit(|e| (e == "asha").then_some(Role::Owner));
        assert!(!r.is_here(&ben, "ben") && events(&rb).iter().any(|e| e["t"] == "gone"));
    }
}
