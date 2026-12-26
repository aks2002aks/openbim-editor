//! What changed between two states of a project, element by element, and putting such a change into another
//! copy of it. This is what live collaboration sends: never the whole project, only what somebody did to it.
//!
//! A patch as JSON, every part left out when empty:
//!
//! ```json
//! { "set":   { "walls": [ { "id": "w1", ... } ] },      elements added or changed, whole
//!   "del":   { "openings": [ "o4" ] },                  elements removed
//!   "order": { "phases": [ "p2", "p1" ] },              a list put in another order
//!   "put":   { "data": { "w1": { ... }, "w2": null } }, entries of a table; null removes one
//!   "whole": { "name": "Tower" } }                      a setting replaced
//! ```

use crate::model::Project;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Patch {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub set: BTreeMap<String, Vec<Value>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub del: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub order: BTreeMap<String, Vec<String>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub put: BTreeMap<String, BTreeMap<String, Value>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub whole: BTreeMap<String, Value>,
}

/// The tables whose entries belong to an element, by its id.
const BY_ELEMENT: [&str; 6] = ["optionOf", "alignedTo", "worksetOf", "values", "data", "phasing"];

/// The lists whose order says nothing: two copies that hold the same walls in another order are the same.
/// (Drafting is not among them: what is later in that list is drawn on top.)
const ANY_ORDER: [&str; 21] = [
    "walls", "openings", "slabs", "columns", "stairs", "rooms", "grids", "dimensions", "texts", "tags", "railings", "ramps", "components", "members", "footings",
    "extrusions", "sections", "shafts", "topos", "groups", "issues",
];

impl Patch {
    pub fn is_empty(&self) -> bool {
        self.set.is_empty() && self.del.is_empty() && self.order.is_empty() && self.put.is_empty() && self.whole.is_empty()
    }

    /// The ids of the elements this changes in `before`: what somebody has to hold to make the change.
    /// A room whose outline alone follows its walls is not counted: nobody edited the room itself.
    pub fn touched(&self, before: &Project) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = self.del.values().flatten().cloned().collect();
        for (list, items) in &self.set {
            for item in items {
                let Some(id) = item.get("id").and_then(Value::as_str) else { continue };
                if list == "rooms" && only_outline(before, id, item) {
                    continue;
                }
                out.insert(id.to_string());
            }
        }
        for table in BY_ELEMENT {
            out.extend(self.put.get(table).into_iter().flat_map(|t| t.keys().cloned()));
        }
        out
    }
}

fn only_outline(before: &Project, id: &str, now: &Value) -> bool {
    let Some(mut was) = before.rooms.iter().find(|r| r.id == id).and_then(|r| serde_json::to_value(r).ok()) else { return false };
    let mut now = now.clone();
    for v in [&mut was, &mut now] {
        if let Some(o) = v.as_object_mut() {
            o.remove("points");
        }
    }
    was == now
}

fn diff_list<T: Serialize + PartialEq>(key: &str, a: &[T], b: &[T], id: impl Fn(&T) -> &str, out: &mut Patch) {
    if a == b {
        return;
    }
    let was: HashMap<&str, &T> = a.iter().map(|x| (id(x), x)).collect();
    let now: HashSet<&str> = b.iter().map(&id).collect();
    let set: Vec<Value> = b.iter().filter(|x| was.get(id(x)).is_none_or(|w| w != x)).filter_map(|x| serde_json::to_value(x).ok()).collect();
    let del: Vec<String> = a.iter().map(&id).filter(|i| !now.contains(i)).map(str::to_string).collect();
    // What applying those alone would leave: the survivors in place, the new ones at the end.
    let plain: Vec<&str> = a.iter().map(&id).filter(|i| now.contains(i)).chain(b.iter().map(&id).filter(|i| !was.contains_key(i))).collect();
    if !ANY_ORDER.contains(&key) && !plain.iter().copied().eq(b.iter().map(&id)) {
        out.order.insert(key.into(), b.iter().map(|x| id(x).to_string()).collect());
    }
    if !set.is_empty() {
        out.set.insert(key.into(), set);
    }
    if !del.is_empty() {
        out.del.insert(key.into(), del);
    }
}

