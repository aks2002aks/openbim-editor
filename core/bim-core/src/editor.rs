//! The editor: a project with its history, clipboard and the drag in
//! progress. Every change to a project goes through a command here, and each
//! command is one step of undo.

use crate::model::*;
use crate::parse::new_project;

const GRID: f64 = 0.1;
const HISTORY: usize = 200;

/// Which part of an element a drag has hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    /// A line's start.
    A,
    /// A line's end.
    B,
    /// The whole element.
    Body,
    /// A boundary's corner, by index.
    Corner(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    A,
    B,
}

/// The end of another wall that sat on a dragged wall end, and so follows it.
struct Link {
    wall_id: String,
    end: End,
    follows: End,
}

struct Drag {
    sel: Sel,
    part: Part,
    from: Point,
    level: String,
    /// The project as it was when the drag began; every move is worked out from it.
    base: Project,
    links: Vec<Link>,
    /// Several selected elements moving together.
    group: Vec<Sel>,
    moved: bool,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct Clip {
    kind: Kind,
    id: String,
    json: String,
    openings: Vec<Opening>,
}

pub struct Editor {
    /// How each level with rooms was when their boundaries were last found (`Project::room_marks`).
    rooms_seen: std::collections::BTreeMap<String, u64>,
    pub project: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    /// While a batch is open, every command in it is part of one undo step.
    batching: bool,
    /// Makes this session's ids different from every other session's.
    session: String,
    counter: u64,
    clipboard: Vec<Clip>,
    clipboard_level: String,
    pastes: u32,
    drag: Option<Drag>,
    /// The project as the server last had it, while it is being worked on together with others.
    shared: Option<Project>,
}

/// Keep an opening inside its wall.
pub fn clamp_offset(wall: &Wall, offset: f64, width: f64) -> f64 {
    // Along the wall as it runs: round its arc, if it is curved.
    let length = crate::geometry::path_length(&crate::geometry::wall_path(wall));
    if width >= length {
        return length / 2.0;
    }
    offset.clamp(width / 2.0, length - width / 2.0)
}

fn round_to(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

impl Project {
    /// Snap a point: to a wall end on the level if one is within `reach`, else
    /// to the grid. With `from` and not `free`, the line from `from` is locked
    /// to 45° steps. Walls in `skip` are ignored, so a dragged wall does not snap to itself.
    pub fn snap(&self, level: &str, p: Point, free: bool, from: Option<Point>, skip: &[String], reach: f64) -> Point {
        for w in self.walls.iter().filter(|w| w.level_id == level && !skip.contains(&w.id)) {
            for end in [w.a(), w.b()] {
                if p.distance(end) < reach {
                    return end;
                }
            }
        }
        // Then to the reference planes of the level and to the grid lines: onto the line, or where two cross.
        let lines: Vec<(Point, Point)> = self
            .details
            .iter()
            .filter(|d| d.shape == "refplane" && d.level_id == level)
            .flat_map(|d| d.points.windows(2).map(|s| (s[0], s[1])).collect::<Vec<_>>())
            .chain(self.grids.iter().map(|g| (Point::new(g.ax, g.ay), Point::new(g.bx, g.by))))
            .filter(|(a, b)| a.distance(*b) > 1e-6)
            .collect();
        // Each line near the point: how far off it is, where along it the point falls, and the line.
        let mut near: Vec<(f64, f64, Point, (f64, f64))> = lines
            .iter()
            .map(|(a, b)| {
                let len = a.distance(*b);
                let d = ((b.x - a.x) / len, (b.y - a.y) / len);
                let along = (p.x - a.x) * d.0 + (p.y - a.y) * d.1;
                let off = ((p.x - a.x) * d.1 - (p.y - a.y) * d.0).abs();
                (off, along, *a, d)
            })
            .filter(|(off, _, _, _)| *off < reach)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, along, a, d)) = near.first().copied() {
            // Where it crosses another line that is also near, if any; otherwise the nearest place on it, on the grid along it.
            let crossing = near.iter().skip(1).find_map(|(_, _, b, e)| {
                let cross = d.0 * e.1 - d.1 * e.0;
                if cross.abs() < 0.05 {
                    return None;
                }
                let t = ((b.x - a.x) * e.1 - (b.y - a.y) * e.0) / cross;
                Some(Point::new(round_to(a.x + d.0 * t, 1e-6), round_to(a.y + d.1 * t, 1e-6)))
            });
            let t = round_to(along, GRID);
            return crossing.unwrap_or_else(|| Point::new(round_to(a.x + d.0 * t, 1e-6), round_to(a.y + d.1 * t, 1e-6)));
        }
        match from {
            Some(from) if !free => {
                let (dx, dy) = (p.x - from.x, p.y - from.y);
                let step = std::f64::consts::FRAC_PI_4;
                let angle = (dy.atan2(dx) / step).round() * step;
                let len = round_to(dx.hypot(dy), GRID);
                // To the micrometre, so that a level line ends exactly level.
                Point::new(round_to(from.x + angle.cos() * len, 1e-6), round_to(from.y + angle.sin() * len, 1e-6))
            }
            _ => Point::new(round_to(p.x, GRID), round_to(p.y, GRID)),
        }
    }

    fn clamp_openings_of(&mut self, wall_id: &str) {
        let Some(wall) = self.wall(wall_id).cloned() else { return };
        for o in self.openings.iter_mut().filter(|o| o.wall_id == wall_id) {
            o.offset = clamp_offset(&wall, o.offset, o.width);
        }
    }

    /// The two ends of a line element.
    fn ends(&self, sel: &Sel) -> Option<(Point, Point)> {
        let pair = |ax, ay, bx, by| Some((Point::new(ax, ay), Point::new(bx, by)));
        match sel.kind {
            Kind::Wall => self.walls.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            Kind::Stair => self.stairs.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            Kind::Grid => self.grids.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            Kind::Dimension => self.dimensions.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            Kind::Railing => self.railings.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            Kind::Ramp => self.ramps.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            Kind::Member => self.members.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            Kind::Section => self.sections.iter().find(|x| x.id == sel.id).and_then(|x| pair(x.ax, x.ay, x.bx, x.by)),
            _ => None,
        }
    }

    /// Put a line element's two ends where they are told to be.
    fn set_ends(&mut self, sel: &Sel, a: Point, b: Point) {
        // `transform` maps the start and then the end, in that order.
        let calls = std::cell::Cell::new(0);
        self.list_mut(sel.kind).transform(
            &sel.id,
            &|_| {
                calls.set(calls.get() + 1);
                if calls.get() == 1 { a } else { b }
            },
            false,
        );
    }

    /// A boundary's corners.
    fn corners(&self, sel: &Sel) -> Option<&Vec<Point>> {
        match sel.kind {
            Kind::Slab => self.slabs.iter().find(|x| x.id == sel.id).map(|x| &x.points),
            Kind::Room => self.rooms.iter().find(|x| x.id == sel.id).map(|x| &x.points),
            Kind::Extrusion => self.extrusions.iter().find(|x| x.id == sel.id).map(|x| &x.points),
            Kind::Shaft => self.shafts.iter().find(|x| x.id == sel.id).map(|x| &x.points),
            Kind::Detail => self.details.iter().find(|x| x.id == sel.id).map(|x| &x.points),
            Kind::Topo => self.topos.iter().find(|x| x.id == sel.id).map(|x| &x.points),
            _ => None,
        }
    }

    fn corners_mut(&mut self, sel: &Sel) -> Option<&mut Vec<Point>> {
        match sel.kind {
            Kind::Slab => self.slabs.iter_mut().find(|x| x.id == sel.id).map(|x| &mut x.points),
            Kind::Room => self.rooms.iter_mut().find(|x| x.id == sel.id).map(|x| &mut x.points),
            Kind::Extrusion => self.extrusions.iter_mut().find(|x| x.id == sel.id).map(|x| &mut x.points),
            Kind::Shaft => self.shafts.iter_mut().find(|x| x.id == sel.id).map(|x| &mut x.points),
            Kind::Detail => self.details.iter_mut().find(|x| x.id == sel.id).map(|x| &mut x.points),
            Kind::Topo => self.topos.iter_mut().find(|x| x.id == sel.id).map(|x| &mut x.points),
            _ => None,
        }
    }

    /// The points an element can be stretched by: a line's ends or a boundary's corners.
    pub fn handles(&self, sel: &Sel) -> Vec<(Part, Point)> {
        if let Some(points) = self.corners(sel) {
            return points.iter().enumerate().map(|(i, p)| (Part::Corner(i), *p)).collect();
        }
        match self.ends(sel) {
            Some((a, b)) => vec![(Part::A, a), (Part::B, b)],
            None => vec![],
        }
    }

    /// Give every wall tied to a level the height that reaches it.
    pub fn sync_wall_heights(&mut self) {
        let elevation = |id: &str| self.levels.iter().find(|l| l.id == id).map(|l| l.elevation);
        let heights: Vec<Option<f64>> = self
            .walls
            .iter()
            .map(|w| {
                let top = elevation(w.top_level.as_deref()?)? + w.top_offset.unwrap_or(0.0);
                let base = elevation(&w.level_id)? + w.base_offset.unwrap_or(0.0);
                Some((top - base).max(0.1))
            })
            .collect();
        for (w, height) in self.walls.iter_mut().zip(heights) {
            if let Some(height) = height {
                w.height = height;
            }
        }
    }

    /// Give every wall and floor of a type the thickness of its layers.
    fn sync_type_thickness(&mut self, type_id: &str) {
        let Some(ty) = self.types.iter().find(|t| t.id == type_id).cloned() else { return };
        let thickness = ty.thickness();
        if ty.kind == "wall" {
            let first = self.types.iter().find(|t| t.kind == "wall").map(|t| t.id.clone());
            let ids: Vec<String> = self
                .walls
                .iter_mut()
                .filter(|w| w.type_id.as_ref().or(first.as_ref()).is_some_and(|id| id == type_id))
                .map(|w| {
                    w.thickness = thickness;
                    w.id.clone()
                })
                .collect();
            ids.iter().for_each(|id| self.clamp_openings_of(id));
        } else {
            for s in self.slabs.iter_mut().filter(|s| s.kind == "floor" && s.type_id.as_deref() == Some(type_id)) {
                s.thickness = thickness;
            }
        }
    }
}

impl Editor {
    /// A new editor on an empty project. `session` should differ between sessions.
    pub fn new(session: &str) -> Self {
        let mut editor = Editor {
            rooms_seen: Default::default(),
            project: new_project("level"),
            undo: vec![],
            redo: vec![],
            batching: false,
            session: session.to_string(),
            counter: 0,
            clipboard: vec![],
            clipboard_level: String::new(),
            pastes: 0,
            drag: None,
            shared: None,
        };
        editor.reset();
        editor
    }

    fn new_id(&mut self, word: &str) -> String {
        self.counter += 1;
        format!("{word}-{}-{:x}", self.session, self.counter)
    }

    /// Start over with an empty project. Clears the history.
    pub fn reset(&mut self) {
        let level = self.new_id("level");
        self.load(new_project(&level));
    }

    /// Replace the whole project. Clears the history.
    pub fn load(&mut self, project: Project) {
        self.project = project;
        // A saved project's rooms were found when it was last changed.
        self.rooms_seen = self.project.room_marks();
        self.undo.clear();
        self.redo.clear();
        self.drag = None;
        self.shared = None;
    }

    // ---- working together ---------------------------------------------

    /// Take in what somebody else changed. It goes into every step of the history too, so that undo takes back
    /// only what was done here and never their work.
    pub fn apply_remote(&mut self, patch: &crate::patch::Patch) -> Result<(), String> {
        let mut copies: Vec<&mut Project> = std::iter::once(&mut self.project).chain(self.undo.iter_mut()).chain(self.redo.iter_mut()).collect();
        crate::patch::apply_all(&mut copies, patch)?;
        copies.into_iter().for_each(crate::patch::tidy);
        Ok(())
    }

    /// Take the project as it stands as what the server has.
    pub fn share(&mut self) {
        self.shared = Some(self.project.clone());
    }

    /// Stop measuring against the server's copy.
    pub fn unshare(&mut self) {
        self.shared = None;
    }

    /// What was changed here and is not at the server yet. None when nothing was, or nothing is shared.
    pub fn local_changes(&self) -> Option<crate::patch::Patch> {
        let patch = crate::patch::diff(self.shared.as_ref()?, &self.project);
        (!patch.is_empty()).then_some(patch)
    }

    /// A change the server has accepted. One made here is on screen already; anybody else's is taken in.
    /// Returns whether what is on screen has to be drawn again.
    pub fn accept(&mut self, patch: &crate::patch::Patch, own: bool) -> Result<bool, String> {
        if let Some(shared) = self.shared.as_mut() {
            crate::patch::apply_all(&mut [shared], patch)?;
        }
        if !own {
            self.apply_remote(patch)?;
        }
        // With nothing left to send, take the server's own order of things too: elements are named by their
        // place in the list, and "Wall 3" has to be the same wall in every window.
        let settled = self.local_changes().is_none() && self.shared.as_ref().is_some_and(|s| *s != self.project);
        if settled {
            self.project = self.shared.clone().unwrap_or_else(|| self.project.clone());
        }
        Ok(!own || settled)
    }

    /// The server's whole copy, after a pause in the connection: what others did meanwhile is taken in, and
    /// what was done here since stays, to be sent.
    pub fn catch_up(&mut self, server: Project) -> Result<(), String> {
        let missed = crate::patch::diff(self.shared.as_ref().unwrap_or(&self.project), &server);
        self.apply_remote(&missed)?;
        self.shared = Some(server);
        if self.local_changes().is_none() {
            self.project = self.shared.clone().unwrap_or_else(|| self.project.clone());
        }
        Ok(())
    }

    /// Go back to what the server has: a change made here was refused.
    pub fn give_way(&mut self) -> Result<(), String> {
        let Some(shared) = self.shared.clone() else { return Ok(()) };
        let back = crate::patch::diff(&self.project, &shared);
        self.apply_remote(&back)?;
        self.project = shared;
        self.drop_empty_steps();
        Ok(())
    }

    /// Forget the last steps of undo that would change nothing, as after a change that was put back.
    pub fn drop_empty_steps(&mut self) {
        while self.undo.last().is_some_and(|before| crate::patch::diff(before, &self.project).is_empty()) {
            self.undo.pop();
        }
    }

    /// How many steps undo can take back.
    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    // ---- history ------------------------------------------------------

