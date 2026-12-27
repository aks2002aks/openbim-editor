//! What stairs and railings are made of, piece by piece, as Revit builds them. The 3D view and the exports both
//! draw from this, so they show the same.
//!
//! The measures of the cast-in-place stair and of the railing "Glass Panel - Bottom Fill" were taken from a file
//! Revit exported: a run 150 thick measured square to its slope and a landing 300 thick; flat steel uprights
//! 50 by 12 every 800, glass 5 thick between them, and two rails 20 square, the upper at the railing's height.
//! The assembled stair has Revit's "50 mm Tread 10 mm Riser" between stringers 50 wide.

use crate::geometry::{stair_shape, StairBlock};
use crate::model::{Point, Stair};

/// A piece in its own axes: x along, y up, z across.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    /// From one corner to the other: x0, x1, y0, y1, z0, z1.
    Box([f64; 6]),
    /// An outline seen from the side (x, y), pushed across from z0 to z1.
    Side(Vec<(f64, f64)>, f64, f64),
    /// An outline seen from above (x, z), pushed up from y0 to y1.
    Plan(Vec<(f64, f64)>, f64, f64),
    /// A round bar between two points, with its radius at each.
    Bar([f64; 3], [f64; 3], f64, f64),
    /// An ellipsoid: its middle and its three radii.
    Ball([f64; 3], [f64; 3]),
}

/// How a piece is finished.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    /// In the element's own material.
    Own,
    /// In the element's second material, such as a kitchen's worktop; without one, in this colour.
    Second(u32),
    /// In a colour of its own, so clear (0 to 100).
    Paint(u32, f64),
}

pub const METAL: Look = Look::Paint(0xb8bcc0, 0.0);
pub const STEEL: Look = Look::Paint(0xececef, 0.0);
pub const GLASS: Look = Look::Paint(0x0080c0, 90.0);
pub const WOOD: Look = Look::Paint(0xb58a5a, 0.0);
pub const DARK: Look = Look::Paint(0x33373c, 0.0);
pub const WHITE: Look = Look::Paint(0xf2f2ef, 0.0);

#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// Where its axes stand in plan, which way x points, and how much x climbs for each metre.
    pub origin: Point,
    pub angle: f64,
    pub slope: f64,
    /// How high above the level its axes are.
    pub base: f64,
    pub form: Form,
    pub look: Look,
}

/// The stairs Revit offers, by the names of its system families.
pub const STAIR_KINDS: [(&str, &str); 3] = [("cast", "Cast-In-Place Stair"), ("precast", "Precast Stair"), ("assembled", "Assembled Stair")];
/// Revit's railing types.
pub const RAILING_KINDS: [(&str, &str); 5] = [
    ("guardrail-rect", "Guardrail - Rectangular"),
    ("guardrail-pipe", "Guardrail - Pipe"),
    ("handrail-rect", "Handrail - Rectangular"),
    ("handrail-pipe", "Handrail - Pipe"),
    ("glass", "Glass Panel - Bottom Fill"),
];

/// The balusters Revit's library has, each as the shape it is turned to: how far up it (0 to 100) and how thick there
/// (0 to 100 of its half width). Those marked square are square bars where they are given so.
pub const BALUSTERS: [(&str, &str); 11] = [
    ("square", "Baluster - Square"),
    ("round", "Baluster - Round"),
    ("colonial", "Baluster - Colonial"),
    ("custom1", "Baluster - Custom1"),
    ("custom2", "Baluster - Custom2"),
    ("custom3", "Baluster - Custom3"),
    ("custom4", "Baluster - Custom4"),
    ("scurve", "Baluster - SCurve"),
    ("post-round", "Post - Round"),
    ("newel", "Post - Newel"),
    ("post-ball", "Post - Square w Ball"),
];

