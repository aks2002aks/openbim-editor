//! The door and window families and what fills an opening: a frame, leaves or sashes, panels, glass, bars, trim.
//!
//! The names follow Autodesk's published index of its Revit library; every one is built here from a few words.
//! Families whose opening is not a rectangle (arched, round, bay) are not among them: a wall is cut square.

use crate::model::OpeningType;
use crate::solids::{Form, Look, DARK, GLASS, METAL};
use std::sync::LazyLock;

/// A family with the type it starts as.
pub struct OpeningFamily {
    pub kind: &'static str,
    pub name: &'static str,
    pub size: (f64, f64, f64),
    /// How the plan draws it: leaves, and "swing", "sliding", "fixed" or "void".
    pub leaves: u8,
    pub style: &'static str,
    words: &'static str,
}

/// kind | name | width | height | sill | leaves | plan style | how it is built
const LIST: &str = "\
door|Single-Flush|900|2100|0|1|swing|flush
door|Single-Flush Vision|900|2100|0|1|swing|flush vision
door|Single-Flush-Dbl Acting|900|2100|0|1|swing|flush push
door|Single-Glass 1|900|2100|0|1|swing|glass
door|Single-Glass 2|900|2100|0|1|swing|glass cols=2 rows=5
door|Single-Glass 3|900|2100|0|1|swing|half
door|Single-Panel 1|900|2100|0|1|swing|panels=1x1
door|Single-Panel 2|900|2100|0|1|swing|panels=1x2
door|Single-Panel 3|900|2100|0|1|swing|panels=2x2
door|Single-Panel 4|900|2100|0|1|swing|panels=2x3
door|Single-Multi_Panel|900|2100|0|1|swing|panels=2x4
door|Single-Louver|900|2100|0|1|swing|louver
door|Single-Pocket|900|2100|0|1|sliding|flush pocket
door|Single-Raised Panel with Sidelights|1500|2100|0|1|swing|panels=2x3 side
door|Single-Cold Room|1200|2100|0|1|swing|flush thick
door|Double-Flush|1800|2100|0|2|swing|flush
door|Double-Flush-Dbl Acting|1800|2100|0|2|swing|flush push
door|Double-Uneven|1350|2100|0|2|swing|flush uneven
door|Double-Glass 1|1800|2100|0|2|swing|glass
door|Double-Glass 2|1800|2100|0|2|swing|glass cols=2 rows=5
door|Triple-Glass 1|2700|2100|0|3|swing|glass
door|Double-Panel 1|1800|2100|0|2|swing|panels=1x1
door|Double-Panel 2|1800|2100|0|2|swing|panels=1x2
door|Double-Pocket|1800|2100|0|2|sliding|flush pocket
door|Double-Raised Panel with Sidelights|2700|2100|0|2|swing|panels=2x3 side
door|Curtain Wall Sgl Glass|900|2400|0|1|swing|glass metal
door|Curtain Wall Dbl Glass|1800|2400|0|2|swing|glass metal
door|Curtain Wall-Store Front-Dbl|1800|2400|0|2|swing|glass metal
door|Bifold-2 Panel|900|2100|0|2|sliding|panels=1x2 fold
door|Bifold-4 Panel|1800|2100|0|4|sliding|panels=1x2 fold
door|Sliding-2 panel|1800|2100|0|2|sliding|glass slide
door|Sliding-4 Panel 1|3600|2100|0|4|sliding|glass slide
door|Sliding-Closet|1800|2100|0|2|sliding|flush slide
door|Sliding-Fixed-Panel 1|1800|2100|0|2|sliding|glass slide
door|Partition-Folding|3000|2400|0|8|sliding|flush fold
door|Overhead-Sectional|2700|2100|0|1|sliding|sections=4x4
door|Overhead-Sectional-Flush|2700|2100|0|1|sliding|sections=1x4
door|Overhead-Rolling|2700|2400|0|1|sliding|slats
door|Rolling Grille-Upward Acting|3000|2400|0|1|sliding|grille
door|Revolving|2100|2300|0|1|sliding|revolving
door|Elevator Door-Center|1070|2100|0|2|sliding|flush slide metal
door|Elevator Door-Side|1070|2100|0|2|sliding|flush slide metal
door|Opening-Cased|1000|2100|0|1|void|cased
door|Opening - Square|1000|2100|0|1|void|
window|Fixed|900|1200|900|1|fixed|
window|Fixed 4x7 Grid|1200|2100|300|1|fixed|cols=4 rows=7
window|Fixed Multipane1|1200|1200|900|1|fixed|cols=2 rows=2
window|Fixed Multipane2|1200|1200|900|1|fixed|cols=3 rows=2
window|Fixed Multipane3|1200|1500|800|1|fixed|cols=3 rows=3
window|Fixed Triple|2400|1200|900|3|fixed|
window|Awning|900|600|1500|1|swing|sash
window|Awning-Double|900|1200|900|1|swing|sash stack=2
window|Awning-Triple|900|1500|900|1|swing|sash stack=3
window|Awning-Combo1|900|1500|600|1|swing|sash stack=2
window|Basement-Awning|800|400|1800|1|swing|sash
window|Basement-Hopper|800|400|1800|1|swing|sash
window|Casement|600|1200|900|1|swing|sash
window|Casement Double|1200|1200|900|2|swing|sash
window|Casement-Triple|1800|1200|900|3|swing|sash
window|Casement-Quad|2400|1200|900|4|swing|sash
window|Casement-1x2 with Trim|600|1200|900|1|swing|sash rows=2 trim
window|Casement-2x2 with Trim|600|1200|900|1|swing|sash cols=2 rows=2 trim
window|Casement-2x3 with Trim|600|1500|800|1|swing|sash cols=2 rows=3 trim
window|Casement-3x3|900|1500|800|1|swing|sash cols=3 rows=3
window|Casement Dbl with Trim|1200|1200|900|2|swing|sash trim
window|Double Hung|900|1500|800|1|fixed|hung
window|Double Hung with Trim|900|1500|800|1|fixed|hung trim
window|Double Hung-Double|1800|1500|800|2|fixed|hung
window|Double Hung-Triple|2700|1500|800|3|fixed|hung
window|Gliding|1500|1200|900|2|sliding|sash slide
window|Gliding 2x2|1500|1200|900|2|sliding|sash slide cols=2 rows=2
window|Gliding 2x3|1500|1500|800|2|sliding|sash slide cols=2 rows=3
window|Gliding 3x3|1800|1500|800|2|sliding|sash slide cols=3 rows=3
window|Gliding 3x4|1800|1800|600|2|sliding|sash slide cols=3 rows=4
window|Picture-Side Casements|2400|1500|800|3|swing|sash picture
window|Picture-Side Double Hungs|2400|1500|800|3|fixed|hung picture
window|Louvers with Trim|600|900|1200|1|fixed|louver trim
window|Fixed with Trim|900|1200|900|1|fixed|trim
window|Opening|1000|1000|1000|1|void|
window|Opening with Trim|1000|1000|1000|1|void|cased";

