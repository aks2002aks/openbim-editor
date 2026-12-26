//! Shapes worked out from the model: wall centre lines, stair steps, roof
//! faces, areas, and the boxes components are built from.

use crate::model::{Point, Wall};

/// Area of a boundary in square metres.
pub fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    twice.abs() / 2.0
}

/// Length around a boundary in metres.
pub fn polygon_perimeter(points: &[Point]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            (b.x - a.x).hypot(b.y - a.y)
        })
        .sum()
}

/// A regular polygon: `sides` corners on a circle about `centre` through `corner`.
pub fn regular_polygon(centre: Point, corner: Point, sides: u32) -> Vec<Point> {
    let sides = sides.clamp(3, 128);
    let radius = (corner.x - centre.x).hypot(corner.y - centre.y);
    let first = (corner.y - centre.y).atan2(corner.x - centre.x);
    (0..sides)
        .map(|i| {
            let a = first + std::f64::consts::TAU * f64::from(i) / f64::from(sides);
            Point { x: centre.x + radius * a.cos(), y: centre.y + radius * a.sin() }
        })
        .collect()
}

/// Where a wall's body runs, as (ax, ay, bx, by): its drawn line moved half a
/// thickness when that line is one of its faces. The exterior is to the left
/// of the wall's direction.
pub fn wall_centre(wall: &Wall) -> (f64, f64, f64, f64) {
    let (ax, ay, bx, by) = (wall.ax, wall.ay, wall.bx, wall.by);
    // How far the drawn line is from the exterior face, against the middle of the wall.
    let core = wall.core.unwrap_or([0.0, wall.thickness]);
    let shift = match wall.location {
        Some(1) => -wall.thickness / 2.0,
        Some(2) => wall.thickness / 2.0,
        Some(3) => (core[0] + core[1]) / 2.0 - wall.thickness / 2.0,
        Some(4) => core[0] - wall.thickness / 2.0,
        Some(5) => core[1] - wall.thickness / 2.0,
        _ => return (ax, ay, bx, by),
    };
    let len = match (bx - ax).hypot(by - ay) {
        l if l > 0.0 => l,
        _ => 1.0,
    };
    let nx = (by - ay) / len * shift;
    let ny = -(bx - ax) / len * shift;
    (ax + nx, ay + ny, bx + nx, by + ny)
}

/// A curved wall's centre line as a run of points along its arc, or None for a straight wall.
pub fn wall_arc(wall: &Wall) -> Option<Vec<Point>> {
    let s = wall.bulge.filter(|s| s.abs() > 1e-4)?;
    let (ax, ay, bx, by) = wall_centre(wall);
    let (a, b) = (Point { x: ax, y: ay }, Point { x: bx, y: by });
    let chord = a.distance(b);
    if chord < 0.01 {
        return None;
    }
    let half = chord / 2.0;
    let (ux, uy) = ((b.x - a.x) / chord, (b.y - a.y) / chord);
    // The wall's left: the side its exterior is on.
    let (nx, ny) = (uy, -ux);
    let radius = (half * half + s * s) / (2.0 * s.abs());
    let mid = Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 };
    // The centre is on the far side of the chord from the bulge (the near side, past a half circle).
    let back = s.signum() * (s.abs() - radius);
    let centre = Point { x: mid.x + nx * back, y: mid.y + ny * back };
    let peak = Point { x: mid.x + nx * s, y: mid.y + ny * s };
    let half_angle = half.atan2(radius - s.abs());
    let turned = |from: Point, angle: f64| {
        let (dx, dy) = (from.x - centre.x, from.y - centre.y);
        Point { x: centre.x + dx * angle.cos() - dy * angle.sin(), y: centre.y + dx * angle.sin() + dy * angle.cos() }
    };
    // Whichever way round from a passes the peak.
    let sign = if turned(a, half_angle).distance(peak) < turned(a, -half_angle).distance(peak) { 1.0 } else { -1.0 };
    let steps = ((2.0 * half_angle * radius / 0.3).ceil() as usize).clamp(8, 64);
    Some((0..=steps).map(|i| turned(a, sign * 2.0 * half_angle * i as f64 / steps as f64)).collect())
}

/// A wall's centre line as a run of points: its arc if it is curved, else its two ends.
pub fn wall_path(wall: &Wall) -> Vec<Point> {
    wall_arc(wall).unwrap_or_else(|| {
        let (ax, ay, bx, by) = wall_centre(wall);
        vec![Point { x: ax, y: ay }, Point { x: bx, y: by }]
    })
}

/// How long a run of points is.
pub fn path_length(path: &[Point]) -> f64 {
    path.windows(2).map(|s| s[0].distance(s[1])).sum()
}

/// The point `s` metres along a run of points, and the direction the run is heading there, in radians.
pub fn path_at(path: &[Point], s: f64) -> (Point, f64) {
    let mut left = s.max(0.0);
    for w in path.windows(2) {
        let len = w[0].distance(w[1]);
        if left <= len || std::ptr::eq(w, path.windows(2).last().unwrap_or(w)) {
            let t = if len > 0.0 { (left / len).min(1.0) } else { 0.0 };
            return (Point { x: w[0].x + (w[1].x - w[0].x) * t, y: w[0].y + (w[1].y - w[0].y) * t }, (w[1].y - w[0].y).atan2(w[1].x - w[0].x));
        }
        left -= len;
    }
    (path.first().copied().unwrap_or(Point { x: 0.0, y: 0.0 }), 0.0)
}

/// The nearest place on a run of points to `p`: how far along the run it is, and how far from `p`.
pub fn path_project(path: &[Point], p: Point) -> (f64, f64) {
    let (mut best, mut before) = ((0.0, f64::MAX), 0.0);
    for w in path.windows(2) {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let len = dx.hypot(dy);
        let t = if len > 0.0 { (((p.x - w[0].x) * dx + (p.y - w[0].y) * dy) / (len * len)).clamp(0.0, 1.0) } else { 0.0 };
        let d = p.distance(Point { x: w[0].x + dx * t, y: w[0].y + dy * t });
        if d < best.1 {
            best = (before + t * len, d);
        }
        before += len;
    }
    best
}

/// The steps of a stair with a run of `length` climbing `rise`: how many, and
/// each one's going and riser.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steps {
    pub count: u32,
    pub going: f64,
    pub riser: f64,
}

pub fn stair_steps(length: f64, rise: f64) -> Steps {
    let count = ((rise / 0.17).round() as i64).max(2) as u32;
    Steps { count, going: length / f64::from(count), riser: rise / f64::from(count) }
}

/// A boundary pushed out by `d` metres on every side (in, if negative), corners kept sharp.
pub fn offset_polygon(points: &[Point], d: f64) -> Vec<Point> {
    let n = points.len();
    if n < 3 || d == 0.0 {
        return points.to_vec();
    }
    let area: f64 = (0..n).map(|i| points[i].x * points[(i + 1) % n].y - points[(i + 1) % n].x * points[i].y).sum();
    let out = if area > 0.0 { 1.0 } else { -1.0 };
    // Each edge's outward normal.
    let normal = |i: usize| {
        let (a, b) = (points[i % n], points[(i + 1) % n]);
        let len = (b.x - a.x).hypot(b.y - a.y).max(1e-12);
        (out * (b.y - a.y) / len, -out * (b.x - a.x) / len)
    };
    (0..n)
        .map(|i| {
            let (n0, n1) = (normal((i + n - 1) % n), normal(i));
            // The corner moves along the bisector, far enough that both edges move by d; a very sharp corner is capped.
            let k = (1.0 + n0.0 * n1.0 + n0.1 * n1.1).max(0.25);
            Point { x: points[i].x + d * (n0.0 + n1.0) / k, y: points[i].y + d * (n0.1 + n1.1) / k }
        })
        .collect()
}

/// A pitched roof's faces with its overhang: the roof runs out past the
/// boundary and drops as it goes, so that it still meets the wall tops at the boundary.
/// Heights are above the level's wall tops.
pub fn roof_faces(slab: &crate::model::Slab) -> Vec<f64> {
    let d = slab.overhang.unwrap_or(0.0).max(0.0);
    let drop = d * slab.pitch.min(80.0).to_radians().tan();
    let outline = offset_polygon(&slab.points, d);
    if let Some(tris) = roof_extruded(&outline, slab) {
        return tris;
    }
    let mut tris = if slab.gables.iter().any(|g| *g < outline.len()) {
        // Gable ends chosen edge by edge: the slopes beside each run out to it, on any outline.
        let slope = slab.pitch.min(80.0).to_radians().tan();
        let mut tris = vec![];
        for q in hip_quads_with(&outline, &slab.gables) {
            for k in [[0, 1, 2], [0, 2, 3]] {
                for c in k {
                    tris.extend([q[c * 3], slope * q[c * 3 + 2], q[c * 3 + 1]]);
                }
            }
        }
        tris
    } else {
        roof_triangles(&outline, slab.pitch, slab.shape.as_deref() == Some("gable"))
    };
    tris.iter_mut().skip(1).step_by(3).for_each(|h| *h -= drop);
    tris
}

