//! The component families and how each is built.
//!
//! The list, `families.txt`, follows the names and folders of Autodesk's own Revit library. No file of that
//! library is used: every family is built here from its size and a few words about it, such as how many doors
//! and drawers a cabinet has. Sizes are the usual ones for such a thing, and each placed one can be given its own.
//!
//! In a family's axes x runs across its width, y up from the floor and z from its back (-) to its front (+).

use crate::solids::{Form, Look, DARK, GLASS, METAL, STEEL, WHITE, WOOD};
use serde::Serialize;
use std::f64::consts::TAU;
use std::sync::LazyLock;

mod city;
mod fitted;
mod green;
mod home;
mod kitchen;
mod leisure;
mod machines;

type Parts = Vec<(Form, Look)>;

/// A family of placeable components: its category and the size a new one starts at.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub material_id: &'static str,
    /// What can be set on it beside its size and material: "hob", "sink" and "second" (a second material), with commas.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub takes: &'static str,
    /// How it is built, and the words about it: "doors=2 drawers=1".
    #[serde(skip)]
    build: &'static str,
    #[serde(skip)]
    words: &'static str,
}

impl Family {
    /// Whether it is of our own design, and not a shape for a name in a published index.
    pub fn build_is_ours(&self) -> bool {
        ["home", "machine", "kitchen", "fitted", "green", "leisure", "city"].contains(&self.build)
    }
}

/// Every family, in the order they are listed.
pub static FAMILIES: LazyLock<Vec<Family>> = LazyLock::new(|| {
    include_str!("families.txt")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&'static str> = l.split('|').collect();
            let mm = |i: usize| f.get(i)?.parse::<f64>().ok().map(|v| v / 1000.0);
            let words = f.get(8).copied().unwrap_or("");
            Some(Family { takes: Words(words).get("takes").unwrap_or(""), id: f[0], name: f[1], category: f[2], width: mm(3)?, depth: mm(4)?, height: mm(5)?, material_id: f.get(6)?, build: f.get(7).copied().unwrap_or(""), words })
        })
        .collect()
});

pub fn family(id: &str) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| f.id == id)
}

/// The words about a family.
struct Words(&'static str);
impl Words {
    fn get(&self, key: &str) -> Option<&'static str> {
        self.0.split(' ').find_map(|w| w.split_once('=').and_then(|(k, v)| (k == key).then_some(v)).or((w == key).then_some("")))
    }
    fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
    fn n(&self, key: &str, otherwise: usize) -> usize {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(otherwise)
    }
    /// A length given in millimetres.
    fn mm(&self, key: &str, otherwise: f64) -> f64 {
        self.get(key).and_then(|v| v.parse::<f64>().ok()).map_or(otherwise, |v| v / 1000.0)
    }
}

const OWN: Look = Look::Own;
const LIGHT: Look = Look::Paint(0xfff6dc, 0.0);
const WATER: Look = Look::Paint(0xd7e8ef, 0.0);
const LEAF: Look = Look::Paint(0x5f8a4b, 0.0);
const RED: Look = Look::Paint(0xb3392f, 0.0);
const CONCRETE: Look = Look::Paint(0xa7abaf, 0.0);
const BLACK_GLASS: Look = Look::Paint(0x1c2126, 0.0);
const CLOTH: Look = Look::Paint(0x5a6270, 0.0);

fn bx(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, look: Look) -> (Form, Look) {
    (Form::Box([x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1), z0.min(z1), z0.max(z1)]), look)
}
fn cyl(x: f64, z: f64, y0: f64, y1: f64, r0: f64, r1: f64, look: Look) -> (Form, Look) {
    (Form::Bar([x, y0, z], [x, y1, z], r0, r1), look)
}
fn bar(a: [f64; 3], b: [f64; 3], r: f64, look: Look) -> (Form, Look) {
    (Form::Bar(a, b, r, r), look)
}
fn ball(x: f64, y: f64, z: f64, rx: f64, ry: f64, rz: f64, look: Look) -> (Form, Look) {
    (Form::Ball([x, y, z], [rx, ry, rz]), look)
}
fn oval(x: f64, z: f64, rx: f64, rz: f64, y0: f64, y1: f64, look: Look) -> (Form, Look) {
    (Form::Plan((0..24).map(|i| TAU * i as f64 / 24.0).map(|t| (x + rx * t.cos(), z + rz * t.sin())).collect(), y0, y1), look)
}
/// A flat piece with a hole: what is left between an outer and an inner oval.
fn ring(x: f64, z: f64, outer: (f64, f64), inner: (f64, f64), y0: f64, y1: f64, look: Look) -> Parts {
    const N: usize = 20;
    let at = |i: usize, r: (f64, f64)| {
        let t = TAU * (i % N) as f64 / N as f64;
        (x + r.0 * t.cos(), z + r.1 * t.sin())
    };
    (0..N).map(|i| (Form::Plan(vec![at(i, inner), at(i, outer), at(i + 1, outer), at(i + 1, inner)], y0, y1), look)).collect()
}
/// A flat rectangle with a rectangular hole.
fn frame(o: [f64; 4], i: [f64; 4], y0: f64, y1: f64, look: Look) -> Parts {
    vec![bx(o[0], o[1], y0, y1, o[2], i[2], look), bx(o[0], o[1], y0, y1, i[3], o[3], look), bx(o[0], i[0], y0, y1, i[2], i[3], look), bx(i[1], o[1], y0, y1, i[2], i[3], look)]
}
/// A panel standing upright and facing front, with a hole: a door's frame round its glass.
fn upright(o: [f64; 4], rim: f64, z0: f64, z1: f64, look: Look) -> Parts {
    let [x0, x1, y0, y1] = o;
    vec![bx(x0, x1, y0, y0 + rim, z0, z1, look), bx(x0, x1, y1 - rim, y1, z0, z1, look), bx(x0, x0 + rim, y0 + rim, y1 - rim, z0, z1, look), bx(x1 - rim, x1, y0 + rim, y1 - rim, z0, z1, look)]
}
/// Turned by quarter turns and moved. Pieces drawn as a side view are only moved.
fn placed(parts: Parts, quarters: usize, dx: f64, dy: f64, dz: f64) -> Parts {
    let turn = |x: f64, z: f64| match quarters % 4 {
        1 => (-z, x),
        2 => (-x, -z),
        3 => (z, -x),
        _ => (x, z),
    };
    parts
        .into_iter()
        .map(|(form, look)| {
            let form = match form {
                Form::Box([x0, x1, y0, y1, z0, z1]) => {
                    let ((a, c), (b, d)) = (turn(x0, z0), turn(x1, z1));
                    Form::Box([a.min(b) + dx, a.max(b) + dx, y0 + dy, y1 + dy, c.min(d) + dz, c.max(d) + dz])
                }
                Form::Plan(o, y0, y1) => Form::Plan(o.into_iter().map(|(x, z)| turn(x, z)).map(|(x, z)| (x + dx, z + dz)).collect(), y0 + dy, y1 + dy),
                Form::Side(o, z0, z1) => Form::Side(o.into_iter().map(|(x, y)| (x + dx, y + dy)).collect(), z0 + dz, z1 + dz),
                Form::Bar(a, b, r, s) => {
                    let m = |p: [f64; 3]| {
                        let (x, z) = turn(p[0], p[2]);
                        [x + dx, p[1] + dy, z + dz]
                    };
                    Form::Bar(m(a), m(b), r, s)
                }
                Form::Ball(m, r) => {
                    let (x, z) = turn(m[0], m[2]);
                    Form::Ball([x + dx, m[1] + dy, z + dz], if quarters % 2 == 1 { [r[2], r[1], r[0]] } else { r })
                }
            };
            (form, look)
        })
        .collect()
}
fn legs(w: f64, d: f64, top: f64, size: f64, look: Look) -> Parts {
    [-1.0, 1.0].iter().flat_map(|i| [-1.0, 1.0].iter().map(move |j| (i, j))).map(|(i, j)| {
        let (x, z) = (i * (w / 2.0 - size), j * (d / 2.0 - size));
        bx(x - size / 2.0, x + size / 2.0, 0.0, top, z - size / 2.0, z + size / 2.0, look)
    }).collect()
}
fn tap(x: f64, z: f64, y: f64, reach: f64) -> Parts {
    vec![cyl(x, z, y, y + 0.16, 0.012, 0.012, METAL), bar([x, y + 0.16, z], [x, y + 0.13, z + reach], 0.009, METAL), cyl(x - 0.08, z, y, y + 0.05, 0.014, 0.014, METAL), cyl(x + 0.08, z, y, y + 0.05, 0.014, 0.014, METAL)]
}
/// A bowl let into something: its sides and bottom below `y`.
fn bowl(x: f64, z: f64, w: f64, d: f64, y: f64, deep: f64, round: bool, look: Look) -> Parts {
    let t = 0.012;
    if round {
        let mut out = ring(x, z, (w / 2.0, d / 2.0), (w / 2.0 - t, d / 2.0 - t), y - deep, y, look);
        out.push(oval(x, z, w / 2.0, d / 2.0, y - deep, y - deep + t, look));
        return out;
    }
    let mut out = frame([x - w / 2.0, x + w / 2.0, z - d / 2.0, z + d / 2.0], [x - w / 2.0 + t, x + w / 2.0 - t, z - d / 2.0 + t, z + d / 2.0 - t], y - deep, y, look);
    out.push(bx(x - w / 2.0, x + w / 2.0, y - deep, y - deep + t, z - d / 2.0, z + d / 2.0, look));
    out
}
/// A top with a hole for a bowl, square or round.
fn top_with_hole(o: [f64; 4], x: f64, z: f64, w: f64, d: f64, round: bool, y0: f64, y1: f64, look: Look) -> Parts {
    let mut out = frame(o, [x - w / 2.0, x + w / 2.0, z - d / 2.0, z + d / 2.0], y0, y1, look);
    if round {
        for (i, j) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let mut corner = vec![(x + i * w / 2.0, z + j * d / 2.0)];
            corner.extend((0..=6).map(|k| TAU / 4.0 * k as f64 / 6.0).map(|t| (x + i * w / 2.0 * t.cos(), z + j * d / 2.0 * t.sin())));
            out.push((Form::Plan(corner, y0, y1), look));
        }
    }
    out
}

/// The front of a cabinet between `x0` and `x1`: drawers above, doors below, each with its handle.
fn fronts(k: &Words, x0: f64, x1: f64, y0: f64, y1: f64, z: f64) -> Parts {
    let mut out = vec![];
    let (doors, drawers, cols) = (k.n("doors", 0), k.n("drawers", 0), k.n("cols", 1).max(1));
    let (g, t) = (0.003, 0.018);
    let mut low = y0;
    let high = y1;
    let across = |n: usize, i: usize| (x0 + (x1 - x0) * i as f64 / n as f64 + g / 2.0, x0 + (x1 - x0) * (i + 1) as f64 / n as f64 - g / 2.0);
    let mut head = high;
    if drawers > 0 && doors > 0 {
        // One row of drawers over the doors.
        head = high - 0.16;
        for i in 0..drawers {
            let (a, b) = across(drawers, i);
            out.push(bx(a, b, head + g, high, z, z + t, OWN));
            out.push(bar([(a + b) / 2.0 - 0.05, (head + high) / 2.0, z + t + 0.02], [(a + b) / 2.0 + 0.05, (head + high) / 2.0, z + t + 0.02], 0.005, METAL));
        }
    } else if drawers > 0 {
        let rows = drawers.div_ceil(cols);
        for c in 0..cols {
            let (a, b) = across(cols, c);
            for r in 0..rows {
                let (p, q) = (y0 + (y1 - y0) * r as f64 / rows as f64 + g, y0 + (y1 - y0) * (r + 1) as f64 / rows as f64);
                out.push(bx(a, b, p, q, z, z + t, OWN));
                out.push(bar([(a + b) / 2.0 - 0.05, (p + q) / 2.0, z + t + 0.02], [(a + b) / 2.0 + 0.05, (p + q) / 2.0, z + t + 0.02], 0.005, METAL));
            }
        }
        low = high;
    }
    if doors > 0 && head - low > 0.05 {
        let rows = k.n("rows", 1).max(1);
        for r in 0..rows {
            let (p, q) = (low + (head - low) * r as f64 / rows as f64 + g, low + (head - low) * (r + 1) as f64 / rows as f64);
            for i in 0..doors {
                let (a, b) = across(doors, i);
                if k.has("glass") {
                    out.extend(upright([a, b, p, q], 0.05, z, z + t, OWN));
                    out.push(bx(a + 0.05, b - 0.05, p + 0.05, q - 0.05, z + 0.006, z + 0.01, GLASS));
                } else {
                    out.push(bx(a, b, p, q, z, z + t, OWN));
                }
                // Handles meet in the middle of a pair, and sit where the hand is: high on a base unit, low on a wall one.
                let x = if doors == 1 || i % 2 == 0 { b - 0.04 } else { a + 0.04 };
                let y = if k.has("upper") { p + 0.12 } else { q - 0.12 };
                out.push(bar([x, y - 0.05, z + t + 0.02], [x, y + 0.05, z + t + 0.02], 0.005, METAL));
            }
        }
    }
    out
}

fn cabinet(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let mut out = vec![];
    let (x, b, f, t) = (w / 2.0, -d / 2.0, d / 2.0 - 0.02, 0.018);
    let toe = if k.has("upper") || k.has("notoe") { 0.0 } else { 0.1 };
    if toe > 0.0 {
        out.push(bx(-x, x, 0.0, toe, b, f - 0.06, DARK));
    }
    if k.has("corner") {
        // Set across a corner: square at the back, its front cut away or turned in.
        let c = k.mm("side", 0.6).min(w * 0.75).min(d * 0.75);
        let outline = if k.has("angled") { vec![(-x, b), (x, b), (x, b + c), (-x + c, d / 2.0), (-x, d / 2.0)] } else { vec![(-x, b), (x, b), (x, b + c), (-x + c, b + c), (-x + c, d / 2.0), (-x, d / 2.0)] };
        out.push((Form::Plan(outline, toe, h), OWN));
        return out;
    }
    if k.has("shelf") || k.has("bins") || k.has("glass") {
        // Open, so that what is inside shows.
        out.extend([bx(-x, -x + t, toe, h, b, f, OWN), bx(x - t, x, toe, h, b, f, OWN), bx(-x + t, x - t, toe, h, b, b + 0.006, OWN), bx(-x + t, x - t, h - t, h, b, f, OWN), bx(-x + t, x - t, toe, toe + t, b, f, OWN)]);
        let n = k.n("shelf", if h > 1.5 { 4 } else { 1 });
        for i in 1..=n {
            let y = toe + (h - toe) * i as f64 / (n + 1) as f64;
            out.push(bx(-x + t, x - t, y, y + t, b, f - 0.02, OWN));
        }
        if k.has("plates") {
            for i in 1..(w / 0.05) as usize {
                let px = -x + i as f64 * 0.05;
                out.push(bar([px, toe + 0.05, f - 0.03], [px, h - 0.05, f - 0.03], 0.004, OWN));
            }
        }
        if let Some(n) = k.get("bins").and_then(|n| n.parse::<usize>().ok()) {
            for i in 0..n {
                let (a, z) = (-x + w * i as f64 / n as f64 + 0.03, -x + w * (i + 1) as f64 / n as f64 - 0.03);
                out.push(bx(a, z, toe + 0.05, toe + 0.45, b + 0.05, f - 0.03, CLOTH));
            }
        }
    } else if k.has("sink") {
        // Hollow under a top with a hole, for the bowl to hang in.
        out.extend(frame([-x, x, b, f], [-x + t, x - t, b + t, f - t], toe, h - 0.03, OWN));
        out.extend(top_with_hole([-x, x, b, f], 0.0, 0.0, (w * 0.7).min(0.55), d * 0.65, false, h - 0.03, h, OWN));
    } else {
        out.push(bx(-x, x, toe, h, b, f, OWN));
    }
    out.extend(fronts(k, -x, x, toe, h, f));
    if k.has("sink") {
        out.extend(bowl(0.0, 0.0, (w * 0.7).min(0.55), d * 0.65, h, 0.16, false, STEEL));
        out.extend(tap(0.0, b + 0.07, h, 0.18));
    }
    out
}

