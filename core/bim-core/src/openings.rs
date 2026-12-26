//! The door and window families and what fills an opening: a frame, leaves or sashes, panels, glass, bars, trim.
//!
//! The names follow Autodesk's published index of its Revit library; every one is built here from a few words.
//! An opening that is not a rectangle (arched, round, eight-sided) is cut into the wall to its own outline.

use crate::geometry::offset_polygon;
use crate::model::{OpeningType, Point};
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
door|Double-Glass 1-Dbl Acting|1800|2100|0|2|swing|glass push
door|Double-Glass 2-Dbl Acting|1800|2100|0|2|swing|glass cols=2 rows=5 push
door|Double-Panel 1-Dbl Acting|1800|2100|0|2|swing|panels=1x1 push
door|Double-Panel 2-Dbl Acting|1800|2100|0|2|swing|panels=1x2 push
door|Single-Glass 1-Dbl Acting|900|2100|0|1|swing|glass push
door|Single-Glass 2-Dbl Acting|900|2100|0|1|swing|glass cols=2 rows=5 push
door|Single-Panel 1-Dbl Acting|900|2100|0|1|swing|panels=1x1 push
door|Single-Panel 2-Dbl Acting|900|2100|0|1|swing|panels=1x2 push
door|Single-Panel 3-Dbl Acting|900|2100|0|1|swing|panels=2x2 push
door|Bifold-2 Panel_no trim|900|2100|0|2|sliding|panels=1x2 fold bare
door|Bifold-4 Panel_no trim|1800|2100|0|4|sliding|panels=1x2 fold bare
door|Double-Flush-Dbl Acting_no trim|1800|2100|0|2|swing|flush push bare
door|Double-Flush_no trim|1800|2100|0|2|swing|flush bare
door|Double-Glass 1_no trim|1800|2100|0|2|swing|glass bare
door|Double-Panel 1_no trim|1800|2100|0|2|swing|panels=1x1 bare
door|Double-Panel 2_no trim|1800|2100|0|2|swing|panels=1x2 bare
door|Double-Uneven_no trim|1350|2100|0|2|swing|flush uneven bare
door|Single-Cold Room_no trim|1200|2100|0|1|swing|flush thick bare
door|Single-Decorative 2_no trim|900|2100|0|1|swing|decor bare
door|Single-Flush Vision_no trim|900|2100|0|1|swing|flush vision bare
door|Single-Flush-Dbl Acting_no trim|900|2100|0|1|swing|flush push bare
door|Single-Flush_no trim|900|2100|0|1|swing|flush bare
door|Single-Glass 1_no trim|900|2100|0|1|swing|glass bare
door|Single-Glass 2_no trim|900|2100|0|1|swing|glass cols=2 rows=5 bare
door|Single-Glass 3_no trim|900|2100|0|1|swing|half bare
door|Single-Panel 1_no trim|900|2100|0|1|swing|panels=1x1 bare
door|Single-Panel 2_no trim|900|2100|0|1|swing|panels=1x2 bare
door|Single-Panel 3_no trim|900|2100|0|1|swing|panels=2x2 bare
door|Single-Panel 4_no trim|900|2100|0|1|swing|panels=2x3 bare
door|Sliding-2 panel_no trim|1800|2100|0|2|sliding|glass slide bare
door|Opening - Square-Cased|1000|2100|0|1|void|cased
door|Opening-Cased2|1500|2100|0|1|void|cased
door|Opening-Arched|1200|2400|0|1|void|cased shape=arch
door|Opening-Arched2|1500|2300|0|1|void|cased shape=segment
door|Opening-Arched3|1200|2400|0|1|void|shape=arch
door|Opening-Elliptical Arch|1800|2400|0|1|void|cased shape=ellipticalarch
door|Sidelights 1|350|2100|0|1|fixed|fixedglass rows=3
door|Sidelights 2|350|2100|0|1|fixed|fixedglass rows=5
door|Single-2 Panel-Round Top|900|2300|0|1|swing|shape=arch leaf
door|Single-Decorative 2|900|2100|0|1|swing|decor
door|Single-Entry 2|1500|2100|0|1|swing|half side
door|Single-Entry 3|1500|2100|0|1|swing|decor side
door|Single-Entry 4|1200|2100|0|1|swing|panels=2x4 oneside
door|Single-Fixed-Glass 1|900|2100|0|1|fixed|fixedglass
door|Single-Fixed-Glass 2|900|2100|0|1|fixed|fixedglass cols=2 rows=5
door|Single-Flush Vision w HM Frame|900|2100|0|1|swing|flush vision metal
door|Single-Flush-Adjustable Swing|900|2100|0|1|swing|flush
door|Sliding-2 Panel 2|1800|2100|0|2|sliding|glass slide cols=2 rows=5
door|Sliding-4 Panel 2|3600|2100|0|4|sliding|glass slide cols=2 rows=5
door|Sliding-Fixed-Panel 2|1800|2100|0|2|sliding|glass slide cols=2 rows=5
door|Triple-Glass 2|2700|2100|0|3|swing|glass cols=2 rows=5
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
window|Opening with Trim|1000|1000|1000|1|void|cased
window|Archtop with Trim|900|1500|800|1|fixed|shape=segment trim
window|Fixed Archtop|900|1500|800|1|fixed|shape=segment
window|Fixed Round Top|900|1500|800|1|fixed|shape=arch
window|Fixed Round Top-Ornate|900|1500|800|1|fixed|shape=arch rays=5
window|Fixed Round Top2|900|1500|800|1|fixed|shape=arch cols=2 rows=3
window|Comb Round Top|900|1800|600|1|fixed|shape=arch transom
window|Combination Rtp with Trim|1800|1800|600|1|fixed|shape=ellipticalarch transom cols=3 trim
window|Fixed w Complex Opening|1500|1500|800|1|fixed|shape=house cols=2
window|Round with Trim|900|900|1200|1|fixed|shape=round trim
window|Oval|600|900|1200|1|fixed|shape=round
window|Ellipse with Trim|1200|700|1300|1|fixed|shape=round trim
window|Octagon with Trim|900|900|1200|1|fixed|shape=octagon trim
window|Diamond with Trim|900|900|1200|1|fixed|shape=diamond trim
window|Half-Round with Trim|1200|600|1800|1|fixed|shape=half trim
window|Quarter Round Top|600|600|1800|1|fixed|shape=quarter
window|Quarter Round Top w Trim|600|600|1800|1|fixed|shape=quarter trim
window|Quarter Round Top-Double|1200|600|1800|1|fixed|shape=half cols=2
window|Quarter Round Top-Double w Trim|1200|600|1800|1|fixed|shape=half cols=2 trim
window|Bay-30 Deg|2400|1500|600|3|fixed|bay=30
window|Bay-45 Deg|2400|1500|600|3|fixed|bay=45
window|Bay-45 Deg-Complex|2700|1800|450|3|fixed|bay=45 cols=2 rows=3
window|Box Bay|1800|1500|600|3|fixed|bay=90
window|Fixed-Corner|1200|1200|900|1|fixed|corner
window|Wall Niche|600|900|900|1|fixed|niche
window|Awning with Trim|900|600|1500|1|swing|sash trim
window|Awning-Combo1 w Trim|900|1500|600|1|swing|sash stack=2 trim
window|Awning-Triple w Trim|900|1500|900|1|swing|sash stack=3 trim
window|Curtain Wall Awning|1200|900|900|1|swing|sash metal
window|Casement with Trim|600|1200|900|1|swing|sash trim
window|Casement-Triple w Trim|1800|1200|900|3|swing|sash trim
window|Casement-Quad w Trim|2400|1200|900|4|swing|sash trim
window|Casement 3x3 with Trim|900|1500|800|1|swing|sash cols=3 rows=3 trim
window|Casement w Mullions-Number|1200|1500|800|2|swing|sash cols=2 rows=4
window|Casement w Mullions-Size|1200|1500|800|2|swing|sash cols=3 rows=5
window|Double Hung-Double w Trim|1800|1500|800|2|fixed|hung trim
window|Double Hung-Triple w Trim|2700|1500|800|3|fixed|hung trim
window|Double Hung-Double_no_extension_jamb|1800|1500|800|2|fixed|hung
window|Double Hung-Stone Lintel|900|1500|800|1|fixed|hung lintel
window|Gliding 2x4|1500|1800|600|2|sliding|sash slide cols=2 rows=4
window|Gliding 2x5|1500|2100|300|2|sliding|sash slide cols=2 rows=5
window|Gliding 3x5|1800|2100|300|2|sliding|sash slide cols=3 rows=5
window|Slider with Trim|1500|1200|900|2|sliding|sash slide trim
window|Transom with Trim|1200|400|2150|1|fixed|trim
window|Picture-Side Casements w Trim|2400|1500|800|3|swing|sash picture trim
window|Picture-Side Double Hungs w Trim|2400|1500|800|3|fixed|hung picture trim
window|Instance - Fixed|900|1200|900|1|fixed|
window|Instance - Opening|1000|1000|1000|1|void|";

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