/// Join scattered points into triangles so that no point lies inside another
/// triangle's circle (a Delaunay triangulation). Each triangle is three
/// indices, counter-clockwise with y up.
pub fn delaunay(points: &[Point]) -> Vec<[usize; 3]> {
    let n = points.len();
    if n < 3 {
        return vec![];
    }
    let (mut lo, mut hi) = (points[0], points[0]);
    for p in points {
        lo = Point { x: lo.x.min(p.x), y: lo.y.min(p.y) };
        hi = Point { x: hi.x.max(p.x), y: hi.y.max(p.y) };
    }
    let span = (hi.x - lo.x).max(hi.y - lo.y).max(1.0) * 20.0;
    let mid = Point { x: (lo.x + hi.x) / 2.0, y: (lo.y + hi.y) / 2.0 };
    // A triangle around everything, taken away at the end.
    let mut all: Vec<Point> = points.to_vec();
    all.extend([Point { x: mid.x - span, y: mid.y - span }, Point { x: mid.x + span, y: mid.y - span }, Point { x: mid.x, y: mid.y + span }]);
    let cross = |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let in_circle = |t: &[usize; 3], p: Point| {
        let (a, b, c) = (all[t[0]], all[t[1]], all[t[2]]);
        let (ax, ay, bx, by, cx, cy) = (a.x - p.x, a.y - p.y, b.x - p.x, b.y - p.y, c.x - p.x, c.y - p.y);
        (ax * ax + ay * ay) * (bx * cy - cx * by) - (bx * bx + by * by) * (ax * cy - cx * ay) + (cx * cx + cy * cy) * (ax * by - bx * ay) > 1e-12
    };
    let mut tris: Vec<[usize; 3]> = vec![[n, n + 1, n + 2]];
    for i in 0..n {
        let p = all[i];
        let (bad, keep): (Vec<[usize; 3]>, Vec<[usize; 3]>) = tris.into_iter().partition(|t| in_circle(t, p));
        tris = keep;
        // The edges of the hole: those that belong to only one of the triangles taken out.
        let mut edges: Vec<(usize, usize)> = vec![];
        for t in &bad {
            for k in 0..3 {
                let e = (t[k], t[(k + 1) % 3]);
                match edges.iter().position(|&(a, b)| a == e.1 && b == e.0) {
                    Some(at) => {
                        edges.swap_remove(at);
                    }
                    None => edges.push(e),
                }
            }
        }
        for (a, b) in edges {
            if cross(all[a], all[b], p).abs() > 1e-12 {
                tris.push(if cross(all[a], all[b], p) > 0.0 { [a, b, i] } else { [b, a, i] });
            }
        }
    }
    tris.retain(|t| t.iter().all(|&k| k < n));
    tris
}