fn worktop(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let mut out = vec![];
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let t = 0.04;
    let y = h - t;
    let arm = 0.62_f64.min(d * 0.8).min(w * 0.8);
    let (sink, round, n) = (k.has("sink"), k.has("round"), k.n("holes", if k.has("hole") || k.has("sink") { 1 } else { 0 }));
    let deep = if k.has("l") { arm } else { d };
    let o = [-x, x, b, b + deep];
    if n == 0 {
        out.push(bx(o[0], o[1], y, h, o[2], o[3], OWN));
    }
    for i in 0..n {
        // One hole to each share of the top.
        let (a, z) = (o[0] + w * i as f64 / n as f64, o[0] + w * (i + 1) as f64 / n as f64);
        let (hw, hd) = if round { ((z - a) * 0.6, deep * 0.6) } else { (((z - a) * 0.6).min(0.8), deep * 0.65) };
        let hw = if round { hw.min(hd) } else { hw };
        let (cx, cz) = ((a + z) / 2.0, b + deep * 0.52);
        out.extend(top_with_hole([a, z, o[2], o[3]], cx, cz, hw, hd, round, y, h, OWN));
        if sink {
            out.extend(bowl(cx, cz, hw, hd, h, 0.18, round, STEEL));
            out.extend(tap(cx, cz - hd / 2.0 - 0.04, h, hd * 0.4));
        }
    }
    if k.has("l") {
        out.push(bx(-x, -x + arm, y, h, b + arm, f, OWN));
    }
    if !k.has("island") {
        out.push(bx(-x, x, h, h + 0.1, b, b + 0.02, OWN));
    }
    out
}

fn table(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let mut out = vec![];
    let t = k.mm("t", 0.03);
    let top = if k.has("glass") { GLASS } else { OWN };
    let (reach_x, reach_z) = if k.has("chairs") { (w - 1.0, d - 1.0) } else { (w, d) };
    let (tw, td) = (reach_x.max(w * 0.4), reach_z.max(d * 0.4));
    if k.has("oval") {
        out.push(oval(0.0, 0.0, tw / 2.0, td / 2.0, h - t, h, top));
    } else if k.has("boat") {
        let (a, c) = (tw / 2.0, td / 2.0);
        out.push((Form::Plan(vec![(-a, -c * 0.7), (0.0, -c), (a, -c * 0.7), (a, c * 0.7), (0.0, c), (-a, c * 0.7)], h - t, h), top));
    } else {
        out.push(bx(-tw / 2.0, tw / 2.0, h - t, h, -td / 2.0, td / 2.0, top));
    }
    match k.get("base").unwrap_or("legs") {
        "pedestal" => {
            let n = if tw > 1.9 { 2 } else { 1 };
            for i in 0..n {
                let x = if n == 1 { 0.0 } else { (i as f64 - 0.5) * tw * 0.5 };
                out.push(cyl(x, 0.0, 0.02, h - t, 0.04, 0.04, METAL));
                out.push(cyl(x, 0.0, 0.0, 0.02, (td * 0.3).min(0.35), (td * 0.3).min(0.35), METAL));
            }
        }
        "panel" => out.extend([-1.0, 1.0].map(|s| bx(s * (tw / 2.0 - 0.12) - 0.02, s * (tw / 2.0 - 0.12) + 0.02, 0.0, h - t, -td * 0.4, td * 0.4, OWN))),
        "cross" => {
            // Two flat bars a side, crossing: as under Mies van der Rohe's table.
            for s in [-1.0, 1.0] {
                let z = s * td * 0.38;
                out.push(bar([-tw * 0.38, 0.0, z], [tw * 0.38, h - t, z], 0.012, METAL));
                out.push(bar([tw * 0.38, 0.0, z], [-tw * 0.38, h - t, z], 0.012, METAL));
            }
        }
        "slats" => {
            out.extend(legs(tw, td, h - t, 0.05, OWN));
            out.push(bx(-tw / 2.0 + 0.05, tw / 2.0 - 0.05, 0.12, 0.14, -td / 2.0 + 0.05, td / 2.0 - 0.05, OWN));
            for i in 0..5 {
                for s in [-1.0, 1.0] {
                    let z = -td * 0.3 + td * 0.15 * i as f64;
                    out.push(bx(s * (tw / 2.0 - 0.05) - 0.008, s * (tw / 2.0 - 0.05) + 0.008, 0.14, h - t, z - 0.02, z + 0.02, OWN));
                }
            }
        }
        _ => {
            out.extend(legs(tw, td, h - t, 0.05, OWN));
            if !k.has("glass") {
                let (a, c) = (tw / 2.0 - 0.06, td / 2.0 - 0.06);
                out.extend(frame([-a, a, -c, c], [-a + 0.02, a - 0.02, -c + 0.02, c - 0.02], h - t - 0.08, h - t, OWN));
            }
        }
    }
    if k.has("drawer") {
        out.push(bx(-tw / 2.0 + 0.04, tw / 2.0 - 0.04, h - t - 0.14, h - t, td / 2.0 - 0.04, td / 2.0 - 0.01, OWN));
        out.push(ball(0.0, h - t - 0.07, td / 2.0, 0.012, 0.012, 0.012, METAL));
    }
    let n = k.n("chairs", 0);
    if n > 0 {
        let seat = || chair(&Words("base=legs"), 0.45, 0.5, 0.85);
        if k.has("oval") && n <= 4 {
            for q in 0..n {
                let (dx, dz) = [(0.0, td / 2.0 + 0.1), (-tw / 2.0 - 0.1, 0.0), (0.0, -td / 2.0 - 0.1), (tw / 2.0 + 0.1, 0.0)][q];
                out.extend(placed(seat(), q + 2, dx, 0.0, dz));
            }
        } else {
            let side = (n - 2) / 2;
            for i in 0..side {
                let x = -tw / 2.0 + tw * (i as f64 + 0.5) / side as f64;
                out.extend(placed(seat(), 2, x, 0.0, td / 2.0 + 0.1));
                out.extend(placed(seat(), 0, x, 0.0, -td / 2.0 - 0.1));
            }
            out.extend(placed(seat(), 3, -tw / 2.0 - 0.1, 0.0, 0.0));
            out.extend(placed(seat(), 1, tw / 2.0 + 0.1, 0.0, 0.0));
        }
    }
    out
}

fn chair(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let mut out = vec![];
    let seat = k.mm("seat", (h * 0.53).min(0.45));
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let arms = k.has("arms");
    let sx = if arms { x - 0.05 } else { x };
    let pad = k.mm("pad", 0.04);
    if k.has("round") {
        out.push(cyl(0.0, 0.0, seat - pad, seat, sx, sx, OWN));
    } else {
        out.push(bx(-sx, sx, seat - pad, seat, b + 0.04, f, OWN));
    }
    let frame_look = if k.has("wood") { OWN } else { METAL };
    match k.get("base").unwrap_or("legs") {
        "cantilever" => {
            // A single tube a side: along the floor, up at the front, back under the seat and up the back.
            for s in [-1.0, 1.0] {
                let x = s * (x - 0.012);
                out.push(bar([x, 0.012, b + 0.05], [x, 0.012, f - 0.02], 0.012, METAL));
                out.push(bar([x, 0.012, f - 0.02], [x, seat - 0.01, f - 0.02], 0.012, METAL));
                out.push(bar([x, seat - 0.01, f - 0.02], [x, seat - 0.01, b + 0.03], 0.012, METAL));
                out.push(bar([x, seat - 0.01, b + 0.03], [x, h, b + 0.02], 0.012, METAL));
            }
            out.push(bar([-x + 0.012, 0.012, b + 0.05], [x - 0.012, 0.012, b + 0.05], 0.012, METAL));
        }
        "star" => {
            out.push(cyl(0.0, 0.0, 0.08, seat - pad, 0.025, 0.025, METAL));
            for i in 0..5 {
                let t = TAU * i as f64 / 5.0;
                let r = (w.min(d)) * 0.48;
                out.push(bar([0.0, 0.1, 0.0], [r * t.cos(), 0.06, r * t.sin()], 0.014, DARK));
                out.push(ball(r * t.cos(), 0.03, r * t.sin(), 0.03, 0.03, 0.03, DARK));
            }
        }
        "disc" => {
            out.push(cyl(0.0, 0.0, 0.02, seat - pad, 0.025, 0.025, METAL));
            out.push(cyl(0.0, 0.0, 0.0, 0.02, w.min(d) * 0.45, w.min(d) * 0.45, METAL));
            if seat > 0.6 {
                out.extend(ring(0.0, 0.0, (w * 0.42, w * 0.42), (w * 0.42 - 0.02, w * 0.42 - 0.02), 0.25, 0.27, METAL));
            }
        }
        _ => {
            for i in [-1.0, 1.0] {
                for j in [-1.0, 1.0] {
                    let (lx, lz) = (i * (x - 0.03), j * (d / 2.0 - 0.03));
                    out.push(cyl(lx, lz, 0.0, if j < 0.0 && h > seat + 0.05 && !k.has("shell") { h } else { seat - pad }, 0.014, 0.014, frame_look));
                }
            }
        }
    }
    if h > seat + 0.05 {
        let from = if k.has("tall") { seat } else { seat + (h - seat) * 0.3 };
        out.push(bx(-sx + 0.01, sx - 0.01, from, h, b, b + pad.max(0.03), OWN));
        if k.get("base") == Some("star") || k.get("base") == Some("disc") {
            out.push(bar([0.0, seat - pad, b * 0.6], [0.0, from + 0.05, b + 0.01], 0.015, METAL));
        }
    }
    if arms {
        for s in [-1.0, 1.0] {
            let ax = s * (x - 0.025);
            let ay = seat + 0.2;
            out.push(bx(ax - 0.025, ax + 0.025, ay, ay + 0.03, b + 0.06, f - 0.08, frame_look));
            out.push(bar([ax, seat - 0.02, f - 0.12], [ax, ay, f - 0.12], 0.012, METAL));
            out.push(bar([ax, seat - 0.02, b + 0.1], [ax, ay, b + 0.1], 0.012, METAL));
        }
    }
    if k.has("tablet") {
        out.push(bar([x - 0.02, seat - 0.02, 0.0], [x - 0.02, seat + 0.22, 0.0], 0.012, METAL));
        out.push(bx(-0.05, x + 0.05, seat + 0.22, seat + 0.24, -0.02, f + 0.05, WOOD));
    }
    out
}

fn sofa(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let seats = k.n("seats", 3).max(1);
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let (arm, back, sit) = (if k.has("noarms") { 0.0 } else { k.mm("arm", 0.16) }, 0.2, 0.42_f64.min(h * 0.6));
    let mut out = vec![bx(-x, x, 0.1, sit - 0.14, b, f - 0.02, OWN), bx(-x, x, sit - 0.14, h - 0.06, b, b + back * 0.6, OWN)];
    out.extend(legs(w, d - 0.04, 0.1, 0.05, DARK));
    if arm > 0.0 {
        out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - arm), 0.1, sit + 0.2, b, f, OWN)));
    }
    let run = w - 2.0 * arm;
    for i in 0..seats {
        let (p, q) = (-x + arm + run * i as f64 / seats as f64 + 0.005, -x + arm + run * (i + 1) as f64 / seats as f64 - 0.005);
        out.push(bx(p, q, sit - 0.14, sit, b + back, f, OWN));
        out.push(bx(p, q, sit, h, b + back * 0.6, b + back + 0.05, OWN));
    }
    out
}

fn bed(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let deck = |y: f64, out: &mut Parts| {
        out.push(bx(-x, x, y - 0.12, y, b, f, OWN));
        out.push(bx(-x + 0.02, x - 0.02, y, y + 0.2, b + 0.03, f - 0.02, WHITE));
        let n = if w > 1.2 { 2 } else { 1 };
        for i in 0..n {
            let c = if n == 1 { 0.0 } else { (i as f64 - 0.5) * w * 0.48 };
            out.push(ball(c, y + 0.24, b + 0.28, (w / n as f64 * 0.4).min(0.33), 0.06, 0.19, WHITE));
        }
    };
    let mut out = vec![];
    if k.has("bunk") {
        deck(0.35, &mut out);
        deck(h - 0.45, &mut out);
        out.extend(legs(w, d, h, 0.06, OWN));
        out.push(bx(x - 0.02, x, h - 0.12, h - 0.06, b, f * 0.4, OWN));
        for i in 0..5 {
            let y = 0.3 + i as f64 * (h - 0.6) / 5.0;
            out.push(bar([x + 0.02, y, f * 0.55], [x + 0.02, y, f * 0.9], 0.014, OWN));
        }
        out.extend([0.55, 0.9].map(|z| bar([x + 0.02, 0.0, f * z], [x + 0.02, h, f * z], 0.016, OWN)));
        return out;
    }
    if k.has("crib") {
        out.push(bx(-x + 0.02, x - 0.02, h * 0.4, h * 0.4 + 0.1, b + 0.02, f - 0.02, WHITE));
        out.extend(legs(w, d, h, 0.05, OWN));
        for y in [h * 0.3, h - 0.04] {
            out.extend(frame([-x, x, b, f], [-x + 0.03, x - 0.03, b + 0.03, f - 0.03], y, y + 0.04, OWN));
        }
        let n = (d / 0.09) as usize;
        for i in 1..n {
            let z = b + d * i as f64 / n as f64;
            out.extend([-1.0, 1.0].map(|s| cyl(s * (x - 0.015), z, h * 0.3, h, 0.007, 0.007, OWN)));
        }
        return out;
    }
    let top = if k.has("hospital") { 0.55 } else { 0.32 };
    deck(top, &mut out);
    if k.has("hospital") {
        out.extend([-1.0, 1.0].map(|z| bx(-x * 0.7, x * 0.7, 0.12, top - 0.12, z * d * 0.3 - 0.05, z * d * 0.3 + 0.05, METAL)));
        for s in [-1.0, 1.0] {
            for y in [top + 0.2, top + 0.35] {
                out.push(bar([s * (x + 0.03), y, b + 0.35], [s * (x + 0.03), y, 0.15], 0.012, METAL));
            }
        }
        out.extend([-1.0, 1.0].iter().flat_map(|i| [-1.0, 1.0].map(|j| ball(i * x * 0.7, 0.06, j * d * 0.3, 0.06, 0.06, 0.03, DARK))).collect::<Vec<_>>());
    } else if !k.has("box") {
        out.extend(legs(w, d, top - 0.12, 0.07, OWN));
    } else {
        out.push(bx(-x + 0.05, x - 0.05, 0.0, top - 0.12, b + 0.05, f - 0.05, DARK));
    }
    if !k.has("box") {
        if k.has("shaker") {
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - 0.06), 0.0, h, b - 0.03, b + 0.03, OWN)));
            for y in [h - 0.1, top + 0.2] {
                out.push(bx(-x, x, y, y + 0.08, b - 0.015, b + 0.015, OWN));
            }
            let n = (w / 0.12) as usize;
            for i in 1..n {
                let p = -x + w * i as f64 / n as f64;
                out.push(bx(p - 0.012, p + 0.012, top + 0.2, h - 0.05, b - 0.01, b + 0.01, OWN));
            }
        } else {
            out.push(bx(-x, x, if k.has("hospital") { 0.35 } else { 0.0 }, h, b - 0.03, b + 0.01, OWN));
        }
        out.push(bx(-x, x, if k.has("hospital") { 0.35 } else { 0.0 }, top + 0.12, f - 0.01, f + 0.03, OWN));
    }
    out
}