/// The words a type is built by.
fn words_of(ty: Option<&OpeningType>, kind: &str) -> &'static str {
    let named = ty.and_then(|t| t.family.as_deref()).and_then(|n| FAMILIES.iter().find(|f| f.kind == kind && f.name == n));
    // A type made before there were families is the plain one of its style.
    named.map_or(
        match (kind == "door", ty.map_or("", |t| t.style.as_str())) {
            (_, "void") => "",
            (true, "sliding") => "glass slide",
            (true, _) => "flush",
            (false, "sliding") => "sash slide",
            (false, "swing") => "sash",
            _ => "",
        },
        |f| f.words,
    )
}

/// Whether a window turns the corner at the end of its wall, so that the wall it meets is opened too.
pub fn turns_corner(ty: Option<&OpeningType>, kind: &str) -> bool {
    words_of(ty, kind).split(' ').any(|w| w == "corner")
}

/// The outline of an opening that is not a rectangle, within its width and height, running counter-clockwise from
/// the bottom. None for a rectangle.
pub fn outline(ty: Option<&OpeningType>, kind: &str, w: f64, h: f64) -> Option<Vec<(f64, f64)>> {
    let shape = words_of(ty, kind).split(' ').find_map(|x| x.strip_prefix("shape="))?;
    let turn = std::f64::consts::TAU;
    // From one angle to another round an ellipse.
    let arc = |cx: f64, cy: f64, rx: f64, ry: f64, from: f64, to: f64, n: usize| (0..=n).map(move |i| from + (to - from) * i as f64 / n as f64).map(move |t| (cx + rx * t.cos(), cy + ry * t.sin())).collect::<Vec<_>>();
    // Straight sides up to `spring`, and over them half an ellipse.
    let arched = |rise: f64| {
        let spring = h - rise;
        let mut o = if spring > 1e-6 { vec![(0.0, 0.0), (w, 0.0)] } else { vec![] };
        o.extend(arc(w / 2.0, spring.max(0.0), w / 2.0, rise, 0.0, turn / 2.0, 20));
        o
    };
    Some(match shape {
        "arch" => arched((w / 2.0).min(h * 0.8)),
        "ellipticalarch" => arched((w * 0.3).min(h * 0.6)),
        "segment" => {
            // Part of a circle, meeting the sides at a corner.
            let rise = (w * 0.16).min(h * 0.4);
            let r = (w * w / 4.0 + rise * rise) / (2.0 * rise);
            let half = (w / 2.0 / r).asin();
            let mut o = vec![(0.0, 0.0), (w, 0.0)];
            o.extend(arc(w / 2.0, h - r, r, r, turn / 4.0 - half, turn / 4.0 + half, 14));
            o
        }
        "half" => arc(w / 2.0, 0.0, w / 2.0, h, 0.0, turn / 2.0, 24),
        "quarter" => {
            let mut o = vec![(0.0, 0.0)];
            o.extend(arc(0.0, 0.0, w, h, 0.0, turn / 4.0, 14));
            o
        }
        "octagon" => {
            let (a, b) = (w * 0.2929, h * 0.2929);
            vec![(a, 0.0), (w - a, 0.0), (w, b), (w, h - b), (w - a, h), (a, h), (0.0, h - b), (0.0, b)]
        }
        "diamond" => vec![(w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h), (0.0, h / 2.0)],
        "house" => vec![(0.0, 0.0), (w, 0.0), (w, h * 0.7), (w / 2.0, h), (0.0, h * 0.7)],
        _ => {
            let mut o = arc(w / 2.0, h / 2.0, w / 2.0, h / 2.0, -turn / 4.0, turn * 0.75, 32);
            o.pop();
            o
        }
    })
}