/// One baluster about x = 0 and z = 0, from `y0` to `y1`, `r` being half its width.
pub fn baluster(kind: &str, y0: f64, y1: f64, r: f64) -> Vec<Form> {
    let h = y1 - y0;
    let block = |a: f64, b: f64, g: f64| Form::Box([-r * g, r * g, y0 + h * a, y0 + h * b, -r * g, r * g]);
    let turned = |shape: &[(f64, f64)]| shape.windows(2).map(|s| Form::Bar([0.0, y0 + h * s[0].0, 0.0], [0.0, y0 + h * s[1].0, 0.0], r * s[0].1, r * s[1].1)).collect::<Vec<_>>();
    let mut out = vec![];
    match kind {
        "round" | "post-round" => out.extend(turned(&[(0.0, 1.0), (1.0, 1.0)])),
        "colonial" => {
            out.extend([block(0.0, 0.22, 1.0), block(0.86, 1.0, 1.0)]);
            out.extend(turned(&[(0.22, 0.7), (0.25, 1.0), (0.28, 0.6), (0.36, 0.95), (0.44, 0.8), (0.8, 0.5), (0.83, 0.9), (0.86, 0.65)]));
        }
        "custom1" => out.extend(turned(&[(0.0, 0.8), (0.1, 0.8), (0.14, 0.45), (0.35, 1.0), (0.55, 0.5), (0.86, 0.45), (0.9, 0.8), (1.0, 0.8)])),
        "custom2" => {
            out.extend([block(0.0, 0.12, 1.0), block(0.88, 1.0, 1.0)]);
            // The same above and below its middle.
            out.extend(turned(&[(0.12, 0.5), (0.3, 1.0), (0.46, 0.45), (0.48, 0.8), (0.52, 0.8), (0.54, 0.45), (0.7, 1.0), (0.88, 0.5)]));
        }
        "custom3" => {
            out.push(block(0.0, 1.0, 0.45));
            out.extend([block(0.3, 0.34, 1.0), block(0.48, 0.52, 1.0), block(0.66, 0.7, 1.0)]);
        }
        "custom4" => {
            out.push(Form::Bar([0.0, y0, 0.0], [0.0, y1, 0.0], r * 0.4, r * 0.4));
            out.push(Form::Ball([0.0, y0 + h * 0.5, 0.0], [r, h * 0.09, r]));
        }
        "scurve" => {
            // A flat bar leaning out and back, in short straight pieces.
            let at = |t: f64| r * 2.0 * (std::f64::consts::TAU * t).sin();
            out.extend((0..12).map(|i| (f64::from(i) / 12.0, f64::from(i + 1) / 12.0)).map(|(a, b)| Form::Bar([0.0, y0 + h * a, at(a)], [0.0, y0 + h * b, at(b)], r * 0.6, r * 0.6)));
        }
        "newel" => {
            out.extend([block(0.0, 0.3, 1.0), block(0.7, 0.92, 1.0)]);
            out.extend(turned(&[(0.3, 0.75), (0.34, 0.95), (0.4, 0.6), (0.6, 0.6), (0.66, 0.95), (0.7, 0.75)]));
            out.extend(turned(&[(0.92, 1.2), (0.95, 1.2), (1.0, 0.3)]));
        }
        "post-ball" => {
            out.extend([block(0.0, 0.88, 1.0), block(0.88, 0.9, 1.2)]);
            out.push(Form::Ball([0.0, y0 + h * 0.95, 0.0], [r, h * 0.05, r]));
        }
        _ => out.push(block(0.0, 1.0, 1.0)),
    }
    out
}

/// Depth of a monolithic run, square to its slope.
const RUN_DEPTH: f64 = 0.15;
const LANDING: f64 = 0.3;
const TREAD: f64 = 0.05;
const RISER: f64 = 0.01;
const STRINGER: f64 = 0.05;
const NOSING: f64 = 0.025;

