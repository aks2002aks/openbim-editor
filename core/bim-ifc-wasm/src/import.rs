//! Making editable elements from an IFC file: walls, floors, doors, windows and
//! columns are measured from their shapes and written as a project the editor
//! can open. What cannot be measured that way is counted and left out.
//!
//! The plan's axes are the file's x and minus its y; heights are its z.

use std::collections::BTreeMap;

type P3 = [f64; 3];

/// One element of the file: its IFC type and its triangles' corners, in the plan's axes.
pub struct Element {
    pub kind: String,
    pub points: Vec<P3>,
}

struct WallFit {
    a: (f64, f64),
    b: (f64, f64),
    thickness: f64,
    base: f64,
    height: f64,
    /// Whether each end was moved onto another wall's line, and so joins it.
    joined: [bool; 2],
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
    Some(WallFit { a: at(u0), b: at(u1), thickness, base: z0, height, joined: [false, false] })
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

/// A flat slab from its shape: the outline of its top, its top's height and its thickness.
fn fit_slab(points: &[P3]) -> Option<(Vec<(f64, f64)>, f64, f64)> {
    let (z0, z1) = range(points.iter().map(|p| p[2]));
    let thickness = z1 - z0;
    if !(0.01..=1.5).contains(&thickness) {
        return None;
    }
    // The edges of the top that belong to one triangle only are its outline.
    let key = |p: &P3| ((p[0] * 1000.0).round() as i64, (p[1] * 1000.0).round() as i64);
    let mut edges: BTreeMap<((i64, i64), (i64, i64)), u32> = BTreeMap::new();
    for t in points.chunks_exact(3).filter(|t| t.iter().all(|p| p[2] > z1 - 1e-3)) {
        for k in 0..3 {
            let (p, q) = (key(&t[k]), key(&t[(k + 1) % 3]));
            if p != q {
                *edges.entry(if p < q { (p, q) } else { (q, p) }).or_default() += 1;
            }
        }
    }
    let mut next: BTreeMap<(i64, i64), Vec<(i64, i64)>> = BTreeMap::new();
    for ((p, q), _) in edges.iter().filter(|(_, n)| **n == 1) {
        next.entry(*p).or_default().push(*q);
        next.entry(*q).or_default().push(*p);
    }
    // Walk each closed run; the largest is the outline, the others are holes and are left out.
    let mut seen: std::collections::BTreeSet<(i64, i64)> = Default::default();
    let mut outline: Vec<(f64, f64)> = vec![];
    let mut largest = 0.0;
    let starts: Vec<(i64, i64)> = next.keys().copied().collect();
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
        if area > largest {
            (largest, outline) = (area, pts);
        }
    }
    // Points along a straight side add nothing.
    let n = outline.len();
    let kept: Vec<(f64, f64)> = (0..n)
        .filter(|&i| {
            let (p, c, q) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
            ((c.0 - p.0) * (q.1 - c.1) - (c.1 - p.1) * (q.0 - c.0)).abs() > 1e-6
        })
        .map(|i| outline[i])
        .collect();
    (kept.len() >= 3 && largest > 0.01).then_some((kept, z1, thickness))
}