/// How low and how high an outline reaches at a place across it. It has no hollows.
fn reach(outline: &[(f64, f64)], x: f64) -> (f64, f64) {
    let n = outline.len();
    let mut out = (f64::MAX, f64::MIN);
    for i in 0..n {
        let (p, q) = (outline[i], outline[(i + 1) % n]);
        if x < p.0.min(q.0) - 1e-9 || x > p.0.max(q.0) + 1e-9 {
            continue;
        }
        let ys = if (q.0 - p.0).abs() < 1e-9 { [p.1, q.1] } else { [p.1 + (q.1 - p.1) * (x - p.0) / (q.0 - p.0); 2] };
        out = (out.0.min(ys[0]).min(ys[1]), out.1.max(ys[0]).max(ys[1]));
    }
    out
}

/// The wall left standing between a shaped opening and the rectangle round it, as outlines.
pub fn spandrels(outline: &[(f64, f64)], h: f64) -> Vec<Vec<(f64, f64)>> {
    let mut xs: Vec<f64> = outline.iter().map(|p| p.0).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let mut out = vec![];
    for (top, edge) in [(true, h), (false, 0.0)] {
        // One piece for each stretch that stands clear of the rectangle's edge.
        let mut run: Vec<(f64, f64)> = vec![];
        let close = |run: &mut Vec<(f64, f64)>, out: &mut Vec<Vec<(f64, f64)>>| {
            if run.len() >= 2 {
                let mut piece = run.clone();
                let (first, last) = (run[0], run[run.len() - 1]);
                if (last.1 - edge).abs() > 1e-7 {
                    piece.push((last.0, edge));
                }
                if (first.1 - edge).abs() > 1e-7 {
                    piece.push((first.0, edge));
                }
                if piece.len() > 2 {
                    out.push(piece);
                }
            }
            run.clear();
        };
        for x in &xs {
            let (low, high) = reach(outline, *x);
            let y = if top { high } else { low };
            run.push((*x, y));
            if (y - edge).abs() < 1e-7 {
                close(&mut run, &mut out);
                run.push((*x, y));
            }
        }
        close(&mut run, &mut out);
    }
    out
}

