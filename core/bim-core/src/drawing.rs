//! The model made ready for the graphics chip.
//!
//! A building holds the same chair a thousand times. Here each different component is built once, with a list of
//! where its copies stand, and with it goes all that would otherwise be worked out in the page: which way its faces
//! look, the lines along its edges, whether it is closed, and two plainer shapes for when it is seen from far away.

use crate::mesh::{self, Item};
use crate::model::{Component, Project};
use serde::Serialize;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

/// A quick hasher for numbers. Nothing here comes from somebody who would choose them to collide.
#[derive(Default)]
struct Quick(u64);
impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }
    fn write_i32(&mut self, n: i32) {
        self.write_u64(n as u32 as u64);
    }
    fn write_u64(&mut self, n: u64) {
        let mixed = (self.0.rotate_left(26) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = mixed ^ (mixed >> 29);
    }
}
type Fast<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

/// The lines along a shape's edges, six numbers each, and whether the shape is a closed solid.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    pub edges: Vec<f32>,
    pub closed: bool,
}

fn corner(run: &[f32], at: usize) -> [f32; 3] {
    [run[at], run[at + 1], run[at + 2]]
}

/// Which way each triangle looks, at each of its corners.
pub fn normals(run: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(run.len());
    for t in run.chunks_exact(9) {
        let n = facing(t);
        for _ in 0..3 {
            out.extend(n);
        }
    }
    out
}

fn facing(t: &[f32]) -> [f32; 3] {
    let (a, b, c) = (corner(t, 0), corner(t, 3), corner(t, 6));
    let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if long > 0.0 { n.map(|k| k / long) } else { [0.0; 3] }
}

/// An edge is drawn where only one face has it, or where two meet at more than 20 degrees. A shape is closed when
/// every edge is walked as often one way as the other.
pub fn outline(run: &[f32]) -> Outline {
    let bend = 20f32.to_radians().cos();
    let mut points: Fast<[i32; 3], u32> = Fast::default();
    // By its two corners, the lower first: the face waiting for its neighbour, and how often it was walked each way.
    struct Edge {
        waits: Option<([f32; 3], bool, usize, usize)>,
        even: i32,
    }
    let mut at: Fast<u64, u32> = Fast::default();
    let mut all: Vec<Edge> = Vec::with_capacity(run.len() / 6);
    let mut edges = vec![];
    let mut draw = |a: usize, b: usize| edges.extend(corner(run, a).into_iter().chain(corner(run, b)));
    for (tri, t) in run.chunks_exact(9).enumerate() {
        let ids = [0, 3, 6].map(|k| {
            let key = corner(t, k).map(|n| (n * 1e4).round() as i32);
            let next = points.len() as u32;
            *points.entry(key).or_insert(next)
        });
        // A sliver with no area.
        if ids[0] == ids[1] || ids[1] == ids[2] || ids[0] == ids[2] {
            continue;
        }
        let n = facing(t);
        for k in 0..3 {
            let (a, b) = (ids[k], ids[(k + 1) % 3]);
            let forward = a < b;
            let key = (u64::from(a.min(b)) << 32) | u64::from(a.max(b));
            let (from, to) = (tri * 9 + k * 3, tri * 9 + (k + 1) % 3 * 3);
            let slot = *at.entry(key).or_insert_with(|| {
                all.push(Edge { waits: None, even: 0 });
                all.len() as u32 - 1
            });
            let edge = &mut all[slot as usize];
            edge.even += if forward { 1 } else { -1 };
            match edge.waits {
                Some((other, way, ..)) if way != forward => {
                    if n[0] * other[0] + n[1] * other[1] + n[2] * other[2] <= bend {
                        draw(from, to);
                    }
                    edge.waits = None;
                }
                Some((_, _, a, b)) => {
                    // Two faces that run the same way along it: neither is the other's neighbour.
                    draw(a, b);
                    edge.waits = Some((n, forward, from, to));
                }
                None => edge.waits = Some((n, forward, from, to)),
            }
        }
    }
    for edge in &all {
        if let Some((_, _, a, b)) = edge.waits {
            draw(a, b);
        }
    }
    Outline { closed: run.len() >= 36 && !all.is_empty() && all.iter().all(|e| e.even == 0), edges }
}

/// The same shape with its corners drawn to a grid, and without the triangles that vanish by that.
pub fn plainer(run: &[f32], cell: f32) -> Vec<f32> {
    let mut seen: Fast<[i32; 9], ()> = Fast::default();
    let mut out = vec![];
    for t in run.chunks_exact(9) {
        let mut k = [0; 9];
        for (k, n) in k.iter_mut().zip(t) {
            *k = (n / cell).round() as i32;
        }
        let (a, b, c) = ([k[0], k[1], k[2]], [k[3], k[4], k[5]], [k[6], k[7], k[8]]);
        if a == b || b == c || a == c || seen.insert(k, ()).is_some() {
            continue;
        }
        out.extend(k.map(|n| n as f32 * cell));
    }
    out
}