/// A stair's pieces, its handrails among them. `rise` is the height it climbs.
pub fn stair(stair: &Stair, rise: f64) -> Vec<Solid> {
    let (blocks, rails) = stair_shape(stair, rise);
    let Some(first) = blocks.first() else { return vec![] };
    let r = first.top;
    let kind = stair.kind.as_deref().unwrap_or("cast");
    let mut out = vec![];
    let piece = |b: &StairBlock, form: Form| Solid { origin: b.origin, angle: b.angle, slope: 0.0, base: 0.0, form, look: Look::Own };
    let flat = |outline: Vec<Point>, y0: f64, y1: f64| Solid { origin: Point::new(0.0, 0.0), angle: 0.0, slope: 0.0, base: 0.0, form: Form::Plan(outline.iter().map(|p| (p.x, p.y)).collect(), y0, y1), look: Look::Own };
    let spiral = stair.shape.as_deref() == Some("spiral") && !stair.path.as_ref().is_some_and(|p| !p.is_empty()) && blocks.len() > 4;
    if spiral {
        // Treads round a post. Cast in place, each is as deep as the run; assembled, a board.
        let post = &blocks[blocks.len() - 1];
        out.push(piece(post, Form::Bar([0.0; 3], [0.0, post.top, 0.0], post.x1, post.x1)));
        for b in &blocks[..blocks.len() - 1] {
            let under = if kind == "assembled" { b.top - TREAD } else { (b.top - r - RUN_DEPTH).max(0.0) };
            out.push(flat(b.corners(), under, b.top));
        }
        return finish(out, rails, stair);
    }
    let mut i = 0;
    while i < blocks.len() {
        let b = &blocks[i];
        if b.landing {
            if kind == "assembled" {
                let corners = b.corners();
                out.push(flat(corners.clone(), b.top - TREAD, b.top));
                // The frame it stands on, along its edges.
                for (k, a) in corners.iter().enumerate() {
                    let z = corners[(k + 1) % corners.len()];
                    let angle = (z.y - a.y).atan2(z.x - a.x);
                    out.push(Solid { origin: *a, angle, slope: 0.0, base: 0.0, form: Form::Box([0.0, a.distance(z), (b.top - LANDING).max(0.0), b.top - TREAD, -STRINGER / 2.0, STRINGER / 2.0]), look: Look::Own });
                }
            } else {
                out.push(flat(b.corners(), (b.top - LANDING).max(0.0), b.top));
            }
            i += 1;
            continue;
        }
        if b.outline.is_some() {
            // A winder.
            let under = if kind == "assembled" { b.top - TREAD } else { (b.top - r - RUN_DEPTH).max(0.0) };
            out.push(flat(b.corners(), under, b.top));
            i += 1;
            continue;
        }
        // The steps of one flight.
        let same = |p: &StairBlock, q: &StairBlock| !q.landing && q.outline.is_none() && p.origin == q.origin && p.angle == q.angle && p.z0 == q.z0 && (q.x0 - p.x1).abs() < 1e-6;
        let mut j = i + 1;
        while j < blocks.len() && same(&blocks[j - 1], &blocks[j]) {
            j += 1;
        }
        let steps = &blocks[i..j];
        let (x0, x1, foot) = (b.x0, steps[steps.len() - 1].x1, b.top - r);
        let going = b.x1 - b.x0;
        let pitch = r / going.max(0.01);
        let square = (1.0 + pitch * pitch).sqrt();
        let line = |x: f64| foot + (x - x0) * pitch;
        if kind == "assembled" {
            for s in steps {
                out.push(piece(b, Form::Box([(s.x0 - NOSING).max(x0 - NOSING), s.x1, s.top - TREAD, s.top, s.z0 + STRINGER, s.z1 - STRINGER])));
                out.push(piece(b, Form::Box([s.x0, s.x0 + RISER, (s.top - r).max(0.0), s.top - TREAD, s.z0 + STRINGER, s.z1 - STRINGER])));
            }
            // Closed stringers: the treads and risers stand between them.
            let (over, under) = (r + 0.05 * square, 0.05 * square);
            for z in [b.z0, b.z1 - STRINGER] {
                out.push(piece(b, Form::Side(above_floor(&[(x0, line(x0) - under), (x1, line(x1) - under), (x1, line(x1) + over - r), (x1 - going, line(x1 - going) + over), (x0, line(x0) + over)]), z, z + STRINGER)));
            }
        } else {
            // One solid: steps above, a smooth slope below. Precast, it stops short of what it rests on.
            let gap = if kind == "precast" { 0.01 } else { 0.0 };
            let mut side = vec![(x0 + gap, foot)];
            for s in steps {
                let (a, z) = (s.x0.max(x0 + gap), if s.x1 >= x1 - 1e-9 { x1 - gap } else { s.x1 });
                side.push((a, s.top));
                side.push((z, s.top));
            }
            let under = RUN_DEPTH * square;
            side.push((x1 - gap, line(x1) - under));
            side.push((x0 + gap, line(x0) - under));
            out.push(piece(b, Form::Side(above_floor(&side), b.z0, b.z1)));
        }
        i = j;
    }
    finish(out, rails, stair)
}