fn shelving(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f, t) = (w / 2.0, -d / 2.0, d / 2.0, 0.02);
    let n = k.n("n", 5).max(1);
    let look = if k.has("steel") { STEEL } else { OWN };
    let mut out = vec![bx(-x, -x + t, 0.0, h, b, f, look), bx(x - t, x, 0.0, h, b, f, look)];
    out.push(if k.has("double") { bx(-x + t, x - t, 0.0, h, -0.005, 0.005, look) } else { bx(-x + t, x - t, 0.0, h, b, b + 0.006, look) });
    for i in 0..=n {
        let y = 0.06 + (h - 0.06 - t) * i as f64 / n as f64;
        out.push(bx(-x + t, x - t, y, y + t, b, f, look));
        if k.has("lip") && i < n {
            out.push(bar([-x + t, y + 0.08, f - 0.01], [x - t, y + 0.08, f - 0.01], 0.006, METAL));
        }
    }
    out
}

fn desk(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let mut out = vec![bx(-x, x, h - 0.03, h, b, f, OWN)];
    let ped = 0.42_f64.min(w * 0.3);
    let n = k.n("pedestals", 1);
    let block = |x0: f64| {
        let mut p = vec![bx(x0, x0 + ped, 0.05, h - 0.03, b + 0.04, f - 0.04, OWN)];
        p.extend(fronts(&Words("drawers=3"), x0, x0 + ped, 0.05, h - 0.04, f - 0.04));
        p
    };
    if n > 0 {
        out.extend(block(x - ped - 0.03));
    }
    if n > 1 {
        out.extend(block(-x + 0.03));
    } else {
        out.push(bx(-x + 0.02, -x + 0.05, 0.0, h - 0.03, b + 0.04, f - 0.04, OWN));
    }
    if n == 0 {
        out.push(bx(x - 0.05, x - 0.02, 0.0, h - 0.03, b + 0.04, f - 0.04, OWN));
    }
    if k.has("counter") {
        // The counter a visitor stands at, over the front.
        out.push(bx(-x, x, 0.0, h + 0.35, b - 0.02, b + 0.02, OWN));
        out.push(bx(-x, x, h + 0.35, h + 0.39, b - 0.1, b + 0.2, OWN));
    } else {
        out.push(bx(-x + 0.05, x - 0.05, h * 0.4, h - 0.03, b + 0.06, b + 0.08, OWN));
    }
    out
}

fn sanitary(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        "toilet" => {
            let rim = 0.4_f64.min(h);
            let (zc, rz) = if k.has("wall") { (b + d * 0.55, d * 0.42) } else { (b + 0.18 + (d - 0.18) / 2.0, (d - 0.18) / 2.0) };
            let rx = x.min(0.19);
            if k.has("wall") {
                out.push(bx(-0.12, 0.12, rim - 0.28, rim - 0.04, b, zc, OWN));
                out.push(cyl(0.0, b + 0.05, rim, h, 0.018, 0.018, METAL));
                out.push(bx(-0.05, 0.05, h - 0.12, h - 0.04, b + 0.02, b + 0.08, METAL));
            } else {
                out.push(oval(0.0, zc - rz * 0.15, rx * 0.6, rz * 0.75, 0.0, rim - 0.2, OWN));
                out.push(bx(-x, x, rim - 0.03, h - 0.03, b, b + 0.17, OWN));
                out.push(bx(-x - 0.01, x + 0.01, h - 0.03, h, b, b + 0.18, OWN));
                out.push(bar([-x * 0.7, h - 0.1, b + 0.17], [-x * 0.7, h - 0.1, b + 0.2], 0.01, METAL));
                out.push(bx(-rx * 0.8, rx * 0.8, rim - 0.2, rim, b + 0.1, zc, OWN));
            }
            out.push(oval(0.0, zc, rx, rz, rim - 0.22, rim - 0.06, OWN));
            out.extend(ring(0.0, zc, (rx, rz), (rx - 0.05, rz - 0.06), rim - 0.06, rim, OWN));
            out.push(oval(0.0, zc, rx - 0.05, rz - 0.06, rim - 0.06, rim - 0.055, WATER));
            out.extend(ring(0.0, zc, (rx + 0.005, rz + 0.005), (rx - 0.06, rz - 0.07), rim, rim + 0.02, WHITE));
        }
        "bidet" => {
            out.push(oval(0.0, 0.0, x * 0.65, f * 0.8, 0.0, h - 0.18, OWN));
            out.push(oval(0.0, 0.0, x, f, h - 0.18, h - 0.1, OWN));
            out.extend(ring(0.0, 0.0, (x, f), (x - 0.06, f - 0.1), h - 0.1, h, OWN));
            out.extend(tap(0.0, b + 0.06, h, 0.09));
        }
        "urinal" => {
            // A shell open to the front, on the wall.
            let y = 0.35;
            out.push((Form::Plan(vec![(-x, b), (x, b), (x, f * 0.5), (x - 0.05, f), (x - 0.09, f * 0.6), (x - 0.09, b + 0.08), (-x + 0.09, b + 0.08), (-x + 0.09, f * 0.6), (-x + 0.05, f), (-x, f * 0.5)], y, y + h), OWN));
            out.push(bx(-x + 0.05, x - 0.05, y, y + 0.12, b, f, OWN));
            out.push(cyl(0.0, b + 0.05, y + h, y + h + 0.2, 0.014, 0.014, METAL));
            out.push(bx(-0.04, 0.04, y + h + 0.1, y + h + 0.17, b + 0.02, b + 0.08, METAL));
        }
        "basin" => {
            let round = k.has("oval");
            let deep = k.mm("deep", 0.14);
            let n = k.n("bowls", 1).max(1);
            let drain = if k.has("drain") { w / (n + 1) as f64 } else { 0.0 };
            let span = w - drain;
            for i in 0..n {
                let (p, q) = (-x + span * i as f64 / n as f64, -x + span * (i + 1) as f64 / n as f64);
                let c = (p + q) / 2.0;
                let (bw, bd) = ((q - p) - 0.08, d - 0.14);
                out.extend(top_with_hole([p, q, b, f], c, 0.03, bw, bd, round, h - 0.04, h, OWN));
                out.extend(bowl(c, 0.03, bw, bd, h - 0.001, deep, round, OWN));
            }
            if drain > 0.0 {
                out.push(bx(x - drain, x, h - 0.02, h, b, f, OWN));
                for i in 1..8 {
                    let z = b + 0.06 + (d - 0.12) * i as f64 / 8.0;
                    out.push(bx(x - drain + 0.03, x - 0.03, h, h + 0.004, z - 0.004, z + 0.004, OWN));
                }
            }
            out.extend(tap(-x + span / 2.0, b + 0.035, h, d * 0.35));
            if k.has("pedestal") {
                out.push(oval(0.0, b + d * 0.45, x * 0.32, d * 0.22, 0.0, h - deep, OWN));
            } else if k.has("legs") {
                out.extend(legs(w, d, h - 0.04, 0.03, METAL));
            } else if k.has("wall") {
                out.push(cyl(0.0, 0.0, h - deep - 0.2, h - deep, 0.02, 0.02, METAL));
                out.push(bar([0.0, h - deep - 0.2, 0.0], [0.0, h - deep - 0.2, b], 0.02, METAL));
            }
        }
        "fountain" => {
            let y = k.mm("at", 0.0);
            out.push(bx(-x, x, y, y + h - 0.02, b, f, STEEL));
            out.extend(top_with_hole([-x, x, b, f], 0.0, 0.0, w * 0.7, d * 0.6, true, y + h - 0.02, y + h, STEEL));
            out.push(cyl(-x * 0.6, b + 0.06, y + h, y + h + 0.05, 0.014, 0.01, METAL));
            out.push(bx(-0.06, 0.06, y + h * 0.55, y + h * 0.7, f, f + 0.012, DARK));
        }
        "tub" => {
            let foot = if k.has("free") { 0.1 } else { 0.0 };
            if k.has("free") {
                out.push(oval(0.0, 0.0, x * 0.82, f * 0.78, foot, foot + 0.05, OWN));
                for i in 0..5 {
                    let g = |i: usize| 0.82 + 0.18 * i as f64 / 5.0;
                    let y = |i: usize| foot + 0.05 + (h - foot - 0.05) * i as f64 / 5.0;
                    out.extend(ring(0.0, 0.0, (x * g(i + 1), f * g(i + 1)), (x * g(i + 1) - 0.05, f * g(i + 1) - 0.05), y(i), y(i + 1), OWN));
                }
                out.extend([-1.0, 1.0].iter().flat_map(|i| [-1.0, 1.0].map(|j| ball(i * x * 0.6, 0.05, j * f * 0.5, 0.035, 0.05, 0.035, METAL))).collect::<Vec<_>>());
            } else {
                let r = k.mm("rim", 0.07);
                out.extend(top_with_hole([-x, x, b, f], 0.0, 0.0, w - 2.0 * r, d - 2.0 * r, k.has("oval"), h - 0.03, h, OWN));
                out.extend(frame([-x, x, b, f], [-x + 0.02, x - 0.02, b + 0.02, f - 0.02], 0.0, h - 0.03, OWN));
                out.extend(bowl(0.0, 0.0, w - 2.0 * r, d - 2.0 * r, h - 0.001, h - 0.08, k.has("oval"), OWN));
                if k.has("jets") {
                    out.push(if k.has("oval") { oval(0.0, 0.0, x - r - 0.02, f - r - 0.02, h - 0.12, h - 0.11, WATER) } else { bx(-x + r + 0.02, x - r - 0.02, h - 0.12, h - 0.11, b + r + 0.02, f - r - 0.02, WATER) });
                }
            }
            out.extend(placed(tap(0.0, 0.0, 0.0, 0.12), 3, -x + 0.04, h, 0.0));
            if k.has("shower") {
                out.push(bx(-x + 0.02, x - 0.02, h, h + 1.45, f - 0.035, f - 0.029, GLASS));
                out.push(bar([-x, h + 1.45, f - 0.032], [x, h + 1.45, f - 0.032], 0.012, METAL));
                out.push(bar([-x + 0.02, h + 1.4, 0.0], [-x + 0.18, h + 1.36, 0.0], 0.01, METAL));
                out.push(cyl(-x + 0.2, 0.0, h + 1.31, h + 1.35, 0.05, 0.02, METAL));
            }
        }
        "shower" => {
            let tray = 0.12_f64.min(h);
            let outline = match k.get("corner") {
                Some("cut") => vec![(-x, b), (x, b), (x, 0.0), (0.0, f), (-x, f)],
                Some("round") => {
                    let mut o = vec![(-x, b), (x, b)];
                    o.extend((0..=8).map(|i| TAU / 4.0 * i as f64 / 8.0).map(|t| (w * 0.5 * t.cos(), d * 0.5 * t.sin())));
                    o.push((-x, f));
                    o
                }
                _ => vec![(-x, b), (x, b), (x, f), (-x, f)],
            };
            if !k.has("nobase") {
                out.push((Form::Plan(outline.clone(), 0.0, tray), OWN));
                out.push(cyl(-x * 0.3, b * 0.3, tray, tray + 0.004, 0.05, 0.05, METAL));
            }
            if k.has("glass") {
                // Glass on the sides away from the walls.
                for p in outline.windows(2).skip(1) {
                    let ((ax, az), (cx, cz)) = (p[0], p[1]);
                    let l = (cx - ax).hypot(cz - az).max(1e-6);
                    let (nx, nz) = (-(cz - az) / l * 0.004, (cx - ax) / l * 0.004);
                    out.push((Form::Plan(vec![(ax - nx, az - nz), (cx - nx, cz - nz), (cx + nx, cz + nz), (ax + nx, az + nz)], tray, h), GLASS));
                    out.push(cyl(cx, cz, tray, h, 0.012, 0.012, METAL));
                    out.push(bar([ax, h, az], [cx, h, cz], 0.012, METAL));
                }
            }
            if h > 1.0 {
                out.push(bar([-x * 0.3, 2.0, b], [-x * 0.3, 1.95, b + 0.15], 0.01, METAL));
                out.push(cyl(-x * 0.3, b + 0.17, 1.9, 1.94, 0.06, 0.02, METAL));
            }
        }
        _ => {
            // A water heater.
            out.push(cyl(0.0, 0.0, 0.08, h - 0.1, x, x, OWN));
            out.push(ball(0.0, h - 0.1, 0.0, x, 0.08, x, OWN));
            out.extend(legs(w * 0.8, w * 0.8, 0.08, 0.04, DARK));
            out.extend([-1.0, 1.0].map(|s| cyl(s * x * 0.45, 0.0, h - 0.06, h + 0.12, 0.013, 0.013, Look::Paint(0xb87333, 0.0))));
            out.push(bx(-0.07, 0.07, 0.25, 0.42, x - 0.02, x + 0.05, DARK));
        }
    }
    out
}

