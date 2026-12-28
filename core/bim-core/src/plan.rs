//! The plan view's geometry: what to draw on a level and in what order, what
//! is under the pointer, and where a door would go. The canvas only paints.

use crate::editor::{clamp_offset, Part};
use crate::geometry::{polygon_area, wall_centre};
use crate::geometry::in_polygon;
use crate::model::{Detail, Kind, Point, Project, Sel, Wall};
use serde::Serialize;

/// One thing to paint, with everything worked out: in plan metres, in the order to paint it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Draw {
    /// A boundary: `kind` is "floor", "room", "roof", "ceiling", "extrusion", "void" or "shaft".
    Area { id: String, kind: String, points: Vec<Point> },
    /// A toposurface: its points, the height of each, and the triangles that join them.
    Topo { id: String, points: Vec<Point>, heights: Vec<f64>, triangles: Vec<[usize; 3]> },
    /// Drafting: `shape` is "line", "region", "mask" or "cloud"; `style` is the line style or the fill pattern.
    Detail { id: String, shape: String, points: Vec<Point>, style: String },
    /// A wall of the level below, shown faintly for reference.
    WallBelow { ax: f64, ay: f64, bx: f64, by: f64, thickness: f64 },
    /// A wall along the centre of its body, with its material's cut pattern.
    /// For a curtain wall, `ticks` are where its mullions cross, in metres from its start.
    /// `outline` is its four corners where an end is mitred with another wall; empty for a wall with square ends.
    Wall { id: String, ax: f64, ay: f64, bx: f64, by: f64, thickness: f64, pattern: String, curtain: bool, ticks: Vec<f64>, arc: Vec<Point>, outline: Vec<Point>, lean: f64 },
    /// A door or window: its centre, its wall's direction in radians and thickness.
    /// `leaves` (1 or 2) and `style` ("swing", "sliding", "fixed") come from its type.
    Opening { id: String, kind: String, x: f64, y: f64, angle: f64, width: f64, thickness: f64, leaves: u8, style: String, hinge_right: bool, flipped: bool },
    /// A stair: the outline of each step and landing, and the first flight's line for the arrow.
    Stair { id: String, ax: f64, ay: f64, bx: f64, by: f64, width: f64, treads: Vec<Vec<Point>> },
    /// `landing` is where a level landing begins and ends along it, if it has one.
    Ramp { id: String, ax: f64, ay: f64, bx: f64, by: f64, width: f64, landing: Vec<f64> },
    Railing { id: String, ax: f64, ay: f64, bx: f64, by: f64 },
    Component { id: String, x: f64, y: f64, rotation: f64, width: f64, depth: f64, label: String, lines: Vec<Vec<[f64; 2]>> },
    /// A beam, duct or pipe: `role` says which.
    Member { id: String, role: String, ax: f64, ay: f64, bx: f64, by: f64, width: f64 },
    /// Where runs of services meet: `kind` is "elbow", "coupling", "tee" or "cross".
    Fitting { id: String, role: String, kind: String, x: f64, y: f64, size: f64 },
    /// A pad footing, under the floor.
    Footing { id: String, x: f64, y: f64, width: f64, depth: f64 },
    /// A section line and its name. The view looks to the left of its direction.
    Section { id: String, ax: f64, ay: f64, bx: f64, by: f64, name: String },
    Column { id: String, x: f64, y: f64, width: f64, depth: f64, rotation: f64 },
    /// A room's name and area, at its middle.
    /// `own` marks an area with a boundary of its own, which shows in Area plans only.
    RoomLabel { id: String, name: String, area: f64, x: f64, y: f64, own: bool },
    Grid { id: String, ax: f64, ay: f64, bx: f64, by: f64, label: String },
    /// A dimension: the two points measured, the two ends of its own line, and its length in millimetres.
    /// `kind` is "aligned", "linear", "radial", "angular" or "spot"; `text` is what it reads.
    /// An angular one has its corner at a, its arc `radius` out, from `start` through `sweep` radians.
    #[serde(rename_all = "camelCase")]
    Dimension { id: String, ax: f64, ay: f64, bx: f64, by: f64, px: f64, py: f64, qx: f64, qy: f64, millimetres: f64, kind: String, text: String, radius: f64, start: f64, sweep: f64 },
    Text { id: String, x: f64, y: f64, text: String, size: f64, leader: Option<Point>, bold: bool, italic: bool, font: String },
    /// A tag: where it is, what it says, and the point its leader goes to.
    /// `shape` is its outline: "round", "hex" or a box.
    Tag { id: String, x: f64, y: f64, label: String, tx: f64, ty: f64, shape: String },
}

/// Where a door or window would sit in a wall, with what is needed to preview it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Host {
    pub wall_id: String,
    pub offset: f64,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub thickness: f64,
}

/// Distance from a point to a segment.
fn to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(Point::new(a.x + t * dx, a.y + t * dy))
}

/// The ground's height above its level at a plan point, if the point is over the toposurface.
pub fn topo_height(t: &crate::model::Topo, p: Point) -> Option<f64> {
    crate::geometry::delaunay(&t.points).iter().find_map(|k| {
        let (a, b, c) = (t.points[k[0]], t.points[k[1]], t.points[k[2]]);
        let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
        if d.abs() < 1e-12 {
            return None;
        }
        let u = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / d;
        let v = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / d;
        let w = 1.0 - u - v;
        (u >= -1e-9 && v >= -1e-9 && w >= -1e-9).then(|| u * t.heights[k[0]] + v * t.heights[k[1]] + w * t.heights[k[2]])
    })
}

/// The boundary of anything that has one, read from its record.
#[derive(serde::Deserialize)]
struct AreaOf {
    points: Vec<Point>,
}

/// Whether a plan point is over a toposurface.
fn on_topo(t: &crate::model::Topo, p: Point) -> bool {
    crate::geometry::delaunay(&t.points).iter().any(|k| in_polygon(p, &[t.points[k[0]], t.points[k[1]], t.points[k[2]]]))
}

/// A wall's body: the ends of its centre line.
fn body(wall: &Wall) -> (Point, Point) {
    let (ax, ay, bx, by) = wall_centre(wall);
    (Point::new(ax, ay), Point::new(bx, by))
}

/// A tag's size on screen, in pixels. The canvas draws it to the same rule.
pub fn tag_size(label: &str) -> (f64, f64) {
    (label.chars().count() as f64 * 6.2 + 12.0, 18.0)
}