/// A band between an outline and the same moved in by `rim` (out, if it is negative), edge by edge.
#[allow(clippy::too_many_arguments)]
fn band(out: &mut Vec<(Form, Look)>, o: &[(f64, f64)], rim: f64, z0: f64, z1: f64, look: Look, open_foot: bool) -> Vec<(f64, f64)> {
    let points: Vec<Point> = o.iter().map(|p| Point::new(p.0, p.1)).collect();
    let mut inner: Vec<(f64, f64)> = offset_polygon(&points, -rim).iter().map(|p| (p.x, p.y)).collect();
    if open_foot {
        // A door's frame stands on the floor and has no foot.
        for (i, p) in inner.iter_mut().enumerate() {
            if o[i].1.abs() < 1e-6 {
                p.1 = 0.0;
            }
        }
    }
    let n = o.len();
    for i in 0..n {
        let j = (i + 1) % n;
        if open_foot && o[i].1.abs() < 1e-6 && o[j].1.abs() < 1e-6 {
            continue;
        }
        let quad = vec![o[i], o[j], inner[j], inner[i]];
        let area: f64 = (0..4).map(|k| quad[k].0 * quad[(k + 1) % 4].1 - quad[(k + 1) % 4].0 * quad[k].1).sum();
        if area.abs() > 1e-9 {
            out.push((Form::Side(quad, z0, z1), look));
        }
    }
    inner
}

