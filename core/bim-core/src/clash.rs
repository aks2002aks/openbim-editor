//! Whether two solids run into each other: a test on their real shapes, for the
//! interference check, after the boxes round them have been found to overlap.

use crate::drawing::{placed, Drawing};
use crate::mesh::Item;
use crate::model::Kind;
use std::collections::{HashMap, HashSet};

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn triangles(positions: &[f32]) -> Vec<[V; 3]> {
    positions
        .chunks_exact(9)
        .map(|t| [[t[0].into(), t[1].into(), t[2].into()], [t[3].into(), t[4].into(), t[5].into()], [t[6].into(), t[7].into(), t[8].into()]])
        .collect()
}

/// Whether the line from `p` to `q` passes through the triangle, with each end more than `clear` from its
/// plane: a line that only touches the triangle, or lies in its plane, does not pass through it.
fn passes_through(p: V, q: V, t: &[V; 3], clear: f64) -> bool {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let size = dot(n, n).sqrt();
    if size < 1e-12 {
        return false;
    }
    let (dp, dq) = (dot(sub(p, t[0]), n) / size, dot(sub(q, t[0]), n) / size);
    if dp * dq >= 0.0 || dp.abs() <= clear || dq.abs() <= clear {
        return false;
    }
    let s = dp / (dp - dq);
    let x = [p[0] + (q[0] - p[0]) * s, p[1] + (q[1] - p[1]) * s, p[2] + (q[2] - p[2]) * s];
    // Inside the triangle, and not on its edge.
    (0..3).all(|k| dot(cross(sub(t[(k + 1) % 3], t[k]), sub(x, t[k])), n) > 1e-9 * size)
}

/// Whether a point is inside a closed solid: a line from it straight up crosses the surface an odd number of times.
fn inside(p: V, solid: &[[V; 3]]) -> bool {
    // Up, and a little aside, so that the line does not run along an upright face or through an edge.
    let q = [p[0] + 0.0137, p[1] + 1.0e4, p[2] + 0.0071];
    solid.iter().filter(|t| passes_through(p, q, t, 0.0)).count() % 2 == 1
}

/// Whether two solids, each given as its triangles' corners (nine numbers a triangle), run into each other by
/// more than `clear`: an edge of one passes through a face of the other, or one lies inside the other. Solids
/// that only touch, face to face or edge to face, do not.
pub fn solids_clash(a: &[f32], b: &[f32], clear: f64) -> bool {
    let (ta, tb) = (triangles(a), triangles(b));
    if ta.is_empty() || tb.is_empty() {
        return false;
    }
    let edges_through = |from: &[[V; 3]], into: &[[V; 3]]| from.iter().any(|t| (0..3).any(|k| into.iter().any(|face| passes_through(t[k], t[(k + 1) % 3], face, clear))));
    if edges_through(&ta, &tb) || edges_through(&tb, &ta) {
        return true;
    }
    // Neither surface crosses the other: one may still be wholly inside the other.
    let middle = |t: &[[V; 3]]| {
        let n = (t.len() * 3) as f64;
        [0, 1, 2].map(|k| t.iter().flatten().map(|p| p[k]).sum::<f64>() / n)
    };
    inside(middle(&ta), &tb) || inside(middle(&tb), &ta)
}

/// One element as the check sees it: the box round all of it, and the triangles of its own body.
struct Body {
    kind: Kind,
    id: String,
    lo: [f32; 3],
    hi: [f32; 3],
    /// Joints, bolts and other fine parts are in the box and left out of the test.
    shape: Vec<f32>,
    group: &'static str,
}

/// Two elements that run into each other, and the height of the lower end of where they meet, in millimetres.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub first_kind: Kind,
    pub first: String,
    pub second_kind: Kind,
    pub second: String,
    pub at: i64,
}

/// What a check found, and how many elements of each group it looked at.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Check {
    pub found: Vec<Found>,
    pub first: usize,
    pub second: usize,
}

/// The group an element is checked in: "services", "structure", "walls", "floors" or "other".
fn group(kind: Kind, role: &str) -> &'static str {
    match kind {
        Kind::Member if role == "service" => "services",
        Kind::Member | Kind::Column | Kind::Footing => "structure",
        Kind::Wall => "walls",
        Kind::Slab => "floors",
        _ => "other",
    }
}

/// The triangles of `shape` that reach into the box from `lo` to `hi`.
fn within(shape: &[f32], lo: [f32; 3], hi: [f32; 3]) -> Vec<f32> {
    let mut out = Vec::new();
    for t in shape.chunks_exact(9) {
        if (0..3).all(|k| t[k].min(t[k + 3]).min(t[k + 6]) <= hi[k] && t[k].max(t[k + 3]).max(t[k + 6]) >= lo[k]) {
            out.extend_from_slice(t);
        }
    }
    out
}