fn finish(mut out: Vec<Solid>, rails: Vec<crate::geometry::StairRail>, stair: &Stair) -> Vec<Solid> {
    let kind = stair.railing_type.as_deref().unwrap_or("glass");
    for rail in rails {
        let run = rail.x1 - rail.x0;
        if run < 0.05 {
            continue;
        }
        let slope = (rail.y1 - rail.y0) / run;
        // On a slope Revit measures the height from the noses of the steps, not from the line behind them.
        let base = rail.y0 - rail.x0 * slope + if slope.abs() > 1e-6 { 0.05 } else { 0.0 };
        out.extend(railing(kind, stair.baluster.as_deref(), 0.9, run, slope != 0.0).into_iter().map(|(form, look)| Solid { origin: rail.origin, angle: rail.angle, slope, base, form: form.moved(rail.x0, 0.0, rail.z), look }));
    }
    out
}

impl Form {
    /// The height of its lowest point.
    pub fn low(&self) -> f64 {
        match self {
            Form::Box([_, _, y0, y1, ..]) => y0.min(*y1),
            Form::Side(o, ..) => o.iter().map(|p| p.1).fold(f64::MAX, f64::min),
            Form::Plan(_, y0, y1) => y0.min(*y1),
            // An upright bar ends flat; one that lies has its radius below it.
            Form::Bar(a, b, r, s) => {
                let flat = (b[0] - a[0]).hypot(b[2] - a[2]) / (b[1] - a[1]).hypot((b[0] - a[0]).hypot(b[2] - a[2])).max(1e-9);
                (a[1] - r * flat).min(b[1] - s * flat)
            }
            Form::Ball(m, r) => m[1] - r[1],
        }
    }
    pub fn moved(&self, dx: f64, dy: f64, dz: f64) -> Form {
        match self {
            Form::Box([a, b, c, d, e, f]) => Form::Box([a + dx, b + dx, c + dy, d + dy, e + dz, f + dz]),
            Form::Side(o, z0, z1) => Form::Side(o.iter().map(|p| (p.0 + dx, p.1 + dy)).collect(), z0 + dz, z1 + dz),
            Form::Plan(o, y0, y1) => Form::Plan(o.iter().map(|p| (p.0 + dx, p.1 + dz)).collect(), y0 + dy, y1 + dy),
            Form::Bar([a, b, c], [d, e, f], r, s) => Form::Bar([a + dx, b + dy, c + dz], [d + dx, e + dy, f + dz], *r, *s),
            Form::Ball([a, b, c], r) => Form::Ball([a + dx, b + dy, c + dz], *r),
        }
    }
}

/// A side view cut off at the floor.
fn above_floor(side: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = vec![];
    for (i, &(x, y)) in side.iter().enumerate() {
        let (px, py) = side[(i + side.len() - 1) % side.len()];
        if (y < 0.0) != (py < 0.0) {
            out.push((px + (x - px) * py / (py - y), 0.0));
        }
        if y >= 0.0 {
            out.push((x, y));
        }
    }
    out.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6);
    if out.len() > 3 && (out[0].0 - out[out.len() - 1].0).hypot(out[0].1 - out[out.len() - 1].1) < 1e-6 {
        out.pop();
    }
    out
}

