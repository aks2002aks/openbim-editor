//! Finding things in a large project without going through all of it each time.
//!
//! A job that asks the same project many questions, such as building its shapes or a schedule, runs inside `with`.
//! While it does, the answers come from tables that are made the first time they are needed. The project cannot
//! change meanwhile, since the job borrows it; outside of `with` everything is looked for one by one, as ever.

use crate::model::{Column, Component, Extrusion, Member, Opening, Project, Room, Slab, Wall};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::rc::Rc;

/// An element with an id of its own.
pub trait Named {
    fn named(&self) -> &str;
}
macro_rules! named {
    ($($kind:ty),*) => { $(impl Named for $kind { fn named(&self) -> &str { &self.id } })* };
}
named!(Wall, Opening, Slab, Component, Column, Member, Extrusion, Room);

/// Where the names of a list are, by a hash of each.
type Places = Rc<HashMap<u64, u32>>;

#[derive(Default)]
struct Tables {
    project: usize,
    /// By where the list lies in memory, and how long it is.
    lists: HashMap<(usize, usize), Places>,
    /// The openings of each wall.
    hosted: Option<Rc<HashMap<String, Vec<u32>>>>,
    /// The walls that end in each square metre of the plan.
    ends: Option<Rc<HashMap<(i64, i64), Vec<u32>>>>,
    /// What number each element has among those of its sort on its level.
    numbers: Option<Rc<HashMap<String, usize>>>,
}

thread_local! {
    static NOW: RefCell<Option<Tables>> = const { RefCell::new(None) };
}

/// Puts back what was there before, also when the job panics.
struct Before(Option<Tables>);
impl Drop for Before {
    fn drop(&mut self) {
        NOW.with(|now| *now.borrow_mut() = self.0.take());
    }
}

fn address(p: &Project) -> usize {
    std::ptr::from_ref(p) as usize
}

/// Runs a job that asks this project many questions.
pub fn with<R>(p: &Project, job: impl FnOnce() -> R) -> R {
    if NOW.with(|now| now.borrow().as_ref().is_some_and(|t| t.project == address(p))) {
        return job();
    }
    let _before = Before(NOW.with(|now| now.borrow_mut().replace(Tables { project: address(p), ..Tables::default() })));
    job()
}

fn hash(id: &str) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(id)
}

/// The element of a list with this id.
pub fn find<'a, T: Named>(list: &'a [T], id: &str) -> Option<&'a T> {
    find_by(list, id, T::named)
}

/// The same for a list whose elements say their id in another way.
pub fn find_by<'a, T>(list: &'a [T], id: &str, named: impl Fn(&T) -> &str) -> Option<&'a T> {
    let one_by_one = || list.iter().find(|x| named(x) == id);
    // A short list is gone through sooner than a table is made.
    if list.len() < 32 {
        return one_by_one();
    }
    let places = NOW.with(|now| {
        now.borrow_mut().as_mut().map(|t| {
            Rc::clone(t.lists.entry((list.as_ptr() as usize, list.len())).or_insert_with(|| {
                let mut places = HashMap::with_capacity(list.len());
                for (i, x) in list.iter().enumerate() {
                    places.entry(hash(named(x))).or_insert(i as u32);
                }
                Rc::new(places)
            }))
        })
    });
    let hinted = places.and_then(|p| p.get(&hash(id)).copied()).and_then(|i| list.get(i as usize)).filter(|x| named(x) == id);
    hinted.or_else(one_by_one)
}

fn table<T: Clone>(p: &Project, get: impl Fn(&mut Tables) -> &mut Option<T>, make: impl FnOnce() -> T) -> Option<T> {
    let has = NOW.with(|now| now.borrow_mut().as_mut().filter(|t| t.project == address(p)).map(|t| get(t).clone()))?;
    Some(has.unwrap_or_else(|| {
        // Made outside the borrow: making it may ask questions of its own.
        let made = make();
        NOW.with(|now| {
            if let Some(t) = now.borrow_mut().as_mut() {
                *get(t) = Some(made.clone());
            }
        });
        made
    }))
}

/// Where walls are kept that are so thick that their ends reach far.
const THICK: (i64, i64) = (i64::MAX, i64::MAX);

/// The openings of a wall, in the project's order.
pub fn openings_of<'a>(p: &'a Project, wall: &str) -> Vec<&'a Opening> {
    let hosted = table(p, |t| &mut t.hosted, || {
        let mut all: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, o) in p.openings.iter().enumerate() {
            all.entry(o.wall_id.clone()).or_default().push(i as u32);
        }
        Rc::new(all)
    });
    match hosted {
        Some(all) => all.get(wall).into_iter().flatten().map(|&i| &p.openings[i as usize]).collect(),
        None => p.openings.iter().filter(|o| o.wall_id == wall).collect(),
    }
}