fn diff_table<T: Serialize + PartialEq>(key: &str, a: &BTreeMap<String, T>, b: &BTreeMap<String, T>, out: &mut Patch) {
    if a == b {
        return;
    }
    let mut entries: BTreeMap<String, Value> = b.iter().filter(|(k, v)| a.get(*k) != Some(v)).filter_map(|(k, v)| Some((k.clone(), serde_json::to_value(v).ok()?))).collect();
    entries.extend(a.keys().filter(|k| !b.contains_key(*k)).map(|k| (k.clone(), Value::Null)));
    out.put.insert(key.into(), entries);
}

fn read<T: DeserializeOwned>(key: &str, value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|e| format!("The change to {key} could not be read: {e}."))
}

fn apply_list<T: DeserializeOwned + Clone>(key: &str, copies: &mut [&mut Vec<T>], id: impl Fn(&T) -> &str, patch: &Patch) -> Result<(), String> {
    // Read once, then put into every copy.
    let set: Vec<T> = patch.set.get(key).into_iter().flatten().map(|v| read(key, v)).collect::<Result<_, _>>()?;
    let del: HashSet<&str> = patch.del.get(key).into_iter().flatten().map(String::as_str).collect();
    let order = patch.order.get(key);
    if set.is_empty() && del.is_empty() && order.is_none() {
        return Ok(());
    }
    for list in copies.iter_mut() {
        if !del.is_empty() {
            list.retain(|x| !del.contains(id(x)));
        }
        let at: HashMap<String, usize> = list.iter().enumerate().map(|(i, x)| (id(x).to_string(), i)).collect();
        for item in &set {
            match at.get(id(item)) {
                Some(i) => list[*i] = item.clone(),
                None => list.push(item.clone()),
            }
        }
        if let Some(order) = order {
            let place: HashMap<&str, usize> = order.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
            // Anything the order does not know of stays at the end, as it was.
            list.sort_by_key(|x| place.get(id(x)).copied().unwrap_or(usize::MAX));
        }
    }
    Ok(())
}

fn apply_table<T: DeserializeOwned + Clone>(key: &str, copies: &mut [&mut BTreeMap<String, T>], patch: &Patch) -> Result<(), String> {
    let Some(entries) = patch.put.get(key) else { return Ok(()) };
    for (k, v) in entries {
        let value: Option<T> = if v.is_null() { None } else { Some(read(key, v)?) };
        for table in copies.iter_mut() {
            match &value {
                Some(value) => {
                    table.insert(k.clone(), value.clone());
                }
                None => {
                    table.remove(k);
                }
            }
        }
    }
    Ok(())
}

fn apply_whole<T: DeserializeOwned + Clone>(key: &str, copies: &mut [&mut T], patch: &Patch) -> Result<(), String> {
    let Some(value) = patch.whole.get(key) else { return Ok(()) };
    let value: T = read(key, value)?;
    for copy in copies.iter_mut() {
        **copy = value.clone();
    }
    Ok(())
}

