//! Making editable elements from an IFC file: walls, floors, doors, windows and
//! columns are measured from their shapes and written as a project the editor
//! can open. What cannot be measured that way is counted and left out.
//!
//! The plan's axes are the file's x and minus its y; heights are its z.

use std::collections::BTreeMap;

pub type P3 = [f64; 3];

/// One element of the file: its IFC type and its triangles' corners, in the plan's axes.
pub struct Element {
    pub kind: String,
    /// Its name and its type's name as the file gives them; empty where it gives none.
    pub name: String,
    pub type_name: String,
    pub points: Vec<P3>,
    /// Its number in the file.
    pub id: u32,
    /// What it is built of, where the file says: each layer's material name and thickness in metres.
    pub layers: Vec<(String, f64)>,
    /// For a hole cut into something and filled by no door or window: the number of what it is cut into.
    pub cut_into: Option<u32>,
    /// For a door or window: the corners of the hole it fills. Its own shape has trim and a sill beyond it.
    pub hole: Vec<P3>,
}

struct WallFit {
    a: (f64, f64),
    b: (f64, f64),
    thickness: f64,
    base: f64,
    height: f64,
    /// Whether each end was moved onto another wall's line, and so joins it.
    joined: [bool; 2],
    /// For a curved wall: how far the middle of its arc stands off the line between its ends, to its left.
    bulge: Option<f64>,
    /// A glazed wall in a grid of mullions: the width and the height of its panels.
    glazed: Option<(f64, f64)>,
    /// A glazed wall that the file has as one piece, its doors standing in it.
    whole: bool,
}