/// The elements of the `first` group that run into elements of the `second` by more than `tolerance` millimetres,
/// on their real shapes. The boxes round them are compared first, a part of the building at a time, and only
/// those that overlap are tested.
pub fn check(drawing: &Drawing, first: &str, second: &str, tolerance: f64) -> Check {
    let tolerance = if tolerance.is_finite() { tolerance.max(0.0) } else { 0.0 };
    let (least, clear) = ((tolerance / 1000.0).max(0.001) as f32, tolerance / 1000.0);
    let mut bodies: Vec<Body> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut add = |bodies: &mut Vec<Body>, item: &Item, id: &str, run: &mut dyn Iterator<Item = [f32; 3]>| {
        if item.kind == Kind::Opening || item.role == "void" {
            return;
        }
        let wanted = group(item.kind, item.role);
        if wanted != first && wanted != second {
            return;
        }
        let i = *at.entry(id.to_string()).or_insert_with(|| {
            bodies.push(Body { kind: item.kind, id: id.to_string(), lo: [f32::MAX; 3], hi: [f32::MIN; 3], shape: Vec::new(), group: wanted });
            bodies.len() - 1
        });
        let body = &mut bodies[i];
        let own = item.role != "mullion" && item.role != "rebar";
        for v in run {
            for k in 0..3 {
                body.lo[k] = body.lo[k].min(v[k]);
                body.hi[k] = body.hi[k].max(v[k]);
            }
            if own {
                body.shape.extend(v);
            }
        }
    };
    let corners = |item: &Item| drawing.positions[item.start * 3..(item.start + item.count) * 3].chunks_exact(3);
    for run in &drawing.items {
        add(&mut bodies, &run.item, &run.item.id, &mut corners(&run.item).map(|v| [v[0], v[1], v[2]]));
    }
    for (i, copy) in drawing.copies.iter().enumerate() {
        let place = &drawing.places[i * 4..i * 4 + 4];
        for run in &drawing.shapes[copy.shape].full {
            add(&mut bodies, &run.item, &copy.id, &mut corners(&run.item).map(|v| placed([v[0], v[1], v[2]], place)));
        }
    }

    let is = |b: &Body, wanted: &str| b.group == wanted;
    let (firsts, seconds): (Vec<usize>, Vec<usize>) = ((0..bodies.len()).filter(|&i| is(&bodies[i], first)).collect(), (0..bodies.len()).filter(|&i| is(&bodies[i], second)).collect());
    // The second group by where it stands on plan, in squares of four metres.
    const CELL: f32 = 4.0;
    let cells = |b: &Body| {
        let (x0, x1, z0, z1) = ((b.lo[0] / CELL).floor() as i32, (b.hi[0] / CELL).floor() as i32, (b.lo[2] / CELL).floor() as i32, (b.hi[2] / CELL).floor() as i32);
        // Something as wide as the site is looked up everywhere it reaches, to a limit.
        (x0..=x1.min(x0 + 400)).flat_map(move |x| (z0..=z1.min(z0 + 400)).map(move |z| (x, z)))
    };
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for &j in &seconds {
        for cell in cells(&bodies[j]) {
            grid.entry(cell).or_default().push(j);
        }
    }
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut found = Vec::new();
    for &i in &firsts {
        let a = &bodies[i];
        let mut near: Vec<usize> = cells(a).filter_map(|cell| grid.get(&cell)).flatten().copied().collect();
        near.sort_unstable();
        near.dedup();
        for j in near {
            let b = &bodies[j];
            if i == j || seen.contains(&(i.min(j), i.max(j))) || !(0..3).all(|k| a.hi[k].min(b.hi[k]) - a.lo[k].max(b.lo[k]) > least) {
                continue;
            }
            if !bodies_clash(a, b, clear) {
                continue;
            }
            seen.insert((i.min(j), i.max(j)));
            found.push(Found { first_kind: a.kind, first: a.id.clone(), second_kind: b.kind, second: b.id.clone(), at: (f64::from(a.lo[1].max(b.lo[1])) * 1000.0).round() as i64 });
        }
    }
    Check { found, first: firsts.len(), second: seconds.len() }
}