    /// Remember the project as it is, so the change about to be made can be undone.
    fn checkpoint(&mut self) {
        if self.batching {
            return; // the batch's own checkpoint covers it
        }
        self.undo.push(self.project.clone());
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Forget the last checkpoint: the command it was for changed nothing.
    fn discard(&mut self) {
        if self.batching {
            return; // the checkpoint belongs to the whole batch
        }
        if let Some(before) = self.undo.pop() {
            self.project = before;
        }
    }

    pub fn undo(&mut self) -> bool {
        // A step whose work others have since taken further has nothing left to take back.
        self.drop_empty_steps();
        match self.undo.pop() {
            Some(before) => {
                self.redo.push(std::mem::replace(&mut self.project, before));
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(after) => {
                self.undo.push(std::mem::replace(&mut self.project, after));
                true
            }
            None => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    // ---- adding -------------------------------------------------------

    fn level_height(&self, level: &str) -> f64 {
        self.project.level(level).map_or(3.0, |l| l.height)
    }

    pub fn add_wall(&mut self, level: &str, a: Point, b: Point, type_id: Option<&str>) -> String {
        let id = self.new_id("wall");
        let ty = self.project.assembly("wall", type_id).cloned();
        let height = self.level_height(level);
        self.checkpoint();
        self.project.walls.push(Wall {
            id: id.clone(),
            level_id: level.into(),
            ax: a.x,
            ay: a.y,
            bx: b.x,
            by: b.y,
            thickness: ty.as_ref().map_or(0.23, AssemblyType::thickness),
            height,
            type_id: ty.map(|t| t.id),
            material_id: None,
            location: None, core: None,
            base_offset: None,
            structural: None,
            top_level: None,
            top_offset: None,
            slant: None,
            attach: None,
            unjoined: None,
            bulge: None,
            taper: None,
            profile: None,
            curtain: None,
        });
        id
    }

    /// Place a door or window in a wall, centred `offset` metres from its start.
    pub fn add_opening(&mut self, wall_id: &str, kind: &str, offset: f64, type_id: Option<&str>) -> Option<String> {
        let wall = self.project.wall(wall_id)?.clone();
        let ty = self.project.opening_type(kind, type_id)?.clone();
        let id = self.new_id(kind);
        self.checkpoint();
        self.project.openings.push(Opening {
            id: id.clone(),
            wall_id: wall_id.into(),
            kind: kind.into(),
            offset: clamp_offset(&wall, offset, ty.width),
            width: ty.width,
            height: f64::min(ty.height, (wall.height - ty.sill).max(0.1)),
            sill: ty.sill,
            type_id: Some(ty.id),
            hinge: None,
            flipped: None,
        });
        Some(id)
    }

    /// Add a floor, roof or ceiling with this boundary. A floor takes `floor_type`, or the first floor type.
    pub fn add_slab(&mut self, level: &str, kind: &str, points: Vec<Point>, floor_type: Option<&str>) -> String {
        let id = self.new_id(kind);
        let ty = if kind == "floor" { self.project.assembly("floor", floor_type).cloned() } else { None };
        let height = (kind == "ceiling").then(|| (self.level_height(level) - 0.3).max(2.0));
        self.checkpoint();
        self.project.slabs.push(Slab {
            id: id.clone(),
            level_id: level.into(),
            kind: kind.into(),
            points,
            thickness: match (&ty, kind) {
                (Some(t), _) => t.thickness(),
                (None, "floor") => 0.15,
                (None, "roof") => 0.2,
                (None, "pad") => 0.3,
                _ => 0.02,
            },
            pitch: 0.0,
            overhang: None,
            profile: None,
            fascia: None,
            gutter: None, soffit: None, structural: None, gables: vec![],
            shape: None,
            height,
            type_id: ty.map(|t| t.id),
            material_id: None,
        });
        id
    }

    pub fn add_column(&mut self, level: &str, at: Point) -> String {
        let id = self.new_id("column");
        let height = self.level_height(level);
        self.checkpoint();
        self.project.columns.push(Column { id: id.clone(), level_id: level.into(), x: at.x, y: at.y, width: 0.3, depth: 0.3, height, rotation: 0.0, material_id: None });
        id
    }

    pub fn add_stair(&mut self, level: &str, a: Point, b: Point) -> String {
        let id = self.new_id("stair");
        self.checkpoint();
        self.project.stairs.push(Stair { id: id.clone(), level_id: level.into(), ax: a.x, ay: a.y, bx: b.x, by: b.y, width: 1.0, kind: None, railing_type: None, baluster: None, shape: None, path: None, turn: None, railings: None, material_id: None });
        id
    }

    pub fn add_room(&mut self, level: &str, points: Vec<Point>) -> String {
        let id = self.new_id("room");
        let name = format!("Room {}", self.project.rooms.len() + 1);
        self.checkpoint();
        self.project.rooms.push(Room { id: id.clone(), level_id: level.into(), name, points, seed: None, department: None, area: None });
        id
    }

    /// Add the room around a point: the loop of walls and separation lines that encloses it.
    pub fn add_room_at(&mut self, level: &str, p: Point) -> Result<String, String> {
        let points = self.project.room_boundary_at(level, p).ok_or("That point is not enclosed: the walls around it do not close. Close the gap, or draw a room separation line across it.")?;
        let id = self.add_room(level, points);
        // It remembers where it was placed, so that it can follow its walls.
        if let Some(room) = self.project.rooms.iter_mut().find(|r| r.id == id) {
            room.seed = Some(p);
        }
        Ok(id)
    }

    /// Replace the keynote table: a map of key to what it says.
    pub fn put_keynotes(&mut self, json: &str) -> Result<(), String> {
        let table: std::collections::BTreeMap<String, String> = serde_json::from_str(json).map_err(|e| format!("That keynote table is not valid: {e}"))?;
        self.checkpoint();
        self.project.keynotes = table.into_iter().map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|(k, v)| !k.is_empty() && !v.is_empty()).collect();
        Ok(())
    }

    /// Set a schedule's own columns: a list of headings with formulas. A formula is checked against the
    /// schedule's columns, so that a name it does not have is said at once.
    pub fn put_schedule_columns(&mut self, schedule: &str, json: &str) -> Result<(), String> {
        let columns: Vec<crate::model::OwnColumn> = serde_json::from_str(json).map_err(|e| format!("Those columns are not valid: {e}"))?;
        let mut trial = self.project.clone();
        trial.schedule_columns.remove(schedule);
        let built = crate::schedule::build_schedule(&trial, schedule);
        let mut names: Vec<String> = built.columns.iter().map(|c| crate::schedule::formula_name(c)).collect();
        for c in &columns {
            if c.name.trim().is_empty() || built.columns.iter().any(|n| n == c.name.trim()) {
                return Err(format!("\"{}\" cannot be a column's heading: it needs a name the schedule does not already use.", c.name));
            }
            // Every name must be one of the columns before it; the numbers do not matter for the check.
            crate::expr::eval(&c.formula, &|n| names.iter().any(|x| x == n).then_some(1.0)).map_err(|e| e.replace("this family's parameters", "this schedule's columns"))?;
            names.push(crate::schedule::formula_name(&c.name));
        }
        self.checkpoint();
        if columns.is_empty() {
            self.project.schedule_columns.remove(schedule);
        } else {
            self.project.schedule_columns.insert(schedule.to_string(), columns.into_iter().map(|c| crate::model::OwnColumn { name: c.name.trim().to_string(), formula: c.formula.trim().to_string() }).collect());
        }
        Ok(())
    }

    /// Set what the sheets' title block says: a map of field to text. Empty fields are dropped.
    pub fn put_title_block(&mut self, json: &str) -> Result<(), String> {
        let fields: std::collections::BTreeMap<String, String> = serde_json::from_str(json).map_err(|e| format!("That title block is not valid: {e}"))?;
        self.checkpoint();
        self.project.title_block = fields.into_iter().map(|(k, v)| (k, v.trim().chars().take(120).collect::<String>())).filter(|(k, v)| !v.is_empty() && k.len() <= 40).collect();
        Ok(())
    }

    /// Make a symbol of the project's own from the detail lines selected: their lines, turned and scaled so
    /// that the run from the leftmost point to the rightmost is the symbol's length. Returns its id.
    pub fn make_symbol(&mut self, sels: &[Sel], name: &str) -> Result<String, String> {
        let mut lines: Vec<(Point, Point)> = vec![];
        for d in self.project.details.iter().filter(|d| sels.iter().any(|s| s.kind == Kind::Detail && s.id == d.id)) {
            let closed = !d.open() && d.points.len() > 2;
            lines.extend(d.points.windows(2).map(|w| (w[0], w[1])));
            if closed {
                lines.push((d.points[d.points.len() - 1], d.points[0]));
            }
        }
        if lines.is_empty() {
            return Err("Select the detail lines or regions that make up the symbol.".into());
        }
        let all = || lines.iter().flat_map(|(a, b)| [*a, *b]);
        let (x0, x1) = all().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
        let (y0, y1) = all().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
        let length = (x1 - x0).max(1e-6);
        // Its foot is the middle of its left side; across it, the plan's down is the symbol's right-hand side.
        let mid = (y0 + y1) / 2.0;
        let flat: Vec<f64> = lines.iter().flat_map(|(a, b)| [(a.x - x0) / length, (a.y - mid) / length, (b.x - x0) / length, (b.y - mid) / length]).collect();
        let id = self.new_id("symbol");
        self.checkpoint();
        let name = if name.trim().is_empty() { format!("Symbol {}", self.project.symbols.len() + 1) } else { name.trim().to_string() };
        self.project.symbols.push(crate::model::OwnSymbol { id: id.clone(), name, lines: flat });
        Ok(id)
    }

    /// Remove a symbol of the project's own. Symbols placed with it go back to a break line.
    pub fn delete_symbol(&mut self, id: &str) {
        self.checkpoint();
        self.project.symbols.retain(|s| s.id != id);
        let own = format!("own:{id}");
        for d in self.project.details.iter_mut().filter(|d| d.style.as_deref() == Some(own.as_str())) {
            d.style = None;
        }
    }

    /// Replace the plan views kept under a name. One of a level that is not there is dropped.
    pub fn put_plan_views(&mut self, json: &str) -> Result<(), String> {
        let mut views: Vec<crate::model::PlanView> = serde_json::from_str(json).map_err(|e| format!("Those views are not valid: {e}"))?;
        if views.iter().any(|v| v.name.trim().is_empty()) {
            return Err("A view needs a name.".into());
        }
        views.retain(|v| self.project.level(&v.level_id).is_some());
        self.checkpoint();
        self.project.plan_views = views;
        Ok(())
    }

    /// Make a group of these elements: two or more. One already in a group leaves it for this one.
    /// Returns the group's id.
    pub fn group(&mut self, sels: &[Sel], name: &str) -> Result<String, String> {
        let members: Vec<String> = sels.iter().filter(|s| self.project.has(s)).map(|s| s.id.clone()).collect();
        if members.len() < 2 {
            return Err("Select two or more elements to group.".into());
        }
        let id = self.new_id("group");
        self.checkpoint();
        for group in self.project.groups.iter_mut() {
            group.members.retain(|m| !members.contains(m));
        }
        self.project.groups.retain(|g| g.members.len() >= 2);
        let name = if name.trim().is_empty() { format!("Group {}", self.project.groups.len() + 1) } else { name.trim().to_string() };
        self.project.groups.push(crate::model::Group { id: id.clone(), name, members });
        Ok(id)
    }

    /// Break up every group any of these elements is in. Returns how many were broken up.
    pub fn ungroup(&mut self, sels: &[Sel]) -> usize {
        let before = self.project.groups.len();
        self.checkpoint();
        self.project.groups.retain(|g| !g.members.iter().any(|m| sels.iter().any(|s| &s.id == m)));
        let broken = before - self.project.groups.len();
        if broken == 0 {
            self.discard();
        }
        broken
    }

    /// Begin a batch: every command until `end_batch` is one undo step, as a script's or a graph's run is.
    pub fn begin_batch(&mut self) {
        if !self.batching {
            self.checkpoint();
            self.batching = true;
        }
    }

    /// End the batch. If nothing changed in it, it leaves no undo step.
    pub fn end_batch(&mut self) {
        if self.batching {
            self.batching = false;
            if self.undo.last() == Some(&self.project) {
                self.undo.pop();
            }
        }
    }

    /// Keep these walls equally spaced from now on: three or more that run the same way. The outer two stay
    /// where they are and are moved freely; those between are spread evenly whenever any of them moves.
    pub fn set_equal_spacing(&mut self, sels: &[Sel]) -> Result<(), String> {
        let walls: Vec<&crate::model::Wall> = sels.iter().filter(|s| s.kind == Kind::Wall).filter_map(|s| self.project.wall(&s.id)).collect();
        if walls.len() < 3 {
            return Err("Select three or more walls that run the same way.".into());
        }
        let way = |w: &crate::model::Wall| {
            let l = w.length().max(1e-9);
            ((w.bx - w.ax) / l, (w.by - w.ay) / l)
        };
        let first = way(walls[0]);
        if walls.iter().any(|w| w.level_id != walls[0].level_id || (first.0 * way(w).1 - first.1 * way(w).0).abs() > 0.1) {
            return Err("Those walls do not all run the same way on one level.".into());
        }
        let ids: Vec<String> = walls.iter().map(|w| w.id.clone()).collect();
        self.checkpoint();
        // A wall is in one set at a time.
        for set in self.project.equal_spacing.iter_mut() {
            set.retain(|id| !ids.contains(id));
        }
        self.project.equal_spacing.retain(|set| set.len() >= 3);
        self.project.equal_spacing.push(ids);
        self.solve_constraints();
        Ok(())
    }

    /// Keep walls on a grid line from now on, or with None let them go. A wall must run the way the line does.
    pub fn set_aligned(&mut self, sels: &[Sel], grid: Option<&str>) -> Result<(), String> {
        let walls: Vec<String> = sels.iter().filter(|s| s.kind == Kind::Wall && self.project.wall(&s.id).is_some()).map(|s| s.id.clone()).collect();
        if walls.is_empty() {
            return Err("Select a wall first.".into());
        }
        if let Some(id) = grid {
            let Some((ga, gb)) = self.project.guide(id) else { return Err("That grid line or reference plane is no longer in the project.".into()) };
            let gl = ga.distance(gb).max(1e-9);
            for w in walls.iter().filter_map(|id| self.project.wall(id)) {
                let cross = ((w.bx - w.ax) * (gb.y - ga.y) - (w.by - w.ay) * (gb.x - ga.x)) / (w.length().max(1e-9) * gl);
                if cross.abs() > 0.1 {
                    return Err("That wall does not run the way the grid line does.".into());
                }
            }
        }
        self.checkpoint();
        for id in walls {
            match grid {
                Some(g) => self.project.aligned_to.insert(id, g.to_string()),
                None => self.project.aligned_to.remove(&id),
            };
        }
        self.solve_constraints();
        Ok(())
    }

    /// Release the equal spacing any of these walls is held in.
    pub fn clear_equal_spacing(&mut self, sels: &[Sel]) {
        self.checkpoint();
        self.project.equal_spacing.retain(|set| !set.iter().any(|id| sels.iter().any(|s| &s.id == id)));
    }

    /// Keep every locked dimension at its length. A locked dimension whose points are tied to wall ends holds
    /// the distance between them: when it is off, the wall at its second point is moved to put it right (the
    /// first, if only that one is tied). A wall moved across its own line is moved whole; along it, its end is
    /// stretched. Wall ends that met the moved ones go with them. Returns how many dimensions were put right.
    /// It is part of whatever change came before it: it makes no undo step of its own.
    pub fn solve_constraints(&mut self) -> usize {
        let mut put_right = 0;
        // A change to satisfy one can put another off: go round until all hold, or it is clear they cannot.
        for _ in 0..8 {
            let mut moved = false;
            for i in 0..self.project.dimensions.len() {
                let d = self.project.dimension_now(&self.project.dimensions[i]);
                let Some(want) = d.locked.filter(|l| *l > 0.001) else { continue };
                if matches!(d.kind.as_deref(), Some("radial" | "diameter" | "angular" | "spot" | "coord" | "slope")) {
                    continue;
                }
                // Which point is moved, and which way away from the other is "longer".
                let (tied, from, to) = match (&d.b_ref, &d.a_ref) {
                    (Some(r), _) => (r.clone(), Point::new(d.ax, d.ay), Point::new(d.bx, d.by)),
                    (None, Some(r)) => (r.clone(), Point::new(d.bx, d.by), Point::new(d.ax, d.ay)),
                    (None, None) => continue,
                };
                let (dx, dy) = match d.kind.as_deref() {
                    Some("linear-h") => (to.x - from.x, 0.0),
                    Some("linear-v") => (0.0, to.y - from.y),
                    _ => (to.x - from.x, to.y - from.y),
                };
                let now = dx.hypot(dy);
                if now < 1e-6 || (now - want).abs() < 1e-6 {
                    continue;
                }
                let (sx, sy) = (dx / now * (want - now), dy / now * (want - now));
                // A column it is tied to is moved; so is a beam, whole.
                if let Some(c) = self.project.columns.iter_mut().find(|c| c.id == tied.id) {
                    c.x += sx;
                    c.y += sy;
                    moved = true;
                    put_right += 1;
                    continue;
                }
                if let Some(m) = self.project.members.iter_mut().find(|m| m.id == tied.id) {
                    (m.ax, m.ay, m.bx, m.by) = (m.ax + sx, m.ay + sy, m.bx + sx, m.by + sy);
                    moved = true;
                    put_right += 1;
                    continue;
                }
                let Some(wall) = self.project.wall(&tied.id).cloned() else { continue };
                let (wa, wb) = (wall.a(), wall.b());
                let length = wa.distance(wb).max(1e-9);
                let along = ((wb.x - wa.x) * sx + (wb.y - wa.y) * sy) / length;
                // Across the wall's line the whole wall goes; along it, only the end.
                let whole = along.abs() < 0.5 * sx.hypot(sy);
                let ends: Vec<Point> = if whole { vec![wa, wb] } else { vec![if tied.end == "a" { wa } else { wb }] };
                for w in self.project.walls.iter_mut().filter(|w| w.level_id == wall.level_id) {
                    if ends.iter().any(|e| e.distance(w.a()) < 0.001) {
                        w.ax += sx;
                        w.ay += sy;
                    }
                    if ends.iter().any(|e| e.distance(w.b()) < 0.001) {
                        w.bx += sx;
                        w.by += sy;
                    }
                }
                moved = true;
                put_right += 1;
            }
            // Walls kept on a grid line: each is moved whole, across itself, to lie along its line.
            let guides: Vec<String> = self.project.aligned_to.values().filter(|g| self.project.guide(g).is_some()).cloned().collect();
            let walls = &self.project.walls;
            self.project.aligned_to.retain(|w, g| walls.iter().any(|x| &x.id == w) && guides.contains(g));
            let kept: Vec<(String, String)> = self.project.aligned_to.iter().map(|(w, g)| (w.clone(), g.clone())).collect();
            for (wall_id, grid_id) in kept {
                let (Some(wall), Some((ga, gb))) = (self.project.wall(&wall_id).cloned(), self.project.guide(&grid_id)) else { continue };
                let gl = ga.distance(gb).max(1e-9);
                let (nx, ny) = (-(gb.y - ga.y) / gl, (gb.x - ga.x) / gl);
                // How far the wall's middle stands off the line.
                let off = ((wall.ax + wall.bx) / 2.0 - ga.x) * nx + ((wall.ay + wall.by) / 2.0 - ga.y) * ny;
                if off.abs() < 1e-6 {
                    continue;
                }
                let (sx, sy, ends) = (-nx * off, -ny * off, [wall.a(), wall.b()]);
                for w in self.project.walls.iter_mut().filter(|w| w.level_id == wall.level_id) {
                    if ends.iter().any(|e| e.distance(w.a()) < 0.001) {
                        w.ax += sx;
                        w.ay += sy;
                    }
                    if ends.iter().any(|e| e.distance(w.b()) < 0.001) {
                        w.bx += sx;
                        w.by += sy;
                    }
                }
                moved = true;
                put_right += 1;
            }
            // Walls kept equally spaced: those between the outer two are spread evenly, each moved whole.
            let walls = &self.project.walls;
            self.project.equal_spacing.iter_mut().for_each(|set| set.retain(|id| walls.iter().any(|w| &w.id == id)));
            self.project.equal_spacing.retain(|set| set.len() >= 3);
            for s in 0..self.project.equal_spacing.len() {
                let set: Vec<crate::model::Wall> = self.project.equal_spacing[s].iter().filter_map(|id| self.project.wall(id).cloned()).collect();
                let l = set[0].length().max(1e-9);
                // Across the walls: where each stands, by its middle.
                let (nx, ny) = (-(set[0].by - set[0].ay) / l, (set[0].bx - set[0].ax) / l);
                let mut at: Vec<(f64, &crate::model::Wall)> = set.iter().map(|w| (((w.ax + w.bx) / 2.0) * nx + ((w.ay + w.by) / 2.0) * ny, w)).collect();
                at.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (low, high, last) = (at[0].0, at[at.len() - 1].0, (at.len() - 1) as f64);
                for (i, (now, wall)) in at.iter().enumerate().skip(1).take(at.len() - 2) {
                    let shift = low + (high - low) * i as f64 / last - now;
                    if shift.abs() < 1e-6 {
                        continue;
                    }
                    let (sx, sy, ends) = (nx * shift, ny * shift, [wall.a(), wall.b()]);
                    for w in self.project.walls.iter_mut().filter(|w| w.level_id == wall.level_id) {
                        if ends.iter().any(|e| e.distance(w.a()) < 0.001) {
                            w.ax += sx;
                            w.ay += sy;
                        }
                        if ends.iter().any(|e| e.distance(w.b()) < 0.001) {
                            w.bx += sx;
                            w.by += sy;
                        }
                    }
                    moved = true;
                    put_right += 1;
                }
            }
            if !moved {
                break;
            }
        }
        put_right
    }

    /// Find again the boundary of every room that was placed from its walls: after walls move, such a room
    /// follows them. A room whose walls no longer close keeps the boundary it had. Returns how many changed.
    /// It is part of whatever change came before it: it makes no undo step of its own.
    pub fn refresh_rooms(&mut self) -> usize {
        // A wall drawn by a line of its core follows its type's layers.
        self.project.refresh_wall_cores();
        // A level where neither the walls nor the rooms are other than they were last time has nothing to find again.
        let now = self.project.room_marks();
        let other: Vec<String> = now.iter().filter(|(level, mark)| self.rooms_seen.get(*level) != Some(mark)).map(|(level, _)| level.clone()).collect();
        if other.is_empty() {
            return 0;
        }
        let nets: std::collections::BTreeMap<&str, crate::rooms::RoomNet> = other.iter().map(|level| (level.as_str(), self.project.room_net(level))).collect();
        let found: Vec<(usize, Vec<Point>)> = self
            .project
            .rooms
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((i, nets.get(r.level_id.as_str())?.around(r.seed?)?)))
            .filter(|(i, points)| &self.project.rooms[*i].points != points)
            .collect();
        let changed = found.len();
        for (i, points) in found {
            self.project.rooms[i].points = points;
        }
        self.rooms_seen = self.project.room_marks();
        changed
    }

    /// Add a grid line. Lines running up the plan are numbered; lines running across are lettered.
    pub fn add_grid(&mut self, a: Point, b: Point) -> String {
        let numbered = (b.x - a.x).abs() < (b.y - a.y).abs();
        let used: Vec<&str> = self.project.grids.iter().map(|g| g.label.as_str()).collect();
        let label = (0u32..)
            .map(|i| {
                if numbered {
                    (i + 1).to_string()
                } else {
                    let letter = char::from(b'A' + (i % 26) as u8);
                    if i >= 26 { format!("{letter}{}", i / 26) } else { letter.to_string() }
                }
            })
            .find(|l| !used.contains(&l.as_str()))
            .unwrap_or_default();
        let id = self.new_id("grid");
        self.checkpoint();
        self.project.grids.push(Grid { id: id.clone(), label, ax: a.x, ay: a.y, bx: b.x, by: b.y });
        id
    }

    pub fn add_dimension(&mut self, level: &str, a: Point, b: Point) -> String {
        let id = self.new_id("dimension");
        self.checkpoint();
        self.project.dimensions.push(Dimension { id: id.clone(), level_id: level.into(), ax: a.x, ay: a.y, bx: b.x, by: b.y, offset: 0.6, kind: None, sweep: None, locked: None, a_ref: self.project.wall_end_at(level, a), b_ref: self.project.wall_end_at(level, b) });
        id
    }

    /// Add a dimension of a kind: "linear" (across or down, whichever is longer), "radial", "spot", or
    /// "angular" with the end of its second arm as `c`.
    pub fn add_dimension_of(&mut self, level: &str, kind: &str, a: Point, b: Point, c: Option<Point>) -> Result<String, String> {
        let (kind, sweep, offset) = match (kind, c) {
            ("linear", _) => (if (b.x - a.x).abs() >= (b.y - a.y).abs() { "linear-h" } else { "linear-v" }, None, 0.6),
            ("radial", _) => ("radial", None, 0.0),
            ("spot", _) => ("spot", None, 0.0),
            ("diameter", _) => ("diameter", None, 0.0),
            ("coord", _) => ("coord", None, 0.0),
            ("angular", Some(c)) => {
                let turn = ((c.y - a.y).atan2(c.x - a.x) - (b.y - a.y).atan2(b.x - a.x)).to_degrees();
                // The smaller way round.
                let turn = if turn > 180.0 { turn - 360.0 } else if turn < -180.0 { turn + 360.0 } else { turn };
                ("angular", Some(turn), (a.distance(b).min(a.distance(c)) * 0.5).clamp(0.3, 1.5))
            }
            _ => return Err("That kind of dimension is not known.".into()),
        };
        let id = self.new_id("dimension");
        self.checkpoint();
        self.project.dimensions.push(Dimension { id: id.clone(), level_id: level.into(), ax: a.x, ay: a.y, bx: b.x, by: b.y, offset, kind: Some(kind.into()), sweep, locked: None,
            // A linear dimension drawn from wall end to wall end follows those walls.
            a_ref: kind.starts_with("linear").then(|| self.project.wall_end_at(level, a)).flatten(),
            b_ref: kind.starts_with("linear").then(|| self.project.wall_end_at(level, b)).flatten(),
        });
        Ok(id)
    }

    pub fn add_text(&mut self, level: &str, at: Point) -> String {
        let id = self.new_id("text");
        self.checkpoint();
        self.project.texts.push(TextNote { id: id.clone(), level_id: level.into(), x: at.x, y: at.y, text: "Text".into(), size: 0.25, bold: None, italic: None, leader: None, font: None, model: None });
        id
    }

    /// Tag an element with its name, the tag placed at `at`.
    pub fn add_tag(&mut self, level: &str, target: Sel, at: Point) -> String {
        let id = self.new_id("tag");
        self.checkpoint();
        self.project.tags.push(Tag { id: id.clone(), level_id: level.into(), target, x: at.x, y: at.y, show: None, shape: None, prefix: None, suffix: None });
        id
    }

    pub fn add_railing(&mut self, level: &str, a: Point, b: Point) -> String {
        let id = self.new_id("railing");
        self.checkpoint();
        self.project.railings.push(Railing { id: id.clone(), level_id: level.into(), ax: a.x, ay: a.y, bx: b.x, by: b.y, kind: None, baluster: None, height: 1.0, material_id: None });
        id
    }

    pub fn add_ramp(&mut self, level: &str, a: Point, b: Point) -> String {
        let id = self.new_id("ramp");
        self.checkpoint();
        self.project.ramps.push(Ramp { id: id.clone(), level_id: level.into(), ax: a.x, ay: a.y, bx: b.x, by: b.y, width: 1.2, rise: 0.45, landing: None, turn: None, material_id: None });
        id
    }

    pub fn add_component(&mut self, level: &str, family_id: &str, at: Point) -> Option<String> {
        let f = self.project.family_info(family_id)?;
        let id = self.new_id("component");
        self.checkpoint();
        self.project.components.push(Component {
            id: id.clone(),
            level_id: level.into(),
            family: f.id.clone(),
            x: at.x,
            y: at.y,
            rotation: 0.0,
            width: f.width,
            depth: f.depth,
            height: f.height,
            mount_height: None,
            material_id: None,
            second_material_id: None,
            hob_at: None,
            sink_at: None,
            mark: None,
            manufacturer: None,
            model: None,
            url: None,
        });
        Some(id)
    }

    /// Add a curtain wall: glass in a grid of mullions.
    pub fn add_curtain_wall(&mut self, level: &str, a: Point, b: Point) -> String {
        let id = self.add_wall(level, a, b, None);
        if let Some(w) = self.project.walls.iter_mut().find(|w| w.id == id) {
            w.thickness = 0.1;
            w.curtain = Some(Curtain { u: 1.5, v: 1.5, mullion: 0.05, solid: false });
        }
        id
    }

    /// Say when elements are built ("created") or taken down ("demolished"). `phase` None clears it.
    pub fn set_phase(&mut self, sels: &[Sel], field: &str, phase: Option<&str>) {
        if phase.is_some_and(|id| !self.project.phases.iter().any(|p| p.id == id)) {
            return;
        }
        self.checkpoint();
        let present: Vec<&Sel> = sels.iter().filter(|s| self.project.has(s)).collect();
        for sel in present {
            let mut entry = self.project.phasing.remove(&sel.id).unwrap_or_default();
            let value = phase.map(str::to_string);
            if field == "demolished" { entry.demolished = value } else { entry.created = value }
            // Only what differs from "first phase, never demolished" is kept.
            if entry != Phasing::default() {
                self.project.phasing.insert(sel.id.clone(), entry);
            }
        }
    }

    /// Replace the list of phases. Elements keep their phasing where their phase is still there.
    /// Replace the services systems. Elements in a system that is gone are in none.
    pub fn put_systems(&mut self, json: &str) -> Result<(), String> {
        let systems: Vec<System> = serde_json::from_str(json).map_err(|e| format!("Those systems are not valid: {e}"))?;
        if systems.iter().any(|s| s.name.trim().is_empty()) {
            return Err("A system needs a name.".into());
        }
        if systems.iter().any(|s| !(s.design >= 0.0)) {
            return Err("A system's design flow or voltage cannot be below zero.".into());
        }
        self.checkpoint();
        for values in self.project.data.values_mut() {
            values.retain(|key, v| key != "system" || systems.iter().any(|s| Some(s.id.as_str()) == v.as_str()));
        }
        self.project.data.retain(|_, v| !v.is_empty());
        self.project.systems = systems;
        Ok(())
    }

    /// Set a piece of engineering data on elements: `key` is "system", "load", "watts" or "rebar"; `json` its value, or "null" to clear it.
    pub fn set_data(&mut self, sels: &[Sel], key: &str, json: &str) -> Result<(), String> {
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("That value is not valid: {e}"))?;
        let fits = match key {
            "system" => value.as_str().is_some_and(|id| self.project.systems.iter().any(|s| s.id == id)),
            "load" | "watts" => value.as_f64().is_some_and(|n| n >= 0.0),
            // A dormer over a roof opening: how high it rises above the roof at its lowest corner (metres).
            "dormer" => value.as_f64().is_some_and(|h| (0.3..=6.0).contains(&h)),
            // A column joined into the walls it stands in: they are cut away where it is.
            "join" => value.as_bool() == Some(true),
            // A wall whose exterior finish wraps into its openings.
            "wrap" => value.as_bool() == Some(true),
            // A cope at a beam's start or end: the top cut away for a length and a depth (metres).
            "copeA" | "copeB" => ["length", "depth"].iter().all(|k| value.get(k).and_then(|n| n.as_f64()).is_some_and(|n| n > 0.0)),
            // A reveal: a groove along a wall's exterior face, at a height, of a size and a depth (metres).
            "reveal" => ["size", "depth"].iter().all(|k| value.get(k).and_then(|n| n.as_f64()).is_some_and(|n| n > 0.0)) && value.get("height").and_then(|n| n.as_f64()).is_some_and(|n| n >= 0.0),
            // Paint on one face of a wall: a material of the project.
            "paintExterior" | "paintInterior" => value.as_str().is_some_and(|id| self.project.material(id).is_some()),
            // A component's own values for its family's parameters: names with numbers.
            "params" => value.as_object().is_some_and(|o| o.len() <= 50 && o.values().all(|v| v.as_f64().is_some_and(f64::is_finite))),
            // Drafting that belongs to one kept view only: that view's id.
            "view" => value.as_str().is_some_and(|id| self.project.plan_views.iter().any(|v| v.id == id)),
            // A solid swept along a model line: a rectangle of a width and height, lifted above the level (mm).
            "pathSweep" => ["width", "height"].iter().all(|k| value.get(k).and_then(|n| n.as_f64()).is_some_and(|n| n > 0.0)) && value.get("lift").is_none_or(|n| n.as_f64().is_some_and(f64::is_finite)),
            // Path reinforcement along a model line: bars of a length, square to the line, at a spacing (all in mm).
            "pathRebar" => ["diameter", "spacing", "length"].iter().all(|k| value.get(k).and_then(|n| n.as_f64()).is_some_and(|n| n > 0.0)),
            "rebar" => ["bars", "diameter", "links"].iter().all(|k| value.get(k).and_then(|n| n.as_f64()).is_some_and(|n| n > 0.0)),
            // A steel connection at a beam's or brace's start or end, a base plate under a column, a wall cast in panels of a width.
            "connectionA" | "connectionB" => value.as_str().is_some_and(|k| ["endplate", "fin", "welded"].contains(&k)),
            // A duct that is flexible: round, and drawn ribbed.
            "flex" => value.as_bool() == Some(true),
            // A note on the element, in words: it travels with the element into an IFC file.
            "comments" => value.as_str().is_some_and(|s| !s.trim().is_empty() && s.len() <= 2000),
            "baseplate" => value.as_bool() == Some(true),
            "precast" => value.as_f64().is_some_and(|w| (0.3..=12.0).contains(&w)),
            // A wall that runs through at an end, the wall it meets stopping against it; a beam's rolled section.
            "butt" => value.as_str().is_some_and(|k| ["a", "b", "both"].contains(&k)),
            "section" => value.as_str().is_some_and(|k| ["i", "channel", "tube"].contains(&k)),
            // A railing that climbs; a band along a wall's face (a cornice, a skirting); the roof or floor a wall attaches to.
            "rise" => value.as_f64().is_some_and(|r| r.abs() <= 50.0),
            "sweep" => ["height", "size", "depth"].iter().all(|k| value.get(k).and_then(|n| n.as_f64()).is_some_and(|n| n >= 0.0)),
            // A curtain wall's own mullion places along it, and how a beam is held at its ends.
            "gridLines" => value.as_array().is_some_and(|a| a.len() <= 200 && a.iter().all(|n| n.as_f64().is_some_and(|x| x.is_finite() && x >= 0.0))),
            "supports" => value.as_str().is_some_and(|k| ["fixed", "cantilever"].contains(&k)),
            "attachTo" => value.as_str().is_some_and(|id| self.project.slabs.iter().any(|s| s.id == id)),
            _ => return Err("That is not a kind of engineering data.".into()),
        };
        if !value.is_null() && !fits {
            return Err(match key {
                "system" => "That system is no longer in the project.".into(),
                "rebar" => "Reinforcement needs a number of bars, a bar diameter and a link spacing, all above zero.".into(),
                "connectionA" | "connectionB" => "A connection is an end plate or a fin plate.".into(),
                "baseplate" => "A base plate is there or it is not.".into(),
                "precast" => "A precast panel is between 0.3 and 12 metres wide.".into(),
                _ => "A load cannot be below zero.".to_string(),
            });
        }
        self.checkpoint();
        let present: Vec<&Sel> = sels.iter().filter(|s| self.project.has(s)).collect();
        for sel in present {
            if value.is_null() {
                if let Some(v) = self.project.data.get_mut(&sel.id) {
                    v.remove(key);
                }
            } else {
                self.project.data.entry(sel.id.clone()).or_default().insert(key.to_string(), value.clone());
            }
        }
        self.project.data.retain(|_, v| !v.is_empty());
        Ok(())
    }

    /// Add a family of the project's own, or replace the one with its id.
    pub fn put_family(&mut self, json: &str) -> Result<(), String> {
        let f: FamilyDef = serde_json::from_str(json).map_err(|e| format!("That family is not valid: {e}"))?;
        if f.name.trim().is_empty() || f.id.trim().is_empty() {
            return Err("A family needs a name.".into());
        }
        if crate::library::family(&f.id).is_some() {
            return Err("That is a built-in family: duplicate it to change it.".into());
        }
        if !(f.width > 0.0 && f.depth > 0.0 && f.height > 0.0) {
            return Err("A family needs a width, depth and height above zero.".into());
        }
        if f.parts.is_empty() || f.parts.iter().any(|q| !(q.sx > 0.0 && q.sy > 0.0 && q.sz > 0.0)) {
            return Err("A family needs at least one box, and every box a size above zero.".into());
        }
        if self.project.material(&f.material_id).is_none() {
            return Err("That family's material is not in this project.".into());
        }
        // Its parameters are plain names, each once; its formulas must work with the values they start at.
        for (i, param) in f.params.iter().enumerate() {
            let plain = !param.name.is_empty() && param.name.chars().all(|c| c.is_alphanumeric() || c == '_') && !param.name.chars().next().is_some_and(|c| c.is_ascii_digit());
            if !plain || ["width", "depth", "height", "min", "max"].contains(&param.name.as_str()) || f.params[..i].iter().any(|q| q.name == param.name) || !param.value.is_finite() {
                return Err(format!("\"{}\" cannot be a parameter: a name is letters and digits, used once, and not width, depth or height.", param.name));
            }
        }
        f.built(f.width, f.depth, f.height, &|_| None)?;
        self.checkpoint();
        match self.project.families.iter_mut().find(|x| x.id == f.id) {
            Some(slot) => *slot = f,
            None => self.project.families.push(f),
        }
        Ok(())
    }

    pub fn delete_family(&mut self, id: &str) -> Result<(), String> {
        let name = self.project.families.iter().find(|f| f.id == id).ok_or("That family is not one of this project's own.")?.name.clone();
        let uses = self.project.components.iter().filter(|c| c.family == id).count();
        if uses > 0 {
            return Err(format!("{name} is used by {uses} component{}. Delete or change them first.", if uses == 1 { "" } else { "s" }));
        }
        self.checkpoint();
        self.project.families.retain(|f| f.id != id);
        Ok(())
    }

    /// Replace the design options. Elements in an option that is gone go back to being in every option.
    pub fn put_options(&mut self, json: &str) -> Result<(), String> {
        let options: Vec<Phase> = serde_json::from_str(json).map_err(|e| format!("Those options are not valid: {e}"))?;
        if options.iter().any(|o| o.name.trim().is_empty()) {
            return Err("A design option needs a name.".into());
        }
        self.checkpoint();
        self.project.option_of.retain(|_, id| options.iter().any(|o| &o.id == id));
        self.project.options = options;
        Ok(())
    }

    /// Replace the project's worksets. Elements of one that is gone go back to the shared part.
    pub fn put_worksets(&mut self, json: &str) -> Result<(), String> {
        let worksets: Vec<Phase> = serde_json::from_str(json).map_err(|e| format!("Those worksets are not valid: {e}"))?;
        if worksets.iter().any(|w| w.name.trim().is_empty() || w.id.is_empty() || !w.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
            return Err("A workset needs a name.".into());
        }
        self.checkpoint();
        self.project.workset_of.retain(|_, id| worksets.iter().any(|w| &w.id == id));
        self.project.worksets = worksets;
        Ok(())
    }

    /// Put elements in a workset, or with None back in the shared part.
    pub fn set_workset(&mut self, sels: &[Sel], workset: Option<&str>) {
        if workset.is_some_and(|id| !self.project.worksets.iter().any(|w| w.id == id)) {
            return;
        }
        self.checkpoint();
        for sel in sels {
            match workset {
                Some(id) if self.project.has(sel) => {
                    self.project.workset_of.insert(sel.id.clone(), id.to_string());
                }
                _ => {
                    self.project.workset_of.remove(&sel.id);
                }
            }
        }
    }

    /// Put elements in a design option, or with None in every option.
    pub fn set_option(&mut self, sels: &[Sel], option: Option<&str>) {
        if option.is_some_and(|id| !self.project.options.iter().any(|o| o.id == id)) {
            return;
        }
        self.checkpoint();
        for sel in sels {
            match option {
                Some(id) if self.project.has(sel) => {
                    self.project.option_of.insert(sel.id.clone(), id.to_string());
                }
                _ => {
                    self.project.option_of.remove(&sel.id);
                }
            }
        }
    }

    /// Replace the project's parameters. Values of a parameter that is gone go with it.
    pub fn put_parameters(&mut self, json: &str) -> Result<(), String> {
        let parameters: Vec<Parameter> = serde_json::from_str(json).map_err(|e| format!("Those parameters are not valid: {e}"))?;
        for (i, p) in parameters.iter().enumerate() {
            if p.name.trim().is_empty() {
                return Err("A parameter needs a name.".into());
            }
            if !["text", "number", "yesno"].contains(&p.kind.as_str()) {
                return Err("A parameter holds text, a number, or yes or no.".into());
            }
            if parameters[..i].iter().any(|o| o.name == p.name && o.category == p.category) {
                return Err(format!("There are two parameters called {} for the same elements.", p.name));
            }
        }
        self.checkpoint();
        for values in self.project.values.values_mut() {
            values.retain(|id, _| parameters.iter().any(|p| &p.id == id));
        }
        self.project.values.retain(|_, v| !v.is_empty());
        self.project.parameters = parameters;
        Ok(())
    }

    /// Give elements a value for a parameter; `json` is the value, or "null" to clear it.
    pub fn set_value(&mut self, sels: &[Sel], parameter: &str, json: &str) -> Result<(), String> {
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("That value is not valid: {e}"))?;
        let param = self.project.parameters.iter().find(|p| p.id == parameter).ok_or("That parameter is no longer in the project.")?.clone();
        let fits = match param.kind.as_str() {
            "number" => value.is_number(),
            "yesno" => value.is_boolean(),
            _ => value.is_string(),
        };
        if !value.is_null() && !fits {
            return Err(format!("{} takes {}.", param.name, match param.kind.as_str() { "number" => "a number", "yesno" => "yes or no", _ => "text" }));
        }
        self.checkpoint();
        for sel in sels.iter().filter(|s| param.category == "all" || param.category == s.kind.word()) {
            if !self.project.has(sel) {
                continue;
            }
            if value.is_null() || value.as_str() == Some("") {
                if let Some(v) = self.project.values.get_mut(&sel.id) {
                    v.remove(parameter);
                }
            } else {
                self.project.values.entry(sel.id.clone()).or_default().insert(parameter.to_string(), value.clone());
            }
        }
        self.project.values.retain(|_, v| !v.is_empty());
        Ok(())
    }