/// Every part of a project, by how it is compared. A field added to `Project` has to be added here too: the
/// pattern in `complete` names them all, and does not compile otherwise.
macro_rules! parts {
    (lists: $($list:ident = $lkey:literal),* ; tables: $($table:ident = $tkey:literal),* ; wholes: $($whole:ident = $wkey:literal),* ;) => {
        #[allow(dead_code)]
        fn complete(p: &Project) {
            let Project { version: _, $($list: _,)* $($table: _,)* $($whole: _),* } = p;
        }

        /// What has to change in `a` to make it `b`.
        pub fn diff(a: &Project, b: &Project) -> Patch {
            let mut out = Patch::default();
            $(diff_list($lkey, &a.$list, &b.$list, |x| &x.id, &mut out);)*
            $(diff_table($tkey, &a.$table, &b.$table, &mut out);)*
            $(if a.$whole != b.$whole { out.whole.insert($wkey.into(), serde_json::to_value(&b.$whole).unwrap_or_default()); })*
            out
        }

        /// Put a change into several copies of a project at once: the one on screen, and those its undo goes back to.
        /// Nothing is changed when the patch cannot be read or names a part no project has.
        pub fn apply_all(copies: &mut [&mut Project], patch: &Patch) -> Result<(), String> {
            const LISTS: &[&str] = &[$($lkey),*];
            const TABLES: &[&str] = &[$($tkey),*];
            const WHOLES: &[&str] = &[$($wkey),*];
            let unknown = patch.set.keys().chain(patch.del.keys()).chain(patch.order.keys()).find(|k| !LISTS.contains(&k.as_str()))
                .or_else(|| patch.put.keys().find(|k| !TABLES.contains(&k.as_str())))
                .or_else(|| patch.whole.keys().find(|k| !WHOLES.contains(&k.as_str())));
            if let Some(key) = unknown {
                return Err(format!("A project has no part called {key}."));
            }
            // Tried on an empty project first, so that one that cannot be read leaves every copy alone.
            let mut trial = crate::parse::new_project("trial");
            put_into(&mut [&mut trial], patch)?;
            put_into(copies, patch)
        }

        fn put_into(copies: &mut [&mut Project], patch: &Patch) -> Result<(), String> {
            $(apply_list($lkey, &mut copies.iter_mut().map(|p| &mut p.$list).collect::<Vec<_>>(), |x| &x.id, patch)?;)*
            $(apply_table($tkey, &mut copies.iter_mut().map(|p| &mut p.$table).collect::<Vec<_>>(), patch)?;)*
            $(apply_whole($wkey, &mut copies.iter_mut().map(|p| &mut p.$whole).collect::<Vec<_>>(), patch)?;)*
            Ok(())
        }
    };
}

parts! {
    lists: levels = "levels", walls = "walls", openings = "openings", slabs = "slabs", columns = "columns", stairs = "stairs",
        rooms = "rooms", grids = "grids", dimensions = "dimensions", texts = "texts", tags = "tags", railings = "railings",
        ramps = "ramps", components = "components", members = "members", footings = "footings", extrusions = "extrusions",
        sections = "sections", shafts = "shafts", details = "details", topos = "topos", options = "options", symbols = "symbols",
        plan_views = "planViews", groups = "groups", worksets = "worksets", parameters = "parameters", issues = "issues",
        systems = "systems", families = "families", sheets = "sheets", revisions = "revisions", view_marks = "viewMarks",
        opening_types = "openingTypes", phases = "phases", materials = "materials", types = "types";
    tables: option_of = "optionOf", title_block = "titleBlock", aligned_to = "alignedTo", schedule_columns = "scheduleColumns",
        keynotes = "keynotes", workset_of = "worksetOf", values = "values", data = "data", phasing = "phasing";
    wholes: name = "name", equal_spacing = "equalSpacing", notes = "notes", pinned = "pinned";
}