fn appliance(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0 - 0.03);
    let y = k.mm("at", 0.0);
    let mut out = vec![];
    let handle = |x0: f64, y0: f64, x1: f64, y1: f64| bar([x0, y0, f + 0.06], [x1, y1, f + 0.06], 0.009, METAL);
    let burners = |out: &mut Parts, n: usize, top: f64| {
        let cols = if n == 2 { 1 } else { 2 };
        for i in 0..n {
            let (cx, cz) = ((if cols == 1 { 0.0 } else { (i % 2) as f64 - 0.5 }) * w * 0.5, ((i / cols) as f64 - 0.5) * d * 0.45);
            out.extend(ring(cx, cz, (0.09, 0.09), (0.06, 0.06), top, top + 0.008, DARK));
            out.push(cyl(cx, cz, top, top + 0.012, 0.03, 0.03, DARK));
        }
    };
    match k.get("is").unwrap_or("") {
        "fridge" | "stack" | "doors" => {
            out.push(bx(-x, x, y + 0.03, y + h, b, f, OWN));
            let split = k.mm("split", 0.0);
            let mut rows = vec![(y + 0.05, y + h)];
            if split > 0.0 {
                rows = vec![(y + 0.05, y + split - 0.003), (y + split + 0.003, y + h)];
            }
            let n = k.n("doors", 1).max(1);
            for (p, q) in rows {
                for i in 0..n {
                    let (a, z) = (-x + w * i as f64 / n as f64 + 0.002, -x + w * (i + 1) as f64 / n as f64 - 0.002);
                    out.push(bx(a, z, p, q, f, f + 0.03, OWN));
                    let hx = if n == 1 || i % 2 == 0 { z - 0.04 } else { a + 0.04 };
                    if k.has("round") {
                        out.push(bar([(a + z) / 2.0, (p + q) / 2.0, f + 0.03], [(a + z) / 2.0, (p + q) / 2.0, f + 0.05], w * 0.28, METAL));
                        out.push(bar([(a + z) / 2.0, (p + q) / 2.0, f + 0.05], [(a + z) / 2.0, (p + q) / 2.0, f + 0.055], w * 0.22, BLACK_GLASS));
                        out.push(bx(a + 0.03, z - 0.03, q - 0.09, q - 0.03, f + 0.03, f + 0.035, DARK));
                    } else {
                        out.push(handle(hx, (p + q) / 2.0 - (q - p) * 0.2, hx, (p + q) / 2.0 + (q - p) * 0.2));
                    }
                }
            }
        }
        "range" | "oven" | "dishwasher" => {
            out.push(bx(-x, x, y + 0.02, y + h, b, f, OWN));
            let n = k.n("n", 1).max(1);
            let head = if k.has("top") { 0.08 } else { 0.1 };
            for i in 0..n {
                let (p, q) = (y + 0.08 + (h - 0.08 - head) * i as f64 / n as f64, y + 0.08 + (h - 0.08 - head) * (i + 1) as f64 / n as f64 - 0.01);
                out.push(bx(-x + 0.01, x - 0.01, p, q, f, f + 0.03, OWN));
                if k.get("is") != Some("dishwasher") {
                    out.push(bx(-x + 0.08, x - 0.08, p + 0.08, q - 0.14, f + 0.03, f + 0.033, BLACK_GLASS));
                }
                out.push(handle(-x + 0.06, q - 0.05, x - 0.06, q - 0.05));
            }
            if k.has("top") {
                out.push(bx(-x, x, y + h, y + h + 0.01, b, f + 0.02, BLACK_GLASS));
                burners(&mut out, 4, y + h + 0.01);
                out.push(bx(-x, x, y + h, y + h + 0.12, b, b + 0.05, OWN));
            }
            for i in 0..5 {
                out.push(bar([-x + w * (i as f64 + 1.0) / 6.0, y + h - 0.04, f], [-x + w * (i as f64 + 1.0) / 6.0, y + h - 0.04, f + 0.05], 0.018, DARK));
            }
        }
        "cooktop" => {
            out.push(bx(-x, x, y, y + h, b, d / 2.0, BLACK_GLASS));
            burners(&mut out, k.n("n", 4), y + h);
        }
        "hood" => {
            out.push((Form::Side(vec![(-x, y), (x, y), (x, y + 0.06), (x * 0.4, y + h * 0.5), (-x * 0.4, y + h * 0.5), (-x, y + 0.06)], b, d / 2.0), OWN));
            out.push(bx(-x * 0.35, x * 0.35, y + h * 0.5, y + h, b, b + d * 0.55, OWN));
        }
        "microwave" => {
            out.push(bx(-x, x, y, y + h, b, f, OWN));
            out.push(bx(-x + 0.01, x * 0.5, y + 0.02, y + h - 0.02, f, f + 0.02, BLACK_GLASS));
            out.push(bx(x * 0.55, x - 0.01, y + 0.02, y + h - 0.02, f, f + 0.02, DARK));
            out.push(handle(x * 0.5, y + 0.05, x * 0.5, y + h - 0.05));
        }
        "chest" => {
            out.push(bx(-x, x, y + 0.03, y + h - 0.06, b, f, OWN));
            out.push(bx(-x - 0.01, x + 0.01, y + h - 0.055, y + h, b, f + 0.02, OWN));
            out.push(handle(-0.1, y + h - 0.03, 0.1, y + h - 0.03));
        }
        _ => out.push(bx(-x, x, y, y + h, b, f, OWN)),
    }
    out
}

fn lamp(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b) = (w / 2.0, -d / 2.0);
    let r = w.min(d) / 2.0;
    // Those that hang or sit on a ceiling or a wall are placed at a height of their own.
    let y = k.mm("at", 0.0);
    let mut out = vec![];
    let shade = |y0: f64, y1: f64, r: f64, out: &mut Parts| match k.get("shade").unwrap_or("cone") {
        "dome" => {
            for i in 0..4 {
                let g = |i: usize| (TAU / 4.0 * i as f64 / 4.0).cos();
                let u = |i: usize| y0 + (y1 - y0) * (TAU / 4.0 * i as f64 / 4.0).sin();
                out.push((Form::Bar([0.0, u(i), 0.0], [0.0, u(i + 1), 0.0], r * g(i), (r * g(i + 1)).max(0.01)), OWN));
            }
            out.push(cyl(0.0, 0.0, y0 - 0.004, y0, r * 0.9, r * 0.9, LIGHT));
        }
        "up" => out.push(cyl(0.0, 0.0, y0, y1, r * 0.25, r, OWN)),
        "disc" => {
            out.push(cyl(0.0, 0.0, y0, y1, r, r, OWN));
            out.push(cyl(0.0, 0.0, y0 - 0.01, y0, r * 0.85, r * 0.85, LIGHT));
        }
        "ball" => out.push(ball(0.0, (y0 + y1) / 2.0, 0.0, r, (y1 - y0) / 2.0, r, LIGHT)),
        _ => out.push(cyl(0.0, 0.0, y0, y1, r, r * 0.6, OWN)),
    };
    match k.get("is").unwrap_or("table") {
        "table" | "floor" => {
            let foot = r.min(0.14);
            let s = (h * 0.4).min(0.3);
            out.push(cyl(0.0, 0.0, 0.0, 0.025, foot, foot, METAL));
            out.push(cyl(0.0, 0.0, 0.025, h - s * 0.6, 0.012, 0.012, METAL));
            shade(h - s, h, r, &mut out);
        }
        "arm" => {
            // On a jointed arm, over a desk.
            out.push(cyl(-x + 0.09, 0.0, 0.0, 0.03, 0.09, 0.09, DARK));
            out.push(bar([-x + 0.09, 0.03, 0.0], [-x + 0.02, h * 0.55, 0.0], 0.008, DARK));
            out.push(bar([-x + 0.02, h * 0.55, 0.0], [x * 0.5, h, 0.0], 0.008, DARK));
            out.push((Form::Bar([x * 0.5, h, 0.0], [x * 0.8, h - 0.14, 0.0], 0.03, 0.08), OWN));
        }
        "pendant" => {
            out.push(cyl(0.0, 0.0, y + h, k.mm("ceiling", 2.7).max(y + h), 0.004, 0.004, DARK));
            shade(y, y + h, r, &mut out);
        }
        "can" => {
            out.extend(ring(0.0, 0.0, (r, r), (r * 0.75, r * 0.75), y, y + 0.01, WHITE));
            out.push(cyl(0.0, 0.0, y + 0.01, y + h, r * 0.75, r * 0.75, OWN));
            out.push(cyl(0.0, 0.0, y + 0.005, y + 0.01, r * 0.7, r * 0.7, LIGHT));
        }
        "flat" => {
            out.push(cyl(0.0, 0.0, y + h * 0.4, y + h, r, r, OWN));
            out.push(cyl(0.0, 0.0, y, y + h * 0.4, r * 0.8, r * 0.95, LIGHT));
        }
        "troffer" => {
            out.extend(frame([-x, x, b, -b], [-x + 0.03, x - 0.03, b + 0.03, -b - 0.03], y, y + h, WHITE));
            out.push(bx(-x + 0.03, x - 0.03, y + 0.02, y + 0.03, b + 0.03, -b - 0.03, LIGHT));
            for i in 1..k.n("cells", 0) {
                let n = k.n("cells", 0);
                let (p, q) = (-x + w * i as f64 / n as f64, b + d * i as f64 / n as f64);
                out.push(bx(p - 0.003, p + 0.003, y, y + 0.02, b + 0.03, -b - 0.03, METAL));
                out.push(bx(-x + 0.03, x - 0.03, y, y + 0.02, q - 0.003, q + 0.003, METAL));
            }
        }
        "linear" => {
            out.push(bx(-x, x, y + 0.015, y + h, b, -b, OWN));
            out.push(bx(-x + 0.02, x - 0.02, y, y + 0.015, b + 0.01, -b - 0.01, LIGHT));
            if k.has("hung") {
                out.extend([-1.0, 1.0].map(|s| cyl(s * x * 0.8, 0.0, y + h, k.mm("ceiling", 2.7).max(y + h), 0.004, 0.004, DARK)));
            }
        }
        "fan" => {
            out.push(cyl(0.0, 0.0, y + h * 0.5, y + h, 0.015, 0.015, METAL));
            out.push(cyl(0.0, 0.0, y + h * 0.15, y + h * 0.5, 0.11, 0.11, METAL));
            for i in 0..k.n("blades", 5) {
                let t = TAU * i as f64 / k.n("blades", 5) as f64;
                let at = |u: f64, v: f64| (u * t.cos() - v * t.sin(), u * t.sin() + v * t.cos());
                out.push((Form::Plan(vec![at(0.1, -0.04), at(r, -0.07), at(r, 0.07), at(0.1, 0.04)], y + h * 0.3, y + h * 0.3 + 0.01), OWN));
            }
            if k.has("light") {
                out.push(ball(0.0, y + h * 0.1, 0.0, 0.09, 0.05, 0.09, LIGHT));
            }
        }
        "sconce" => {
            out.push(bx(-x * 0.5, x * 0.5, y + h * 0.25, y + h * 0.75, b, b + 0.02, METAL));
            out.push(bar([0.0, y + h * 0.5, b], [0.0, y + h * 0.5, 0.0], 0.01, METAL));
            shade(y, y + h, r.min(d * 0.45), &mut out);
        }
        "box" => {
            out.push(bx(-x, x, y, y + h, b, b + d * 0.6, OWN));
            out.push(bx(-x + 0.01, x - 0.01, y + 0.01, y + h - 0.01, b + d * 0.6, -b, LIGHT));
        }
        "spots" => {
            out.push(bx(-x, x, y, y + h, b, b + d * 0.5, METAL));
            out.extend([-1.0, 1.0].map(|s| (Form::Bar([s * x * 0.6, y + h + 0.05, 0.0], [s * x * 0.75, y + h + 0.03, -b + 0.05], 0.03, 0.06), LIGHT)));
        }
        "bollard" => {
            out.push(cyl(0.0, 0.0, 0.0, h * 0.75, r, r, OWN));
            out.push(cyl(0.0, 0.0, h * 0.75, h * 0.93, r * 0.8, r * 0.8, LIGHT));
            out.push(cyl(0.0, 0.0, h * 0.93, h, r, r, OWN));
        }
        "street" => {
            out.push(cyl(-x + 0.1, 0.0, 0.0, 0.3, 0.15, 0.12, OWN));
            out.push(cyl(-x + 0.1, 0.0, 0.3, h - 0.2, 0.08, 0.05, OWN));
            for s in if k.has("double") { vec![-1.0, 1.0] } else { vec![1.0] } {
                let from = if k.has("double") { 0.0 } else { -x + 0.1 };
                if k.has("double") && s < 0.0 {
                    out.pop();
                    out.pop();
                    out.push(cyl(0.0, 0.0, 0.0, h - 0.2, 0.1, 0.05, OWN));
                }
                out.push(bar([from, h - 0.25, 0.0], [s * (x - 0.3), h, 0.0], 0.035, OWN));
                out.push(bx(s * (x - 0.55), s * x, h - 0.06, h + 0.08, -0.13, 0.13, OWN));
                out.push(bx(s * (x - 0.5), s * (x - 0.05), h - 0.075, h - 0.06, -0.1, 0.1, LIGHT));
            }
        }
        _ => {
            // On a stand, as in a studio.
            for i in 0..3 {
                let t = TAU * i as f64 / 3.0;
                out.push(bar([0.0, 0.6, 0.0], [r * t.cos(), 0.0, r * t.sin()], 0.01, DARK));
            }
            out.push(cyl(0.0, 0.0, 0.5, h - 0.2, 0.012, 0.012, DARK));
            out.push((Form::Bar([0.0, h - 0.1, -0.1], [0.0, h - 0.15, 0.15], 0.07, 0.13), OWN));
        }
    }
    out
}

fn electrical(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let y = k.mm("at", 0.3);
    let mut out = vec![bx(-x, x, y, y + h, b, f, OWN)];
    let (outlets, switches) = (k.n("outlets", 0), k.n("switches", 0));
    if outlets > 0 {
        let rows = k.n("rows", 2).min(outlets).max(1);
        let cols = outlets.div_ceil(rows) + usize::from(switches > 0);
        for i in 0..outlets {
            let (c, r) = (i / rows, i % rows);
            let (cx, cy) = (-x + w * (c as f64 + 0.5) / cols as f64, y + h * (r as f64 + 0.5) / rows as f64);
            out.push(bar([cx, cy, f], [cx, cy, f + 0.003], (w / cols as f64 * 0.38).min(h / rows as f64 * 0.42), WHITE));
            out.extend([-1.0, 1.0].map(|s| bx(cx + s * 0.007 - 0.0015, cx + s * 0.007 + 0.0015, cy - 0.003, cy + 0.008, f + 0.003, f + 0.0042, DARK)));
        }
    }
    for i in 0..switches {
        let n = switches + if outlets > 0 { 1 } else { 0 };
        let cx = -x + w * ((n - switches + i) as f64 + 0.5) / n as f64;
        out.push(bx(cx - 0.01, cx + 0.01, y + h * 0.3, y + h * 0.7, f, f + 0.004, WHITE));
        out.push(if k.has("dial") { bar([cx, y + h / 2.0, f], [cx, y + h / 2.0, f + 0.02], 0.016, WHITE) } else { bx(cx - 0.005, cx + 0.005, y + h * 0.48, y + h * 0.6, f + 0.004, f + 0.014, WHITE) });
    }
    match k.get("is") {
        Some("panel") => {
            out.push(bx(-x + 0.02, x - 0.02, y + 0.02, y + h - 0.02, f, f + 0.01, OWN));
            out.push(bx(x - 0.07, x - 0.04, y + h * 0.48, y + h * 0.54, f + 0.01, f + 0.02, DARK));
        }
        Some("clock") => {
            out = vec![bar([0.0, y + h / 2.0, b], [0.0, y + h / 2.0, f - 0.005], x, DARK), bar([0.0, y + h / 2.0, f - 0.005], [0.0, y + h / 2.0, f], x - 0.012, WHITE), bar([0.0, y + h / 2.0, f + 0.002], [x * 0.45, y + h / 2.0 + x * 0.2, f + 0.002], 0.004, DARK), bar([0.0, y + h / 2.0, f + 0.002], [0.0, y + h / 2.0 + x * 0.75, f + 0.002], 0.003, DARK)];
        }
        Some("speaker") => {
            out = vec![cyl(0.0, 0.0, y, y + h, x, x, OWN)];
            out.extend((1..5).flat_map(|i| ring(0.0, 0.0, (x * i as f64 / 5.0, x * i as f64 / 5.0), (x * i as f64 / 5.0 - 0.006, x * i as f64 / 5.0 - 0.006), y - 0.003, y, DARK)));
        }
        Some("floor") => {
            out = vec![bx(-x, x, 0.0, h, b, f, METAL)];
            for i in 0..k.n("n", 1) {
                let c = if k.n("n", 1) == 1 { 0.0 } else { (i as f64 - 0.5) * w * 0.5 };
                out.push(cyl(c, 0.0, h, h + 0.003, w * 0.17, w * 0.17, DARK));
            }
        }
        Some("thermostat") => out.push(bx(-x * 0.6, x * 0.6, y + h * 0.4, y + h * 0.8, f, f + 0.002, BLACK_GLASS)),
        _ => {}
    }
    out
}

