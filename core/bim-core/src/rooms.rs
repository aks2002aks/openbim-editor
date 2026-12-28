//! Finding the room around a point: the loop of walls (and room separation
//! lines) that encloses it, brought in to the faces of the walls.

use crate::geometry::{in_polygon, wall_centre};
use crate::model::{Point, Project};

/// A bounding line: a wall's centre line with half its thickness, or a separation line with none.
struct Bound {
    a: Point,
    b: Point,
    half: f64,
}

/// Whether a point is within `reach` of the box round a line, which is all that most lines have to be asked.
fn beside(p: Point, s: &Bound, reach: f64) -> bool {
    p.x >= s.a.x.min(s.b.x) - reach && p.x <= s.a.x.max(s.b.x) + reach && p.y >= s.a.y.min(s.b.y) - reach && p.y <= s.a.y.max(s.b.y) + reach
}

/// The lines that bound the rooms of a level: the points where they meet, and from each the points it leads to with half
/// the thickness of what lies between. Made once, it answers for any point of the level.
pub struct RoomNet {
    nodes: Vec<Point>,
    next: Vec<Vec<(usize, f64)>>,
}

fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// How far along a→b the foot of `p` is (0 at a, 1 at b), and how far `p` is from the line.
fn foot(p: Point, a: Point, b: Point) -> (f64, f64) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2 } else { 0.0 };
    (t, p.distance(Point::new(a.x + t * dx, a.y + t * dy)))
}

impl Project {
    /// For each level with rooms, a number that is another one as soon as anything its rooms' boundaries follow from is.
    pub fn room_marks(&self) -> std::collections::BTreeMap<String, u64> {
        use std::hash::{Hash, Hasher};
        let mut marks: std::collections::BTreeMap<&str, std::collections::hash_map::DefaultHasher> = Default::default();
        fn put(h: &mut impl Hasher, points: &[Point]) {
            points.len().hash(h);
            points.iter().for_each(|p| (p.x.to_bits(), p.y.to_bits()).hash(h));
        }
        for r in self.rooms.iter().filter(|r| r.seed.is_some()) {
            let h = marks.entry(&r.level_id).or_default();
            r.id.hash(h);
            put(h, &r.points);
            put(h, r.seed.as_slice());
        }
        for w in &self.walls {
            let Some(h) = marks.get_mut(w.level_id.as_str()) else { continue };
            put(h, &[w.a(), w.b(), Point::new(w.thickness, w.bulge.unwrap_or(0.0))]);
            (w.location, w.core.map(|c| c.map(f64::to_bits))).hash(h);
        }
        for d in self.details.iter().filter(|d| d.shape == "separator") {
            if let Some(h) = marks.get_mut(d.level_id.as_str()) {
                put(h, &d.points);
            }
        }
        marks.into_iter().map(|(level, h)| (level.to_string(), h.finish())).collect()
    }

    /// The boundary of the room around `p` on a level: the innermost closed
    /// loop of walls and room separation lines, at the walls' faces. None if
    /// the point is not enclosed.
    pub fn room_boundary_at(&self, level: &str, p: Point) -> Option<Vec<Point>> {
        self.room_net(level).around(p)
    }