/// A roof by extrusion: a section across a rectangle's shorter side, pushed along its longer side.
/// None unless the roof's shape is one of the extruded ones and its boundary is a rectangle.
fn roof_extruded(boundary: &[Point], slab: &crate::model::Slab) -> Option<Vec<f64>> {
    let shape = slab.shape.as_deref()?;
    if boundary.len() != 4 {
        return None;
    }
    let mut p = boundary.to_vec();
    let side = |p: &[Point], i: usize| p[i % 4].distance(p[(i + 1) % 4]);
    let square = (0..4).all(|i| {
        let (a, b, c) = (p[i], p[(i + 1) % 4], p[(i + 2) % 4]);
        ((b.x - a.x) * (c.x - b.x) + (b.y - a.y) * (c.y - b.y)).abs() < 1e-6 * (a.distance(b) * b.distance(c)).max(1.0)
    });
    if !square {
        return None;
    }
    if side(&p, 1) > side(&p, 0) {
        p.rotate_left(1); // long side first
    }
    let width = side(&p, 1);
    let rise = slab.pitch.min(80.0).to_radians().tan() * width / 2.0;
    // The section: how far across (0 to 1), and how high.
    let section: Vec<(f64, f64)> = match shape {
        "shed" => vec![(0.0, 0.0), (1.0, rise * 2.0)],
        "butterfly" => vec![(0.0, rise), (0.5, 0.0), (1.0, rise)],
        "barrel" => (0..=16).map(|i| (f64::from(i) / 16.0, rise * (std::f64::consts::PI * f64::from(i) / 16.0).sin())).collect(),
        "profile" => {
            let mut pts: Vec<(f64, f64)> = slab.profile.as_ref()?.iter().map(|q| (q.x.clamp(0.0, 1.0), q.y)).collect();
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            if pts.len() < 2 {
                return None;
            }
            pts
        }
        _ => return None,
    };
    let across = |a: Point, b: Point, t: f64| Point { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
    let mut tris = Vec::new();
    let mut tri = |pts: [(Point, f64); 3]| {
        for (q, h) in pts {
            tris.extend([q.x, h, q.y]);
        }
    };
    for s in section.windows(2) {
        let ((t0, h0), (t1, h1)) = (s[0], s[1]);
        // The strip between two points of the section, from one end of the roof to the other.
        let (a0, b0) = ((across(p[0], p[3], t0), h0), (across(p[1], p[2], t0), h0));
        let (a1, b1) = ((across(p[0], p[3], t1), h1), (across(p[1], p[2], t1), h1));
        tri([a0, b0, b1]);
        tri([a0, b1, a1]);
    }
    Some(tris)
}

/// Whether a plan point is inside a boundary.
pub fn in_polygon(p: Point, points: &[Point]) -> bool {
    let n = points.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (points[i], points[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// How high a pitched roof's surface is above its eaves over a plan point, or
/// None where the point is not under it.
pub fn roof_height(tris: &[f64], p: Point) -> Option<f64> {
    tris.chunks_exact(9).find_map(|t| {
        let (ax, ay, bx, by, cx, cy) = (t[0], t[2], t[3], t[5], t[6], t[8]);
        let d = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy);
        if d.abs() < 1e-12 {
            return None; // upright: a gable end
        }
        let u = ((by - cy) * (p.x - cx) + (cx - bx) * (p.y - cy)) / d;
        let v = ((cy - ay) * (p.x - cx) + (ax - cx) * (p.y - cy)) / d;
        let w = 1.0 - u - v;
        (u >= -1e-9 && v >= -1e-9 && w >= -1e-9).then(|| u * t[1] + v * t[4] + w * t[7])
    })
}

/// Where the line from `a` to `b` crosses the edges of a roof's faces in plan,
/// as distances from `a`: the places where the roof over the line changes slope or ends.
pub fn roof_breaks(tris: &[f64], a: Point, b: Point) -> Vec<f64> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    let mut out = vec![];
    for t in tris.chunks_exact(9) {
        let c = [(t[0], t[2]), (t[3], t[5]), (t[6], t[8])];
        for i in 0..3 {
            let (p, q) = (c[i], c[(i + 1) % 3]);
            let (ex, ey) = (q.0 - p.0, q.1 - p.1);
            let d = dx * ey - dy * ex;
            if d.abs() < 1e-12 {
                continue;
            }
            let s = ((p.0 - a.x) * ey - (p.1 - a.y) * ex) / d;
            let e = ((p.0 - a.x) * dy - (p.1 - a.y) * dx) / d;
            if s > 1e-9 && s < 1.0 - 1e-9 && (-1e-9..=1.0 + 1e-9).contains(&e) {
                out.push(s * len);
            }
        }
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    out
}

/// Triangles (nine numbers each: x, height, plan y for three corners) with holes cut through them from
/// above. Each hole is an outline in plan with no corner turning inward; what lies inside one is left out.
pub fn cut_faces(triangles: &[f64], holes: &[Vec<Point>]) -> Vec<f64> {
    if holes.is_empty() {
        return triangles.to_vec();
    }
    type P = [f64; 3];
    let mut faces: Vec<Vec<P>> = triangles.chunks_exact(9).map(|t| vec![[t[0], t[1], t[2]], [t[3], t[4], t[5]], [t[6], t[7], t[8]]]).collect();
    for hole in holes {
        let n = hole.len();
        let way = if (0..n).map(|i| hole[i].x * hole[(i + 1) % n].y - hole[(i + 1) % n].x * hole[i].y).sum::<f64>() >= 0.0 { 1.0 } else { -1.0 };
        let mut kept: Vec<Vec<P>> = vec![];
        for face in faces {
            // Edge by edge of the hole: what is outside that edge is kept, and the rest goes on to the next.
            let mut rest = face;
            for i in 0..n {
                let (a, b) = (hole[i], hole[(i + 1) % n]);
                let side = |p: &P| way * ((b.x - a.x) * (p[2] - a.y) - (b.y - a.y) * (p[0] - a.x));
                let (mut inside, mut outside): (Vec<P>, Vec<P>) = (vec![], vec![]);
                for k in 0..rest.len() {
                    let (p, q) = (rest[k], rest[(k + 1) % rest.len()]);
                    let (sp, sq) = (side(&p), side(&q));
                    if sp >= 0.0 {
                        inside.push(p);
                    }
                    if sp <= 0.0 {
                        outside.push(p);
                    }
                    if (sp > 0.0 && sq < 0.0) || (sp < 0.0 && sq > 0.0) {
                        let t = sp / (sp - sq);
                        let x = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t];
                        inside.push(x);
                        outside.push(x);
                    }
                }
                if outside.len() >= 3 {
                    kept.push(outside);
                }
                rest = inside;
                if rest.len() < 3 {
                    break;
                }
            }
        }
        faces = kept;
    }
    let mut out = vec![];
    for face in faces {
        for k in 1..face.len() - 1 {
            let (a, b, c) = (face[0], face[k], face[k + 1]);
            // Slivers of no area are dropped.
            let area = ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs() + ((b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1])).abs() + ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
            if area > 1e-9 {
                out.extend([a, b, c].iter().flatten());
            }
        }
    }
    out
}

/// The way from one point to another, as a unit step; east if they are the same point.
fn unit(p: Point, q: Point) -> (f64, f64) {
    let d = p.distance(q);
    if d < 1e-9 { (1.0, 0.0) } else { ((q.x - p.x) / d, (q.y - p.y) / d) }
}

/// A block of a stair: a step or a landing, in its flight's own frame (x up
/// the flight from `origin`, z across it), from the floor up to `top`.
#[derive(Debug, Clone, PartialEq)]
pub struct StairBlock {
    pub origin: Point,
    /// The flight's direction in plan, in radians.
    pub angle: f64,
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
    pub top: f64,
    /// A tread that is not a rectangle (a winder): its outline in plan, used in place of the box.
    pub outline: Option<Vec<Point>>,
    /// A landing, not a step.
    pub landing: bool,
}

impl StairBlock {
    /// Its four corners in plan.
    pub fn corners(&self) -> Vec<Point> {
        if let Some(outline) = &self.outline {
            return outline.clone();
        }
        let (c, s) = (self.angle.cos(), self.angle.sin());
        let at = |x: f64, z: f64| Point { x: self.origin.x + x * c - z * s, y: self.origin.y + x * s + z * c };
        vec![at(self.x0, self.z0), at(self.x1, self.z0), at(self.x1, self.z1), at(self.x0, self.z1)]
    }
}

/// A handrail's run: along a flight from `x0` at height `y0` to `x1` at `y1`, `z` to one side.
#[derive(Debug, Clone, PartialEq)]
pub struct StairRail {
    pub origin: Point,
    pub angle: f64,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub z: f64,
}

/// A stair as blocks and handrail runs. `rise` is the height it climbs.
pub fn stair_shape(stair: &crate::model::Stair, rise: f64) -> (Vec<StairBlock>, Vec<StairRail>) {
    let (a, b) = (Point { x: stair.ax, y: stair.ay }, Point { x: stair.bx, y: stair.by });
    let length = a.distance(b);
    if length < 0.01 {
        return (vec![], vec![]);
    }
    let n = stair_steps(length, rise).count as usize;
    let r = rise / n as f64;
    let w = stair.width;
    let angle = (b.y - a.y).atan2(b.x - a.x);
    let half = w / 2.0;
    let sketched = stair.path.as_ref().is_some_and(|p| !p.is_empty());
    let shape = if sketched { "path" } else { stair.shape.as_deref().unwrap_or("straight") };
    let sign = if stair.turn.as_deref() == Some("left") { -1.0 } else { 1.0 };
    let in_first = |x: f64, z: f64| Point { x: a.x + x * angle.cos() - z * angle.sin(), y: a.y + x * angle.sin() + z * angle.cos() };
    let mut blocks = vec![];
    // The flights, for the handrails: frame, from x at a height to x at a height.
    let mut flights: Vec<(Point, f64, f64, f64, f64, f64)> = vec![];
    // Level rails round the open edges of a landing: frame, from x to x, at a height, to one side.
    let mut landing_rails: Vec<StairRail> = vec![];
    let quarter = std::f64::consts::FRAC_PI_2;
    let step = |origin: Point, angle: f64, x0: f64, x1: f64, k: usize| StairBlock { origin, angle, x0, x1, z0: -half, z1: half, top: (k + 1) as f64 * r, outline: None, landing: false };
    match shape {
        "landing" if n >= 4 => {
            // One line of travel, with a landing as deep as the stair is wide in place of the middle step.
            let at = n / 2 - 1;
            let deep = w.min(length / 3.0);
            let going = (length - deep) / (n - 1) as f64;
            let mut x = 0.0;
            for k in 0..n {
                let run = if k == at { deep } else { going };
                blocks.push(StairBlock { landing: k == at, ..step(a, angle, x, x + run, k) });
                x += run;
            }
            let before = at as f64 * going;
            let h = (at + 1) as f64 * r;
            for side in [-1.0, 1.0] {
                landing_rails.push(StairRail { origin: a, angle, x0: before, x1: before + deep, y0: h, y1: h, z: side * (half - 0.04) });
            }
            flights.push((a, angle, 0.0, before, 0.0, at as f64 * r));
            flights.push((a, angle, before + deep, length, (at + 1) as f64 * r, rise));
        }
        "spiral" if n >= 4 => {
            // Round a post at a: the line to b is its radius and where it starts. One full turn, each tread a
            // slab from the post out to the edge, as wide there as a step's share of the circle.
            let inner = (length - w).clamp(0.08, length * 0.6);
            let turn = std::f64::consts::TAU / n as f64;
            let chord = length * (turn / 2.0).tan();
            for k in 0..n {
                let facing = angle + sign * (k as f64 + 0.5) * turn;
                blocks.push(StairBlock { origin: a, angle: facing, x0: inner, x1: length, z0: -chord, z1: chord, top: (k + 1) as f64 * r, outline: None, landing: false });
            }
            blocks.push(StairBlock { origin: a, angle, x0: -inner, x1: inner, z0: -inner, z1: inner, top: rise + 0.9, outline: None, landing: false });
            // A handrail round the outside, a straight piece from each tread's edge to the next, climbing with them.
            let out = length - 0.04;
            let at = |k: usize| {
                let t = angle + sign * k as f64 * turn;
                Point { x: a.x + out * t.cos(), y: a.y + out * t.sin() }
            };
            for k in 0..n {
                let (p, q) = (at(k), at(k + 1));
                landing_rails.push(StairRail { origin: p, angle: (q.y - p.y).atan2(q.x - p.x), x0: 0.0, x1: p.distance(q), y0: k as f64 * r, y1: (k + 1) as f64 * r, z: 0.0 });
            }
        }
        "path" => {
            // Flight by flight along its corners, with a landing at each turn.
            let mut corners = vec![a, b];
            corners.extend(stair.path.iter().flatten().copied());
            corners.dedup_by(|q, p| p.distance(*q) < 0.05);
            let turns = corners.len().saturating_sub(2);
            // How far each flight stops short of a corner, so that the landing there closes the turn.
            let back: Vec<f64> = (1..corners.len() - 1)
                .map(|i| {
                    let (u, v) = (unit(corners[i - 1], corners[i]), unit(corners[i], corners[i + 1]));
                    let cos = (u.0 * v.0 + u.1 * v.1).clamp(-0.98, 1.0);
                    half * (((1.0 - cos) / (1.0 + cos)).sqrt()).max(1.0)
                })
                .collect();
            let trim = |i: usize| (if i == 0 { 0.0 } else { back[i - 1] }, if i == turns { 0.0 } else { back[i] });
            let runs: Vec<f64> = (0..=turns).map(|i| (corners[i].distance(corners[i + 1]) - trim(i).0 - trim(i).1).max(0.05)).collect();
            let total: f64 = runs.iter().sum();
            // Every landing is a tread; the other steps are shared among the flights by their lengths.
            let n = (stair_steps(total, rise).count as usize).max(2 * turns + 2);
            let r = rise / n as f64;
            let mut left = n - turns;
            let mut k = 0;
            for i in 0..=turns {
                let rest: f64 = runs[i..].iter().sum();
                let steps = if i == turns { left } else { ((left as f64 * runs[i] / rest).round() as usize).clamp(1, left - (turns - i)) };
                left -= steps;
                let (p, q) = (corners[i], corners[i + 1]);
                let (u, facing) = (unit(p, q), (q.y - p.y).atan2(q.x - p.x));
                let from = Point { x: p.x + u.0 * trim(i).0, y: p.y + u.1 * trim(i).0 };
                let going = runs[i] / steps as f64;
                for j in 0..steps {
                    blocks.push(StairBlock { origin: from, angle: facing, x0: j as f64 * going, x1: (j + 1) as f64 * going, z0: -half, z1: half, top: (k + j + 1) as f64 * r, outline: None, landing: false });
                }
                flights.push((from, facing, 0.0, runs[i], k as f64 * r, (k + steps) as f64 * r));
                k += steps;
                if i < turns {
                    // The landing: from the end of this flight round to the start of the next, out to where their sides meet.
                    let (c, v) = (q, unit(q, corners[i + 2]));
                    let (nu, nv) = ((u.1, -u.0), (v.1, -v.0));
                    let t = back[i];
                    let at = |along: (f64, f64), d: f64, side: (f64, f64), s: f64| Point { x: c.x + along.0 * d + side.0 * s, y: c.y + along.1 * d + side.1 * s };
                    let reach = half / (1.0 + u.0 * v.0 + u.1 * v.1).max(0.05);
                    let meet = |s: f64| Point { x: c.x + (nu.0 + nv.0) * reach * s, y: c.y + (nu.1 + nv.1) * reach * s };
                    let mut outline = vec![at(u, -t, nu, half), meet(1.0), at(v, t, nv, half), at(v, t, nv, -half), meet(-1.0), at(u, -t, nu, -half)];
                    outline.dedup_by(|q, p| p.distance(*q) < 1e-6);
                    if outline.len() > 3 && outline[0].distance(outline[outline.len() - 1]) < 1e-6 {
                        outline.pop();
                    }
                    blocks.push(StairBlock { origin: c, angle: facing, x0: -t, x1: t, z0: -half, z1: half, top: (k + 1) as f64 * r, outline: Some(outline), landing: true });
                    k += 1;
                }
            }
        }
        "winder" if n >= 7 => {
            // A quarter turn with no landing: three treads fan round the inner corner, then the second flight.
            let first = (n - 3) / 2;
            let going = length / first as f64;
            for k in 0..first {
                blocks.push(step(a, angle, k as f64 * going, (k + 1) as f64 * going, k));
            }
            flights.push((a, angle, 0.0, length, 0.0, first as f64 * r));
            // The corner square, in the first flight's frame: it is entered along x = length and left by the
            // side the stair turns to. The winders meet at the corner between those two edges.
            let t = (std::f64::consts::PI / 6.0).tan();
            let (inner, outer) = (sign * half, -sign * half);
            let corner = in_first(length, inner);
            let fan = [
                vec![corner, in_first(length, outer), in_first(length + w * t, outer)],
                vec![corner, in_first(length + w * t, outer), in_first(length + w, outer), in_first(length + w, inner - sign * w * t)],
                vec![corner, in_first(length + w, inner - sign * w * t), in_first(length + w, inner)],
            ];
            for (j, outline) in fan.into_iter().enumerate() {
                blocks.push(StairBlock { origin: a, angle, x0: length, x1: length + w, z0: -half, z1: half, top: (first + 1 + j) as f64 * r, outline: Some(outline), landing: false });
            }
            // The handrail carries on round the outside of the turn, climbing with the winders.
            let (low, high) = (first as f64 * r, (first + 3) as f64 * r);
            landing_rails.push(StairRail { origin: a, angle, x0: length, x1: length + w, y0: low, y1: (low + high) / 2.0, z: -sign * (half - 0.04) });
            landing_rails.push(StairRail { origin: in_first(length + w - 0.04, 0.0), angle: angle + sign * quarter, x0: -half, x1: half, y0: (low + high) / 2.0, y1: high, z: 0.0 });
            let origin = in_first(length + half, 0.0);
            let turned = angle + sign * quarter;
            let rest = n - first - 3;
            for j in 0..rest {
                blocks.push(step(origin, turned, half + j as f64 * going, half + (j + 1) as f64 * going, first + 3 + j));
            }
            flights.push((origin, turned, half, half + rest as f64 * going, high, rise));
        }
        "l" | "u" if n >= 4 => {
            // The first flight runs from a to b; the landing is past b; the second flight leaves it turned.
            let first = n / 2 - 1; // steps before the landing
            let going = length / first as f64;
            for k in 0..first {
                blocks.push(step(a, angle, k as f64 * going, (k + 1) as f64 * going, k));
            }
            flights.push((a, angle, 0.0, length, 0.0, first as f64 * r));
            let landing_top = (first + 1) as f64 * r;
            let rest = n - first - 1;
            if shape == "l" {
                blocks.push(StairBlock { origin: a, angle, x0: length, x1: length + w, z0: -half, z1: half, top: landing_top, outline: None, landing: true });
                // The landing's far edge, and its side away from the turn.
                landing_rails.push(StairRail { origin: in_first(length + w - 0.04, 0.0), angle: angle + quarter, x0: -half, x1: half, y0: landing_top, y1: landing_top, z: 0.0 });
                landing_rails.push(StairRail { origin: a, angle, x0: length, x1: length + w, y0: landing_top, y1: landing_top, z: -sign * (half - 0.04) });
                let origin = in_first(length + half, 0.0);
                let turned = angle + sign * std::f64::consts::FRAC_PI_2;
                for j in 0..rest {
                    blocks.push(step(origin, turned, half + j as f64 * going, half + (j + 1) as f64 * going, first + 1 + j));
                }
                flights.push((origin, turned, half, half + rest as f64 * going, landing_top, rise));
            } else {
                let gap = 0.1;
                let (z0, z1) = if sign > 0.0 { (-half, half + gap + w) } else { (-half - gap - w, half) };
                blocks.push(StairBlock { origin: a, angle, x0: length, x1: length + w, z0, z1, top: landing_top, outline: None, landing: true });
                // The landing's far edge and its two outer sides.
                landing_rails.push(StairRail { origin: in_first(length + w - 0.04, (z0 + z1) / 2.0), angle: angle + quarter, x0: -(z1 - z0) / 2.0, x1: (z1 - z0) / 2.0, y0: landing_top, y1: landing_top, z: 0.0 });
                landing_rails.push(StairRail { origin: a, angle, x0: length, x1: length + w, y0: landing_top, y1: landing_top, z: -sign * (half - 0.04) });
                landing_rails.push(StairRail { origin: a, angle, x0: length, x1: length + w, y0: landing_top, y1: landing_top, z: sign * (w + gap + half - 0.04) });
                let origin = in_first(length, sign * (w + gap));
                let back = angle + std::f64::consts::PI;
                for j in 0..rest {
                    blocks.push(step(origin, back, j as f64 * going, (j + 1) as f64 * going, first + 1 + j));
                }
                flights.push((origin, back, 0.0, rest as f64 * going, landing_top, rise));
            }
        }
        _ => {
            let going = length / n as f64;
            for k in 0..n {
                blocks.push(step(a, angle, k as f64 * going, (k + 1) as f64 * going, k));
            }
            flights.push((a, angle, 0.0, length, 0.0, rise));
        }
    }
    let sides: &[f64] = match stair.railings.as_deref() {
        Some("left") => &[-1.0],
        Some("right") => &[1.0],
        Some("both") => &[-1.0, 1.0],
        _ => &[],
    };
    let rails: Vec<StairRail> = flights
        .iter()
        .flat_map(|&(origin, angle, x0, x1, y0, y1)| sides.iter().map(move |side| StairRail { origin, angle, x0, x1, y0, y1, z: side * (half - 0.04) }))
        // A stair with handrails has them round its landing too.
        .chain(if sides.is_empty() { vec![] } else { landing_rails })
        .collect();
    (blocks, rails)
}

/// A hip roof over any outline, by moving every edge inwards at one speed until nothing is left (the
/// outline's straight skeleton). Each piece is the strip an edge sweeps between two moments: four corners of
/// (plan x, plan y, distance in from the edge), from which the height follows by the pitch.
pub fn hip_quads(boundary: &[Point]) -> Vec<[f64; 12]> {
    hip_quads_with(boundary, &[])
}

/// The same, with some edges left standing as gable ends: `gables` are the edges (by the number of the
/// boundary point each starts at) that do not move in, so that the slopes beside them run out to them.
pub fn hip_quads_with(boundary: &[Point], gables: &[usize]) -> Vec<[f64; 12]> {
    const EPS: f64 = 1e-7;
    // A corner, and how fast the edge that leaves it moves in: 1 for a slope, 0 for a gable end.
    type Corner = (Point, f64);
    let signed = |pts: &[Corner]| -> f64 {
        (0..pts.len()).map(|i| pts[i].0.x * pts[(i + 1) % pts.len()].0.y - pts[(i + 1) % pts.len()].0.x * pts[i].0.y).sum::<f64>() / 2.0
    };
    // Drop points that repeat, and spikes that go out and come straight back.
    let clean = |mut pts: Vec<Corner>| -> Vec<Corner> {
        loop {
            let n = pts.len();
            if n < 3 {
                return pts;
            }
            let near = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y) < 1e-6;
            let Some(i) = (0..n).find(|&i| near(pts[i].0, pts[(i + 1) % n].0) || near(pts[(i + n - 1) % n].0, pts[(i + 1) % n].0)) else { return pts };
            pts.remove(i);
        }
    };
    let mut start: Vec<Corner> = boundary.iter().enumerate().map(|(i, p)| (*p, if gables.contains(&i) { 0.0 } else { 1.0 })).collect();
    if start.len() >= 3 && signed(&start) < 0.0 {
        // Turned the other way round, each edge leaves from what was its far end.
        let n = start.len();
        start = (0..n).map(|k| (start[n - 1 - k].0, start[(2 * n - 2 - k) % n].1)).collect();
    }
    let start = clean(start);
    // With every edge a gable there is nothing to slope.
    if start.len() < 3 || start.iter().all(|c| c.1 == 0.0) {
        return vec![];
    }
    let mut quads = vec![];
    let mut work = vec![(start, 0.0f64)];
    let mut steps = 0;
    while let Some((corners, t0)) = work.pop() {
        steps += 1;
        let n = corners.len();
        if n < 3 || signed(&corners) < 1e-9 || steps > 40 * boundary.len() + 40 {
            continue;
        }
        let pts: Vec<Point> = corners.iter().map(|c| c.0).collect();
        let speed: Vec<f64> = corners.iter().map(|c| c.1).collect();
        // Each edge's direction and inward normal, and how fast each corner moves as its two edges close in.
        let dir: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let l = (b.x - a.x).hypot(b.y - a.y);
                ((b.x - a.x) / l, (b.y - a.y) / l)
            })
            .collect();
        let normal = |i: usize| (-dir[i].1, dir[i].0);
        let vel: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                let before = (i + n - 1) % n;
                let (p, q, sp, sq) = (normal(before), normal(i), speed[before], speed[i]);
                // The corner stays on both its edges as each moves at its own speed.
                let det = p.0 * q.1 - p.1 * q.0;
                if det.abs() < 1e-6 {
                    let s = (sp + sq) / 2.0;
                    (p.0 * s, p.1 * s)
                } else {
                    ((sp * q.1 - sq * p.1) / det, (p.0 * sq - q.0 * sp) / det)
                }
            })
            .collect();
        let at = |i: usize, t: f64| Point { x: pts[i].x + vel[i].0 * t, y: pts[i].y + vel[i].1 * t };
        // The first thing to happen: an edge shrinks to nothing, or an inward corner reaches an edge across from it.
        let mut first = f64::INFINITY;
        let mut split: Option<(usize, usize)> = None;
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (pts[i], pts[j]);
            let closing = (vel[i].0 - vel[j].0) * dir[i].0 + (vel[i].1 - vel[j].1) * dir[i].1;
            if closing > EPS {
                let t = ((b.x - a.x) * dir[i].0 + (b.y - a.y) * dir[i].1) / closing;
                if t < first - EPS {
                    (first, split) = (t, None);
                }
            }
        }
        for r in 0..n {
            let before = dir[(r + n - 1) % n];
            if before.0 * dir[r].1 - before.1 * dir[r].0 > -1e-9 {
                continue; // not an inward corner
            }
            for e in 0..n {
                if e == r || (e + 1) % n == r || e == (r + n - 1) % n {
                    continue;
                }
                let m = normal(e);
                let away = (pts[r].x - pts[e].x) * m.0 + (pts[r].y - pts[e].y) * m.1;
                let rate = speed[e] - (vel[r].0 * m.0 + vel[r].1 * m.1);
                if rate < EPS || away < -EPS {
                    continue;
                }
                let t = away / rate;
                if t >= first - EPS {
                    continue;
                }
                // It must land on the edge as it then is, not on its line beyond.
                let (hit, a, b) = (at(r, t), at(e, t), at((e + 1) % n, t));
                let along = (hit.x - a.x) * dir[e].0 + (hit.y - a.y) * dir[e].1;
                let length = (b.x - a.x) * dir[e].0 + (b.y - a.y) * dir[e].1;
                if along > -1e-6 && along < length + 1e-6 {
                    (first, split) = (t, Some((r, e)));
                }
            }
        }
        if !first.is_finite() {
            continue;
        }
        let t = first.max(0.0);
        for i in 0..n {
            // A gable end sweeps nothing: it stands where it is.
            if speed[i] < 1e-9 {
                continue;
            }
            let j = (i + 1) % n;
            let (a, b, c, d) = (pts[i], pts[j], at(j, t), at(i, t));
            quads.push([a.x, a.y, t0, b.x, b.y, t0, c.x, c.y, t0 + t, d.x, d.y, t0 + t]);
        }
        let moved: Vec<Corner> = (0..n).map(|i| (at(i, t), speed[i])).collect();
        match split {
            None => work.push((clean(moved), t0 + t)),
            Some((r, e)) => {
                // The corner cuts the outline in two, each going on by itself.
                let mut one = vec![];
                let mut k = r;
                loop {
                    one.push(moved[k]);
                    if k == e {
                        break;
                    }
                    k = (k + 1) % n;
                }
                // In the other half, the edge that leaves the corner is the rest of the edge it landed on.
                let mut two = vec![(moved[r].0, speed[e])];
                let mut k = (e + 1) % n;
                while k != r {
                    two.push(moved[k]);
                    k = (k + 1) % n;
                }
                work.push((clean(one), t0 + t));
                work.push((clean(two), t0 + t));
            }
        }
    }
    quads
}