fn mechanical(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let y = k.mm("at", 0.0);
    match k.get("is").unwrap_or("") {
        "condenser" => {
            let mut out = vec![bx(-x, x, 0.05, h, b, f, OWN), bx(-x - 0.03, x + 0.03, 0.0, 0.05, b - 0.03, f + 0.03, CONCRETE)];
            out.extend((1..6).flat_map(|i| { let r = x.min(f) * 0.9 * i as f64 / 5.0; ring(0.0, 0.0, (r, r), (r - 0.008, r - 0.008), h, h + 0.02, DARK) }));
            for i in 1..(h / 0.06) as usize {
                let yy = 0.05 + i as f64 * 0.06;
                out.push(bx(-x - 0.004, x + 0.004, yy, yy + 0.01, b - 0.004, f + 0.004, DARK));
            }
            out
        }
        "radiator" => {
            let n = ((w / k.mm("pitch", 0.06)).round() as usize).max(2);
            let mut out: Parts = (0..n).map(|i| -x + w * (i as f64 + 0.5) / n as f64).map(|c| bx(c - w / n as f64 * 0.38, c + w / n as f64 * 0.38, y + 0.08, y + h, b, f, OWN)).collect();
            out.extend([y + 0.12, y + h - 0.06].map(|yy| bar([-x, yy, 0.0], [x, yy, 0.0], 0.02, OWN)));
            if y == 0.0 {
                out.extend([-1.0, 1.0].map(|s| bx(s * x * 0.85 - 0.02, s * x * 0.85 + 0.02, 0.0, 0.1, b, f, OWN)));
            }
            out
        }
        "panel" => vec![bx(-x, x, y + 0.03, y + h, b + 0.02, f, OWN), bx(-x + 0.02, x - 0.02, y, y + 0.05, b, f - 0.01, METAL), bx(-x, x, y + h - 0.02, y + h + 0.004, b, f, METAL)],
        "grille" => {
            let round = k.has("round");
            let n = k.n("n", 5);
            let mut out = vec![];
            for i in 0..n {
                let g = 1.0 - i as f64 / n as f64;
                let (rx, rz) = (x * g, f * g);
                let (y0, y1) = (y + h * i as f64 / n as f64 * 0.6, y + h * i as f64 / n as f64 * 0.6 + 0.01);
                out.extend(if round { ring(0.0, 0.0, (rx, rx), (rx * 0.86, rx * 0.86), y0, y1, OWN) } else { frame([-rx, rx, -rz, rz], [-rx + 0.03_f64.min(rx * 0.4), rx - 0.03_f64.min(rx * 0.4), -rz + 0.03_f64.min(rz * 0.4), rz - 0.03_f64.min(rz * 0.4)], y0, y1, OWN) });
            }
            out.push(if round { cyl(0.0, 0.0, y + h * 0.6, y + h, x * 0.6, x * 0.6, METAL) } else { bx(-x * 0.7, x * 0.7, y + h * 0.6, y + h, -f * 0.7, f * 0.7, METAL) });
            out
        }
        "slots" => {
            let mut out = frame([-x, x, b, f], [-x + 0.02, x - 0.02, b + 0.02, f - 0.02], y, y + 0.01, OWN);
            let n = ((d - 0.04) / 0.02) as usize;
            out.extend((0..n).map(|i| b + 0.02 + (d - 0.04) * (i as f64 + 0.5) / n as f64).map(|z| bx(-x + 0.02, x - 0.02, y, y + 0.008, z - 0.003, z + 0.003, OWN)));
            out.push(bx(-x + 0.02, x - 0.02, y + if y > 0.0 { 0.01 } else { -h }, y + if y > 0.0 { h } else { 0.0 }, b + 0.02, f - 0.02, DARK));
            out
        }
        "stove" => {
            let mut out = vec![bx(-x, x, 0.15, h, b, f, DARK), bx(-x - 0.02, x + 0.02, h, h + 0.02, b - 0.02, f + 0.02, DARK), bx(-x * 0.7, x * 0.7, h * 0.35, h * 0.85, f, f + 0.02, BLACK_GLASS), cyl(0.0, b * 0.4, h + 0.02, k.mm("flue", 2.6), 0.075, 0.075, DARK)];
            out.extend(legs(w, d, 0.15, 0.05, DARK));
            out
        }
        "tank" => {
            let r = f.min(h / 2.0 - 0.1);
            let c = h - r;
            let mut out = vec![bar([-x + r * 0.5, c, 0.0], [x - r * 0.5, c, 0.0], r, OWN), ball(-x + r * 0.5, c, 0.0, r * 0.5, r, r, OWN), ball(x - r * 0.5, c, 0.0, r * 0.5, r, r, OWN)];
            out.extend(legs(w * 0.8, d * 0.8, c, 0.05, DARK));
            out
        }
        "cylinder" => vec![cyl(0.0, 0.0, 0.0, h - 0.1, x, x, OWN), ball(0.0, h - 0.1, 0.0, x, 0.1, x, OWN), bx(-x * 0.4, x * 0.4, h * 0.45, h * 0.65, x * 0.8, x + 0.03, DARK)],
        _ => {
            // A cased unit: a furnace, a boiler, a fan coil.
            let mut out = vec![bx(-x, x, y, y + h, b, f, OWN), bx(-x + 0.02, x - 0.02, y + h * 0.08, y + h * 0.48, f, f + 0.012, OWN), bx(-x + 0.02, x - 0.02, y + h * 0.52, y + h * 0.95, f, f + 0.012, OWN)];
            out.extend((0..6).map(|i| y + h * 0.12 + h * 0.05 * i as f64).map(|yy| bx(-x * 0.7, x * 0.7, yy, yy + h * 0.015, f + 0.012, f + 0.016, DARK)));
            if k.has("flue") {
                out.push(cyl(0.0, 0.0, y + h, y + h + 0.6, 0.08, 0.08, METAL));
            }
            out
        }
    }
}

fn column(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, z) = (w / 2.0, d / 2.0);
    match k.get("is").unwrap_or("") {
        "round" => vec![cyl(0.0, 0.0, 0.0, h, x, x, OWN)],
        "chamfered" => {
            let c = w * 0.15;
            vec![(Form::Plan(vec![(-x + c, -z), (x - c, -z), (x, -z + c), (x, z - c), (x - c, z), (-x + c, z), (-x, z - c), (-x, -z + c)], 0.0, h), OWN)]
        }
        "clad" => {
            let mut out = vec![cyl(0.0, 0.0, 0.0, h, x * 0.97, x * 0.97, OWN)];
            out.extend((1..(h / 1.2) as usize + 1).map(|i| cyl(0.0, 0.0, i as f64 * 1.2 - 0.01, i as f64 * 1.2, x, x, DARK)));
            out
        }
        "classical" => {
            // Plinth, torus, a shaft that narrows, neck, echinus and abacus.
            let doric = k.has("doric");
            let r = x * 0.78;
            let mut out = vec![];
            let foot = if doric { 0.0 } else { w * 0.3 };
            if !doric {
                out.push(bx(-x, x, 0.0, w * 0.14, -x, x, OWN));
                out.push(ball(0.0, w * 0.22, 0.0, x * 0.98, w * 0.09, x * 0.98, OWN));
            }
            let head = w * 0.32;
            out.push(cyl(0.0, 0.0, foot, h - head, r, r * 0.83, OWN));
            if doric {
                // Its flutes, as fillets standing between them.
                out.extend((0..20).map(|i| TAU * i as f64 / 20.0).map(|t| bar([r * t.cos(), 0.0, r * t.sin()], [r * 0.83 * t.cos(), h - head, r * 0.83 * t.sin()], r * 0.035, OWN)));
            }
            out.push(cyl(0.0, 0.0, h - head, h - head + w * 0.05, r * 0.92, r * 0.92, OWN));
            out.push(cyl(0.0, 0.0, h - head + w * 0.05, h - w * 0.12, r * 0.83, x * 0.95, OWN));
            out.push(bx(-x, x, h - w * 0.12, h, -x, x, OWN));
            out
        }
        "based" => vec![bx(-x, x, 0.0, 0.15, -z, z, OWN), bx(-x + 0.04, x - 0.04, 0.15, h - 0.12, -z + if k.has("wall") { 0.0 } else { 0.04 }, z - 0.04, OWN), bx(-x, x, h - 0.12, h, -z, z, OWN)],
        _ => vec![bx(-x, x, 0.0, h, -z, z, OWN)],
    }
}