/// A railing `length` long and `h` high along x, its pieces about z = 0.
pub fn railing(kind: &str, balusters: Option<&str>, h: f64, length: f64, sloped: bool) -> Vec<(Form, Look)> {
    let mut out = vec![];
    // Uprights evenly spaced, no further apart than `most`, the first and last just inside the ends.
    let places = |most: f64, inset: f64| -> Vec<f64> {
        let run = (length - 2.0 * inset).max(0.0);
        let n = ((run / most - 1e-6).ceil() as usize).max(1);
        (0..=n).map(|i| inset + run * i as f64 / n as f64).collect()
    };
    let bar = |y: f64, r: f64| Form::Bar([0.0, y, 0.0], [length, y, 0.0], r, r);
    match kind {
        "glass" => {
            let at = places(0.8, 0.006);
            for x in &at {
                out.push((Form::Box([x - 0.006, x + 0.006, 0.0, h - 0.02, -0.025, 0.025]), STEEL));
            }
            for pair in at.windows(2) {
                out.push((Form::Box([pair[0] + 0.006, pair[1] - 0.006, if sloped { 0.18 } else { 0.1 }, h - 0.1, -0.0025, 0.0025]), GLASS));
            }
            out.push((Form::Box([0.0, length, h - 0.02, h, -0.01, 0.01]), STEEL));
            out.push((Form::Box([0.0, length, h - 0.12, h - 0.1, -0.01, 0.01]), STEEL));
        }
        "handrail-pipe" | "guardrail-pipe" => {
            for x in places(1.2, 0.02) {
                out.push((Form::Bar([x, 0.0, 0.0], [x, h - 0.02, 0.0], 0.019, 0.019), Look::Own));
            }
            out.push((bar(h - 0.02, 0.019), Look::Own));
            // A guardrail is filled with rails no more than 150 apart; a handrail has none.
            if kind == "guardrail-pipe" {
                let n = ((h - 0.15) / 0.15).floor().max(1.0) as usize;
                for i in 0..n {
                    out.push((bar(0.1 + i as f64 * (h - 0.12) / n as f64, 0.0125), Look::Own));
                }
            }
        }
        _ => {
            for x in places(1.2, 0.025) {
                out.push((Form::Box([x - 0.025, x + 0.025, 0.0, h - 0.05, -0.025, 0.025]), Look::Own));
            }
            out.push((Form::Box([0.0, length, h - 0.05, h, -0.025, 0.025]), Look::Own));
            if kind != "handrail-rect" {
                // Square balusters between a bottom rail and the top one.
                out.push((Form::Box([0.0, length, 0.08, 0.12, -0.02, 0.02]), Look::Own));
                for x in places(0.12, 0.06) {
                    match balusters {
                        Some(b) if b != "square" => out.extend(baluster(b, 0.12, h - 0.05, 0.02).into_iter().map(|f| (f.moved(x, 0.0, 0.0), Look::Own))),
                        _ => out.push((Form::Box([x - 0.01, x + 0.01, 0.12, h - 0.05, -0.01, 0.01]), Look::Own)),
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(kind: Option<&str>, shape: Option<&str>) -> Stair {
        serde_json::from_value(serde_json::json!({ "id": "s", "levelId": "l", "ax": 0, "ay": 0, "bx": 2.7, "by": 0, "width": 1.25, "kind": kind, "shape": shape, "railings": "both" })).unwrap()
    }

    #[test]
    fn a_cast_stair_has_a_sloping_underside_of_revits_depth() {
        // Nine steps of 150 by 300, as in the file it was measured from.
        let s = stair(&run(None, None), 1.35);
        let Form::Side(side, z0, z1) = &s[0].form else { panic!("the flight is one solid") };
        assert_eq!(z1 - z0, 1.25);
        let n = side.iter().filter(|p| (p.0 - 2.7).abs() < 1e-9).map(|p| p.1).fold(f64::MAX, f64::min);
        let r = 1.35 / f64::from(crate::geometry::stair_steps(2.7, 1.35).count);
        let g = 2.7 / f64::from(crate::geometry::stair_steps(2.7, 1.35).count);
        assert!((n - (1.35 - 0.15 * (1.0 + (r / g).powi(2)).sqrt())).abs() < 1e-9, "{n}");
        assert!(side.iter().all(|p| p.1 >= 0.0), "nothing goes below the floor");
    }

    #[test]
    fn every_kind_and_shape_is_built() {
        for kind in STAIR_KINDS {
            for shape in [None, Some("landing"), Some("l"), Some("u"), Some("winder"), Some("spiral")] {
                let s = stair(&run(Some(kind.0), shape), 3.0);
                assert!(s.len() > 3 && s.iter().any(|x| x.look == GLASS), "{kind:?} {shape:?}");
            }
        }
        for kind in RAILING_KINDS {
            assert!(railing(kind.0, None, 0.9, 4.0, false).len() > 4);
        }
        // Uprights every 800, glass between: as measured.
        let glass = railing("glass", None, 0.9, 1.612, false);
        assert_eq!(glass.iter().filter(|p| p.1 == GLASS).count(), 2);
    }
}