/// The sloped surfaces of a pitched roof over a boundary, as triangles: nine
/// numbers each, three corners of (plan x, height above the eaves, plan y).
/// A rectangle gets a hip roof with a ridge along its longer side; any other
/// boundary gets a hip roof with a slope rising from every edge.
pub fn roof_triangles(boundary: &[Point], pitch_degrees: f64, gable: bool) -> Vec<f64> {
    let slope = pitch_degrees.min(80.0).to_radians().tan();
    let mut tris: Vec<f64> = Vec::new();
    let mut tri = |a: (Point, f64), b: (Point, f64), c: (Point, f64)| {
        for (p, h) in [a, b, c] {
            tris.extend([p.x, h, p.y]);
        }
    };
    let mut pts: Vec<Point> = boundary.to_vec();
    let n = pts.len();
    if n < 3 {
        return tris;
    }
    let edge = |pts: &[Point], i: usize| {
        let (a, b) = (pts[i % n], pts[(i + 1) % n]);
        (b.x - a.x, b.y - a.y, (b.x - a.x).hypot(b.y - a.y))
    };
    let square = |pts: &[Point], i: usize| {
        let (e, f) = (edge(pts, i), edge(pts, i + 1));
        (e.0 * f.0 + e.1 * f.1).abs() < 1e-6 * (e.2 * f.2).max(1.0)
    };
    if n == 4 && (0..4).all(|i| square(&pts, i)) {
        if edge(&pts, 1).2 > edge(&pts, 0).2 {
            pts.rotate_left(1); // long side first
        }
        let (p0, p1, p2, p3) = (pts[0], pts[1], pts[2], pts[3]);
        let long = edge(&pts, 0);
        let half = edge(&pts, 1).2 / 2.0;
        let (ux, uy) = (long.0 / long.2, long.1 / long.2);
        let h = slope * half;
        let r0 = (Point { x: (p0.x + p3.x) / 2.0 + ux * half, y: (p0.y + p3.y) / 2.0 + uy * half }, h);
        let r1 = (Point { x: (p1.x + p2.x) / 2.0 - ux * half, y: (p1.y + p2.y) / 2.0 - uy * half }, h);
        let flat = |p: Point| (p, 0.0);
        if gable {
            // Two slopes from a ridge that runs the whole length, and an upright triangle closing each end.
            let m0 = (Point { x: (p0.x + p3.x) / 2.0, y: (p0.y + p3.y) / 2.0 }, h);
            let m1 = (Point { x: (p1.x + p2.x) / 2.0, y: (p1.y + p2.y) / 2.0 }, h);
            tri(flat(p0), flat(p1), m1);
            tri(flat(p0), m1, m0);
            tri(flat(p2), flat(p3), m0);
            tri(flat(p2), m0, m1);
            tri(flat(p1), flat(p2), m1);
            tri(flat(p3), flat(p0), m0);
            return tris;
        }
        tri(flat(p0), flat(p1), r1);
        tri(flat(p0), r1, r0);
        tri(flat(p1), flat(p2), r1);
        tri(flat(p2), flat(p3), r0);
        tri(flat(p2), r0, r1);
        tri(flat(p3), flat(p0), r0);
    } else {
        // Any other outline: every edge rises at the pitch, meeting in hips, valleys and ridges.
        for q in hip_quads(&pts) {
            let c = |k: usize| (Point { x: q[k * 3], y: q[k * 3 + 1] }, slope * q[k * 3 + 2]);
            tri(c(0), c(1), c(2));
            tri(c(0), c(2), c(3));
        }
    }
    tris
}