fn site(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        "bikes" => {
            let n = k.n("n", 5);
            for i in 0..n {
                let c = -x + w * (i as f64 + 0.5) / n as f64;
                out.push(bar([c, 0.0, b * 0.6], [c, h, b * 0.6], 0.022, OWN));
                out.push(bar([c, h, b * 0.6], [c, h, f * 0.6], 0.022, OWN));
                out.push(bar([c, h, f * 0.6], [c, 0.0, f * 0.6], 0.022, OWN));
            }
            if n > 1 {
                out.extend([-0.6, 0.6].map(|z| bar([-x, 0.03, z * f], [x, 0.03, z * f], 0.022, OWN)));
            }
        }
        "bench" => {
            let sit = 0.45_f64.min(h);
            for i in 0..4 {
                let z = b + 0.14 + (d - 0.18) * i as f64 / 4.0;
                out.push(bx(-x, x, sit - 0.04, sit, z, z + (d - 0.18) / 4.0 - 0.015, OWN));
            }
            if h > sit + 0.1 {
                out.extend((0..3).map(|i| sit + 0.1 + (h - sit - 0.1) * i as f64 / 3.0).map(|y| bx(-x, x, y, y + 0.09, b + 0.05, b + 0.08, OWN)));
            }
            for s in [-1.0, 1.0] {
                let c = s * (x - 0.15);
                out.push(bx(c - 0.03, c + 0.03, 0.0, sit - 0.04, f - 0.12, f - 0.06, DARK));
                out.push(bx(c - 0.03, c + 0.03, 0.0, h.max(sit), b, b + 0.05, DARK));
                out.push(bx(c - 0.03, c + 0.03, sit - 0.09, sit - 0.04, b, f - 0.06, DARK));
            }
        }
        "bollard" => {
            out.push(cyl(0.0, 0.0, 0.0, h - x, x, x, OWN));
            out.push(ball(0.0, h - x, 0.0, x, x, x, OWN));
            if k.has("band") {
                out.push(cyl(0.0, 0.0, h * 0.7, h * 0.76, x * 1.04, x * 1.04, WHITE));
            }
        }
        "sign" => {
            let low = k.mm("clear", h * 0.4);
            out.push(bx(-x, x, low, h, -0.04, 0.04, OWN));
            out.push(bx(-x + 0.06, x - 0.06, low + 0.06, h - 0.06, 0.04, 0.045, WHITE));
            let n = if k.has("tower") { vec![0.0] } else { vec![-0.8, 0.8] };
            out.extend(n.into_iter().map(|s| bx(s * x - 0.05, s * x + 0.05, 0.0, low, -0.05, 0.05, METAL)));
        }
        "bin" => {
            // Its sides lean out to the top.
            out.push((Form::Side(vec![(-x * 0.85, 0.1), (x * 0.85, 0.1), (x, h * 0.85), (-x, h * 0.85)], b, f), OWN));
            out.push(bx(-x, x, h * 0.85, h, b, f, DARK));
        }
        "flag" => {
            out.push(cyl(-x, 0.0, 0.0, h, 0.06, 0.03, METAL));
            out.push(ball(-x, h, 0.0, 0.06, 0.06, 0.06, METAL));
            out.push(cyl(-x, 0.0, 0.0, 0.15, 0.2, 0.18, CONCRETE));
            out.push(bx(-x + 0.05, x, h - w * 0.65 - 0.2, h - 0.2, -0.005, 0.005, RED));
        }
        "pump" => {
            out.push(bx(-x, x, 0.0, h, b, f, OWN));
            for (s, z) in [(1.0, f), (-1.0, b)] {
                out.push(bx(-x * 0.7, x * 0.7, h * 0.62, h * 0.85, z, z + s * 0.01, BLACK_GLASS));
                out.push(bx(x, x + 0.06, h * 0.4, h * 0.6, z * 0.3 - 0.04, z * 0.3 + 0.04, DARK));
            }
        }
        "phone" => {
            out.push(bx(-0.05, 0.05, 0.0, h * 0.5, b, b + 0.08, METAL));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - 0.02), h * 0.5, h, b, f, OWN)));
            out.push(bx(-x, x, h - 0.03, h, b, f, OWN));
            out.push(bx(-x, x, h * 0.5, h, b, b + 0.02, OWN));
            out.push(bx(-0.12, 0.12, h * 0.6, h * 0.8, b + 0.02, b + 0.14, DARK));
        }
        "planter" => {
            if k.has("urn") {
                out.push(bx(-x * 0.6, x * 0.6, 0.0, h * 0.1, -x * 0.6, x * 0.6, OWN));
                out.push(cyl(0.0, 0.0, h * 0.1, h * 0.35, x * 0.5, x * 0.25, OWN));
                out.push(cyl(0.0, 0.0, h * 0.35, h * 0.9, x * 0.25, x * 0.85, OWN));
                out.push(cyl(0.0, 0.0, h * 0.9, h, x, x, OWN));
            } else {
                out.extend(frame([-x, x, b, f], [-x + 0.06, x - 0.06, b + 0.06, f - 0.06], 0.0, h, OWN));
                out.push(bx(-x + 0.06, x - 0.06, 0.0, h - 0.05, b + 0.06, f - 0.06, Look::Paint(0x5b4636, 0.0)));
            }
            out.extend([(-0.4, 0.0), (0.4, 0.1), (0.0, -0.1)].map(|(i, j)| ball(i * x, h + 0.08, j * f, x * 0.38, 0.16, (f * 0.7).min(x * 0.4), LEAF)));
        }
        "steps" => {
            let n = k.n("n", 3).max(1);
            let mut side = vec![(-x, 0.0)];
            for i in 0..n {
                let (a, y) = (-x + w * 0.7 * i as f64 / n as f64, h * (i + 1) as f64 / n as f64);
                side.push((a, y));
                side.push((if i + 1 == n { x } else { -x + w * 0.7 * (i + 1) as f64 / n as f64 }, y));
            }
            side.push((x, 0.0));
            side.dedup();
            out.push((Form::Side(side, b, f), OWN));
        }
        "grate" => {
            let round = k.has("round");
            for i in 0..6 {
                let g = |i: usize| 0.25 + 0.75 * i as f64 / 6.0;
                let (o, n) = (g(i + 1), g(i + 1) - 0.07);
                out.extend(if round { ring(0.0, 0.0, (x * o, f * o), (x * n, f * n), 0.0, h, OWN) } else { frame([-x * o, x * o, -f * o, f * o], [-x * n, x * n, -f * n, f * n], 0.0, h, OWN) });
            }
            out.extend([bx(-x, -x * 0.25, 0.0, h, -0.02, 0.02, OWN), bx(x * 0.25, x, 0.0, h, -0.02, 0.02, OWN), bx(-0.02, 0.02, 0.0, h, b, -f * 0.25, OWN), bx(-0.02, 0.02, 0.0, h, f * 0.25, f, OWN)]);
        }
        "trellis" => {
            out.extend(legs(w, d, h - 0.15, 0.1, OWN));
            out.extend([-1.0, 1.0].map(|s| bx(-x, x, h - 0.3, h - 0.15, s * (f - 0.1) - 0.03, s * (f - 0.1) + 0.03, OWN)));
            let n = (w / 0.4) as usize;
            out.extend((0..=n).map(|i| -x + w * i as f64 / n as f64).map(|c| bx(c - 0.02, c + 0.02, h - 0.15, h, b - 0.15, f + 0.15, OWN)));
        }
        "fence" => {
            let n = ((w / 3.0).ceil() as usize).max(1);
            out.extend((0..=n).map(|i| cyl(-x + w * i as f64 / n as f64, 0.0, 0.0, h, 0.025, 0.025, METAL)));
            if !k.has("post") {
                out.extend([0.05, h - 0.02].map(|y| bar([-x, y, 0.0], [x, y, 0.0], 0.018, METAL)));
                // Chain link, drawn as wires crossing.
                let m = (w / 0.25) as usize;
                for i in 0..m {
                    let (p, q) = (-x + w * i as f64 / m as f64, -x + w * (i + 1) as f64 / m as f64);
                    out.push(bar([p, 0.05, 0.0], [q, h - 0.02, 0.0], 0.003, METAL));
                    out.push(bar([q, 0.05, 0.0], [p, h - 0.02, 0.0], 0.003, METAL));
                }
                if k.has("double") {
                    out.push(cyl(0.02, 0.0, 0.0, h, 0.025, 0.025, METAL));
                }
            }
        }
        "barricade" => {
            for y in [h * 0.35, h * 0.65, h * 0.95] {
                out.push(bx(-x, x, y - 0.1, y, -0.015, 0.015, WHITE));
                out.extend((0..4).map(|i| -x + w * (i as f64 + 0.25) / 4.0).map(|c| bx(c, c + w * 0.1, y - 0.1, y, -0.017, 0.017, RED)));
            }
            for s in [-1.0, 1.0] {
                out.push(bx(s * x * 0.85 - 0.03, s * x * 0.85 + 0.03, 0.0, h, -0.045, -0.015, METAL));
                out.push(bx(s * x * 0.85 - 0.03, s * x * 0.85 + 0.03, 0.0, 0.05, b, f, METAL));
            }
        }
        "scaffold" => {
            let n = ((h / 2.0).round() as usize).max(1);
            for i in [-1.0, 1.0] {
                for j in [-1.0, 1.0] {
                    out.push(cyl(i * x, j * f, 0.0, h, 0.024, 0.024, METAL));
                }
            }
            for l in 1..=n {
                let y = h * l as f64 / n as f64 - 0.05;
                out.push(bx(-x, x, y - 0.9_f64.min(y), y - 0.86_f64.min(y), b, f, WOOD));
                for j in [-1.0, 1.0] {
                    out.push(bar([-x, y, j * f], [x, y, j * f], 0.02, METAL));
                    out.push(bar([-x, y - h / n as f64 + 0.1, j * f], [x, y, j * f], 0.016, METAL));
                }
            }
        }
        "container" => {
            out.push(bx(-x, x, 0.1, h, b, f, OWN));
            let n = (w / 0.28) as usize;
            for i in 0..n {
                let c = -x + w * (i as f64 + 0.5) / n as f64;
                out.extend([b, f].map(|z| bx(c - 0.06, c + 0.06, 0.2, h - 0.12, z - 0.015, z + 0.015, OWN)));
            }
            if k.has("door") {
                out.push(bx(-0.45, 0.45, 0.15, 2.1_f64.min(h - 0.1), f, f + 0.03, WHITE));
                out.push(bx(x * 0.45, x * 0.8, 1.1, 1.8, f, f + 0.03, BLACK_GLASS));
            }
        }
        "booth" => {
            out.push(bx(-x, x, 0.0, h - 0.15, b, f, OWN));
            out.push(ball(0.0, h - 0.15, 0.0, x, 0.15, f, WHITE));
            out.push(bx(-x * 0.7, x * 0.7, 0.15, h - 0.25, f, f + 0.02, WHITE));
        }
        "bale" => out.push(bx(-x, x, 0.0, h, b, f, OWN)),
        "chute" => {
            let n = (h / 1.1) as usize;
            out.extend((0..n).map(|i| cyl(0.0, 0.0, 0.8 + i as f64 * (h - 0.8) / n as f64, 0.8 + (i as f64 + 1.1) * (h - 0.8) / n as f64, x * 0.75, x, OWN)));
        }
        "tripod" => {
            out.extend((0..3).map(|i| TAU * i as f64 / 3.0).map(|t| bar([0.0, h - 0.25, 0.0], [x * t.cos(), 0.0, f * t.sin()], 0.018, WOOD)));
            out.push(bx(-0.08, 0.08, h - 0.25, h, -0.09, 0.09, OWN));
            out.push(bar([0.0, h - 0.1, -0.12], [0.0, h - 0.1, 0.13], 0.03, DARK));
        }
        "beacon" => {
            out.push(cyl(0.0, 0.0, 0.0, h * 0.6, x * 0.7, x * 0.5, DARK));
            out.push(ball(0.0, h * 0.75, 0.0, x, h * 0.25, x, Look::Paint(0xe8921c, 0.0)));
        }
        "hydrant" => {
            out.push(cyl(0.0, 0.0, 0.0, 0.05, x * 0.9, x * 0.9, OWN));
            out.push(cyl(0.0, 0.0, 0.05, h * 0.78, x * 0.55, x * 0.55, OWN));
            out.push(ball(0.0, h * 0.78, 0.0, x * 0.65, h * 0.18, x * 0.65, OWN));
            out.push(cyl(0.0, 0.0, h * 0.94, h, 0.02, 0.02, OWN));
            out.push(bar([-x, h * 0.6, 0.0], [x, h * 0.6, 0.0], 0.045, OWN));
            out.push(bar([0.0, h * 0.55, 0.0], [0.0, h * 0.55, f], 0.06, OWN));
        }
        "manhole" => {
            out.extend(ring(0.0, 0.0, (x, x), (x * 0.86, x * 0.86), 0.0, h, DARK));
            out.push(cyl(0.0, 0.0, 0.0, h * 0.9, x * 0.85, x * 0.85, OWN));
        }
        "basin" => {
            out.extend(frame([-x, x, b, f], [-x + 0.08, x - 0.08, b + 0.08, f - 0.08], 0.0, h, CONCRETE));
            let n = 8;
            out.extend((0..n).map(|i| -x + 0.08 + (w - 0.16) * (i as f64 + 0.5) / n as f64).map(|c| bx(c - 0.02, c + 0.02, 0.0, h, b + 0.08, f - 0.08, DARK)));
        }
        "pole" => {
            out.push(cyl(0.0, 0.0, 0.0, h, 0.16, 0.11, OWN));
            out.push(bx(-x, x, h - 0.6, h - 0.48, 0.1, 0.2, OWN));
            out.extend([-0.9, -0.45, 0.45, 0.9].map(|s| cyl(s * x, 0.15, h - 0.48, h - 0.3, 0.04, 0.03, DARK)));
        }
        "island" => {
            // Kerbed, its ends round.
            let r = f.min(x);
            let mut o: Vec<(f64, f64)> = (0..=10).map(|i| TAU / 2.0 * i as f64 / 10.0 - TAU / 4.0).map(|t| (x - r + r * t.cos(), r * t.sin())).collect();
            if k.has("single") {
                o.extend([(-x, f), (-x, b)]);
            } else {
                o.extend((0..=10).map(|i| TAU / 2.0 * i as f64 / 10.0 + TAU / 4.0).map(|t| (-x + r + r * t.cos(), r * t.sin())));
            }
            let within = o.iter().map(|(p, q)| (p * (1.0 - 0.15 / x), q * (1.0 - 0.15 / f))).collect();
            out.push((Form::Plan(o, 0.0, h), CONCRETE));
            out.push((Form::Plan(within, h, h + 0.02), LEAF));
        }
        "space" => {
            out.extend([bx(-x, -x + 0.1, 0.0, h, b, f, WHITE), bx(x - 0.1, x, 0.0, h, b, f, WHITE), bx(-x, x, 0.0, h, b, b + 0.1, WHITE)]);
            if k.has("ada") {
                let m = x - k.mm("aisle", 1.5);
                out.push(bx(m, m + 0.1, 0.0, h, b, f, WHITE));
                out.extend((1..8).map(|i| b + d * i as f64 / 8.0).map(|z| (Form::Plan(vec![(m + 0.1, z), (x - 0.1, z - 0.4), (x - 0.1, z - 0.3), (m + 0.1, z + 0.1)], 0.0, h), WHITE)));
            }
        }
        "arrow" => {
            let s = w * 0.12;
            if k.has("straight") {
                out.push((Form::Plan(vec![(-s, f), (-s, b + w * 0.5), (-x * 0.6, b + w * 0.5), (0.0, b), (x * 0.6, b + w * 0.5), (s, b + w * 0.5), (s, f)], 0.0, h), WHITE));
            }
            if k.has("turn") {
                out.push((Form::Plan(vec![(-s, f), (-s, 0.0), (x * 0.3, 0.0), (x * 0.3, -w * 0.25), (x, s), (x * 0.3, w * 0.45), (x * 0.3, 2.0 * s), (s, 2.0 * s), (s, f)], 0.0, h), WHITE));
            }
        }
        "stripe" => out.push(bx(-x, x, 0.0, h, b, f, WHITE)),
        "carts" => {
            for z in [b, f] {
                out.extend([h * 0.5, h].map(|y| bar([-x, y, z], [x, y, z], 0.025, METAL)));
                out.extend([-1.0, 0.0, 1.0].map(|s| cyl(s * x, z, 0.0, h, 0.025, 0.025, METAL)));
            }
            out.push(bar([x, h, b], [x, h, f], 0.025, METAL));
        }
        _ => out.push(bx(-x, x, 0.0, h, b, f, OWN)),
    }
    out
}

fn plant(k: &Words, w: f64, _d: f64, h: f64) -> Parts {
    let r = w / 2.0;
    let trunk = Look::Paint(0x6e5138, 0.0);
    match k.get("is").unwrap_or("deciduous") {
        "conifer" => {
            let mut out = vec![cyl(0.0, 0.0, 0.0, h * 0.25, r * 0.08, r * 0.07, trunk)];
            out.extend((0..5).map(|i| i as f64 / 5.0).map(|t| cyl(0.0, 0.0, h * (0.12 + 0.72 * t), h * (0.12 + 0.72 * t + 0.28).min(1.0), r * (1.0 - 0.85 * t), 0.02, LEAF)));
            out
        }
        "shrub" => vec![ball(0.0, h * 0.5, 0.0, r, h * 0.5, r, LEAF), ball(r * 0.4, h * 0.45, r * 0.3, r * 0.6, h * 0.42, r * 0.6, LEAF), ball(-r * 0.4, h * 0.4, -r * 0.2, r * 0.6, h * 0.4, r * 0.6, LEAF)],
        _ => {
            let mut out = vec![cyl(0.0, 0.0, 0.0, h * 0.5, r * 0.09, r * 0.06, trunk), ball(0.0, h * 0.68, 0.0, r * 0.72, h * 0.32, r * 0.72, LEAF)];
            for i in 0..5 {
                let t = TAU * i as f64 / 5.0;
                out.push(bar([0.0, h * 0.35, 0.0], [r * 0.5 * t.cos(), h * 0.58, r * 0.5 * t.sin()], r * 0.03, trunk));
                out.push(ball(r * 0.55 * t.cos(), h * (0.58 + 0.03 * (i % 2) as f64), r * 0.55 * t.sin(), r * 0.45, h * 0.18, r * 0.45, LEAF));
            }
            out
        }
    }
}

fn vehicle(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let wheel = 0.33_f64.min(h * 0.25);
    let mut out = vec![];
    let mut wheels: Vec<f64> = vec![f - d * 0.18, b + d * 0.18];
    match k.get("is").unwrap_or("car") {
        "van" => {
            out.push(bx(-x, x, wheel * 0.8, h * 0.55, b, f, OWN));
            out.push(bx(-x + 0.05, x - 0.05, h * 0.55, h, b, f - d * 0.2, OWN));
            out.push(bx(-x + 0.04, x - 0.04, h * 0.6, h * 0.88, f - d * 0.45, f - d * 0.2 + 0.01, BLACK_GLASS));
        }
        "pickup" => {
            out.push(bx(-x, x, wheel, h * 0.55, b, f, OWN));
            out.push(bx(-x + 0.08, x - 0.08, h * 0.55, h, -d * 0.08, f - d * 0.27, OWN));
            out.push(bx(-x + 0.07, x - 0.07, h * 0.6, h * 0.93, -d * 0.06, f - d * 0.27 + 0.01, BLACK_GLASS));
            out.push(bx(-x + 0.1, x - 0.1, h * 0.55, h * 0.555, b + 0.1, -d * 0.1, DARK));
        }
        "semi" => {
            let cab = 2.6_f64.min(d * 0.25);
            out.push(bx(-x, x, 1.1, h, b, f - cab - 0.6, WHITE));
            out.push(bx(-x + 0.05, x - 0.05, 0.6, h * 0.72, f - cab, f, OWN));
            out.push(bx(-x + 0.1, x - 0.1, h * 0.45, h * 0.66, f, f + 0.01, BLACK_GLASS));
            out.push(bx(-0.5, 0.5, 0.6, 1.1, b + 0.5, f - 0.3, DARK));
            wheels = vec![f - 0.8, f - cab - 0.2, b + 1.2, b + 2.4];
        }
        "trailer" => {
            out.push(bx(-x, x, 0.7, h, b, f, OWN));
            out.push(bx(x, x + 0.03, 0.75, h - 0.4, -0.45, 0.45, WHITE));
            out.extend([-0.3, 0.3].map(|s| bx(x, x + 0.03, 1.4, 2.2_f64.min(h - 0.3), s * d - 0.5, s * d + 0.5, BLACK_GLASS)));
            wheels = vec![-0.5, 0.5];
        }
        _ => {
            out.push(bx(-x, x, wheel * 0.7, h * 0.62, b, f, OWN));
            out.push(bx(-x + 0.12, x - 0.12, h * 0.62, h, b + d * 0.18, f - d * 0.32, OWN));
            out.push(bx(-x + 0.11, x - 0.11, h * 0.66, h * 0.93, b + d * 0.17, f - d * 0.31, BLACK_GLASS));
        }
    }
    for z in wheels {
        out.extend([-1.0, 1.0].map(|s| bar([s * x, wheel, z], [s * (x - 0.22), wheel, z], wheel, DARK)));
    }
    out.extend([-1.0, 1.0].map(|s| bx(s * (x - 0.3), s * (x - 0.05), h.min(1.6) * 0.42, h.min(1.6) * 0.52, f, f + 0.015, LIGHT)));
    out
}

