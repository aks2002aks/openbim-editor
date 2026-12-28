//! The model as triangles for the 3D view.
//!
//! The scene's axes are the view's: x across, y up, z down the plan (plan y).
//! Every element is one run of triangles in a shared vertex buffer, with a
//! line of facts beside it saying whose it is and how to shade it. Triangles
//! wind counter-clockwise seen from outside.

use crate::geometry::{in_polygon, offset_polygon, roof_faces, roof_height, wall_arc, wall_centre};
use crate::model::{Kind, Point, Project, Sel, Wall};
use crate::solids::{Form, Look, Solid};
use serde::Serialize;

/// One element's triangles, and what the view needs to draw and pick them.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub level_id: String,
    /// What it is shaded as when it has no material of its own: "wall",
    /// "door", "glass", "floor", "roof", "ceiling" or "structure".
    pub role: &'static str,
    /// Its material's colour (0xRRGGBB) and transparency (0 to 100), if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transparency: Option<f64>,
    /// Its material's id, where that material has a picture of its surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// Its material's appearance in the realistic style, where it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roughness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metalness: Option<f64>,
    /// Its first vertex in the buffer, and how many vertices it has.
    pub start: usize,
    pub count: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    /// x, y, z of every vertex: three vertices a triangle.
    pub positions: Vec<f32>,
    pub items: Vec<Item>,
}

/// An element's own axes in the scene: x along it, y up, z across it.
struct Frame {
    origin: Point,
    base: f64,
    cos: f64,
    sin: f64,
    /// How far it leans across itself for each metre up: a slanted wall.
    slant: f64,
    /// How much it climbs for each metre along: a sloped pipe.
    slope: f64,
}

impl Frame {
    /// At a plan point and height, its x axis turned `angle` radians clockwise as seen in plan.
    fn new(origin: Point, base: f64, angle: f64) -> Self {
        Frame { origin, base, cos: angle.cos(), sin: angle.sin(), slant: 0.0, slope: 0.0 }
    }

    fn along(a: Point, b: Point, base: f64) -> Self {
        Frame::new(a, base, (b.y - a.y).atan2(b.x - a.x))
    }

    fn world(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let z = z + y * self.slant;
        [self.origin.x + x * self.cos - z * self.sin, self.base + y + x * self.slope, self.origin.y + x * self.sin + z * self.cos]
    }
}

/// The signed area of a boundary: positive when it runs counter-clockwise with y up.
fn signed_area(points: &[Point]) -> f64 {
    let n = points.len();
    (0..n).map(|i| points[i].x * points[(i + 1) % n].y - points[(i + 1) % n].x * points[i].y).sum::<f64>() / 2.0
}

/// Cut a simple boundary into triangles by clipping ears. Each triangle is
/// three indices into `points`, counter-clockwise with y up.
pub fn triangulate(points: &[Point]) -> Vec<[usize; 3]> {
    let n = points.len();
    if n < 3 {
        return vec![];
    }
    let mut ring: Vec<usize> = (0..n).collect();
    if signed_area(points) < 0.0 {
        ring.reverse();
    }
    let cross = |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let inside = |p: Point, a: Point, b: Point, c: Point| cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0;
    let mut out = Vec::with_capacity(n - 2);
    while ring.len() > 3 {
        let m = ring.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (points[ring[(i + m - 1) % m]], points[ring[i]], points[ring[(i + 1) % m]]);
            // A convex corner with no other corner inside it.
            cross(a, b, c) > 1e-12
                && !ring.iter().any(|&k| {
                    let p = points[k];
                    p != a && p != b && p != c && inside(p, a, b, c)
                })
        });
        // A boundary that crosses itself has no ear to find: fan what is left instead of giving up.
        let i = ear.unwrap_or(0);
        out.push([ring[(i + m - 1) % m], ring[i], ring[(i + 1) % m]]);
        ring.remove(i);
    }
    out.push([ring[0], ring[1], ring[2]]);
    out
}

/// Cut a boundary with openings in it into triangles. Each opening is joined
/// to the outline by a bridge, which makes one ring to clip ears from; the
/// triangles index into the ring that is returned with them.
pub fn triangulate_with_holes(outer: &[Point], holes: &[Vec<Point>]) -> (Vec<Point>, Vec<[usize; 3]>) {
    let mut ring: Vec<Point> = outer.to_vec();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    let cross = |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    // Whether two segments properly cross (sharing an end does not count).
    let crosses = |a: Point, b: Point, c: Point, d: Point| {
        if a == c || a == d || b == c || b == d {
            return false;
        }
        let (d1, d2, d3, d4) = (cross(c, d, a), cross(c, d, b), cross(a, b, c), cross(a, b, d));
        ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0))
    };
    // Rightmost openings first, so that each bridges to an outline that already includes those beyond it.
    let mut order: Vec<&Vec<Point>> = holes.iter().filter(|h| h.len() >= 3).collect();
    let right = |h: &Vec<Point>| h.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    order.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for (k, hole) in order.iter().enumerate() {
        // An opening runs the other way round from the outline.
        let mut hole: Vec<Point> = (*hole).clone();
        if signed_area(&hole) > 0.0 {
            hole.reverse();
        }
        let start = (0..hole.len()).max_by(|&i, &j| hole[i].x.total_cmp(&hole[j].x)).unwrap_or(0);
        let m = hole[start];
        // The nearest corner of the ring that the bridge reaches without crossing anything.
        let clear = |q: Point| {
            let n = ring.len();
            (0..n).all(|i| !crosses(m, q, ring[i], ring[(i + 1) % n]))
                && order[k..].iter().all(|h| (0..h.len()).all(|i| !crosses(m, q, h[i], h[(i + 1) % h.len()])))
        };
        let mut candidates: Vec<usize> = (0..ring.len()).collect();
        candidates.sort_by(|&i, &j| ring[i].distance(m).total_cmp(&ring[j].distance(m)));
        let Some(&at) = candidates.iter().find(|&&i| clear(ring[i])) else { continue };
        let mut joined = Vec::with_capacity(ring.len() + hole.len() + 2);
        joined.extend_from_slice(&ring[..=at]);
        joined.extend((0..=hole.len()).map(|i| hole[(start + i) % hole.len()]));
        joined.extend_from_slice(&ring[at..]);
        ring = joined;
    }
    let tris = triangulate(&ring);
    (ring, tris)
}

struct Builder<'a> {
    project: &'a Project,
    scene: Scene,
    /// For the wall being built: where along it each end is cut on a slant to meet the walls it joins, as (the
    /// end's place along the wall, how far past it the exterior face stops, how far past it the interior face
    /// stops). The wall's middle line stops at the end itself.
    skew: [Option<(f64, f64, f64, bool)>; 2],
}

impl Builder<'_> {
    fn tri(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3]) {
        for v in [a, b, c] {
            self.scene.positions.extend(v.map(|n| n as f32));
        }
    }

    fn quad(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// A box in a frame, from (x0, y0, z0) to (x1, y1, z1). Nothing if it has no size.
    #[allow(clippy::too_many_arguments)]
    fn boxed(&mut self, f: &Frame, x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) {
        if x1 - x0 < 0.001 || y1 - y0 < 0.001 || z1 - z0 < 0.001 {
            return;
        }
        let w = |x, y, z| f.world(x, y, z);
        self.quad(w(x1, y0, z0), w(x1, y1, z0), w(x1, y1, z1), w(x1, y0, z1)); // +x
        self.quad(w(x0, y0, z0), w(x0, y0, z1), w(x0, y1, z1), w(x0, y1, z0)); // -x
        self.quad(w(x0, y1, z0), w(x0, y1, z1), w(x1, y1, z1), w(x1, y1, z0)); // +y
        self.quad(w(x0, y0, z0), w(x1, y0, z0), w(x1, y0, z1), w(x0, y0, z1)); // -y
        self.quad(w(x0, y0, z1), w(x1, y0, z1), w(x1, y1, z1), w(x0, y1, z1)); // +z
        self.quad(w(x0, y0, z0), w(x0, y1, z0), w(x1, y1, z0), w(x1, y0, z0)); // -z
    }

    /// A boundary in plan pushed up from `y0` to `y1`.
    /// A blend: a base outline at one height joined by straight sides to a top outline with as many corners at another.
    fn blend(&mut self, base: &[Point], top: &[Point], y0: f64, y1: f64) {
        let at = |p: Point, y: f64| [p.x, y, p.y];
        for [a, b, c] in triangulate(base) {
            self.tri(at(base[a], y0), at(base[b], y0), at(base[c], y0));
            self.tri(at(top[a], y1), at(top[c], y1), at(top[b], y1));
        }
        let n = base.len();
        let forward = signed_area(base) > 0.0;
        for i in 0..n {
            let (i0, i1) = if forward { ((i + 1) % n, i) } else { (i, (i + 1) % n) };
            self.quad(at(base[i0], y0), at(base[i1], y0), at(top[i1], y1), at(top[i0], y1));
        }
    }

    fn prism(&mut self, points: &[Point], y0: f64, y1: f64) {
        let at = |p: Point, y: f64| [p.x, y, p.y];
        for [a, b, c] in triangulate(points) {
            let (a, b, c) = (points[a], points[b], points[c]);
            // Counter-clockwise in plan faces down the y axis: so the bottom as it is, the top reversed.
            self.tri(at(a, y0), at(b, y0), at(c, y0));
            self.tri(at(a, y1), at(c, y1), at(b, y1));
        }
        let n = points.len();
        let forward = signed_area(points) > 0.0;
        for i in 0..n {
            let (a, b) = if forward { (points[(i + 1) % n], points[i]) } else { (points[i], points[(i + 1) % n]) };
            self.quad(at(a, y0), at(b, y0), at(b, y1), at(a, y1));
        }
    }

    /// A boundary with openings cut through it, pushed up from `y0` to `y1`.
    fn prism_with_holes(&mut self, points: &[Point], holes: &[Vec<Point>], y0: f64, y1: f64) {
        if holes.is_empty() {
            return self.prism(points, y0, y1);
        }
        let at = |p: Point, y: f64| [p.x, y, p.y];
        let (ring, tris) = triangulate_with_holes(points, holes);
        for [a, b, c] in tris {
            let (a, b, c) = (ring[a], ring[b], ring[c]);
            self.tri(at(a, y0), at(b, y0), at(c, y0));
            self.tri(at(a, y1), at(c, y1), at(b, y1));
        }
        // The outer edge faces out; the edge of each opening faces into it.
        for (loop_, hole) in std::iter::once((points, false)).chain(holes.iter().map(|h| (h.as_slice(), true))) {
            let n = loop_.len();
            let forward = (signed_area(loop_) > 0.0) != hole;
            for i in 0..n {
                let (a, b) = if forward { (loop_[(i + 1) % n], loop_[i]) } else { (loop_[i], loop_[(i + 1) % n]) };
                self.quad(at(a, y0), at(b, y0), at(b, y1), at(a, y1));
            }
        }
    }

    /// Wall from `y0` up to a top that may slope: one block for each run of `tops`.
    /// `half` is half the wall's thickness at its base, and `taper` what that becomes at a height: (half at the top, the height).
    /// `band` is the part of the thickness to build, from -1 (the exterior face) to 1 (the interior): the whole wall, or one layer of it.
    fn rising(&mut self, f: &Frame, tops: &[(f64, f64, f64, f64)], y0: f64, half: f64, taper: (f64, f64), band: (f64, f64)) {
        let at = |y: f64| half + (taper.0 - half) * (y / taper.1.max(1e-9)).clamp(0.0, 1.0);
        for &(x0, x1, t0, t1) in tops {
            if x1 - x0 < 0.001 || (t0 - y0 < 0.001 && t1 - y0 < 0.001) {
                continue;
            }
            let (t0, t1) = (t0.max(y0), t1.max(y0));
            // `side` is -1 or 1: the face across the wall; a tapered wall is narrower the higher it goes.
            let skew = self.skew;
            let w = |x: f64, y: f64, side: f64| {
                let across = if side < 0.0 { band.0 } else { band.1 };
                // A mitred end: each face stops where it meets the other wall's.
                let x = x + skew.iter().flatten().find(|(end, _, _, _)| (x - end).abs() < 1e-9).map_or(0.0, |(_, outer, inner, pointed)| {
                    // An end that comes to a point stops on the middle line at the end itself; any other runs
                    // straight from where one face stops to where the other does.
                    if *pointed {
                        if across < 0.0 { -across * outer } else { across * inner }
                    } else {
                        outer + (inner - outer) * (across + 1.0) / 2.0
                    }
                });
                f.world(x, y, across * at(y))
            };
            let (z0, z1) = (-1.0, 1.0);
            self.quad(w(x1, y0, z0), w(x1, t1, z0), w(x1, t1, z1), w(x1, y0, z1)); // +x
            self.quad(w(x0, y0, z0), w(x0, y0, z1), w(x0, t0, z1), w(x0, t0, z0)); // -x
            self.quad(w(x0, t0, z0), w(x0, t0, z1), w(x1, t1, z1), w(x1, t1, z0)); // top
            self.quad(w(x0, y0, z0), w(x1, y0, z0), w(x1, y0, z1), w(x0, y0, z1)); // bottom
            self.quad(w(x0, y0, z1), w(x1, y0, z1), w(x1, t1, z1), w(x0, t0, z1)); // +z
            self.quad(w(x0, y0, z0), w(x0, t0, z0), w(x1, t1, z0), w(x1, y0, z0)); // -z
        }
    }

    /// One piece in a frame.
    fn form(&mut self, f: &Frame, form: &Form) {
        match form {
            Form::Box([x0, x1, y0, y1, z0, z1]) => self.boxed(f, *x0, *x1, *y0, *y1, *z0, *z1),
            Form::Side(side, z0, z1) => {
                let points: Vec<Point> = side.iter().map(|p| Point::new(p.0, p.1)).collect();
                let at = |p: Point, z: f64| f.world(p.x, p.y, z);
                for [a, b, c] in triangulate(&points) {
                    let (a, b, c) = (points[a], points[b], points[c]);
                    self.tri(at(a, *z1), at(b, *z1), at(c, *z1));
                    self.tri(at(a, *z0), at(c, *z0), at(b, *z0));
                }
                let n = points.len();
                let forward = signed_area(&points) > 0.0;
                for i in 0..n {
                    let (a, b) = if forward { (points[i], points[(i + 1) % n]) } else { (points[(i + 1) % n], points[i]) };
                    self.quad(at(a, *z1), at(a, *z0), at(b, *z0), at(b, *z1));
                }
            }
            Form::Plan(outline, y0, y1) => {
                let points: Vec<Point> = outline.iter().map(|p| Point::new(p.0, p.1)).collect();
                let at = |p: Point, y: f64| f.world(p.x, y, p.y);
                for [a, b, c] in triangulate(&points) {
                    let (a, b, c) = (points[a], points[b], points[c]);
                    self.tri(at(a, *y0), at(b, *y0), at(c, *y0));
                    self.tri(at(a, *y1), at(c, *y1), at(b, *y1));
                }
                let n = points.len();
                let forward = signed_area(&points) > 0.0;
                for i in 0..n {
                    let (a, b) = if forward { (points[(i + 1) % n], points[i]) } else { (points[i], points[(i + 1) % n]) };
                    self.quad(at(a, *y0), at(b, *y0), at(b, *y1), at(a, *y1));
                }
            }
            Form::Bar(from, to, r0, r1) => self.bar(f, *from, *to, *r0, *r1),
            Form::Ball(mid, radii) => {
                const ROUND: usize = 20;
                const UP: usize = 10;
                let at = |i: usize, k: usize| {
                    let (t, u) = (std::f64::consts::TAU * (k % ROUND) as f64 / ROUND as f64, std::f64::consts::PI * i as f64 / UP as f64);
                    f.world(mid[0] + radii[0] * u.sin() * t.cos(), mid[1] - radii[1] * u.cos(), mid[2] + radii[2] * u.sin() * t.sin())
                };
                for i in 0..UP {
                    for k in 0..ROUND {
                        if i > 0 {
                            self.tri(at(i, k), at(i + 1, k + 1), at(i, k + 1));
                        }
                        if i < UP - 1 {
                            self.tri(at(i, k), at(i + 1, k), at(i + 1, k + 1));
                        }
                    }
                }
            }
        }
    }

    /// A round bar or a cone between two points of a frame.
    fn bar(&mut self, f: &Frame, a: [f64; 3], b: [f64; 3], r0: f64, r1: f64) {
        // Enough sides that the edges drawn on the model leave them out.
        const ROUND: usize = 20;
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len < 1e-6 {
            return;
        }
        let d = d.map(|v| v / len);
        // Two directions square to it and to each other.
        let other = if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let cross = |p: [f64; 3], q: [f64; 3]| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
        let u = cross(other, d);
        let l = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        let u = u.map(|v| v / l);
        let v = cross(d, u);
        let ring = |c: [f64; 3], r: f64, k: usize| {
            let t = std::f64::consts::TAU * (k % ROUND) as f64 / ROUND as f64;
            let p = [0, 1, 2].map(|i| c[i] + r * (u[i] * t.cos() + v[i] * t.sin()));
            f.world(p[0], p[1], p[2])
        };
        let (ca, cb) = (f.world(a[0], a[1], a[2]), f.world(b[0], b[1], b[2]));
        for k in 0..ROUND {
            self.quad(ring(a, r0, k), ring(a, r0, k + 1), ring(b, r1, k + 1), ring(b, r1, k));
            self.tri(ca, ring(a, r0, k + 1), ring(a, r0, k));
            self.tri(cb, ring(b, r1, k), ring(b, r1, k + 1));
        }
    }

    /// An element made of pieces: one run of triangles for each finish they have.
    fn solids(&mut self, pieces: &[Solid], elevation: f64, kind: Kind, id: &str, level_id: &str) {
        let mut looks: Vec<Look> = vec![];
        for p in pieces {
            if !looks.contains(&p.look) {
                looks.push(p.look);
            }
        }
        for look in looks {
            let start = self.mark();
            for p in pieces.iter().filter(|p| p.look == look) {
                let mut f = Frame::new(p.origin, elevation + p.base, p.angle);
                f.slope = p.slope;
                self.form(&f, &p.form);
            }
            match look {
                Look::Own => self.item(start, kind, id, level_id, "structure", true),
                Look::Second(color) => {
                    let project = self.project;
                    let given = project.components.iter().find(|c| kind == Kind::Component && c.id == id).and_then(|c| project.material(c.second_material_id.as_deref()?));
                    let count = self.mark() - start;
                    if count > 0 {
                        self.scene.items.push(Item {
                            kind, id: id.into(), level_id: level_id.into(), role: "structure", start, count,
                            color: Some(given.map_or(color, |m| m.color)), transparency: Some(given.map_or(0.0, |m| m.transparency)),
                            material: given.filter(|m| m.texture.is_some()).map(|m| m.id.clone()), roughness: given.and_then(|m| m.roughness), metalness: given.and_then(|m| m.metalness),
                        });
                    }
                }
                Look::Paint(color, clear) => {
                    let count = self.mark() - start;
                    if count > 0 {
                        self.scene.items.push(Item { kind, id: id.into(), level_id: level_id.into(), role: if clear > 30.0 { "glass" } else { "structure" }, color: Some(color), transparency: Some(clear), material: None, roughness: None, metalness: None, start, count });
                    }
                }
            }
        }
    }

    /// What fills a door's or window's opening in a wall: its leaves, its glass, and the rest of it.
    #[allow(clippy::too_many_arguments)]
    fn opening(&mut self, f: &Frame, x0: f64, x1: f64, y0: f64, y1: f64, half: f64, o: &crate::model::Opening, level_id: &str) {
        let ty = self.project.opening_type(&o.kind, o.type_id.as_deref());
        let made = crate::openings::fill(ty, &o.kind, x1 - x0, y1 - y0, half, (o.hinge.as_deref() == Some("right")) != (o.flipped == Some(true)));
        let mut looks: Vec<Look> = vec![];
        for (_, look) in &made {
            if !looks.contains(look) {
                looks.push(*look);
            }
        }
        for look in looks {
            let start = self.mark();
            for (form, _) in made.iter().filter(|p| p.1 == look) {
                self.form(f, &form.moved(x0, y0, 0.0));
            }
            let count = self.mark() - start;
            match look {
                Look::Own => self.item(start, Kind::Opening, &o.id, level_id, "door", false),
                crate::solids::GLASS => self.item(start, Kind::Opening, &o.id, level_id, "glass", false),
                Look::Paint(color, clear) if count > 0 => self.scene.items.push(Item { kind: Kind::Opening, id: o.id.clone(), level_id: level_id.into(), role: "structure", color: Some(color), transparency: Some(clear), material: None, roughness: None, metalness: None, start, count }),
                Look::Paint(..) | Look::Second(_) => {}
            }
        }
    }

    /// Close the run of triangles begun at `start` as one element's.
    fn item(&mut self, start: usize, kind: Kind, id: &str, level_id: &str, role: &'static str, shaded: bool) {
        let count = self.scene.positions.len() / 3 - start;
        if count == 0 {
            return;
        }
        let material = if shaded { self.project.element_material(&Sel::new(kind, id)) } else { None };
        self.scene.items.push(Item {
            kind,
            id: id.to_string(),
            level_id: level_id.to_string(),
            role,
            color: material.map(|m| m.color),
            transparency: material.map(|m| m.transparency),
            material: material.filter(|m| m.texture.is_some()).map(|m| m.id.clone()),
            roughness: material.and_then(|m| m.roughness),
            metalness: material.and_then(|m| m.metalness),
            start,
            count,
        });
    }

    fn mark(&self) -> usize {
        self.scene.positions.len() / 3
    }
}