/// A box of a component, in its own frame: x across its width, y up, z across
/// its depth, measured from its centre on the floor.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub sx: f64,
    pub sy: f64,
    pub sz: f64,
}

/// The boxes a component is built from, for its family and size.
pub fn component_parts(family: &str, w: f64, d: f64, h: f64) -> Vec<Part> {
    let b = |x, y, z, sx, sy, sz| Part { x, y, z, sx, sy, sz };
    let leg = 0.05;
    let legs = |top: f64| -> Vec<Part> {
        let mut out = Vec::new();
        for i in [-1.0, 1.0] {
            for j in [-1.0, 1.0] {
                out.push(b(i * (w / 2.0 - leg), top / 2.0, j * (d / 2.0 - leg), leg, top, leg));
            }
        }
        out
    };
    match family {
        "table" | "desk" => {
            let mut parts = vec![b(0.0, h - 0.02, 0.0, w, 0.04, d)];
            parts.extend(legs(h - 0.04));
            parts
        }
        "chair" => {
            let seat = (h * 0.5).min(0.45);
            let mut parts = vec![b(0.0, seat - 0.02, 0.0, w, 0.04, d)];
            parts.extend(legs(seat - 0.04));
            parts.push(b(0.0, (seat + h) / 2.0, -d / 2.0 + 0.02, w, h - seat, 0.04));
            parts
        }
        "bed" => vec![
            b(0.0, h * 0.3, 0.0, w, h * 0.6, d),
            b(0.0, h * 0.8, 0.05, w - 0.06, h * 0.4, d - 0.1),
            b(0.0, h, -d / 2.0 + 0.03, w, h * 2.0, 0.06),
        ],
        "sofa" => {
            let arm = 0.18;
            vec![
                b(0.0, h * 0.25, 0.05, w - arm * 2.0, h * 0.5, d - 0.1),
                b(0.0, h / 2.0, -d / 2.0 + 0.1, w, h, 0.2),
                b(-w / 2.0 + arm / 2.0, h * 0.375, 0.0, arm, h * 0.75, d),
                b(w / 2.0 - arm / 2.0, h * 0.375, 0.0, arm, h * 0.75, d),
            ]
        }
        "wc" => vec![
            b(0.0, h * 0.25, d * 0.15, w, h * 0.5, d * 0.7),
            b(0.0, h / 2.0, -d / 2.0 + d * 0.1, w, h, d * 0.2),
        ],
        "basin" => vec![
            b(0.0, h - 0.08, 0.0, w, 0.16, d),
            b(0.0, (h - 0.16) / 2.0, -d / 4.0, w * 0.3, h - 0.16, d * 0.3),
        ],
        // Hung from the ceiling: a thin body at its mounting height.
        "diffuser" | "light" => vec![b(0.0, h - 0.04, 0.0, w, 0.08, d)],
        "sprinkler" => vec![b(0.0, h - 0.05, 0.0, w, 0.1, d), b(0.0, h + 0.1, 0.0, w / 3.0, 0.2, d / 3.0)],
        // On a wall: a small plate at its mounting height.
        "socket" | "switch" => vec![b(0.0, h, 0.0, w, 0.09, d)],
        "tree" => vec![
            b(0.0, h * 0.2, 0.0, 0.25, h * 0.4, 0.25),
            b(0.0, h * 0.6, 0.0, w, h * 0.4, d),
            b(0.0, h * 0.875, 0.0, w * 0.6, h * 0.25, d * 0.6),
        ],
        "car" => vec![b(0.0, h * 0.35, 0.0, w, h * 0.5, d), b(0.0, h * 0.78, d * 0.05, w * 0.92, h * 0.44, d * 0.5)],
        _ => vec![b(0.0, h / 2.0, 0.0, w, h, d)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(w: f64, h: f64) -> Vec<Point> {
        vec![Point { x: 0.0, y: 0.0 }, Point { x: w, y: 0.0 }, Point { x: w, y: h }, Point { x: 0.0, y: h }]
    }

    #[test]
    fn a_wall_drawn_by_a_line_of_its_core_has_its_body_beside_that_line() {
        // 300 thick: 50 of finish outside, a 200 core, 50 inside. Drawn along y = 0, east; its exterior is up the plan.
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "types":[{"id":"t","kind":"wall","name":"T","function":"Exterior","layers":[{"materialId":"brick","thickness":0.05},{"materialId":"concrete","thickness":0.2,"core":true},{"materialId":"brick","thickness":0.05}]}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.3,"height":3,"type":"t","location":4}]}"#,
        )
        .unwrap();
        let mut wall = p.walls[0].clone();
        assert_eq!(wall.core, Some([0.05, 0.25]));
        // The core's exterior face is on the line: the body's middle is 100 further in (down the plan).
        assert!((wall_centre(&wall).1 - 0.1).abs() < 1e-9, "{:?}", wall_centre(&wall));
        wall.location = Some(3);
        assert!(wall_centre(&wall).1.abs() < 1e-9, "the core is in the middle of this wall");
        wall.location = Some(5);
        assert!((wall_centre(&wall).1 + 0.1).abs() < 1e-9);
    }

    #[test]
    fn a_hole_is_cut_through_sloping_faces() {
        // One sloping square, 4 by 4 in plan, rising 1 m across x; a hole 1 by 1 in its middle.
        let face = [0.0, 0.0, 0.0, 4.0, 1.0, 0.0, 4.0, 1.0, 4.0, 0.0, 0.0, 0.0, 4.0, 1.0, 4.0, 0.0, 0.0, 4.0];
        let hole = vec![Point { x: 1.5, y: 1.5 }, Point { x: 2.5, y: 1.5 }, Point { x: 2.5, y: 2.5 }, Point { x: 1.5, y: 2.5 }];
        let cut = cut_faces(&face, &[hole]);
        let plan_area: f64 = cut.chunks_exact(9).map(|t| ((t[3] - t[0]) * (t[8] - t[2]) - (t[5] - t[2]) * (t[6] - t[0])).abs() / 2.0).sum();
        assert!((plan_area - 15.0).abs() < 1e-9, "{plan_area}");
        // Every corner is still on the slope, and none lies inside the hole.
        assert!(cut.chunks_exact(3).all(|p| (p[1] - p[0] / 4.0).abs() < 1e-9));
        assert!(cut.chunks_exact(9).all(|t| {
            let (x, y) = ((t[0] + t[3] + t[6]) / 3.0, (t[2] + t[5] + t[8]) / 3.0);
            !(x > 1.5 && x < 2.5 && y > 1.5 && y < 2.5)
        }));
        assert_eq!(cut_faces(&face, &[]), face.to_vec());
    }

    #[test]
    fn a_stair_sketched_along_corners_has_a_landing_at_each_turn() {
        // Three flights: east, then south, then east again; a metre wide.
        let stair: crate::model::Stair = serde_json::from_str(r#"{"id":"s","levelId":"l","ax":0,"ay":0,"bx":3,"by":0,"width":1.0,"path":[{"x":3,"y":3},{"x":6,"y":3}]}"#).unwrap();
        let (blocks, _) = stair_shape(&stair, 3.0);
        let landings: Vec<&StairBlock> = blocks.iter().filter(|b| b.outline.is_some()).collect();
        assert_eq!(landings.len(), 2);
        // At a square turn the landing is the square at the corner.
        let area = |p: &[Point]| (0..p.len()).map(|i| p[i].x * p[(i + 1) % p.len()].y - p[(i + 1) % p.len()].x * p[i].y).sum::<f64>().abs() / 2.0;
        assert!((area(&landings[0].corners()) - 1.0).abs() < 1e-9, "{:?}", landings[0].corners());
        // Every riser is the same, the last tread is at the top, and nothing overlaps: the plan areas add up
        // to the stair's own (8 m of flight and two landings, a metre wide).
        let mut tops: Vec<f64> = blocks.iter().map(|b| b.top).collect();
        tops.sort_by(f64::total_cmp);
        let riser = tops[0];
        assert!(tops.windows(2).all(|t| (t[1] - t[0] - riser).abs() < 1e-9) && (tops[tops.len() - 1] - 3.0).abs() < 1e-9, "{tops:?}");
        assert!((blocks.iter().map(|b| area(&b.corners())).sum::<f64>() - (2.5 + 2.0 + 2.5 + 2.0)).abs() < 1e-9);
    }

    #[test]
    fn a_winder_stair_turns_on_three_treads_that_fill_the_corner() {
        let stair = crate::model::Stair { kind: None, railing_type: None, baluster: None, shape: Some("winder".into()), ..serde_json::from_str(r#"{"id":"s","levelId":"l","ax":0,"ay":0,"bx":2,"by":0,"width":1.0}"#).unwrap() };
        let (blocks, _) = stair_shape(&stair, 3.0);
        let winders: Vec<&StairBlock> = blocks.iter().filter(|b| b.outline.is_some()).collect();
        assert_eq!(winders.len(), 3);
        // Together they are the corner square, one metre each way, and each is a step higher than the last.
        let area = |p: &[Point]| (0..p.len()).map(|i| p[i].x * p[(i + 1) % p.len()].y - p[(i + 1) % p.len()].x * p[i].y).sum::<f64>().abs() / 2.0;
        assert!((winders.iter().map(|b| area(&b.corners())).sum::<f64>() - 1.0).abs() < 1e-9);
        let riser = winders[1].top - winders[0].top;
        assert!(riser > 0.1 && (winders[2].top - winders[1].top - riser).abs() < 1e-9);
        // Every riser is the same, and the last tread is at the top.
        let mut tops: Vec<f64> = blocks.iter().map(|b| b.top).collect();
        tops.sort_by(f64::total_cmp);
        assert!(tops.windows(2).all(|t| (t[1] - t[0] - riser).abs() < 1e-9) && (tops[tops.len() - 1] - 3.0).abs() < 1e-9, "{tops:?}");
    }

    #[test]
    fn area_and_perimeter_of_a_rectangle() {
        assert!((polygon_area(&rect(4.0, 3.0)) - 12.0).abs() < 1e-9);
        assert!((polygon_perimeter(&rect(4.0, 3.0)) - 14.0).abs() < 1e-9);
    }

    #[test]
    fn a_regular_polygon_starts_at_the_corner_given() {
        let hex = regular_polygon(Point { x: 1.0, y: 1.0 }, Point { x: 3.0, y: 1.0 }, 6);
        assert_eq!(hex.len(), 6);
        assert!((hex[0].x - 3.0).abs() < 1e-9 && (hex[3].x + 1.0).abs() < 1e-9);
        // Six triangles of side 2: 6 × √3.
        assert!((polygon_area(&hex) - 6.0 * 3f64.sqrt()).abs() < 1e-9);
        assert_eq!(regular_polygon(Point { x: 0.0, y: 0.0 }, Point { x: 1.0, y: 0.0 }, 1).len(), 3);
    }

    #[test]
    fn stair_steps_divide_the_rise_evenly() {
        let s = stair_steps(2.0, 3.0);
        assert_eq!(s.count, 18);
        assert!((s.riser * 18.0 - 3.0).abs() < 1e-9);
        assert!((s.going * 18.0 - 2.0).abs() < 1e-9);
        assert_eq!(stair_steps(1.0, 0.1).count, 2, "never fewer than two steps");
    }

    #[test]
    fn a_rectangle_gets_a_hip_roof_with_a_ridge() {
        let tris = roof_triangles(&rect(4.0, 3.0), 30.0, false);
        assert_eq!(tris.len(), 6 * 9);
        let top = tris.chunks(3).map(|v| v[1]).fold(0.0, f64::max);
        // The ridge is half the short side in, at the pitch.
        assert!((top - 1.5 * 30f64.to_radians().tan()).abs() < 1e-9);
    }

    #[test]
    fn a_gable_roof_has_a_full_length_ridge_and_upright_ends() {
        let tris = roof_triangles(&rect(4.0, 3.0), 45.0, true);
        assert_eq!(tris.len(), 6 * 9);
        // Over the middle of a short side the roof is already at ridge height; a hip roof is at the eaves there.
        let end = Point { x: 0.001, y: 1.5 };
        assert!((roof_height(&tris, end).unwrap() - 1.5).abs() < 0.01);
        assert!(roof_height(&roof_triangles(&rect(4.0, 3.0), 45.0, false), end).unwrap() < 0.01);
        assert_eq!(roof_height(&tris, Point { x: 9.0, y: 1.0 }), None);
        // A line along a short side crosses the ridge once, half way.
        let breaks = roof_breaks(&tris, Point { x: 0.5, y: 0.0 }, Point { x: 0.5, y: 3.0 });
        assert!(breaks.iter().any(|x| (x - 1.5).abs() < 1e-6));
    }

    #[test]
    fn an_overhang_widens_a_roof_and_keeps_its_ridge() {
        let grown = offset_polygon(&rect(4.0, 3.0), 0.5);
        let (min, max) = grown.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
        assert!((min + 0.5).abs() < 1e-9 && (max - 4.5).abs() < 1e-9);
        let slab = |overhang| crate::model::Slab {
            id: "r".into(), level_id: "l".into(), kind: "roof".into(), points: rect(4.0, 3.0), thickness: 0.2, pitch: 45.0,
            overhang, profile: None, fascia: None, gutter: None, soffit: None, structural: None, gables: vec![], shape: None, height: None, type_id: None, material_id: None,
        };
        let top = |t: &[f64]| t.chunks(3).map(|v| v[1]).fold(f64::MIN, f64::max);
        let low = |t: &[f64]| t.chunks(3).map(|v| v[1]).fold(f64::MAX, f64::min);
        let (plain, wide) = (roof_faces(&slab(None)), roof_faces(&slab(Some(0.5))));
        assert!((top(&plain) - top(&wide)).abs() < 1e-9, "the ridge stays where it was");
        assert!((low(&wide) + 0.5).abs() < 1e-9, "the eaves drop by the overhang at 45 degrees");
    }

    #[test]
    fn scattered_points_join_into_triangles_that_cover_them() {
        let mut pts = rect(4.0, 4.0);
        pts.push(Point { x: 2.0, y: 2.0 });
        let tris = delaunay(&pts);
        assert_eq!(tris.len(), 4, "a square with its middle is four triangles");
        let area: f64 = tris.iter().map(|t| polygon_area(&[pts[t[0]], pts[t[1]], pts[t[2]]])).sum();
        assert!((area - 16.0).abs() < 1e-9);
        assert!(delaunay(&pts[..2]).is_empty());
    }

    #[test]
    fn stairs_with_landings_and_turns_still_climb_the_whole_rise() {
        let stair = |shape: Option<&str>| crate::model::Stair {
            id: "s".into(), level_id: "l".into(), ax: 0.0, ay: 0.0, bx: 3.0, by: 0.0, width: 1.0,
            kind: None, railing_type: None, baluster: None, shape: shape.map(str::to_string), path: None, turn: None, railings: Some("both".into()), material_id: None,
        };
        for shape in [None, Some("landing"), Some("l"), Some("u")] {
            let (blocks, rails) = stair_shape(&stair(shape), 3.0);
            assert_eq!(blocks.len(), 18, "{shape:?}: one block a riser");
            let top = blocks.iter().map(|b| b.top).fold(0.0, f64::max);
            assert!((top - 3.0).abs() < 1e-9, "{shape:?}");
            // A rail each side of each flight, and round the open edges of the landing.
            let expected = match shape { None => 2, Some("u") => 7, _ => 6 };
            assert_eq!(rails.len(), expected, "{shape:?}");
        }
        // An L stair's second flight runs square to the first; a U stair's comes back beside it.
        let far = |shape| stair_shape(&stair(Some(shape)), 3.0).0.iter().flat_map(|b| b.corners()).fold((f64::MIN, f64::MIN), |m, p| (m.0.max(p.x), m.1.max(p.y)));
        let (l, u) = (far("l"), far("u"));
        assert!(l.1 > 3.0 && (l.0 - 4.0).abs() < 1e-9, "{l:?}");
        assert!((u.1 - 1.6).abs() < 1e-9 && (u.0 - 4.0).abs() < 1e-9, "{u:?}");
    }

    #[test]
    fn a_curved_wall_runs_through_its_bulge_from_end_to_end() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3,"bulge":2}]}"#,
        )
        .unwrap();
        let arc = wall_arc(&p.walls[0]).unwrap();
        // A half circle of radius 2 on the wall's left (up the plan), from one end to the other.
        assert!(arc[0].distance(Point { x: 0.0, y: 0.0 }) < 1e-9 && arc[arc.len() - 1].distance(Point { x: 4.0, y: 0.0 }) < 1e-9);
        assert!(arc.iter().all(|q| (q.distance(Point { x: 2.0, y: 0.0 }) - 2.0).abs() < 1e-9));
        assert!(arc.iter().any(|q| q.distance(Point { x: 2.0, y: -2.0 }) < 0.2), "it bulges up the plan");
        assert!(wall_arc(&crate::model::Wall { bulge: None, ..p.walls[0].clone() }).is_none());
    }

    #[test]
    fn a_roof_by_extrusion_pushes_a_section_along_a_rectangle() {
        let slab = |shape: &str, profile: Option<Vec<Point>>| crate::model::Slab {
            id: "r".into(), level_id: "l".into(), kind: "roof".into(), points: rect(6.0, 4.0), thickness: 0.2, pitch: 45.0,
            overhang: None, profile, fascia: None, gutter: None, soffit: None, structural: None, gables: vec![], shape: Some(shape.into()), height: None, type_id: None, material_id: None,
        };
        let top = |t: &[f64]| t.chunks(3).map(|v| v[1]).fold(f64::MIN, f64::max);
        // A shed climbs the whole 4 m width at 45 degrees; a barrel and a butterfly rise half of that.
        assert!((top(&roof_faces(&slab("shed", None))) - 4.0).abs() < 1e-9);
        assert!((top(&roof_faces(&slab("barrel", None))) - 2.0).abs() < 1e-9);
        let butterfly = roof_faces(&slab("butterfly", None));
        assert!(roof_height(&butterfly, Point { x: 3.0, y: 2.0 }).unwrap().abs() < 1e-9, "the valley is at the eaves");
        let drawn = roof_faces(&slab("profile", Some(vec![Point { x: 0.0, y: 0.0 }, Point { x: 0.25, y: 1.5 }, Point { x: 1.0, y: 0.5 }])));
        assert_eq!(drawn.len(), 2 * 2 * 9);
        assert!((roof_height(&drawn, Point { x: 3.0, y: 1.0 }).unwrap() - 1.5).abs() < 1e-9);
    }

    #[test]