fn equipment(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let y = k.mm("at", 0.0);
    match k.get("is").unwrap_or("") {
        "board" => {
            let mut out = upright([-x, x, y, y + h], 0.04, b, f, METAL);
            out.push(bx(-x + 0.04, x - 0.04, y + 0.04, y + h - 0.04, b, f - 0.005, OWN));
            if !k.has("screen") {
                out.push(bx(-x, x, y, y + 0.02, f, f + 0.06, METAL));
            }
            out
        }
        "screen" => vec![bx(-x, x, y + h - 0.12, y + h, b, f, METAL), bx(-x + 0.08, x - 0.08, y, y + h - 0.12, -0.003, 0.003, WHITE), bar([-x + 0.08, y, 0.0], [x - 0.08, y, 0.0], 0.012, DARK)],
        "lectern" => vec![bx(-x, x, 0.0, 0.05, b, f, OWN), bx(-x * 0.6, x * 0.6, 0.05, h - 0.15, b + 0.05, 0.05, OWN), bx(-x, x, h - 0.15, h - 0.08, b, f, OWN), bx(-x, x, h - 0.08, h, b, b + 0.03, OWN)],
        "pulpit" => {
            let mut out = frame([-x, x, b, f], [-x + 0.05, x - 0.05, b + 0.05, f + 0.01], 0.15, h, OWN);
            out.extend([bx(-x - 0.05, x + 0.05, 0.0, 0.15, b - 0.05, f + 0.05, OWN), bx(-x - 0.04, x + 0.04, h, h + 0.05, b - 0.04, b + 0.35, OWN)]);
            out
        }
        "carrel" => {
            let n = if k.has("double") { vec![(0, b / 2.0), (2, f / 2.0)] } else { vec![(0, 0.0)] };
            let deep = if k.has("double") { d / 2.0 } else { d };
            n.into_iter().flat_map(|(q, z)| placed(vec![bx(-x, x, 0.72, 0.75, -deep / 2.0, deep / 2.0, OWN), bx(-x, -x + 0.03, 0.0, h, -deep / 2.0, deep / 2.0, OWN), bx(x - 0.03, x, 0.0, h, -deep / 2.0, deep / 2.0, OWN), bx(-x, x, 0.4, h, deep / 2.0 - 0.02, deep / 2.0, OWN), bx(-x + 0.03, x - 0.03, h - 0.3, h - 0.28, deep / 2.0 - 0.28, deep / 2.0, OWN)], q + 2, 0.0, 0.0, z)).collect()
        }
        "locker" => {
            let mut out = vec![bx(-x, x, 0.1, h, b, f - 0.02, OWN), bx(-x, x, 0.0, 0.1, b, f - 0.06, DARK)];
            let n = k.n("n", 1);
            for i in 0..n {
                let (p, q) = (0.1 + (h - 0.1) * i as f64 / n as f64 + 0.004, 0.1 + (h - 0.1) * (i + 1) as f64 / n as f64 - 0.004);
                out.push(bx(-x + 0.006, x - 0.006, p, q, f - 0.02, f, OWN));
                out.extend((0..4).map(|j| q - 0.1 - 0.03 * j as f64).map(|yy| bx(-x * 0.5, x * 0.5, yy, yy + 0.008, f, f + 0.003, DARK)));
                out.push(bx(x - 0.06, x - 0.035, (p + q) / 2.0 - 0.06, (p + q) / 2.0 + 0.06, f, f + 0.02, METAL));
            }
            out
        }
        "elevator" => {
            // The car in its shaft, its doors in the middle or to one side; a hydraulic one stands on its ram.
            let mut out = frame([-x, x, b, f], [-x + 0.05, x - 0.05, b + 0.05, f - 0.12], 0.05, h, OWN);
            out.extend([bx(-x, x, 0.0, 0.05, b, f, METAL), bx(-x, x, h, h + 0.08, b, f, METAL)]);
            out.retain(|(form, _)| !matches!(form, Form::Box([_, _, _, _, z, _]) if *z > f - 0.13));
            out.extend([bx(-x, -0.5, 0.05, h, f - 0.12, f, OWN), bx(0.5, x, 0.05, h, f - 0.12, f, OWN), bx(-0.5, 0.5, 2.1, h, f - 0.12, f, OWN)]);
            out.extend([bx(-0.498, -0.002, 0.05, 2.1, f - 0.08, f - 0.04, STEEL), bx(0.002, 0.498, 0.05, 2.1, f - 0.08, f - 0.04, STEEL)]);
            if k.has("ram") {
                out.push(cyl(0.0, b - 0.15, 0.0, h, 0.08, 0.08, STEEL));
            } else {
                out.extend([-1.0, 1.0].map(|s| bar([s * 0.1, h + 0.08, 0.0], [s * 0.1, h + 1.0, 0.0], 0.008, DARK)));
                out.push(bx(-0.4, 0.4, 0.1, 1.6, b - 0.2, b - 0.06, CONCRETE));
            }
            out.extend([-1.0, 1.0].map(|s| bx(s * (x + 0.03), s * (x + 0.1), 0.0, h + 0.5, -0.05, 0.05, METAL)));
            out
        }
        "escalator" => {
            // Along x: level at both ends and climbing 30 degrees between them.
            let run = (h / 0.577).min(w * 0.8);
            let (a, z) = (-run / 2.0, run / 2.0);
            let line = [(-x, 0.0), (a, 0.0), (z, h), (x, h)];
            let strip = |lo: f64, hi: f64| -> Vec<(f64, f64)> { line.iter().map(|p| (p.0, p.1 + lo)).chain(line.iter().rev().map(|p| (p.0, p.1 + hi))).collect() };
            let mut out = vec![(Form::Side(strip(-0.9, -0.02), b, f), OWN)];
            for s in [-1.0, 1.0] {
                let e = s * (f - 0.12);
                out.push((Form::Side(strip(0.0, 0.85), e - 0.005, e + 0.005), GLASS));
                out.push((Form::Side(strip(0.85, 0.92), e - 0.035, e + 0.035), DARK));
            }
            let n = (h / 0.2) as usize;
            for i in 0..n {
                let (p, q) = (a + run * i as f64 / n as f64, h * (i + 1) as f64 / n as f64);
                out.push(bx(p, p + run / n as f64, q - h / n as f64, q, b + 0.2, f - 0.2, STEEL));
            }
            out
        }
        "piano" => vec![bx(-x, x, 0.0, h, b, b + d * 0.45, OWN), bx(-x, x, 0.6, 0.75, b, f, OWN), bx(-x + 0.05, x - 0.05, 0.75, 0.765, f - 0.18, f - 0.02, WHITE), bx(-x, -x + 0.06, 0.0, 0.6, f - 0.12, f - 0.04, OWN), bx(x - 0.06, x, 0.0, 0.6, f - 0.12, f - 0.04, OWN)],
        "tv" => match k.get("kind") {
            Some("tube") => vec![bx(-x, x, 0.0, h, b + d * 0.4, f, OWN), bx(-x * 0.7, x * 0.7, h * 0.1, h * 0.85, b, b + d * 0.4, OWN), bx(-x + 0.05, x - 0.05, 0.08, h - 0.05, f, f + 0.005, BLACK_GLASS)],
            Some("projection") => vec![bx(-x, x, 0.0, h, b + d * 0.3, f, OWN), bx(-x + 0.05, x - 0.05, h * 0.4, h - 0.05, f, f + 0.005, BLACK_GLASS), bx(-x + 0.05, x - 0.05, 0.08, h * 0.35, f, f + 0.005, CLOTH)],
            _ => vec![bx(-x, x, y, y + h, b, f, OWN), bx(-x + 0.02, x - 0.02, y + 0.02, y + h - 0.02, f, f + 0.003, BLACK_GLASS)],
        },
        "drafting" => {
            let mut out = legs(w * 0.9, d * 0.8, h * 0.8, 0.05, OWN);
            // Its top slopes up to the back.
            for i in 0..8 {
                let (p, q) = (b + d * i as f64 / 8.0, h - h * 0.2 * i as f64 / 8.0);
                out.push(bx(-x, x, q - 0.04, q, p, p + d / 8.0, OWN));
            }
            out.push(bx(-x, x, h * 0.8, h * 0.83, f, f + 0.03, OWN));
            out
        }
        "mirror" => vec![(Form::Side((0..24).map(|i| TAU * i as f64 / 24.0).map(|t| (x * t.cos(), y + h / 2.0 + h / 2.0 * t.sin())).collect(), b, f - 0.005), OWN), (Form::Side((0..24).map(|i| TAU * i as f64 / 24.0).map(|t| ((x - 0.04) * t.cos(), y + h / 2.0 + (h / 2.0 - 0.04) * t.sin())).collect(), f - 0.005, f), Look::Paint(0xdfe8ee, 0.0))],
        "basket" => {
            if k.has("round") {
                vec![cyl(0.0, 0.0, 0.0, h, x * 0.8, x, OWN)]
            } else {
                vec![(Form::Side(vec![(-x * 0.8, 0.0), (x * 0.8, 0.0), (x, h), (-x, h)], b, f), OWN)]
            }
        }
        "carpet" => vec![bx(-x, x, 0.0, h, b, f, OWN)],
        "seats" => {
            // Seats in a row, tipped for an auditorium, sharing the arms between them.
            let n = k.n("n", 3);
            let s = w / n as f64;
            let mut out = vec![];
            for i in 0..n {
                let c = -x + s * (i as f64 + 0.5);
                out.push(bx(c - s * 0.42, c + s * 0.42, 0.4, 0.5, b + 0.12, f, OWN));
                out.push(bx(c - s * 0.42, c + s * 0.42, 0.42, h, b, b + 0.1, OWN));
            }
            for i in 0..=n {
                let c = -x + s * i as f64;
                out.push(bx(c - 0.03, c + 0.03, 0.0, 0.62, b + 0.08, f - 0.12, DARK));
                out.push(bx(c - 0.035, c + 0.035, 0.62, 0.65, b + 0.06, f - 0.06, WOOD));
            }
            out
        }
        "cubicle" => {
            let t = 0.05;
            let mut out = vec![bx(-x, x, 0.0, h, b, b + t, CLOTH), bx(-x, -x + t, 0.0, h, b + t, f, CLOTH), bx(x - t, x, 0.0, h, b + t, f, CLOTH), bx(-x + t, x - t, 0.7, 0.73, b + t, b + t + 0.65, OWN), bx(-x + t, -x + t + 0.65, 0.7, 0.73, b + t + 0.65, f - 0.1, OWN)];
            out.extend(placed(fronts(&Words("drawers=3"), -0.2, 0.2, 0.05, 0.68, 0.0), 0, x - 0.35, 0.0, b + t + 0.6));
            out.push(bx(x - 0.55, x - 0.15, 0.0, 0.7, b + t, b + t + 0.6, OWN));
            out
        }
        "panel" => vec![bx(-x, x, 0.0, h, b, f, CLOTH), bx(-x, x, h, h + 0.02, b - 0.005, f + 0.005, METAL)],
        "grab" => vec![bar([-x, y + h / 2.0, f - h / 2.0], [x, y + h / 2.0, f - h / 2.0], h / 2.0, OWN), bar([-x + 0.02, y + h / 2.0, b], [-x + 0.02, y + h / 2.0, f - h / 2.0], h / 2.0, OWN), bar([x - 0.02, y + h / 2.0, b], [x - 0.02, y + h / 2.0, f - h / 2.0], h / 2.0, OWN)],
        "glass" => vec![bx(-x, x, y, y + h, b, f - 0.004, OWN), bx(-x + 0.015, x - 0.015, y + 0.015, y + h - 0.015, f - 0.004, f, Look::Paint(0xdfe8ee, 0.0))],
        "changing" => vec![bx(-x, x, y, y + h, b, b + 0.1, OWN), bx(-x, x, y, y + 0.04, b + 0.1, f, OWN), bx(-x, x, y + 0.04, y + 0.1, f - 0.03, f, OWN)],
        "stall" => {
            // Partitions clear of the floor, a pilaster each side of the door, and what steadies them.
            let (low, t) = (0.3, 0.025);
            let door = if k.has("wide") { 0.9 } else { 0.6 };
            let mut out = vec![bx(-x, -x + t, low, h, b, f, OWN), bx(x - t, x, low, h, b, f, OWN)];
            let d0 = -door / 2.0;
            for (p, q) in [(-x, d0), (d0 + door, x)] {
                out.push(bx(p, q, 0.05, h + 0.02, f - t, f, OWN));
                out.push(bx(p, q, 0.0, 0.05, f - t - 0.005, f + 0.005, METAL));
                if k.has("ceiling") {
                    out.push(bx(p, q, h, k.mm("room", 2.7).max(h), f - t, f, OWN));
                }
            }
            out.push(bx(d0 + 0.004, d0 + door - 0.004, low, h - 0.02, f - t, f, OWN));
            out.push(bx(d0 + door - 0.1, d0 + door - 0.06, 0.95, 1.05, f, f + 0.02, METAL));
            if k.has("braced") {
                out.push(bx(-x, x, h + 0.02, h + 0.06, f - t - 0.01, f + 0.01, METAL));
            }
            out
        }
        _ => vec![bx(-x, x, y, y + h, b, f, OWN)],
    }
}