/// Drop what a change made elsewhere has left hanging: a door whose wall is gone, an element whose level is.
pub fn tidy(p: &mut Project) {
    let levels: HashSet<String> = p.levels.iter().map(|l| l.id.clone()).collect();
    macro_rules! on_levels {
        ($($list:ident),*) => { $(p.$list.retain(|x| levels.contains(&x.level_id));)* };
    }
    on_levels!(walls, slabs, columns, stairs, rooms, dimensions, texts, tags, railings, ramps, components, members, footings, extrusions, shafts, details, topos);
    let walls: HashSet<String> = p.walls.iter().map(|w| w.id.clone()).collect();
    p.openings.retain(|o| walls.contains(&o.wall_id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Kind, Point, Sel};
    use crate::Editor;

    fn house(session: &str) -> (Editor, String, String) {
        let mut e = Editor::new(session);
        let level = e.project.levels[0].id.clone();
        let a = e.add_wall(&level, Point::new(0.0, 0.0), Point::new(5.0, 0.0), None);
        let b = e.add_wall(&level, Point::new(5.0, 0.0), Point::new(5.0, 4.0), None);
        (e, a, b)
    }

    #[test]
    fn a_patch_makes_one_state_of_a_project_into_the_other() {
        let (mut e, a, b) = house("s");
        let before = e.project.clone();
        e.add_opening(&a, "door", 2.0, None).unwrap();
        e.delete(&[Sel::new(Kind::Wall, b.clone())]);
        e.set_name("Tower");
        e.project.phases.reverse();
        e.project.data.entry(a.clone()).or_default().insert("load".into(), 3.into());
        let patch = diff(&before, &e.project);
        assert!(patch.del["walls"] == [b.clone()] && patch.set["openings"].len() == 1 && patch.order.contains_key("phases") && !patch.set.contains_key("walls"));
        // Through JSON, as it travels.
        let sent: Patch = serde_json::from_str(&serde_json::to_string(&patch).unwrap()).unwrap();
        let mut copy = before.clone();
        apply_all(&mut [&mut copy], &sent).unwrap();
        assert_eq!(copy, e.project);
        // And back again.
        let back = diff(&copy, &before);
        apply_all(&mut [&mut copy], &back).unwrap();
        assert_eq!(copy, before);
        assert!(diff(&before, &before).is_empty());
        assert!(patch.touched(&before).contains(&b) && patch.touched(&before).contains(&a));
    }

    #[test]
    fn a_patch_that_cannot_be_read_changes_nothing() {
        let (mut e, ..) = house("s");
        let was = e.project.clone();
        for bad in [r#"{"whole":{"name":"X"},"set":{"walls":[{"id":"w"}]}}"#, r#"{"whole":{"name":"X","nothing":1}}"#, r#"{"del":{"secrets":["a"]}}"#] {
            let patch: Patch = serde_json::from_str(bad).unwrap();
            assert!(apply_all(&mut [&mut e.project], &patch).is_err(), "{bad}");
            assert_eq!(e.project, was);
        }
        assert!(serde_json::from_str::<Patch>(r#"{"else":{}}"#).is_err());
    }

    #[test]
    fn undo_takes_back_only_ones_own_work() {
        let (mut e, a, b) = house("mine");
        // Somebody else raises wall b and takes nothing else; then I raise wall a.
        let mut theirs = e.project.clone();
        theirs.walls.iter_mut().find(|w| w.id == b).unwrap().height = 4.5;
        let patch = diff(&e.project, &theirs);
        let sel = Sel::new(Kind::Wall, a.clone());
        let mut wall = serde_json::to_value(e.project.wall(&a).unwrap()).unwrap();
        wall["height"] = 2.0.into();
        e.put(&sel, &wall.to_string()).unwrap();
        e.apply_remote(&patch).unwrap();
        assert_eq!((e.project.wall(&a).unwrap().height, e.project.wall(&b).unwrap().height), (2.0, 4.5));
        assert!(e.undo());
        assert_eq!((e.project.wall(&a).unwrap().height, e.project.wall(&b).unwrap().height), (3.0, 4.5), "their wall stays as they made it");
        assert!(e.redo());
        assert_eq!((e.project.wall(&a).unwrap().height, e.project.wall(&b).unwrap().height), (2.0, 4.5));
        // A wall of mine that they have moved since stays: there is nothing of mine left to take back.
        let level = e.project.levels[0].id.clone();
        let c = e.add_wall(&level, Point::new(0.0, 9.0), Point::new(5.0, 9.0), None);
        let mut moved = e.project.clone();
        moved.walls.iter_mut().find(|w| w.id == c).unwrap().ay = 8.0;
        e.apply_remote(&diff(&e.project, &moved)).unwrap();
        assert!(e.undo() && e.project.wall(&c).is_some_and(|w| w.ay == 8.0), "it goes back to the step before");
        assert_eq!(e.project.wall(&a).unwrap().height, 3.0);
        assert!(e.redo());
        // The same with the walls of two people in another order, as when both drew at once.
        let d = e.add_wall(&level, Point::new(0.0, 12.0), Point::new(5.0, 12.0), None);
        let mut both = e.project.clone();
        both.walls.push(crate::model::Wall { id: "theirs".into(), ..both.walls[0].clone() });
        e.apply_remote(&diff(&e.project, &both)).unwrap();
        let mut moved = e.project.clone();
        moved.walls.iter_mut().find(|w| w.id == d).unwrap().ay = 11.0;
        e.apply_remote(&diff(&e.project, &moved)).unwrap();
        let steps = e.undo_steps();
        e.drop_empty_steps();
        assert_eq!(e.undo_steps(), steps - 1);
        // A wall they delete takes my door in it along, here and in what undo goes back to.
        e.add_opening(&b, "window", 2.0, None).unwrap();
        let gone = Patch { del: [("walls".to_string(), vec![b.clone()])].into(), ..Default::default() };
        e.apply_remote(&gone).unwrap();
        assert!(e.project.openings.is_empty());
        e.undo();
        assert!(e.project.wall(&b).is_none() && crate::parse::parse_project(&serde_json::to_string(&e.project).unwrap()).is_ok());
    }

    #[test]
    fn two_editors_and_a_server_come_to_agree() {
        let (mut asha, a, b) = house("asha");
        let mut server = asha.project.clone();
        asha.share();
        let mut ben = Editor::new("ben");
        ben.load(server.clone());
        ben.share();
        // Each changes something at the same moment, one with a length no decimal holds exactly.
        let wall = |e: &Editor, id: &str, h: f64| { let mut w = serde_json::to_value(e.project.wall(id).unwrap()).unwrap(); w["height"] = h.into(); w.to_string() };
        let (ja, jb) = (wall(&asha, &a, 2.0 + 0.1 + 0.2), wall(&ben, &b, 10.0 / 3.0));
        asha.put(&Sel::new(Kind::Wall, a.clone()), &ja).unwrap();
        ben.put(&Sel::new(Kind::Wall, b.clone()), &jb).unwrap();
        for (from_asha, patch) in [(true, asha.local_changes().unwrap()), (false, ben.local_changes().unwrap())] {
            let patch: Patch = serde_json::from_str(&serde_json::to_string(&patch).unwrap()).unwrap();
            apply_all(&mut [&mut server], &patch).unwrap();
            asha.accept(&patch, from_asha).unwrap();
            ben.accept(&patch, !from_asha).unwrap();
        }
        assert_eq!((&asha.project, &ben.project), (&server, &server));
        assert!(asha.local_changes().is_none() && ben.local_changes().is_none(), "nothing is left to send");
        // Each adds a wall at the same moment: the walls come to stand in one order, so their names agree.
        let level = server.levels[0].id.clone();
        asha.add_wall(&level, Point::new(0.0, 7.0), Point::new(5.0, 7.0), None);
        ben.add_wall(&level, Point::new(0.0, 8.0), Point::new(5.0, 8.0), None);
        for (from_asha, patch) in [(false, ben.local_changes().unwrap()), (true, asha.local_changes().unwrap())] {
            apply_all(&mut [&mut server], &patch).unwrap();
            asha.accept(&patch, from_asha).unwrap();
            ben.accept(&patch, !from_asha).unwrap();
        }
        assert_eq!((&asha.project, &ben.project), (&server, &server));
        // Away for a while: what Ben missed comes in, and what he did meanwhile is still his to send.
        ben.set_name("Ben's name");
        server.walls[0].height = 9.0;
        ben.catch_up(server.clone()).unwrap();
        assert_eq!((ben.project.walls[0].height, ben.project.name.as_str()), (9.0, "Ben's name"));
        assert_eq!(ben.local_changes().unwrap().whole.len(), 1);
        // Refused, it goes back.
        ben.give_way().unwrap();
        assert_eq!(ben.project, server);
    }

    #[test]
    fn a_room_that_only_follows_its_walls_is_nobodys_edit() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let corners = [(0.0, 0.0), (5.0, 0.0), (5.0, 4.0), (0.0, 4.0), (0.0, 0.0)];
        for w in corners.windows(2) {
            e.add_wall(&level, Point::new(w[0].0, w[0].1), Point::new(w[1].0, w[1].1), None);
        }
        let room = e.add_room_at(&level, Point::new(2.0, 2.0)).unwrap();
        let before = e.project.clone();
        e.project.rooms[0].points[0].x -= 0.5;
        assert!(diff(&before, &e.project).touched(&before).is_empty());
        e.project.rooms[0].name = "Study".into();
        assert!(diff(&before, &e.project).touched(&before).contains(&room));
    }
}