/// A run of triangles in the drawing with its lines.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    #[serde(flatten)]
    pub item: Item,
    /// Its first corner among the lines, and how many corners it has there.
    pub edge_start: usize,
    pub edge_count: usize,
    pub closed: bool,
    /// The same for two runs with the very same triangles, so that what the page made of one can be kept.
    pub key: String,
}

/// A component built once: as it is, and two plainer ones. Each has the same runs in the same order.
#[derive(Debug, Clone, Serialize)]
pub struct Shape {
    pub full: Vec<Run>,
    pub plain: Vec<Run>,
    pub plainest: Vec<Run>,
    /// Its middle and how far it reaches from there.
    pub middle: [f32; 3],
    pub reach: f32,
}

/// One of the places a shape stands in.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    pub id: String,
    pub level_id: String,
    pub shape: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Drawing {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub edges: Vec<f32>,
    /// Six numbers for each of `items`: its least and greatest x, y and z.
    pub bounds: Vec<f32>,
    /// All that stands in one place only.
    pub items: Vec<Run>,
    pub shapes: Vec<Shape>,
    pub copies: Vec<Copy>,
    /// Four numbers for each copy: x, y, z, and the angle it is turned by, in radians.
    pub places: Vec<f32>,
}

/// Makes drawings, and keeps what is slow to work out for the next one.
#[derive(Default)]
pub struct Drawer {
    known: Fast<u64, Rc<Outline>>,
}

impl Drawer {
    pub fn draw(&mut self, project: &Project) -> Drawing {
        let had = std::mem::take(&mut self.known);
        let scene = mesh::without_components(project);
        let mut out = Drawing { items: Vec::with_capacity(scene.items.len()), ..Drawing::default() };
        for item in scene.items {
            let run = &scene.positions[item.start * 3..(item.start + item.count) * 3];
            out.bounds.extend(bounds(run));
            let run = self.run(&had, &mut out, item, run);
            out.items.push(run);
        }

        let mut same: HashMap<String, Option<usize>> = HashMap::new();
        for c in &project.components {
            let Some(level) = project.level(&c.level_id) else { continue };
            let key = key(project, c);
            let shape = match same.get(&key) {
                Some(found) => *found,
                None => {
                    let made = self.shape(&had, &mut out, project, c);
                    same.insert(key, made);
                    made
                }
            };
            let Some(shape) = shape else { continue };
            out.copies.push(Copy { id: c.id.clone(), level_id: c.level_id.clone(), shape });
            out.places.extend([c.x as f32, level.elevation as f32, c.y as f32, c.rotation.to_radians() as f32]);
        }
        out
    }

    fn run(&mut self, had: &Fast<u64, Rc<Outline>>, out: &mut Drawing, item: Item, run: &[f32]) -> Run {
        let mut hash = Quick(run.len() as u64);
        for n in run {
            hash.write_u32(n.to_bits());
        }
        let key = hash.finish();
        let known = self.known.entry(key).or_insert_with(|| had.get(&key).cloned().unwrap_or_else(|| Rc::new(outline(run)))).clone();
        let (start, edge_start) = (out.positions.len() / 3, out.edges.len() / 3);
        out.positions.extend_from_slice(run);
        out.normals.extend(normals(run));
        out.edges.extend_from_slice(&known.edges);
        Run { item: Item { start, count: run.len() / 3, ..item }, edge_start, edge_count: known.edges.len() / 3, closed: known.closed, key: format!("{key:x}") }
    }