impl Project {
    /// Everything to paint for a level, in the order to paint it.
    pub fn plan(&self, level_id: &str) -> Vec<Draw> {
        crate::quick::with(self, || self.painted(level_id))
    }

    fn painted(&self, level_id: &str) -> Vec<Draw> {
        let Some(level) = self.level(level_id) else { return vec![] };
        let here = |id: &String| id == level_id;
        let mut out = vec![];
        let area = |id: &str, kind: &str, points: &[Point]| Draw::Area { id: id.into(), kind: kind.into(), points: points.to_vec() };

        for t in self.topos.iter().filter(|t| here(&t.level_id)) {
            out.push(Draw::Topo { id: t.id.clone(), points: t.points.clone(), heights: t.heights.clone(), triangles: crate::geometry::delaunay(&t.points) });
        }
        out.extend(self.slabs.iter().filter(|s| here(&s.level_id) && s.kind == "floor").map(|s| area(&s.id, "floor", &s.points)));
        out.extend(self.rooms.iter().filter(|r| here(&r.level_id)).map(|r| area(&r.id, if r.area == Some(true) { "areaplan" } else { "room" }, &r.points)));

        for t in self.footings.iter().filter(|t| here(&t.level_id)) {
            out.push(Draw::Footing { id: t.id.clone(), x: t.x, y: t.y, width: t.width, depth: t.depth });
        }
        out.extend(self.extrusions.iter().filter(|e| here(&e.level_id)).map(|e| area(&e.id, if e.void { "void" } else { "extrusion" }, &e.points)));
        // Masking regions go under everything drawn after them on purpose: they blank out the floors and rooms only.
        let detail = |d: &Detail| Draw::Detail {
            id: d.id.clone(),
            shape: d.shape.clone(),
            points: d.points.clone(),
            style: match d.shape.as_str() {
                "line" => d.style.clone().unwrap_or_else(|| "solid".into()),
                // A symbol says which one it is.
                "symbol" => d.style.clone().filter(|s| !s.starts_with("own:") || self.symbols.iter().any(|o| s[4..] == o.id)).unwrap_or_else(|| "break".into()),
                "callout" | "refplane" => d.name.clone().unwrap_or_default(),
                _ => d.pattern.clone().unwrap_or_else(|| "hatch".into()),
            },
        };
        out.extend(self.details.iter().filter(|d| here(&d.level_id) && d.shape == "mask").map(detail));
        // A shaft shows on its own level, and on those above that it cuts through.
        out.extend(
            self.shafts
                .iter()
                .filter(|s| here(&s.level_id) || (s.through && self.level(&s.level_id).is_some_and(|l| l.elevation < level.elevation)))
                .map(|s| area(&s.id, "shaft", &s.points)),
        );

        // The level below shows through, so walls can be stacked.
        let below = self
            .levels
            .iter()
            .filter(|l| l.elevation < level.elevation)
            .max_by(|a, b| a.elevation.total_cmp(&b.elevation));
        if let Some(below) = below {
            for w in self.walls.iter().filter(|w| w.level_id == below.id) {
                let (a, b) = body(w);
                out.push(Draw::WallBelow { ax: a.x, ay: a.y, bx: b.x, by: b.y, thickness: w.thickness });
            }
        }

        let walls: Vec<&Wall> = self.walls.iter().filter(|w| here(&w.level_id)).collect();
        for w in &walls {
            let (a, b) = body(w);
            let pattern = self.element_material(&Sel::new(Kind::Wall, &w.id)).map_or("solid", |m| m.cut_pattern.as_str());
            let ticks = self.curtain_lines(w);
            let pattern = if w.curtain.is_some() { "none" } else { pattern };
            // A mitred wall is drawn by its corners, so that the corner comes to a point at any angle.
            let outline = if self.wall_mitres(w).iter().any(Option::is_some) || self.wall_end_cuts(w).iter().any(Option::is_some) {
                let length = a.distance(b).max(1e-9);
                let (ux, uy) = ((b.x - a.x) / length, (b.y - a.y) / length);
                self.wall_outline(w).iter().map(|(x, across)| Point::new(a.x + ux * x - uy * across * w.thickness / 2.0, a.y + uy * x + ux * across * w.thickness / 2.0)).collect()
            } else {
                vec![]
            };
            out.push(Draw::Wall { id: w.id.clone(), ax: a.x, ay: a.y, bx: b.x, by: b.y, thickness: w.thickness, pattern: pattern.into(), curtain: w.curtain.is_some(), ticks , arc: crate::geometry::wall_arc(w).unwrap_or_default(), lean: w.slant.map_or(0.0, |d| d.to_radians().tan()), outline });
        }
        for o in &self.openings {
            let Some(w) = walls.iter().find(|w| w.id == o.wall_id) else { continue };
            // Where it is along the wall, and which way the wall runs there: round the arc of a curved wall.
            let (at, angle) = crate::geometry::path_at(&crate::geometry::wall_path(w), o.offset);
            let ty = self.opening_type(&o.kind, o.type_id.as_deref());
            out.push(Draw::Opening {
                id: o.id.clone(),
                kind: o.kind.clone(),
                x: at.x,
                y: at.y,
                angle,
                width: o.width,
                thickness: w.thickness,
                leaves: ty.map_or(1, |t| t.leaves),
                style: ty.map_or("swing", |t| t.style.as_str()).into(),
                hinge_right: o.hinge.as_deref() == Some("right"),
                flipped: o.flipped.unwrap_or(false),
            });
        }
        for s in self.stairs.iter().filter(|s| here(&s.level_id)) {
            let treads = crate::geometry::stair_shape(s, level.height).0.iter().map(|b| b.corners()).collect();
            out.push(Draw::Stair { id: s.id.clone(), ax: s.ax, ay: s.ay, bx: s.bx, by: s.by, width: s.width, treads });
        }
        for r in self.ramps.iter().filter(|r| here(&r.level_id)) {
            // Each flight is drawn with its arrow; a landing is the level stretch of its top.
            for (a, b, top) in r.runs() {
                let landing = top.windows(2).find(|s| (s[1].1 - s[0].1).abs() < 1e-9).map_or(vec![], |s| vec![s[0].0, s[1].0]);
                out.push(Draw::Ramp { id: r.id.clone(), ax: a.x, ay: a.y, bx: b.x, by: b.y, width: r.width, landing });
            }
        }
        for r in self.railings.iter().filter(|r| here(&r.level_id)) {
            out.push(Draw::Railing { id: r.id.clone(), ax: r.ax, ay: r.ay, bx: r.bx, by: r.by });
        }
        // Cupboards hung on a wall go under what stands below them, or they would hide a worktop with its sink and hob.
        let (hung, standing): (Vec<_>, Vec<_>) = self.components.iter().filter(|c| here(&c.level_id)).partition(|c| self.hung_cupboard(c));
        for c in hung.into_iter().chain(standing) {
            // The family's short name: "Bed" for "Bed, double".
            let label = self.family_info(&c.family).map_or(String::new(), |f| f.name.split(',').next().unwrap_or("").to_string());
            out.push(Draw::Component { id: c.id.clone(), x: c.x, y: c.y, rotation: c.rotation, width: c.width, depth: c.depth, label, lines: self.component_outlines(c) });
        }
        for c in self.columns.iter().filter(|c| here(&c.level_id)) {
            out.push(Draw::Column { id: c.id.clone(), x: c.x, y: c.y, width: c.width, depth: c.depth, rotation: c.rotation });
        }
        for m in self.members.iter().filter(|m| here(&m.level_id)) {
            out.push(Draw::Member { id: m.id.clone(), role: m.role.clone(), ax: m.ax, ay: m.ay, bx: m.bx, by: m.by, width: m.width });
        }
        for f in self.fittings().into_iter().filter(|f| here(&f.level_id)) {
            out.push(Draw::Fitting { id: f.member_id, role: f.role, kind: f.kind, x: f.x, y: f.y, size: f.size });
        }
        // Roofs and ceilings are overhead: outlines over everything on the floor.
        out.extend(self.slabs.iter().filter(|s| here(&s.level_id) && s.kind != "floor").map(|s| area(&s.id, &s.kind, &s.points)));
        for r in self.rooms.iter().filter(|r| here(&r.level_id)) {
            if let Some(mid) = self.anchor(&Sel::new(Kind::Room, &r.id)) {
                out.push(Draw::RoomLabel { id: r.id.clone(), name: r.name.clone(), area: polygon_area(&r.points), x: mid.x, y: mid.y, own: r.area == Some(true) });
            }
        }
        for g in &self.grids {
            out.push(Draw::Grid { id: g.id.clone(), ax: g.ax, ay: g.ay, bx: g.bx, by: g.by, label: g.label.clone() });
        }
        for s in &self.sections {
            out.push(Draw::Section { id: s.id.clone(), ax: s.ax, ay: s.ay, bx: s.bx, by: s.by, name: s.name.clone() });
        }
        for d in self.dimensions.iter().filter(|d| here(&d.level_id)) {
            // Where its points are now: on the wall ends it is tied to, if any.
            let d = &self.dimension_now(d);
            let (p, q) = d.line();
            let kind = d.kind.as_deref().unwrap_or("aligned");
            // Tied to the two ends of one curved wall, it measures round the wall's arc.
            let arc = match (&d.a_ref, &d.b_ref) {
                (Some(a), Some(b)) if a.id == b.id && a.end != b.end => self.wall(&a.id).and_then(crate::geometry::wall_arc).map(|pts| pts.windows(2).map(|s| s[0].distance(s[1])).sum::<f64>()),
                _ => None,
            };
            let metres = match kind {
                _ if arc.is_some() => arc.unwrap_or(0.0),
                "linear-h" => (d.bx - d.ax).abs(),
                "linear-v" => (d.by - d.ay).abs(),
                _ => (d.bx - d.ax).hypot(d.by - d.ay),
            };
            let millimetres = (metres * 1000.0).round();
            let sweep = d.sweep.unwrap_or(0.0);
            let text = match kind {
                "radial" => format!("R {millimetres}"),
                "diameter" => format!("⌀ {}", millimetres * 2.0),
                // Where the point is: east and north of the origin, in millimetres.
                "coord" => format!("E {} N {}", (d.ax * 1000.0).round(), (-d.ay * 1000.0).round()),
                "angular" => format!("{}°", (sweep.abs() * 10.0).round() / 10.0),
                // The height at the point: the level's, plus the ground's if a toposurface is under it.
                "spot" => {
                    let at = Point::new(d.ax, d.ay);
                    let ground = self.topos.iter().filter(|t| here(&t.level_id)).find_map(|t| topo_height(t, at)).unwrap_or(0.0);
                    let mm = ((level.elevation + ground) * 1000.0).round();
                    format!("{}{mm}", if mm >= 0.0 { "+" } else { "" })
                }
                // How steeply what is under the point falls: a ramp, a pitched roof, or the ground.
                "slope" => {
                    let at = Point::new(d.ax, d.ay);
                    let ramp = self.ramps.iter().filter(|r| here(&r.level_id)).find(|r| {
                        let (a, b) = (Point::new(r.ax, r.ay), Point::new(r.bx, r.by));
                        to_segment(at, a, b) <= r.width / 2.0
                    });
                    let roof = self.slabs.iter().filter(|s| here(&s.level_id) && s.kind == "roof" && s.pitch > 0.0).find(|s| crate::geometry::in_polygon(at, &s.points));
                    let ground = self.topos.iter().filter(|t| here(&t.level_id)).find_map(|t| {
                        // The fall of the ground over a metre each way from the point.
                        let h = |dx: f64, dy: f64| topo_height(t, Point::new(at.x + dx, at.y + dy));
                        let (here_h, east, south) = (h(0.0, 0.0)?, h(0.5, 0.0).or(h(-0.5, 0.0))?, h(0.0, 0.5).or(h(0.0, -0.5))?);
                        Some(((east - here_h) / 0.5).hypot((south - here_h) / 0.5))
                    });
                    match (ramp, roof, ground) {
                        (Some(r), _, _) => {
                            let top = r.profile();
                            let run = top.get(1).map_or(1.0, |p| p.0).max(1e-9);
                            format!("1 : {:.1}", run / top.get(1).map_or(r.rise, |p| p.1).max(1e-9))
                        }
                        (None, Some(s), _) => format!("{}°", (s.pitch * 10.0).round() / 10.0),
                        (None, None, Some(g)) => format!("{:.1} %", g * 100.0),
                        _ => "level".to_string(),
                    }
                }
                _ if arc.is_some() => format!("⌒ {millimetres}"),
                _ => millimetres.to_string(),
            };
            out.push(Draw::Dimension {
                id: d.id.clone(), ax: d.ax, ay: d.ay, bx: d.bx, by: d.by, px: p.x, py: p.y, qx: q.x, qy: q.y, millimetres,
                kind: if kind == "slope" { "spot".into() } else { kind.trim_end_matches("-h").trim_end_matches("-v").into() }, text,
                radius: d.offset, start: (d.by - d.ay).atan2(d.bx - d.ax), sweep: sweep.to_radians(),
            });
        }
        for t in self.texts.iter().filter(|t| here(&t.level_id)) {
            out.push(Draw::Text { id: t.id.clone(), x: t.x, y: t.y, text: t.text.clone(), size: t.size, leader: t.leader, bold: t.bold == Some(true), italic: t.italic == Some(true), font: t.font.clone().unwrap_or_default() });
        }
        for tag in self.tags.iter().filter(|t| here(&t.level_id)) {
            if let (Some(name), Some(at)) = (self.label(&tag.target), self.anchor(&tag.target)) {
                // A tag reads the element's name unless it is set to read something else about it.
                let label = match tag.show.as_deref() {
                    Some("type") => self.type_name(&tag.target).unwrap_or(name),
                    Some("material") => self.element_material(&tag.target).map_or(name, |m| m.name.clone()),
                    Some("area") => self.list(tag.target.kind).json(&tag.target.id).and_then(|j| serde_json::from_str::<AreaOf>(&j).ok()).map_or(name, |a| format!("{:.1} m²", polygon_area(&a.points))),
                    // A value of the project's own: a keynote, a mark, a fire rating.
                    Some(show) if show.starts_with("param:") => self
                        .values
                        .get(&tag.target.id)
                        .and_then(|v| v.get(&show[6..]))
                        .map(|v| match v {
                            serde_json::Value::String(s) => s.clone(),
                            serde_json::Value::Bool(b) => if *b { "Yes" } else { "No" }.to_string(),
                            other => other.to_string(),
                        })
                        .filter(|s| !s.is_empty())
                        .unwrap_or(name),
                    _ => name,
                };
                // Words of your own before and after what it reads.
                let label = format!("{}{label}{}", tag.prefix.as_deref().unwrap_or(""), tag.suffix.as_deref().unwrap_or(""));
                out.push(Draw::Tag { id: tag.id.clone(), x: tag.x, y: tag.y, label, tx: at.x, ty: at.y, shape: tag.shape.clone().unwrap_or_default() });
            }
        }
        out.extend(self.details.iter().filter(|d| here(&d.level_id) && d.shape != "mask").map(detail));
        out
    }