/// The whole model as triangles.
pub fn scene(project: &Project) -> Scene {
    crate::quick::with(project, || whole(project))
}

fn whole(project: &Project) -> Scene {
    let mut b = Builder { project, scene: without_components(project), skew: [None, None] };
    for c in &project.components {
        let Some(level) = project.level(&c.level_id) else { continue };
        b.solids(&project.component_pieces(c), level.elevation, Kind::Component, &c.id, &c.level_id);
    }
    b.scene
}

/// One component by itself, as if it stood unturned at the origin on a level at height 0.
pub fn component_alone(project: &Project, c: &crate::model::Component) -> Scene {
    let mut b = Builder { project, scene: Scene::default(), skew: [None, None] };
    let at_origin: Vec<Solid> = project.component_pieces(c).into_iter().map(|s| Solid { origin: Point::new(0.0, 0.0), angle: 0.0, ..s }).collect();
    b.solids(&at_origin, 0.0, Kind::Component, &c.id, &c.level_id);
    b.scene
}

/// One component as it stands in the model.
pub fn component_in_place(project: &Project, c: &crate::model::Component) -> Scene {
    let mut b = Builder { project, scene: Scene::default(), skew: [None, None] };
    if let Some(level) = project.level(&c.level_id) {
        b.solids(&project.component_pieces(c), level.elevation, Kind::Component, &c.id, &c.level_id);
    }
    b.scene
}

/// The model without its components.
pub fn without_components(project: &Project) -> Scene {
    crate::quick::with(project, || all_but_components(project))
}