    /// The lines that bound the rooms of a level.
    pub fn room_net(&self, level: &str) -> RoomNet {
        let mut bounds: Vec<Bound> = self
            .walls
            .iter()
            .filter(|w| w.level_id == level && w.length() > 0.01)
            .flat_map(|w| {
                // A curved wall bounds a room along its arc.
                let line = crate::geometry::wall_arc(w).unwrap_or_else(|| {
                    let (ax, ay, bx, by) = wall_centre(w);
                    vec![Point::new(ax, ay), Point::new(bx, by)]
                });
                line.windows(2).map(|s| Bound { a: s[0], b: s[1], half: w.thickness / 2.0 }).collect::<Vec<_>>()
            })
            .collect();
        for d in self.details.iter().filter(|d| d.level_id == level && d.shape == "separator") {
            bounds.extend(d.points.windows(2).map(|s| Bound { a: s[0], b: s[1], half: 0.0 }));
        }

        // An end that stops at another wall's face or just short of its line is brought onto that line.
        const SLACK: f64 = 0.06;
        for i in 0..bounds.len() {
            for end in 0..2 {
                let e = if end == 0 { bounds[i].a } else { bounds[i].b };
                let mut best: Option<(f64, Point)> = None;
                for (j, s) in bounds.iter().enumerate() {
                    if i == j || !beside(e, s, s.half + bounds[i].half + SLACK) {
                        continue;
                    }
                    let (t, d) = foot(e, s.a, s.b);
                    let near_end = e.distance(s.a).min(e.distance(s.b));
                    let reach = s.half + bounds[i].half + SLACK;
                    let on = if near_end <= reach {
                        // Corner to corner: meet at the nearer end.
                        Some((near_end, if e.distance(s.a) <= e.distance(s.b) { s.a } else { s.b }))
                    } else if (0.0..=1.0).contains(&t) && d <= s.half + SLACK {
                        Some((d, Point::new(s.a.x + t * (s.b.x - s.a.x), s.a.y + t * (s.b.y - s.a.y))))
                    } else {
                        None
                    };
                    if let Some((d, q)) = on {
                        if best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, q));
                        }
                    }
                }
                if let Some((_, q)) = best {
                    if end == 0 {
                        bounds[i].a = q;
                    } else {
                        bounds[i].b = q;
                    }
                }
            }
        }

        // Nodes: ends, the points where an end sits on another line, and crossings.
        let mut nodes: Vec<Point> = vec![];
        // By the millimetre square each lies in, so that a point is held against its neighbours only.
        let mut squares: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        let square = |n: f64| (n * 1e3).floor() as i64;
        let mut node = |q: Point| {
            let same = (square(q.x - 1e-4)..=square(q.x + 1e-4))
                .flat_map(|x| (square(q.y - 1e-4)..=square(q.y + 1e-4)).map(move |y| (x, y)))
                .filter_map(|at| squares.get(&at))
                .flatten()
                .copied()
                .filter(|&i: &usize| nodes[i].distance(q) < 1e-4)
                .min();
            same.unwrap_or_else(|| {
                nodes.push(q);
                squares.entry((square(q.x), square(q.y))).or_default().push(nodes.len() - 1);
                nodes.len() - 1
            })
        };
        let mut cuts: Vec<Vec<(f64, usize)>> = bounds.iter().map(|s| vec![(0.0, node(s.a)), (1.0, node(s.b))]).collect();
        for i in 0..bounds.len() {
            for j in 0..bounds.len() {
                if i == j {
                    continue;
                }
                let (s, o) = (&bounds[i], &bounds[j]);
                // Lines whose boxes lie apart neither touch nor cross.
                let apart = |a: f64, b: f64, c: f64, d: f64| a.min(b) - 1e-3 > c.max(d) || c.min(d) - 1e-3 > a.max(b);
                if apart(s.a.x, s.b.x, o.a.x, o.b.x) || apart(s.a.y, s.b.y, o.a.y, o.b.y) {
                    continue;
                }
                // The other line's ends that lie on this one.
                for e in [o.a, o.b] {
                    let (t, d) = foot(e, s.a, s.b);
                    if d < 1e-4 && t > 1e-6 && t < 1.0 - 1e-6 {
                        cuts[i].push((t, node(e)));
                    }
                }
                // Where the two cross.
                let den = (s.b.x - s.a.x) * (o.b.y - o.a.y) - (s.b.y - s.a.y) * (o.b.x - o.a.x);
                if i < j && den.abs() > 1e-9 {
                    let t = ((o.a.x - s.a.x) * (o.b.y - o.a.y) - (o.a.y - s.a.y) * (o.b.x - o.a.x)) / den;
                    let u = ((o.a.x - s.a.x) * (s.b.y - s.a.y) - (o.a.y - s.a.y) * (s.b.x - s.a.x)) / den;
                    if t > 1e-6 && t < 1.0 - 1e-6 && u > 1e-6 && u < 1.0 - 1e-6 {
                        let k = node(Point::new(s.a.x + t * (s.b.x - s.a.x), s.a.y + t * (s.b.y - s.a.y)));
                        cuts[i].push((t, k));
                        cuts[j].push((u, k));
                    }
                }
            }
        }
        // Edges between neighbouring nodes along each line, each remembering its half thickness.
        let mut next: Vec<Vec<(usize, f64)>> = vec![vec![]; nodes.len()];
        for (i, list) in cuts.iter_mut().enumerate() {
            list.sort_by(|x, y| x.0.total_cmp(&y.0));
            for pair in list.windows(2) {
                let (u, v) = (pair[0].1, pair[1].1);
                if u != v && !next[u].iter().any(|&(w, _)| w == v) {
                    next[u].push((v, bounds[i].half));
                    next[v].push((u, bounds[i].half));
                }
            }
        }

        RoomNet { nodes, next }
    }
}