/// As `solids_clash`, looking only at the triangles that reach where the two boxes overlap: an edge can pass
/// through a face nowhere else.
fn bodies_clash(a: &Body, b: &Body, clear: f64) -> bool {
    // A hair wider than the overlap, so that nothing on its face is lost to rounding.
    let lo = [0, 1, 2].map(|k| a.lo[k].max(b.lo[k]) - 1e-4);
    let hi = [0, 1, 2].map(|k| a.hi[k].min(b.hi[k]) + 1e-4);
    let (ta, tb) = (triangles(&within(&a.shape, lo, hi)), triangles(&within(&b.shape, lo, hi)));
    let edges_through = |from: &[[V; 3]], into: &[[V; 3]]| from.iter().any(|t| (0..3).any(|k| into.iter().any(|face| passes_through(t[k], t[(k + 1) % 3], face, clear))));
    if !ta.is_empty() && !tb.is_empty() && (edges_through(&ta, &tb) || edges_through(&tb, &ta)) {
        return true;
    }
    if a.shape.is_empty() || b.shape.is_empty() {
        return false;
    }
    // Neither surface crosses the other: one may still be wholly inside the other.
    let middle = |shape: &[f32]| {
        let n = (shape.len() / 3) as f64;
        [0, 1, 2].map(|k| shape.chunks_exact(3).map(|p| f64::from(p[k])).sum::<f64>() / n)
    };
    let (ma, mb) = (middle(&a.shape), middle(&b.shape));
    let holds = |p: V, of: &Body| (0..3).all(|k| p[k] >= f64::from(of.lo[k]) && p[k] <= f64::from(of.hi[k]));
    (holds(ma, b) && inside(ma, &triangles(&b.shape))) || (holds(mb, a) && inside(mb, &triangles(&a.shape)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Point;

    /// A box as twelve triangles.
    fn boxed(lo: V, hi: V) -> Vec<f32> {
        let c = |i: usize| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }];
        let quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).flatten().flat_map(|i| c(i).map(|v| v as f32)).collect()
    }

    /// A box turned 45 degrees about the upright axis through the origin.
    fn turned(lo: V, hi: V) -> Vec<f32> {
        let k = std::f32::consts::FRAC_1_SQRT_2;
        boxed(lo, hi).chunks_exact(3).flat_map(|p| [k * (p[0] - p[2]), p[1], k * (p[0] + p[2])]).collect()
    }

    #[test]
    fn solids_that_cross_clash_and_those_that_only_touch_do_not() {
        let wall = boxed([0.0, 0.0, -0.1], [4.0, 3.0, 0.1]);
        // A pipe through the wall; one stopping at its face; one beside it.
        assert!(solids_clash(&wall, &boxed([1.0, 1.0, -1.0], [1.1, 1.1, 1.0]), 0.005));
        assert!(!solids_clash(&wall, &boxed([1.0, 1.0, 0.1], [1.1, 1.1, 1.0]), 0.005));
        assert!(!solids_clash(&wall, &boxed([1.0, 1.0, 0.5], [1.1, 1.1, 1.0]), 0.005));
        // A conduit buried wholly in the wall.
        assert!(solids_clash(&wall, &boxed([1.0, 1.0, -0.02], [2.0, 1.04, 0.02]), 0.005));
        assert!(solids_clash(&boxed([1.0, 1.0, -0.02], [2.0, 1.04, 0.02]), &wall, 0.005));
    }

    #[test]
    fn a_run_at_an_angle_is_judged_by_its_shape_not_the_box_round_it() {
        // A long thin duct on the diagonal: the box round it covers a square 7 m across.
        let duct = turned([0.0, 2.0, -0.2], [10.0, 2.4, 0.2]);
        // A column in that square, well off the diagonal: the boxes overlap, the solids do not.
        let aside = boxed([5.0, 0.0, 1.0], [5.3, 3.0, 1.3]);
        assert!(!solids_clash(&duct, &aside, 0.005));
        // A column on the diagonal is run through.
        let on = boxed([3.4, 0.0, 3.4], [3.7, 3.0, 3.7]);
        assert!(solids_clash(&duct, &on, 0.005));
    }

    #[test]
    fn the_check_finds_a_pipe_through_a_wall_and_not_one_beside_it() {
        let mut e = crate::Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let wall = e.add_wall(&level, Point::new(0.0, 0.0), Point::new(6.0, 0.0), None);
        let through = e.add_member(&level, "pipe", Point::new(3.0, -2.0), Point::new(3.0, 2.0));
        let _beside = e.add_member(&level, "pipe", Point::new(0.0, 3.0), Point::new(6.0, 3.0));
        let drawing = crate::drawing::Drawer::default().draw(&e.project);
        let check = check(&drawing, "services", "walls", 5.0);
        assert_eq!((check.first, check.second), (2, 1));
        assert_eq!(check.found.len(), 1);
        assert_eq!((check.found[0].first.as_str(), check.found[0].second.as_str()), (through.as_str(), wall.as_str()));
        // The same pair is found from the other side, and nothing clashes with itself.
        assert_eq!(super::check(&drawing, "walls", "services", 5.0).found.len(), 1);
        assert!(super::check(&drawing, "walls", "walls", 5.0).found.is_empty());
    }
}