fn all_but_components(project: &Project) -> Scene {
    let mut b = Builder { project, scene: Scene::default(), skew: [None, None] };
    let p = project;

    for wall in &p.walls {
        let (Some(level), length) = (p.level(&wall.level_id), wall.length()) else { continue };
        if length < 0.001 {
            continue;
        }
        let (cax, cay, cbx, cby) = wall_centre(wall);
        let mut frame = Frame::along(Point::new(cax, cay), Point::new(cbx, cby), level.elevation + wall.base_offset.unwrap_or(0.0));
        frame.slant = wall.slant.unwrap_or(0.0).clamp(-80.0, 80.0).to_radians().tan();
        let half = wall.thickness / 2.0;
        if let Some(grid) = wall.curtain {
            // A curtain wall: glass and mullions on its grid lines, left open where a door or window stands in it.
            let mut gaps: Vec<(f64, f64, f64, f64, &crate::model::Opening)> = crate::quick::openings_of(p, &wall.id)
                .into_iter()
                .map(|o| ((o.offset - o.width / 2.0).max(0.0), (o.offset + o.width / 2.0).min(length), o.sill, (o.sill + o.height).min(wall.height), o))
                .collect();
            gaps.sort_by(|x, y| x.0.total_cmp(&y.0));
            // The stretches of the wall with nothing set in them.
            let mut clear = vec![];
            let mut cursor = 0.0;
            for g in &gaps {
                if g.0 > cursor {
                    clear.push((cursor, g.0));
                }
                cursor = cursor.max(g.1);
            }
            clear.push((cursor, length));
            let start = b.mark();
            for &(x0, x1) in &clear {
                b.boxed(&frame, x0, x1, 0.0, wall.height, -0.012, 0.012);
            }
            for g in &gaps {
                b.boxed(&frame, g.0, g.1, 0.0, g.2, -0.012, 0.012);
                b.boxed(&frame, g.0, g.1, g.3, wall.height, -0.012, 0.012);
            }
            // Its panels: glass, or solid ones in the wall's own material.
            b.item(start, Kind::Wall, &wall.id, &wall.level_id, if grid.solid { "wall" } else { "glass" }, grid.solid);
            let start = b.mark();
            let m = grid.mullion / 2.0;
            for x in p.curtain_lines(wall) {
                // A mullion stops at an opening it would cross, and carries on above it.
                match gaps.iter().find(|g| x > g.0 + 1e-6 && x < g.1 - 1e-6) {
                    Some(g) => {
                        b.boxed(&frame, x - m, x + m, 0.0, g.2, -half, half);
                        b.boxed(&frame, x - m, x + m, g.3, wall.height, -half, half);
                    }
                    None => b.boxed(&frame, x - m, x + m, 0.0, wall.height, -half, half),
                }
            }
            for y in Wall::grid_lines(wall.height, grid.v) {
                let (y0, y1) = ((y - m).max(0.0), (y + m).min(wall.height));
                let mut from = 0.0;
                for g in gaps.iter().filter(|g| y > g.2 + 1e-6 && y < g.3 - 1e-6) {
                    b.boxed(&frame, from, g.0, y0, y1, -half, half);
                    from = g.1;
                }
                b.boxed(&frame, from, length, y0, y1, -half, half);
            }
            // A frame round each opening.
            for g in &gaps {
                b.boxed(&frame, g.0 - m, g.0 + m, g.2, g.3, -half, half);
                b.boxed(&frame, g.1 - m, g.1 + m, g.2, g.3, -half, half);
                b.boxed(&frame, g.0, g.1, g.3 - m, g.3 + m, -half, half);
            }
            b.item(start, Kind::Wall, &wall.id, &wall.level_id, "mullion", false);
            for g in &gaps {
                b.opening(&frame, g.0 + m, g.1 - m, g.2, g.3 - m, half, g.4, &wall.level_id);
            }
            continue;
        }
        if let Some(arc) = wall_arc(wall) {
            // A curved wall: a short straight piece for each step round its arc, left open at its doors and windows.
            let total = crate::geometry::path_length(&arc);
            let cuts: Vec<(f64, f64, f64, f64, &crate::model::Opening)> = crate::quick::openings_of(p, &wall.id)
                .into_iter()
                .map(|o| ((o.offset - o.width / 2.0).max(0.0), (o.offset + o.width / 2.0).min(total), o.sill, (o.sill + o.height).min(wall.height), o))
                .collect();
            let start = b.mark();
            let mut before = 0.0;
            for s in arc.windows(2) {
                let len = s[0].distance(s[1]);
                let mut piece = Frame::along(s[0], s[1], frame.base);
                piece.slant = frame.slant;
                // Where this piece changes between solid wall and an opening.
                let mut marks = vec![0.0, len];
                for c in &cuts {
                    marks.extend([c.0 - before, c.1 - before].into_iter().filter(|x| *x > 1e-6 && *x < len - 1e-6));
                }
                marks.sort_by(f64::total_cmp);
                for m in marks.windows(2) {
                    let mid = before + (m[0] + m[1]) / 2.0;
                    // A whisker of overlap closes the joints between pieces.
                    let (x0, x1) = (m[0] - 0.005, m[1] + 0.005);
                    match cuts.iter().find(|c| mid > c.0 && mid < c.1) {
                        Some(c) => {
                            b.boxed(&piece, m[0], m[1], 0.0, c.2, -half, half);
                            b.boxed(&piece, m[0], m[1], c.3, wall.height, -half, half);
                        }
                        None => b.boxed(&piece, x0, x1, 0.0, wall.height, -half, half),
                    }
                }
                before += len;
            }
            b.item(start, Kind::Wall, &wall.id, &wall.level_id, "wall", true);
            for c in &cuts {
                if p.opening_type(&c.4.kind, c.4.type_id.as_deref()).is_some_and(|t| t.style == "void") {
                    continue;
                }
                // The leaf or the glass spans straight across its opening.
                let (from, to) = (crate::geometry::path_at(&arc, c.0).0, crate::geometry::path_at(&arc, c.1).0);
                b.opening(&Frame::along(from, to, frame.base), 0.0, from.distance(to), c.2, c.3, half, c.4, &wall.level_id);
            }
            continue;
        }
        // Half the thickness at the top, for a tapered wall, and the height it is reached at.
        let taper = (wall.taper.map_or(half, |t| t.max(0.02) / 2.0), wall.height);
        // What is cut out of the wall: its doors and windows, and any void extrusion that passes through it.
        let mut cuts: Vec<(f64, f64, f64, f64, Option<&crate::model::Opening>)> = crate::quick::openings_of(p, &wall.id)
                .into_iter()
            .map(|o| ((o.offset - o.width / 2.0).max(0.0), (o.offset + o.width / 2.0).min(length), o.sill, (o.sill + o.height).min(wall.height), Some(o)))
            .collect();
        cuts.extend(p.wall_void_cuts(wall).into_iter().map(|(x0, x1, sill, top)| (x0, x1, sill, top, None)));
        cuts.sort_by(|x, y| x.0.total_cmp(&y.0));

        // The wall itself: solid between its openings, with a piece under and over each.
        // Past each end by half the thickness, so that walls meeting at a corner close it.
        // An end marked as not joining stops square at the wall's line.
        // At a butt join one wall runs on to the other's far face and the other stops against it.
        let corners = p.wall_corners(wall);
        let (mut lead, mut tail) = (-corners[0].0, corners[1].0 - length);
        // Where just one other wall ends at this wall's end, at an angle, the two are mitred: each face runs to
        // where it meets the other wall's face, instead of the two walls overlapping in a square.
        let mitres = p.wall_mitres(wall);
        b.skew = [None, None];
        // Where three or more walls meet, each is cut back from the point on both its faces.
        let node_cuts = p.wall_end_cuts(wall);
        if let Some(k) = mitres[0] {
            (lead, b.skew[0]) = (0.0, Some((0.0, -k, k, false)));
        }
        if let Some(k) = mitres[1] {
            (tail, b.skew[1]) = (0.0, Some((length, -k, k, false)));
        }
        if let Some((outer, inner, pointed)) = node_cuts[0] {
            (lead, b.skew[0]) = (0.0, Some((0.0, outer, inner, pointed)));
        }
        if let Some((outer, inner, pointed)) = node_cuts[1] {
            (tail, b.skew[1]) = (0.0, Some((length, outer, inner, pointed)));
        }
        // Such an end comes to a point on the wall's middle line, so the wall is built as two halves there.
        let pointed = node_cuts.iter().flatten().any(|c| c.2);
        // A wall of a layered type is built layer by layer, each in its own material, from the exterior face in.
        // A painted wall is one body in its paint.
        let layers = p.assembly("wall", wall.type_id.as_deref()).filter(|t| t.layers.len() > 1 && wall.material_id.is_none());
        let mut bands: Vec<((f64, f64), Option<&crate::model::Material>)> = match layers {
            Some(ty) => {
                let total: f64 = ty.layers.iter().map(|l| l.thickness).sum::<f64>().max(1e-9);
                let mut from = 0.0;
                ty.layers
                    .iter()
                    .map(|l| {
                        let band = (-1.0 + 2.0 * from / total, -1.0 + 2.0 * (from + l.thickness) / total);
                        from += l.thickness;
                        (band, p.material(&l.material_id))
                    })
                    .collect()
            }
            None if pointed => vec![((-1.0, 0.0), None), ((0.0, 1.0), None)],
            None => vec![((-1.0, 1.0), None)],
        };
        // A reveal: a groove along the exterior face at a height. The outer part of the wall, as deep as the
        // groove, is its own band, left out between the groove's two edges.
        let reveal = p.data.get(&wall.id).and_then(|d| d.get("reveal")).and_then(|r| {
            let get = |k: &str| r.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
            let (height, size, depth) = (get("height"), get("size"), get("depth").min(wall.thickness * 0.6));
            (size > 0.001 && depth > 0.001 && wall.thickness > 0.01).then_some((height, height + size, 2.0 * depth / wall.thickness))
        });
        let mut grooved = 0;
        if let Some((_, _, deep)) = reveal {
            // Every band that lies within the groove's depth is notched; the one it ends in is split there.
            let edge = -1.0 + deep;
            let at = bands.iter().position(|(band, _)| band.1 > edge + 1e-9).unwrap_or(0);
            if bands[at].0 .0 < edge - 1e-9 {
                let outer = ((bands[at].0 .0, edge), bands[at].1);
                bands[at].0 .0 = edge;
                bands.insert(at, outer);
            }
            grooved = bands.iter().filter(|(band, _)| band.1 <= edge + 1e-9).count();
        }
        // Paint on one face only: a skin a few millimetres deep on that side, in the paint's material.
        let paint = |key: &str| p.data.get(&wall.id).and_then(|d| d.get(key)).and_then(|v| v.as_str()).and_then(|id| p.material(id));
        let skin = (2.0 * 0.004 / wall.thickness.max(0.01)).min(0.2);
        if let Some(m) = paint("paintExterior") {
            bands[0].0 .0 = -1.0 + skin;
            bands.insert(0, ((-1.0, -1.0 + skin), Some(m)));
            grooved += usize::from(reveal.is_some());
        }
        if let Some(m) = paint("paintInterior") {
            let last = bands.len() - 1;
            bands[last].0 .1 = 1.0 - skin;
            bands.push(((1.0 - skin, 1.0), Some(m)));
        }
        // Wrapping at openings: the exterior finish turns the corner into each door and window, covering the
        // ends of the layers behind it, which stop that much short of the opening.
        let wrap = layers.filter(|ty| !ty.layers[0].core && p.data.get(&wall.id).and_then(|d| d.get("wrap")).and_then(|v| v.as_bool()) == Some(true)).and_then(|ty| {
            let total: f64 = ty.layers.iter().map(|l| l.thickness).sum::<f64>().max(1e-9);
            let t = ty.layers[0].thickness;
            Some((t, -1.0 + 2.0 * t / total, p.material(&ty.layers[0].material_id)?))
        });
        let mut liners: Vec<(f64, f64, f64, f64)> = vec![];
        let mut lined = false;
        let mut fills = vec![];
        for (n, (band, material)) in bands.iter().enumerate() {
            let start = b.mark();
            let mut cursor = -lead;
            // A layer behind the finish stops short of an opening by the finish's thickness.
            let behind = wrap.filter(|(_, edge, _)| band.0 >= edge - 1e-9).map(|(t, _, _)| t);
            // A band within a reveal's depth is built below the groove and above it, not across it.
            let notch = reveal.filter(|_| n < grooved);
            let rise = |b: &mut Builder, tops: &[(f64, f64, f64, f64)], base: f64| match notch {
                None => b.rising(&frame, tops, base, half, taper, *band),
                Some((low, high, _)) => {
                    let under: Vec<(f64, f64, f64, f64)> = tops.iter().map(|&(x0, x1, t0, t1)| (x0, x1, t0.min(low), t1.min(low))).collect();
                    b.rising(&frame, &under, base, half, taper, *band);
                    b.rising(&frame, tops, base.max(high), half, taper, *band);
                }
            };
            for &(x0, x1, sill, top, opening) in &cuts {
                if x0 < cursor || x1 <= x0 {
                    continue; // overlaps the one before it
                }
                // How far this band stands back from the opening on each side: nothing, unless it is wrapped.
                let w = behind.filter(|w| opening.is_some() && x0 - w >= cursor && x1 + w <= length + tail).unwrap_or(0.0);
                rise(&mut b, &p.wall_tops(wall, cursor, x0 - w), 0.0);
                if w > 0.0 {
                    // Beside the opening the band is there below the sill and above the head only.
                    for (from, to) in [(x0 - w, x0), (x1, x1 + w)] {
                        rise(&mut b, &[(from, to, sill, sill)], 0.0);
                        rise(&mut b, &p.wall_tops(wall, from, to), top);
                        if !lined {
                            liners.push((from, to, sill, top));
                        }
                    }
                }
                rise(&mut b, &[(x0, x1, sill, sill)], 0.0);
                rise(&mut b, &p.wall_tops(wall, x0, x1), top);
                // An opening of a type with nothing in it is left empty.
                if let Some(o) = opening.filter(|o| n == 0 && p.opening_type(&o.kind, o.type_id.as_deref()).is_none_or(|t| t.style != "void")) {
                    fills.push((o, x0, x1, top));
                }
                cursor = x1 + w;
            }
            lined |= behind.is_some();
            rise(&mut b, &p.wall_tops(wall, cursor, length + tail), 0.0);
            match material {
                // A layer, in its own material.
                Some(m) => {
                    let count = b.mark() - start;
                    if count > 0 {
                        b.scene.items.push(Item { kind: Kind::Wall, id: wall.id.clone(), level_id: wall.level_id.clone(), role: "wall", color: Some(m.color), transparency: Some(m.transparency), material: None, roughness: None, metalness: None, start, count });
                    }
                }
                None => b.item(start, Kind::Wall, &wall.id, &wall.level_id, "wall", true),
            }
        }
        // The finish where it wraps: a strip at each jamb, across the layers behind it.
        if let Some((_, edge, m)) = wrap.filter(|_| !liners.is_empty()) {
            let start = b.mark();
            for &(from, to, sill, top) in &liners {
                b.rising(&frame, &[(from, to, top, top)], sill, half, taper, (edge, 1.0));
            }
            let count = b.mark() - start;
            if count > 0 {
                b.scene.items.push(Item { kind: Kind::Wall, id: wall.id.clone(), level_id: wall.level_id.clone(), role: "wall", color: Some(m.color), transparency: Some(m.transparency), material: None, roughness: None, metalness: None, start, count });
            }
        }

        // Where an opening is not a rectangle, the wall goes on between its outline and the rectangle round it.
        let start = b.mark();
        for o in crate::quick::openings_of(p, &wall.id).into_iter() {
            let (x0, x1, top) = ((o.offset - o.width / 2.0).max(0.0), (o.offset + o.width / 2.0).min(length), (o.sill + o.height).min(wall.height));
            if let Some(outline) = crate::openings::outline(p.opening_type(&o.kind, o.type_id.as_deref()), &o.kind, x1 - x0, top - o.sill) {
                for piece in crate::openings::spandrels(&outline, top - o.sill) {
                    b.form(&frame, &Form::Side(piece, -half, half).moved(x0, o.sill, 0.0));
                }
            }
        }
        b.item(start, Kind::Wall, &wall.id, &wall.level_id, "wall", true);

        // A window that turns the corner carries on in the wall it meets there.
        for (o, x0, x1, sill, top) in p.corner_returns(wall) {
            b.opening(&frame, x0, x1, sill, top, half, o, &wall.level_id);
        }
        // What fills each opening: a door leaf or a pane of glass.
        for (o, x0, x1, top) in fills {
            b.opening(&frame, x0, x1, o.sill, top, half, o, &wall.level_id);
        }
    }

    for slab in &p.slabs {
        let Some(level) = p.level(&slab.level_id) else { continue };
        if slab.points.len() < 3 {
            continue;
        }
        let start = b.mark();
        let role = match slab.kind.as_str() {
            "floor" | "pad" => "floor",
            "ceiling" => "ceiling",
            _ => "roof",
        };
        if role == "roof" && slab.pitch > 0.0 {
            let base = level.elevation + level.height;
            // A shaft through a pitched roof cuts its faces.
            for t in crate::geometry::cut_faces(&roof_faces(slab), &p.roof_holes(slab)).chunks_exact(9) {
                b.tri([t[0], base + t[1], t[2]], [t[3], base + t[4], t[5]], [t[6], base + t[7], t[8]]);
            }
        } else {
            // A floor's top is at the level; a roof sits on the level's walls; a ceiling hangs below them.
            let (y0, y1) = match slab.kind.as_str() {
                // A building pad sits at its offset from the level.
                "pad" => {
                    let top = level.elevation + slab.height.unwrap_or(0.0);
                    (top - slab.thickness, top)
                }
                "floor" => (level.elevation - slab.thickness, level.elevation),
                "ceiling" => {
                    let under = level.elevation + slab.height.unwrap_or(level.height - 0.3);
                    (under, under + slab.thickness)
                }
                _ => (level.elevation + level.height, level.elevation + level.height + slab.thickness),
            };
            // A flat roof runs out past its boundary by its overhang.
            let outline = if role == "roof" { offset_polygon(&slab.points, slab.overhang.unwrap_or(0.0).max(0.0)) } else { slab.points.clone() };
            b.prism_with_holes(&outline, &p.slab_holes(slab), y0, y1);
        }
        // Along the eaves: a fascia board, which is part of the roof, and a gutter, which is its own piece.
        let mut gutters: Vec<(Frame, f64, f64)> = vec![];
        if role == "roof" && (slab.fascia == Some(true) || slab.gutter == Some(true)) {
            let outline = offset_polygon(&slab.points, slab.overhang.unwrap_or(0.0).max(0.0));
            let top = level.elevation + level.height;
            let faces = if slab.pitch > 0.0 { roof_faces(slab) } else { vec![] };
            let lowest = faces.chunks_exact(3).map(|v| v[1]).fold(f64::MAX, f64::min);
            let n = outline.len();
            for i in 0..n {
                let (a, z) = (outline[i], outline[(i + 1) % n]);
                let length = a.distance(z);
                if length < 0.05 {
                    continue;
                }
                let frame = Frame::along(a, z, 0.0);
                let mid = frame.world(length / 2.0, 0.0, 0.05);
                // Which side of the edge is outside the roof.
                let out = if in_polygon(Point::new(mid[0], mid[2]), &outline) { -1.0 } else { 1.0 };
                let eave = if faces.is_empty() {
                    Some(top + slab.thickness)
                } else {
                    // An edge is an eave where the roof comes down to its lowest; a gable end is not.
                    let inside = frame.world(length / 2.0, 0.0, -out * 0.05);
                    roof_height(&faces, Point::new(inside[0], inside[2])).filter(|h| *h < lowest + 0.1).map(|_| top + lowest)
                };
                let Some(eave) = eave else { continue };
                let frame = Frame::along(a, z, eave);
                let (z0, z1) = if out > 0.0 { (0.0, 0.025) } else { (-0.025, 0.0) };
                if slab.fascia == Some(true) {
                    b.boxed(&frame, 0.0, length, -0.2, 0.0, z0, z1);
                }
                if slab.gutter == Some(true) {
                    gutters.push((frame, length, out));
                }
            }
        }
        // A soffit: a flat board closing the underside of the overhang, from the walls out to the eaves.
        let reach = slab.overhang.unwrap_or(0.0).max(0.0);
        if role == "roof" && slab.pitch > 0.0 && slab.soffit == Some(true) && reach > 0.05 && slab.points.len() >= 3 {
            let lowest = roof_faces(slab).chunks_exact(3).map(|v| v[1]).fold(f64::MAX, f64::min);
            let under = level.elevation + level.height + lowest - if slab.fascia == Some(true) { 0.2 } else { 0.02 };
            b.prism_with_holes(&offset_polygon(&slab.points, reach), &[slab.points.clone()], under, under + 0.02);
        }
        b.item(start, Kind::Slab, &slab.id, &slab.level_id, role, true);
        if !gutters.is_empty() {
            let start = b.mark();
            for (frame, length, out) in &gutters {
                let (z0, z1) = if *out > 0.0 { (0.025, 0.15) } else { (-0.15, -0.025) };
                b.boxed(frame, 0.0, *length, -0.11, -0.01, z0, z1);
            }
            b.item(start, Kind::Slab, &slab.id, &slab.level_id, "mullion", false);
        }
    }

    // A dormer over an opening in a pitched roof: walls standing on the roof round the opening up to a level
    // top, a flat roof over them, and a window in the side where the main roof is lowest.
    for shaft in &p.shafts {
        let Some(rise) = p.data.get(&shaft.id).and_then(|d| d.get("dormer")).and_then(|v| v.as_f64()).filter(|h| *h > 0.1) else { continue };
        let Some(level) = p.level(&shaft.level_id) else { continue };
        let Some(roof) = p.slabs.iter().find(|s| s.level_id == shaft.level_id && p.roof_holes(s).iter().any(|hole| hole == &shaft.points)) else { continue };
        let faces = roof_faces(roof);
        let base = level.elevation + level.height;
        let n = shaft.points.len();
        let foot: Vec<f64> = shaft.points.iter().map(|q| base + roof_height(&faces, *q).unwrap_or(0.0)).collect();
        let top = foot.iter().copied().fold(f64::MAX, f64::min) + rise;
        let (cx, cy) = (shaft.points.iter().map(|q| q.x).sum::<f64>() / n as f64, shaft.points.iter().map(|q| q.y).sum::<f64>() / n as f64);
        // A point of the outline moved in toward the middle by a wall's thickness.
        let inner = |q: Point| {
            let d = q.distance(Point::new(cx, cy)).max(1e-9);
            Point::new(q.x + (cx - q.x) / d * 0.1, q.y + (cy - q.y) / d * 0.1)
        };
        let both = |b: &mut Builder, c: [[f64; 3]; 4]| {
            b.quad(c[0], c[1], c[2], c[3]);
            b.quad(c[3], c[2], c[1], c[0]);
        };
        let start = b.mark();
        let mut front = (f64::MAX, 0);
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, z, ya, yz) = (shaft.points[i], shaft.points[j], foot[i], foot[j]);
            if ya + yz < front.0 {
                front = (ya + yz, i);
            }
            // Where the main roof is already as high as the dormer's top, there is no wall: it dies into the roof.
            if ya >= top - 1e-6 && yz >= top - 1e-6 {
                continue;
            }
            let (a2, z2) = (inner(a), inner(z));
            let (ya, yz) = (ya.min(top), yz.min(top));
            both(&mut b, [[a.x, ya, a.y], [z.x, yz, z.y], [z.x, top, z.y], [a.x, top, a.y]]);
            both(&mut b, [[a2.x, ya, a2.y], [z2.x, yz, z2.y], [z2.x, top, z2.y], [a2.x, top, a2.y]]);
        }
        b.item(start, Kind::Shaft, &shaft.id, &shaft.level_id, "wall", false);
        let start = b.mark();
        b.prism(&offset_polygon(&shaft.points, 0.15), top, top + 0.1);
        b.item(start, Kind::Shaft, &shaft.id, &shaft.level_id, "roof", false);
        // The window: in the middle of the front, clear of the roof below and the dormer's roof above.
        let (i, j) = (front.1, (front.1 + 1) % n);
        let (a, z) = (shaft.points[i], shaft.points[j]);
        let sill = foot[i].max(foot[j]) + 0.2;
        if top - sill > 0.3 {
            let at = |t: f64, y: f64| [a.x + (z.x - a.x) * t, y, a.y + (z.y - a.y) * t];
            let start = b.mark();
            both(&mut b, [at(0.15, sill), at(0.85, sill), at(0.85, top - 0.1), at(0.15, top - 0.1)]);
            b.item(start, Kind::Shaft, &shaft.id, &shaft.level_id, "glass", false);
        }
    }

    for t in &p.topos {
        let Some(level) = p.level(&t.level_id) else { continue };
        let start = b.mark();
        // A building pad cuts the ground under it.
        let (points, heights, triangles) = p.ground(t);
        let at = |i: usize| [points[i].x, level.elevation + heights[i], points[i].y];
        // A subregion takes the triangles of the ground inside it, as an element of its own.
        let regions: Vec<&crate::model::Detail> = p.details.iter().filter(|d| d.shape == "subregion" && d.level_id == t.level_id && d.points.len() >= 3).collect();
        let inside = |[i, j, k]: &[usize; 3]| {
            let middle = Point::new((points[*i].x + points[*j].x + points[*k].x) / 3.0, (points[*i].y + points[*j].y + points[*k].y) / 3.0);
            regions.iter().position(|d| crate::geometry::in_polygon(middle, &d.points))
        };
        for [i, j, k] in triangles.iter().filter(|t| inside(t).is_none()) {
            // Seen from above and from below.
            b.tri(at(*i), at(*k), at(*j));
            b.tri(at(*i), at(*j), at(*k));
        }
        b.item(start, Kind::Topo, &t.id, &t.level_id, "topo", true);
        for (n, region) in regions.iter().enumerate() {
            let start = b.mark();
            for [i, j, k] in triangles.iter().filter(|t| inside(t) == Some(n)) {
                b.tri(at(*i), at(*k), at(*j));
                b.tri(at(*i), at(*j), at(*k));
            }
            b.item(start, Kind::Detail, &region.id, &region.level_id, "road", false);
        }
    }

    for d in p.details.iter().filter(|d| d.shape == "model") {
        // A model line: drawn on its level, and seen in 3D.
        let Some(level) = p.level(&d.level_id) else { continue };
        let start = b.mark();
        for s in d.points.windows(2) {
            b.boxed(&Frame::along(s[0], s[1], level.elevation), 0.0, s[0].distance(s[1]), 0.0, 0.02, -0.01, 0.01);
        }
        b.item(start, Kind::Detail, &d.id, &d.level_id, "mullion", false);
    }

    // Reinforcement: main bars along the element and links round them, 40 mm inside its faces.
    let rebar = |id: &str| -> Option<(usize, f64, f64)> {
        let r = p.data.get(id)?.get("rebar")?;
        Some((r.get("bars")?.as_f64()? as usize, r.get("diameter")?.as_f64()? / 1000.0, r.get("links")?.as_f64()? / 1000.0))
    };
    // A cage in a frame whose x runs along the element: `length` long, `across` (z) by `deep` (y, from y0 up).
    let cage = |b: &mut Builder, f: &Frame, length: f64, across: f64, deep: f64, y0: f64, bars: usize, d: f64, links: f64| {
        let cover = 0.04;
        let (hz, y_low, y_high) = (across / 2.0 - cover, y0 + cover, y0 + deep - cover);
        // Bars spread round the section's edge.
        let around = 2.0 * (2.0 * hz + (y_high - y_low));
        for i in 0..bars.max(1) {
            let mut s = around * i as f64 / bars.max(1) as f64;
            let (z, y) = if s < 2.0 * hz {
                (-hz + s, y_low)
            } else if { s -= 2.0 * hz; s } < y_high - y_low {
                (hz, y_low + s)
            } else if { s -= y_high - y_low; s } < 2.0 * hz {
                (hz - s, y_high)
            } else {
                (-hz, y_high - (s - 2.0 * hz))
            };
            b.boxed(f, 0.03, length - 0.03, y - d / 2.0, y + d / 2.0, z - d / 2.0, z + d / 2.0);
        }
        let t = 0.008;
        let count = (length / links.max(0.05)).floor() as usize;
        for k in 0..=count {
            let x = (0.05 + k as f64 * links).min(length - 0.05);
            b.boxed(f, x, x + t, y_low - t, y_low, -hz - t, hz + t);
            b.boxed(f, x, x + t, y_high, y_high + t, -hz - t, hz + t);
            b.boxed(f, x, x + t, y_low, y_high, -hz - t, -hz);
            b.boxed(f, x, x + t, y_low, y_high, hz, hz + t);
        }
    };
    for m in p.members.iter().filter(|m| matches!(m.role.as_str(), "beam" | "strip")) {
        let (Some(level), Some((bars, d, links))) = (p.level(&m.level_id), rebar(&m.id)) else { continue };
        let (a, z) = (Point::new(m.ax, m.ay), Point::new(m.bx, m.by));
        let start = b.mark();
        cage(&mut b, &Frame::along(a, z, level.elevation + m.offset), a.distance(z), m.width, m.depth, -m.depth / 2.0, bars, d, links);
        b.item(start, Kind::Member, &m.id, &m.level_id, "rebar", false);
    }
    for c in &p.columns {
        let (Some(level), Some((bars, d, links))) = (p.level(&c.level_id), rebar(&c.id)) else { continue };
        // The column's cage stands on end: its frame's x is turned up by building it flat and standing its boxes up.
        let start = b.mark();
        let f = Frame::new(Point::new(c.x, c.y), level.elevation, c.rotation.to_radians());
        let cover = 0.04;
        let (hx, hz) = (c.width / 2.0 - cover, c.depth / 2.0 - cover);
        let around = 4.0 * (hx + hz);
        for i in 0..bars.max(1) {
            let mut s = around * i as f64 / bars.max(1) as f64;
            let (x, z) = if s < 2.0 * hx {
                (-hx + s, -hz)
            } else if { s -= 2.0 * hx; s } < 2.0 * hz {
                (hx, -hz + s)
            } else if { s -= 2.0 * hz; s } < 2.0 * hx {
                (hx - s, hz)
            } else {
                (-hx, hz - (s - 2.0 * hx))
            };
            b.boxed(&f, x - d / 2.0, x + d / 2.0, 0.03, c.height - 0.03, z - d / 2.0, z + d / 2.0);
        }
        let t = 0.008;
        for k in 0..=(c.height / links.max(0.05)).floor() as usize {
            let y = (0.05 + k as f64 * links).min(c.height - 0.05);
            b.boxed(&f, -hx - t, hx + t, y, y + t, -hz - t, -hz);
            b.boxed(&f, -hx - t, hx + t, y, y + t, hz, hz + t);
            b.boxed(&f, -hx - t, -hx, y, y + t, -hz, hz);
            b.boxed(&f, hx, hx + t, y, y + t, -hz, hz);
        }
        b.item(start, Kind::Column, &c.id, &c.level_id, "rebar", false);
    }

    for c in &p.columns {
        let Some(level) = p.level(&c.level_id) else { continue };
        let start = b.mark();
        let frame = Frame::new(Point::new(c.x, c.y), level.elevation, c.rotation.to_radians());
        b.boxed(&frame, -c.width / 2.0, c.width / 2.0, 0.0, c.height, -c.depth / 2.0, c.depth / 2.0);
        b.item(start, Kind::Column, &c.id, &c.level_id, "structure", true);
    }

    for stair in &p.stairs {
        let Some(level) = p.level(&stair.level_id) else { continue };
        let (a, z) = (Point::new(stair.ax, stair.ay), Point::new(stair.bx, stair.by));
        if a.distance(z) < 0.01 {
            continue;
        }
        b.solids(&crate::solids::stair(stair, level.height), level.elevation, Kind::Stair, &stair.id, &stair.level_id);
    }

    for railing in &p.railings {
        let Some(level) = p.level(&railing.level_id) else { continue };
        let (a, z) = (Point::new(railing.ax, railing.ay), Point::new(railing.bx, railing.by));
        let length = a.distance(z);
        if length < 0.01 {
            continue;
        }
        // A railing that climbs: its end higher than its start.
        let slope = p.data.get(&railing.id).and_then(|d| d.get("rise")).and_then(|v| v.as_f64()).unwrap_or(0.0) / length;
        let angle = (z.y - a.y).atan2(z.x - a.x);
        let pieces: Vec<Solid> = crate::solids::railing(railing.kind.as_deref().unwrap_or("guardrail-rect"), railing.baluster.as_deref(), railing.height, length, slope != 0.0)
            .into_iter()
            .map(|(form, look)| Solid { origin: a, angle, slope, base: 0.0, form, look })
            .collect();
        b.solids(&pieces, level.elevation, Kind::Railing, &railing.id, &railing.level_id);
    }

    for ramp in &p.ramps {
        let Some(level) = p.level(&ramp.level_id) else { continue };
        if (ramp.bx - ramp.ax).hypot(ramp.by - ramp.ay) < 0.01 {
            continue;
        }
        let w = ramp.width / 2.0;
        // Solid from the floor up to its top: a wedge for each slope, a block under a landing. A ramp that
        // turns is two such pieces, the second leaving the landing at the head of the first.
        let start = b.mark();
        for (a, z, top) in ramp.runs() {
            let (f, length) = (Frame::along(a, z, level.elevation), a.distance(z));
            let at = |x: f64, y: f64, z: f64| f.world(x, y, z);
            for s in top.windows(2) {
                let ((x0, h0), (x1, h1)) = (s[0], s[1]);
                b.quad(at(x0, h0, -w), at(x0, h0, w), at(x1, h1, w), at(x1, h1, -w)); // the top
                b.quad(at(x0, 0.0, -w), at(x1, 0.0, -w), at(x1, 0.0, w), at(x0, 0.0, w)); // underneath
                if h0 < 1e-9 {
                    // At the foot the sides come to a point.
                    b.tri(at(x0, 0.0, -w), at(x1, h1, -w), at(x1, 0.0, -w));
                    b.tri(at(x0, 0.0, w), at(x1, 0.0, w), at(x1, h1, w));
                } else {
                    b.quad(at(x0, 0.0, -w), at(x0, h0, -w), at(x1, h1, -w), at(x1, 0.0, -w)); // one side
                    b.quad(at(x0, 0.0, w), at(x1, 0.0, w), at(x1, h1, w), at(x0, h0, w)); // the other
                }
            }
            let (low, high) = (top[0].1, top[top.len() - 1].1);
            if low > 1e-9 {
                b.quad(at(0.0, 0.0, -w), at(0.0, 0.0, w), at(0.0, low, w), at(0.0, low, -w)); // the low end, where it does not start at the floor
            }
            b.quad(at(length, 0.0, -w), at(length, high, -w), at(length, high, w), at(length, 0.0, w)); // the high end
        }
        b.item(start, Kind::Ramp, &ramp.id, &ramp.level_id, "structure", true);
    }

    for m in &p.members {
        let Some(level) = p.level(&m.level_id) else { continue };
        let (a, z) = (Point::new(m.ax, m.ay), Point::new(m.bx, m.by));
        let length = a.distance(z);
        if length < 0.01 {
            continue;
        }
        let mut f = Frame::along(a, z, level.elevation + m.offset);
        f.slope = m.rise / length;
        let start = b.mark();
        let flexible = m.role == "duct" && p.data.get(&m.id).and_then(|d| d.get("flex")).and_then(|v| v.as_bool()) == Some(true);
        if m.role == "pipe" || m.role == "conduit" || flexible {
            // Round, as eight flat sides.
            let r = m.width / 2.0;
            let ring = |x: f64, k: u32| {
                let t = std::f64::consts::TAU * f64::from(k % 8) / 8.0;
                f.world(x, r * t.cos(), r * t.sin())
            };
            for k in 0..8 {
                b.quad(ring(0.0, k), ring(0.0, k + 1), ring(length, k + 1), ring(length, k));
                b.tri(f.world(0.0, 0.0, 0.0), ring(0.0, k + 1), ring(0.0, k));
                b.tri(f.world(length, 0.0, 0.0), ring(length, k), ring(length, k + 1));
            }
            if flexible {
                // Its ribs: a ring standing a little proud, every 150 mm.
                let ribs = ((length / 0.15) as usize).clamp(1, 200);
                for i in 0..=ribs {
                    let x = length * i as f64 / ribs as f64;
                    b.boxed(&f, (x - 0.01).max(0.0), (x + 0.01).min(length), -r - 0.012, r + 0.012, -r - 0.012, r + 0.012);
                }
            }
        } else {
            // A cope: the top of the beam cut away at an end, for a length and a depth, so that it can pass
            // under the flange of the beam it meets. Each piece of the body is built whole between the copes,
            // and only below the cut within them.
            let cope = |key: &str| {
                p.data.get(&m.id).and_then(|d| d.get(key)).map_or((0.0, 0.0), |c| {
                    let get = |k: &str| c.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
                    (get("length").clamp(0.0, length * 0.45), get("depth").clamp(0.0, m.depth * 0.9))
                })
            };
            let (at_start, at_end) = (cope("copeA"), cope("copeB"));
            let top = m.depth / 2.0;
            let piece = |b: &mut Builder, y0: f64, y1: f64, z0: f64, z1: f64| {
                b.boxed(&f, at_start.0, length - at_end.0, y0, y1, z0, z1);
                if at_start.0 > 0.0 && y1.min(top - at_start.1) > y0 + 1e-6 {
                    b.boxed(&f, 0.0, at_start.0, y0, y1.min(top - at_start.1), z0, z1);
                }
                if at_end.0 > 0.0 && y1.min(top - at_end.1) > y0 + 1e-6 {
                    b.boxed(&f, length - at_end.0, length, y0, y1.min(top - at_end.1), z0, z1);
                }
            };
            let (hw, hd) = (m.width / 2.0, m.depth / 2.0);
            match p.data.get(&m.id).and_then(|d| d.get("section")).and_then(|v| v.as_str()).filter(|k| ["i", "channel", "tube"].contains(k)) {
                // A rolled section: two flanges, and a web between them (an I), at one side (a channel) or at both (a tube).
                Some(section) => {
                    let (flange, web) = ((m.depth / 12.0).max(0.008), (m.width / 14.0).max(0.006));
                    piece(&mut b, hd - flange, hd, -hw, hw);
                    piece(&mut b, -hd, -hd + flange, -hw, hw);
                    match section {
                        "i" => piece(&mut b, -hd + flange, hd - flange, -web / 2.0, web / 2.0),
                        "channel" => piece(&mut b, -hd + flange, hd - flange, -hw, -hw + web),
                        _ => {
                            piece(&mut b, -hd + flange, hd - flange, -hw, -hw + web);
                            piece(&mut b, -hd + flange, hd - flange, hw - web, hw);
                        }
                    }
                }
                None => piece(&mut b, -hd, hd, -hw, hw),
            }
        }
        b.item(start, Kind::Member, &m.id, &m.level_id, if matches!(m.role.as_str(), "beam" | "strip" | "brace") { "structure" } else { "service" }, true);
    }

    // A sweep: a rectangle carried along a model line, such as a kerb, a plinth or a rail.
    for line in p.details.iter().filter(|d| d.shape == "model") {
        let Some(sweep) = p.data.get(&line.id).and_then(|d| d.get("pathSweep")) else { continue };
        let Some(level) = p.level(&line.level_id) else { continue };
        let mm = |k: &str| sweep.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0;
        let (w, h, lift) = (mm("width") / 2.0, mm("height"), mm("lift"));
        let start = b.mark();
        let last = line.points.len().saturating_sub(2);
        for (i, s) in line.points.windows(2).enumerate() {
            let run = s[0].distance(s[1]);
            if run < 0.005 || w <= 0.0 || h <= 0.0 {
                continue;
            }
            // Each stretch runs half a width past a corner, so that the corners are filled.
            let f = Frame::along(s[0], s[1], level.elevation + lift);
            b.boxed(&f, if i == 0 { 0.0 } else { -w }, if i == last { run } else { run + w }, 0.0, h, -w, w);
        }
        b.item(start, Kind::Detail, &line.id, &line.level_id, "structure", false);
    }

    // Path reinforcement: bars square to a model line, just under the top of the floor.
    for line in p.details.iter().filter(|d| d.shape == "model") {
        let (bars, d) = p.path_bars(line);
        let Some(level) = p.level(&line.level_id).filter(|_| !bars.is_empty()) else { continue };
        let (start, r) = (b.mark(), (d / 2.0).max(0.004));
        for (from, to) in &bars {
            let f = Frame::along(*from, *to, level.elevation - 0.04);
            b.boxed(&f, 0.0, from.distance(*to), -r, r, -r, r);
        }
        b.item(start, Kind::Detail, &line.id, &line.level_id, "rebar", false);
    }

    // Mesh reinforcement in floors and slab foundations: bars both ways at one spacing, at the middle of the slab.
    for slab in p.slabs.iter().filter(|s| matches!(s.kind.as_str(), "floor" | "pad") && s.points.len() >= 3) {
        let (Some(level), Some((_, d, spacing))) = (p.level(&slab.level_id), rebar(&slab.id)) else { continue };
        let top = if slab.kind == "pad" { level.elevation + slab.height.unwrap_or(0.0) } else { level.elevation };
        let y = top - slab.thickness / 2.0;
        let (lo, hi) = slab.points.iter().fold((slab.points[0], slab.points[0]), |(lo, hi), q| (Point::new(lo.x.min(q.x), lo.y.min(q.y)), Point::new(hi.x.max(q.x), hi.y.max(q.y))));
        // No more bars than a view can use: a very large slab is drawn at a wider spacing.
        let step = spacing.max(0.05).max(((hi.x - lo.x) + (hi.y - lo.y)) / 400.0);
        let start = b.mark();
        let n = slab.points.len();
        for across in [false, true] {
            // Bars along x at each y, then along y at each x: each cut to where it lies inside the outline.
            let (from, to) = if across { (lo.x, hi.x) } else { (lo.y, hi.y) };
            let mut at = from + step / 2.0;
            while at < to {
                let mut hits: Vec<f64> = (0..n)
                    .filter_map(|i| {
                        let (p0, p1) = (slab.points[i], slab.points[(i + 1) % n]);
                        let (a0, a1, b0, b1) = if across { (p0.x, p1.x, p0.y, p1.y) } else { (p0.y, p1.y, p0.x, p1.x) };
                        ((a0 <= at) != (a1 <= at)).then(|| b0 + (b1 - b0) * (at - a0) / (a1 - a0))
                    })
                    .collect();
                hits.sort_by(f64::total_cmp);
                for span in hits.chunks_exact(2) {
                    let (s0, s1) = (span[0] + 0.04, span[1] - 0.04);
                    if s1 - s0 < 0.05 {
                        continue;
                    }
                    let (a, z) = if across { (Point::new(at, s0), Point::new(at, s1)) } else { (Point::new(s0, at), Point::new(s1, at)) };
                    // The two layers sit one on the other.
                    let lift = if across { d / 2.0 } else { -d / 2.0 };
                    b.boxed(&Frame::along(a, z, y + lift), 0.0, s1 - s0, -d / 2.0, d / 2.0, -d / 2.0, d / 2.0);
                }
                at += step;
            }
        }
        b.item(start, Kind::Slab, &slab.id, &slab.level_id, "rebar", false);
    }

    // Steel connections: an end plate across a beam's end or a fin plate beside its web, with their bolts,
    // and a base plate under a column with its four anchors.
    for (id, end, kind, width, height, thick, bolts) in p.connections() {
        let start = b.mark();
        if let Some(c) = crate::quick::find(&p.columns, &id) {
            let Some(level) = p.level(&c.level_id) else { continue };
            let f = Frame::new(Point::new(c.x, c.y), level.elevation, c.rotation.to_radians());
            b.boxed(&f, -width / 2.0, width / 2.0, -thick, 0.0, -height / 2.0, height / 2.0);
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let (x, z) = (sx * (width / 2.0 - 0.05), sz * (height / 2.0 - 0.05));
                b.boxed(&f, x - 0.015, x + 0.015, -thick, 0.06, z - 0.015, z + 0.015);
            }
            b.item(start, Kind::Column, &c.id, &c.level_id, "mullion", false);
            continue;
        }
        let Some(m) = crate::quick::find(&p.members, &id) else { continue };
        let Some(level) = p.level(&m.level_id) else { continue };
        let (a, z) = (Point::new(m.ax, m.ay), Point::new(m.bx, m.by));
        let length = a.distance(z);
        if length < 0.01 {
            continue;
        }
        let mut f = Frame::along(a, z, level.elevation + m.offset);
        f.slope = m.rise / length;
        // Along the member, `into` is the way from this end toward its middle.
        let (x, into) = if end == "start" { (0.0, 1.0) } else { (length, -1.0) };
        if kind == "fin" {
            let (x0, x1) = if into > 0.0 { (x, x + width) } else { (x - width, x) };
            let side = m.width / 2.0;
            b.boxed(&f, x0, x1, -height / 2.0, height / 2.0, side, side + thick);
            for i in 0..bolts {
                let y = -height / 2.0 + height * (f64::from(i) + 0.5) / f64::from(bolts);
                let bx = (x0 + x1) / 2.0;
                b.boxed(&f, bx - 0.012, bx + 0.012, y - 0.012, y + 0.012, side - 0.01, side + thick + 0.02);
            }
        } else {
            let (x0, x1) = if into > 0.0 { (x - thick, x) } else { (x, x + thick) };
            b.boxed(&f, x0, x1, -height / 2.0, height / 2.0, -width / 2.0, width / 2.0);
            // A welded plate has a bead of weld round the member where it meets the plate, and no bolts.
            if kind == "welded" {
                let (bead, inner) = (0.008, if into > 0.0 { (x, x + 0.008) } else { (x - 0.008, x) });
                let (hw, hd) = (m.width / 2.0, m.depth / 2.0);
                b.boxed(&f, inner.0, inner.1, hd, hd + bead, -hw - bead, hw + bead);
                b.boxed(&f, inner.0, inner.1, -hd - bead, -hd, -hw - bead, hw + bead);
                b.boxed(&f, inner.0, inner.1, -hd, hd, hw, hw + bead);
                b.boxed(&f, inner.0, inner.1, -hd, hd, -hw - bead, -hw);
            }
            let rows = bolts / 2;
            for i in 0..rows {
                let y = -height / 2.0 + height * (f64::from(i) + 0.5) / f64::from(rows);
                for side in [-1.0, 1.0] {
                    let z = side * (width / 2.0 - 0.03);
                    b.boxed(&f, x0 - 0.02, x1 + 0.02, y - 0.012, y + 0.012, z - 0.012, z + 0.012);
                }
            }
        }
        b.item(start, Kind::Member, &m.id, &m.level_id, "mullion", false);
    }
    // A sweep along a wall: a band standing off its exterior face at a height, such as a cornice or a skirting.
    for wall in &p.walls {
        let Some(sweep) = p.data.get(&wall.id).and_then(|d| d.get("sweep")) else { continue };
        let get = |k: &str| sweep.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let (height, size, depth) = (get("height"), get("size"), get("depth"));
        let Some(level) = p.level(&wall.level_id).filter(|_| size > 0.005 && depth > 0.005 && wall.bulge.is_none() && wall.curtain.is_none()) else { continue };
        let (cax, cay, cbx, cby) = wall_centre(wall);
        let f = Frame::along(Point::new(cax, cay), Point::new(cbx, cby), level.elevation + wall.base_offset.unwrap_or(0.0));
        let corners = p.wall_corners(wall);
        let start = b.mark();
        // On the exterior face, which is across the wall at minus half its thickness.
        let face = -wall.thickness / 2.0;
        b.boxed(&f, corners[0].0, corners[1].0, height, (height + size).min(wall.height.max(height + size)), face - depth, face);
        b.item(start, Kind::Wall, &wall.id, &wall.level_id, "wall", true);
    }
    // Precast walls: a joint between each panel and the next, standing just proud of both faces.
    for wall in &p.walls {
        let panels = p.precast_panels(wall);
        let Some(level) = p.level(&wall.level_id).filter(|_| !panels.is_empty() && wall.bulge.is_none() && wall.curtain.is_none()) else { continue };
        let (cax, cay, cbx, cby) = wall_centre(wall);
        let f = Frame::along(Point::new(cax, cay), Point::new(cbx, cby), level.elevation + wall.base_offset.unwrap_or(0.0));
        let start = b.mark();
        let half = wall.thickness / 2.0 + 0.004;
        for (_, to) in &panels[..panels.len() - 1] {
            b.boxed(&f, to - 0.008, to + 0.008, 0.0, wall.height, -half, half);
        }
        // Lifting inserts: two in the top of each panel, a fifth of its width in from each end.
        for (from, to) in &panels {
            for at in [from + (to - from) * 0.2, to - (to - from) * 0.2] {
                b.boxed(&f, at - 0.03, at + 0.03, wall.height, wall.height + 0.04, -0.03, 0.03);
            }
        }
        b.item(start, Kind::Wall, &wall.id, &wall.level_id, "mullion", false);
    }

    for f in p.fittings() {
        // A block a little larger than the runs it joins.
        let Some(level) = p.level(&f.level_id) else { continue };
        let start = b.mark();
        let r = f.size * 0.65;
        b.boxed(&Frame::new(Point::new(f.x, f.y), level.elevation + f.offset, 0.0), -r, r, -r, r, -r, r);
        b.item(start, Kind::Member, &f.member_id, &f.level_id, "service", true);
    }

    for t in &p.footings {
        let Some(level) = p.level(&t.level_id) else { continue };
        let start = b.mark();
        // Under the level: its top is the level's floor.
        let frame = Frame::new(Point::new(t.x, t.y), level.elevation, 0.0);
        b.boxed(&frame, -t.width / 2.0, t.width / 2.0, -t.thickness, 0.0, -t.depth / 2.0, t.depth / 2.0);
        b.item(start, Kind::Footing, &t.id, &t.level_id, "structure", true);
    }

    for e in &p.extrusions {
        let Some(level) = p.level(&e.level_id) else { continue };
        if e.points.len() < 3 {
            continue;
        }
        let start = b.mark();
        let (low, high) = (level.elevation + e.start.min(e.end), level.elevation + e.start.max(e.end));
        match e.taper.filter(|_| !e.void) {
            Some(_) => b.blend(&e.points, &e.top_points(), low, high),
            None => b.prism(&e.points, low, high),
        }
        // A solid drawn on a tilted work plane is turned with it, about the first edge of its outline.
        if e.tilt.is_some() && !e.void && e.mass != Some(true) {
            for v in b.scene.positions[start * 3..].chunks_exact_mut(3) {
                let t = e.tilt_point([f64::from(v[0]), f64::from(v[1]) - low, f64::from(v[2])]);
                (v[0], v[1], v[2]) = (t[0] as f32, (low + t[1]) as f32, t[2] as f32);
            }
        }
        let role = if e.void { "void" } else if e.mass == Some(true) { "mass" } else { "structure" };
        b.item(start, Kind::Extrusion, &e.id, &e.level_id, role, role == "structure");
    }

    b.scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_project;

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// Every triangle of a closed, convex solid faces away from its middle.
    fn faces_outward(positions: &[f32]) -> bool {
        let v: Vec<[f64; 3]> = positions.chunks_exact(3).map(|c| [c[0] as f64, c[1] as f64, c[2] as f64]).collect();
        let n = v.len() as f64;
        let mid = [0, 1, 2].map(|k| v.iter().map(|p| p[k]).sum::<f64>() / n);
        v.chunks_exact(3).all(|t| {
            let e = |a: [f64; 3], b: [f64; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let (u, w) = (e(t[0], t[1]), e(t[0], t[2]));
            let normal = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
            let out = e(mid, t[0]);
            normal[0] * out[0] + normal[1] * out[1] + normal[2] * out[2] > 0.0
        })
    }

    fn build(json: &str) -> Scene {
        scene(&parse_project(json).unwrap())
    }

    const LEVEL: &str = r#""version":1,"name":"T","levels":[{"id":"l","name":"G","elevation":1,"height":3}]"#;

    #[test]
    fn triangulation_covers_the_boundary_whichever_way_it_runs() {
        let l = [pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 2.0), pt(2.0, 2.0), pt(2.0, 4.0), pt(0.0, 4.0)];
        let area = |pts: &[Point], tris: &[[usize; 3]]| -> f64 {
            tris.iter().map(|t| signed_area(&[pts[t[0]], pts[t[1]], pts[t[2]]])).sum()
        };
        let tris = triangulate(&l);
        assert_eq!(tris.len(), 4);
        assert!((area(&l, &tris) - 12.0).abs() < 1e-9, "an L of 12 m², every triangle counter-clockwise");
        let mut reversed = l;
        reversed.reverse();
        assert!((area(&reversed, &triangulate(&reversed)) - 12.0).abs() < 1e-9);
        assert!(triangulate(&l[..2]).is_empty());
    }

    #[test]
    fn a_plain_wall_is_one_box_longer_than_its_line_by_its_thickness() {
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3,"baseOffset":0.5}}]}}"#
        ));
        assert_eq!(s.items.len(), 1);
        let item = &s.items[0];
        assert_eq!((item.kind, item.role, item.start, item.count), (Kind::Wall, "wall", 0, 36));
        assert_eq!(item.color, Some(0xd9d4cb), "the first wall type's plaster");
        assert!(faces_outward(&s.positions));
        let span = |k: usize| {
            let vals: Vec<f32> = s.positions.chunks_exact(3).map(|c| c[k]).collect();
            (vals.iter().cloned().fold(f32::MAX, f32::min), vals.iter().cloned().fold(f32::MIN, f32::max))
        };
        assert_eq!(span(0), (-0.1, 4.1));
        assert_eq!(span(1), (1.5, 4.5), "level elevation plus the base offset, then its height");
        assert_eq!(span(2), (-0.1, 0.1));
    }

    #[test]
    fn two_walls_meeting_at_a_corner_are_mitred() {
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"a","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3}},
            {{"id":"b","levelId":"l","ax":4,"ay":0,"bx":4,"by":3,"thickness":0.2,"height":3}}]}}"#
        ));
        let of = |i: usize| -> Vec<[f32; 3]> {
            let item = &s.items[i];
            s.positions[item.start * 3..(item.start + item.count) * 3].chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()
        };
        // The first wall's far end: its outer face runs on to the corner, its inner face stops short of it.
        for v in of(0).iter().filter(|v| v[0] > 3.0) {
            assert!((v[0] - if v[2] < 0.0 { 4.1 } else { 3.9 }).abs() < 1e-5, "{v:?}");
        }
        // The second wall's near end is cut on the same line, so the two meet without overlapping.
        for v in of(1).iter().filter(|v| v[2] < 1.0) {
            assert!((v[2] - if v[0] > 4.0 { -0.1 } else { 0.1 }).abs() < 1e-5, "{v:?}");
        }
        // Their free ends still run half a thickness past the line, square.
        assert!(of(0).iter().any(|v| (v[0] + 0.1).abs() < 1e-6) && of(1).iter().all(|v| v[2] < 3.1 + 1e-6));
        // A third wall at the corner, or an end marked as not joining, leaves them square.
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"a","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3,"unjoined":"b"}},
            {{"id":"b","levelId":"l","ax":4,"ay":0,"bx":4,"by":3,"thickness":0.2,"height":3}}]}}"#
        ));
        let xs: Vec<f32> = s.positions[..s.items[0].count * 3].chunks_exact(3).map(|c| c[0]).collect();
        assert!(xs.iter().all(|x| *x < 4.0 + 1e-6));
    }

    #[test]
    fn a_soffit_closes_the_underside_of_the_overhang() {
        let roof = |more: &str| {
            build(&format!(
                r#"{{{LEVEL},"slabs":[{{"id":"r","levelId":"l","kind":"roof","points":[{{"x":0,"y":0}},{{"x":6,"y":0}},{{"x":6,"y":4}},{{"x":0,"y":4}}],"thickness":0.2,"pitch":45,"overhang":0.5{more}}}]}}"#
            ))
        };
        let (plain, with) = (roof(""), roof(r#","soffit":true"#));
        assert!(with.positions.len() > plain.positions.len());
        // The eaves are half a metre below the wall tops at 45 degrees; the board hangs just under them, out to the eaves.
        let level = parse_project(&format!("{{{LEVEL}}}")).unwrap().levels[0].clone();
        let under = (level.elevation + level.height - 0.5 - 0.02) as f32;
        let board: Vec<&[f32]> = with.positions.chunks_exact(3).filter(|c| (c[1] - under).abs() < 1e-4).collect();
        assert!(!board.is_empty());
        assert!(board.iter().any(|c| (c[0] + 0.5).abs() < 1e-5) && board.iter().any(|c| c[0].abs() < 1e-5), "from the eaves in to the walls");
    }

    #[test]
    fn an_attached_wall_stops_under_the_floor_above() {
        let p = parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3},{"id":"u","name":"F","elevation":3,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3.5,"attach":true}],
            "slabs":[{"id":"f","levelId":"u","kind":"floor","points":[{"x":0,"y":-2},{"x":2,"y":-2},{"x":2,"y":2},{"x":0,"y":2}],"thickness":0.2,"pitch":0}]}"#,
        )
        .unwrap();
        // Under the floor the wall stops at its underside; beyond it the wall keeps its own height.
        assert_eq!(p.wall_tops(&p.walls[0], 0.0, 4.0), vec![(0.0, 2.0, 2.8, 2.8), (2.0, 4.0, 3.5, 3.5)]);
        let mut unattached = p.clone();
        unattached.walls[0].attach = None;
        assert_eq!(unattached.wall_tops(&unattached.walls[0], 0.0, 4.0), vec![(0.0, 4.0, 3.5, 3.5)]);
    }

    #[test]
    fn steel_connections_and_precast_joints_are_built() {
        let project = |data: &str| {
            build(&format!(
                r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":8,"bx":7,"by":8,"thickness":0.2,"height":3}}],
                "columns":[{{"id":"c","levelId":"l","x":0,"y":0,"width":0.3,"depth":0.3,"height":3}}],
                "members":[{{"id":"m","levelId":"l","role":"beam","ax":0,"ay":0,"bx":5,"by":0,"width":0.2,"depth":0.4,"offset":2.8}}],"data":{{{data}}}}}"#
            ))
        };
        let plain = project("");
        let with = project(r#""m":{"connectionA":"endplate","connectionB":"fin"},"c":{"baseplate":true},"w":{"precast":3}"#);
        // A beam's two connections are one item each, the base plate another, the wall's joints another.
        let extra: Vec<&Item> = with.items.iter().filter(|i| i.role == "mullion").collect();
        assert_eq!(with.items.len(), plain.items.len() + extra.len());
        assert_eq!(extra.iter().map(|i| (i.id.as_str(), i.count / 36)).collect::<Vec<_>>(), [("m", 7), ("m", 4), ("c", 5), ("w", 2 + 6)], "two joints, and two lifting inserts in each of three panels");
    }

    #[test]
    fn a_building_pad_cuts_the_ground() {
        let ground = |pad: &str| {
            build(&format!(
                r#"{{{LEVEL},"topos":[{{"id":"t","levelId":"l","points":[{{"x":0,"y":0}},{{"x":20,"y":0}},{{"x":20,"y":20}},{{"x":0,"y":20}}],"heights":[0,0,2,2]}}]{pad}}}"#
            ))
        };
        // The ground's area in plan, from its triangles seen from above.
        let area = |s: &Scene| {
            let item = s.items.iter().find(|i| i.role == "topo").unwrap();
            s.positions[item.start * 3..(item.start + item.count) * 3]
                .chunks_exact(9)
                .map(|t| f64::from(((t[3] - t[0]) * (t[8] - t[2]) - (t[5] - t[2]) * (t[6] - t[0])).abs()) / 2.0)
                .sum::<f64>()
                / 2.0
        };
        assert!((area(&ground("")) - 400.0).abs() < 1e-3);
        // A pad 6 by 4 takes its 24 square metres out of the ground.
        let cut = ground(r#","slabs":[{"id":"p","levelId":"l","kind":"pad","points":[{"x":5,"y":5},{"x":11,"y":5},{"x":11,"y":9},{"x":5,"y":9}],"thickness":0.3,"pitch":0}]"#);
        assert!((area(&cut) - 376.0).abs() < 1e-3, "{}", area(&cut));
    }

    #[test]
    fn a_ramp_with_a_landing_is_level_half_way_up() {
        let ramp = |more: &str| build(&format!(r#"{{{LEVEL},"ramps":[{{"id":"p","levelId":"l","ax":0,"ay":0,"bx":10,"by":0,"width":1.2,"rise":1{more}}}]}}"#));
        // The volume under a plain ramp is half its box; a landing in the middle leaves it the same.
        let volume = |s: &Scene| {
            s.positions.chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>().abs()
        };
        // Moved to stand on the level's elevation of 1, the volume is the same: only the shape matters.
        let (plain, landed) = (ramp(""), ramp(r#","landing":2"#));
        assert!((volume(&plain) - 0.5 * 10.0 * 1.0 * 1.2).abs() < 1e-3, "{}", volume(&plain));
        assert!((volume(&landed) - 0.5 * 10.0 * 1.0 * 1.2).abs() < 1e-3, "{}", volume(&landed));
        // On the landing, from 4 to 6 metres along, its top is half way up.
        let level_top: Vec<f32> = landed.positions.chunks_exact(3).filter(|p| p[0] > 4.5 && p[0] < 5.5).map(|p| p[1]).collect();
        assert!(level_top.is_empty(), "no corner lies inside the landing: it is one flat piece");
        assert!(landed.positions.chunks_exact(3).any(|p| (p[0] - 4.0).abs() < 1e-6 && (p[1] - 1.5).abs() < 1e-6));
        assert!(landed.positions.chunks_exact(3).any(|p| (p[0] - 6.0).abs() < 1e-6 && (p[1] - 1.5).abs() < 1e-6));
    }

    #[test]
    fn a_butt_join_runs_one_wall_through_and_stops_the_other() {
        let corner = |data: &str| {
            build(&format!(
                r#"{{{LEVEL},"walls":[{{"id":"a","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3}},
                {{"id":"b","levelId":"l","ax":4,"ay":0,"bx":4,"by":3,"thickness":0.3,"height":3}}]{data}}}"#
            ))
        };
        let span = |s: &Scene, i: usize, k: usize| {
            let item = &s.items[i];
            let v: Vec<f32> = s.positions[item.start * 3..(item.start + item.count) * 3].chunks_exact(3).map(|c| c[k]).collect();
            (v.iter().cloned().fold(f32::MAX, f32::min), v.iter().cloned().fold(f32::MIN, f32::max))
        };
        // Wall a runs through at its end: on to wall b's far face, square. Wall b stops against a's face.
        let s = corner(r#","data":{"a":{"butt":"b"}}"#);
        assert!((span(&s, 0, 0).1 - 4.15).abs() < 1e-5, "{:?}", span(&s, 0, 0));
        assert!((span(&s, 1, 2).0 - 0.1).abs() < 1e-5, "{:?}", span(&s, 1, 2));
        // Every corner of a is square: no face stops short of the other.
        let item = &s.items[0];
        assert!(s.positions[item.start * 3..(item.start + item.count) * 3].chunks_exact(3).filter(|c| c[0] > 3.0).all(|c| (c[0] - 4.15).abs() < 1e-5));
        // The other way round, b runs through and a stops against it.
        let s = corner(r#","data":{"b":{"butt":"a"}}"#);
        assert!((span(&s, 0, 0).1 - 3.85).abs() < 1e-5 && (span(&s, 1, 2).0 + 0.1).abs() < 1e-5, "{:?} {:?}", span(&s, 0, 0), span(&s, 1, 2));
    }

    #[test]
    fn an_i_section_beam_and_a_floors_mesh_are_built() {
        let s = build(&format!(
            r#"{{{LEVEL},"members":[{{"id":"m","levelId":"l","role":"beam","ax":0,"ay":0,"bx":5,"by":0,"width":0.2,"depth":0.4,"offset":2.8}}],
            "slabs":[{{"id":"f","levelId":"l","kind":"floor","points":[{{"x":0,"y":2}},{{"x":4,"y":2}},{{"x":4,"y":4}},{{"x":0,"y":4}}],"thickness":0.2,"pitch":0}}],
            "data":{{"m":{{"section":"i"}},"f":{{"rebar":{{"bars":1,"diameter":10,"links":500}}}}}}}}"#
        ));
        // Two flanges and a web.
        assert_eq!(s.items.iter().find(|i| i.id == "m").unwrap().count, 3 * 36);
        // Bars at 500: four along the 4 m side's two-metre width, eight across its length.
        let mesh = s.items.iter().find(|i| i.id == "f" && i.role == "rebar").unwrap();
        assert_eq!(mesh.count, (4 + 8) * 36);
    }

    #[test]
    fn a_wall_sweep_a_climbing_railing_and_rolled_sections_are_built() {
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3}}],
            "railings":[{{"id":"r","levelId":"l","ax":0,"ay":5,"bx":3,"by":5,"height":1}}],
            "members":[{{"id":"c","levelId":"l","role":"beam","ax":0,"ay":8,"bx":5,"by":8,"width":0.2,"depth":0.4,"offset":2.8}},
            {{"id":"t","levelId":"l","role":"beam","ax":0,"ay":9,"bx":5,"by":9,"width":0.2,"depth":0.4,"offset":2.8}}],
            "data":{{"w":{{"sweep":{{"height":2.7,"size":0.15,"depth":0.08}}}},"r":{{"rise":1.5}},"c":{{"section":"channel"}},"t":{{"section":"tube"}}}}}}"#
        ));
        let of = |id: &str| -> Vec<Vec<f32>> {
            s.items.iter().filter(|i| i.id == id).map(|i| s.positions[i.start * 3..(i.start + i.count) * 3].to_vec()).collect()
        };
        // The wall and its sweep: a band 0.08 out from the exterior face (plan y from -0.18 to -0.1), 2.7 above the base.
        let wall = of("w");
        assert_eq!(wall.len(), 2);
        let band = &wall[1];
        let span = |v: &[f32], k: usize| v.chunks_exact(3).map(|c| c[k]).fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        assert!((span(band, 2).0 + 0.18).abs() < 1e-5 && (span(band, 2).1 + 0.1).abs() < 1e-5 && (span(band, 1).0 - 3.7).abs() < 1e-5, "{:?} {:?}", span(band, 2), span(band, 1));
        // The railing's far end is 1.5 higher than its near end.
        assert!((span(&of("r")[0], 1).1 - (1.0 + 1.0 + 1.5)).abs() < 0.02, "{:?}", span(&of("r")[0], 1));
        // A channel is three plates, a tube four.
        assert_eq!((of("c")[0].len() / 108, of("t")[0].len() / 108), (3, 4));
    }

    #[test]
    fn a_solid_on_a_tilted_work_plane_is_turned_about_its_first_edge() {
        let solid = |more: &str| build(&format!(r#"{{{LEVEL},"extrusions":[{{"id":"x","levelId":"l","points":[{{"x":0,"y":0}},{{"x":4,"y":0}},{{"x":4,"y":2}},{{"x":0,"y":2}}],"start":0,"end":0.2,"void":false{more}}}]}}"#));
        let volume = |s: &Scene| {
            s.positions.chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>().abs()
        };
        let (flat, tilted) = (solid(""), solid(r#","tilt":30"#));
        // The same solid, turned: its far edge is lifted by its 2 m at 30 degrees, its hinge stays where it was.
        assert!((volume(&flat) - volume(&tilted)).abs() < 1e-4);
        let base = flat.positions.chunks_exact(3).map(|v| v[1]).fold(f32::MAX, f32::min);
        let highest = tilted.positions.chunks_exact(3).map(|v| v[1]).fold(f32::MIN, f32::max);
        assert!((f64::from(highest - base) - (2.0 * 0.5 + 0.2 * 30f64.to_radians().cos())).abs() < 1e-4, "{}", highest - base);
        assert!(tilted.positions.chunks_exact(3).any(|v| v[0].abs() < 1e-6 && (v[1] - base).abs() < 1e-6 && v[2].abs() < 1e-6));
    }

    #[test]
    fn a_dormer_stands_over_an_opening_in_a_pitched_roof() {
        let s = build(&format!(
            r#"{{{LEVEL},"slabs":[{{"id":"r","levelId":"l","kind":"roof","points":[{{"x":0,"y":0}},{{"x":8,"y":0}},{{"x":8,"y":6}},{{"x":0,"y":6}}],"thickness":0.2,"pitch":30,"shape":"gable"}}],
            "shafts":[{{"id":"d","levelId":"l","points":[{{"x":3,"y":0.5}},{{"x":5,"y":0.5}},{{"x":5,"y":2}},{{"x":3,"y":2}}],"through":false}}],"data":{{"d":{{"dormer":1.4}}}}}}"#
        ));
        let roles: Vec<&str> = s.items.iter().filter(|i| i.id == "d").map(|i| i.role).collect();
        assert_eq!(roles, ["wall", "roof", "glass"]);
        // Its flat roof is level, 100 thick, and above every wall; its walls start on the main roof, not below it.
        let heights = |role: &str| {
            let i = s.items.iter().find(|i| i.id == "d" && i.role == role).unwrap();
            s.positions[i.start as usize * 3..(i.start + i.count) as usize * 3].chunks_exact(3).map(|v| v[1]).fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)))
        };
        let (lid, walls) = (heights("roof"), heights("wall"));
        assert!((lid.1 - lid.0 - 0.1).abs() < 1e-5 && (walls.1 - lid.0).abs() < 1e-5, "{lid:?} {walls:?}");
        assert!((walls.1 - walls.0 - 1.4).abs() < 1e-4, "it rises 1.4 above the roof at its lowest corner: {walls:?}");
    }

    #[test]
    fn a_column_joined_into_a_wall_takes_the_walls_place() {
        let model = |more: &str| build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3}}],"columns":[{{"id":"c","levelId":"l","x":3,"y":0,"width":0.4,"depth":0.4,"height":3}}]{more}}}"#
        ));
        let volume = |s: &Scene, id: &str| {
            s.items.iter().filter(|i| i.id == id).map(|i| {
                s.positions[i.start as usize * 3..(i.start + i.count) as usize * 3].chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>()
            }).sum::<f64>().abs()
        };
        let (apart, joined) = (model(""), model(r#","data":{"c":{"join":true}}"#));
        // The wall gives up the 400 of its length where the column stands; the column is whole.
        assert!((volume(&apart, "w") - volume(&joined, "w") - 0.4 * 0.2 * 3.0).abs() < 1e-4, "{} {}", volume(&apart, "w"), volume(&joined, "w"));
        assert!((volume(&joined, "c") - volume(&apart, "c")).abs() < 1e-6);
    }

    #[test]
    fn the_finish_wraps_into_an_opening_over_the_layers_behind() {
        let wall = |more: &str| build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.23,"height":3,"type":"brick230"}}],"openings":[{{"id":"o","wallId":"w","kind":"window","offset":2,"width":1.2,"height":1.2,"sill":0.9}}]{more}}}"#
        ));
        let (plain, wrapped) = (wall(""), wall(r#","data":{"w":{"wrap":true}}"#));
        // The wall's own bodies (not the window in it), by colour: plaster 14275787 and brick 11887946.
        let volume = |s: &Scene, colour: u32| {
            s.items.iter().filter(|i| i.id == "w" && i.color == Some(colour)).map(|i| {
                s.positions[i.start as usize * 3..(i.start + i.count) as usize * 3].chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>()
            }).sum::<f64>().abs()
        };
        // Each jamb gains a strip of plaster 15 mm wide, 1.2 m high, across the 215 mm behind the outer finish;
        // of that, the brick gives up its 200 mm and the inner plaster its 15 mm.
        let strip = 2.0 * 0.015 * 1.2;
        assert!((volume(&wrapped, 11887946) - (volume(&plain, 11887946) - strip * 0.2)).abs() < 1e-5, "brick");
        assert!((volume(&wrapped, 14275787) - (volume(&plain, 14275787) + strip * 0.2)).abs() < 1e-5, "plaster {} {}", volume(&wrapped, 14275787), volume(&plain, 14275787));
    }

    #[test]
    fn a_cope_cuts_the_top_of_a_beam_away_at_its_end() {
        let beam = |more: &str| build(&format!(r#"{{{LEVEL},"members":[{{"id":"m","levelId":"l","role":"beam","ax":0,"ay":0,"bx":4,"by":0,"width":0.2,"depth":0.4,"offset":2.5}}]{more}}}"#));
        let volume = |s: &Scene| {
            s.positions.chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>().abs()
        };
        let (plain, coped) = (beam(""), beam(r#","data":{"m":{"copeA":{"length":0.15,"depth":0.05},"copeB":{"length":0.2,"depth":0.1}}}"#));
        // Less the two notches: 150 by 50 and 200 by 100, across its 200 width.
        assert!((volume(&plain) - volume(&coped) - 0.2 * (0.15 * 0.05 + 0.2 * 0.1)).abs() < 1e-5, "{} {}", volume(&plain), volume(&coped));
    }

    #[test]
    fn a_reveal_is_a_groove_in_the_exterior_face() {
        let wall = |more: &str| build(&format!(r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3}}]{more}}}"#));
        let volume = |s: &Scene| {
            s.positions.chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>().abs()
        };
        let (plain, grooved) = (wall(""), wall(r#","data":{"w":{"reveal":{"height":1.0,"size":0.05,"depth":0.02}}}"#));
        // The wall less a groove 50 high and 20 deep along its length (4 m, and half a thickness past each free end).
        assert!((volume(&plain) - volume(&grooved) - 4.2 * 0.05 * 0.02).abs() < 1e-5, "{} {}", volume(&plain), volume(&grooved));
        // Nothing of the outer 20 mm is left between the groove's edges: no corner there is on the exterior face.
        let mid = grooved.positions.chunks_exact(3).filter(|v| v[1] > 1.001 && v[1] < 1.049).count();
        assert_eq!(mid, 0);
    }

    #[test]
    fn a_rectangle_is_swept_along_a_model_line() {
        let s = build(&format!(
            r#"{{{LEVEL},"details":[{{"id":"k","levelId":"l","shape":"model","points":[{{"x":0,"y":0}},{{"x":4,"y":0}},{{"x":4,"y":3}}]}}],"data":{{"k":{{"pathSweep":{{"width":200,"height":150,"lift":0}}}}}}}}"#
        ));
        let kerb = s.items.iter().find(|i| i.id == "k" && i.role == "structure").unwrap();
        assert_eq!(kerb.count, 2 * 36, "a box for each stretch");
        let v = &s.positions[kerb.start as usize * 3..(kerb.start + kerb.count) as usize * 3];
        let (lo, hi) = v.chunks_exact(3).fold(([f32::MAX; 3], [f32::MIN; 3]), |(mut lo, mut hi), p| {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
            (lo, hi)
        });
        // From the line's start to its end, half a width each side, 150 high; the corner is filled.
        assert!((lo[0] - 0.0).abs() < 1e-5 && (hi[0] - 4.1).abs() < 1e-5 && (lo[2] + 0.1).abs() < 1e-5 && (hi[2] - 3.0).abs() < 1e-5, "{lo:?} {hi:?}");
        assert!((hi[1] - lo[1] - 0.15).abs() < 1e-5);
    }

    #[test]
    fn paint_on_one_face_of_a_wall_is_a_skin_on_that_side() {
        let s = build(&format!(r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3}}],"data":{{"w":{{"paintExterior":"paint-blue"}}}}}}"#));
        let parts: Vec<&Item> = s.items.iter().filter(|i| i.id == "w").collect();
        assert_eq!(parts.len(), 2, "the skin and the wall behind it");
        let blue = parts.iter().find(|i| i.color.is_some_and(|c| c == 4880578)).expect("a part in the paint's colour");
        // The skin is on the exterior side (up the plan, toward -z), 4 mm deep.
        let z: Vec<f32> = s.positions[blue.start as usize * 3..(blue.start + blue.count) as usize * 3].chunks_exact(3).map(|v| v[2]).collect();
        let (lo, hi) = z.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!((lo + 0.1).abs() < 1e-5 && (hi + 0.096).abs() < 1e-5, "{lo} {hi}");
    }

    #[test]
    fn path_reinforcement_lays_bars_square_to_its_line() {
        let s = build(&format!(
            r#"{{{LEVEL},"details":[{{"id":"p","levelId":"l","shape":"model","points":[{{"x":0,"y":0}},{{"x":2,"y":0}}]}}],"data":{{"p":{{"pathRebar":{{"diameter":12,"spacing":200,"length":1500}}}}}}}}"#
        ));
        let bars = s.items.iter().find(|i| i.id == "p" && i.role == "rebar").unwrap();
        // Eleven bars at 200 along two metres, a box of twelve triangles each.
        assert_eq!(bars.count, 11 * 36);
        let v = &s.positions[bars.start as usize * 3..(bars.start + bars.count) as usize * 3];
        // They run 1.5 m to the left of the line (up the plan, so toward -z), just under the level.
        let reach = v.chunks_exact(3).map(|p| p[2]).fold(f32::MAX, f32::min);
        assert!((reach + 1.5).abs() < 1e-5, "{reach}");
        // All at one height, as thick as a bar.
        let (low, high) = v.chunks_exact(3).fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
        assert!((high - low - 0.012).abs() < 1e-5, "{low} {high}");
    }

    #[test]
    fn an_extrusion_blends_to_a_smaller_top() {
        let solid = |more: &str| build(&format!(r#"{{{LEVEL},"extrusions":[{{"id":"x","levelId":"l","points":[{{"x":0,"y":0}},{{"x":4,"y":0}},{{"x":4,"y":4}},{{"x":0,"y":4}}],"start":0,"end":3,"void":false{more}}}]}}"#));
        let volume = |s: &Scene| {
            s.positions.chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>().abs()
        };
        assert!((volume(&solid("")) - 48.0).abs() < 1e-3);
        // A frustum: a third of the height by the two areas and their mean, 16 + 4 + 8.
        let blend = solid(r#","taper":0.5"#);
        assert!((volume(&blend) - 28.0).abs() < 1e-3, "{}", volume(&blend));
        // Its top is the base at half the size about the middle: from 1 to 3 each way, 3 up.
        let top: Vec<&[f32]> = blend.positions.chunks_exact(3).filter(|v| (v[1] - 3.0).abs() < 1e-6).collect();
        assert!(top.iter().all(|v| (v[0] - 1.0).abs() < 1e-6 || (v[0] - 3.0).abs() < 1e-6));
    }

    #[test]
    fn a_ramp_that_turns_is_two_flights_round_a_landing() {
        let ramp = |more: &str| build(&format!(r#"{{{LEVEL},"ramps":[{{"id":"p","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"width":1.2,"rise":1{more}}}]}}"#));
        let volume = |s: &Scene| {
            s.positions.chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>().abs()
        };
        // Six metres up to a landing, then four more to the right: 0.6 at the landing, 1.0 at the head.
        let turned = ramp(r#","turn":4"#);
        let expected = 1.2 * (6.0 * 0.6 / 2.0 + 1.2 * 0.6 + 4.0 * (0.6 + 1.0) / 2.0);
        assert!((volume(&turned) - expected).abs() < 1e-3, "{} against {expected}", volume(&turned));
        // The second flight runs down the plan (to the right of the way up), ending 4 m past the landing's side.
        let far = turned.positions.chunks_exact(3).map(|v| v[2]).fold(f32::MIN, f32::max);
        assert!((f64::from(far) - (0.6 + 4.0)).abs() < 1e-4, "{far}");
        let left = ramp(r#","turn":-4"#);
        let near = left.positions.chunks_exact(3).map(|v| v[2]).fold(f32::MAX, f32::min);
        assert!((f64::from(near) + (0.6 + 4.0)).abs() < 1e-4, "{near}");
    }

    #[test]
    fn a_subregion_takes_its_part_of_the_ground() {
        let s = build(&format!(
            r#"{{{LEVEL},"topos":[{{"id":"t","levelId":"l","points":[{{"x":0,"y":0}},{{"x":20,"y":0}},{{"x":20,"y":10}},{{"x":0,"y":10}}],"heights":[0,0,2,2]}}],
            "details":[{{"id":"road","levelId":"l","shape":"subregion","points":[{{"x":8,"y":0}},{{"x":12,"y":0}},{{"x":12,"y":10}},{{"x":8,"y":10}}]}}]}}"#
        ));
        // Flat areas of each, from above only (each triangle is built twice, facing up and down).
        let area = |id: &str| {
            let item = s.items.iter().find(|i| i.id == id).unwrap();
            let v = &s.positions[item.start as usize * 3..(item.start + item.count) as usize * 3];
            v.chunks_exact(9).map(|t| f64::from(((t[3] - t[0]) * (t[8] - t[2]) - (t[6] - t[0]) * (t[5] - t[2])).abs()) / 2.0).sum::<f64>() / 2.0
        };
        assert!((area("road") - 40.0).abs() < 1e-3, "{}", area("road"));
        assert!((area("t") - 160.0).abs() < 1e-3, "{}", area("t"));
        assert_eq!(s.items.iter().find(|i| i.id == "road").unwrap().role, "road");
    }

    #[test]
    fn a_curtain_wall_takes_grid_lines_of_your_own() {
        let even = crate::parse::parse_project(&format!(r#"{{{LEVEL},"walls":[{{"id":"c","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.1,"height":3,"curtain":{{"u":1.5,"v":3,"mullion":0.05}}}}]}}"#)).unwrap();
        assert_eq!(even.curtain_lines(&even.walls[0]), vec![0.0, 1.5, 3.0, 4.5, 6.0]);
        let own = crate::parse::parse_project(&format!(r#"{{{LEVEL},"walls":[{{"id":"c","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.1,"height":3,"curtain":{{"u":1.5,"v":3,"mullion":0.05}}}}],"data":{{"c":{{"gridLines":[4,1,1.005,9]}}}}}}"#)).unwrap();
        // Sorted, a doubled line dropped, and one beyond the wall left out.
        assert_eq!(own.curtain_lines(&own.walls[0]), vec![0.0, 1.0, 4.0, 6.0]);
    }

    #[test]
    fn three_walls_meeting_at_a_point_close_on_it_without_overlapping() {
        // A T: two walls in one line and a third meeting them square. Then a Y of three at 120 degrees.
        let walls = |list: &[(f64, f64, f64, f64)]| {
            let json: Vec<String> = list.iter().enumerate().map(|(i, w)| format!(r#"{{"id":"w{i}","levelId":"l","ax":{},"ay":{},"bx":{},"by":{},"thickness":0.2,"height":3,"unjoined":"a"}}"#, w.0, w.1, w.2, w.3)).collect();
            build(&format!(r#"{{{LEVEL},"walls":[{}]}}"#, json.join(",")))
        };
        let volume = |s: &Scene| {
            s.positions.chunks_exact(9).map(|t| f64::from(t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f64>().abs()
        };
        // Each wall starts free, four metres from the point, and stops square there (its start is set not to join).
        let t = walls(&[(-4.0, 0.0, 0.0, 0.0), (4.0, 0.0, 0.0, 0.0), (0.0, 4.0, 0.0, 0.0)]);
        // The two in line are whole to the point; the third stops at their face: 4 + 4 + 3.9 metres of wall, once.
        assert!((volume(&t) - (4.0 + 4.0 + 3.9) * 0.2 * 3.0).abs() < 1e-3, "{}", volume(&t));
        let r = 4.0;
        let (c, s3) = (0.5, 3f64.sqrt() / 2.0);
        let y = walls(&[(r, 0.0, 0.0, 0.0), (-r * c, r * s3, 0.0, 0.0), (-r * c, -r * s3, 0.0, 0.0)]);
        // Three walls of 4 m each, less nothing and with no overlap: each a body 4 m long whose end comes to a
        // point, which adds the little triangle between its faces' ends and the point back again.
        let each = 4.0 * 0.2 - 0.1 * (0.1 / 3f64.sqrt());
        assert!((volume(&y) - 3.0 * each * 3.0).abs() < 1e-3, "{} against {}", volume(&y), 3.0 * each * 3.0);
    }

    #[test]
    fn a_door_cuts_the_wall_and_is_its_own_item() {
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":0,"by":4,"thickness":0.2,"height":3}}],
            "openings":[{{"id":"d","wallId":"w","kind":"door","offset":2,"width":1,"height":2,"sill":0}},
                        {{"id":"n","wallId":"w","kind":"window","offset":3.2,"width":0.8,"height":1,"sill":1}}]}}"#
        ));
        let kinds: Vec<(Kind, &str)> = s.items.iter().map(|i| (i.kind, i.role)).collect();
        // The wall; then the door with its frame and handles, and the window with its frame and its glass.
        assert_eq!(kinds, [(Kind::Wall, "wall"), (Kind::Opening, "structure"), (Kind::Opening, "door"), (Kind::Opening, "structure"), (Kind::Opening, "structure"), (Kind::Opening, "glass")]);
        // Left of the door, over the door, between, under and over the window, right of it: six boxes.
        assert_eq!(s.items[0].count, 6 * 36);
        assert_eq!(s.items[1].start, 6 * 36);
        let leaf = s.items.iter().position(|i| i.role == "door").unwrap();
        // The wall runs down the plan, so its length is along the scene's z.
        let door = &s.positions[s.items[leaf].start * 3..(s.items[leaf].start + s.items[leaf].count) * 3];
        let z: Vec<f32> = door.chunks_exact(3).map(|c| c[2]).collect();
        assert_eq!((z.iter().cloned().fold(f32::MAX, f32::min), z.iter().cloned().fold(f32::MIN, f32::max)), (1.532, 2.468), "a metre, less its jambs");
    }

    #[test]
    fn slabs_sit_where_their_kind_says() {
        let square = r#"[{"x":0,"y":0},{"x":2,"y":0},{"x":2,"y":2},{"x":0,"y":2}]"#;
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[],"slabs":[
              {{"id":"f","levelId":"l","kind":"floor","points":{square},"thickness":0.2,"pitch":0}},
              {{"id":"r","levelId":"l","kind":"roof","points":{square},"thickness":0.2,"pitch":0}},
              {{"id":"c","levelId":"l","kind":"ceiling","points":{square},"thickness":0.02,"pitch":0,"height":2.5}},
              {{"id":"p","levelId":"l","kind":"roof","points":{square},"thickness":0.2,"pitch":45}}]}}"#
        ));
        let heights = |i: usize| {
            let item = &s.items[i];
            let y: Vec<f32> = s.positions[item.start * 3..(item.start + item.count) * 3].chunks_exact(3).map(|c| c[1]).collect();
            (y.iter().cloned().fold(f32::MAX, f32::min), y.iter().cloned().fold(f32::MIN, f32::max))
        };
        assert_eq!(heights(0), (0.8, 1.0), "a floor hangs from its level");
        assert_eq!(heights(1), (4.0, 4.2), "a roof sits on the walls");
        assert_eq!(heights(2), (3.5, 3.52));
        assert_eq!(heights(3), (4.0, 5.0), "a 45° pitch over a 2 m square rises 1 m");
        assert_eq!(s.items[0].count, 36, "two caps of two triangles and four sides");
        let floor = &s.positions[..s.items[0].count * 3];
        assert!(faces_outward(floor));
        assert_eq!(s.items[3].role, "roof");
    }

    #[test]
    fn a_curtain_wall_is_glass_and_a_grid_of_mullions() {
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":3,"by":0,"thickness":0.1,"height":3,
                "curtain":{{"u":1.5,"v":1.5,"mullion":0.05}}}}]}}"#
        ));
        let roles: Vec<(&str, usize)> = s.items.iter().map(|i| (i.role, i.count)).collect();
        // One pane; verticals at 0, 1.5 and 3 and horizontals at 0, 1.5 and 3.
        assert_eq!(roles, [("glass", 36), ("mullion", 6 * 36)]);
        assert!(s.items.iter().all(|i| i.id == "w" && i.color.is_none()));
    }

    #[test]
    fn a_slanted_wall_leans_and_members_sit_at_their_offset() {
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[{{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":2,"slant":45}}],
            "members":[{{"id":"b","levelId":"l","role":"beam","ax":0,"ay":5,"bx":4,"by":5,"width":0.2,"depth":0.4,"offset":2.8}},
                       {{"id":"p","levelId":"l","role":"pipe","ax":0,"ay":6,"bx":4,"by":6,"width":0.1,"depth":0.1,"offset":2,"rise":0.4}}],
            "footings":[{{"id":"f","levelId":"l","x":8,"y":8,"width":1,"depth":1,"thickness":0.4}}],
            "extrusions":[{{"id":"e","levelId":"l","points":[{{"x":0,"y":8}},{{"x":1,"y":8}},{{"x":1,"y":9}}],"start":0.5,"end":1.5,"void":true}}]}}"#
        ));
        let by = |id: &str| s.items.iter().find(|i| i.id == id).unwrap();
        let span = |id: &str, k: usize| {
            let v: Vec<f32> = s.positions[by(id).start * 3..(by(id).start + by(id).count) * 3].chunks_exact(3).map(|c| c[k]).collect();
            (v.iter().cloned().fold(f32::MAX, f32::min), v.iter().cloned().fold(f32::MIN, f32::max))
        };
        // Two metres up at 45° is two metres across: from -0.1 at the foot to 2.1 at the top.
        let lean = span("w", 2);
        assert!((lean.0 + 0.1).abs() < 1e-5 && (lean.1 - 2.1).abs() < 1e-5, "{lean:?}");
        assert_eq!(span("b", 1), (3.6, 4.0), "the level is at 1: centre at 3.8, 0.4 deep");
        assert_eq!((by("b").role, by("p").role, by("p").count), ("structure", "service", 8 * 12));
        let pipe = span("p", 1);
        assert!((pipe.0 - 2.95).abs() < 1e-5 && (pipe.1 - 3.45).abs() < 1e-5, "it climbs 0.4 along its run: {pipe:?}");
        assert_eq!(span("f", 1), (0.6, 1.0), "a footing hangs under its level");
        assert_eq!((span("e", 1), by("e").role, by("e").color), ((1.5, 2.5), "void", None));
    }

    /// Whether triangles close up, every edge met by one running the other way, and hold a volume facing out.
    fn closed(positions: &[f32]) -> bool {
        let key = |p: &[f32]| [p[0], p[1], p[2]].map(|v| (f64::from(v) * 1e5).round() as i64);
        let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), i32> = Default::default();
        let mut volume = 0.0;
        for t in positions.chunks_exact(9) {
            let v = [&t[0..3], &t[3..6], &t[6..9]];
            for i in 0..3 {
                let (a, b) = (key(v[i]), key(v[(i + 1) % 3]));
                *edges.entry((a, b)).or_default() += 1;
                *edges.entry((b, a)).or_default() -= 1;
            }
            let p = v.map(|q| [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])]);
            volume += p[0][0] * (p[1][1] * p[2][2] - p[1][2] * p[2][1]) - p[0][1] * (p[1][0] * p[2][2] - p[1][2] * p[2][0]) + p[0][2] * (p[1][0] * p[2][1] - p[1][1] * p[2][0]);
        }
        edges.values().all(|n| *n == 0) && volume > 0.0
    }

    #[test]
    fn every_piece_of_every_family_is_a_closed_solid_facing_out() {
        let project = crate::parse::new_project("l");
        let check = |what: &str, f: &Frame, form: &Form| {
            let mut b = Builder { project: &project, scene: Scene::default(), skew: [None, None] };
            b.form(f, form);
            assert!(b.scene.positions.is_empty() || closed(&b.scene.positions), "{what}: {form:?}");
        };
        let plain = Frame::new(pt(0.0, 0.0), 0.0, 0.0);
        for f in crate::families::FAMILIES.iter() {
            for (form, _) in crate::families::parts(f.id, f.width, f.depth, f.height) {
                check(f.name, &plain, &form);
            }
        }
        for t in crate::openings::library() {
            for (form, _) in crate::openings::fill(Some(&t), &t.kind, t.width, t.height, 0.1, false) {
                check(&t.name, &plain, &form);
            }
        }
        for kind in crate::solids::STAIR_KINDS {
            for shape in ["", "landing", "l", "u", "winder", "spiral"] {
                let stair = serde_json::from_value(serde_json::json!({ "id": "s", "levelId": "l", "ax": 0, "ay": 0, "bx": 3, "by": 0, "width": 1.2, "kind": kind.0, "shape": shape, "railings": "both" })).unwrap();
                for s in crate::solids::stair(&stair, 3.0) {
                    let mut f = Frame::new(s.origin, s.base, s.angle);
                    f.slope = s.slope;
                    check(&format!("{} {shape}", kind.1), &f, &s.form);
                }
            }
        }
    }

    #[test]
    fn everything_else_makes_solids_that_face_outward() {
        let s = build(&format!(
            r#"{{{LEVEL},"walls":[],
            "columns":[{{"id":"c","levelId":"l","x":1,"y":1,"width":0.3,"depth":0.5,"height":3,"materialId":"steel"}}],
            "stairs":[{{"id":"s","levelId":"l","ax":0,"ay":0,"bx":3,"by":0,"width":1}}],
            "railings":[{{"id":"r","levelId":"l","ax":0,"ay":2,"bx":2.5,"by":2,"height":1}}],
            "ramps":[{{"id":"p","levelId":"l","ax":0,"ay":4,"bx":0,"by":8,"width":1.2,"rise":0.5}}],
            "components":[{{"id":"k","levelId":"l","family":"table","x":5,"y":5,"rotation":30,"width":1.6,"depth":0.9,"height":0.75}}]}}"#
        ));
        let by = |id: &str| s.items.iter().find(|i| i.id == id).unwrap();
        let verts = |id: &str| &s.positions[by(id).start * 3..(by(id).start + by(id).count) * 3];
        assert_eq!(by("c").color, Some(0x7d8791), "painted steel");
        let steps = crate::geometry::stair_steps(3.0, 3.0).count as usize;
        assert!(by("s").count > steps * 12, "one solid with every step on it");
        // Posts no further apart than 1.2 m, a top and a bottom rail, and balusters between.
        assert_eq!(by("r").count % 36, 0);
        assert!(by("r").count > 20 * 36);
        assert_eq!(by("p").count, 24);
        assert_eq!(by("k").count, 9 * 36, "a top, four legs and the rails under it");
        assert_eq!(by("k").color, Some(0x9a6b3f), "its family's hardwood");
        assert!(faces_outward(verts("c")) && faces_outward(verts("p")));
        let top = verts("p").chunks_exact(3).map(|c| c[1]).fold(f32::MIN, f32::max);
        assert_eq!(top, 1.5);
    }

    #[test]
    fn a_shaft_cuts_a_hole_through_the_floors_it_passes() {
        let mut p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l1","name":"G","elevation":0,"height":3},{"id":"l2","name":"F","elevation":3,"height":3}],
            "slabs":[{"id":"f1","levelId":"l1","kind":"floor","points":[{"x":0,"y":0},{"x":6,"y":0},{"x":6,"y":4},{"x":0,"y":4}],"thickness":0.2},
                     {"id":"f2","levelId":"l2","kind":"floor","points":[{"x":0,"y":0},{"x":6,"y":0},{"x":6,"y":4},{"x":0,"y":4}],"thickness":0.2}]}"#,
        )
        .unwrap();
        let top_area = |p: &Project, id: &str, y: f32| {
            let s = scene(p);
            let item = s.items.iter().find(|i| i.id == id).unwrap();
            let v = &s.positions[item.start * 3..(item.start + item.count) * 3];
            v.chunks_exact(9)
                .filter(|t| t[1] == y && t[4] == y && t[7] == y)
                .map(|t| (((t[3] - t[0]) * (t[8] - t[2]) - (t[5] - t[2]) * (t[6] - t[0])) / 2.0).abs())
                .sum::<f32>()
        };
        assert!((top_area(&p, "f2", 3.0) - 24.0).abs() < 1e-4);
        let square = |x: f64, y: f64| vec![Point::new(x, y), Point::new(x + 1.0, y), Point::new(x + 1.0, y + 2.0), Point::new(x, y + 2.0)];
        p.shafts.push(crate::model::Shaft { id: "s1".into(), level_id: "l1".into(), points: square(1.0, 1.0), through: true });
        p.shafts.push(crate::model::Shaft { id: "s2".into(), level_id: "l2".into(), points: square(4.0, 1.0), through: false });
        // The lower floor loses one opening, the upper one both.
        assert!((top_area(&p, "f1", 0.0) - 22.0).abs() < 1e-4);
        assert!((top_area(&p, "f2", 3.0) - 20.0).abs() < 1e-4);
        // A shaft that is not wholly inside a floor leaves it alone.
        p.shafts[0].points = square(5.5, 1.0);
        assert!((top_area(&p, "f1", 0.0) - 24.0).abs() < 1e-4);
    }

    #[test]
    fn a_wall_attached_to_a_gable_roof_rises_to_its_ridge() {
        let mut p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l1","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l1","ax":0,"ay":0,"bx":0,"by":4,"thickness":0.2,"height":3}],
            "slabs":[{"id":"r","levelId":"l1","kind":"roof","pitch":45,"shape":"gable","points":[{"x":-0.5,"y":0},{"x":8,"y":0},{"x":8,"y":4},{"x":-0.5,"y":4}],"thickness":0.2}]}"#,
        )
        .unwrap();
        let top = |p: &Project| {
            let s = scene(p);
            let item = s.items.iter().find(|i| i.id == "w").unwrap();
            s.positions[item.start * 3..(item.start + item.count) * 3].chunks_exact(3).map(|v| v[1]).fold(0.0, f32::max)
        };
        assert!((top(&p) - 3.0).abs() < 1e-5);
        p.walls[0].attach = Some(true);
        // The ridge is 2 m in from each eave, at 45 degrees: 2 m above the eaves.
        assert!((top(&p) - 5.0).abs() < 1e-3, "{}", top(&p));
    }

    #[test]
    fn walls_can_curve_taper_and_take_a_drawn_top_edge() {
        let mut p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.4,"height":3}]}"#,
        )
        .unwrap();
        let extent = |p: &Project| {
            let s = scene(p);
            let item = s.items.iter().find(|i| i.id == "w").unwrap();
            let v = &s.positions[item.start * 3..(item.start + item.count) * 3];
            // The highest point, the widest the top is across, and how far up the plan it reaches.
            let top = v.chunks_exact(3).map(|q| q[1]).fold(f32::MIN, f32::max);
            let across = v.chunks_exact(3).filter(|q| q[1] > 2.99).map(|q| q[2].abs()).fold(0.0, f32::max);
            let reach = v.chunks_exact(3).map(|q| q[2]).fold(f32::MAX, f32::min);
            (top, across, reach)
        };
        assert_eq!(extent(&p).1, 0.2);
        p.walls[0].taper = Some(0.1);
        assert!((extent(&p).1 - 0.05).abs() < 1e-6, "tapered to 100 mm at the top");
        p.walls[0].taper = None;
        p.walls[0].profile = Some(vec![Point::new(0.0, 3.0), Point::new(2.0, 4.5), Point::new(4.0, 3.0)]);
        assert!((extent(&p).0 - 4.5).abs() < 1e-6, "a peak drawn into its top edge");
        p.walls[0].profile = None;
        p.walls[0].bulge = Some(2.0);
        assert!((extent(&p).2 + 2.2).abs() < 0.02, "curved 2 m to its left, plus half its thickness: {}", extent(&p).2);
    }

    #[test]
    fn a_door_stands_in_a_curtain_wall_and_a_void_cuts_through_a_wall() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"c","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.1,"height":3,"curtain":{"u":1.5,"v":1.5,"mullion":0.05}},
                     {"id":"w","levelId":"l","ax":0,"ay":4,"bx":6,"by":4,"thickness":0.2,"height":3}],
            "openings":[{"id":"d","wallId":"c","kind":"door","offset":3,"width":1,"height":2.1,"sill":0}],
            "extrusions":[{"id":"v","levelId":"l","points":[{"x":2,"y":3},{"x":3,"y":3},{"x":3,"y":5},{"x":2,"y":5}],"start":1,"end":2,"void":true}]}"#,
        )
        .unwrap();
        let s = scene(&p);
        let volume = |id: &str, role: &str| {
            let item = s.items.iter().find(|i| i.id == id && i.role == role).unwrap();
            let v = &s.positions[item.start * 3..(item.start + item.count) * 3];
            // The volume of a closed mesh, from its triangles.
            v.chunks_exact(9).map(|t| (t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f32>().abs()
        };
        // The glass has a door-sized piece missing; the door is its own item.
        assert!((volume("c", "glass") - (6.0 * 3.0 - 1.0 * 2.1) * 0.024).abs() < 1e-3, "{}", volume("c", "glass"));
        assert!(s.items.iter().any(|i| i.id == "d" && i.role == "door"));
        // The solid wall has lost the void's metre by a metre through its thickness.
        assert!((volume("w", "wall") - (6.2 * 3.0 - 1.0) * 0.2).abs() < 1e-3, "{}", volume("w", "wall"));
    }

    #[test]
    fn a_curved_wall_is_left_open_at_its_door_and_an_unjoined_end_stops_square() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"c","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3,"bulge":2},
                     {"id":"w","levelId":"l","ax":0,"ay":6,"bx":4,"by":6,"thickness":0.2,"height":3,"unjoined":"both"}],
            "openings":[{"id":"d","wallId":"c","kind":"door","offset":3.14,"width":1,"height":2,"sill":0}]}"#,
        )
        .unwrap();
        let s = scene(&p);
        let volume = |id: &str| {
            let item = s.items.iter().find(|i| i.id == id).unwrap();
            let v = &s.positions[item.start * 3..(item.start + item.count) * 3];
            v.chunks_exact(9).map(|t| (t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0).sum::<f32>().abs()
        };
        // Half a circle of radius 2, less a door a metre wide and two high. The arc is faceted, so within a few percent.
        let expected = (std::f32::consts::PI * 2.0 * 3.0 - 1.0 * 2.0) * 0.2;
        assert!((volume("c") - expected).abs() < expected * 0.05, "{} vs {expected}", volume("c"));
        assert!(s.items.iter().any(|i| i.id == "d" && i.role == "door"));
        // A wall that joins at neither end is exactly as long as its line.
        assert!((volume("w") - 4.0 * 3.0 * 0.2).abs() < 1e-3);
        // The door sits on the arc, half way round, where the wall runs across the plan.
        let door = p.plan("l").into_iter().find_map(|d| if let crate::plan::Draw::Opening { x, y, .. } = d { Some((x, y)) } else { None }).unwrap();
        assert!((door.0 - 2.0).abs() < 0.05 && (door.1 + 2.0).abs() < 0.05, "{door:?}");
    }

    #[test]
    fn a_wall_of_a_layered_type_is_built_layer_by_layer() {
        let mut p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.26,"height":3}]}"#,
        )
        .unwrap();
        let ty = p.types.iter().find(|t| t.kind == "wall" && t.layers.len() > 1).expect("the library has a layered wall type").clone();
        p.walls[0].type_id = Some(ty.id.clone());
        p.walls[0].thickness = ty.thickness();
        let s = scene(&p);
        let bodies: Vec<&Item> = s.items.iter().filter(|i| i.id == "w").collect();
        assert_eq!(bodies.len(), ty.layers.len(), "one body a layer");
        // The first layer is the exterior face: the side the wall's left is on, up the plan for a wall drawn left to right.
        let reach = |item: &Item| s.positions[item.start * 3..(item.start + item.count) * 3].chunks_exact(3).map(|v| v[2]).fold(f32::MAX, f32::min);
        assert!((reach(bodies[0]) + (ty.thickness() / 2.0) as f32).abs() < 1e-5);
        assert_eq!(bodies[0].color, p.material(&ty.layers[0].material_id).map(|m| m.color));
        // Painted, it is one body again.
        p.walls[0].material_id = Some("steel".into());
        assert_eq!(scene(&p).items.iter().filter(|i| i.id == "w").count(), 1);
    }
}