impl RoomNet {
    /// The room round a point, at the faces of its walls. None where the walls do not close round it.
    pub fn around(&self, p: Point) -> Option<Vec<Point>> {
        let RoomNet { nodes, next } = self;
        // Start on the edge nearest the point, headed so that the point is on its left.
        let mut start: Option<(f64, usize, usize, f64)> = None;
        for (u, list) in next.iter().enumerate() {
            for &(v, half) in list {
                let (t, _) = foot(p, nodes[u], nodes[v]);
                let t = t.clamp(0.0, 1.0);
                let d = p.distance(Point::new(nodes[u].x + t * (nodes[v].x - nodes[u].x), nodes[u].y + t * (nodes[v].y - nodes[u].y)));
                if cross(nodes[u], nodes[v], p) > 0.0 && start.is_none_or(|(bd, ..)| d < bd) {
                    start = Some((d, u, v, half));
                }
            }
        }
        let (_, u0, v0, h0) = start?;
        // Walk the face, always taking the first edge round from the one just walked.
        let mut path: Vec<(usize, f64)> = vec![(v0, h0)];
        let (mut u, mut v) = (u0, v0);
        for _ in 0..next.len() * 4 + 8 {
            let back = (nodes[u].y - nodes[v].y).atan2(nodes[u].x - nodes[v].x);
            let (w, half) = *next[v].iter().min_by(|a, b| {
                let turn = |k: usize| {
                    let t = (back - (nodes[k].y - nodes[v].y).atan2(nodes[k].x - nodes[v].x)).rem_euclid(std::f64::consts::TAU);
                    if t < 1e-9 { std::f64::consts::TAU } else { t }
                };
                turn(a.0).total_cmp(&turn(b.0))
            })?;
            (u, v) = (v, w);
            if (u, v) == (u0, v0) {
                break;
            }
            path.push((v, half));
            // A wall that juts into the room is walked out and back: drop it.
            let n = path.len();
            if n >= 3 && path[n - 3].0 == path[n - 1].0 {
                path.truncate(n - 2);
            }
        }
        if (u, v) != (u0, v0) || path.len() < 3 {
            return None;
        }
        let ring: Vec<Point> = path.iter().map(|&(k, _)| nodes[k]).collect();
        if !in_polygon(p, &ring) {
            return None; // the outside of the building
        }
        // Bring each edge in by its wall's half thickness. `path[i].1` is the edge that arrives at corner i.
        let n = ring.len();
        let line = |i: usize| {
            let (a, b) = (ring[(i + n - 1) % n], ring[i]);
            let len = a.distance(b).max(1e-12);
            let (nx, ny) = (-(b.y - a.y) / len, (b.x - a.x) / len);
            let h = path[i].1;
            (Point::new(a.x + nx * h, a.y + ny * h), Point::new(b.x + nx * h, b.y + ny * h))
        };
        let inset: Vec<Point> = (0..n)
            .map(|i| {
                let ((a, b), (c, d)) = (line(i), line((i + 1) % n));
                let den = (b.x - a.x) * (d.y - c.y) - (b.y - a.y) * (d.x - c.x);
                if den.abs() < 1e-9 {
                    return b; // straight on
                }
                let t = ((c.x - a.x) * (d.y - c.y) - (c.y - a.y) * (d.x - c.x)) / den;
                Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
            })
            .collect();
        Some(inset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::polygon_area;

    fn project(walls: &[(f64, f64, f64, f64)]) -> Project {
        let walls: Vec<String> = walls
            .iter()
            .enumerate()
            .map(|(i, w)| format!(r#"{{"id":"w{i}","levelId":"l","ax":{},"ay":{},"bx":{},"by":{},"thickness":0.2,"height":3}}"#, w.0, w.1, w.2, w.3))
            .collect();
        crate::parse::parse_project(&format!(
            r#"{{"version":1,"name":"t","levels":[{{"id":"l","name":"G","elevation":0,"height":3}}],"walls":[{}]}}"#,
            walls.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn a_room_is_the_loop_of_walls_around_a_point_at_their_faces() {
        // A 6 × 4 box with a partition at x = 4, and a stub wall jutting into the big room.
        let p = project(&[(0.0, 0.0, 6.0, 0.0), (6.0, 0.0, 6.0, 4.0), (6.0, 4.0, 0.0, 4.0), (0.0, 4.0, 0.0, 0.0), (4.0, 0.0, 4.0, 4.0), (2.0, 0.0, 2.0, 1.0)]);
        let big = p.room_boundary_at("l", Point::new(1.0, 2.0)).unwrap();
        assert!((polygon_area(&big) - 3.8 * 3.8).abs() < 1e-6, "{}", polygon_area(&big));
        let small = p.room_boundary_at("l", Point::new(5.0, 2.0)).unwrap();
        assert!((polygon_area(&small) - 1.8 * 3.8).abs() < 1e-6, "{}", polygon_area(&small));
        assert!(p.room_boundary_at("l", Point::new(9.0, 2.0)).is_none(), "outside the building");
    }

    #[test]
    fn an_open_run_of_walls_encloses_nothing_until_a_separation_line_closes_it() {
        let mut p = project(&[(0.0, 0.0, 4.0, 0.0), (4.0, 0.0, 4.0, 3.0), (0.0, 3.0, 0.0, 0.0)]);
        assert!(p.room_boundary_at("l", Point::new(2.0, 1.5)).is_none());
        p.details.push(crate::model::Detail {
            id: "s".into(), level_id: "l".into(), shape: "separator".into(), points: vec![Point::new(4.0, 3.0), Point::new(0.0, 3.0)], style: None, pattern: None, name: None,
        });
        let room = p.room_boundary_at("l", Point::new(2.0, 1.5)).unwrap();
        // Three sides come in by half a wall; the separation line has no thickness.
        assert!((polygon_area(&room) - 3.8 * 2.9).abs() < 1e-6, "{}", polygon_area(&room));
    }
}