/// A family described piece by piece in `families.txt`, in hundredths of its width, height and depth. Each piece is
/// a word: a letter, its numbers and its finish, and at the end, after a star, how often it is repeated and how far apart.
///
/// b,x0,x1,y0,y1,z0,z1 a box; c,x,z,y0,y1,r0,r1 an upright cylinder or cone; l,x,y,z,x,y,z,r a round bar;
/// s,x,y,z,rx,ry,rz a ball; o,x,z,rx,rz,y0,y1 an upright oval; r,x,z,rx,rz,inner,y0,y1 a ring;
/// p,y0,y1,x,z,... an outline from above; f,z0,z1,x,y,... an outline from the front; t,y,r,y,r,... a turned shape.
fn kit(words: &str, w: f64, d: f64, h: f64) -> Parts {
    let mut out = vec![];
    for word in words.split(' ') {
        let (piece, repeat) = word.split_once('*').unwrap_or((word, "1"));
        let mut fields: Vec<&str> = piece.split(',').collect();
        if fields.len() < 4 {
            continue;
        }
        let look = match fields.pop().unwrap_or("w") {
            "m" => METAL,
            "d" => DARK,
            "g" => GLASS,
            "h" => WHITE,
            "b" => BLACK_GLASS,
            "c" => CLOTH,
            "o" => WOOD,
            "r" => RED,
            "l" => LIGHT,
            "n" => CONCRETE,
            "y" => Look::Paint(0xe0b02c, 0.0),
            "f" => LEAF,
            "s" => Look::Paint(0xd9a78b, 0.0),
            "i" => Look::Paint(0x3d5a80, 0.0),
            "a" => WATER,
            _ => OWN,
        };
        let v: Vec<f64> = fields[1..].iter().filter_map(|n| n.parse::<f64>().ok()).map(|n| n / 100.0).collect();
        if v.len() != fields.len() - 1 {
            continue;
        }
        let made: Parts = match (fields[0], v.as_slice()) {
            ("b", [x0, x1, y0, y1, z0, z1]) => vec![bx(x0 * w, x1 * w, y0 * h, y1 * h, z0 * d, z1 * d, look)],
            ("c", [x, z, y0, y1, r0, r1]) => vec![cyl(x * w, z * d, y0 * h, y1 * h, r0 * w, r1 * w, look)],
            ("l", [x0, y0, z0, x1, y1, z1, r]) => vec![bar([x0 * w, y0 * h, z0 * d], [x1 * w, y1 * h, z1 * d], r * w, look)],
            ("s", [x, y, z, rx, ry, rz]) => vec![ball(x * w, y * h, z * d, rx * w, ry * h, rz * d, look)],
            ("o", [x, z, rx, rz, y0, y1]) => vec![oval(x * w, z * d, rx * w, rz * d, y0 * h, y1 * h, look)],
            ("r", [x, z, rx, rz, inner, y0, y1]) => ring(x * w, z * d, (rx * w, rz * d), (rx * w * inner, rz * d * inner), y0 * h, y1 * h, look),
            ("p", [y0, y1, rest @ ..]) if rest.len() >= 6 => vec![(Form::Plan(rest.chunks_exact(2).map(|p| (p[0] * w, p[1] * d)).collect(), y0 * h, y1 * h), look)],
            ("f", [z0, z1, rest @ ..]) if rest.len() >= 6 => vec![(Form::Side(rest.chunks_exact(2).map(|p| (p[0] * w, p[1] * h)).collect(), z0 * d, z1 * d), look)],
            ("t", rest) => rest.chunks_exact(2).collect::<Vec<_>>().windows(2).filter(|s| s[1][0] > s[0][0]).map(|s| cyl(0.0, 0.0, s[0][0] * h, s[1][0] * h, s[0][1] * w, s[1][1] * w, look)).collect(),
            _ => continue,
        };
        let mut step = repeat.split(',').map(|n| n.parse::<f64>().unwrap_or(0.0));
        let times = step.next().unwrap_or(1.0).max(1.0) as usize;
        let by: Vec<f64> = step.map(|n| n / 100.0).collect();
        let at = |k: usize| by.get(k).copied().unwrap_or(0.0);
        for i in 0..times {
            let i = i as f64;
            out.extend(made.iter().map(|(form, look)| (form.moved(at(0) * w * i, at(1) * h * i, at(2) * d * i), *look)));
        }
    }
    out
}

/// What a flat symbol is the drawing of: another family from above, at the symbol's size.
fn drawn_from(f: &Family) -> Option<&'static str> {
    (f.build == "flat").then(|| Words(f.words).get("of")).flatten()
}

/// Pieces seen from above: the outline of each of the larger ones, the lowest first.
pub fn from_above(parts: Parts, w: f64, d: f64) -> Vec<Vec<[f64; 2]>> {
    let round = |x: f64, z: f64, rx: f64, rz: f64| (0..24).map(|i| TAU * f64::from(i) / 24.0).map(|t| [x + rx * t.cos(), z + rz * t.sin()]).collect::<Vec<_>>();
    let flat = |x0: f64, x1: f64, z0: f64, z1: f64| vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
    // A round rim is made of many short pieces side by side: from above it is one oval.
    let short = |f: &Form| matches!(f, Form::Plan(o, ..) if o.len() == 4 && (0..4).any(|i| (o[i].0 - o[(i + 1) % 4].0).abs() > 1e-6 && (o[i].1 - o[(i + 1) % 4].1).abs() > 1e-6));
    let mut forms: Vec<Form> = parts.into_iter().map(|p| p.0).collect();
    let rim: Vec<(f64, f64, f64)> = forms.iter().filter(|f| short(f)).flat_map(|f| if let Form::Plan(o, _, y1) = f { o.iter().map(|p| (p.0, p.1, *y1)).collect() } else { vec![] }).collect();
    let mut ovals = vec![];
    if rim.len() >= 64 {
        forms.retain(|f| !short(f));
        let ends = |k: fn(&(f64, f64, f64)) -> f64| rim.iter().map(k).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (x, z, y) = (ends(|p| p.0), ends(|p| p.1), ends(|p| p.2));
        let (rx, rz, mx, mz) = ((x.1 - x.0) / 2.0, (z.1 - z.0) / 2.0, (x.0 + x.1) / 2.0, (z.0 + z.1) / 2.0);
        ovals.push((y.1, 4.0 * rx * rz, round(mx, mz, rx, rz)));
        ovals.push((y.1 + 1e-6, 3.0 * rx * rz, round(mx, mz, rx * 0.82, rz * 0.85)));
    }
    let mut seen: Vec<(f64, f64, Vec<[f64; 2]>)> = forms
        .into_iter()
        .map(|form| match form {
            Form::Box([x0, x1, _, y1, z0, z1]) => (y1, (x1 - x0) * (z1 - z0), flat(x0, x1, z0, z1)),
            Form::Plan(o, _, y1) => {
                let ends = |k: fn(&(f64, f64)) -> f64| o.iter().map(k).fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
                let (x, z) = (ends(|p| p.0), ends(|p| p.1));
                (y1, (x.1 - x.0) * (z.1 - z.0), o.iter().map(|p| [p.0, p.1]).collect())
            }
            Form::Side(o, z0, z1) => {
                let x = o.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
                (o.iter().map(|p| p.1).fold(f64::MIN, f64::max), (x.1 - x.0) * (z1 - z0), flat(x.0, x.1, z0, z1))
            }
            Form::Bar(a, b, r0, r1) => {
                let r = r0.max(r1);
                if (a[0] - b[0]).hypot(a[2] - b[2]) < 1e-6 { (a[1].max(b[1]), 4.0 * r * r, round(a[0], a[2], r, r)) } else {
                    // Lying or leaning: the strip it covers.
                    let l = (b[0] - a[0]).hypot(b[2] - a[2]);
                    let (nx, nz) = (-(b[2] - a[2]) / l * r, (b[0] - a[0]) / l * r);
                    (a[1].max(b[1]), 2.0 * r * l, vec![[a[0] - nx, a[2] - nz], [b[0] - nx, b[2] - nz], [b[0] + nx, b[2] + nz], [a[0] + nx, a[2] + nz]])
                }
            }
            Form::Ball(m, r) => (m[1] + r[1], 4.0 * r[0] * r[2], round(m[0], m[2], r[0], r[2])),
        })
        .chain(ovals)
        .filter(|(_, area, o)| *area > w * d * 0.004 && !o.is_empty())
        .collect();
    // Enough to know it by; the rest would only be a smudge.
    seen.sort_by(|a, b| b.1.total_cmp(&a.1));
    seen.truncate(40);
    seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    seen.into_iter().map(|(_, _, o)| o).collect()
}

/// A built-in component from above. A flat symbol is drawn as what it stands for.
pub fn outlines(id: &str, w: f64, d: f64, h: f64, hob: Option<f64>, sink: Option<f64>) -> Vec<Vec<[f64; 2]>> {
    match family(id).and_then(drawn_from).and_then(family) {
        Some(of) => from_above(parts(of.id, w, d, of.height), w, d),
        None => from_above(fitted_parts(id, w, d, h, hob, sink), w, d),
    }
}

/// The pieces a component of a built-in family is made of, at its size.
pub fn parts(id: &str, w: f64, d: f64, h: f64) -> Parts {
    fitted_parts(id, w, d, h, None, None)
}

/// The same, with a hob and a sink so far from the left end, for the families that can have them.
pub fn fitted_parts(id: &str, w: f64, d: f64, h: f64, hob: Option<f64>, sink: Option<f64>) -> Parts {
    let Some(f) = family(id) else { return vec![bx(-w / 2.0, w / 2.0, 0.0, h, -d / 2.0, d / 2.0, OWN)] };
    let k = Words(f.words);
    let built = match f.build {
        "cabinet" => cabinet(&k, w, d, h),
        "worktop" => worktop(&k, w, d, h),
        "table" => table(&k, w, d, h),
        "chair" => chair(&k, w, d, h),
        "sofa" => sofa(&k, w, d, h),
        "bed" => bed(&k, w, d, h),
        "shelving" => shelving(&k, w, d, h),
        "desk" => desk(&k, w, d, h),
        "sanitary" => sanitary(&k, w, d, h),
        "appliance" => appliance(&k, w, d, h),
        "lamp" => lamp(&k, w, d, h),
        "electrical" => electrical(&k, w, d, h),
        "mechanical" => mechanical(&k, w, d, h),
        "column" => column(&k, w, d, h),
        "site" => site(&k, w, d, h),
        "plant" => plant(&k, w, d, h),
        "vehicle" => vehicle(&k, w, d, h),
        "equipment" => equipment(&k, w, d, h),
        "kit" => kit(f.words, w, d, h),
        "home" => home::home(&k, w, d, h),
        "machine" => machines::machine(&k, w, d, h),
        "kitchen" => kitchen::kitchen(&k, w, d, h),
        "fitted" => fitted::fitted(&k, w, d, h, hob, sink),
        "green" => green::green(&k, w, d, h),
        "leisure" => leisure::leisure(&k, w, d, h),
        "city" => city::city(&k, w, d, h),
        "baluster" => crate::solids::baluster(k.get("is").unwrap_or(""), 0.0, h, w / 2.0).into_iter().map(|form| (form, OWN)).collect(),
        "flat" => {
            // Lines on the floor, as wide as a pen would make them.
            let pen = 0.006_f64.max(w.max(d) * 0.003);
            outlines(id, w, d, h, None, None)
                .into_iter()
                .flat_map(|o| {
                    let n = o.len();
                    (0..n).map(move |i| (o[i], o[(i + 1) % n])).collect::<Vec<_>>()
                })
                .filter_map(|(a, b)| {
                    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
                    let (nx, nz) = (-(b[1] - a[1]) / l * pen, (b[0] - a[0]) / l * pen);
                    (l > 1e-6).then(|| (Form::Plan(vec![(a[0] - nx, a[1] - nz), (b[0] - nx, b[1] - nz), (b[0] + nx, b[1] + nz), (a[0] + nx, a[1] + nz)], 0.0, h), DARK))
                })
                .collect()
        }
        // As they were before the library: boxes, for what hangs at its height.
        _ => return crate::geometry::component_parts(id, w, d, h).into_iter().map(|p| bx(p.x - p.sx / 2.0, p.x + p.sx / 2.0, p.y - p.sy / 2.0, p.y + p.sy / 2.0, p.z - p.sz / 2.0, p.z + p.sz / 2.0, OWN)).collect(),
    };
    // Wall and ceiling pieces of a cabinet stand at the height they are hung at.
    let up = if ["cabinet", "kit", "home", "machine", "kitchen", "fitted", "green", "leisure", "city"].contains(&f.build) { k.mm("at", 0.0) } else { 0.0 };
    let mut built = if up > 0.0 { placed(built, 0, 0.0, up, 0.0) } else { built };
    // Some come with another inside: a stall with its toilet, against the back.
    if let Some(with) = k.get("with").and_then(family) {
        built.extend(placed(parts(with.id, with.width, with.depth, with.height), 0, 0.0, 0.0, -d / 2.0 + with.depth / 2.0 + 0.02));
    }
    built
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_word_of_every_kit_and_every_reference_is_understood() {
        for f in FAMILIES.iter() {
            if f.build == "kit" {
                for word in f.words.split(' ').filter(|w| !w.contains('=')) {
                    assert!(!kit(word, f.width, f.depth, f.height).is_empty(), "{}: {word}", f.name);
                }
            }
            for key in ["of", "with"] {
                if let Some(id) = Words(f.words).get(key) {
                    assert!(family(id).is_some(), "{}: {id}", f.name);
                }
            }
            assert!(!outlines(f.id, f.width, f.depth, f.height, None, None).is_empty() || f.build == "kit" || f.build == "", "{} draws nothing in plan", f.name);
        }
    }

    #[test]
    fn every_family_is_built_within_reach_of_its_size() {
        let ids: HashSet<&str> = FAMILIES.iter().map(|f| f.id).collect();
        assert_eq!(ids.len(), FAMILIES.len(), "no id twice");
        let materials: HashSet<String> = crate::library::default_materials().into_iter().map(|m| m.id).collect();
        for f in FAMILIES.iter() {
            assert!(materials.contains(f.material_id), "{}: {}", f.id, f.material_id);
            for g in [1.0, 0.7, 1.5] {
                let (w, d, h) = (f.width * g, f.depth * g, f.height * g);
                let made = parts(f.id, w, d, h);
                assert!(!made.is_empty(), "{} is nothing", f.id);
                // In plan it keeps to its size, give or take a handle or an arm; nothing is not a number.
                let over = 0.35 + 0.15 * w.max(d);
                for (form, _) in &made {
                    let points: Vec<[f64; 3]> = match form {
                        Form::Box([a, b, c, e, g, i]) => vec![[*a, *c, *g], [*b, *e, *i]],
                        Form::Side(o, z0, z1) => o.iter().flat_map(|p| [[p.0, p.1, *z0], [p.0, p.1, *z1]]).collect(),
                        Form::Plan(o, y0, y1) => o.iter().flat_map(|p| [[p.0, *y0, p.1], [p.0, *y1, p.1]]).collect(),
                        Form::Bar(a, b, r, s) => vec![[a[0] - r, a[1], a[2]], [b[0] + s, b[1], b[2]]],
                        Form::Ball(m, r) => vec![[m[0] - r[0], m[1], m[2]], [m[0] + r[0], m[1], m[2] + r[2]]],
                    };
                    for p in points {
                        assert!(p.iter().all(|v| v.is_finite()) && p[0].abs() <= w / 2.0 + over && p[2].abs() <= d / 2.0 + over, "{} at {g}: {p:?} in {w} by {d}", f.id);
                    }
                }
            }
        }
    }
}