/// What fills an opening `w` wide and `h` high in a wall reaching `half` to each side of z = 0. The door's own
/// material is `Look::Own`; `turned` puts its handles on the other side.
pub fn fill(ty: Option<&OpeningType>, kind: &str, w: f64, h: f64, half: f64, turned: bool) -> Vec<(Form, Look)> {
    let door = kind == "door";
    let style = ty.map_or("", |t| t.style.as_str());
    let words = words_of(ty, kind);
    let has = |k: &str| words.split(' ').any(|x| x == k);
    let value = |k: &str| words.split(' ').find_map(|x| x.strip_prefix(k)?.strip_prefix('='));
    let count = |k: &str, o: usize| value(k).and_then(|v| v.parse().ok()).unwrap_or(o);
    let pair = |k: &str| value(k).and_then(|v| v.split_once('x')).and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
    let mut out = vec![];
    // In a curtain wall, thin as it is, the mullions are the trim.
    let shaped = outline(ty, kind, w, h);
    if let Some(o) = &shaped {
        let cased = half > 0.04 && (has("trim") || has("cased") || (door && has("leaf")));
        if cased {
            for (z0, z1) in [(-half - 0.02, -half), (half, half + 0.02)] {
                band(&mut out, o, -0.075, z0, z1, FRAME, door);
            }
        }
        if style == "void" {
            if has("cased") {
                band(&mut out, o, 0.02, -half, half, FRAME, true);
            }
            return out;
        }
        let deep = half.min(0.06);
        let inner = band(&mut out, o, 0.05, -deep, deep, FRAME, door);
        if has("leaf") {
            // A door that follows the arch, with two raised panels, the upper one arched too.
            out.push((Form::Side(inner.clone(), -0.0225, 0.0225), Look::Own));
            let points: Vec<Point> = inner.iter().map(|p| Point::new(p.0, p.1)).collect();
            let field: Vec<(f64, f64)> = offset_polygon(&points, -0.1).iter().map(|p| (p.x, p.y.max(h * 0.48))).collect();
            let (a, b) = (0.05 + 0.1, w - 0.05 - 0.1);
            for (z0, z1) in [(0.0225, 0.0305), (-0.0305, -0.0225)] {
                let mut top = field.clone();
                top.dedup_by(|p, q| (p.0 - q.0).hypot(p.1 - q.1) < 1e-6);
                out.push((Form::Side(top, z0, z1), Look::Own));
                out.push(bx(a, b, 0.12, h * 0.42, z0, z1, Look::Own));
            }
            let x = if turned { 0.12 } else { w - 0.12 };
            for s in [-1.0, 1.0] {
                out.push((Form::Bar([x, 1.0, s * 0.0225], [x, 1.0, s * 0.07], 0.009, 0.009), METAL));
                out.push((Form::Bar([x, 1.0, s * 0.07], [if turned { x + 0.11 } else { x - 0.11 }, 1.0, s * 0.07], 0.009, 0.009), METAL));
            }
            return out;
        }
        out.push((Form::Side(inner.clone(), -0.006, 0.006), GLASS));
        let (x0, x1) = inner.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
        let (y0, y1) = inner.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
        let t = 0.0125;
        for i in 1..count("cols", 1) {
            let x = x0 + (x1 - x0) * i as f64 / count("cols", 1) as f64;
            let ((l0, h0), (l1, h1)) = (reach(&inner, x - t), reach(&inner, x + t));
            out.push(bx(x - t, x + t, l0.max(l1), h0.min(h1), -0.015, 0.015, FRAME));
        }
        // A bar across reaches as far as the outline does at its height.
        let across = |y: f64, thick: f64, out: &mut Vec<(Form, Look)>| {
            let steps = 60;
            let within: Vec<f64> = (0..=steps).map(|i| x0 + (x1 - x0) * i as f64 / steps as f64).filter(|x| { let (l, u) = reach(&inner, *x); l <= y - thick + 1e-6 && u >= y + thick - 1e-6 }).collect();
            if let (Some(a), Some(b)) = (within.first(), within.last()) {
                if b - a > 0.02 {
                    out.push(bx(*a, *b, y - thick, y + thick, -0.015, 0.015, FRAME));
                }
            }
        };
        for i in 1..count("rows", 1) {
            across(y0 + (y1 - y0) * i as f64 / count("rows", 1) as f64, t, &mut out);
        }
        if has("transom") {
            // The round part stands on a bar of its own over the light below.
            across(h - (w / 2.0).min(h * 0.4), 0.025, &mut out);
        }
        let rays = count("rays", 0);
        if rays > 0 {
            let r = w / 2.0 - 0.05;
            let c = [w / 2.0, h - w / 2.0, 0.0];
            across(c[1], t, &mut out);
            for i in 1..rays {
                let a = std::f64::consts::PI * i as f64 / rays as f64;
                out.push((Form::Bar(c, [c[0] + r * a.cos(), c[1] + r * a.sin(), 0.0], 0.01, 0.01), FRAME));
            }
            for i in 0..8 {
                let at = |i: usize| std::f64::consts::PI * i as f64 / 8.0;
                out.push((Form::Bar([c[0] + r * 0.4 * at(i).cos(), c[1] + r * 0.4 * at(i).sin(), 0.0], [c[0] + r * 0.4 * at(i + 1).cos(), c[1] + r * 0.4 * at(i + 1).sin(), 0.0], 0.01, 0.01), FRAME));
            }
        }
        return out;
    }
    if has("niche") {
        // Not a window at all: a recess with a back, open to the inside.
        out.push(bx(0.0, w, 0.0, h, -half, half * 0.2, FRAME));
        return out;
    }
    if let Some(angle) = value("bay").and_then(|v| v.parse::<f64>().ok()) {
        bay(&mut out, w, h, half, angle, (count("cols", 1), count("rows", 1)));
        return out;
    }
    if has("lintel") {
        out.push(bx(-0.15, w + 0.15, h, h + 0.2, -half - 0.01, -half, Look::Paint(0xb9b2a4, 0.0)));
    }
    let casing = half > 0.04 && !has("bare") && (has("trim") || has("cased") || (door && style != "void" && !has("metal") && !has("slats") && !has("grille") && !has("revolving")));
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
    if has("fixedglass") {
        glazed(&mut out, 0.0, w, 0.0, h, 0.0, half.min(0.06) * 2.0, 0.05, (count("cols", 1), count("rows", 1)), bar);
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
    if has("oneside") {
        let s = (w * 0.24).min(0.35);
        glazed(&mut out, x0, x0 + s, y0, y1, 0.0, 0.04, 0.05, (1, 3), bar);
        x0 += s;
    }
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
            } else if has("decor") {
                // An oval of glass in a solid door, over two panels.
                let (cx, cy) = ((a + b) / 2.0, y0 + (y1 - y0) * 0.66);
                let (rx, ry) = ((b - a) * 0.24, (y1 - y0) * 0.22);
                let (p, q, r, s) = (cx - rx, cx + rx, cy - ry, cy + ry);
                let (n, f) = (z - t / 2.0, z + t / 2.0);
                out.extend([bx(a, p, y0 + 0.005, y1, n, f, own), bx(q, b, y0 + 0.005, y1, n, f, own), bx(p, q, y0 + 0.005, r, n, f, own), bx(p, q, s, y1, n, f, own)]);
                let round: Vec<(f64, f64)> = (0..32).map(|i| std::f64::consts::TAU * f64::from(i) / 32.0 - std::f64::consts::FRAC_PI_2).map(|v| (rx + rx * v.cos(), ry + ry * v.sin())).collect();
                out.extend(spandrels(&round, 2.0 * ry).into_iter().map(|o| (Form::Side(o.into_iter().map(|v| (v.0 + p, v.1 + r)).collect(), n, f), own)));
                let round: Vec<(f64, f64)> = round.into_iter().map(|v| (v.0 + p, v.1 + r)).collect();
                let inner = band(&mut out, &round, 0.02, n - 0.006, f + 0.006, own, false);
                out.push((Form::Side(inner, z - 0.005, z + 0.005), GLASS));
                raised(&mut out, a, b, y0 + 0.06, r - 0.06, t / 2.0, (2, 1));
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

/// A bay: glass standing out from the outside of the wall on three sides, on a seat and under a head. `angle` is how
/// far its sides turn from the wall; at 90 it is a box.
fn bay(out: &mut Vec<(Form, Look)>, w: f64, h: f64, half: f64, angle: f64, grid: (usize, usize)) {
    let deep = 0.45_f64.min(w * 0.3);
    let run = if angle >= 89.0 { 0.0 } else { (deep / angle.to_radians().tan()).min(w * 0.35) };
    let face = -half;
    let plan = [(0.0, face), (run, face - deep), (w - run, face - deep), (w, face)];
    let slab = |out: f64| vec![(-out, half * 0.6), (-out, face), (run - out * 0.6, face - deep - out), (w - run + out * 0.6, face - deep - out), (w + out, face), (w + out, half * 0.6)];
    out.push((Form::Plan(slab(0.0), 0.0, 0.05), FRAME));
    out.push((Form::Plan(slab(0.0), h - 0.05, h), FRAME));
    out.push((Form::Plan(slab(0.05)[1..5].to_vec(), -0.03, 0.0), FRAME));
    out.push((Form::Plan(slab(0.05)[1..5].to_vec(), h, h + 0.06), FRAME));
    for (i, pair) in plan.windows(2).enumerate() {
        let ((ax, az), (bx_, bz)) = (pair[0], pair[1]);
        let l = (bx_ - ax).hypot(bz - az);
        let (dx, dz) = ((bx_ - ax) / l, (bz - az) / l);
        // A piece standing along the side, from one place on it to another and so thick.
        let along = |p: f64, q: f64, y0: f64, y1: f64, t: f64, look: Look| {
            let at = |u: f64, v: f64| (ax + dx * u - dz * v, az + dz * u + dx * v);
            (Form::Plan(vec![at(p, -t), at(q, -t), at(q, t), at(p, t)], y0, y1), look)
        };
        let n = if i == 1 { grid.0.max(2) } else { 1 };
        for k in 0..n {
            let (p, q) = (l * k as f64 / n as f64, l * (k + 1) as f64 / n as f64);
            let r = 0.05_f64.min((q - p) * 0.3);
            out.extend([along(p, p + r, 0.05, h - 0.05, 0.03, FRAME), along(q - r, q, 0.05, h - 0.05, 0.03, FRAME), along(p + r, q - r, 0.05, 0.1, 0.03, FRAME), along(p + r, q - r, h - 0.1, h - 0.05, 0.03, FRAME), along(p + r, q - r, 0.1, h - 0.1, 0.006, GLASS)]);
            out.extend((1..grid.1).map(|j| 0.1 + (h - 0.2) * j as f64 / grid.1 as f64).map(|y| along(p + r, q - r, y - 0.0125, y + 0.0125, 0.015, FRAME)));
        }
    }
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
    fn a_shaped_opening_and_the_wall_round_it_make_up_its_rectangle() {
        let area = |o: &[(f64, f64)]| (0..o.len()).map(|i| o[i].0 * o[(i + 1) % o.len()].1 - o[(i + 1) % o.len()].0 * o[i].1).sum::<f64>().abs() / 2.0;
        let mut shapes = 0;
        for t in library() {
            for (w, h) in [(t.width, t.height), (t.width * 1.4, t.height * 0.8)] {
                let Some(o) = outline(Some(&t), &t.kind, w, h) else { continue };
                shapes += 1;
                assert!(o.iter().all(|p| (-1e-9..=w + 1e-9).contains(&p.0) && (-1e-9..=h + 1e-9).contains(&p.1)), "{}", t.name);
                let left: f64 = spandrels(&o, h).iter().map(|s| area(s)).sum();
                assert!((area(&o) + left - w * h).abs() < 1e-6, "{}: {} and {left} of {}", t.name, area(&o), w * h);
            }
        }
        assert!(shapes > 30, "{shapes}");
        assert!(outline(None, "door", 1.0, 2.0).is_none());
    }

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
                        assert!(*x0 >= -0.16 && *x1 <= w + 0.16 && *y0 >= -0.08 && *y1 <= h + 0.36, "{} at {g}: {form:?}", t.name);
                    }
                }
            }
        }
        // One made before there were families still gets a leaf, a frame and handles.
        assert!(fill(None, "door", 0.9, 2.1, 0.1, false).iter().any(|p| p.1 == Look::Own));
        assert!(fill(None, "window", 0.9, 1.2, 0.1, false).iter().any(|p| p.1 == GLASS));
    }
}