    /// Replace the project's issues.
    pub fn put_issues(&mut self, json: &str) -> Result<(), String> {
        let issues: Vec<Issue> = serde_json::from_str(json).map_err(|e| format!("Those issues are not valid: {e}"))?;
        if issues.iter().any(|i| i.title.trim().is_empty()) {
            return Err("An issue needs a title.".into());
        }
        self.checkpoint();
        self.project.issues = issues;
        Ok(())
    }

    /// Replace the project's sheets.
    pub fn put_sheets(&mut self, json: &str) -> Result<(), String> {
        let sheets: Vec<Sheet> = serde_json::from_str(json).map_err(|e| format!("Those sheets are not valid: {e}"))?;
        for (i, s) in sheets.iter().enumerate() {
            if s.number.trim().is_empty() || s.name.trim().is_empty() {
                return Err("A sheet needs a number and a name.".into());
            }
            if sheets[..i].iter().any(|o| o.number == s.number) {
                return Err(format!("Two sheets cannot both be numbered {}.", s.number));
            }
            if !["A4", "A3", "A2", "A1"].contains(&s.size.as_str()) {
                return Err("A sheet is A4, A3, A2 or A1.".into());
            }
            if s.views.iter().any(|v| !["plan", "callout", "schedule", "legend", "notes", "view3d", "keynotes", "drafting"].contains(&v.kind.as_str())) {
                return Err("A sheet holds plans, callouts, 3D views, schedules, legends and notes.".into());
            }
            if s.views.iter().filter_map(|v| v.frame).any(|f| f.iter().any(|n| !(0.0..=1.0).contains(n)) || f[2] < 0.02 || f[3] < 0.02) {
                return Err("A view placed by hand must sit inside the sheet.".into());
            }
        }
        self.checkpoint();
        self.project.sheets = sheets;
        Ok(())
    }

    /// Replace the project's general notes.
    pub fn put_notes(&mut self, json: &str) -> Result<(), String> {
        let notes: Vec<String> = serde_json::from_str(json).map_err(|e| format!("Those notes are not valid: {e}"))?;
        self.checkpoint();
        self.project.notes = notes.into_iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
        Ok(())
    }

    /// Replace the annotations on elevations and sections. One on a view that is not there is dropped.
    pub fn put_view_marks(&mut self, json: &str) -> Result<(), String> {
        let mut marks: Vec<crate::model::ViewMark> = serde_json::from_str(json).map_err(|e| format!("Those annotations are not valid: {e}"))?;
        if marks.iter().any(|m| ![m.ax, m.ay, m.bx, m.by].iter().all(|v| v.is_finite()) || !matches!(m.kind.as_str(), "text" | "dim" | "spot")) {
            return Err("An annotation is a text, a dimension or a spot elevation, at a place in its view.".into());
        }
        marks.retain(|m| {
            matches!(m.view.as_str(), "south" | "north" | "east" | "west") || self.project.sections.iter().any(|s| m.view == format!("section:{}", s.id))
        });
        marks.retain(|m| m.kind != "text" || !m.text.trim().is_empty());
        self.checkpoint();
        self.project.view_marks = marks;
        Ok(())
    }

    /// Replace the project's revisions, in the order they were issued.
    pub fn put_revisions(&mut self, json: &str) -> Result<(), String> {
        let revisions: Vec<Revision> = serde_json::from_str(json).map_err(|e| format!("Those revisions are not valid: {e}"))?;
        if revisions.iter().any(|r| r.number.trim().is_empty()) {
            return Err("A revision needs a number.".into());
        }
        self.checkpoint();
        self.project.revisions = revisions;
        Ok(())
    }

    pub fn put_phases(&mut self, json: &str) -> Result<(), String> {
        let phases: Vec<Phase> = serde_json::from_str(json).map_err(|e| format!("Those phases are not valid: {e}"))?;
        if phases.is_empty() {
            return Err("A project needs at least one phase.".into());
        }
        if phases.iter().any(|p| p.name.trim().is_empty()) {
            return Err("A phase needs a name.".into());
        }
        self.checkpoint();
        let known = |id: &Option<String>| id.as_ref().is_none_or(|id| phases.iter().any(|p| &p.id == id));
        for entry in self.project.phasing.values_mut() {
            if !known(&entry.created) {
                entry.created = None;
            }
            if !known(&entry.demolished) {
                entry.demolished = None;
            }
        }
        self.project.phasing.retain(|_, e| *e != Phasing::default());
        self.project.phases = phases;
        Ok(())
    }

    /// Add a beam, duct or pipe. A beam hangs from the top of the level; ducts and pipes run below it.
    pub fn add_member(&mut self, level: &str, role: &str, a: Point, b: Point) -> String {
        let h = self.level_height(level);
        let (width, depth, offset) = match role {
            "beam" => (0.23, 0.45, h - 0.225),
            "duct" => (0.4, 0.3, h - 0.5),
            "tray" => (0.3, 0.08, h - 0.35),
            "conduit" => (0.025, 0.025, h - 0.3),
            // A wall foundation sits under the level.
            "strip" => (0.6, 0.3, -0.15),
            // A brace runs from the floor at its start to the top of the level at its end.
            "brace" => (0.15, 0.15, 0.075),
            _ => (0.1, 0.1, h - 0.7),
        };
        let id = self.new_id(role);
        self.checkpoint();
        self.project.members.push(Member {
            id: id.clone(), level_id: level.into(), role: role.into(), ax: a.x, ay: a.y, bx: b.x, by: b.y, width, depth, offset, rise: if role == "brace" { h - 0.15 } else { 0.0 }, material_id: None,
        });
        id
    }