    /// The wall on a level whose body is nearest `p`, within its own half thickness or `reach`.
    pub fn wall_at(&self, level: &str, p: Point, reach: f64) -> Option<&Wall> {
        self.walls
            .iter()
            .filter(|w| w.level_id == level)
            .map(|w| {
                let (a, b) = body(w);
                // A curved wall is as far away as the nearest piece of its arc.
                let d = crate::geometry::wall_arc(w).map_or_else(|| to_segment(p, a, b), |arc| arc.windows(2).map(|s| to_segment(p, s[0], s[1])).fold(f64::MAX, f64::min));
                (w, d)
            })
            .filter(|(w, d)| *d < (w.thickness / 2.0).max(reach))
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(w, _)| w)
    }

    /// The wall a door or window of `width` dropped at `p` would sit in, and where along it.
    pub fn host(&self, level: &str, p: Point, width: f64, reach: f64) -> Option<Host> {
        let mut best: Option<(Host, f64)> = None;
        for w in self.walls.iter().filter(|w| w.level_id == level && w.length() >= 0.05) {
            // Along the wall as it runs: a curved wall is followed round its arc.
            let path = crate::geometry::wall_path(w);
            let (along, dist) = crate::geometry::path_project(&path, p);
            if dist < best.as_ref().map_or(reach, |(_, d)| *d) {
                let offset = clamp_offset(w, (along / 0.05).round() * 0.05, width);
                let (at, angle) = crate::geometry::path_at(&path, offset);
                best = Some((Host { wall_id: w.id.clone(), offset, x: at.x, y: at.y, angle, thickness: w.thickness }, dist));
            }
        }
        best.map(|(host, _)| host)
    }

    /// Whether a point is inside a floor, roof, ceiling or room.
    pub fn contains(&self, sel: &Sel, p: Point) -> bool {
        match sel.kind {
            Kind::Slab => crate::quick::find(&self.slabs, &sel.id).is_some_and(|s| in_polygon(p, &s.points)),
            Kind::Room => crate::quick::find(&self.rooms, &sel.id).is_some_and(|r| in_polygon(p, &r.points)),
            Kind::Extrusion => crate::quick::find(&self.extrusions, &sel.id).is_some_and(|e| in_polygon(p, &e.points)),
            Kind::Shaft => self.shafts.iter().find(|e| e.id == sel.id).is_some_and(|e| in_polygon(p, &e.points)),
            Kind::Topo => self.topos.iter().find(|e| e.id == sel.id).is_some_and(|e| on_topo(e, p)),
            Kind::Detail => self.details.iter().find(|e| e.id == sel.id).is_some_and(|e| !e.open() && in_polygon(p, &e.points)),
            _ => false,
        }
    }

    /// What a click at `p` on a level picks: annotations first, then small
    /// things, then lines, then areas. `near` is the pointer's slack in
    /// metres and `scale` the pixels to a metre (tags are sized on screen).
    /// Areas overlap, so with `cycle` a click on the `current` one picks the next under it.
    pub fn hit(&self, level: &str, p: Point, near: f64, scale: f64, current: Option<&str>, cycle: bool) -> Option<Sel> {
        let here = |id: &String| id == level;
        for tag in self.tags.iter().filter(|t| here(&t.level_id)) {
            let Some(label) = self.label(&tag.target) else { continue };
            let (w, h) = tag_size(&label);
            if (p.x - tag.x).abs() <= w / 2.0 / scale && (p.y - tag.y).abs() <= h / 2.0 / scale {
                return Some(Sel::new(Kind::Tag, &tag.id));
            }
        }
        for t in self.texts.iter().filter(|t| here(&t.level_id)) {
            let width = (t.text.chars().count() as f64 * t.size * 0.6).max(t.size);
            if p.x >= t.x - near && p.x <= t.x + width + near && p.y <= t.y + near && p.y >= t.y - t.size - near {
                return Some(Sel::new(Kind::Text, &t.id));
            }
        }
        for d in self.dimensions.iter().filter(|d| here(&d.level_id)) {
            let d = &self.dimension_now(d);
            let (a, b) = d.line();
            // An angle is picked by its arc; everything else by its line.
            let on_arc = d.kind.as_deref() == Some("angular") && (p.distance(Point::new(d.ax, d.ay)) - d.offset).abs() <= near * 1.5;
            if on_arc || (d.kind.as_deref() != Some("angular") && to_segment(p, a, b) <= near * 1.5) {
                return Some(Sel::new(Kind::Dimension, &d.id));
            }
        }
        for o in &self.openings {
            let Some(w) = self.walls.iter().find(|w| w.id == o.wall_id && here(&w.level_id)) else { continue };
            let (along, across) = crate::geometry::path_project(&crate::geometry::wall_path(w), p);
            if (along - o.offset).abs() <= o.width / 2.0 && across <= (w.thickness / 2.0).max(near) {
                return Some(Sel::new(Kind::Opening, &o.id));
            }
        }
        for c in self.components.iter().filter(|c| here(&c.level_id)) {
            // The point in the component's own frame, undoing its rotation.
            let turn = (-c.rotation).to_radians();
            let lx = (p.x - c.x) * turn.cos() - (p.y - c.y) * turn.sin();
            let ly = (p.x - c.x) * turn.sin() + (p.y - c.y) * turn.cos();
            if lx.abs() <= (c.width / 2.0).max(near) && ly.abs() <= (c.depth / 2.0).max(near) {
                return Some(Sel::new(Kind::Component, &c.id));
            }
        }
        for c in self.columns.iter().filter(|c| here(&c.level_id)) {
            if (p.x - c.x).abs() <= (c.width / 2.0).max(near) && (p.y - c.y).abs() <= (c.depth / 2.0).max(near) {
                return Some(Sel::new(Kind::Column, &c.id));
            }
        }
        if let Some(w) = self.wall_at(level, p, near) {
            return Some(Sel::new(Kind::Wall, &w.id));
        }
        for s in self.stairs.iter().filter(|s| here(&s.level_id)) {
            let on_tread = || self.level(level).is_some_and(|l| crate::geometry::stair_shape(s, l.height).0.iter().any(|b| in_polygon(p, &b.corners())));
            if to_segment(p, Point::new(s.ax, s.ay), Point::new(s.bx, s.by)) <= (s.width / 2.0).max(near) || on_tread() {
                return Some(Sel::new(Kind::Stair, &s.id));
            }
        }
        for d in self.details.iter().filter(|d| here(&d.level_id)) {
            // Drafting is picked by its lines; a region also by its inside, further down.
            let n = d.points.len();
            let segments = if d.open() { n - 1 } else { n };
            if (0..segments).any(|i| to_segment(p, d.points[i], d.points[(i + 1) % n]) <= near) {
                return Some(Sel::new(Kind::Detail, &d.id));
            }
        }
        for r in self.railings.iter().filter(|r| here(&r.level_id)) {
            if to_segment(p, Point::new(r.ax, r.ay), Point::new(r.bx, r.by)) <= near {
                return Some(Sel::new(Kind::Railing, &r.id));
            }
        }
        for r in self.ramps.iter().filter(|r| here(&r.level_id)) {
            if to_segment(p, Point::new(r.ax, r.ay), Point::new(r.bx, r.by)) <= (r.width / 2.0).max(near) {
                return Some(Sel::new(Kind::Ramp, &r.id));
            }
        }
        for m in self.members.iter().filter(|m| here(&m.level_id)) {
            if to_segment(p, Point::new(m.ax, m.ay), Point::new(m.bx, m.by)) <= (m.width / 2.0).max(near) {
                return Some(Sel::new(Kind::Member, &m.id));
            }
        }
        for g in &self.grids {
            if to_segment(p, Point::new(g.ax, g.ay), Point::new(g.bx, g.by)) <= near {
                return Some(Sel::new(Kind::Grid, &g.id));
            }
        }
        for s in &self.sections {
            if to_segment(p, Point::new(s.ax, s.ay), Point::new(s.bx, s.by)) <= near {
                return Some(Sel::new(Kind::Section, &s.id));
            }
        }
        for t in self.footings.iter().filter(|t| here(&t.level_id)) {
            if (p.x - t.x).abs() <= t.width / 2.0 && (p.y - t.y).abs() <= t.depth / 2.0 {
                return Some(Sel::new(Kind::Footing, &t.id));
            }
        }
        let mut under: Vec<Sel> = self.details.iter().filter(|e| here(&e.level_id) && !e.open() && in_polygon(p, &e.points)).map(|e| Sel::new(Kind::Detail, &e.id)).collect();
        under.extend(self.shafts.iter().filter(|e| here(&e.level_id) && in_polygon(p, &e.points)).map(|e| Sel::new(Kind::Shaft, &e.id)));
        under.extend(self.extrusions.iter().filter(|e| here(&e.level_id) && in_polygon(p, &e.points)).map(|e| Sel::new(Kind::Extrusion, &e.id)));
        under.extend(self.rooms.iter().filter(|r| here(&r.level_id) && in_polygon(p, &r.points)).map(|r| Sel::new(Kind::Room, &r.id)));
        under.extend(self.slabs.iter().filter(|s| here(&s.level_id) && in_polygon(p, &s.points)).map(|s| Sel::new(Kind::Slab, &s.id)));
        // The ground is under everything else.
        under.extend(self.topos.iter().filter(|t| here(&t.level_id) && on_topo(t, p)).map(|t| Sel::new(Kind::Topo, &t.id)));
        if under.is_empty() {
            return None;
        }
        let at = if cycle { current.and_then(|id| under.iter().position(|s| s.id == id)).map_or(0, |i| i + 1) } else { 0 };
        Some(under.swap_remove(at % under.len()))
    }

    /// Every element on a level, grid lines included.
    pub fn everything(&self, level: &str) -> Vec<Sel> {
        let kinds = [
            Kind::Wall, Kind::Slab, Kind::Column, Kind::Component, Kind::Stair, Kind::Room, Kind::Railing, Kind::Ramp,
            Kind::Dimension, Kind::Text, Kind::Tag, Kind::Member, Kind::Footing, Kind::Extrusion, Kind::Shaft, Kind::Detail, Kind::Topo,
        ];
        let mut out: Vec<Sel> = kinds.iter().flat_map(|&k| self.list(k).ids(Some(level)).into_iter().map(move |id| Sel::new(k, id))).collect();
        out.extend(
            self.openings
                .iter()
                .filter(|o| self.wall(&o.wall_id).is_some_and(|w| w.level_id == level))
                .map(|o| Sel::new(Kind::Opening, &o.id)),
        );
        out.extend(self.grids.iter().map(|g| Sel::new(Kind::Grid, &g.id)));
        out.extend(self.sections.iter().map(|s| Sel::new(Kind::Section, &s.id)));
        out
    }

    /// Everything on a level whose middle is inside a box.
    pub fn inside(&self, level: &str, min: Point, max: Point) -> Vec<Sel> {
        let within = |sel: &Sel| self.anchor(sel).is_some_and(|a| a.x >= min.x && a.x <= max.x && a.y >= min.y && a.y <= max.y);
        crate::quick::with(self, || self.everything(level).into_iter().filter(within).collect())
    }

    /// The plan extent of everything on a level, as (min, max). None when it is empty.
    pub fn bounds(&self, level: &str) -> Option<(Point, Point)> {
        crate::quick::with(self, || self.extent(level))
    }

    fn extent(&self, level: &str) -> Option<(Point, Point)> {
        let mut points: Vec<Point> = vec![];
        for sel in self.everything(level) {
            if self.handles(&sel).is_empty() {
                points.extend(self.anchor(&sel));
            } else {
                points.extend(self.handles(&sel).into_iter().map(|(_, p)| p));
            }
        }
        let first = *points.first()?;
        Some(points.iter().fold((first, first), |(min, max), p| {
            (Point::new(min.x.min(p.x), min.y.min(p.y)), Point::new(max.x.max(p.x), max.y.max(p.y)))
        }))
    }

    /// Which handle of an element, if any, is within `reach` of a point.
    pub fn handle_at(&self, sel: &Sel, p: Point, reach: f64) -> Option<Part> {
        self.handles(sel).into_iter().find(|(_, at)| at.distance(p) < reach).map(|(part, _)| part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_project;

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn hung_cupboards_do_not_hide_the_worktop_below() {
        let p = parse_project(
            r#"{"version":1,"name":"T","levels":[{"id":"g","name":"Ground","elevation":0,"height":3}],"components":[
            {"id":"base","levelId":"g","family":"k-fit-base","x":1,"y":1,"rotation":0,"width":2.4,"depth":0.62,"height":0.92,"hobAt":0.5},
            {"id":"wall","levelId":"g","family":"k-fit-wall","x":1,"y":1,"rotation":0,"width":2.4,"depth":0.35,"height":0.8},
            {"id":"lamp","levelId":"g","family":"k-fit-pendant","x":1,"y":1,"rotation":0,"width":1.2,"depth":0.04,"height":0.85}]}"#,
        )
        .unwrap();
        let order: Vec<String> = p.plan("g").into_iter().filter_map(|d| if let Draw::Component { id, .. } = d { Some(id) } else { None }).collect();
        assert_eq!(order, ["wall", "base", "lamp"]);
    }

    fn house() -> Project {
        parse_project(
            r#"{"version":1,"name":"T","levels":[{"id":"g","name":"Ground","elevation":0,"height":3},{"id":"f","name":"First","elevation":3,"height":3}],
            "walls":[{"id":"n","levelId":"g","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3,"type":"brick230","materialId":"brick"},
                     {"id":"e","levelId":"g","ax":4,"ay":0,"bx":4,"by":3,"thickness":0.2,"height":3,"location":1},
                     {"id":"up","levelId":"f","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3}],
            "openings":[{"id":"d","wallId":"n","kind":"door","offset":1,"width":0.9,"height":2.1,"sill":0}],
            "slabs":[{"id":"fl","levelId":"g","kind":"floor","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3},{"x":0,"y":3}],"thickness":0.15,"pitch":0},
                     {"id":"rf","levelId":"g","kind":"roof","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3},{"x":0,"y":3}],"thickness":0.2,"pitch":0}],
            "rooms":[{"id":"rm","levelId":"g","name":"Living","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3},{"x":0,"y":3}]}],
            "columns":[{"id":"c","levelId":"g","x":2,"y":1.5,"width":0.3,"depth":0.3,"height":3}],
            "dimensions":[{"id":"dm","levelId":"g","ax":0,"ay":0,"bx":4,"by":0,"offset":0.6}],
            "tags":[{"id":"tg","levelId":"g","target":{"kind":"opening","id":"d"},"x":1,"y":-1}],
            "grids":[{"id":"gr","label":"A","ax":-1,"ay":5,"bx":5,"by":5}]}"#,
        )
        .unwrap()
    }

    fn kinds(list: &[Draw]) -> Vec<&'static str> {
        list.iter()
            .map(|d| match d {
                Draw::Area { .. } => "area",
                Draw::WallBelow { .. } => "below",
                Draw::Wall { .. } => "wall",
                Draw::Opening { .. } => "opening",
                Draw::Column { .. } => "column",
                Draw::RoomLabel { .. } => "roomLabel",
                Draw::Grid { .. } => "grid",
                Draw::Dimension { .. } => "dimension",
                Draw::Tag { .. } => "tag",
                Draw::Fitting { .. } => "fitting",
                _ => "other",
            })
            .collect()
    }

    #[test]
    fn the_plan_lists_a_level_in_painting_order() {
        let p = house();
        let ground = p.plan("g");
        assert_eq!(
            kinds(&ground),
            ["area", "area", "wall", "wall", "opening", "column", "area", "roomLabel", "grid", "dimension", "tag"],
            "floor and room underneath, the roof's outline over the floor's contents, annotations on top"
        );
        // The upper level shows its own wall, the ground floor's walls faintly, and the grid line.
        assert_eq!(kinds(&p.plan("f")), ["below", "below", "wall", "grid"]);
        assert!(p.plan("nowhere").is_empty());
    }

    #[test]
    fn drawn_items_carry_what_the_canvas_needs() {
        let ground = house().plan("g");
        let wall = ground.iter().find(|d| matches!(d, Draw::Wall { id, .. } if id == "n")).unwrap();
        assert!(matches!(wall, Draw::Wall { pattern, .. } if pattern == "diagonal"), "painted brick is hatched");
        // The east wall's line is its exterior face, so its body runs half a thickness to the interior.
        let east = ground.iter().find(|d| matches!(d, Draw::Wall { id, .. } if id == "e")).unwrap();
        assert!(matches!(east, Draw::Wall { ax, bx, .. } if (*ax - 3.9).abs() < 1e-9 && (*bx - 3.9).abs() < 1e-9));
        let door = ground.iter().find(|d| matches!(d, Draw::Opening { .. })).unwrap();
        assert!(matches!(door, Draw::Opening { x, y, angle, thickness, .. } if *x == 1.0 && *y == 0.0 && *angle == 0.0 && *thickness == 0.2));
        let dim = ground.iter().find(|d| matches!(d, Draw::Dimension { .. })).unwrap();
        assert!(matches!(dim, Draw::Dimension { py, millimetres, .. } if *py == -0.6 && *millimetres == 4000.0));
        let tag = ground.iter().find(|d| matches!(d, Draw::Tag { .. })).unwrap();
        assert!(matches!(tag, Draw::Tag { label, tx, ty, .. } if label == "Door 1" && *tx == 1.0 && *ty == 0.0));
        let json = serde_json::to_string(&ground[2]).unwrap();
        assert!(json.starts_with(r#"{"t":"wall","id":"n","ax":0.0"#), "{json}");
    }

    #[test]
    fn a_click_picks_the_most_particular_thing_under_it() {
        let p = house();
        let hit = |x, y| p.hit("g", pt(x, y), 0.1, 60.0, None, false).map(|s| s.id);
        assert_eq!(hit(1.0, 0.0).as_deref(), Some("d"), "a door before its wall");
        assert_eq!(hit(3.0, 0.05).as_deref(), Some("n"));
        assert_eq!(hit(2.0, 1.5).as_deref(), Some("c"), "a column before the room it stands in");
        assert_eq!(hit(1.0, -1.0).as_deref(), Some("tg"), "a tag before everything");
        assert_eq!(hit(2.0, -0.6).as_deref(), Some("dm"), "a dimension is picked on its own line");
        assert_eq!(hit(1.0, 5.0).as_deref(), Some("gr"));
        assert_eq!(hit(1.0, 2.0).as_deref(), Some("rm"), "then the areas, room first");
        assert_eq!(hit(9.0, 9.0), None);
        assert_eq!(p.hit("f", pt(1.0, 2.0), 0.1, 60.0, None, false), None, "nothing of the ground floor on the first");
    }

    #[test]
    fn clicking_an_area_again_moves_on_to_the_one_beneath() {
        let p = house();
        let next = |current: &str| p.hit("g", pt(1.0, 2.0), 0.1, 60.0, Some(current), true).map(|s| s.id).unwrap();
        assert_eq!(next("rm"), "fl");
        assert_eq!(next("fl"), "rf");
        assert_eq!(next("rf"), "rm", "and round again");
        assert_eq!(next("something else"), "rm");
    }

    #[test]
    fn a_door_is_hosted_by_the_nearest_wall_and_kept_inside_it() {
        let p = house();
        let host = p.host("g", pt(3.99, -0.2), 0.9, 0.4).unwrap();
        assert_eq!(host.wall_id, "n");
        assert!((host.offset - 3.55).abs() < 1e-9, "clamped half a door from the end");
        assert_eq!((host.y, host.angle), (0.0, 0.0));
        assert!(p.host("g", pt(2.0, 1.5), 0.9, 0.4).is_none(), "too far from any wall");
    }

    #[test]
    fn bounds_and_boxes_work_from_the_elements_themselves() {
        let p = house();
        let (min, max) = p.bounds("g").unwrap();
        assert_eq!((min, max), (pt(-1.0, -1.0), pt(5.0, 5.0)), "out to the grid line and the tag");
        assert!(p.bounds("nowhere").is_some(), "grid lines are on every level");
        let ids: Vec<String> = p.inside("g", pt(1.5, 1.0), pt(2.5, 2.0)).into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["fl", "rf", "c", "rm"], "everything whose middle is in the box");
        assert!(p.contains(&Sel::new(Kind::Room, "rm"), pt(1.0, 1.0)) && !p.contains(&Sel::new(Kind::Room, "rm"), pt(9.0, 1.0)));
        assert_eq!(p.handle_at(&Sel::new(Kind::Wall, "n"), pt(3.95, 0.02), 0.1), Some(Part::B));
        assert_eq!(p.handle_at(&Sel::new(Kind::Slab, "fl"), pt(4.0, 3.0), 0.1), Some(Part::Corner(2)));
        assert_eq!(p.handle_at(&Sel::new(Kind::Column, "c"), pt(2.0, 1.5), 0.1), None);
    }

    #[test]
    fn dimensions_read_what_their_kind_measures() {
        let mut e = crate::Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let (a, b) = (Point::new(0.0, 0.0), Point::new(3.0, 4.0));
        e.add_dimension(&level, a, b);
        e.add_dimension_of(&level, "linear", a, b, None).unwrap();
        e.add_dimension_of(&level, "radial", a, b, None).unwrap();
        e.add_dimension_of(&level, "angular", a, Point::new(2.0, 0.0), Some(Point::new(0.0, 2.0))).unwrap();
        e.add_dimension_of(&level, "spot", Point::new(1.0, 1.0), Point::new(1.5, 0.5), None).unwrap();
        e.add_topo(&level, vec![Point::new(0.0, 0.0), Point::new(4.0, 0.0), Point::new(0.0, 4.0)], vec![0.5, 0.5, 0.5]).unwrap();
        let texts: Vec<String> = e.project.plan(&level).into_iter().filter_map(|d| if let Draw::Dimension { text, .. } = d { Some(text) } else { None }).collect();
        // Straight, the longer of across and down, the radius, the angle, and the ground's height.
        assert_eq!(texts, ["5000", "4000", "R 5000", "90°", "+500"]);
        e.add_dimension_of(&level, "diameter", a, b, None).unwrap();
        e.add_dimension_of(&level, "coord", Point::new(1.5, -2.0), Point::new(2.0, -2.5), None).unwrap();
        let wall = e.add_wall(&level, Point::new(0.0, 8.0), Point::new(4.0, 8.0), None);
        let tag = e.add_tag(&level, crate::model::Sel::new(crate::model::Kind::Wall, &wall), Point::new(1.0, 7.0));
        e.project.tags.iter_mut().find(|t| t.id == tag).unwrap().show = Some("type".into());
        let drawn = e.project.plan(&level);
        let texts: Vec<&str> = drawn.iter().filter_map(|d| if let Draw::Dimension { text, .. } = d { Some(text.as_str()) } else { None }).collect();
        assert_eq!(&texts[5..], ["⌀ 10000", "E 1500 N 2000"]);
        let label = drawn.iter().find_map(|d| if let Draw::Tag { label, .. } = d { Some(label.clone()) } else { None }).unwrap();
        assert_eq!(Some(label), e.project.type_name(&crate::model::Sel::new(crate::model::Kind::Wall, &wall)));
    }

    #[test]
    fn a_dimension_drawn_between_wall_ends_follows_the_walls() {
        let mut e = crate::Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let wall = e.add_wall(&level, Point::new(0.0, 0.0), Point::new(4.0, 0.0), None);
        e.add_dimension(&level, Point::new(0.0, 0.0), Point::new(4.0, 0.0));
        e.add_dimension(&level, Point::new(0.0, 1.0), Point::new(4.0, 1.0));
        let read = |e: &crate::Editor| -> Vec<f64> { e.project.plan(&level).into_iter().filter_map(|d| if let Draw::Dimension { millimetres, .. } = d { Some(millimetres) } else { None }).collect() };
        assert_eq!(read(&e), [4000.0, 4000.0]);
        // The wall is made longer: the dimension on its ends follows, the one beside it does not.
        e.project.walls.iter_mut().find(|w| w.id == wall).unwrap().bx = 6.0;
        assert_eq!(read(&e), [6000.0, 4000.0]);
        // Moved by hand, it lets go.
        let sel = crate::model::Sel::new(crate::model::Kind::Dimension, &e.project.dimensions[0].id.clone());
        e.rotate_by(&[sel], 90.0, None);
        assert!(e.project.dimensions[0].a_ref.is_none());
    }

    #[test]
    fn a_symbol_is_drawn_as_the_one_it_is() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "details":[{"id":"a","levelId":"l","shape":"symbol","style":"slope","points":[{"x":0,"y":0},{"x":4,"y":0}]},
            {"id":"b","levelId":"l","shape":"symbol","points":[{"x":0,"y":1},{"x":4,"y":1}]}]}"#,
        )
        .unwrap();
        let styles: Vec<String> = p.plan("l").into_iter().filter_map(|d| if let Draw::Detail { style, .. } = d { Some(style) } else { None }).collect();
        assert_eq!(styles, ["slope", "break"]);
    }

    #[test]
    fn a_tag_reads_a_project_parameter_as_a_keynote() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3}],
            "parameters":[{"id":"key","name":"Keynote","category":"all","kind":"text"}],
            "values":{"w":{"key":"04 21 00.A1"}},
            "tags":[{"id":"t1","levelId":"l","target":{"kind":"wall","id":"w"},"x":2,"y":1,"show":"param:key","shape":"hex"},
            {"id":"t2","levelId":"l","target":{"kind":"wall","id":"w"},"x":2,"y":2,"show":"param:none"}]}"#,
        )
        .unwrap();
        let tags: Vec<(String, String)> = p.plan("l").into_iter().filter_map(|d| if let Draw::Tag { label, shape, .. } = d { Some((label, shape)) } else { None }).collect();
        assert_eq!(tags, [("04 21 00.A1".to_string(), "hex".to_string()), ("Wall 1".to_string(), String::new())]);
    }

    #[test]
    fn a_spot_slope_reads_what_is_under_it_and_dimensions_tie_to_columns_and_grids() {
        let mut p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "ramps":[{"id":"r","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"width":1.2,"rise":0.5}],
            "slabs":[{"id":"s","levelId":"l","kind":"roof","points":[{"x":10,"y":0},{"x":16,"y":0},{"x":16,"y":4},{"x":10,"y":4}],"thickness":0.2,"pitch":30}],
            "topos":[{"id":"t","levelId":"l","points":[{"x":20,"y":0},{"x":30,"y":0},{"x":30,"y":10},{"x":20,"y":10}],"heights":[0,1,1,0]}],
            "columns":[{"id":"c","levelId":"l","x":2,"y":8,"width":0.3,"depth":0.3,"height":3}],
            "grids":[{"id":"g","label":"1","ax":7,"ay":8,"bx":7,"by":12}],
            "dimensions":[{"id":"d1","levelId":"l","ax":3,"ay":0,"bx":3,"by":-1,"offset":0,"kind":"slope"},
            {"id":"d2","levelId":"l","ax":12,"ay":2,"bx":12,"by":3,"offset":0,"kind":"slope"},
            {"id":"d3","levelId":"l","ax":25,"ay":5,"bx":25,"by":6,"offset":0,"kind":"slope"},
            {"id":"d4","levelId":"l","ax":40,"ay":5,"bx":40,"by":6,"offset":0,"kind":"slope"}]}"#,
        )
        .unwrap();
        let texts: Vec<String> = p.plan("l").into_iter().filter_map(|d| if let Draw::Dimension { text, kind, .. } = d { Some(format!("{kind} {text}")) } else { None }).collect();
        assert_eq!(texts, ["spot 1 : 12.0", "spot 30°", "spot 10.0 %", "spot level"]);
        // A dimension from the column's centre to the grid line's end follows both.
        let (a, b) = (p.wall_end_at("l", Point::new(2.0, 8.0)), p.wall_end_at("l", Point::new(7.0, 8.0)));
        assert_eq!((a.as_ref().map(|r| r.end.as_str()), b.as_ref().map(|r| r.id.as_str())), (Some("c"), Some("g")));
        p.dimensions.push(crate::model::Dimension { id: "x".into(), level_id: "l".into(), ax: 2.0, ay: 8.0, bx: 7.0, by: 8.0, offset: 1.0, kind: Some("linear-h".into()), a_ref: a, b_ref: b, sweep: None, locked: None });
        p.columns[0].x = 3.0;
        p.grids[0].ax = 9.0;
        let now = p.dimension_now(p.dimensions.last().unwrap());
        assert_eq!((now.ax, now.bx), (3.0, 9.0));
    }

    #[test]
    fn a_dimension_round_a_curved_wall_reads_its_arc_and_a_tag_takes_words_of_your_own() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3,"bulge":2}],
            "dimensions":[{"id":"d","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"offset":1,"aRef":{"id":"w","end":"a"},"bRef":{"id":"w","end":"b"}}],
            "tags":[{"id":"t","levelId":"l","target":{"kind":"wall","id":"w"},"x":2,"y":3,"prefix":"FR ","suffix":" min"}]}"#,
        )
        .unwrap();
        let drawn = p.plan("l");
        // Half a circle of radius 2: about 6283 mm, read round the arc and not across it.
        let text = drawn.iter().find_map(|d| if let Draw::Dimension { text, millimetres, .. } = d { Some((text.clone(), *millimetres)) } else { None }).unwrap();
        assert!(text.0.starts_with('⌒') && (text.1 - 6283.0).abs() < 25.0, "{text:?}");
        let label = drawn.iter().find_map(|d| if let Draw::Tag { label, .. } = d { Some(label.clone()) } else { None }).unwrap();
        assert_eq!(label, "FR Wall 1 min");
    }
}