fn range(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

fn round(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

/// A straight wall from its shape: its line along the middle of its body, as long as the body reaches.
fn fit_wall(points: &[P3]) -> Option<WallFit> {
    // The way it runs is the way of the longest level edge of its upright faces. The top and bottom are left
    // out: across them the triangles' diagonals are level too, and run askew.
    let mut best = (0.0, (1.0, 0.0));
    for t in points.chunks_exact(3) {
        let (e, f) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
        let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        let size = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if size < 1e-12 || n[2].abs() > 1e-3 * size {
            continue;
        }
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            if (p[2] - q[2]).abs() > 1e-4 {
                continue;
            }
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let len = dx.hypot(dy);
            if len > best.0 {
                best = (len, (dx / len, dy / len));
            }
        }
    }
    if best.0 < 0.1 {
        return None;
    }
    let (dx, dy) = best.1;
    let (u0, u1) = range(points.iter().map(|p| p[0] * dx + p[1] * dy));
    let (v0, v1) = range(points.iter().map(|p| -p[0] * dy + p[1] * dx));
    let (z0, z1) = range(points.iter().map(|p| p[2]));
    let (length, thickness, height) = (u1 - u0, v1 - v0, z1 - z0);
    // Too thin, too low, or too wide for its length to be one straight wall (a curved one, most likely).
    if thickness < 0.02 || height < 0.1 || length < 0.1 || (thickness > 0.8 && length / thickness < 6.0) {
        return None;
    }
    let vm = (v0 + v1) / 2.0;
    let at = |u: f64| (u * dx - vm * dy, u * dy + vm * dx);
    Some(WallFit { a: at(u0), b: at(u1), thickness, base: z0, height, joined: [false, false], bulge: None, glazed: None, whole: false })
}

/// The centre of the circle that best passes through points in plan; exact where they are on one circle.
fn circle_centre(points: &[P3]) -> Option<(f64, f64)> {
    let n = points.len() as f64;
    let (mx, my) = (points.iter().map(|p| p[0]).sum::<f64>() / n, points.iter().map(|p| p[1]).sum::<f64>() / n);
    let (mut sxx, mut sxy, mut syy, mut sxz, mut syz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let (x, y) = (p[0] - mx, p[1] - my);
        let z = x * x + y * y;
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        sxz += x * z;
        syz += y * z;
    }
    let det = sxx * syy - sxy * sxy;
    (det.abs() > 1e-9).then(|| (mx + (sxz * syy - syz * sxy) / det / 2.0, my + (syz * sxx - sxz * sxy) / det / 2.0))
}

/// A curved wall from its shape: the circle its faces lie on, and the stretch of it they cover. None if its
/// corners are not on two circles about one centre, a wall's thickness apart.
fn fit_curved_wall(all: &[P3]) -> Option<WallFit> {
    let (z0, z1) = range(all.iter().map(|p| p[2]));
    // Each corner once, in plan: a corner is shared by many triangles, and would count for more than its share.
    let mut seen = std::collections::BTreeSet::new();
    let points: Vec<P3> = all.iter().filter(|p| seen.insert(((p[0] * 1e4).round() as i64, (p[1] * 1e4).round() as i64))).map(|p| [p[0], p[1], 0.0]).collect();
    let points = &points[..];
    let n = points.len() as f64;
    if points.len() < 6 {
        return None;
    }
    // The circle through all its corners is a first guess at the centre; its corners are on two circles, so
    // the circle through those of the outer face alone then gives the centre truly.
    let (mut cx, mut cy) = circle_centre(points)?;
    for _ in 0..3 {
        let radii: Vec<f64> = points.iter().map(|p| (p[0] - cx).hypot(p[1] - cy)).collect();
        let (lo, hi) = range(radii.iter().copied());
        let outer: Vec<P3> = points.iter().zip(&radii).filter(|(_, r)| **r > (lo + hi) / 2.0).map(|(p, _)| *p).collect();
        if outer.len() < 3 {
            return None;
        }
        (cx, cy) = circle_centre(&outer)?;
    }
    let radius = |p: &P3| (p[0] - cx).hypot(p[1] - cy);
    let (inner, outer) = range(points.iter().map(radius));
    let (thickness, middle) = (outer - inner, (inner + outer) / 2.0);
    // Its corners are on its two faces, which are circles about the one centre.
    let on_a_face = points.iter().filter(|p| (radius(p) - inner).abs() < 0.004 || (radius(p) - outer).abs() < 0.004).count();
    if thickness < 0.02 || thickness > 1.0 || middle < thickness || z1 - z0 < 0.1 || (on_a_face as f64) < 0.95 * n {
        return None;
    }
    // The stretch of the circle it covers: all the way round but for the widest gap between its corners.
    let mut angles: Vec<f64> = points.iter().map(|p| (p[1] - cy).atan2(p[0] - cx)).collect();
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let k = angles.len();
    let (gap, after) = (0..k).map(|i| (if i + 1 < k { angles[i + 1] - angles[i] } else { angles[0] + std::f64::consts::TAU - angles[i] }, i)).fold((0.0, 0), |best, g| if g.0 > best.0 { g } else { best });
    let sweep = std::f64::consts::TAU - gap;
    if !(0.1..=5.5).contains(&sweep) {
        return None;
    }
    let from = angles[(after + 1) % k];
    let on = |t: f64| (cx + middle * t.cos(), cy + middle * t.sin());
    let (a, b, m) = (on(from), on(from + sweep), on(from + sweep / 2.0));
    let chord = (b.0 - a.0).hypot(b.1 - a.1);
    // To the left of the way from a to b: the side its exterior is on.
    let left = ((b.1 - a.1) / chord, -(b.0 - a.0) / chord);
    let bulge = (m.0 - (a.0 + b.0) / 2.0) * left.0 + (m.1 - (a.1 + b.1) / 2.0) * left.1;
    Some(WallFit { a, b, thickness, base: z0, height: z1 - z0, joined: [true, true], bulge: Some(bulge), glazed: None, whole: false })
}

/// Where walls meet, their bodies overlap or stop at each other's faces: move each such end onto the other
/// wall's line, so that the editor joins them itself.
fn join_walls(walls: &mut [WallFit]) {
    let lines: Vec<((f64, f64), (f64, f64), f64)> = walls.iter().map(|w| (w.a, w.b, w.thickness)).collect();
    for (i, wall) in walls.iter_mut().enumerate() {
        let (a, b, t) = lines[i];
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        let d = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        for end in 0..2 {
            let here = if end == 0 { a } else { b };
            let mut nearest: Option<(f64, (f64, f64))> = None;
            for (j, (oa, ob, ot)) in lines.iter().enumerate() {
                if j == i {
                    continue;
                }
                let olen = (ob.0 - oa.0).hypot(ob.1 - oa.1);
                let od = ((ob.0 - oa.0) / olen, (ob.1 - oa.1) / olen);
                let cross = d.0 * od.1 - d.1 * od.0;
                if cross.abs() < 0.17 {
                    continue; // running the same way: they do not cross
                }
                // Where the two lines cross, as a distance along each from its start.
                let (rx, ry) = (oa.0 - a.0, oa.1 - a.1);
                let s = (rx * od.1 - ry * od.0) / cross;
                let o = (rx * d.1 - ry * d.0) / cross;
                let at = (a.0 + d.0 * s, a.1 + d.1 * s);
                let off = (at.0 - here.0).hypot(at.1 - here.1);
                let reach = t / 2.0 + ot / 2.0 + 0.05;
                if off <= reach && o > -reach && o < olen + reach && nearest.is_none_or(|(best, _)| off < best) {
                    nearest = Some((off, at));
                }
            }
            if let Some((_, at)) = nearest {
                if end == 0 {
                    wall.a = at;
                } else {
                    wall.b = at;
                }
                wall.joined[end] = true;
            }
        }
    }
}

/// The outline in plan of a set of triangles that together cover an area once: the edges that belong to one
/// triangle only, joined up. Where one triangle's corner lies part-way along another's edge, the edge is cut
/// there first, so that the two halves still pair off. The largest closed run is the outline; holes are left out.
fn plan_outline(triangles: &[[P3; 3]]) -> Option<Vec<(f64, f64)>> {
    plan_loops(triangles).map(|(outline, _)| outline)
}

/// The same, with the holes: every other closed run inside the outline.
fn plan_loops(triangles: &[[P3; 3]]) -> Option<(Vec<(f64, f64)>, Vec<Vec<(f64, f64)>>)> {
    type K = (i64, i64);
    let key = |p: &P3| -> K { ((p[0] * 1000.0).round() as i64, (p[1] * 1000.0).round() as i64) };
    let corners: std::collections::BTreeSet<K> = triangles.iter().flatten().map(key).collect();
    if corners.len() > 4000 {
        return None; // too fine a mesh to be a floor or a roof worth outlining this way
    }
    let mut edges: BTreeMap<(K, K), u32> = BTreeMap::new();
    for t in triangles {
        for k in 0..3 {
            let (p, q) = (key(&t[k]), key(&t[(k + 1) % 3]));
            if p == q {
                continue;
            }
            // The corners that lie on this edge, in order along it.
            let (dx, dy) = ((q.0 - p.0) as f64, (q.1 - p.1) as f64);
            let len2 = dx * dx + dy * dy;
            let mut on: Vec<(f64, K)> = corners
                .iter()
                .filter(|c| **c != p && **c != q)
                .filter_map(|c| {
                    let (cx, cy) = ((c.0 - p.0) as f64, (c.1 - p.1) as f64);
                    let along = (cx * dx + cy * dy) / len2;
                    let off = (cx * dy - cy * dx).abs() / len2.sqrt();
                    (along > 0.0 && along < 1.0 && off < 1.5).then_some((along, *c))
                })
                .collect();
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut from = p;
            for to in on.into_iter().map(|(_, c)| c).chain([q]) {
                if from != to {
                    *edges.entry(if from < to { (from, to) } else { (to, from) }).or_default() += 1;
                }
                from = to;
            }
        }
    }
    let mut next: BTreeMap<K, Vec<K>> = BTreeMap::new();
    for ((p, q), _) in edges.iter().filter(|(_, n)| **n == 1) {
        next.entry(*p).or_default().push(*q);
        next.entry(*q).or_default().push(*p);
    }
    let mut seen: std::collections::BTreeSet<K> = Default::default();
    let mut outline: Vec<(f64, f64)> = vec![];
    let mut largest = 0.0;
    let mut runs: Vec<(f64, Vec<(f64, f64)>)> = vec![];
    let starts: Vec<K> = next.keys().copied().collect();
    for start in starts {
        if seen.contains(&start) {
            continue;
        }
        let mut run = vec![start];
        seen.insert(start);
        let mut at = start;
        while let Some(to) = next[&at].iter().find(|n| !seen.contains(*n)).copied() {
            seen.insert(to);
            run.push(to);
            at = to;
        }
        if run.len() < 3 || !next[&at].contains(&start) {
            continue;
        }
        let pts: Vec<(f64, f64)> = run.iter().map(|k| (k.0 as f64 / 1000.0, k.1 as f64 / 1000.0)).collect();
        let area = (0..pts.len()).map(|i| pts[i].0 * pts[(i + 1) % pts.len()].1 - pts[(i + 1) % pts.len()].0 * pts[i].1).sum::<f64>().abs() / 2.0;
        runs.push((area, pts));
    }
    // Points along a straight side add nothing.
    let tidy = |run: &[(f64, f64)]| -> Vec<(f64, f64)> {
        let n = run.len();
        (0..n)
            .filter(|&i| {
                let (p, c, q) = (run[(i + n - 1) % n], run[i], run[(i + 1) % n]);
                ((c.0 - p.0) * (q.1 - c.1) - (c.1 - p.1) * (q.0 - c.0)).abs() > 1e-6
            })
            .map(|i| run[i])
            .collect()
    };
    runs.sort_by(|a, b| b.0.total_cmp(&a.0));
    if let Some((area, run)) = runs.first() {
        (largest, outline) = (*area, tidy(run));
    }
    let holes: Vec<Vec<(f64, f64)>> = runs.iter().skip(1).filter(|(area, _)| *area > 0.02).map(|(_, run)| tidy(run)).filter(|h| h.len() >= 3).collect();
    (outline.len() >= 3 && largest > 0.01).then_some((outline, holes))
}

/// A flat slab from its shape: the outline of its top, its top's height and its thickness.
fn fit_slab(points: &[P3]) -> Option<(Vec<(f64, f64)>, f64, f64, Vec<Vec<(f64, f64)>>)> {
    let (z0, z1) = range(points.iter().map(|p| p[2]));
    let thickness = z1 - z0;
    if !(0.01..=1.5).contains(&thickness) {
        return None;
    }
    let top: Vec<[P3; 3]> = points.chunks_exact(3).filter(|t| t.iter().all(|p| p[2] > z1 - 1e-3)).map(|t| [t[0], t[1], t[2]]).collect();
    let (outline, holes) = plan_loops(&top)?;
    Some((outline, z1, thickness, holes))
}

/// A triangle's normal and its area.
/// A stair that turns, from its shape: the corners of its line of travel from foot to head, its width, and
/// the height of its foot. The line runs through the middle of each tread in turn; None if it does not turn.
fn fit_turning_stair(points: &[P3]) -> Option<(Vec<(f64, f64)>, f64, f64)> {
    let (z0, _) = range(points.iter().map(|p| p[2]));
    // Each tread: the level faces at one height, with their middle and their corners.
    let mut treads: BTreeMap<i64, (f64, f64, f64, Vec<(f64, f64)>)> = BTreeMap::new();
    // Where the file says which way faces look, only those that look up are trodden on: a landing has an underside.
    let level = |up: bool| points.chunks_exact(3).map(normal).filter(|(n, a)| *a > 1e-9 && n[2].abs() > 1.98 * a && (n[2] > 0.0) == up).map(|f| f.1).sum::<f64>();
    let (up, down) = (level(true), level(false));
    let told = up > 0.0 && down > 0.0;
    // The plan's y runs the other way from the file's, which turns every face over.
    let faces_up = |n: f64| !told || n < 0.0;
    for t in points.chunks_exact(3) {
        let (n, area) = normal(t);
        let z = (t[0][2] + t[1][2] + t[2][2]) / 3.0;
        if !faces_up(n[2]) || area < 1e-9 || n[2].abs() < 0.99 * 2.0 * area || z < z0 + 0.02 {
            continue;
        }
        let tread = treads.entry((z * 1000.0).round() as i64).or_insert((0.0, 0.0, 0.0, vec![]));
        tread.0 += area;
        tread.1 += area * (t[0][0] + t[1][0] + t[2][0]) / 3.0;
        tread.2 += area * (t[0][1] + t[1][1] + t[2][1]) / 3.0;
        tread.3.extend(t.iter().map(|p| (p[0], p[1])));
    }
    if treads.len() < 4 {
        return None;
    }
    let line: Vec<(f64, f64)> = treads.values().map(|t| (t.1 / t.0, t.2 / t.0)).collect();
    // The line of travel with its small wanderings taken out: what is left are its turns.
    fn simplify(line: &[(f64, f64)], out: &mut Vec<(f64, f64)>) {
        let (a, b) = (line[0], line[line.len() - 1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
        let off = |p: &(f64, f64)| ((p.0 - a.0) * (b.1 - a.1) - (p.1 - a.1) * (b.0 - a.0)).abs() / len;
        let (at, far) = line.iter().enumerate().map(|(i, p)| (i, off(p))).fold((0, 0.0), |best, c| if c.1 > best.1 { c } else { best });
        if far > 0.2 && at > 0 && at < line.len() - 1 {
            simplify(&line[..=at], out);
            out.pop();
            simplify(&line[at..], out);
        } else {
            out.extend([a, b]);
        }
    }
    let mut corners = vec![];
    simplify(&line, &mut corners);
    if corners.len() < 3 {
        return None;
    }
    // The line starts at the front of the first tread and ends at the back of the last: half a going beyond their middles.
    let going = (line[1].0 - line[0].0).hypot(line[1].1 - line[0].1);
    let step = |from: (f64, f64), to: (f64, f64)| {
        let d = (to.0 - from.0).hypot(to.1 - from.1).max(1e-9);
        ((to.0 - from.0) / d, (to.1 - from.1) / d)
    };
    let first = step(corners[0], corners[1]);
    let n = corners.len();
    let last = step(corners[n - 2], corners[n - 1]);
    corners[0] = (corners[0].0 - first.0 * going / 2.0, corners[0].1 - first.1 * going / 2.0);
    corners[n - 1] = (corners[n - 1].0 + last.0 * going / 2.0, corners[n - 1].1 + last.1 * going / 2.0);
    // Its width: how far the first tread reaches across the way it is walked.
    let foot_tread = &treads.values().next()?.3;
    let (lo, hi) = range(foot_tread.iter().map(|p| -p.0 * first.1 + p.1 * first.0));
    (hi - lo > 0.3).then_some((corners, hi - lo, z0))
}

fn normal(t: &[P3]) -> (P3, f64) {
    let (e, f) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
    let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
    let size = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (n, size / 2.0)
}

struct RoofFit {
    outline: Vec<(f64, f64)>,
    /// Degrees; 0 for a flat roof.
    pitch: f64,
    gable: bool,
    /// The height of its eaves, and from them to its top.
    eaves: f64,
    rise: f64,
}

/// A roof from its shape: the outline its slopes cover, their pitch, and whether it is a gable.
fn fit_roof(points: &[P3]) -> Option<RoofFit> {
    let (z0, z1) = range(points.iter().map(|p| p[2]));
    // The faces that look up or down, not the upright ones at a gable end or round a slab's edge.
    let faces: Vec<([P3; 3], P3, f64)> = points
        .chunks_exact(3)
        .map(|t| ([t[0], t[1], t[2]], normal(t)))
        .filter(|(_, (n, area))| *area > 1e-9 && n[2].abs() > 0.1 * 2.0 * area)
        .map(|(t, (n, area))| (t, n, area))
        .collect();
    // A roof with thickness has an underside under its top: keep the faces that look up, if they are wound to say so.
    let up: Vec<&([P3; 3], P3, f64)> = faces.iter().filter(|f| f.1[2] > 0.0).collect();
    let plan = |f: &([P3; 3], P3, f64)| f.2 * f.1[2].abs() / (f.1[0] * f.1[0] + f.1[1] * f.1[1] + f.1[2] * f.1[2]).sqrt();
    let (all, upward): (f64, f64) = (faces.iter().map(plan).sum(), up.iter().map(|f| plan(f)).sum());
    let chosen: Vec<&([P3; 3], P3, f64)> = if upward > 0.4 * all && upward < 0.6 * all { up } else { faces.iter().collect() };
    let outline = plan_outline(&chosen.iter().map(|f| f.0).collect::<Vec<_>>())?;
    // The pitch is that of its sloping faces, by area; which ways they fall says hip or gable.
    let mut sloped = 0.0;
    let mut angle = 0.0;
    let mut ways: BTreeMap<i64, f64> = BTreeMap::new();
    for f in &chosen {
        let level = f.1[0].hypot(f.1[1]);
        let slope = level.atan2(f.1[2].abs()).to_degrees();
        if slope > 2.0 {
            sloped += f.2;
            angle += slope * f.2;
            let fall = if f.1[2] > 0.0 { (f.1[1]).atan2(f.1[0]) } else { (-f.1[1]).atan2(-f.1[0]) };
            *ways.entry((fall.to_degrees() / 15.0).round() as i64).or_default() += f.2;
        }
    }
    let pitch = if sloped > 0.0 { angle / sloped } else { 0.0 };
    let ways = ways.values().filter(|a| **a > 0.05 * sloped).count();
    Some(RoofFit { gable: pitch > 0.0 && ways == 2 && outline.len() == 4, outline, pitch: if pitch < 2.0 { 0.0 } else { pitch.min(80.0) }, eaves: z0, rise: z1 - z0 })
}

/// A straight flight of stairs from its shape: the line up its middle from its foot to its head, and its width.
fn fit_stair(points: &[P3]) -> Option<((f64, f64), (f64, f64), f64, f64)> {
    fit_climb(points, 0.1)
}

/// The same for anything that climbs along a line, given the least slope that counts: a ramp is far shallower than a stair.
fn fit_climb(points: &[P3], least: f64) -> Option<((f64, f64), (f64, f64), f64, f64)> {
    // The way it climbs is the way its height grows across the plan, by least squares.
    let n = points.len() as f64;
    let mean = |k: usize| points.iter().map(|p| p[k]).sum::<f64>() / n;
    let (mx, my, mz) = (mean(0), mean(1), mean(2));
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let (x, y, z) = (p[0] - mx, p[1] - my, p[2] - mz);
        xx += x * x;
        xy += x * y;
        yy += y * y;
        xz += x * z;
        yz += y * z;
    }
    let det = xx * yy - xy * xy;
    let (gx, gy) = if det.abs() > 1e-9 { ((xz * yy - yz * xy) / det, (yz * xx - xz * xy) / det) } else if xx > yy { (xz / xx.max(1e-9), 0.0) } else { (0.0, yz / yy.max(1e-9)) };
    let steep = gx.hypot(gy);
    if steep < least {
        return None;
    }
    let (mut dx, mut dy) = (gx / steep, gy / steep);
    // That is nearly the way; exactly, it runs along or square to the stair's own longest level edge.
    let mut longest = (0.0, (dx, dy));
    for t in points.chunks_exact(3) {
        // Upright faces only: across a tread, a triangle's diagonal is level too and runs askew.
        let (n, area) = normal(t);
        if area < 1e-9 || n[2].abs() > 1e-3 * 2.0 * area {
            continue;
        }
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let len = (q[0] - p[0]).hypot(q[1] - p[1]);
            if (p[2] - q[2]).abs() < 1e-4 && len > longest.0 {
                longest = (len, ((q[0] - p[0]) / len, (q[1] - p[1]) / len));
            }
        }
    }
    let (ex, ey) = longest.1;
    let (along, across) = (dx * ex + dy * ey, -dx * ey + dy * ex);
    if along.abs() > 0.94 {
        (dx, dy) = (ex * along.signum(), ey * along.signum());
    } else if across.abs() > 0.94 {
        (dx, dy) = (-ey * across.signum(), ex * across.signum());
    }
    let (u0, u1) = range(points.iter().map(|p| p[0] * dx + p[1] * dy));
    let (v0, v1) = range(points.iter().map(|p| -p[0] * dy + p[1] * dx));
    let (z0, _) = range(points.iter().map(|p| p[2]));
    let (length, width) = (u1 - u0, v1 - v0);
    // One straight flight: longer than it is wide, and no wider than a flight is.
    if length < 0.5 || !(0.3..=3.0).contains(&width) || width > length {
        return None;
    }
    let vm = (v0 + v1) / 2.0;
    let at = |u: f64| (u * dx - vm * dy, u * dy + vm * dx);
    Some((at(u0), at(u1), width, z0))
}

/// The project made from a file's elements, with what was made and what was left out:
/// `{"project": {...}, "made": {"walls": n, ...}, "left": {"IFCROOF": n, ...}}`.
/// How a door or window stands in a wall, if it does: how far off its line, how far along it, and its direction.
/// At least half its height has to be within the wall, so that a beam over a doorway is not taken for its wall.
fn host_at(w: &WallFit, stand: &Stand) -> Option<(f64, f64, (f64, f64))> {
    let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
    let (z0, z1) = stand.z;
    let shared = z1.min(w.base + w.height) - z0.max(w.base);
    if len < 0.05 || (w.glazed.is_some() && !w.whole) || shared < (z1 - z0) / 2.0 {
        return None;
    }
    let (cx, cy) = stand.at;
    let d = ((w.b.0 - w.a.0) / len, (w.b.1 - w.a.1) / len);
    let along = (cx - w.a.0) * d.0 + (cy - w.a.1) * d.1;
    let across = (-(cx - w.a.0) * d.1 + (cy - w.a.1) * d.0).abs();
    (along > 0.0 && along < len && across < w.thickness / 2.0 + 0.25).then_some((across, along, d))
}

/// Where a door or window stands: its lowest and highest point, and its middle on plan. Measured once for each,
/// because every wall of the building is asked whether it holds it.
struct Stand {
    z: (f64, f64),
    at: (f64, f64),
}

fn stand_of(e: &Element) -> Stand {
    let (x, y, _) = centre(&e.points);
    Stand { z: range(e.points.iter().map(|p| p[2])), at: (x, y) }
}

fn centre(points: &[P3]) -> (f64, f64, f64) {
    let middle = |axis: usize| {
        let (low, high) = range(points.iter().map(|p| p[axis]));
        (low + high) / 2.0
    };
    (middle(0), middle(1), middle(2))
}

/// Whether a point is on a glazed wall, its frame included.
fn on_wall(w: &WallFit, x: f64, y: f64, z: f64) -> bool {
    let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
    let d = ((w.b.0 - w.a.0) / len, (w.b.1 - w.a.1) / len);
    let along = (x - w.a.0) * d.0 + (y - w.a.1) * d.1;
    let across = (-(x - w.a.0) * d.1 + (y - w.a.1) * d.0).abs();
    across < 0.25 && along > -0.25 && along < len + 0.25 && z > w.base - 0.25 && z < w.base + w.height + 0.25
}

/// Curtain walls from their glass panels: upright panels in one plane, side by side or one above the other, make
/// one wall. Returns each with its first panel, and which panels were used. Only planes along x or y are found.
fn fit_glazing(panels: &[&Element]) -> (Vec<(WallFit, usize)>, std::collections::BTreeSet<usize>) {
    struct Sheet {
        along_x: bool,
        at: f64,
        u: (f64, f64),
        z: (f64, f64),
        parts: Vec<usize>,
        sizes: Vec<(f64, f64)>,
    }
    let mut sheets: Vec<Sheet> = vec![];
    for (i, e) in panels.iter().enumerate() {
        let (x, y, z) = (range(e.points.iter().map(|p| p[0])), range(e.points.iter().map(|p| p[1])), range(e.points.iter().map(|p| p[2])));
        let (dx, dy, dz) = (x.1 - x.0, y.1 - y.0, z.1 - z.0);
        // Upright and thin one way.
        if dz < 0.2 || dx.min(dy) > 0.15 || dx.max(dy) < 0.2 {
            continue;
        }
        let along_x = dx > dy;
        let (u, at) = if along_x { (x, (y.0 + y.1) / 2.0) } else { (y, (x.0 + x.1) / 2.0) };
        let mut sheet = Sheet { along_x, at, u, z, parts: vec![i], sizes: vec![(u.1 - u.0, dz)] };
        // Everything it touches becomes one with it.
        while let Some(near) = sheets.iter().position(|s| {
            let gap = |a: (f64, f64), b: (f64, f64)| (a.0 - b.1).max(b.0 - a.1);
            s.along_x == sheet.along_x && (s.at - sheet.at).abs() < 0.12 && gap(s.u, sheet.u) < 0.35 && gap(s.z, sheet.z) < 0.35
        }) {
            let s = sheets.swap_remove(near);
            sheet.u = (sheet.u.0.min(s.u.0), sheet.u.1.max(s.u.1));
            sheet.z = (sheet.z.0.min(s.z.0), sheet.z.1.max(s.z.1));
            sheet.parts.extend(s.parts);
            sheet.sizes.extend(s.sizes);
        }
        sheets.push(sheet);
    }
    let mut used = std::collections::BTreeSet::new();
    let fits = sheets
        .into_iter()
        .map(|mut s| {
            used.extend(s.parts.iter().copied());
            let middle = |mut v: Vec<f64>| {
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            let panel = (middle(s.sizes.iter().map(|p| p.0).collect()), middle(s.sizes.iter().map(|p| p.1).collect()));
            s.parts.sort_unstable();
            let ends = if s.along_x { ((s.u.0, s.at), (s.u.1, s.at)) } else { ((s.at, s.u.0), (s.at, s.u.1)) };
            // Panels with the frame around them.
            let fit = WallFit { a: ends.0, b: ends.1, thickness: 0.1, base: s.z.0, height: s.z.1 - s.z.0, bulge: None, joined: [false, false], glazed: Some((panel.0 + 0.05, panel.1 + 0.05)), whole: false };
            (fit, s.parts[0])
        })
        .collect();
    (fits, used)
}

/// A glazed wall that the file has as one piece: a sheet of glass and its mullions. How far apart the mullions
/// are is read from where their edges stand.
fn fit_whole_glazing(points: &[P3]) -> Option<WallFit> {
    let mut w = fit_wall(points)?;
    let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
    let d = ((w.b.0 - w.a.0) / len, (w.b.1 - w.a.1) / len);
    // The bars of a grid from the places their two edges are at: a pair a mullion's width apart is one bar.
    let bars = |mut at: Vec<f64>| -> Vec<f64> {
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 0.002);
        let (mut out, mut i) = (vec![], 0);
        while i + 1 < at.len() {
            if (0.015..0.16).contains(&(at[i + 1] - at[i])) {
                out.push((at[i] + at[i + 1]) / 2.0);
                i += 2;
            } else {
                i += 1;
            }
        }
        out
    };
    // Only edges on the faces of the frame: the glass lies between them. A mullion reaches the top of the wall and
    // a rail runs along most of it, also where a door interrupts them; the frame round a door does neither.
    let across = |p: &P3| -(p[0] - w.a.0) * d.1 + (p[1] - w.a.1) * d.0;
    let mut posts = vec![];
    let mut runs: BTreeMap<i64, f64> = BTreeMap::new();
    for t in points.chunks_exact(3) {
        for k in 0..3 {
            let (p, q) = (&t[k], &t[(k + 1) % 3]);
            if across(p).abs() < w.thickness * 0.4 || (across(p) - across(q)).abs() > 1e-3 {
                continue;
            }
            let (run, rise) = ((q[0] - p[0]).hypot(q[1] - p[1]), (q[2] - p[2]).abs());
            if run < 1e-3 && rise > 0.1 && p[2].max(q[2]) > w.base + w.height - 0.01 {
                posts.push((p[0] - w.a.0) * d.0 + (p[1] - w.a.1) * d.1);
            } else if rise < 1e-3 {
                *runs.entry(((p[2] - w.base) * 1000.0).round() as i64).or_default() += run;
            }
        }
    }
    // Both faces of the wall count, each edge once or twice as the triangles have it.
    let rails: Vec<f64> = runs.into_iter().filter(|(_, run)| *run > len).map(|(z, _)| z as f64 / 1000.0).collect();
    let (posts, rails) = (bars(posts), bars(rails));
    let usual = |at: &[f64], all: f64| {
        let mut gaps: Vec<f64> = at.windows(2).map(|g| g[1] - g[0]).filter(|g| *g > 0.1).collect();
        gaps.sort_by(f64::total_cmp);
        gaps.get(gaps.len() / 2).copied().unwrap_or(all)
    };
    w.glazed = Some((usual(&posts, len), usual(&rails, w.height)));
    w.whole = true;
    // The wall runs from the middle of its first mullion to that of its last.
    if let (Some(first), Some(last)) = (posts.first().copied(), posts.last().copied()) {
        let at = |u: f64| (w.a.0 + d.0 * u, w.a.1 + d.1 * u);
        let ends = (at(if first < 0.1 { first } else { 0.0 }), at(if len - last < 0.1 { last } else { len }));
        (w.a, w.b) = ends;
    }
    Some(w)
}

/// The posts that stand beside an opening in a glazed wall and end at its top: how far along the wall the one
/// before and the one after a place are, and how high they reach.
fn frame_round(w: &WallFit, points: &[P3], place: f64) -> Option<(f64, f64, f64)> {
    let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
    let d = ((w.b.0 - w.a.0) / len, (w.b.1 - w.a.1) / len);
    let mut edges: Vec<(f64, f64)> = vec![];
    for t in points.chunks_exact(3) {
        for k in 0..3 {
            let (p, q) = (&t[k], &t[(k + 1) % 3]);
            let across = -(p[0] - w.a.0) * d.1 + (p[1] - w.a.1) * d.0;
            let top = p[2].max(q[2]);
            if across.abs() > w.thickness * 0.4 && (q[0] - p[0]).hypot(q[1] - p[1]) < 1e-3 && (q[2] - p[2]).abs() > 0.5 && top < w.base + w.height - 0.01 {
                edges.push(((p[0] - w.a.0) * d.0 + (p[1] - w.a.1) * d.1, top));
            }
        }
    }
    // A post's middle, from the two edges of it nearest the place on either side.
    let post = |after: bool| -> Option<(f64, f64)> {
        let off = |u: f64| if after { u - place } else { place - u };
        let near = edges.iter().filter(|e| off(e.0) > 0.0).min_by(|a, b| off(a.0).total_cmp(&off(b.0)))?;
        let far = edges.iter().filter(|e| (0.01..0.16).contains(&(off(e.0) - off(near.0)))).min_by(|a, b| off(a.0).total_cmp(&off(b.0)))?;
        Some(((near.0 + far.0) / 2.0, near.1))
    };
    let (low, high) = (post(false)?, post(true)?);
    (high.0 - low.0 > 0.3).then_some((low.0, high.0, low.1.min(high.1)))
}

/// `storeys` are the ones the file names, each with its height.
pub fn build(elements: &[Element], storeys: &[(String, f64)], project_name: &str) -> String {
    let mut left: BTreeMap<String, u32> = BTreeMap::new();
    let mut leave = |kind: &str| *left.entry(kind.to_string()).or_default() += 1;

    let mut walls: Vec<WallFit> = vec![];
    // For each wall made, the element of the file it came from.
    let mut wall_source: Vec<&Element> = vec![];
    // Curved walls are kept apart until the straight ones have been joined at their corners.
    let mut curved: Vec<(WallFit, &Element)> = vec![];
    for e in elements.iter().filter(|e| matches!(e.kind.as_str(), "IFCWALL" | "IFCWALLSTANDARDCASE")) {
        match fit_wall(&e.points) {
            Some(w) => {
                walls.push(w);
                wall_source.push(e);
            }
            None => match fit_curved_wall(&e.points) {
                Some(w) => curved.push((w, e)),
                None => leave(&e.kind),
            },
        }
    }
    // The names the file gives its elements, kept as a text parameter on each.
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    // The numbers in the file of what each element was made from.
    let mut sources: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut name = |id: &str, e: &Element| {
        sources.entry(id.to_string()).or_default().push(e.id);
        if !e.name.trim().is_empty() {
            names.insert(id.to_string(), e.name.trim().to_string());
        }
    };
    // A glazed wall that is one piece in the file, as OpenBIM Editor writes it.
    let mut whole_glazed = 0;
    for e in elements.iter().filter(|e| e.kind == "IFCCURTAINWALL") {
        match fit_whole_glazing(&e.points) {
            Some(w) => {
                walls.push(w);
                wall_source.push(e);
                whole_glazed += 1;
            }
            None => leave(&e.kind),
        }
    }
    // Others come as loose panels and mullions: the panels of one plane side by side are one curtain wall.
    let panels: Vec<&Element> = elements.iter().filter(|e| e.kind == "IFCPLATE").collect();
    let (runs, taken) = fit_glazing(&panels);
    let mut glazed_walls = runs.len();
    for (w, first) in runs {
        walls.push(w);
        wall_source.push(panels[first]);
    }
    // A door set in the glazing itself, with glass beside it and no wall around it: it gets a frame to stand in.
    let mut frames: Vec<(WallFit, &Element)> = vec![];
    for e in elements.iter().filter(|e| e.kind == "IFCDOOR") {
        let (x, y, z) = (range(e.points.iter().map(|p| p[0])), range(e.points.iter().map(|p| p[1])), range(e.points.iter().map(|p| p[2])));
        let stand = stand_of(e);
        if walls.iter().any(|w| host_at(w, &stand).is_some()) {
            continue;
        }
        let along_x = x.1 - x.0 > y.1 - y.0;
        let (mut u, at) = if along_x { (x, (y.0 + y.1) / 2.0) } else { (y, (x.0 + x.1) / 2.0) };
        let mut beside = false;
        for w in walls[walls.len() - glazed_walls..].iter() {
            let (a, b) = if along_x { ((w.a.0, w.b.0), (w.a.1, w.b.1)) } else { ((w.a.1, w.b.1), (w.a.0, w.b.0)) };
            if (b.0 - at).abs() > 0.3 || (b.1 - at).abs() > 0.3 {
                continue; // another plane
            }
            let (low, high) = (a.0.min(a.1), a.0.max(a.1));
            if (0.0..0.45).contains(&(u.0 - high)) {
                u.0 = high;
                beside = true;
            } else if (0.0..0.45).contains(&(low - u.1)) {
                u.1 = low;
                beside = true;
            }
        }
        if beside {
            let ends = if along_x { ((u.0, at), (u.1, at)) } else { ((at, u.0), (at, u.1)) };
            frames.push((WallFit { a: ends.0, b: ends.1, thickness: 0.1, base: z.0, height: z.1 - z.0 + 0.05, bulge: None, joined: [false, false], glazed: None, whole: false }, e));
        }
    }
    glazed_walls += frames.len();
    for (w, e) in frames {
        walls.push(w);
        wall_source.push(e);
    }
    // The mullions and panels that are part of those walls are not left out.
    let in_glazing: std::collections::BTreeSet<u32> = elements
        .iter()
        .filter(|e| matches!(e.kind.as_str(), "IFCMEMBER" | "IFCPLATE"))
        .filter(|e| {
            let (x, y, z) = centre(&e.points);
            walls[walls.len() - glazed_walls..].iter().any(|w| on_wall(w, x, y, z)) || panels.iter().enumerate().any(|(i, p)| taken.contains(&i) && p.id == e.id)
        })
        .map(|e| e.id)
        .collect();
    join_walls(&mut walls);
    for (w, e) in curved {
        walls.push(w);
        wall_source.push(e);
    }
    let mut slabs: Vec<(Vec<(f64, f64)>, f64, f64, Vec<Vec<(f64, f64)>>)> = vec![];
    let mut slab_source: Vec<&Element> = vec![];
    for e in elements.iter().filter(|e| e.kind == "IFCSLAB") {
        match fit_slab(&e.points) {
            Some(fit) => {
                slabs.push(fit);
                slab_source.push(e);
            }
            None => leave(&e.kind),
        }
    }

    // Levels are where the walls stand; with no walls, where the floors' tops are.
    let mut heights: Vec<f64> = if walls.is_empty() { slabs.iter().map(|s| s.1).collect() } else { walls.iter().filter(|w| w.glazed.is_none()).map(|w| w.base).collect() };
    heights.sort_by(f64::total_cmp);
    let storey_at = |h: f64| storeys.iter().filter(|s| (s.1 - h).abs() < 0.3).min_by(|a, b| (a.1 - h).abs().total_cmp(&(b.1 - h).abs()));
    let mut levels: Vec<f64> = vec![];
    for h in heights {
        match levels.last_mut() {
            Some(last) if h - *last <= 0.5 => {
                // A wall that starts a little under a storey, such as one between a basement's ceiling and the floor above, does not
                // stand in for that storey.
                if storey_at(*last).is_none() && storey_at(h).is_some() {
                    *last = round(h);
                }
            }
            _ => levels.push(round(h)),
        }
    }
    // Where a wall starts at a height the file has no storey for, such as a beam over glazing, it belongs to the storey under it.
    if let Some(first) = levels.iter().position(|h| storey_at(*h).is_some()) {
        levels = levels.iter().enumerate().filter(|(i, h)| *i <= first || storey_at(**h).is_some()).map(|(_, h)| *h).collect();
    }
    if levels.is_empty() {
        levels.push(0.0);
    }
    let level_of = |z: f64| (0..levels.len()).min_by(|a, b| (levels[*a] - z).abs().total_cmp(&(levels[*b] - z).abs())).unwrap_or(0);
    // A wall stands on the level it starts at; one that starts part-way up belongs to the level under it.
    let wall_level = |w: &WallFit| {
        let at = Some(level_of(w.base)).filter(|i| (levels[*i] - w.base).abs() < 0.5).or_else(|| (0..levels.len()).rev().find(|i| levels[*i] <= w.base)).unwrap_or(0);
        // One that ends where that level's floor is, such as a beam under it, belongs to the storey below.
        if at > 0 && w.base < levels[at] - 0.05 && w.base + w.height < levels[at] + 0.05 { at - 1 } else { at }
    };
    let level_name = |i: usize| storey_at(levels[i]).map(|s| s.0.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Level {}", i + 1));
    let level_id = |i: usize| format!("ifc-level-{}", i + 1);
    let level_height = |i: usize| {
        let tallest = walls.iter().filter(|w| wall_level(w) == i).map(|w| w.height).fold(0.0, f64::max);
        round(if i + 1 < levels.len() { levels[i + 1] - levels[i] } else if tallest > 0.0 { tallest } else { 3.0 })
    };

    let point = |p: (f64, f64)| serde_json::json!({ "x": round(p.0), "y": round(p.1) });
    // A wall type for each kind of wall in the file: those of one thickness with one type name share it.
    let mut types: Vec<serde_json::Value> = vec![];
    let mut type_ids: BTreeMap<(String, i64), String> = BTreeMap::new();
    let mut type_of = |e: &Element, thickness: f64| -> String {
        let mm = (thickness * 1000.0).round() as i64;
        let given = e.type_name.trim().to_string();
        type_ids
            .entry((given.clone(), mm))
            .or_insert_with(|| {
                let id = format!("ifc-walltype-{}", types.len() + 1);
                let name = if given.is_empty() { format!("Imported {mm}") } else if given.contains(&mm.to_string()) { given.clone() } else { format!("{given} {mm}") };
                // Its layers as the file gives them, if they add up to the wall measured; otherwise one layer of its thickness.
                let total: f64 = e.layers.iter().map(|l| l.1).sum();
                let layers: Vec<serde_json::Value> = if e.layers.len() > 1 && (total - thickness).abs() < 0.02 {
                    let core = e.layers.iter().map(|l| l.1).fold(0.0, f64::max);
                    e.layers
                        .iter()
                        .map(|(material, t)| {
                            // The editor's own material of that kind, by the name the file gives.
                            let lower = material.to_lowercase();
                            let known = [("brick", "brick"), ("block", "brick"), ("masonry", "brick"), ("concrete", "concrete"), ("steel", "steel"), ("metal", "steel"), ("timber", "softwood"), ("wood", "softwood"), ("ply", "plywood")];
                            let id = known.iter().find(|(word, _)| lower.contains(word)).map_or("plaster", |(_, id)| id);
                            serde_json::json!({ "function": if (t - core).abs() < 1e-9 { "Structure" } else { "Finish 1" }, "materialId": id, "thickness": round(*t), "core": (t - core).abs() < 1e-9 })
                        })
                        .collect()
                } else {
                    vec![serde_json::json!({ "function": "Structure", "materialId": "plaster", "thickness": round(thickness), "core": true })]
                };
                types.push(serde_json::json!({ "id": id, "kind": "wall", "name": name, "function": "Exterior", "layers": layers }));
                id
            })
            .clone()
    };
    let wall_json: Vec<serde_json::Value> = walls
        .iter()
        .enumerate()
        .map(|(i, w)| {
            name(&format!("ifc-wall-{}", i + 1), wall_source[i]);
            let type_id = if w.glazed.is_some() { None } else { Some(type_of(wall_source[i], w.thickness)) };
            let level = wall_level(w);
            let mut v = serde_json::json!({
                "id": format!("ifc-wall-{}", i + 1), "levelId": level_id(level),
                "ax": round(w.a.0), "ay": round(w.a.1), "bx": round(w.b.0), "by": round(w.b.1),
                "thickness": round(w.thickness), "height": round(w.height), "type": type_id,
            });
            let offset = round(w.base - levels[level]);
            if offset.abs() > 1e-4 {
                v["baseOffset"] = offset.into();
            }
            if let Some((u, up)) = w.glazed {
                v["curtain"] = serde_json::json!({ "u": round(u), "v": round(up), "mullion": 0.05 });
            }
            if let Some(bulge) = w.bulge {
                v["bulge"] = round(bulge).into();
            }
            // An end that meets no other wall stops where its body does.
            match w.joined {
                [false, false] => v["unjoined"] = "both".into(),
                [false, true] => v["unjoined"] = "a".into(),
                [true, false] => v["unjoined"] = "b".into(),
                _ => {}
            }
            v
        })
        .collect();

    // A door or window belongs to the wall it stands in: the nearest one whose body it is within.
    let mut openings: Vec<serde_json::Value> = vec![];
    let (mut doors, mut windows) = (0, 0);
    for e in elements.iter().filter(|e| matches!(e.kind.as_str(), "IFCDOOR" | "IFCWINDOW")) {
        let size = if e.hole.is_empty() { &e.points } else { &e.hole };
        let (z0, z1) = range(size.iter().map(|p| p[2]));
        let mut host: Option<(f64, usize, f64, (f64, f64))> = None;
        let stand = stand_of(e);
        for (i, w) in walls.iter().enumerate() {
            if let Some((across, along, d)) = host_at(w, &stand).filter(|h| host.as_ref().is_none_or(|best| h.0 < best.0)) {
                host = Some((across, i, along, d));
            }
        }
        let Some((_, i, along, d)) = host else {
            leave(&e.kind);
            continue;
        };
        let w = &walls[i];
        let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
        let (u0, u1) = range(size.iter().map(|p| p[0] * d.0 + p[1] * d.1));
        // Where the hole is; the wall's line is in the same axes.
        let along = if e.hole.is_empty() || w.bulge.is_some() { along } else { (u0 + u1) / 2.0 - (w.a.0 * d.0 + w.a.1 * d.1) };
        // In a glazed wall the opening is what the posts on both sides of it leave: its own shape has trim beyond that.
        let framed = if w.whole && e.hole.is_empty() { frame_round(w, &wall_source[i].points, along) } else { None };
        let (along, u0, u1, z1) = framed.map_or((along, u0, u1, z1), |(low, high, top)| ((low + high) / 2.0, low, high, top));
        let width = (u1 - u0).min(len - 0.02);
        let sill = (z0 - w.base).max(0.0);
        let height = (z1 - z0).min(w.height - sill);
        if width < 0.05 || height < 0.05 {
            leave(&e.kind);
            continue;
        }
        let is_door = e.kind == "IFCDOOR";
        name(&format!("ifc-{}-{}", if is_door { "door" } else { "window" }, openings.len() + 1), e);
        if is_door {
            doors += 1;
        } else {
            windows += 1;
        }
        openings.push(serde_json::json!({
            "id": format!("ifc-{}-{}", if is_door { "door" } else { "window" }, openings.len() + 1), "wallId": format!("ifc-wall-{}", i + 1),
            "kind": if is_door { "door" } else { "window" },
            "offset": round(along.clamp(width / 2.0, len - width / 2.0)), "width": round(width), "height": round(height), "sill": round(sill),
        }));
    }

    // A hole with nothing in it: a way through, or the place where a glazed wall is set into this one.
    for e in elements.iter().filter(|e| e.kind == "IFCOPENINGELEMENT") {
        let Some(i) = wall_source.iter().position(|s| Some(s.id) == e.cut_into).filter(|i| walls[*i].bulge.is_none()) else { continue };
        let w = &walls[i];
        let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
        let d = ((w.b.0 - w.a.0) / len, (w.b.1 - w.a.1) / len);
        let along = |x: f64, y: f64| (x - w.a.0) * d.0 + (y - w.a.1) * d.1;
        let (u0, u1) = range(e.points.iter().map(|p| along(p[0], p[1])));
        let (z0, z1) = range(e.points.iter().map(|p| p[2]));
        let (u0, u1, z0, z1) = (u0.max(0.0), u1.min(len), z0.max(w.base), z1.min(w.base + w.height));
        // Narrower ones are only where walls are trimmed against each other.
        if u1 - u0 < 0.3 || z1 - z0 < 0.05 {
            continue;
        }
        let glazed = walls.iter().filter(|g| g.glazed.is_some()).any(|g| {
            let (x, y) = ((g.a.0 + g.b.0) / 2.0, (g.a.1 + g.b.1) / 2.0);
            let across = (-(x - w.a.0) * d.1 + (y - w.a.1) * d.0).abs();
            across < 0.4 && (u0..u1).contains(&along(x, y))
        });
        let way = !glazed && z0 - w.base < 0.15 && z1 - z0 > 1.8;
        openings.push(serde_json::json!({
            "id": format!("ifc-opening-{}", openings.len() + 1), "wallId": format!("ifc-wall-{}", i + 1), "kind": if way { "door" } else { "window" },
            "type": if way { "door-opening-1000" } else { "window-opening-1000" },
            "offset": round((u0 + u1) / 2.0), "width": round(u1 - u0), "height": round(z1 - z0), "sill": round(z0 - w.base),
        }));
    }

    let mut slab_json: Vec<serde_json::Value> = slabs
        .iter()
        .enumerate()
        .map(|(i, (outline, top, thickness, _))| {
            name(&format!("ifc-slab-{}", i + 1), slab_source[i]);
            // A floor's top is at its level. One sitting on the top of the highest walls is that level's flat roof.
            let level = level_of(*top);
            let last = levels.len() - 1;
            let roof = (top - thickness - (levels[last] + level_height(last))).abs() < 0.3 && (levels[level] - top).abs() > 0.3;
            serde_json::json!({
                "id": format!("ifc-slab-{}", i + 1), "levelId": level_id(if roof { last } else { level }), "kind": if roof { "roof" } else { "floor" },
                "points": outline.iter().map(|p| point(*p)).collect::<Vec<_>>(), "thickness": round(*thickness), "pitch": 0,
            })
        })
        .collect();

    // A hole through a floor becomes a shaft opening on that floor's level.
    let mut shafts: Vec<serde_json::Value> = vec![];
    for (_, top, _, holes) in &slabs {
        for hole in holes {
            shafts.push(serde_json::json!({
                "id": format!("ifc-shaft-{}", shafts.len() + 1), "levelId": level_id(level_of(*top)),
                "points": hole.iter().map(|p| point(*p)).collect::<Vec<_>>(),
            }));
        }
    }
    // Roofs sit on the walls of the level whose top their eaves are nearest.
    let top_level = |z: f64| (0..levels.len()).min_by(|a, b| (levels[*a] + level_height(*a) - z).abs().total_cmp(&(levels[*b] + level_height(*b) - z).abs())).unwrap_or(0);
    let mut roofs = 0;
    for e in elements.iter().filter(|e| e.kind == "IFCROOF") {
        let Some(roof) = fit_roof(&e.points) else {
            leave(&e.kind);
            continue;
        };
        roofs += 1;
        let id = format!("ifc-roof-{roofs}");
        name(&id, e);
        let mut v = serde_json::json!({
            "id": id, "levelId": level_id(top_level(roof.eaves)), "kind": "roof",
            "points": roof.outline.iter().map(|p| point(*p)).collect::<Vec<_>>(),
            "thickness": if roof.pitch > 0.0 { 0.2 } else { round(roof.rise.clamp(0.05, 1.0)) }, "pitch": round(roof.pitch),
        });
        if roof.gable {
            v["shape"] = "gable".into();
        }
        slab_json.push(v);
    }

    // A level's floor is the highest level at or below a height.
    let under = |z: f64| (0..levels.len()).rev().find(|i| levels[*i] <= z + 0.05).unwrap_or(0);
    let mut stairs: Vec<serde_json::Value> = vec![];
    for e in elements.iter().filter(|e| matches!(e.kind.as_str(), "IFCSTAIR" | "IFCSTAIRFLIGHT")) {
        // A stair whose line of travel turns comes back sketched along that line, flight by flight.
        if let Some((corners, width, foot)) = fit_turning_stair(&e.points) {
            let id = format!("ifc-stair-{}", stairs.len() + 1);
            name(&id, e);
            let rest: Vec<serde_json::Value> = corners[2..].iter().map(|c| serde_json::json!({ "x": round(c.0), "y": round(c.1) })).collect();
            stairs.push(serde_json::json!({ "id": id, "levelId": level_id(under(foot)), "ax": round(corners[0].0), "ay": round(corners[0].1), "bx": round(corners[1].0), "by": round(corners[1].1), "width": round(width), "path": rest }));
            continue;
        }
        let Some((a, b, width, foot)) = fit_stair(&e.points) else {
            leave(&e.kind);
            continue;
        };
        let id = format!("ifc-stair-{}", stairs.len() + 1);
        name(&id, e);
        stairs.push(serde_json::json!({ "id": id, "levelId": level_id(under(foot)), "ax": round(a.0), "ay": round(a.1), "bx": round(b.0), "by": round(b.1), "width": round(width) }));
    }
    // A ramp is measured like a stair: the way it climbs, its width, and how high it goes.
    let mut ramps: Vec<serde_json::Value> = vec![];
    for e in elements.iter().filter(|e| matches!(e.kind.as_str(), "IFCRAMP" | "IFCRAMPFLIGHT")) {
        let (z0, z1) = range(e.points.iter().map(|p| p[2]));
        let Some((a, b, width, foot)) = fit_climb(&e.points, 0.01).filter(|_| z1 - z0 > 0.02) else {
            leave(&e.kind);
            continue;
        };
        let id = format!("ifc-ramp-{}", ramps.len() + 1);
        name(&id, e);
        ramps.push(serde_json::json!({ "id": id, "levelId": level_id(under(foot)), "ax": round(a.0), "ay": round(a.1), "bx": round(b.0), "by": round(b.1), "width": round(width), "rise": round(z1 - z0) }));
    }
    // A railing is a line and a height; a pad footing a box under the floor.
    let mut railings: Vec<serde_json::Value> = vec![];
    for e in elements.iter().filter(|e| e.kind == "IFCRAILING") {
        let Some(rail) = fit_wall(&e.points).filter(|r| r.thickness <= 0.4 && r.height <= 2.0) else {
            leave(&e.kind);
            continue;
        };
        let id = format!("ifc-railing-{}", railings.len() + 1);
        name(&id, e);
        railings.push(serde_json::json!({ "id": id, "levelId": level_id(under(rail.base)), "ax": round(rail.a.0), "ay": round(rail.a.1), "bx": round(rail.b.0), "by": round(rail.b.1), "height": round(rail.height) }));
    }
    let mut footings: Vec<serde_json::Value> = vec![];
    for e in elements.iter().filter(|e| e.kind == "IFCFOOTING") {
        let (x0, x1) = range(e.points.iter().map(|p| p[0]));
        let (y0, y1) = range(e.points.iter().map(|p| p[1]));
        let (z0, z1) = range(e.points.iter().map(|p| p[2]));
        // A pad is about as long as it is wide; a strip under a wall is left for now.
        if x1 - x0 < 0.05 || y1 - y0 < 0.05 || z1 - z0 < 0.05 || (x1 - x0).max(y1 - y0) > 4.0 * (x1 - x0).min(y1 - y0) {
            leave(&e.kind);
            continue;
        }
        let id = format!("ifc-footing-{}", footings.len() + 1);
        name(&id, e);
        footings.push(serde_json::json!({ "id": id, "levelId": level_id(level_of(z1)), "x": round((x0 + x1) / 2.0), "y": round((y0 + y1) / 2.0), "width": round(x1 - x0), "depth": round(y1 - y0), "thickness": round(z1 - z0) }));
    }
    let mut members: Vec<serde_json::Value> = vec![];
    for e in elements.iter().filter(|e| e.kind == "IFCBEAM") {
        // A beam is measured like a wall: its line along the middle of its body, its width across and its depth.
        let Some(beam) = fit_wall(&e.points).filter(|b| b.thickness <= 1.5 && b.height <= 2.5) else {
            leave(&e.kind);
            continue;
        };
        let id = format!("ifc-beam-{}", members.len() + 1);
        name(&id, e);
        let level = under(beam.base);
        members.push(serde_json::json!({
            "id": id, "levelId": level_id(level), "role": "beam", "ax": round(beam.a.0), "ay": round(beam.a.1), "bx": round(beam.b.0), "by": round(beam.b.1),
            "width": round(beam.thickness), "depth": round(beam.height), "offset": round(beam.base + beam.height / 2.0 - levels[level]),
        }));
    }

    let mut columns: Vec<serde_json::Value> = vec![];
    for e in elements.iter().filter(|e| e.kind == "IFCCOLUMN") {
        let (x0, x1) = range(e.points.iter().map(|p| p[0]));
        let (y0, y1) = range(e.points.iter().map(|p| p[1]));
        let (z0, z1) = range(e.points.iter().map(|p| p[2]));
        if x1 - x0 < 0.02 || y1 - y0 < 0.02 || z1 - z0 < 0.1 {
            leave(&e.kind);
            continue;
        }
        name(&format!("ifc-column-{}", columns.len() + 1), e);
        columns.push(serde_json::json!({
            "id": format!("ifc-column-{}", columns.len() + 1), "levelId": level_id(level_of(z0)),
            "x": round((x0 + x1) / 2.0), "y": round((y0 + y1) / 2.0), "width": round(x1 - x0), "depth": round(y1 - y0), "height": round(z1 - z0),
        }));
    }
    for e in elements {
        if !matches!(e.kind.as_str(), "IFCSPACE" | "IFCOPENINGELEMENT" | "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCCURTAINWALL" | "IFCSLAB" | "IFCDOOR" | "IFCWINDOW" | "IFCCOLUMN" | "IFCROOF" | "IFCSTAIR" | "IFCSTAIRFLIGHT" | "IFCBEAM" | "IFCRAMP" | "IFCRAMPFLIGHT" | "IFCRAILING" | "IFCFOOTING") {
            if !in_glazing.contains(&e.id) {
                leave(&e.kind);
            }
        }
    }

    // Rooms as the file outlines them, for those that have a name.
    let rooms: Vec<serde_json::Value> = elements
        .iter()
        .filter(|e| e.kind == "IFCSPACE" && !e.name.trim().is_empty())
        .enumerate()
        .map(|(i, e)| {
            let base = range(e.points.iter().map(|p| p[2])).0;
            let outline = fit_slab(&e.points).map(|s| s.0).unwrap_or_else(|| {
                let (x, y) = (range(e.points.iter().map(|p| p[0])), range(e.points.iter().map(|p| p[1])));
                vec![(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)]
            });
            serde_json::json!({ "id": format!("ifc-room-{}", i + 1), "levelId": level_id(level_of(base)), "name": e.name.trim(), "points": outline.iter().map(|p| point(*p)).collect::<Vec<_>>() })
        })
        .collect();
    let level_json: Vec<serde_json::Value> = (0..levels.len())
        .map(|i| serde_json::json!({ "id": level_id(i), "name": level_name(i), "elevation": levels[i], "height": level_height(i) }))
        .collect();
    // A glazed wall was made from every panel and mullion on it.
    for e in elements.iter().filter(|e| in_glazing.contains(&e.id)) {
        let (x, y, z) = centre(&e.points);
        // At a corner it can be near two: it belongs to the one whose line it is closest to, and never to a second.
        let off = |w: &WallFit| (-(x - w.a.0) * (w.b.1 - w.a.1) + (y - w.a.1) * (w.b.0 - w.a.0)).abs() / (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1).max(1e-9);
        if sources.values().any(|from| from.contains(&e.id)) {
            continue;
        }
        let near = walls.iter().enumerate().filter(|(_, w)| w.glazed.is_some() && on_wall(w, x, y, z)).min_by(|a, b| off(a.1).total_cmp(&off(b.1)));
        if let Some((i, _)) = near {
            let from = sources.entry(format!("ifc-wall-{}", i + 1)).or_default();
            if !from.contains(&e.id) {
                from.push(e.id);
            }
        }
    }
    let mut project = serde_json::json!({
        "version": 1, "name": project_name, "levels": level_json, "walls": wall_json, "openings": openings, "slabs": slab_json,
        "columns": columns, "stairs": stairs, "ramps": ramps, "railings": railings, "footings": footings, "members": members, "shafts": shafts, "rooms": rooms, "types": types,
    });
    if !names.is_empty() {
        project["parameters"] = serde_json::json!([{ "id": "ifc-name", "name": "IFC name", "category": "all", "kind": "text" }]);
        project["values"] = names.iter().map(|(id, n)| (id.clone(), serde_json::json!({ "ifc-name": n }))).collect::<serde_json::Map<_, _>>().into();
    }
    serde_json::json!({
        "project": project,
        "made": { "levels": levels.len(), "walls": walls.len() - glazed_walls - whole_glazed, "curtainWalls": glazed_walls + whole_glazed, "rooms": rooms.len(), "doors": doors, "windows": windows, "slabs": slabs.len(), "shafts": shafts.len(), "roofs": roofs, "stairs": stairs.len(), "ramps": ramps.len(), "railings": railings.len(), "footings": footings.len(), "beams": members.len(), "columns": columns.len(), "wallTypes": types.len(), "names": names.len() },
        "left": left, "sources": sources,
    })
    .to_string()
}