fn hip_roofs_on_any_outline() {
        let p = |x: f64, y: f64| Point { x, y };
        // The plan area the roof covers, and its highest point.
        let measure = |pts: &[Point]| {
            let t = roof_triangles(pts, 45.0, false);
            let area: f64 = t.chunks_exact(9).map(|t| (((t[3] - t[0]) * (t[8] - t[2]) - (t[5] - t[2]) * (t[6] - t[0])) / 2.0).abs()).sum();
            let top = t.chunks_exact(9).flat_map(|t| [t[1], t[4], t[7]]).fold(0.0, f64::max);
            (area, top, t)
        };
        // A right triangle with legs of 4: it rises to its incentre, 4 - 2√2 in from each side.
        let (area, top, _) = measure(&[p(0.0, 0.0), p(4.0, 0.0), p(0.0, 4.0)]);
        assert!((area - 8.0).abs() < 1e-6 && (top - (4.0 - 2.0 * 2f64.sqrt())).abs() < 1e-6, "{area} {top}");
        // An L of two wings 4 wide: covered once, ridges at 2, a valley at the inner corner, whichever way it is drawn.
        let mut l = vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 4.0), p(4.0, 4.0), p(4.0, 10.0), p(0.0, 10.0)];
        for _ in 0..2 {
            let (area, top, t) = measure(&l);
            assert!((area - 64.0).abs() < 1e-6 && (top - 2.0).abs() < 1e-6, "{area} {top}");
            // On each wing's centre line the roof is at its ridge; over the inner corner it is on the ground.
            assert!((roof_height(&t, p(7.0, 2.0)).unwrap() - 2.0).abs() < 1e-6);
            assert!((roof_height(&t, p(2.0, 7.0)).unwrap() - 2.0).abs() < 1e-6);
            // The valley climbs from the ground at the inner corner to the ridges' meeting point.
            assert!(roof_height(&t, p(3.999, 3.999)).unwrap() < 0.01);
            assert!((roof_height(&t, p(3.0, 3.0)).unwrap() - 1.0).abs() < 1e-6);
            assert!((roof_height(&t, p(2.0, 2.0)).unwrap() - 2.0).abs() < 1e-6);
            assert!(roof_height(&t, p(4.001, 4.001)).is_none());
            l.reverse();
        }
        // A T: the stem's corner splits the outline; still covered exactly once.
        let (area, top, _) = measure(&[p(0.0, 0.0), p(12.0, 0.0), p(12.0, 4.0), p(8.0, 4.0), p(8.0, 10.0), p(4.0, 10.0), p(4.0, 4.0), p(0.0, 4.0)]);
        assert!((area - 72.0).abs() < 1e-6 && (top - 2.0).abs() < 1e-6, "{area} {top}");
        // A U: two inward corners meet the far side.
        let (area, top, _) = measure(&[p(0.0, 0.0), p(12.0, 0.0), p(12.0, 10.0), p(8.0, 10.0), p(8.0, 4.0), p(4.0, 4.0), p(4.0, 10.0), p(0.0, 10.0)]);
        assert!((area - 96.0).abs() < 1e-6 && (top - 2.0).abs() < 1e-6, "{area} {top}");
        assert!(roof_triangles(&[p(0.0, 0.0), p(4.0, 0.0)], 20.0, false).is_empty());
    }

    #[test]
    fn a_face_located_wall_runs_half_a_thickness_from_its_line() {
        let mut wall = Wall {
            id: "w".into(), level_id: "l".into(), ax: 0.0, ay: 0.0, bx: 4.0, by: 0.0, thickness: 0.2, height: 3.0,
            type_id: None, material_id: None, location: None, core: None, base_offset: None, structural: None, top_level: None, top_offset: None, slant: None, attach: None, unjoined: None, bulge: None, taper: None, profile: None, curtain: None,
        };
        assert_eq!(wall_centre(&wall), (0.0, 0.0, 4.0, 0.0));
        wall.location = Some(1); // the line is the exterior face, which is on the left (up the screen)
        assert_eq!(wall_centre(&wall), (0.0, 0.1, 4.0, 0.1));
        wall.location = Some(2);
        assert_eq!(wall_centre(&wall), (0.0, -0.1, 4.0, -0.1));
    }

    #[test]
    fn a_table_is_a_top_and_four_legs() {
        assert_eq!(component_parts("table", 1.6, 0.9, 0.75).len(), 5);
        assert_eq!(component_parts("unknown", 1.0, 1.0, 1.0).len(), 1);
    }

    #[test]
    fn a_spiral_stair_turns_once_round_its_post() {
        let stair = crate::model::Stair { id: "s".into(), level_id: "l".into(), ax: 0.0, ay: 0.0, bx: 1.5, by: 0.0, width: 1.1, kind: None, railing_type: None, baluster: None, shape: Some("spiral".into()), path: None, turn: None, railings: None, material_id: None };
        let (blocks, rails) = stair_shape(&stair, 3.06);
        // Eighteen risers of 170 mm, and the post.
        assert_eq!((blocks.len(), rails.len()), (19, 0));
        let treads = &blocks[..18];
        assert!((treads[17].top - 3.06).abs() < 1e-9 && (treads[0].top - 0.17).abs() < 1e-9);
        // Each tread reaches from 0.4 out to the radius, and they go once round.
        assert!(treads.iter().all(|t| (t.x0 - 0.4).abs() < 1e-9 && (t.x1 - 1.5).abs() < 1e-9));
        let swept = treads[17].angle - treads[0].angle;
        assert!((swept - std::f64::consts::TAU * 17.0 / 18.0).abs() < 1e-9, "{swept}");
        // With handrails asked for, one runs round its outside: a piece a tread, the last ending at the top.
        let railed = crate::model::Stair { railings: Some("both".into()), ..stair.clone() };
        let rails = stair_shape(&railed, 3.06).1;
        assert_eq!(rails.len(), 18);
        assert!((rails[17].y1 - 3.06).abs() < 1e-9 && rails[0].y0 == 0.0);
        // Turning left, it goes the other way.
        let left = crate::model::Stair { turn: Some("left".into()), ..stair };
        assert!(stair_shape(&left, 3.06).0[1].angle < 0.0);
    }

    #[test]
    fn gable_ends_can_be_chosen_edge_by_edge_on_any_outline() {
        let p = |x: f64, y: f64| Point { x, y };
        let measure = |pts: &[Point], gables: &[usize]| {
            let quads = hip_quads_with(pts, gables);
            let area: f64 = quads.iter().map(|q| (((q[3] - q[0]) * (q[10] - q[1]) - (q[9] - q[0]) * (q[4] - q[1])).abs() + ((q[6] - q[3]) * (q[10] - q[4]) - (q[9] - q[3]) * (q[7] - q[4])).abs()) / 2.0).sum();
            let top = quads.iter().flat_map(|q| [q[2], q[5], q[8], q[11]]).fold(0.0, f64::max);
            (area, top, quads.len())
        };
        // A rectangle 8 by 4 with its two short ends as gables: two slopes meeting on a ridge the whole length.
        let rect = [p(0.0, 0.0), p(8.0, 0.0), p(8.0, 4.0), p(0.0, 4.0)];
        let (area, top, pieces) = measure(&rect, &[1, 3]);
        assert!((area - 32.0).abs() < 1e-6 && (top - 2.0).abs() < 1e-6 && pieces == 2, "{area} {top} {pieces}");
        // Drawn the other way round, the same edges are still the gables.
        let turned: Vec<Point> = rect.iter().rev().cloned().collect();
        let (area, top, pieces) = measure(&turned, &[1, 3]);
        assert!((area - 32.0).abs() < 1e-6 && (top - 2.0).abs() < 1e-6 && pieces == 2, "{area} {top} {pieces}");
        // One gable end only: a hip at the other. Still covered once.
        let (area, top, _) = measure(&rect, &[1]);
        assert!((area - 32.0).abs() < 1e-6 && (top - 2.0).abs() < 1e-6, "{area} {top}");
        // An L with a gable at the end of each wing.
        let l = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 4.0), p(4.0, 4.0), p(4.0, 10.0), p(0.0, 10.0)];
        let (area, top, _) = measure(&l, &[1, 4]);
        assert!((area - 64.0).abs() < 1e-6 && (top - 2.0).abs() < 1e-6, "{area} {top}");
        assert!(hip_quads_with(&rect, &[0, 1, 2, 3]).is_empty());
    }
}