/// The project made from a file's elements, with what was made and what was left out:
/// `{"project": {...}, "made": {"walls": n, ...}, "left": {"IFCROOF": n, ...}}`.
pub fn build(elements: &[Element], name: &str) -> String {
    let mut left: BTreeMap<String, u32> = BTreeMap::new();
    let mut leave = |kind: &str| *left.entry(kind.to_string()).or_default() += 1;

    let mut walls: Vec<WallFit> = vec![];
    for e in elements.iter().filter(|e| matches!(e.kind.as_str(), "IFCWALL" | "IFCWALLSTANDARDCASE")) {
        match fit_wall(&e.points) {
            Some(w) => walls.push(w),
            None => leave(&e.kind),
        }
    }
    join_walls(&mut walls);
    let slabs: Vec<(Vec<(f64, f64)>, f64, f64)> = elements
        .iter()
        .filter(|e| e.kind == "IFCSLAB")
        .filter_map(|e| {
            let fit = fit_slab(&e.points);
            if fit.is_none() {
                leave(&e.kind);
            }
            fit
        })
        .collect();

    // Levels are where the walls stand; with no walls, where the floors' tops are.
    let mut heights: Vec<f64> = if walls.is_empty() { slabs.iter().map(|s| s.1).collect() } else { walls.iter().map(|w| w.base).collect() };
    heights.sort_by(f64::total_cmp);
    let mut levels: Vec<f64> = vec![];
    for h in heights {
        if levels.last().is_none_or(|last| h - last > 0.5) {
            levels.push(round(h));
        }
    }
    if levels.is_empty() {
        levels.push(0.0);
    }
    let level_of = |z: f64| (0..levels.len()).min_by(|a, b| (levels[*a] - z).abs().total_cmp(&(levels[*b] - z).abs())).unwrap_or(0);
    let level_id = |i: usize| format!("ifc-level-{}", i + 1);
    let level_height = |i: usize| {
        let tallest = walls.iter().filter(|w| level_of(w.base) == i).map(|w| w.height).fold(0.0, f64::max);
        round(if i + 1 < levels.len() { levels[i + 1] - levels[i] } else if tallest > 0.0 { tallest } else { 3.0 })
    };

    let point = |p: (f64, f64)| serde_json::json!({ "x": round(p.0), "y": round(p.1) });
    let wall_json: Vec<serde_json::Value> = walls
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let level = level_of(w.base);
            let mut v = serde_json::json!({
                "id": format!("ifc-wall-{}", i + 1), "levelId": level_id(level),
                "ax": round(w.a.0), "ay": round(w.a.1), "bx": round(w.b.0), "by": round(w.b.1),
                "thickness": round(w.thickness), "height": round(w.height),
            });
            let offset = round(w.base - levels[level]);
            if offset.abs() > 1e-4 {
                v["baseOffset"] = offset.into();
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
        let (x0, x1) = range(e.points.iter().map(|p| p[0]));
        let (y0, y1) = range(e.points.iter().map(|p| p[1]));
        let (z0, z1) = range(e.points.iter().map(|p| p[2]));
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let mut host: Option<(f64, usize, f64, (f64, f64))> = None;
        for (i, w) in walls.iter().enumerate() {
            let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
            if len < 0.05 || z0 > w.base + w.height || z1 < w.base {
                continue;
            }
            let d = ((w.b.0 - w.a.0) / len, (w.b.1 - w.a.1) / len);
            let along = (cx - w.a.0) * d.0 + (cy - w.a.1) * d.1;
            let across = (-(cx - w.a.0) * d.1 + (cy - w.a.1) * d.0).abs();
            if along > 0.0 && along < len && across < w.thickness / 2.0 + 0.25 && host.as_ref().is_none_or(|h| across < h.0) {
                host = Some((across, i, along, d));
            }
        }
        let Some((_, i, along, d)) = host else {
            leave(&e.kind);
            continue;
        };
        let w = &walls[i];
        let len = (w.b.0 - w.a.0).hypot(w.b.1 - w.a.1);
        let (u0, u1) = range(e.points.iter().map(|p| p[0] * d.0 + p[1] * d.1));
        let width = (u1 - u0).min(len - 0.02);
        let sill = (z0 - w.base).max(0.0);
        let height = (z1 - z0).min(w.height - sill);
        if width < 0.05 || height < 0.05 {
            leave(&e.kind);
            continue;
        }
        let is_door = e.kind == "IFCDOOR";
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

    let slab_json: Vec<serde_json::Value> = slabs
        .iter()
        .enumerate()
        .map(|(i, (outline, top, thickness))| {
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

    let mut columns: Vec<serde_json::Value> = vec![];
    for e in elements.iter().filter(|e| e.kind == "IFCCOLUMN") {
        let (x0, x1) = range(e.points.iter().map(|p| p[0]));
        let (y0, y1) = range(e.points.iter().map(|p| p[1]));
        let (z0, z1) = range(e.points.iter().map(|p| p[2]));
        if x1 - x0 < 0.02 || y1 - y0 < 0.02 || z1 - z0 < 0.1 {
            leave(&e.kind);
            continue;
        }
        columns.push(serde_json::json!({
            "id": format!("ifc-column-{}", columns.len() + 1), "levelId": level_id(level_of(z0)),
            "x": round((x0 + x1) / 2.0), "y": round((y0 + y1) / 2.0), "width": round(x1 - x0), "depth": round(y1 - y0), "height": round(z1 - z0),
        }));
    }
    for e in elements {
        if !matches!(e.kind.as_str(), "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCSLAB" | "IFCDOOR" | "IFCWINDOW" | "IFCCOLUMN") {
            leave(&e.kind);
        }
    }

    let level_json: Vec<serde_json::Value> = (0..levels.len())
        .map(|i| serde_json::json!({ "id": level_id(i), "name": format!("Level {}", i + 1), "elevation": levels[i], "height": level_height(i) }))
        .collect();
    serde_json::json!({
        "project": { "version": 1, "name": name, "levels": level_json, "walls": wall_json, "openings": openings, "slabs": slab_json, "columns": columns },
        "made": { "levels": levels.len(), "walls": walls.len(), "doors": doors, "windows": windows, "slabs": slabs.len(), "columns": columns.len() },
        "left": left,
    })
    .to_string()
}