    fn shape(&mut self, had: &Fast<u64, Rc<Outline>>, out: &mut Drawing, project: &Project, c: &Component) -> Option<usize> {
        let built = mesh::component_alone(project, c);
        if built.items.is_empty() {
            return None;
        }
        let [x0, y0, z0, x1, y1, z1] = bounds(&built.positions);
        let half = [(x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0];
        let reach = (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt();
        let mut runs = |cell: Option<f32>| -> Vec<Run> {
            built
                .items
                .iter()
                .map(|item| {
                    let run = &built.positions[item.start * 3..(item.start + item.count) * 3];
                    match cell {
                        None => self.run(had, out, item.clone(), run),
                        Some(cell) => self.run(had, out, item.clone(), &plainer(run, cell)),
                    }
                })
                .collect()
        };
        let shape = Shape {
            full: runs(None),
            plain: runs(Some((reach / 16.0).max(0.01))),
            plainest: runs(Some((reach / 5.0).max(0.03))),
            middle: [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0],
            reach,
        };
        out.shapes.push(shape);
        Some(out.shapes.len() - 1)
    }
}

/// What two components have to share to look the same.
fn key(project: &Project, c: &Component) -> String {
    // The values it has of its own for its family's parameters.
    let own = project.data.get(&c.id).and_then(|d| d.get("params")).map(|v| v.to_string()).unwrap_or_default();
    format!("{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{own}", c.family, c.width, c.depth, c.height, c.mount_height, c.material_id, c.second_material_id, c.hob_at, c.sink_at)
}

fn bounds(run: &[f32]) -> [f32; 6] {
    let mut b = [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN];
    for v in run.chunks_exact(3) {
        for k in 0..3 {
            b[k] = b[k].min(v[k]);
            b[k + 3] = b[k + 3].max(v[k]);
        }
    }
    b
}

/// A corner of a copy as it stands in the building.
pub fn placed(v: [f32; 3], place: &[f32]) -> [f32; 3] {
    let (sin, cos) = place[3].sin_cos();
    [place[0] + v[0] * cos - v[2] * sin, place[1] + v[1], place[2] + v[0] * sin + v[2] * cos]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_project;

    fn cube(size: f32) -> Vec<f32> {
        let p = parse_project(&format!(r#"{{"version":1,"name":"T","levels":[{{"id":"l","name":"G","elevation":0,"height":3}}],"columns":[{{"id":"c","levelId":"l","x":0,"y":0,"width":{size},"depth":{size},"height":{size}}}]}}"#)).unwrap();
        let s = mesh::scene(&p);
        s.positions[..108].to_vec()
    }

    #[test]
    fn a_box_has_twelve_edges_and_is_closed() {
        let made = outline(&cube(1.0));
        assert_eq!(made.edges.len(), 12 * 6, "the diagonals of its faces are not drawn");
        assert!(made.closed);
        let open = outline(&cube(1.0)[..99]);
        assert!(!open.closed, "with a triangle missing it is open");
        assert_eq!(open.edges.len(), 14 * 6 - 6, "and the hole has a rim along the diagonal");
    }

    #[test]
    fn a_plainer_shape_loses_what_is_finer_than_the_grid() {
        assert!(plainer(&cube(0.02), 0.1).is_empty());
        assert_eq!(plainer(&cube(1.0), 0.1).len(), 108);
    }

    #[test]
    fn copies_stand_where_the_whole_scene_has_them() {
        let families = ["bed-double", "c-chair-executive", "k-fit-base", "l-downlight-recessed-can", "c-shower-enclosure-3d", "desk"];
        let mut list = vec![];
        for (n, family) in families.iter().enumerate() {
            let Some(f) = crate::library::family(family) else { continue };
            for copy in 0..3 {
                list.push(format!(r#"{{"id":"{family}{copy}","levelId":"l","family":"{family}","x":{},"y":{},"rotation":{},"width":{},"depth":{},"height":{}}}"#, n * 4 + copy, copy * 7, copy * 35, f.width, f.depth, f.height));
            }
        }
        assert!(list.len() >= 6, "the library has some of these");
        let p = parse_project(&format!(r#"{{"version":1,"name":"T","levels":[{{"id":"l","name":"G","elevation":2,"height":3}}],"components":[{}]}}"#, list.join(","))).unwrap();
        let (whole, mut drawer) = (mesh::scene(&p), Drawer::default());
        let drawn = drawer.draw(&p);
        assert_eq!(drawn.shapes.len() * 3, drawn.copies.len(), "three copies of each");
        let mut item = whole.items.iter();
        for (copy, place) in drawn.copies.iter().zip(drawn.places.chunks_exact(4)) {
            for run in &drawn.shapes[copy.shape].full {
                let there = item.next().unwrap();
                assert_eq!((&there.id, there.role, there.color, there.count), (&copy.id, run.item.role, run.item.color, run.item.count));
                for v in 0..there.count {
                    let (want, got) = (corner(&whole.positions, (there.start + v) * 3), placed(corner(&drawn.positions, (run.item.start + v) * 3), place));
                    assert!((0..3).all(|k| (want[k] - got[k]).abs() < 1e-3), "{} {want:?} {got:?}", copy.id);
                }
            }
        }
        assert!(item.next().is_none());
        let again = drawer.draw(&p);
        assert_eq!((again.edges, again.positions), (drawn.edges, drawn.positions), "what is kept gives the same");
    }
}