pub static FAMILIES: LazyLock<Vec<OpeningFamily>> = LazyLock::new(|| {
    LIST.lines()
        .map(|l| {
            let f: Vec<&'static str> = l.split('|').collect();
            let mm = |i: usize| f[i].parse::<f64>().unwrap_or(0.0) / 1000.0;
            OpeningFamily { kind: f[0], name: f[1], size: (mm(2), mm(3), mm(4)), leaves: f[5].parse().unwrap_or(1), style: f[6], words: f[7] }
        })
        .collect()
});

/// The families as types ready to be put in a project.
pub fn library() -> Vec<OpeningType> {
    FAMILIES
        .iter()
        .map(|f| OpeningType {
            id: format!("{}-{}", f.kind, f.name.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-")),
            kind: f.kind.into(),
            name: format!("{} {:.0} × {:.0}", f.name, f.size.0 * 1000.0, f.size.1 * 1000.0),
            width: f.size.0,
            height: f.size.1,
            sill: f.size.2,
            leaves: f.leaves,
            style: f.style.into(),
            family: Some(f.name.into()),
        })
        .collect()
}

const FRAME: Look = Look::Paint(0xe6e2d8, 0.0);
const RIM: f64 = 0.05;

fn bx(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, look: Look) -> (Form, Look) {
    (Form::Box([x0, x1, y0, y1, z0, z1]), look)
}

/// What fills an opening `w` wide and `h` high in a wall reaching `half` to each side of z = 0. The door's own
/// material is `Look::Own`; `turned` puts its handles on the other side.
pub fn fill(ty: Option<&OpeningType>, kind: &str, w: f64, h: f64, half: f64, turned: bool) -> Vec<(Form, Look)> {
    let door = kind == "door";
    let style = ty.map_or("", |t| t.style.as_str());
    let named = ty.and_then(|t| t.family.as_deref()).and_then(|n| FAMILIES.iter().find(|f| f.kind == kind && f.name == n));
    // A type made before there were families is the plain one of its style.
    let words = named.map_or(
        match (door, style) {
            (_, "void") => "",
            (true, "sliding") => "glass slide",
            (true, _) => "flush",
            (false, "sliding") => "sash slide",
            (false, "swing") => "sash",
            _ => "",
        },
        |f| f.words,
    );
    let has = |k: &str| words.split(' ').any(|x| x == k);
    let value = |k: &str| words.split(' ').find_map(|x| x.strip_prefix(k)?.strip_prefix('='));
    let count = |k: &str, o: usize| value(k).and_then(|v| v.parse().ok()).unwrap_or(o);
    let pair = |k: &str| value(k).and_then(|v| v.split_once('x')).and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
    let mut out = vec![];
    // In a curtain wall, thin as it is, the mullions are the trim.
    let casing = half > 0.04 && (has("trim") || has("cased") || (door && style != "void" && !has("metal") && !has("slats") && !has("grille") && !has("revolving")));
    if casing {
        // The trim round it, on both faces of the wall.
        let t = 0.075;
        for (z0, z1) in [(-half - 0.02, -half), (half, half + 0.02)] {
            out.push(bx(-t, 0.0, if door { 0.0 } else { -t }, h + t, z0, z1, FRAME));
            out.push(bx(w, w + t, if door { 0.0 } else { -t }, h + t, z0, z1, FRAME));
            out.push(bx(0.0, w, h, h + t, z0, z1, FRAME));
            if !door {
                out.push(bx(0.0, w, -t, 0.0, z0, z1, FRAME));
            }
        }
    }
    if style == "void" {
        if has("cased") {
            out.extend([bx(0.0, 0.02, 0.0, h, -half, half, FRAME), bx(w - 0.02, w, 0.0, h, -half, half, FRAME), bx(0.02, w - 0.02, h - 0.02, h, -half, half, FRAME)]);
        }
        return out;
    }
    let bar = if has("metal") { METAL } else { FRAME };
    if has("revolving") {
        // Four wings round a post, in a drum of glass open to both sides.
        let r = w / 2.0;
        out.push((Form::Bar([r, 0.0, 0.0], [r, h, 0.0], 0.04, 0.04), METAL));
        for i in 0..4 {
            let t = std::f64::consts::FRAC_PI_4 + std::f64::consts::FRAC_PI_2 * i as f64;
            let (c, s) = (t.cos(), t.sin());
            let at = |u: f64, v: f64| (r + u * c - v * s, u * s + v * c);
            out.push((Form::Plan(vec![at(0.04, -0.005), at(r - 0.06, -0.005), at(r - 0.06, 0.005), at(0.04, 0.005)], 0.1, h - 0.1), GLASS));
            for (y0, y1) in [(0.0, 0.1), (h - 0.1, h)] {
                out.push((Form::Plan(vec![at(0.04, -0.02), at(r - 0.06, -0.02), at(r - 0.06, 0.02), at(0.04, 0.02)], y0, y1), METAL));
            }
        }
        let arc = |a: f64| (r + r * a.cos(), r * a.sin());
        let inner = |a: f64| (r + (r - 0.02) * a.cos(), (r - 0.02) * a.sin());
        for from in [-0.7, std::f64::consts::PI - 0.7] {
            for i in 0..8 {
                let (a, b) = (from + 1.4 * i as f64 / 8.0, from + 1.4 * (i + 1) as f64 / 8.0);
                out.push((Form::Plan(vec![inner(a), arc(a), arc(b), inner(b)], 0.0, h), GLASS));
            }
        }
        out.push((Form::Plan((0..24).map(|i| arc(std::f64::consts::TAU * i as f64 / 24.0)).collect(), h, h + 0.1), METAL));
        return out;
    }
    // The frame within the wall. Those that go up or slide past have none to speak of.
    let deep = half.min(0.06);
    let jamb = if door { 0.03 } else { RIM };
    let foot = if door { 0.0 } else { jamb };
    out.extend([bx(0.0, jamb, 0.0, h, -deep, deep, bar), bx(w - jamb, w, 0.0, h, -deep, deep, bar), bx(jamb, w - jamb, h - jamb, h, -deep, deep, bar)]);
    if !door {
        out.push(bx(jamb, w - jamb, 0.0, jamb, -deep, deep, bar));
        // The sill, standing out on the outside.
        out.push(bx(-0.03, w + 0.03, -0.03, 0.0, -half - 0.04, -deep, FRAME));
    }
    let (mut x0, mut x1, y0, y1) = (jamb, w - jamb, foot, h - jamb);
    if has("side") {
        // A light at each side of the door.
        let s = (w * 0.18).min(0.35);
        for a in [x0, x1 - s] {
            glazed(&mut out, a, a + s, y0, y1, 0.0, 0.04, 0.05, (1, 3), bar);
        }
        (x0, x1) = (x0 + s, x1 - s);
    }
    if let Some((cols, rows)) = pair("sections") {
        for r in 0..rows {
            let (p, q) = (y0 + (y1 - y0) * r as f64 / rows as f64 + 0.004, y0 + (y1 - y0) * (r + 1) as f64 / rows as f64 - 0.004);
            out.push(bx(x0, x1, p, q, -0.025, 0.025, Look::Own));
            if cols > 1 {
                raised(&mut out, x0, x1, p, q, 0.025, (cols, 1));
            }
        }
        return out;
    }
    if has("slats") || has("grille") {
        let step = if has("grille") { 0.15 } else { 0.08 };
        let n = ((y1 - y0) / step) as usize;
        for i in 0..n {
            let y = y0 + (y1 - y0) * i as f64 / n as f64;
            out.push(if has("grille") { (Form::Bar([x0, y + 0.05, 0.0], [x1, y + 0.05, 0.0], 0.008, 0.008), METAL) } else { bx(x0, x1, y + 0.004, y + (y1 - y0) / n as f64 - 0.004, -0.012, 0.012, METAL) });
        }
        if has("grille") {
            let m = ((x1 - x0) / 0.3).ceil() as usize;
            out.extend((1..m).map(|i| x0 + (x1 - x0) * i as f64 / m as f64).map(|x| (Form::Bar([x, y0, 0.0], [x, y1, 0.0], 0.005, 0.005), METAL)));
        }
        // Rolled up in its box over the opening.
        out.push(bx(0.0, w, h, h + 0.35, half, half + 0.35, METAL));
        return out;
    }
    let leaves = ty.map_or(1, |t| usize::from(t.leaves)).max(1);
    let t = if has("thick") { 0.1 } else if door { 0.045 } else { 0.04 };
    for i in 0..leaves {
        // Each leaf's share of the width; an uneven pair is two to one, a picture window is wide in the middle.
        let share = |i: usize| {
            if has("uneven") && leaves == 2 { [0.0, 2.0 / 3.0, 1.0][i] } else if has("picture") && leaves == 3 { [0.0, 0.25, 0.75, 1.0][i] } else { i as f64 / leaves as f64 }
        };
        let (mut a, mut b) = (x0 + (x1 - x0) * share(i), x0 + (x1 - x0) * share(i + 1));
        let mut z = 0.0;
        if has("slide") && leaves > 1 {
            // Past each other: every second one stands behind, overlapping.
            z = if i % 2 == 0 { -0.024 } else { 0.024 };
            if i % 2 == 0 { b += 0.025 } else { a -= 0.025 }
            (a, b) = (a.max(x0), b.min(x1));
        } else {
            (a, b) = (a + 0.002, b - 0.002);
        }
        if !door && !has("slide") && leaves > 1 && i > 0 {
            out.push(bx(a - 0.027, a + 0.023, y0, y1, -deep, deep, bar));
            a += 0.023;
        }
        let middle = has("picture") && i == 1;
        if door {
            let own = Look::Own;
            let grid = (count("cols", 1), count("rows", 1));
            if has("glass") {
                glazed(&mut out, a, b, y0 + 0.005, y1, z, t, if has("metal") { 0.06 } else { 0.1 }, grid, if has("metal") { METAL } else { own });
            } else if has("half") {
                // Glass above, a panel below.
                let mid = y0 + (y1 - y0) * 0.45;
                glazed(&mut out, a, b, mid, y1, z, t, 0.1, (2, 2), own);
                out.push(bx(a, b, y0 + 0.005, mid, z - t / 2.0, z + t / 2.0, own));
                raised(&mut out, a, b, y0 + 0.05, mid - 0.02, t / 2.0, (2, 1));
            } else if has("louver") {
                frame(&mut out, a, b, y0 + 0.005, y1, z, t, 0.1, own);
                louvers(&mut out, a + 0.1, b - 0.1, y0 + 0.105, y1 - 0.1, z, t, own);
            } else {
                if has("vision") {
                    // A narrow light beside the handle.
                    let (p, q) = (b - 0.27, b - 0.15);
                    let (r, s) = (y0 + (y1 - y0) * 0.5, y1 - 0.25);
                    out.extend([bx(a, p, y0 + 0.005, y1, z - t / 2.0, z + t / 2.0, own), bx(q, b, y0 + 0.005, y1, z - t / 2.0, z + t / 2.0, own), bx(p, q, y0 + 0.005, r, z - t / 2.0, z + t / 2.0, own), bx(p, q, s, y1, z - t / 2.0, z + t / 2.0, own), bx(p, q, r, s, z - 0.004, z + 0.004, GLASS)]);
                } else {
                    out.push(bx(a, b, y0 + 0.005, y1, z - t / 2.0, z + t / 2.0, own));
                }
                if let Some(g) = pair("panels") {
                    raised(&mut out, a, b, y0 + 0.08, y1 - 0.04, t / 2.0, g);
                }
            }
            if has("fold") && leaves > 2 && i % 2 == 1 {
                continue;
            }
            // A lever on both sides, a metre up; a plate to push where it swings both ways; a pull where it slides.
            let right = if leaves == 1 { !turned } else { i % 2 == 0 };
            let x = if right { b - 0.07 } else { a + 0.07 };
            let y = y0 + 1.0_f64.min((y1 - y0) * 0.5);
            for s in [-1.0, 1.0] {
                let f = z + s * t / 2.0;
                if has("push") {
                    out.push(bx(x - 0.04, x + 0.04, y - 0.1, y + 0.2, f.min(f + s * 0.003), f.max(f + s * 0.003), METAL));
                } else if has("slide") || has("fold") || has("pocket") || has("metal") {
                    out.push((Form::Bar([x, y - 0.1, f + s * 0.012], [x, y + 0.1, f + s * 0.012], 0.007, 0.007), METAL));
                } else {
                    out.push((Form::Bar([x, y, f], [x, y, f + s * 0.05], 0.009, 0.009), METAL));
                    let to = if right { x - 0.11 } else { x + 0.11 };
                    out.push((Form::Bar([x, y, f + s * 0.05], [to, y, f + s * 0.05], 0.009, 0.009), METAL));
                    out.push((Form::Bar([x, y, f], [x, y, f + s * 0.006], 0.026, 0.026), METAL));
                }
            }
        } else if has("louver") {
            louvers(&mut out, a, b, y0, y1, z, 0.06, bar);
        } else if has("hung") && !middle {
            // Two sashes, the upper one outside the lower.
            let mid = (y0 + y1) / 2.0;
            glazed(&mut out, a, b, mid - 0.02, y1, -0.021, t, 0.04, (1, 1), bar);
            glazed(&mut out, a, b, y0, mid + 0.02, 0.021, t, 0.04, (1, 1), bar);
        } else {
            let stack = count("stack", 1);
            for r in 0..stack {
                let (p, q) = (y0 + (y1 - y0) * r as f64 / stack as f64, y0 + (y1 - y0) * (r + 1) as f64 / stack as f64);
                let grid = (count("cols", 1), count("rows", 1));
                if has("sash") && !middle {
                    glazed(&mut out, a, b, p, q, z, t, 0.045, grid, bar);
                    if !has("slide") {
                        out.push((Form::Bar([(a + b) / 2.0 - 0.04, p + 0.02, t / 2.0 + 0.015], [(a + b) / 2.0 + 0.04, p + 0.02, t / 2.0 + 0.015], 0.006, 0.006), DARK));
                    }
                } else {
                    glazed(&mut out, a, b, p, q, z, 0.03, 0.0, grid, bar);
                }
            }
        }
    }
    out
}

/// Four rails round a hole.
#[allow(clippy::too_many_arguments)]
fn frame(out: &mut Vec<(Form, Look)>, a: f64, b: f64, y0: f64, y1: f64, z: f64, t: f64, rim: f64, look: Look) {
    let (n, f) = (z - t / 2.0, z + t / 2.0);
    out.extend([bx(a, a + rim, y0, y1, n, f, look), bx(b - rim, b, y0, y1, n, f, look), bx(a + rim, b - rim, y0, y0 + rim, n, f, look), bx(a + rim, b - rim, y1 - rim, y1, n, f, look)]);
}

/// A sash or a glass leaf: a rim, the glass, and bars that part it.
#[allow(clippy::too_many_arguments)]
fn glazed(out: &mut Vec<(Form, Look)>, a: f64, b: f64, y0: f64, y1: f64, z: f64, t: f64, rim: f64, grid: (usize, usize), look: Look) {
    let rim = rim.min((b - a) * 0.3).min((y1 - y0) * 0.3);
    if rim > 0.0 {
        frame(out, a, b, y0, y1, z, t, rim, look);
    }
    let (p, q, r, s) = (a + rim, b - rim, y0 + rim, y1 - rim);
    out.push(bx(p, q, r, s, z - 0.006, z + 0.006, GLASS));
    let half = 0.0125;
    out.extend((1..grid.0).map(|i| p + (q - p) * i as f64 / grid.0 as f64).map(|x| bx(x - half, x + half, r, s, z - 0.015, z + 0.015, look)));
    out.extend((1..grid.1).map(|i| r + (s - r) * i as f64 / grid.1 as f64).map(|y| bx(p, q, y - half, y + half, z - 0.015, z + 0.015, look)));
}

/// Raised panels on both faces, so many across and up.
fn raised(out: &mut Vec<(Form, Look)>, a: f64, b: f64, y0: f64, y1: f64, face: f64, (cols, rows): (usize, usize)) {
    let gap = 0.09_f64.min((b - a) / cols as f64 * 0.25);
    let (sx, sy) = ((b - a - gap) / cols as f64, (y1 - y0 - gap * 0.6) / rows as f64);
    for c in 0..cols {
        for r in 0..rows {
            let (p, q) = (a + gap + sx * c as f64, y0 + gap * 0.6 + sy * r as f64);
            let (x1, y1) = (p + sx - gap, q + sy - gap * 0.6);
            for (z0, z1) in [(face, face + 0.008), (-face - 0.008, -face)] {
                if x1 - p > 0.02 && y1 - q > 0.02 {
                    out.push(bx(p, x1, q, y1, z0, z1, Look::Own));
                }
            }
        }
    }
}

/// Slats across, each leaning out.
#[allow(clippy::too_many_arguments)]
fn louvers(out: &mut Vec<(Form, Look)>, a: f64, b: f64, y0: f64, y1: f64, z: f64, t: f64, look: Look) {
    let n = ((y1 - y0) / 0.05).max(1.0) as usize;
    for i in 0..n {
        let y = y0 + (y1 - y0) * (i as f64 + 0.5) / n as f64;
        out.push(bx(a, b, y - 0.004, y + 0.012, z - t * 0.45, z, look));
        out.push(bx(a, b, y - 0.016, y, z, z + t * 0.45, look));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_family_fills_its_opening_and_stays_by_it() {
        let types = library();
        let mut ids: Vec<&str> = types.iter().map(|t| t.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), types.len());
        for t in &types {
            for g in [1.0, 0.6, 1.6] {
                let (w, h) = (t.width * g, t.height * g);
                let made = fill(Some(t), &t.kind, w, h, 0.1, false);
                assert!(!made.is_empty() || t.style == "void", "{}", t.name);
                for (form, _) in &made {
                    if let Form::Box([x0, x1, y0, y1, z0, z1]) = form {
                        assert!(x1 > x0 && y1 > y0 && z1 > z0, "{} at {g}: {form:?}", t.name);
                        assert!(*x0 >= -0.08 && *x1 <= w + 0.08 && *y0 >= -0.08 && *y1 <= h + 0.36, "{} at {g}: {form:?}", t.name);
                    }
                }
            }
        }
        // One made before there were families still gets a leaf, a frame and handles.
        assert!(fill(None, "door", 0.9, 2.1, 0.1, false).iter().any(|p| p.1 == Look::Own));
        assert!(fill(None, "window", 0.9, 1.2, 0.1, false).iter().any(|p| p.1 == GLASS));
    }
}