    /// Make building elements from a mass: a floor on every level it passes ("floors"), walls round its
    /// boundary on each of those levels ("walls"), curtain walls round it instead ("curtain"), or a flat
    /// roof over its top ("roof"). One undo step. Returns how many were made.
    pub fn build_from_mass(&mut self, sel: &Sel, what: &str) -> usize {
        let Some(mass) = self.project.extrusions.iter().find(|x| x.id == sel.id).cloned() else { return 0 };
        let Some(base) = self.project.level(&mass.level_id).map(|l| l.elevation) else { return 0 };
        let (bottom, top) = (base + mass.start.min(mass.end), base + mass.start.max(mass.end));
        // The levels whose floor is inside the mass.
        if what == "faces" {
            // A roof panel on each sloping face of a mass that narrows or widens: a thin solid on a work plane
            // tilted about the face's foot, drawn so that it lies on the face from foot to head.
            let (tops, rise, n) = (mass.points_at(1.0), top - bottom, mass.points.len());
            let material = self.project.material("roof-tile").map(|m| m.id.clone());
            let (history, before) = (self.undo.len(), self.project.clone());
            let mut made = 0;
            for i in 0..n {
                let (a, b, ta, tb) = (mass.points[i], mass.points[(i + 1) % n], tops[i], tops[(i + 1) % n]);
                let len = a.distance(b);
                if len < 0.05 {
                    continue;
                }
                let (kx, ky) = ((b.x - a.x) / len, (b.y - a.y) / len);
                // Each head corner: how far along the foot it is, and how far in (or out) from it on plan.
                let flat = |t: Point| {
                    let along = (t.x - a.x) * kx + (t.y - a.y) * ky;
                    (along, -(t.x - a.x) * ky + (t.y - a.y) * kx)
                };
                let ((sa, da), (sb, db)) = (flat(ta), flat(tb));
                if da.abs() < 0.02 || db.abs() < 0.02 || da.signum() != db.signum() {
                    continue; // an upright face, or a twisted one, is not a roof
                }
                // Laid flat about its foot, a head corner is as far from the foot as the face is long up its slope.
                let slope = da.hypot(rise) * da.signum();
                let at = |along: f64| Point::new(a.x + kx * along - ky * slope, a.y + ky * along + kx * slope);
                let id = self.add_extrusion(&mass.level_id, vec![a, b, at(sb), at(sa)]);
                if let Some(x) = self.project.extrusions.iter_mut().find(|x| x.id == id) {
                    let low = mass.start.min(mass.end);
                    (x.start, x.end, x.tilt, x.material_id) = (low, low + 0.15, Some((rise / da.abs()).atan().to_degrees()), material.clone());
                }
                made += 1;
            }
            self.undo.truncate(history);
            if made > 0 {
                self.undo.push(before);
                self.redo.clear();
            }
            return made;
        }
        let levels: Vec<(String, f64, f64)> = self.project.levels.iter().filter(|l| l.elevation >= bottom - 1e-6 && l.elevation < top - 0.1).map(|l| (l.id.clone(), l.elevation, l.height)).collect();
        if levels.is_empty() || mass.points.len() < 3 {
            return 0;
        }
        let history = self.undo.len();
        let before = self.project.clone();
        let mut made = 0;
        if what == "roof" {
            // Over the highest level the mass passes: a flat roof to its outline.
            if let Some((level, _, _)) = levels.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
                let id = self.add_slab(level, "roof", mass.points_at(1.0), None);
                if let Some(roof) = self.project.slabs.iter_mut().find(|s| s.id == id) {
                    roof.pitch = 0.0;
                }
                made = 1;
            }
        }
        for (level, elevation, height) in levels.iter().filter(|_| what != "roof") {
            // A mass that narrows or widens gives each level the outline it has at that height.
            let outline = mass.points_at((elevation - bottom) / (top - bottom).max(1e-9));
            if what == "floors" {
                self.add_slab(level, "floor", outline.clone(), None);
                made += 1;
            } else {
                let n = outline.len();
                for i in 0..n {
                    let id = self.add_wall(level, outline[i], outline[(i + 1) % n], None);
                    // No taller than the mass above this level.
                    if let Some(w) = self.project.walls.iter_mut().find(|w| w.id == id) {
                        w.height = height.min(top - elevation);
                        // A curtain system on the mass's faces: glass in a grid, in place of solid walls.
                        if what == "curtain" {
                            (w.curtain, w.thickness, w.type_id) = (Some(crate::model::Curtain { u: 1.5, v: 1.5, mullion: 0.05, solid: false }), 0.1, None);
                        }
                    }
                    made += 1;
                }
            }
        }
        // All of it is one step to undo.
        self.undo.truncate(history);
        self.undo.push(before);
        made
    }

    /// A truss from `a` to `b` under the top of the level: a top and a bottom chord, `depth` apart,
    /// and diagonals zig-zagging between them. One undo step. Returns how many members it is made of.
    pub fn add_truss(&mut self, level: &str, a: Point, b: Point, depth: f64) -> usize {
        let length = a.distance(b);
        if length < 0.5 || depth < 0.2 {
            return 0;
        }
        let top = self.level_height(level) - 0.05;
        let (history, before) = (self.undo.len(), self.project.clone());
        let member = |e: &mut Self, role: &str, from: Point, to: Point, size: f64, offset: f64, rise: f64| {
            let id = e.new_id(role);
            e.project.members.push(Member { id, level_id: level.into(), role: role.into(), ax: from.x, ay: from.y, bx: to.x, by: to.y, width: size, depth: size, offset, rise, material_id: Some("steel".into()) });
        };
        member(self, "beam", a, b, 0.1, top, 0.0);
        member(self, "beam", a, b, 0.1, top - depth, 0.0);
        // Diagonals: an even number of bays about as wide as the truss is deep, so that it ends as it began.
        let bays = (((length / depth).round() as usize).max(2) + 1) / 2 * 2;
        let at = |i: usize| Point::new(a.x + (b.x - a.x) * i as f64 / bays as f64, a.y + (b.y - a.y) * i as f64 / bays as f64);
        for i in 0..bays {
            let up = i % 2 == 0;
            member(self, "brace", at(i), at(i + 1), 0.06, if up { top - depth } else { top }, if up { depth } else { -depth });
        }
        self.undo.truncate(history);
        self.undo.push(before);
        self.redo.clear();
        bays + 2
    }

    /// Put a strip foundation under each of the walls given, wider than the wall by 150 mm each side. Returns how many were made.
    pub fn add_wall_foundations(&mut self, sels: &[Sel]) -> usize {
        let walls: Vec<Wall> = sels.iter().filter(|s| s.kind == Kind::Wall).filter_map(|s| self.project.wall(&s.id).cloned()).filter(|w| w.curtain.is_none()).collect();
        if walls.is_empty() {
            return 0;
        }
        self.checkpoint();
        for w in &walls {
            let id = self.new_id("strip");
            let (ax, ay, bx, by) = crate::geometry::wall_centre(w);
            self.project.members.push(Member {
                id, level_id: w.level_id.clone(), role: "strip".into(), ax, ay, bx, by, width: w.thickness + 0.3, depth: 0.3, offset: w.base_offset.unwrap_or(0.0) - 0.15, rise: 0.0, material_id: None,
            });
        }
        walls.len()
    }

    /// Fill the box around a boundary with beams at a spacing, spanning its shorter side. Returns how many were made.
    pub fn add_beam_system(&mut self, level: &str, boundary: &[Point], spacing: f64) -> usize {
        if boundary.len() < 3 || spacing < 0.1 {
            return 0;
        }
        let (x0, x1) = boundary.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
        let (y0, y1) = boundary.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
        let across_x = (x1 - x0) >= (y1 - y0); // beams are spaced along the longer side
        let long = if across_x { x1 - x0 } else { y1 - y0 };
        let bays = (long / spacing).round().max(1.0) as usize;
        let h = self.level_height(level);
        self.checkpoint();
        for i in 0..=bays {
            let t = long * i as f64 / bays as f64;
            let (a, b) = if across_x { (Point::new(x0 + t, y0), Point::new(x0 + t, y1)) } else { (Point::new(x0, y0 + t), Point::new(x1, y0 + t)) };
            let id = self.new_id("beam");
            self.project.members.push(Member {
                id, level_id: level.into(), role: "beam".into(), ax: a.x, ay: a.y, bx: b.x, by: b.y, width: 0.1, depth: 0.25, offset: h - 0.125, rise: 0.0, material_id: None,
            });
        }
        bays + 1
    }

    pub fn add_footing(&mut self, level: &str, at: Point) -> String {
        let id = self.new_id("footing");
        self.checkpoint();
        self.project.footings.push(Footing { id: id.clone(), level_id: level.into(), x: at.x, y: at.y, width: 1.0, depth: 1.0, thickness: 0.4, material_id: None });
        id
    }

    pub fn add_extrusion(&mut self, level: &str, points: Vec<Point>) -> String {
        let id = self.new_id("extrusion");
        self.checkpoint();
        self.project.extrusions.push(Extrusion { id: id.clone(), level_id: level.into(), points, start: 0.0, end: 1.0, void: false, mass: None, taper: None, tilt: None, material_id: None });
        id
    }

    /// Add a toposurface from points and the height of each above the level.
    pub fn add_topo(&mut self, level: &str, points: Vec<Point>, heights: Vec<f64>) -> Result<String, String> {
        if points.len() < 3 || points.len() != heights.len() {
            return Err("A toposurface needs at least three points, each with a height.".into());
        }
        let id = self.new_id("topo");
        self.checkpoint();
        self.project.topos.push(Topo { id: id.clone(), level_id: level.into(), points, heights, material_id: None });
        Ok(id)
    }

    /// An elliptical wall: twelve curved walls end to end round an ellipse whose long axis runs from `a` to
    /// `b` and whose short axis is `short` across. Each wall's ends and its middle are on the ellipse.
    /// One undo step. Returns the walls' ids, or none if the sizes do not make an ellipse.
    pub fn add_ellipse_walls(&mut self, level: &str, a: Point, b: Point, short: f64) -> Vec<String> {
        let long = a.distance(b);
        if long < 0.5 || short < 0.5 || !short.is_finite() {
            return vec![];
        }
        let (cx, cy) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let (ux, uy) = ((b.x - a.x) / long, (b.y - a.y) / long);
        let on = |t: f64| {
            let (x, y) = (long / 2.0 * t.cos(), short / 2.0 * t.sin());
            Point::new(cx + ux * x - uy * y, cy + uy * x + ux * y)
        };
        let (history, before) = (self.undo.len(), self.project.clone());
        let n = 12;
        let step = std::f64::consts::TAU / n as f64;
        let mut ids = vec![];
        for i in 0..n {
            let (p, q, middle) = (on(i as f64 * step), on((i + 1) as f64 * step), on((i as f64 + 0.5) * step));
            let id = self.add_wall(level, p, q, None);
            // How far the ellipse stands off the straight line between the wall's ends, at its middle.
            let sagitta = middle.distance(Point::new((p.x + q.x) / 2.0, (p.y + q.y) / 2.0));
            if let Some(w) = self.project.walls.iter_mut().find(|w| w.id == id) {
                // To whichever side puts the wall's middle on the ellipse.
                let there = |w: &Wall| crate::geometry::wall_arc(w).map_or(f64::MAX, |arc| arc.iter().map(|p| p.distance(middle)).fold(f64::MAX, f64::min));
                w.bulge = Some(sagitta);
                let one_way = there(w);
                w.bulge = Some(-sagitta);
                if one_way < there(w) {
                    w.bulge = Some(sagitta);
                }
            }
            ids.push(id);
        }
        self.undo.truncate(history);
        self.undo.push(before);
        self.redo.clear();
        ids
    }

    /// Grade the ground: inside an outline on a level, bring every toposurface to one height above the level.
    /// Its points inside take that height, and the outline's corners become points of the ground at it, so
    /// that the ground slopes from the outline out to the points beyond. One undo step. Returns how many
    /// toposurfaces were changed.
    pub fn grade_ground(&mut self, level: &str, outline: &[Point], height: f64) -> usize {
        if outline.len() < 3 || !height.is_finite() {
            return 0;
        }
        let mut changes: Vec<(usize, Vec<usize>, Vec<Point>)> = vec![];
        for (at, t) in self.project.topos.iter().enumerate().filter(|(_, t)| t.level_id == level) {
            let inside: Vec<usize> = (0..t.points.len()).filter(|i| crate::geometry::in_polygon(t.points[*i], outline)).collect();
            let corners: Vec<Point> = outline.iter().copied().filter(|c| crate::plan::topo_height(t, *c).is_some() && t.points.iter().all(|q| q.distance(*c) > 0.01)).collect();
            if !inside.is_empty() || !corners.is_empty() {
                changes.push((at, inside, corners));
            }
        }
        if changes.is_empty() {
            return 0;
        }
        self.checkpoint();
        for (at, inside, corners) in &changes {
            let t = &mut self.project.topos[*at];
            t.heights.resize(t.points.len(), 0.0);
            for i in inside {
                t.heights[*i] = height;
            }
            for c in corners {
                t.points.push(*c);
                t.heights.push(height);
            }
        }
        changes.len()
    }

    /// Add drafting to a plan: `shape` is "line", "region", "mask" or "cloud".
    pub fn add_detail(&mut self, level: &str, shape: &str, points: Vec<Point>) -> String {
        let id = self.new_id("detail");
        // A callout is a view, so it gets a name to be placed on sheets by.
        let count = self.project.details.iter().filter(|d| d.shape == shape).count() + 1;
        let name = match shape {
            "callout" => Some(format!("Callout {count}")),
            "refplane" => Some(format!("Reference plane {count}")),
            _ => None,
        };
        self.checkpoint();
        self.project.details.push(Detail { id: id.clone(), level_id: level.into(), shape: shape.into(), points, style: None, pattern: None, name });
        id
    }

    /// Pin elements in place, or let them go.
    pub fn set_pinned(&mut self, sels: &[Sel], pinned: bool) {
        self.checkpoint();
        self.project.pinned.retain(|id| !sels.iter().any(|s| &s.id == id));
        if pinned {
            self.project.pinned.extend(sels.iter().map(|s| s.id.clone()));
        }
    }

    /// The elements of a selection that are free to change: those not pinned.
    fn free(&self, sels: &[Sel]) -> Vec<Sel> {
        sels.iter().filter(|s| !self.project.pinned.contains(&s.id)).cloned().collect()
    }

    /// Add a shaft: an opening cut through the slabs it passes.
    pub fn add_shaft(&mut self, level: &str, points: Vec<Point>) -> String {
        let id = self.new_id("shaft");
        self.checkpoint();
        self.project.shafts.push(Shaft { id: id.clone(), level_id: level.into(), points, through: true });
        id
    }

    /// Add a door or window type, or replace the one with its id. Doors and windows of the type take its size.
    pub fn put_opening_type(&mut self, json: &str) -> Result<(), String> {
        let t: OpeningType = serde_json::from_str(json).map_err(|e| format!("That type is not valid: {e}"))?;
        if t.name.trim().is_empty() {
            return Err("A type needs a name.".into());
        }
        if !(t.width > 0.05 && t.height > 0.05 && t.sill >= 0.0) {
            return Err("A type needs a width and height of at least 50 mm, and a sill that is not below the floor.".into());
        }
        self.checkpoint();
        let walls: Vec<String> = self
            .project
            .openings
            .iter_mut()
            .filter(|o| o.kind == t.kind && o.type_id.as_deref() == Some(t.id.as_str()))
            .map(|o| {
                (o.width, o.height, o.sill) = (t.width, t.height, t.sill);
                o.wall_id.clone()
            })
            .collect();
        match self.project.opening_types.iter_mut().find(|x| x.id == t.id) {
            Some(slot) => *slot = t,
            None => self.project.opening_types.push(t),
        }
        walls.iter().for_each(|id| self.project.clamp_openings_of(id));
        Ok(())
    }

    pub fn delete_opening_type(&mut self, id: &str) -> Result<(), String> {
        let ty = self.project.opening_types.iter().find(|t| t.id == id).ok_or("That type is no longer in the project.")?.clone();
        let uses = self.project.openings.iter().filter(|o| o.type_id.as_deref() == Some(id)).count();
        if uses > 0 {
            return Err(format!("{} is used by {uses} {}{}. Change their type first.", ty.name, ty.kind, if uses == 1 { "" } else { "s" }));
        }
        if self.project.opening_types.iter().filter(|t| t.kind == ty.kind).count() == 1 {
            return Err(format!("A project needs at least one {} type.", ty.kind));
        }
        self.checkpoint();
        self.project.opening_types.retain(|t| t.id != id);
        Ok(())
    }

    pub fn add_section(&mut self, a: Point, b: Point) -> String {
        let id = self.new_id("section");
        let name = format!("Section {}", self.project.sections.len() + 1);
        self.checkpoint();
        self.project.sections.push(Section { id: id.clone(), name, ax: a.x, ay: a.y, bx: b.x, by: b.y });
        id
    }

    /// Add a level above the top one, with its height.
    pub fn add_level(&mut self) -> String {
        let id = self.new_id("level");
        let top = self.project.levels.iter().max_by(|a, b| a.elevation.total_cmp(&b.elevation)).cloned();
        let (elevation, height) = top.map_or((0.0, 3.0), |t| (t.elevation + t.height, t.height));
        self.checkpoint();
        let name = format!("Floor {}", self.project.levels.len());
        self.project.levels.push(Level { id: id.clone(), name, elevation, height });
        id
    }

    // ---- changing -----------------------------------------------------

    /// Replace an element with the one in `json` (its id stays). Doors and
    /// windows are kept inside their walls afterwards.
    pub fn put(&mut self, sel: &Sel, json: &str) -> Result<(), String> {
        self.checkpoint();
        if let Err(e) = self.project.list_mut(sel.kind).put(&sel.id, json) {
            self.discard();
            return Err(e);
        }
        match sel.kind {
            Kind::Wall => {
                self.project.sync_wall_heights();
                self.project.clamp_openings_of(&sel.id);
            }
            Kind::Opening => {
                let wall_id = self.project.openings.iter().find(|o| o.id == sel.id).map(|o| o.wall_id.clone());
                if let Some(wall_id) = wall_id {
                    self.project.clamp_openings_of(&wall_id);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Delete a level with nothing on it. Says what is on it, or tied to it, where there is something.
    pub fn delete_level(&mut self, id: &str) -> Result<(), String> {
        let level = self.project.level(id).ok_or("There is no such level.")?.name.clone();
        if self.project.levels.len() < 2 {
            return Err("A project needs a level: this is its only one.".into());
        }
        let all = serde_json::to_value(&self.project).map_err(|e| e.to_string())?;
        let mut on = vec![];
        for (kind, list) in all.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k, v.as_array()?))) {
            let n = list.iter().filter(|e| ["levelId", "topLevel"].iter().any(|f| e[*f] == id)).count();
            if n > 0 {
                on.push(format!("{n} {kind}"));
            }
        }
        if !on.is_empty() {
            return Err(format!("\"{level}\" was not deleted: on it, or tied to it, are {}. Move or delete them first.", on.join(", ")));
        }
        self.checkpoint();
        self.project.levels.retain(|l| l.id != id);
        Ok(())
    }

    pub fn put_level(&mut self, id: &str, json: &str) -> Result<(), String> {
        let next: Level = serde_json::from_str(json).map_err(|e| format!("That change is not valid: {e}"))?;
        let at = self.project.levels.iter().position(|l| l.id == id).ok_or("That level is no longer in the project.")?;
        self.checkpoint();
        self.project.levels[at] = Level { id: id.to_string(), ..next };
        // Walls tied to a level follow it.
        self.project.sync_wall_heights();
        Ok(())
    }

    pub fn set_name(&mut self, name: &str) {
        self.checkpoint();
        self.project.name = name.to_string();
    }

    /// Add a material, or replace the one with its id.
    pub fn put_material(&mut self, json: &str) -> Result<(), String> {
        let m: Material = serde_json::from_str(json).map_err(|e| format!("That material is not valid: {e}"))?;
        self.checkpoint();
        match self.project.materials.iter_mut().find(|x| x.id == m.id) {
            Some(slot) => *slot = m,
            None => self.project.materials.push(m),
        }
        Ok(())
    }

    /// Delete a material. Elements painted with it go back to their type's material.
    pub fn delete_material(&mut self, id: &str) -> Result<(), String> {
        let name = self.project.material(id).ok_or("That material is no longer in the project.")?.name.clone();
        let (_, layers) = self.project.material_uses(id);
        if layers > 0 {
            let what = if layers == 1 { "a wall or floor type".to_string() } else { format!("{layers} type layers") };
            return Err(format!("{name} is a layer of {what}. Change those layers before deleting it."));
        }
        if self.project.materials.len() == 1 {
            return Err("A project needs at least one material.".into());
        }
        self.checkpoint();
        let p = &mut self.project;
        p.materials.retain(|m| m.id != id);
        let clear = |m: &mut Option<String>| {
            if m.as_deref() == Some(id) {
                *m = None;
            }
        };
        p.walls.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.slabs.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.columns.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.stairs.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.ramps.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.railings.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.components.iter_mut().for_each(|x| {
            clear(&mut x.material_id);
            clear(&mut x.second_material_id);
        });
        p.members.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.footings.iter_mut().for_each(|x| clear(&mut x.material_id));
        p.extrusions.iter_mut().for_each(|x| clear(&mut x.material_id));
        Ok(())
    }

    /// Add a wall or floor type, or replace the one with its id. Elements of the type take its thickness.
    pub fn put_type(&mut self, json: &str) -> Result<(), String> {
        let t: AssemblyType = serde_json::from_str(json).map_err(|e| format!("That type is not valid: {e}"))?;
        if t.layers.is_empty() {
            return Err("A type needs at least one layer.".into());
        }
        let id = t.id.clone();
        self.checkpoint();
        match self.project.types.iter_mut().find(|x| x.id == t.id) {
            Some(slot) => *slot = t,
            None => self.project.types.push(t),
        }
        self.project.sync_type_thickness(&id);
        Ok(())
    }

    /// How many elements use a type.
    pub fn type_uses(&self, id: &str) -> usize {
        let p = &self.project;
        let Some(ty) = p.types.iter().find(|t| t.id == id) else { return 0 };
        if ty.kind == "wall" {
            p.walls.iter().filter(|w| p.wall_type(w).is_some_and(|t| t.id == id)).count()
        } else {
            p.slabs.iter().filter(|s| s.type_id.as_deref() == Some(id)).count()
        }
    }

    pub fn delete_type(&mut self, id: &str) -> Result<(), String> {
        let ty = self.project.types.iter().find(|t| t.id == id).ok_or("That type is no longer in the project.")?.clone();
        let uses = self.type_uses(id);
        if uses > 0 {
            return Err(format!("{} is used by {uses} element{}. Change their type first.", ty.name, if uses == 1 { "" } else { "s" }));
        }
        if self.project.types.iter().filter(|t| t.kind == ty.kind).count() == 1 {
            return Err(format!("A project needs at least one {} type.", ty.kind));
        }
        self.checkpoint();
        self.project.types.retain(|t| t.id != id);
        Ok(())
    }

    // ---- commands on a selection --------------------------------------

    /// Delete elements, as one step. A wall takes its doors and windows; a tag goes with the element it names.
    pub fn delete(&mut self, sels: &[Sel]) {
        let sels = &self.free(sels)[..];
        if sels.is_empty() {
            return;
        }
        self.checkpoint();
        for sel in sels {
            self.project.list_mut(sel.kind).remove(&sel.id);
            if sel.kind == Kind::Wall {
                self.project.openings.retain(|o| o.wall_id != sel.id);
            }
        }
        for sel in sels {
            self.project.phasing.remove(&sel.id);
        }
        self.project.pinned.retain(|id| !sels.iter().any(|s| &s.id == id));
        for group in self.project.groups.iter_mut() {
            group.members.retain(|id| !sels.iter().any(|s| &s.id == id));
        }
        self.project.groups.retain(|g| g.members.len() >= 2);
        for sel in sels {
            self.project.option_of.remove(&sel.id);
            self.project.workset_of.remove(&sel.id);
            self.project.values.remove(&sel.id);
            self.project.data.remove(&sel.id);
        }
        let p = &self.project;
        let alive: Vec<bool> = p.tags.iter().map(|t| p.anchor(&t.target).is_some()).collect();
        let mut alive = alive.into_iter();
        self.project.tags.retain(|_| alive.next().unwrap_or(false));
    }

    /// Copy one element, the copy moved by (dx, dy). No checkpoint: callers group these.
    fn duplicate_one(&mut self, sel: &Sel, dx: f64, dy: f64) -> Option<Sel> {
        let json = self.project.list(sel.kind).json(&sel.id)?;
        let id = self.new_id(sel.kind.word());
        self.project.list_mut(sel.kind).push(&json, id.clone(), None).ok()?;
        let made = Sel::new(sel.kind, id.clone());
        match sel.kind {
            Kind::Opening => {
                // Along the same wall, clear of the original.
                let at = self.project.openings.iter().position(|o| o.id == id)?;
                let wall = self.project.wall(&self.project.openings[at].wall_id)?.clone();
                let o = &mut self.project.openings[at];
                o.offset = clamp_offset(&wall, o.offset + o.width + 0.2, o.width);
                return Some(made);
            }
            Kind::Wall => {
                let copies: Vec<Opening> = self.project.openings.iter().filter(|o| o.wall_id == sel.id).cloned().collect();
                for mut o in copies {
                    o.id = self.new_id(&o.kind.clone());
                    o.wall_id = id.clone();
                    self.project.openings.push(o);
                }
            }
            Kind::Room => {
                if let Some(r) = self.project.rooms.iter_mut().find(|r| r.id == id) {
                    r.name.push_str(" copy");
                }
            }
            Kind::Grid => {
                if let Some(g) = self.project.grids.iter_mut().find(|g| g.id == id) {
                    g.label.push('\'');
                }
            }
            _ => {}
        }
        self.project.list_mut(sel.kind).transform(&id, &|q| Point::new(q.x + dx, q.y + dy), false);
        Some(made)
    }

    /// Copy elements, the copies moved by (dx, dy). Returns the copies.
    pub fn duplicate(&mut self, sels: &[Sel], dx: f64, dy: f64) -> Vec<Sel> {
        self.checkpoint();
        let made: Vec<Sel> = sels.iter().filter_map(|sel| self.duplicate_one(sel, dx, dy)).collect();
        if made.is_empty() {
            self.discard();
        }
        made
    }

    /// Make `count` copies of each element in a row, each (dx, dy) from the last.
    pub fn array(&mut self, sels: &[Sel], count: u32, dx: f64, dy: f64) {
        self.checkpoint();
        for sel in sels {
            for i in 1..=count {
                self.duplicate_one(sel, dx * f64::from(i), dy * f64::from(i));
            }
        }
    }

    /// Turn ("rotate") or flip ("mirror-x", "mirror-y") elements about their shared middle.
    pub fn transform(&mut self, sels: &[Sel], how: &str) {
        let sels = &self.free(sels)[..];
        let anchors: Vec<Point> = sels.iter().filter_map(|s| self.project.anchor(s)).collect();
        if anchors.is_empty() {
            return;
        }
        let n = anchors.len() as f64;
        let c = Point::new(anchors.iter().map(|p| p.x).sum::<f64>() / n, anchors.iter().map(|p| p.y).sum::<f64>() / n);
        let f: Box<dyn Fn(Point) -> Point> = match how {
            // A quarter turn clockwise as seen in plan.
            "rotate" => Box::new(move |q| Point::new(c.x - (q.y - c.y), c.y + (q.x - c.x))),
            "mirror-x" => Box::new(move |q| Point::new(2.0 * c.x - q.x, q.y)),
            _ => Box::new(move |q| Point::new(q.x, 2.0 * c.y - q.y)),
        };
        self.checkpoint();
        for sel in sels {
            self.project.list_mut(sel.kind).transform(&sel.id, &*f, how == "rotate");
        }
    }

    /// Where a selection's middle is: the mean of its elements' anchors.
    fn middle_of(&self, sels: &[Sel]) -> Option<Point> {
        let anchors: Vec<Point> = sels.iter().filter_map(|s| self.project.anchor(s)).collect();
        let n = anchors.len() as f64;
        (!anchors.is_empty()).then(|| Point::new(anchors.iter().map(|p| p.x).sum::<f64>() / n, anchors.iter().map(|p| p.y).sum::<f64>() / n))
    }

    /// Turn elements by any angle (degrees, clockwise on the plan) about a point, or about their own middle.
    pub fn rotate_by(&mut self, sels: &[Sel], degrees: f64, about: Option<Point>) {
        let sels = &self.free(sels)[..];
        let Some(c) = about.or_else(|| self.middle_of(sels)) else { return };
        self.checkpoint();
        self.turn(sels, degrees, c);
    }

    fn turn(&mut self, sels: &[Sel], degrees: f64, c: Point) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let f = move |q: Point| Point::new(c.x + (q.x - c.x) * cos - (q.y - c.y) * sin, c.y + (q.x - c.x) * sin + (q.y - c.y) * cos);
        for sel in sels {
            self.project.list_mut(sel.kind).transform(&sel.id, &f, false);
            // What has a direction of its own turns with it.
            match sel.kind {
                Kind::Column => self.project.columns.iter_mut().filter(|x| x.id == sel.id).for_each(|x| x.rotation = (x.rotation + degrees).rem_euclid(360.0)),
                Kind::Component => self.project.components.iter_mut().filter(|x| x.id == sel.id).for_each(|x| x.rotation = (x.rotation + degrees).rem_euclid(360.0)),
                _ => {}
            }
        }
        let walls: Vec<String> = sels.iter().filter(|s| s.kind == Kind::Wall).map(|s| s.id.clone()).collect();
        walls.iter().for_each(|id| self.project.clamp_openings_of(id));
    }

    /// Mirror elements across the line through `a` and `b`. With `copy`, the originals stay and copies are mirrored. Returns what was mirrored.
    pub fn mirror_about(&mut self, sels: &[Sel], a: Point, b: Point, copy: bool) -> Vec<Sel> {
        let sels = self.free(sels);
        let len2 = (b.x - a.x).powi(2) + (b.y - a.y).powi(2);
        if sels.is_empty() || len2 < 1e-9 {
            return vec![];
        }
        self.checkpoint();
        let targets: Vec<Sel> = if copy { sels.iter().filter_map(|s| self.duplicate_one(s, 0.0, 0.0)).collect() } else { sels };
        let f = move |q: Point| {
            let t = ((q.x - a.x) * (b.x - a.x) + (q.y - a.y) * (b.y - a.y)) / len2;
            let foot = Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            Point::new(2.0 * foot.x - q.x, 2.0 * foot.y - q.y)
        };
        let axis = (b.y - a.y).atan2(b.x - a.x).to_degrees();
        for sel in &targets {
            self.project.list_mut(sel.kind).transform(&sel.id, &f, false);
            match sel.kind {
                Kind::Column => self.project.columns.iter_mut().filter(|x| x.id == sel.id).for_each(|x| x.rotation = (2.0 * axis - x.rotation).rem_euclid(360.0)),
                Kind::Component => self.project.components.iter_mut().filter(|x| x.id == sel.id).for_each(|x| x.rotation = (2.0 * axis - x.rotation).rem_euclid(360.0)),
                _ => {}
            }
        }
        targets
    }

    /// Make elements bigger or smaller about their shared middle: lines and boundaries stretch; thicknesses and sections stay.
    pub fn scale_by(&mut self, sels: &[Sel], factor: f64) {
        let sels = &self.free(sels)[..];
        let Some(c) = self.middle_of(sels) else { return };
        if !(factor > 0.001) {
            return;
        }
        self.checkpoint();
        let f = move |q: Point| Point::new(c.x + (q.x - c.x) * factor, c.y + (q.y - c.y) * factor);
        for sel in sels {
            self.project.list_mut(sel.kind).transform(&sel.id, &f, false);
        }
        let walls: Vec<String> = sels.iter().filter(|s| s.kind == Kind::Wall).map(|s| s.id.clone()).collect();
        walls.iter().for_each(|id| self.project.clamp_openings_of(id));
    }

    /// Copy elements round a centre: `count` in all, the original included, spread over `degrees`. Returns the copies.
    pub fn array_radial(&mut self, sels: &[Sel], centre: Point, count: u32, degrees: f64) -> Vec<Sel> {
        let sels = self.free(sels);
        if sels.is_empty() || count < 2 {
            return vec![];
        }
        self.checkpoint();
        // A full circle is shared out evenly; less than one runs from the original to the last copy.
        let step = if (degrees.abs() - 360.0).abs() < 1e-9 { degrees / f64::from(count) } else { degrees / f64::from(count - 1) };
        let mut made = vec![];
        for i in 1..count {
            let copies: Vec<Sel> = sels.iter().filter_map(|s| self.duplicate_one(s, 0.0, 0.0)).collect();
            self.turn(&copies, step * f64::from(i), centre);
            made.extend(copies);
        }
        made
    }

    /// Copy line elements (walls, railings and the like) `distance` metres to their left. Returns the copies.
    pub fn offset(&mut self, sels: &[Sel], distance: f64) -> Vec<Sel> {
        self.checkpoint();
        let mut made = vec![];
        for sel in sels {
            let Some((a, b)) = self.project.ends(sel) else { continue };
            let len = if a.distance(b) > 0.0 { a.distance(b) } else { 1.0 };
            let (dx, dy) = ((b.y - a.y) / len * distance, -(b.x - a.x) / len * distance);
            made.extend(self.duplicate_one(sel, dx, dy));
        }
        if made.is_empty() {
            self.discard();
        }
        made
    }

    /// Give elements a material, where their kind takes one. Returns how many took it.
    pub fn paint(&mut self, sels: &[Sel], material_id: &str) -> usize {
        if self.project.material(material_id).is_none() {
            return 0;
        }
        self.checkpoint();
        let painted = sels.iter().filter(|s| self.project.list_mut(s.kind).set_material(&s.id, Some(material_id.to_string()))).count();
        if painted == 0 {
            self.discard();
        }
        painted
    }

    /// Turn a wall end for end, which swaps its exterior and interior sides.
    pub fn flip_wall(&mut self, id: &str) {
        let Some(at) = self.project.walls.iter().position(|w| w.id == id) else { return };
        self.checkpoint();
        let w = &mut self.project.walls[at];
        let length = w.length();
        (w.ax, w.ay, w.bx, w.by) = (w.bx, w.by, w.ax, w.ay);
        for o in self.project.openings.iter_mut().filter(|o| o.wall_id == id) {
            o.offset = length - o.offset;
        }
    }

    /// Cut a wall in two, `distance` metres from its start. Its doors and
    /// windows stay with the half they are in. Returns the new second half's
    /// id, or None if the cut is too near an end.
    pub fn split_wall(&mut self, id: &str, distance: f64) -> Option<String> {
        let at = self.project.walls.iter().position(|w| w.id == id)?;
        let length = self.project.walls[at].length();
        if distance < 0.05 || distance > length - 0.05 {
            return None;
        }
        let new_id = self.new_id("wall");
        self.checkpoint();
        let wall = &mut self.project.walls[at];
        let t = distance / length;
        let mid = Point::new(wall.ax + (wall.bx - wall.ax) * t, wall.ay + (wall.by - wall.ay) * t);
        let mut second = wall.clone();
        second.id = new_id.clone();
        (second.ax, second.ay) = (mid.x, mid.y);
        (wall.bx, wall.by) = (mid.x, mid.y);
        self.project.walls.push(second);
        for o in self.project.openings.iter_mut().filter(|o| o.wall_id == id && o.offset > distance) {
            o.wall_id = new_id.clone();
            o.offset -= distance;
        }
        self.project.clamp_openings_of(id);
        self.project.clamp_openings_of(&new_id);
        Some(new_id)
    }

    /// Cut a wall in two at the point on it nearest `at`, to the nearest 50 mm.
    pub fn split_wall_at(&mut self, id: &str, at: Point) -> Option<String> {
        let wall = self.project.wall(id)?;
        let length = if wall.length() > 0.0 { wall.length() } else { 1.0 };
        let along = ((at.x - wall.ax) * (wall.bx - wall.ax) + (at.y - wall.ay) * (wall.by - wall.ay)) / length;
        self.split_wall(id, round_to(along, 0.05))
    }

    /// Extend or trim two walls to the corner where their lines cross. Each
    /// keeps the side it was clicked on.
    pub fn trim_walls(&mut self, first: &str, first_at: Point, second: &str, second_at: Point) -> Result<(), String> {
        let (a, b) = match (self.project.wall(first), self.project.wall(second)) {
            (Some(a), Some(b)) if first != second => (a.clone(), b.clone()),
            _ => return Err("Click two different walls.".into()),
        };
        let dir = |w: &Wall| {
            let len = if w.length() > 0.0 { w.length() } else { 1.0 };
            ((w.bx - w.ax) / len, (w.by - w.ay) / len)
        };
        let (u, v) = (dir(&a), dir(&b));
        let cross = u.0 * v.1 - u.1 * v.0;
        if cross.abs() < 0.02 {
            return Err("Parallel walls never meet, so they cannot be trimmed to a corner.".into());
        }
        // Where the two walls' lines cross.
        let t = ((b.ax - a.ax) * v.1 - (b.ay - a.ay) * v.0) / cross;
        let corner = Point::new(a.ax + u.0 * t, a.ay + u.1 * t);
        self.checkpoint();
        for (id, clicked) in [(first, first_at), (second, second_at)] {
            let Some(at) = self.project.walls.iter().position(|w| w.id == id) else { continue };
            let w = &mut self.project.walls[at];
            let len = if w.length() > 0.0 { w.length() } else { 1.0 };
            let along = |q: Point, w: &Wall| ((q.x - w.ax) * (w.bx - w.ax) + (q.y - w.ay) * (w.by - w.ay)) / len;
            let corner_at = along(corner, w);
            // The side that was clicked stays; the other end goes to the corner.
            if corner_at > along(clicked, w) {
                (w.bx, w.by) = (corner.x, corner.y);
            } else {
                (w.ax, w.ay) = (corner.x, corner.y);
                self.project.openings.iter_mut().filter(|o| o.wall_id == id).for_each(|o| o.offset -= corner_at);
            }
            self.project.clamp_openings_of(id);
        }
        Ok(())
    }

    /// Extend or trim a wall to another: its nearer end is put where its line meets the other wall's line.
    /// The other wall is the boundary and is left as it is.
    pub fn extend_wall(&mut self, wall: &str, boundary: &str) -> Result<(), String> {
        let (w, b) = match (self.project.wall(wall), self.project.wall(boundary)) {
            (Some(w), Some(b)) if wall != boundary => (w.clone(), b.clone()),
            _ => return Err("Select two different walls: the one to extend, then the one to extend it to.".into()),
        };
        if w.bulge.is_some() || b.bulge.is_some() {
            return Err("A curved wall cannot be extended this way.".into());
        }
        let (wl, bl) = (w.length().max(1e-9), b.length().max(1e-9));
        let (d, e) = (((w.bx - w.ax) / wl, (w.by - w.ay) / wl), ((b.bx - b.ax) / bl, (b.by - b.ay) / bl));
        let cross = d.0 * e.1 - d.1 * e.0;
        if cross.abs() < 0.02 {
            return Err("Those walls run the same way: they never meet.".into());
        }
        // Where the wall's line meets the boundary's, as a distance along the wall from its start.
        let t = ((b.ax - w.ax) * e.1 - (b.ay - w.ay) * e.0) / cross;
        let meet = Point::new(round_to(w.ax + d.0 * t, 1e-6), round_to(w.ay + d.1 * t, 1e-6));
        self.checkpoint();
        let at_start = t.abs() < (t - wl).abs();
        if let Some(x) = self.project.walls.iter_mut().find(|x| x.id == wall) {
            if at_start {
                (x.ax, x.ay) = (meet.x, meet.y);
            } else {
                (x.bx, x.by) = (meet.x, meet.y);
            }
        }
        // Doors and windows stay where they stand: measured from a start that has moved, their place moves the other way.
        if at_start {
            self.project.openings.iter_mut().filter(|o| o.wall_id == wall).for_each(|o| o.offset -= t);
        }
        self.project.clamp_openings_of(wall);
        Ok(())
    }

    /// Extend or trim any line (a beam, a duct, a pipe, a railing, a grid line) to another line: its nearer
    /// end is put where its own line meets the other's. The other is left as it is.
    pub fn extend_line(&mut self, line: &Sel, boundary: &Sel) -> Result<(), String> {
        if line.kind == Kind::Wall && boundary.kind == Kind::Wall {
            return self.extend_wall(&line.id, &boundary.id);
        }
        let (Some((a, b)), Some((c, d))) = (self.project.ends(line), self.project.ends(boundary)) else {
            return Err("Select two lines: the one to extend, then the one to extend it to.".into());
        };
        let (l, m) = (a.distance(b).max(1e-9), c.distance(d).max(1e-9));
        let (u, v) = (((b.x - a.x) / l, (b.y - a.y) / l), ((d.x - c.x) / m, (d.y - c.y) / m));
        let cross = u.0 * v.1 - u.1 * v.0;
        if cross.abs() < 0.02 {
            return Err("Those lines run the same way: they never meet.".into());
        }
        let t = ((c.x - a.x) * v.1 - (c.y - a.y) * v.0) / cross;
        let meet = Point::new(round_to(a.x + u.0 * t, 1e-6), round_to(a.y + u.1 * t, 1e-6));
        self.checkpoint();
        if t.abs() < (t - l).abs() {
            self.project.set_ends(line, meet, b);
        } else {
            self.project.set_ends(line, a, meet);
        }
        Ok(())
    }

    /// Cut a run of duct, pipe, tray or conduit into the lengths it is made in: each piece a run of its own,
    /// end to end, the last one what is left over. Returns the pieces.
    pub fn split_run(&mut self, sel: &Sel) -> Result<Vec<Sel>, String> {
        let Some(run) = self.project.members.iter().find(|m| m.id == sel.id && sel.kind == Kind::Member).cloned() else { return Err("Select a duct, pipe, tray or conduit.".into()) };
        let stock = match run.role.as_str() {
            "duct" => 1.5,
            "pipe" => 6.0,
            "tray" | "conduit" => 3.0,
            _ => return Err("Only ducts, pipes, trays and conduits are made in stock lengths.".into()),
        };
        let length = (run.bx - run.ax).hypot(run.by - run.ay);
        let pieces = (length / stock - 1e-9).ceil() as usize;
        if pieces < 2 {
            return Err("It is no longer than one stock length.".into());
        }
        self.checkpoint();
        let data = self.project.data.get(&run.id).cloned();
        let at = |x: f64| (run.ax + (run.bx - run.ax) * x / length, run.ay + (run.by - run.ay) * x / length, run.offset + run.rise * x / length);
        let mut made = vec![];
        for i in 0..pieces {
            let (from, to) = (stock * i as f64, (stock * (i + 1) as f64).min(length));
            let ((ax, ay, low), (bx, by, high)) = (at(from), at(to));
            let piece = crate::model::Member { id: if i == 0 { run.id.clone() } else { self.new_id(&run.role) }, ax, ay, bx, by, offset: low, rise: high - low, ..run.clone() };
            // Each piece stays on the run's system.
            if let (Some(d), true) = (&data, i > 0) {
                self.project.data.insert(piece.id.clone(), d.clone());
            }
            made.push(Sel::new(Kind::Member, &piece.id));
            if i == 0 {
                if let Some(first) = self.project.members.iter_mut().find(|m| m.id == run.id) {
                    *first = piece;
                }
            } else {
                self.project.members.push(piece);
            }
        }
        Ok(made)
    }

    /// What was copied, as a text to keep in a file: a group to load into another project.
    pub fn clipboard_export(&self) -> String {
        serde_json::to_string(&self.clipboard).unwrap_or_else(|_| "[]".into())
    }

    /// Take a text made by `clipboard_export` as what was copied: paste then puts it on a level, in the
    /// place it had. Returns how many elements it holds.
    pub fn clipboard_import(&mut self, json: &str) -> Result<usize, String> {
        let clips: Vec<Clip> = serde_json::from_str(json).map_err(|_| "That is not a group file.".to_string())?;
        if clips.is_empty() {
            return Err("That group file holds no elements.".into());
        }
        self.clipboard = clips;
        self.clipboard_level = String::new();
        self.pastes = 0;
        Ok(self.clipboard.len())
    }

    /// Move a wall sideways onto the line of a parallel wall.
    pub fn align_walls(&mut self, reference: &str, wall: &str) -> Result<(), String> {
        let (r, w) = match (self.project.wall(reference), self.project.wall(wall)) {
            (Some(r), Some(w)) if reference != wall => (r.clone(), w.clone()),
            _ => return Err("Click two different walls.".into()),
        };
        let unit = |w: &Wall| {
            let len = if w.length() > 0.0 { w.length() } else { 1.0 };
            ((w.bx - w.ax) / len, (w.by - w.ay) / len)
        };
        let (u, v) = (unit(&r), unit(&w));
        if (u.0 * v.1 - u.1 * v.0).abs() > 0.02 {
            return Err("Align needs two parallel walls.".into());
        }
        // How far the second wall sits to the side of the first wall's line.
        let side = -(w.ax - r.ax) * u.1 + (w.ay - r.ay) * u.0;
        self.checkpoint();
        self.project.walls.transform(wall, &|q| Point::new(q.x + u.1 * side, q.y - u.0 * side), false);
        Ok(())
    }

    // ---- clipboard ----------------------------------------------------

    /// Copy elements to the clipboard. Doors, windows and tags go with their wall or element, not alone.
    pub fn copy(&mut self, sels: &[Sel], level: &str) -> usize {
        let p = &self.project;
        self.clipboard = sels
            .iter()
            .filter(|s| s.kind != Kind::Opening && s.kind != Kind::Tag)
            .filter_map(|s| {
                let json = p.list(s.kind).json(&s.id)?;
                let openings = if s.kind == Kind::Wall { p.openings.iter().filter(|o| o.wall_id == s.id).cloned().collect() } else { vec![] };
                Some(Clip { kind: s.kind, id: s.id.clone(), json, openings })
            })
            .collect();
        self.clipboard_level = level.to_string();
        self.pastes = 0;
        self.clipboard.len()
    }

    /// Paste the clipboard onto a level. On the level it came from each paste
    /// steps aside; on another level it lands in the same place, which is how
    /// a floor is repeated upward. Returns what was pasted.
    pub fn paste(&mut self, level: &str) -> Vec<Sel> {
        if self.clipboard.is_empty() {
            return vec![];
        }
        let step = if level == self.clipboard_level {
            self.pastes += 1;
            0.5 * f64::from(self.pastes)
        } else {
            0.0
        };
        self.checkpoint();
        let clips: Vec<(Kind, String, String, Vec<Opening>)> =
            self.clipboard.iter().map(|c| (c.kind, c.id.clone(), c.json.clone(), c.openings.clone())).collect();
        let mut made = vec![];
        // What each copied element became, to copy the groups they were in.
        let mut became: Vec<(String, String)> = vec![];
        for (kind, old_id, json, openings) in clips {
            let id = self.new_id(kind.word());
            if self.project.list_mut(kind).push(&json, id.clone(), Some(level)).is_err() {
                continue;
            }
            self.project.list_mut(kind).transform(&id, &|q| Point::new(q.x + step, q.y + step), false);
            for mut o in openings.into_iter().filter(|o| o.wall_id == old_id) {
                o.id = self.new_id(&o.kind.clone());
                o.wall_id = id.clone();
                self.project.openings.push(o);
            }
            became.push((old_id, id.clone()));
            made.push(Sel::new(kind, id));
        }
        // Elements copied out of one group together are a group again.
        let copies: Vec<crate::model::Group> = self
            .project
            .groups
            .iter()
            .filter_map(|g| {
                let members: Vec<String> = became.iter().filter(|(old, _)| g.members.contains(old)).map(|(_, new)| new.clone()).collect();
                (members.len() >= 2).then(|| crate::model::Group { id: String::new(), name: format!("{} copy", g.name), members })
            })
            .collect();
        for mut group in copies {
            group.id = self.new_id("group");
            self.project.groups.push(group);
        }
        made
    }

    // ---- dragging -----------------------------------------------------

    /// Take hold of an element (or, with a `group` of several, all of them)
    /// at `from`. Nothing changes until the first [`Editor::drag_to`].
    pub fn drag_begin(&mut self, sel: Sel, part: Part, from: Point, group: Vec<Sel>, level: &str) {
        // A pinned element stays put, and is left behind when a group it is in is dragged.
        if self.project.pinned.contains(&sel.id) {
            self.drag = None;
            return;
        }
        let group = self.free(&group);
        let base = self.project.clone();
        let mut links = vec![];
        if sel.kind == Kind::Wall {
            if let Some(wall) = base.wall(&sel.id) {
                let moved: &[End] = match part {
                    Part::Body => &[End::A, End::B],
                    Part::A => &[End::A],
                    Part::B => &[End::B],
                    Part::Corner(_) => &[],
                };
                for &follows in moved {
                    let at = if follows == End::A { wall.a() } else { wall.b() };
                    for other in base.walls.iter().filter(|w| w.id != wall.id && w.level_id == wall.level_id) {
                        for (end, p) in [(End::A, other.a()), (End::B, other.b())] {
                            if p.distance(at) < 1e-6 {
                                links.push(Link { wall_id: other.id.clone(), end, follows });
                            }
                        }
                    }
                }
            }
        }
        let group = if group.len() > 1 && part == Part::Body { group } else { vec![] };
        self.drag = Some(Drag { sel, part, from, level: level.to_string(), base, links, group, moved: false });
    }

    /// Move what is being dragged so that the pointer, at `world`, still
    /// holds it. `free` turns snapping off; `reach` is how near a wall end
    /// has to be to snap to it, in metres.
    pub fn drag_to(&mut self, world: Point, free: bool, reach: f64) {
        let Some(mut drag) = self.drag.take() else { return };
        if !drag.moved {
            drag.moved = true;
            self.checkpoint();
        }
        self.apply_drag(&drag, world, free, reach);
        // A dimension dragged by hand lets go of the wall ends it was tied to.
        if drag.sel.kind == Kind::Dimension {
            if let Some(d) = self.project.dimensions.iter_mut().find(|d| d.id == drag.sel.id) {
                if !matches!(drag.part, Part::B) {
                    d.a_ref = None;
                }
                if !matches!(drag.part, Part::A) {
                    d.b_ref = None;
                }
            }
        }
        self.drag = Some(drag);
    }

    fn restore(&mut self, base: &Project, sel: &Sel) -> bool {
        match base.list(sel.kind).json(&sel.id) {
            Some(json) => self.project.list_mut(sel.kind).put(&sel.id, &json).is_ok(),
            None => false,
        }
    }

    fn apply_drag(&mut self, drag: &Drag, world: Point, free: bool, reach: f64) {
        let step = |v: f64| if free { v } else { round_to(v, GRID) };
        let (dx, dy) = (step(world.x - drag.from.x), step(world.y - drag.from.y));
        let shift = move |q: Point| Point::new(q.x + dx, q.y + dy);
        let mut skip: Vec<String> = vec![drag.sel.id.clone()];
        skip.extend(drag.links.iter().map(|l| l.wall_id.clone()));
        let corner = |p: &Project| if free { world } else { p.snap(&drag.level, world, true, None, &skip, reach) };
        let (sel, base) = (&drag.sel, &drag.base);

        if !drag.group.is_empty() {
            // Each one back to where it began, then all moved by the same amount.
            for one in &drag.group {
                if self.restore(base, one) {
                    self.project.list_mut(one.kind).transform(&one.id, &shift, false);
                }
            }
            return;
        }
        match sel.kind {
            Kind::Opening => {
                let Some(at) = self.project.openings.iter().position(|o| o.id == sel.id) else { return };
                let Some(wall) = self.project.wall(&self.project.openings[at].wall_id).cloned() else { return };
                let len = if wall.length() > 0.0 { wall.length() } else { 1.0 };
                let along = ((world.x - wall.ax) * (wall.bx - wall.ax) + (world.y - wall.ay) * (wall.by - wall.ay)) / len;
                let o = &mut self.project.openings[at];
                o.offset = clamp_offset(&wall, if free { along } else { round_to(along, 0.05) }, o.width);
            }
            Kind::Column | Kind::Component | Kind::Footing => {
                if self.restore(base, sel) {
                    self.project.list_mut(sel.kind).transform(&sel.id, &shift, false);
                }
            }
            Kind::Text | Kind::Tag => {
                // Annotations move freely.
                let (fx, fy) = (world.x - drag.from.x, world.y - drag.from.y);
                if self.restore(base, sel) {
                    self.project.list_mut(sel.kind).transform(&sel.id, &|q| Point::new(q.x + fx, q.y + fy), false);
                }
            }
            Kind::Slab | Kind::Room | Kind::Extrusion | Kind::Shaft | Kind::Detail | Kind::Topo => {
                if !self.restore(base, sel) {
                    return;
                }
                match drag.part {
                    Part::Corner(i) => {
                        let to = corner(&self.project);
                        if let Some(p) = self.project.corners_mut(sel).and_then(|pts| pts.get_mut(i)) {
                            *p = to;
                        }
                    }
                    _ => self.project.list_mut(sel.kind).transform(&sel.id, &shift, false),
                }
            }
            _ => {
                let Some((was_a, was_b)) = base.ends(sel) else { return };
                let (a, b) = match drag.part {
                    Part::A | Part::B => {
                        let to = corner(&self.project);
                        let other = if drag.part == Part::A { was_b } else { was_a };
                        if to.distance(other) < 0.05 {
                            return; // would collapse it
                        }
                        if drag.part == Part::A { (to, was_b) } else { (was_a, to) }
                    }
                    _ => (shift(was_a), shift(was_b)),
                };
                if !self.restore(base, sel) {
                    return;
                }
                self.project.set_ends(sel, a, b);
                if sel.kind != Kind::Wall {
                    return;
                }
                // Walls that met a dragged end keep meeting it, and doors and windows stay inside their walls.
                for link in &drag.links {
                    let Some(was) = base.wall(&link.wall_id) else { continue };
                    let (now, before) = if link.follows == End::A { (a, was_a) } else { (b, was_b) };
                    let Some(w) = self.project.walls.iter_mut().find(|w| w.id == link.wall_id) else { continue };
                    if link.end == End::A {
                        (w.ax, w.ay) = (was.ax + now.x - before.x, was.ay + now.y - before.y);
                    } else {
                        (w.bx, w.by) = (was.bx + now.x - before.x, was.by + now.y - before.y);
                    }
                }
                for id in &skip {
                    self.project.clamp_openings_of(id);
                }
            }
        }
    }

    /// Let go. True if anything moved (and so there is a step to undo).
    pub fn drag_end(&mut self) -> bool {
        self.drag.take().is_some_and(|d| d.moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A 4 × 3 room on one level, drawn clockwise from its top-left corner, with a door in the first wall.
    fn room() -> (Editor, String, Vec<String>) {
        let mut e = Editor::new("t");
        let level = e.project.levels[0].id.clone();
        let c = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 3.0), p(0.0, 3.0)];
        let walls: Vec<String> = (0..4).map(|i| e.add_wall(&level, c[i], c[(i + 1) % 4], None)).collect();
        e.add_opening(&walls[0], "door", 1.0, None);
        (e, level, walls)
    }

    #[test]
    fn every_command_is_one_step_of_undo() {
        let (mut e, level, walls) = room();
        let before = e.project.clone();
        e.add_column(&level, p(1.0, 1.0));
        e.flip_wall(&walls[0]);
        e.delete(&[Sel::new(Kind::Wall, &walls[1])]);
        assert!(e.undo() && e.undo() && e.undo());
        assert_eq!(e.project, before);
        assert!(e.redo() && e.redo() && e.redo() && !e.redo());
        assert_eq!(e.project.walls.len(), 3);
    }

    #[test]
    fn rooms_are_found_again_only_where_something_they_follow_has_changed() {
        let (mut e, level, walls) = room();
        let id = e.add_room_at(&level, p(1.0, 1.0)).unwrap();
        e.refresh_rooms();
        let area = |e: &Editor| crate::geometry::polygon_area(&e.project.rooms.iter().find(|r| r.id == id).unwrap().points);
        let was = area(&e);
        e.add_column(&level, p(1.0, 1.0));
        assert_eq!(e.refresh_rooms(), 0, "a column bounds no room");
        // A wall moved, by hand or through undo, is followed; so is a boundary somebody else set wrongly.
        for w in e.project.walls.iter_mut() {
            for x in [&mut w.ax, &mut w.bx] {
                if *x > 3.0 { *x += 1.0 }
            }
        }
        assert_eq!(e.refresh_rooms(), 1);
        assert!(area(&e) > was + 2.0);
        e.project.rooms[0].points.truncate(3);
        assert_eq!(e.refresh_rooms(), 1);
        e.project.walls.iter_mut().find(|w| w.id == walls[0]).unwrap().thickness += 0.2;
        assert_eq!(e.refresh_rooms(), 1);
        assert_eq!(e.refresh_rooms(), 0);
    }

    #[test]
    fn ids_are_unique_within_a_session() {
        let (e, _, walls) = room();
        let mut ids: Vec<&String> = walls.iter().collect();
        ids.push(&e.project.openings[0].id);
        ids.push(&e.project.levels[0].id);
        let total = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), total);
    }

    #[test]
    fn a_new_wall_takes_its_types_thickness_and_its_levels_height() {
        let (mut e, level, _) = room();
        let id = e.add_wall(&level, p(0.0, 5.0), p(4.0, 5.0), Some("cavity300"));
        let w = e.project.wall(&id).unwrap();
        assert!((w.thickness - 0.3).abs() < 1e-9);
        assert_eq!((w.height, w.type_id.as_deref()), (3.0, Some("cavity300")));
    }

    #[test]
    fn put_replaces_an_element_and_keeps_doors_inside_the_wall() {
        let (mut e, _, walls) = room();
        let sel = Sel::new(Kind::Wall, &walls[0]);
        let mut wall = e.project.wall(&walls[0]).unwrap().clone();
        wall.bx = 1.2; // now shorter than where the door was
        wall.id = "someone-else".into();
        e.put(&sel, &serde_json::to_string(&wall).unwrap()).unwrap();
        assert_eq!(e.project.wall(&walls[0]).unwrap().bx, 1.2, "the id in the JSON is ignored");
        assert!((e.project.openings[0].offset - 0.75).abs() < 1e-9);
        let steps = e.undo.len();
        assert!(e.put(&sel, "{\"nonsense\":true}").is_err());
        assert_eq!(e.undo.len(), steps, "a refused change leaves no step to undo");
    }

    #[test]
    fn deleting_a_wall_takes_its_doors_and_their_tags() {
        let (mut e, level, walls) = room();
        let door = Sel::new(Kind::Opening, &e.project.openings[0].id.clone());
        e.add_tag(&level, door, p(1.0, -1.0));
        e.add_tag(&level, Sel::new(Kind::Wall, &walls[2]), p(2.0, 4.0));
        e.delete(&[Sel::new(Kind::Wall, &walls[0])]);
        assert!(e.project.openings.is_empty());
        assert_eq!(e.project.tags.len(), 1, "only the tag of what is gone goes");
    }

    #[test]
    fn duplicating_a_wall_copies_its_doors() {
        let (mut e, _, walls) = room();
        let made = e.duplicate(&[Sel::new(Kind::Wall, &walls[0])], 0.5, 0.5);
        assert_eq!(made.len(), 1);
        let copy = e.project.wall(&made[0].id).unwrap();
        assert_eq!((copy.ax, copy.ay, copy.bx, copy.by), (0.5, 0.5, 4.5, 0.5));
        assert_eq!(e.project.openings.len(), 2);
        assert_eq!(e.project.openings[1].wall_id, made[0].id);
    }

    #[test]
    fn rotate_and_mirror_turn_about_the_shared_middle() {
        let (mut e, level, _) = room();
        let a = e.add_column(&level, p(1.0, 1.0));
        let b = e.add_column(&level, p(3.0, 1.0));
        let both = [Sel::new(Kind::Column, &a), Sel::new(Kind::Column, &b)];
        e.project.columns[0].depth = 0.5;
        e.transform(&both, "rotate");
        let cols = &e.project.columns;
        assert_eq!((cols[0].x, cols[0].y, cols[1].x, cols[1].y), (2.0, 0.0, 2.0, 2.0));
        assert_eq!((cols[0].width, cols[0].depth), (0.5, 0.3), "a quarter turn swaps width and depth");
        e.transform(&both, "mirror-y");
        assert_eq!((e.project.columns[0].y, e.project.columns[1].y), (2.0, 0.0));
    }

    #[test]
    fn offset_copies_a_line_to_its_left() {
        let (mut e, _, walls) = room();
        let made = e.offset(&[Sel::new(Kind::Wall, &walls[0])], 0.5);
        let copy = e.project.wall(&made[0].id).unwrap();
        // The first wall runs right, so its left is up the screen (negative y).
        assert_eq!((copy.ax, copy.ay, copy.bx, copy.by), (0.0, -0.5, 4.0, -0.5));
        let steps = e.undo.len();
        assert!(e.offset(&[Sel::new(Kind::Column, "none")], 1.0).is_empty());
        assert_eq!(e.undo.len(), steps);
    }

    #[test]
    fn splitting_a_wall_shares_out_its_doors() {
        let (mut e, _, walls) = room();
        e.add_opening(&walls[0], "window", 3.0, None);
        let second = e.split_wall(&walls[0], 2.0).unwrap();
        assert_eq!(e.project.wall(&walls[0]).unwrap().bx, 2.0);
        assert_eq!(e.project.wall(&second).unwrap().ax, 2.0);
        let door = &e.project.openings[0];
        let window = &e.project.openings[1];
        assert_eq!((door.wall_id.as_str(), door.offset), (walls[0].as_str(), 1.0));
        assert_eq!((window.wall_id.as_str(), window.offset), (second.as_str(), 1.0));
        assert!(e.split_wall(&walls[1], 0.01).is_none(), "too near the end");
    }

    #[test]
    fn trim_brings_two_walls_to_a_corner_keeping_the_clicked_sides() {
        let mut e = Editor::new("t");
        let level = e.project.levels[0].id.clone();
        let a = e.add_wall(&level, p(0.0, 0.0), p(3.0, 0.0), None); // stops short of x = 4
        let b = e.add_wall(&level, p(4.0, 1.0), p(4.0, 3.0), None); // stops short of y = 0
        e.trim_walls(&a, p(1.0, 0.0), &b, p(4.0, 2.0)).unwrap();
        let (wa, wb) = (e.project.wall(&a).unwrap(), e.project.wall(&b).unwrap());
        assert_eq!((wa.bx, wa.by), (4.0, 0.0));
        assert_eq!((wb.ax, wb.ay), (4.0, 0.0));
        let c = e.add_wall(&level, p(0.0, 5.0), p(3.0, 5.0), None);
        assert!(e.trim_walls(&a, p(1.0, 0.0), &c, p(1.0, 5.0)).unwrap_err().starts_with("Parallel"));
    }

    #[test]
    fn align_moves_a_parallel_wall_onto_the_reference_line() {
        let mut e = Editor::new("t");
        let level = e.project.levels[0].id.clone();
        let r = e.add_wall(&level, p(0.0, 2.0), p(4.0, 2.0), None);
        let w = e.add_wall(&level, p(6.0, 2.6), p(9.0, 2.6), None);
        e.align_walls(&r, &w).unwrap();
        let moved = e.project.wall(&w).unwrap();
        assert!((moved.ay - 2.0).abs() < 1e-9 && (moved.by - 2.0).abs() < 1e-9 && moved.ax == 6.0);
        let skew = e.add_wall(&level, p(0.0, 0.0), p(1.0, 1.0), None);
        assert_eq!(e.align_walls(&r, &skew).unwrap_err(), "Align needs two parallel walls.");
    }

    #[test]
    fn paste_on_another_level_lands_in_place_with_its_doors() {
        let (mut e, level, walls) = room();
        let upper = e.add_level();
        let sels: Vec<Sel> = walls.iter().map(|id| Sel::new(Kind::Wall, id)).collect();
        assert_eq!(e.copy(&sels, &level), 4);
        let pasted = e.paste(&upper);
        assert_eq!(pasted.len(), 4);
        let first = e.project.wall(&pasted[0].id).unwrap();
        assert_eq!((first.level_id.as_str(), first.ax, first.ay), (upper.as_str(), 0.0, 0.0));
        assert_eq!(e.project.openings.len(), 2);
        let again = e.paste(&level);
        assert_eq!(e.project.wall(&again[0].id).unwrap().ax, 0.5, "on its own level a paste steps aside");
    }

    #[test]
    fn a_type_change_resizes_its_walls_and_cannot_strand_them() {
        let (mut e, _, _) = room();
        let mut ty = e.project.types[0].clone();
        ty.layers[0].thickness = 0.3;
        e.put_type(&serde_json::to_string(&ty).unwrap()).unwrap();
        assert!(e.project.walls.iter().all(|w| w.thickness == 0.3));
        assert!(e.delete_type(&ty.id).unwrap_err().contains("used by 4 elements"));
        assert!(e.delete_material("plaster").unwrap_err().contains("is a layer of"));
        e.paint(&[Sel::new(Kind::Wall, &e.project.walls[0].id.clone())], "paint-blue");
        e.delete_material("paint-blue").unwrap();
        assert_eq!(e.project.walls[0].material_id, None, "a deleted paint comes off");
    }

    #[test]
    fn snapping_prefers_wall_ends_then_the_grid_and_locks_angles() {
        let (e, level, _) = room();
        let snap = |q, free, from| e.project.snap(&level, q, free, from, &[], 0.2);
        assert_eq!(snap(p(3.9, 0.1), true, None), p(4.0, 0.0), "a wall end within reach");
        assert_eq!(snap(p(2.04, 1.46), true, None), p(2.0, 1.5), "else the 100 mm grid");
        let locked = snap(p(2.0, 1.07), false, Some(p(1.0, 1.0)));
        assert!((locked.y - 1.0).abs() < 1e-9 && (locked.x - 2.0).abs() < 1e-9, "nearly level becomes level");
    }

    #[test]
    fn dragging_a_wall_end_takes_the_joined_wall_along_as_one_undo_step() {
        let (mut e, level, walls) = room();
        let before = e.project.clone();
        // The first wall's start is the last wall's end: the top-left corner.
        e.drag_begin(Sel::new(Kind::Wall, &walls[0]), Part::A, p(0.0, 0.0), vec![], &level);
        e.drag_to(p(-0.52, -0.31), false, 0.1);
        e.drag_to(p(-1.02, -0.49), false, 0.1);
        assert!(e.drag_end());
        let (first, last) = (e.project.wall(&walls[0]).unwrap(), e.project.wall(&walls[3]).unwrap());
        assert_eq!((first.ax, first.ay), (-1.0, -0.5));
        assert_eq!((last.bx, last.by), (-1.0, -0.5), "the wall that met it still meets it");
        assert_eq!((first.bx, first.by), (4.0, 0.0), "the other end stays");
        assert!(e.undo());
        assert_eq!(e.project, before);
        assert!(!e.can_undo() || e.undo.len() == 5, "the whole drag was one step");
    }

    #[test]
    fn dragging_a_body_moves_it_on_the_grid_and_a_door_slides_along_its_wall() {
        let (mut e, level, walls) = room();
        let col = e.add_column(&level, p(1.0, 1.0));
        e.drag_begin(Sel::new(Kind::Column, &col), Part::Body, p(1.0, 1.0), vec![], &level);
        e.drag_to(p(2.04, 1.52), false, 0.1);
        e.drag_end();
        assert_eq!((e.project.columns[0].x, e.project.columns[0].y), (2.0, 1.5));

        let door = e.project.openings[0].id.clone();
        e.drag_begin(Sel::new(Kind::Opening, &door), Part::Body, p(1.0, 0.0), vec![], &level);
        e.drag_to(p(9.0, 0.3), false, 0.1);
        e.drag_end();
        assert_eq!(e.project.openings[0].offset, 3.55, "stops at the end of the wall");
        assert_eq!(e.project.openings[0].wall_id, walls[0]);
    }

    #[test]
    fn a_group_drag_moves_every_element_by_the_same_amount() {
        let (mut e, level, _) = room();
        let a = Sel::new(Kind::Column, e.add_column(&level, p(1.0, 1.0)));
        let b = Sel::new(Kind::Column, e.add_column(&level, p(3.0, 1.0)));
        e.drag_begin(a.clone(), Part::Body, p(1.0, 1.0), vec![a, b], &level);
        e.drag_to(p(1.0, 2.0), false, 0.1);
        assert!(e.drag_end());
        assert_eq!((e.project.columns[0].y, e.project.columns[1].y), (2.0, 2.0));
        e.drag_begin(Sel::new(Kind::Column, "x"), Part::Body, p(0.0, 0.0), vec![], &level);
        assert!(!e.drag_end(), "a press with no move is not a change");
    }

    #[test]
    fn a_door_takes_its_types_size_and_a_curtain_wall_hosts_one_too() {
        let (mut e, level, walls) = room();
        let id = e.add_opening(&walls[2], "door", 2.0, Some("door-double-1500")).unwrap();
        let door = e.project.openings.iter().find(|o| o.id == id).unwrap();
        assert_eq!((door.width, door.height, door.type_id.as_deref()), (1.5, 2.1, Some("door-double-1500")));
        let window = e.add_opening(&walls[1], "window", 1.5, Some("no such type")).unwrap();
        let window = e.project.openings.iter().find(|o| o.id == window).unwrap();
        assert_eq!(window.type_id.as_deref(), Some("window-1200"), "an unknown type falls back to the first of its kind");
        let glass = e.add_curtain_wall(&level, p(0.0, 6.0), p(6.0, 6.0));
        assert!(e.project.wall(&glass).unwrap().curtain.is_some());
        // A curtain wall takes doors too: they stand in its grid.
        assert!(e.project.host(&level, p(3.0, 6.0), 0.9, 0.4).is_some());
        let draw = e.project.plan(&level);
        assert!(draw.iter().any(|d| matches!(d, crate::plan::Draw::Wall { curtain: true, ticks, .. } if ticks == &[0.0, 1.5, 3.0, 4.5, 6.0])));
        assert!(draw.iter().any(|d| matches!(d, crate::plan::Draw::Opening { leaves: 2, style, .. } if style == "swing")));
    }

    #[test]
    fn phases_say_what_is_new_existing_demolished_or_not_yet_there() {
        let (mut e, _, walls) = room();
        let wall = |i: usize| Sel::new(Kind::Wall, &walls[i]);
        let door = Sel::new(Kind::Opening, e.project.openings[0].id.clone());
        e.set_phase(&[wall(1)], "created", Some("new"));
        e.set_phase(&[wall(2)], "demolished", Some("new"));
        e.set_phase(&[wall(0)], "demolished", Some("existing"));
        let status = |e: &Editor, s: &Sel, phase: &str| e.project.phase_status(s, phase);
        assert_eq!(status(&e, &wall(3), "existing"), "new", "nothing said: built in the first phase");
        assert_eq!(status(&e, &wall(3), "new"), "existing");
        assert_eq!((status(&e, &wall(1), "existing"), status(&e, &wall(1), "new")), ("hidden", "new"));
        assert_eq!((status(&e, &wall(2), "existing"), status(&e, &wall(2), "new")), ("new", "demolished"));
        assert_eq!((status(&e, &wall(0), "existing"), status(&e, &wall(0), "new")), ("demolished", "hidden"));
        assert_eq!(status(&e, &door, "new"), "hidden", "a door goes with its wall");
        e.set_phase(&[wall(1)], "created", None);
        assert!(!e.project.phasing.contains_key(&walls[1]), "back to the default leaves nothing stored");
        e.set_phase(&[wall(3)], "created", Some("no such phase"));
        assert!(!e.project.phasing.contains_key(&walls[3]));
        // Removing a phase clears what pointed at it; deleting an element forgets its phasing.
        e.put_phases(r#"[{"id":"existing","name":"Existing"}]"#).unwrap();
        assert!(!e.project.phasing.contains_key(&walls[2]));
        assert!(e.project.phasing.contains_key(&walls[0]));
        e.delete(&[wall(0)]);
        assert!(e.project.phasing.is_empty());
        assert!(e.put_phases("[]").is_err());
    }

    #[test]
    fn grid_lines_are_numbered_up_the_plan_and_lettered_across() {
        let mut e = Editor::new("t");
        e.add_grid(p(0.0, 0.0), p(0.0, 5.0));
        e.add_grid(p(0.0, 0.0), p(5.0, 0.0));
        e.add_grid(p(2.0, 0.0), p(2.0, 5.0));
        let labels: Vec<&str> = e.project.grids.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, ["1", "A", "2"]);
    }

    #[test]
    fn a_projects_door_types_can_be_changed_added_and_removed() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let wall = e.add_wall(&level, Point::new(0.0, 0.0), Point::new(6.0, 0.0), None);
        let door = e.add_opening(&wall, "door", 3.0, Some("door-800")).unwrap();
        // Changing a type resizes the doors of that type.
        e.put_opening_type(r#"{"id":"door-800","kind":"door","name":"Narrow","width":0.7,"height":2.0,"sill":0,"leaves":1,"style":"swing"}"#).unwrap();
        assert_eq!(e.project.openings[0].width, 0.7);
        assert_eq!(e.project.opening_type("door", Some("door-800")).unwrap().name, "Narrow");
        // A type in use stays; a new one can come and go; a nameless one is refused.
        assert!(e.delete_opening_type("door-800").unwrap_err().contains("used by 1 door"));
        let before = e.project.opening_types.len();
        e.put_opening_type(r#"{"id":"mine","kind":"door","name":"Mine","width":1.1,"height":2.2,"sill":0,"leaves":1,"style":"swing"}"#).unwrap();
        assert_eq!(e.project.opening_types.len(), before + 1);
        e.delete_opening_type("mine").unwrap();
        assert!(e.put_opening_type(r#"{"id":"x","kind":"door","name":" ","width":1,"height":2,"sill":0,"leaves":1,"style":"swing"}"#).is_err());
        e.undo();
        e.undo();
        e.undo();
        assert_eq!(e.project.openings.iter().find(|o| o.id == door).unwrap().width, 0.8);
    }

    #[test]
    fn a_familys_formulas_place_its_boxes_from_its_parameters() {
        let mut e = Editor::new("t");
        let material = e.project.materials[0].id.clone();
        // A table: a top, and one leg whose place follows the width and an inset.
        let family = |rules: &str| {
            format!(
                r#"{{"id":"own-table","name":"Table","category":"Furniture","width":1.2,"depth":0.8,"height":0.75,"materialId":"{material}",
                "parts":[{{"x":0,"y":0.73,"z":0,"sx":1.2,"sy":0.04,"sz":0.8}},{{"x":0.5,"y":0.355,"z":0,"sx":0.05,"sy":0.71,"sz":0.05}}],
                "params":[{{"name":"inset","value":100}},{{"name":"leg","value":50}}],"rules":[{rules}]}}"#
            )
        };
        e.put_family(&family(r#"{"part":1,"field":"x","formula":"width / 2 - inset"},{"part":1,"field":"sx","formula":"leg"},{"part":0,"field":"sy","formula":"40"}"#)).unwrap();
        let f = e.project.families[0].clone();
        // At its own size: the leg 100 in from the edge. Twice as wide: still 100 in, and still 50 thick.
        let leg = |width: f64, own: &dyn Fn(&str) -> Option<f64>| f.built(width, 0.8, 0.75, own).unwrap()[1].clone();
        assert!((leg(1.2, &|_| None).x - 0.5).abs() < 1e-9);
        let wide = leg(2.4, &|_| None);
        assert!((wide.x - 1.1).abs() < 1e-9 && (wide.sx - 0.05).abs() < 1e-9, "{wide:?}");
        // The top stays 40 thick however tall the table; a component's own inset moves its leg.
        assert!((f.built(1.2, 0.8, 1.5, &|_| None).unwrap()[0].sy - 0.04).abs() < 1e-9);
        assert!((leg(1.2, &|name| (name == "inset").then_some(250.0)).x - 0.35).abs() < 1e-9);
        // What does not work is refused, with the reason.
        assert!(e.put_family(&family(r#"{"part":1,"field":"x","formula":"width / 2 - gap"}"#)).unwrap_err().contains("gap"));
        assert!(e.put_family(&family(r#"{"part":5,"field":"x","formula":"1"}"#)).is_err());
        assert!(e.put_family(&family(r#"{"part":1,"field":"sx","formula":"leg - 50"}"#)).is_err());
    }

    #[test]
    fn an_elliptical_wall_is_twelve_curved_walls_on_the_ellipse() {
        let mut e = Editor::new("t");
        let level = e.project.levels[0].id.clone();
        let ids = e.add_ellipse_walls(&level, Point::new(-4.0, 0.0), Point::new(4.0, 0.0), 5.0);
        assert_eq!((ids.len(), e.project.walls.len()), (12, 12));
        // Every point along every wall is on the ellipse, to within a few millimetres.
        let mut worst = 0.0_f64;
        for w in &e.project.walls {
            for p in crate::geometry::wall_arc(w).expect("each is curved") {
                worst = worst.max(((p.x / 4.0).powi(2) + (p.y / 2.5).powi(2)).sqrt().mul_add(1.0, -1.0).abs() * 2.5);
            }
        }
        assert!(worst < 0.02, "{worst}");
        // The walls join end to end, and the whole ellipse is one step to undo.
        assert!(e.project.walls.iter().enumerate().all(|(i, w)| w.b().distance(e.project.walls[(i + 1) % 12].a()) < 1e-9));
        e.undo();
        assert!(e.project.walls.is_empty());
        assert!(e.add_ellipse_walls(&level, Point::new(0.0, 0.0), Point::new(0.1, 0.0), 5.0).is_empty());
    }

    #[test]
    fn grading_levels_the_ground_inside_an_outline() {
        let mut e = Editor::new("t");
        let level = e.project.levels[0].id.clone();
        let corners = vec![Point::new(0.0, 0.0), Point::new(20.0, 0.0), Point::new(20.0, 10.0), Point::new(0.0, 10.0), Point::new(10.0, 5.0)];
        e.add_topo(&level, corners, vec![0.0, 0.0, 2.0, 2.0, 1.0]).unwrap();
        let plot = [Point::new(8.0, 3.0), Point::new(12.0, 3.0), Point::new(12.0, 7.0), Point::new(8.0, 7.0)];
        assert_eq!(e.grade_ground(&level, &plot, 0.5), 1);
        let t = &e.project.topos[0];
        // The point in the middle is brought to the height, and the plot's four corners are points at it.
        assert_eq!((t.points.len(), t.heights.len()), (9, 9));
        assert_eq!(t.heights[4], 0.5);
        for at in [Point::new(9.0, 4.0), Point::new(11.0, 6.0), Point::new(10.0, 5.0)] {
            assert!((crate::plan::topo_height(t, at).unwrap() - 0.5).abs() < 1e-9, "the ground is level across the plot");
        }
        assert_eq!(t.heights[..4], [0.0, 0.0, 2.0, 2.0], "and untouched beyond it");
        // Nothing to grade off the ground; and it is one step to undo.
        assert_eq!(e.grade_ground(&level, &[Point::new(50.0, 50.0), Point::new(51.0, 50.0), Point::new(51.0, 51.0)], 1.0), 0);
        e.undo();
        assert_eq!(e.project.topos[0].points.len(), 5);
    }

    #[test]
    fn a_shaft_is_an_element_like_any_other() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let id = e.add_shaft(&level, vec![Point::new(1.0, 1.0), Point::new(2.0, 1.0), Point::new(2.0, 2.0), Point::new(1.0, 2.0)]);
        let sel = Sel::new(Kind::Shaft, &id);
        assert_eq!(e.project.label(&sel).as_deref(), Some("Shaft 1"));
        assert_eq!(e.project.hit(&level, Point::new(1.5, 1.5), 0.1, 50.0, None, false), Some(sel.clone()));
        e.delete(&[sel]);
        assert!(e.project.shafts.is_empty());
    }

    #[test]
    fn a_pinned_element_is_not_deleted_turned_or_dragged() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let line = e.add_detail(&level, "line", vec![Point::new(0.0, 0.0), Point::new(2.0, 0.0)]);
        let cloud = e.add_detail(&level, "cloud", vec![Point::new(0.0, 0.0), Point::new(2.0, 0.0), Point::new(2.0, 1.0)]);
        let (line, cloud) = (Sel::new(Kind::Detail, &line), Sel::new(Kind::Detail, &cloud));
        assert_eq!(e.project.hit(&level, Point::new(1.0, 0.02), 0.1, 50.0, None, false), Some(line.clone()));
        e.set_pinned(&[line.clone()], true);
        e.delete(&[line.clone(), cloud.clone()]);
        assert_eq!(e.project.details.len(), 1, "the pinned line stays");
        e.transform(&[line.clone()], "rotate");
        e.drag_begin(line.clone(), Part::Body, Point::new(1.0, 0.0), vec![], &level);
        e.drag_to(Point::new(5.0, 5.0), true, 0.1);
        e.drag_end();
        assert_eq!(e.project.details[0].points[1], Point::new(2.0, 0.0));
        e.set_pinned(&[line.clone()], false);
        e.delete(&[line]);
        assert!(e.project.details.is_empty() && e.project.pinned.is_empty());
    }

    #[test]
    fn a_beam_system_fills_a_bay_and_walls_get_strip_foundations() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let bay = [Point::new(0.0, 0.0), Point::new(6.0, 0.0), Point::new(6.0, 3.0), Point::new(0.0, 3.0)];
        assert_eq!(e.add_beam_system(&level, &bay, 0.6), 11);
        // They span the 3 m side and are spaced along the 6 m one.
        assert!(e.project.members.iter().all(|m| m.role == "beam" && (m.by - m.ay).abs() == 3.0));
        let wall = e.add_wall(&level, Point::new(0.0, 5.0), Point::new(4.0, 5.0), None);
        assert_eq!(e.add_wall_foundations(&[Sel::new(Kind::Wall, &wall)]), 1);
        let strip = e.project.members.last().unwrap();
        assert!(strip.role == "strip" && strip.offset < 0.0 && strip.width > e.project.walls[0].thickness);
        e.undo();
        e.undo();
        e.undo();
        assert!(e.project.members.is_empty());
    }

    #[test]
    fn sheets_need_a_number_of_their_own_and_callouts_are_named() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let sheet = |n: &str| format!(r#"{{"id":"{n}","number":"{n}","name":"Plans","size":"A3","views":[{{"kind":"plan","target":"{level}"}},{{"kind":"legend"}}]}}"#);
        e.put_sheets(&format!("[{},{}]", sheet("A-101"), sheet("A-102"))).unwrap();
        assert_eq!(e.project.sheets[0].views.len(), 2);
        assert!(e.put_sheets(&format!("[{},{}]", sheet("A-101"), sheet("A-101"))).unwrap_err().contains("A-101"));
        e.put_revisions(r#"[{"id":"r1","number":"A","date":"2026-12-24","description":"For review"}]"#).unwrap();
        assert!(e.put_revisions(r#"[{"id":"r1","number":" ","date":"","description":""}]"#).is_err());
        let id = e.add_detail(&level, "callout", vec![Point::new(0.0, 0.0), Point::new(2.0, 0.0), Point::new(2.0, 2.0), Point::new(0.0, 2.0)]);
        assert_eq!(e.project.details.iter().find(|d| d.id == id).unwrap().name.as_deref(), Some("Callout 1"));
    }

    #[test]
    fn options_parameters_and_issues_are_kept_with_the_project() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let wall = Sel::new(Kind::Wall, &e.add_wall(&level, Point::new(0.0, 0.0), Point::new(4.0, 0.0), None));
        e.put_options(r#"[{"id":"a","name":"Scheme A"},{"id":"b","name":"Scheme B"}]"#).unwrap();
        e.set_option(&[wall.clone()], Some("b"));
        assert_eq!(e.project.option_of.get(&wall.id).map(String::as_str), Some("b"));
        e.put_parameters(r#"[{"id":"fr","name":"Fire rating","category":"wall","kind":"number"},{"id":"sup","name":"Supplier","category":"opening","kind":"text"}]"#).unwrap();
        e.set_value(&[wall.clone()], "fr", "60").unwrap();
        assert!(e.set_value(&[wall.clone()], "fr", "\"sixty\"").unwrap_err().contains("a number"));
        // A parameter for doors and windows does not land on a wall.
        e.set_value(&[wall.clone()], "sup", "\"Acme\"").unwrap();
        assert_eq!(e.project.values[&wall.id].len(), 1);
        let rows = crate::schedule::build_schedule(&e.project, "Project parameters").rows;
        assert_eq!(rows.len(), 1);
        // Taking an option or a parameter away takes what hung on it; deleting the element clears the rest.
        e.put_options(r#"[{"id":"a","name":"Scheme A"}]"#).unwrap();
        assert!(e.project.option_of.is_empty());
        e.put_issues(r#"[{"id":"i1","title":"Door clashes with column","status":"open"}]"#).unwrap();
        e.delete(&[wall]);
        assert!(e.project.values.is_empty() && e.project.issues.len() == 1);
    }

    #[test]
    fn a_projects_own_family_is_built_from_its_boxes_and_stretches() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let json = r#"{"id":"bench","name":"Bench","category":"Furniture","width":2.0,"depth":0.5,"height":0.5,"materialId":"hardwood",
            "parts":[{"x":0,"y":0.45,"z":0,"sx":2.0,"sy":0.1,"sz":0.5},{"x":-0.9,"y":0.2,"z":0,"sx":0.1,"sy":0.4,"sz":0.5},{"x":0.9,"y":0.2,"z":0,"sx":0.1,"sy":0.4,"sz":0.5}]}"#;
        e.put_family(json).unwrap();
        assert!(e.put_family(&json.replace("\"bench\"", "\"table\"")).unwrap_err().contains("built-in"));
        let id = e.add_component(&level, "bench", Point::new(1.0, 1.0)).unwrap();
        let c = e.project.components[0].clone();
        assert_eq!((c.width, c.height), (2.0, 0.5));
        assert_eq!(e.project.component_parts(&c).len(), 3);
        // Made twice as wide, its boxes are twice as wide and twice as far apart.
        e.project.components[0].width = 4.0;
        let parts = e.project.component_parts(&e.project.components[0]);
        assert_eq!((parts[0].sx, parts[2].x), (4.0, 1.8));
        assert_eq!(e.project.label(&Sel::new(Kind::Component, &id)).as_deref(), Some("Component 1"));
        assert!(e.delete_family("bench").unwrap_err().contains("used by 1 component"));
        e.delete(&[Sel::new(Kind::Component, &id)]);
        e.delete_family("bench").unwrap();
    }

    #[test]
    fn systems_and_engineering_data_hang_on_elements() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let duct = Sel::new(Kind::Member, &e.add_member(&level, "duct", Point::new(0.0, 0.0), Point::new(4.0, 0.0)));
        e.put_systems(r#"[{"id":"sa","name":"Supply air 1","kind":"supply air","design":400}]"#).unwrap();
        e.set_data(&[duct.clone()], "system", "\"sa\"").unwrap();
        assert!(e.set_data(&[duct.clone()], "system", "\"gone\"").is_err());
        e.set_data(&[duct.clone()], "rebar", r#"{"bars":4,"diameter":16,"links":150}"#).unwrap();
        assert!(e.set_data(&[duct.clone()], "rebar", r#"{"bars":4}"#).is_err());
        assert!(e.set_data(&[duct.clone()], "load", "-1").is_err());
        assert_eq!(e.project.data[&duct.id].len(), 2);
        // A system that is taken away leaves its elements in none; a deleted element leaves nothing behind.
        e.put_systems("[]").unwrap();
        assert!(!e.project.data[&duct.id].contains_key("system"));
        e.delete(&[duct]);
        assert!(e.project.data.is_empty());
    }

    #[test]
    fn a_mass_gives_floors_and_walls_and_a_void_cuts_a_floor() {
        let mut e = Editor::new("s");
        let ground = e.project.levels[0].id.clone();
        e.add_level();
        e.add_level();
        let outline = vec![Point::new(0.0, 0.0), Point::new(8.0, 0.0), Point::new(8.0, 6.0), Point::new(0.0, 6.0)];
        let id = e.add_extrusion(&ground, outline);
        let rise: f64 = e.project.levels.iter().map(|l| l.height).sum();
        let mass = e.project.extrusions.iter_mut().find(|x| x.id == id).unwrap();
        (mass.mass, mass.end) = (Some(true), rise);
        let sel = Sel::new(Kind::Extrusion, &id);
        assert_eq!(e.build_from_mass(&sel, "floors"), 3);
        assert_eq!(e.build_from_mass(&sel, "walls"), 12);
        e.undo();
        assert_eq!((e.project.slabs.len(), e.project.walls.len()), (3, 0), "the walls are one step to undo");
        // A curtain system round it, and a flat roof over its top level.
        assert_eq!(e.build_from_mass(&sel, "curtain"), 12);
        assert_eq!(e.project.walls.iter().filter(|w| w.curtain.is_some()).count(), 12);
        assert_eq!(e.build_from_mass(&sel, "roof"), 1);
        let roof = e.project.slabs.iter().find(|s| s.kind == "roof").unwrap();
        assert!(roof.pitch == 0.0 && roof.points.len() == 4);
        e.undo();
        e.undo();
        assert_eq!((e.project.slabs.len(), e.project.walls.len()), (3, 0), "and so are the curtain system and the roof");
        // A mass that narrows to half its size at the top gives each level a smaller floor.
        e.undo();
        e.project.extrusions.iter_mut().find(|x| x.id == id).unwrap().taper = Some(0.5);
        assert_eq!(e.build_from_mass(&sel, "floors"), 3);
        let area = |p: &[Point]| (0..p.len()).map(|i| p[i].x * p[(i + 1) % p.len()].y - p[(i + 1) % p.len()].x * p[i].y).sum::<f64>().abs() / 2.0;
        let areas: Vec<f64> = e.project.slabs.iter().map(|s| area(&s.points)).collect();
        assert!((areas[0] - 48.0).abs() < 1e-9 && areas[1] < areas[0] && areas[2] < areas[1], "{areas:?}");
        // Its four sloping faces each take a roof panel, whose head lies along the mass's top edge.
        assert_eq!(e.build_from_mass(&sel, "faces"), 4);
        let mass = e.project.extrusions.iter().find(|x| x.id == id).unwrap().clone();
        let tops = mass.points_at(1.0);
        for (i, panel) in e.project.extrusions.iter().filter(|x| x.tilt.is_some()).enumerate() {
            let head = panel.tilt_point([panel.points[3].x, 0.0, panel.points[3].y]);
            assert!((head[0] - tops[i].x).abs() < 1e-6 && (head[2] - tops[i].y).abs() < 1e-6 && (head[1] - rise).abs() < 1e-6, "panel {i}: {head:?} against {:?}", tops[i]);
        }
        e.undo();
        assert_eq!(e.project.extrusions.len(), 1, "the panels are one step to undo");
        // A third of the way up it is five sixths the size each way.
        assert!((areas[1] - 48.0 * (5.0_f64 / 6.0).powi(2)).abs() < 1e-6, "{areas:?}");
        // A void through the ground floor makes a hole in it.
        let void = e.add_extrusion(&ground, vec![Point::new(1.0, 1.0), Point::new(2.0, 1.0), Point::new(2.0, 2.0), Point::new(1.0, 2.0)]);
        let x = e.project.extrusions.iter_mut().find(|x| x.id == void).unwrap();
        (x.void, x.start, x.end) = (true, -0.5, 0.5);
        let holes: Vec<usize> = e.project.slabs.iter().map(|s| e.project.slab_holes(s).len()).collect();
        assert_eq!(holes.iter().sum::<usize>(), 1);
    }

    #[test]
    fn elements_turn_mirror_scale_and_array_round_a_centre() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let wall = Sel::new(Kind::Wall, &e.add_wall(&level, Point::new(0.0, 0.0), Point::new(4.0, 0.0), None));
        let column = Sel::new(Kind::Column, &e.add_column(&level, Point::new(2.0, 0.0)));
        let near = |p: Point, x: f64, y: f64| (p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9;
        e.rotate_by(&[wall.clone(), column.clone()], 30.0, Some(Point::new(0.0, 0.0)));
        assert!(near(e.project.walls[0].b(), 4.0 * 30f64.to_radians().cos(), 2.0));
        assert_eq!(e.project.columns[0].rotation, 30.0);
        e.undo();
        e.scale_by(&[wall.clone()], 2.0);
        assert!(near(e.project.walls[0].a(), -2.0, 0.0) && near(e.project.walls[0].b(), 6.0, 0.0));
        e.undo();
        // Mirrored across the line y = 1, keeping the original.
        let made = e.mirror_about(&[wall.clone()], Point::new(0.0, 1.0), Point::new(5.0, 1.0), true);
        assert_eq!((made.len(), e.project.walls.len()), (1, 2));
        assert!(near(e.project.walls[1].a(), 0.0, 2.0));
        e.undo();
        // Four columns round a centre: the three copies are a quarter turn apart.
        let copies = e.array_radial(&[column], Point::new(0.0, 0.0), 4, 360.0);
        assert_eq!(copies.len(), 3);
        assert!(near(Point::new(e.project.columns[1].x, e.project.columns[1].y), 0.0, 2.0));
        assert!(near(Point::new(e.project.columns[2].x, e.project.columns[2].y), -2.0, 0.0));
        e.undo();
        assert_eq!(e.project.columns.len(), 1);
    }

    #[test]
    fn runs_that_meet_get_fittings_and_a_brace_climbs_the_level() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let p = Point::new;
        e.add_member(&level, "duct", p(0.0, 0.0), p(4.0, 0.0));
        e.add_member(&level, "duct", p(4.0, 0.0), p(4.0, 3.0));
        e.add_member(&level, "duct", p(4.0, 3.0), p(8.0, 3.0));
        e.add_member(&level, "duct", p(4.0, 3.0), p(4.0, 6.0));
        e.add_member(&level, "pipe", p(4.0, 0.0), p(9.0, 0.0));
        let kinds: Vec<String> = e.project.fittings().into_iter().map(|f| f.kind).collect();
        // A corner, then a three-way meeting; the pipe that starts at the same corner is not a duct, so it joins nothing.
        assert_eq!(kinds, ["elbow", "tee"]);
        assert_eq!(crate::schedule::build_schedule(&e.project, "Fittings").rows.len(), 2);
        let id = e.add_member(&level, "brace", p(0.0, 5.0), p(3.0, 5.0));
        let brace = e.project.members.iter().find(|m| m.id == id).unwrap();
        assert!(brace.rise > 2.0 && brace.offset < 0.2);
    }

    #[test]
    fn a_truss_is_two_chords_and_diagonals_in_one_step() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let made = e.add_truss(&level, Point::new(0.0, 0.0), Point::new(8.0, 0.0), 1.0);
        assert_eq!(made, 10, "two chords and eight diagonals");
        let braces: Vec<&Member> = e.project.members.iter().filter(|m| m.role == "brace").collect();
        // Each diagonal ends where the next begins, at the other chord.
        assert!(braces.windows(2).all(|w| (w[0].offset + w[0].rise - w[1].offset).abs() < 1e-9 && (w[0].bx - w[1].ax).abs() < 1e-9));
        e.undo();
        assert!(e.project.members.is_empty());
    }

    #[test]
    fn a_room_placed_from_its_walls_follows_them() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let p = Point::new;
        for (a, b) in [(p(0.0, 0.0), p(6.0, 0.0)), (p(6.0, 0.0), p(6.0, 4.0)), (p(6.0, 4.0), p(0.0, 4.0)), (p(0.0, 4.0), p(0.0, 0.0))] {
            e.add_wall(&level, a, b, None);
        }
        e.add_room_at(&level, p(3.0, 2.0)).unwrap();
        let area = |e: &Editor| crate::geometry::polygon_area(&e.project.rooms[0].points);
        let before = area(&e);
        assert_eq!(e.refresh_rooms(), 0, "nothing has moved");
        // The east wall moves two metres out, and the walls that met it are stretched to it.
        for w in e.project.walls.iter_mut() {
            for x in [&mut w.ax, &mut w.bx] {
                if *x == 6.0 {
                    *x = 8.0;
                }
            }
        }
        assert_eq!(e.refresh_rooms(), 1);
        let t = e.project.walls[0].thickness;
        assert!((area(&e) - before - 2.0 * (4.0 - t)).abs() < 1e-6, "two metres wider: {} from {before}", area(&e));
        // With a wall gone the room is no longer enclosed: it keeps the boundary it had.
        e.project.walls.pop();
        let kept = area(&e);
        assert_eq!(e.refresh_rooms(), 0);
        assert_eq!(area(&e), kept);
    }

    #[test]
    fn annotations_on_views_are_kept_with_the_project_and_undone() {
        let mut e = Editor::new("s");
        e.put_view_marks(r#"[{"id":"a","view":"south","kind":"dim","ax":0,"ay":0,"bx":0,"by":3},
            {"id":"b","view":"section:gone","kind":"spot","ax":1,"ay":3},{"id":"c","view":"east","kind":"text","ax":1,"ay":1,"text":" "}]"#)
            .unwrap();
        assert_eq!(e.project.view_marks.len(), 1, "one on a view that is not there, and an empty text, are dropped");
        let saved = serde_json::to_string(&e.project).unwrap();
        assert!(saved.contains("\"viewMarks\""));
        assert_eq!(crate::parse::parse_project(&saved).unwrap().view_marks, e.project.view_marks);
        assert!(e.put_view_marks(r#"[{"id":"a","view":"south","kind":"arrow","ax":0,"ay":0}]"#).is_err());
        e.undo();
        assert!(e.project.view_marks.is_empty());
    }

    #[test]
    fn elements_belong_to_worksets_until_they_or_the_workset_go() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let a = Sel::new(Kind::Wall, &e.add_wall(&level, Point::new(0.0, 0.0), Point::new(4.0, 0.0), None));
        let b = Sel::new(Kind::Wall, &e.add_wall(&level, Point::new(0.0, 2.0), Point::new(4.0, 2.0), None));
        e.put_worksets(r#"[{"id":"shell","name":"Shell"},{"id":"fit-out","name":"Fit-out"}]"#).unwrap();
        e.set_workset(&[a.clone(), b.clone()], Some("shell"));
        e.set_workset(&[b.clone()], Some("nowhere"));
        assert_eq!(e.project.workset_of.len(), 2, "a workset that is not there changes nothing");
        e.delete(&[a]);
        assert_eq!(e.project.workset_of.len(), 1);
        e.put_worksets(r#"[{"id":"fit-out","name":"Fit-out"}]"#).unwrap();
        assert!(e.project.workset_of.is_empty());
        assert!(e.put_worksets(r#"[{"id":"x y","name":"Bad id"}]"#).is_err());
        e.set_workset(&[b.clone()], Some("fit-out"));
        e.set_workset(&[b], None);
        assert!(e.project.workset_of.is_empty());
    }

    #[test]
    fn a_locked_dimension_holds_the_walls_it_is_tied_to() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let p = Point::new;
        let ids: Vec<String> = [(p(0.0, 0.0), p(6.0, 0.0)), (p(6.0, 0.0), p(6.0, 4.0)), (p(6.0, 4.0), p(0.0, 4.0)), (p(0.0, 4.0), p(0.0, 0.0))]
            .into_iter()
            .map(|(a, b)| e.add_wall(&level, a, b, None))
            .collect();
        // The room's width, from the west wall's end to the east wall's start, across the plan.
        let end = |id: &str, end: &str| Some(crate::model::EndRef { id: id.to_string(), end: end.to_string() });
        e.project.dimensions.push(Dimension {
            id: "d".into(), level_id: level.clone(), ax: 0.0, ay: 0.0, bx: 6.0, by: 0.0, offset: 1.0,
            kind: Some("linear-h".into()), a_ref: end(&ids[3], "b"), b_ref: end(&ids[1], "a"), sweep: None, locked: None,
        });
        assert_eq!(e.solve_constraints(), 0, "not locked: nothing is held");
        // Locked at 8 metres: the east wall goes out whole, and the walls that met it stretch to it.
        e.project.dimensions[0].locked = Some(8.0);
        assert_eq!(e.solve_constraints(), 1);
        let w = |e: &Editor, i: usize| e.project.walls[i].clone();
        assert_eq!((w(&e, 1).ax, w(&e, 1).bx, w(&e, 0).bx, w(&e, 2).ax), (8.0, 8.0, 8.0, 8.0));
        assert_eq!(e.solve_constraints(), 0, "it holds");
        // The west wall is moved a metre in: the east wall follows, and the room is still 8 wide.
        for wall in e.project.walls.iter_mut() {
            for x in [&mut wall.ax, &mut wall.bx] {
                if *x == 0.0 {
                    *x = 1.0;
                }
            }
        }
        assert_eq!(e.solve_constraints(), 1);
        assert_eq!((w(&e, 3).ax, w(&e, 1).ax, w(&e, 1).bx), (1.0, 9.0, 9.0));
        // The east wall pushed out is put back.
        e.project.walls[1].ax = 12.0;
        e.project.walls[1].bx = 12.0;
        e.solve_constraints();
        assert_eq!((w(&e, 1).ax, w(&e, 1).bx), (9.0, 9.0));
    }

    #[test]
    fn walls_kept_equally_spaced_follow_the_outer_two() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let p = Point::new;
        let ids: Vec<String> = [0.0, 1.0, 5.0, 9.0].iter().map(|x| e.add_wall(&level, p(*x, 0.0), p(*x, 4.0), None)).collect();
        let sels: Vec<Sel> = ids.iter().map(|id| Sel::new(Kind::Wall, id)).collect();
        assert!(e.set_equal_spacing(&sels[..2]).is_err(), "two walls have nothing between them");
        e.set_equal_spacing(&sels).unwrap();
        let xs = |e: &Editor| e.project.walls.iter().map(|w| (w.ax, w.bx)).collect::<Vec<_>>();
        assert_eq!(xs(&e), [(0.0, 0.0), (3.0, 3.0), (6.0, 6.0), (9.0, 9.0)]);
        // The last wall goes out to 12: the two between spread to 4 and 8. A middle one pushed aside comes back.
        e.project.walls[3].ax = 12.0;
        e.project.walls[3].bx = 12.0;
        e.project.walls[1].ax = 1.0;
        e.project.walls[1].bx = 1.0;
        e.solve_constraints();
        assert_eq!(xs(&e), [(0.0, 0.0), (4.0, 4.0), (8.0, 8.0), (12.0, 12.0)]);
        // With a wall deleted the rest are still spread; released, they stay where they are put.
        e.delete(&sels[2..3]);
        e.solve_constraints();
        assert_eq!(xs(&e), [(0.0, 0.0), (6.0, 6.0), (12.0, 12.0)]);
        e.clear_equal_spacing(&sels[..1]);
        e.project.walls[1].ax = 2.0;
        e.project.walls[1].bx = 2.0;
        assert_eq!(e.solve_constraints(), 0);
    }

    #[test]
    fn a_batch_of_commands_is_one_undo_step() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        e.begin_batch();
        for i in 0..5 {
            e.add_wall(&level, Point::new(0.0, f64::from(i)), Point::new(4.0, f64::from(i)), None);
        }
        e.end_batch();
        assert_eq!(e.project.walls.len(), 5);
        assert!(e.undo());
        assert!(e.project.walls.is_empty() && !e.undo(), "one step took all five back");
        e.begin_batch();
        e.end_batch();
        assert!(!e.undo(), "an empty batch leaves no step");
    }

    #[test]
    fn elements_are_grouped_until_ungrouped_or_deleted() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let walls: Vec<Sel> = (0..4).map(|i| Sel::new(Kind::Wall, &e.add_wall(&level, Point::new(0.0, f64::from(i)), Point::new(4.0, f64::from(i)), None))).collect();
        assert!(e.group(&walls[..1], "").is_err());
        e.group(&walls[..3], "Core").unwrap();
        // One of them joins a new group: it leaves the first, which still has two.
        e.group(&walls[2..], "").unwrap();
        assert_eq!(e.project.groups.iter().map(|g| (g.name.as_str(), g.members.len())).collect::<Vec<_>>(), [("Core", 2), ("Group 2", 2)]);
        // A group left with one element by a deletion is no group.
        e.delete(&walls[3..]);
        assert_eq!(e.project.groups.len(), 1);
        // Pinning an element leaves it in its group.
        e.set_pinned(&walls[..1], true);
        assert_eq!(e.project.groups[0].members.len(), 2);
        assert_eq!(e.ungroup(&walls[..1]), 1);
        assert!(e.project.groups.is_empty());
        assert_eq!(e.ungroup(&walls[..1]), 0);
    }

    #[test]
    fn plan_views_are_kept_with_the_project() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        e.put_plan_views(&format!(
            r#"[{{"id":"v1","name":"Ground - structure","levelId":"{level}","kind":"structural","detail":"coarse","cutHeight":1.2,"hidden":["door","window"]}},
            {{"id":"v2","name":"Nowhere","levelId":"gone","kind":"floor"}}]"#
        ))
        .unwrap();
        assert_eq!(e.project.plan_views.len(), 1, "a view of a level that is not there is dropped");
        let saved = serde_json::to_string(&e.project).unwrap();
        assert_eq!(crate::parse::parse_project(&saved).unwrap().plan_views, e.project.plan_views);
        assert!(e.put_plan_views(r#"[{"id":"v","name":" ","levelId":"x","kind":"floor"}]"#).is_err());
    }

    #[test]
    fn a_group_copied_and_pasted_is_a_group_again() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let walls: Vec<Sel> = (0..3).map(|i| Sel::new(Kind::Wall, &e.add_wall(&level, Point::new(0.0, f64::from(i)), Point::new(4.0, f64::from(i)), None))).collect();
        e.group(&walls[..2], "Core").unwrap();
        e.copy(&walls, &level);
        let made = e.paste(&level);
        assert_eq!(made.len(), 3);
        // The two that were grouped are a new group; the third is on its own.
        assert_eq!(e.project.groups.len(), 2);
        let copy = &e.project.groups[1];
        assert!(copy.name == "Core copy" && copy.members == vec![made[0].id.clone(), made[1].id.clone()]);
    }

    #[test]
    fn points_snap_onto_reference_planes_and_grid_lines() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3},{"id":"u","name":"F","elevation":3,"height":3}],
            "details":[{"id":"r","levelId":"l","shape":"refplane","points":[{"x":0,"y":1.03},{"x":10,"y":1.03}]}],
            "grids":[{"id":"g","label":"1","ax":4.02,"ay":-5,"bx":4.02,"by":5}]}"#,
        )
        .unwrap();
        let near = |a: Point, x: f64, y: f64| (a.x - x).abs() < 1e-6 && (a.y - y).abs() < 1e-6;
        // Near the plane: onto it, on the grid along it. Near both: where they cross. Near neither: the plain grid.
        assert!(near(p.snap("l", Point::new(2.52, 1.1), true, None, &[], 0.2), 2.5, 1.03));
        assert!(near(p.snap("l", Point::new(4.1, 1.1), true, None, &[], 0.2), 4.02, 1.03));
        assert!(near(p.snap("l", Point::new(7.02, 3.01), true, None, &[], 0.2), 7.0, 3.0));
        // The plane is on its own level; the grid line is on every level.
        assert!(near(p.snap("u", Point::new(2.52, 1.1), true, None, &[], 0.2), 2.5, 1.1));
        assert!(near(p.snap("u", Point::new(4.1, 2.52), true, None, &[], 0.2), 4.02, 2.5));
    }

    #[test]
    fn a_wall_is_extended_or_trimmed_to_another() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let p = Point::new;
        let boundary = e.add_wall(&level, p(6.0, -2.0), p(6.0, 5.0), None);
        let short = e.add_wall(&level, p(0.0, 0.0), p(4.0, 0.0), None);
        let long = e.add_wall(&level, p(9.0, 3.0), p(1.0, 3.0), None);
        e.add_opening(&long, "door", 7.0, None);
        let door_at = |e: &Editor| {
            let (o, w) = (&e.project.openings[0], e.project.wall(&long).unwrap().clone());
            w.ax + (w.bx - w.ax) / w.length() * o.offset
        };
        let before = door_at(&e);
        // The short wall grows to the boundary; the long one, which passes it, is cut back to it at its start.
        e.extend_wall(&short, &boundary).unwrap();
        e.extend_wall(&long, &boundary).unwrap();
        let w = |id: &str| e.project.wall(id).unwrap();
        assert_eq!((w(&short).ax, w(&short).bx), (0.0, 6.0));
        assert_eq!((w(&long).ax, w(&long).bx), (6.0, 1.0));
        assert!((door_at(&e) - before).abs() < 1e-9, "its door stands where it stood");
        assert_eq!((w(&boundary).ay, w(&boundary).by), (-2.0, 5.0), "the boundary is left as it is");
        let parallel = e.add_wall(&level, p(0.0, 8.0), p(4.0, 8.0), None);
        assert!(e.extend_wall(&parallel, &short).is_err());
    }

    #[test]
    fn what_was_copied_goes_to_a_file_and_comes_back_in_another_project() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let wall = e.add_wall(&level, Point::new(0.0, 0.0), Point::new(4.0, 0.0), None);
        e.add_opening(&wall, "door", 2.0, None);
        e.copy(&[Sel::new(Kind::Wall, &wall)], &level);
        let file = e.clipboard_export();
        // Another project, another session.
        let mut other = Editor::new("t");
        let there = other.project.levels[0].id.clone();
        assert_eq!(other.clipboard_import(&file).unwrap(), 1);
        let made = other.paste(&there);
        assert_eq!((made.len(), other.project.walls.len(), other.project.openings.len()), (1, 1, 1));
        assert_eq!((other.project.walls[0].ax, other.project.walls[0].bx), (0.0, 4.0), "in the place it had");
        assert_eq!(other.project.openings[0].wall_id, other.project.walls[0].id);
        assert!(other.clipboard_import("nonsense").is_err());
    }

    #[test]
    fn a_wall_kept_on_a_grid_line_follows_it() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let p = Point::new;
        let wall = Sel::new(Kind::Wall, &e.add_wall(&level, p(0.4, 0.0), p(0.4, 5.0), None));
        let joined = e.add_wall(&level, p(0.4, 5.0), p(6.0, 5.0), None);
        let across = Sel::new(Kind::Wall, &joined);
        let grid = e.add_grid(p(0.0, -1.0), p(0.0, 6.0));
        assert!(e.set_aligned(&[across.clone()], Some(&grid)).is_err(), "a wall across the line cannot lie along it");
        // The wall goes onto the line, and the wall joined to it stretches to stay joined.
        e.set_aligned(&[wall.clone()], Some(&grid)).unwrap();
        let x = |e: &Editor, id: &str| (e.project.wall(id).unwrap().ax, e.project.wall(id).unwrap().bx);
        assert_eq!((x(&e, &wall.id), x(&e, &joined)), ((0.0, 0.0), (0.0, 6.0)));
        // The grid line moves: the wall goes with it. The wall is pushed off: it comes back.
        e.project.grids[0].ax = 1.5;
        e.project.grids[0].bx = 1.5;
        e.solve_constraints();
        assert_eq!(x(&e, &wall.id), (1.5, 1.5));
        e.project.walls[0].ax = 3.0;
        e.project.walls[0].bx = 3.0;
        e.solve_constraints();
        assert_eq!(x(&e, &wall.id), (1.5, 1.5));
        // Let go, it stays where it is put; with the grid line deleted there is nothing to keep to.
        e.set_aligned(&[wall.clone()], None).unwrap();
        assert!(e.project.aligned_to.is_empty());
    }

    #[test]
    fn a_symbol_is_made_from_drawn_lines_and_the_title_block_keeps_its_fields() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        // A triangle two metres long, drawn anywhere.
        let id = e.add_detail(&level, "region", vec![Point::new(10.0, 5.0), Point::new(12.0, 6.0), Point::new(10.0, 7.0)]);
        let symbol = e.make_symbol(&[Sel::new(Kind::Detail, &id)], "Flow").unwrap();
        let made = &e.project.symbols[0];
        assert_eq!((made.name.as_str(), made.lines.len()), ("Flow", 12));
        // From 0 to 1 along it, half its own length each side of its middle line.
        assert_eq!(made.lines[0..4], [0.0, -0.5, 1.0, 0.0]);
        assert!(e.make_symbol(&[], "x").is_err());
        e.project.details[0].style = Some(format!("own:{symbol}"));
        e.delete_symbol(&symbol);
        assert!(e.project.symbols.is_empty() && e.project.details[0].style.is_none());
        e.put_title_block(r#"{"client":" Acme Homes ","drawnBy":"","job":"24-017"}"#).unwrap();
        assert_eq!(e.project.title_block.len(), 2);
        assert_eq!(e.project.title_block["client"], "Acme Homes");
    }

    #[test]
    fn lines_extend_runs_split_and_a_locked_dimension_moves_a_column() {
        let mut e = Editor::new("s");
        let level = e.project.levels[0].id.clone();
        let p = Point::new;
        let beam = Sel::new(Kind::Member, &e.add_member(&level, "beam", p(0.0, 0.0), p(4.0, 0.0)));
        let duct = Sel::new(Kind::Member, &e.add_member(&level, "duct", p(6.0, -3.0), p(6.0, 4.0)));
        // The beam grows to the duct's line.
        e.extend_line(&beam, &duct).unwrap();
        assert_eq!(e.project.members[0].bx, 6.0);
        // Seven metres of duct in 1.5 m lengths: five pieces, the last a metre long, end to end.
        let pieces = e.split_run(&duct).unwrap();
        assert_eq!(pieces.len(), 5);
        let ducts: Vec<&crate::model::Member> = e.project.members.iter().filter(|m| m.role == "duct").collect();
        assert!((ducts[4].by - ducts[4].ay - 1.0).abs() < 1e-9 && ducts.windows(2).all(|w| (w[0].by - w[1].ay).abs() < 1e-9));
        assert!(e.split_run(&beam).is_err());
        // A dimension from a wall end to a column, locked: typing a length moves the column.
        let wall = e.add_wall(&level, p(0.0, 10.0), p(0.0, 14.0), None);
        let column = e.add_column(&level, p(5.0, 10.0));
        let end = |id: &str, end: &str| Some(crate::model::EndRef { id: id.to_string(), end: end.to_string() });
        e.project.dimensions.push(Dimension { id: "d".into(), level_id: level.clone(), ax: 0.0, ay: 10.0, bx: 5.0, by: 10.0, offset: 1.0, kind: Some("linear-h".into()), a_ref: end(&wall, "a"), b_ref: end(&column, "c"), sweep: None, locked: Some(7.5) });
        e.solve_constraints();
        assert_eq!(e.project.columns[0].x, 7.5);
    }
}