/// The walls that may end at a point: all with an end within a metre of it, and any thicker than that, among others, in the project's order. None where that is not known.
pub fn walls_ending(p: &Project, x: f64, y: f64) -> Option<Vec<&Wall>> {
    let square = |n: f64| n.floor() as i64;
    let ends = table(p, |t| &mut t.ends, || {
        let mut all: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        for (i, w) in p.walls.iter().enumerate() {
            for at in [(square(w.ax), square(w.ay)), if w.thickness > 0.9 { THICK } else { (square(w.bx), square(w.by)) }] {
                all.entry(at).or_default().push(i as u32);
            }
        }
        Rc::new(all)
    })?;
    let mut near: Vec<u32> = (square(x - 1.0)..=square(x + 1.0)).flat_map(|i| (square(y - 1.0)..=square(y + 1.0)).map(move |j| (i, j))).chain([THICK]).filter_map(|at| ends.get(&at)).flatten().copied().collect();
    near.sort_unstable();
    near.dedup();
    Some(near.into_iter().map(|i| &p.walls[i as usize]).collect())
}

/// What number an element has among those of its sort on its level: "Wall 12" is the twelfth. None where that is not known.
pub fn number(p: &Project, id: &str) -> Option<usize> {
    table(p, |t| &mut t.numbers, || {
        let mut numbers = HashMap::new();
        let mut last: HashMap<(&str, &str, &str), usize> = HashMap::new();
        fn count<'a>(numbers: &mut HashMap<String, usize>, last: &mut HashMap<(&'a str, &'a str, &'a str), usize>, id: &str, sort: (&'a str, &'a str, &'a str)) {
            let n = last.entry(sort).or_default();
            *n += 1;
            numbers.entry(id.to_string()).or_insert(*n);
        }
        p.walls.iter().for_each(|x| count(&mut numbers, &mut last, &x.id, ("wall", &x.level_id, "")));
        p.columns.iter().for_each(|x| count(&mut numbers, &mut last, &x.id, ("column", &x.level_id, "")));
        p.stairs.iter().for_each(|x| count(&mut numbers, &mut last, &x.id, ("stair", &x.level_id, "")));
        p.components.iter().for_each(|x| count(&mut numbers, &mut last, &x.id, ("component", &x.level_id, "")));
        p.members.iter().for_each(|x| count(&mut numbers, &mut last, &x.id, ("member", &x.level_id, &x.role)));
        p.slabs.iter().for_each(|x| count(&mut numbers, &mut last, &x.id, ("slab", &x.level_id, &x.kind)));
        for x in &p.openings {
            if let Some(host) = find(&p.walls, &x.wall_id) {
                count(&mut numbers, &mut last, &x.id, ("opening", &host.level_id, &x.kind));
            }
        }
        Rc::new(numbers)
    })?
    .get(id)
    .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_project;

    #[test]
    fn the_tables_give_what_a_search_gives() {
        let walls: Vec<String> = (0..60).map(|i| format!(r#"{{"id":"w{i}","levelId":"{}","ax":{i},"ay":0,"bx":{},"by":3,"thickness":0.2,"height":3}}"#, if i % 2 == 0 { "l" } else { "m" }, i + 1)).collect();
        let doors: Vec<String> = (0..50).map(|i| format!(r#"{{"id":"o{i}","wallId":"w{}","kind":"{}","offset":1,"width":0.5,"height":2,"sill":0}}"#, i % 40, if i % 3 == 0 { "door" } else { "window" })).collect();
        let p = parse_project(&format!(r#"{{"version":1,"name":"T","levels":[{{"id":"l","name":"G","elevation":0,"height":3}},{{"id":"m","name":"1","elevation":3,"height":3}}],"walls":[{}],"openings":[{}]}}"#, walls.join(","), doors.join(","))).unwrap();
        let ids = |list: Vec<&Opening>| list.iter().map(|o| o.id.clone()).collect::<Vec<_>>();
        let slow: Vec<_> = p.walls.iter().map(|w| ids(openings_of(&p, &w.id))).collect();
        assert!(number(&p, "w3").is_none() && walls_ending(&p, 0.0, 0.0).is_none(), "outside of a job nothing is kept");
        with(&p, || {
            assert_eq!(p.walls.iter().map(|w| ids(openings_of(&p, &w.id))).collect::<Vec<_>>(), slow);
            assert_eq!(find(&p.walls, "w37").map(|w| w.ax), Some(37.0));
            assert!(find(&p.walls, "none").is_none());
            assert_eq!((number(&p, "w0"), number(&p, "w1"), number(&p, "w4")), (Some(1), Some(1), Some(3)));
            assert!(walls_ending(&p, 5.0, 0.0).unwrap().iter().any(|w| w.id == "w5"));
        });
        assert!(number(&p, "w3").is_none());
    }
}
