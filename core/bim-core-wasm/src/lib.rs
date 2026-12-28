//! WebAssembly bindings of `bim-core`.
//!
//! Projects cross the boundary as the JSON the editor saves; geometry comes
//! back as flat arrays of numbers.

use bim_core::{geometry, ifc, library, model::Point, parse, schedule, Project};
use wasm_bindgen::prelude::*;

fn project(json: &str) -> Result<Project, JsError> {
    serde_json::from_str(json).map_err(|e| JsError::new(&format!("the project could not be read: {e}")))
}

/// Check a saved project and bring it up to date. Returns it as JSON; the
/// error says why the file cannot be opened.
#[wasm_bindgen(js_name = parseProject)]
pub fn parse_project(json: &str) -> Result<String, JsError> {
    let p = parse::parse_project(json).map_err(|e| JsError::new(&e))?;
    serde_json::to_string(&p).map_err(|e| JsError::new(&e.to_string()))
}

/// A new, empty project as JSON, its one level given this id.
#[wasm_bindgen(js_name = newProject)]
pub fn new_project(level_id: &str) -> String {
    serde_json::to_string(&parse::new_project(level_id)).unwrap_or_default()
}

/// The lists the interface offers (families, patterns, categories and so on), as JSON.
#[wasm_bindgen(js_name = library)]
pub fn library_json() -> String {
    library::library_json()
}

/// The version of the core, for the editor's About line.
#[wasm_bindgen(js_name = coreVersion)]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The project as an IFC4 STEP file. `stamp` is the file's timestamp; the two
/// seeds are random numbers from the page, which start the stream of GlobalIds.
#[wasm_bindgen(js_name = toIfc)]
pub fn to_ifc(project_json: &str, stamp: &str, seed_high: u32, seed_low: u32) -> Result<String, JsError> {
    Ok(ifc::to_ifc(&project(project_json)?, stamp, (u64::from(seed_high) << 32) | u64::from(seed_low)))
}

/// The same, with the shapes of an imported file for what is still drawn with them: `items` says in JSON what each
/// run of `positions` is (`[{"owner", "kind", "source", "color"?, "clear", "start", "count"}]`).
#[wasm_bindgen(js_name = toIfcDetailed)]
pub fn to_ifc_detailed(project_json: &str, stamp: &str, seed_high: u32, seed_low: u32, positions: &[f32], items: &str) -> Result<String, JsError> {
    let mut pieces: Vec<ifc::Detail> = serde_json::from_str(items).map_err(|e| JsError::new(&format!("the shapes could not be read: {e}")))?;
    for piece in &mut pieces {
        piece.points = positions.get(piece.start * 3..(piece.start + piece.count) * 3).unwrap_or_default().to_vec();
    }
    Ok(ifc::to_ifc_detailed(&project(project_json)?, stamp, (u64::from(seed_high) << 32) | u64::from(seed_low), pieces))
}

/// The names of the schedules, in the order to list them.
#[wasm_bindgen(js_name = scheduleNames)]
pub fn schedule_names() -> Vec<String> {
    schedule::SCHEDULES.iter().map(|s| s.to_string()).collect()
}

/// A schedule as JSON: `{ columns, rows, totals }`.
#[wasm_bindgen(js_name = buildSchedule)]
pub fn build_schedule(project_json: &str, name: &str) -> Result<String, JsError> {
    let built = schedule::build_schedule(&project(project_json)?, name);
    serde_json::to_string(&built).map_err(|e| JsError::new(&e.to_string()))
}

/// A schedule as CSV.
#[wasm_bindgen(js_name = scheduleCsv)]
pub fn schedule_csv(project_json: &str, name: &str) -> Result<String, JsError> {
    Ok(schedule::schedule_csv(&schedule::build_schedule(&project(project_json)?, name)))
}

/// A stair's steps as `[count, going, riser]`, for a run of `length` climbing `rise`.
#[wasm_bindgen(js_name = stairSteps)]
pub fn stair_steps(length: f64, rise: f64) -> Vec<f64> {
    let s = geometry::stair_steps(length, rise);
    vec![f64::from(s.count), s.going, s.riser]
}

/// A pitched roof's faces over a boundary given as `[x, y, x, y, …]`: nine
/// numbers a triangle, three corners of (plan x, height above the eaves, plan y).
#[wasm_bindgen(js_name = roofTriangles)]
pub fn roof_triangles(boundary: &[f64], pitch_degrees: f64) -> Vec<f64> {
    let points: Vec<Point> = boundary.chunks_exact(2).map(|c| Point { x: c[0], y: c[1] }).collect();
    geometry::roof_triangles(&points, pitch_degrees, false)
}

/// A regular polygon as `[x, y, …]`: `sides` corners on a circle about the centre through the corner given.
#[wasm_bindgen(js_name = regularPolygon)]
pub fn regular_polygon(cx: f64, cy: f64, px: f64, py: f64, sides: u32) -> Vec<f64> {
    geometry::regular_polygon(Point::new(cx, cy), Point::new(px, py), sides).iter().flat_map(|p| [p.x, p.y]).collect()
}

/// The boxes of a component: six numbers each, centre (x, y, z) then size (x, y, z).
#[wasm_bindgen(js_name = componentParts)]
pub fn component_parts(family: &str, width: f64, depth: f64, height: f64) -> Vec<f64> {
    geometry::component_parts(family, width, depth, height)
        .iter()
        .flat_map(|p| [p.x, p.y, p.z, p.sx, p.sy, p.sz])
        .collect()
}

// ---- the editor ---------------------------------------------------------

use bim_core::editor::Part;
use bim_core::model::{Kind, Sel};

fn kind(word: &str) -> Result<Kind, JsError> {
    serde_json::from_value(serde_json::Value::String(word.to_string()))
        .map_err(|_| JsError::new(&format!("there is no kind of element called {word}")))
}

fn sel(kind_word: &str, id: &str) -> Result<Sel, JsError> {
    Ok(Sel::new(kind(kind_word)?, id))
}

fn sels(json: &str) -> Result<Vec<Sel>, JsError> {
    serde_json::from_str(json).map_err(|e| JsError::new(&format!("the selection could not be read: {e}")))
}

fn points(flat: &[f64]) -> Vec<Point> {
    flat.chunks_exact(2).map(|c| Point::new(c[0], c[1])).collect()
}

fn refused(reason: String) -> JsError {
    JsError::new(&reason)
}

/// A project with its history, clipboard and the drag in progress. Every
/// change the interface makes to a project is a method here.
#[wasm_bindgen]
pub struct Editor {
    inner: bim_core::Editor,
    drawer: bim_core::drawing::Drawer,
}

#[wasm_bindgen]
impl Editor {
    /// A new editor on an empty project. `session` makes its ids unlike any other session's.
    #[wasm_bindgen(constructor)]
    pub fn new(session: &str) -> Editor {
        Editor { inner: bim_core::Editor::new(session), drawer: Default::default() }
    }

    /// The project as JSON, as the editor saves it.
    pub fn json(&self) -> String {
        serde_json::to_string(&self.inner.project).unwrap_or_default()
    }

    /// Open a saved project. Clears the history. The error says why a file cannot be opened.
    pub fn load(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.load(parse::parse_project(json).map_err(refused)?);
        Ok(())
    }

    // Working together: see bim_core::patch.

    /// Take the project as it stands as what the server has.
    pub fn share(&mut self) {
        self.inner.share();
    }
    /// Stop measuring against the server's copy.
    pub fn unshare(&mut self) {
        self.inner.unshare();
    }
    /// What was changed here and is not at the server yet, as a patch in JSON. Undefined when nothing was.
    #[wasm_bindgen(js_name = localChanges)]
    pub fn local_changes(&self) -> Option<String> {
        self.inner.local_changes().and_then(|p| serde_json::to_string(&p).ok())
    }
    /// A patch the server has accepted: `own` when it was made here.
    pub fn accept(&mut self, patch: &str, own: bool) -> Result<bool, JsError> {
        let patch = serde_json::from_str(patch).map_err(|e| JsError::new(&e.to_string()))?;
        self.inner.accept(&patch, own).map_err(refused)
    }
    /// Take in the server's whole copy, keeping what was done here since.
    #[wasm_bindgen(js_name = catchUp)]
    pub fn catch_up(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.catch_up(parse::parse_project(json).map_err(refused)?).map_err(refused)
    }
    /// Go back to what the server has: a change made here was refused.
    #[wasm_bindgen(js_name = giveWay)]
    pub fn give_way(&mut self) -> Result<(), JsError> {
        self.inner.give_way().map_err(refused)
    }

    /// Start over with an empty project.
    pub fn reset(&mut self) {
        self.inner.reset();
    }

    pub fn undo(&mut self) -> bool {
        self.inner.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.inner.redo()
    }
    #[wasm_bindgen(js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.inner.can_undo()
    }
    #[wasm_bindgen(js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.inner.can_redo()
    }

    // Adding. Each returns the new element's id.

    #[wasm_bindgen(js_name = addWall)]
    pub fn add_wall(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64, type_id: Option<String>) -> String {
        self.inner.add_wall(level, Point::new(ax, ay), Point::new(bx, by), type_id.as_deref())
    }
    #[wasm_bindgen(js_name = addOpening)]
    pub fn add_opening(&mut self, wall_id: &str, kind: &str, offset: f64, type_id: Option<String>) -> Option<String> {
        self.inner.add_opening(wall_id, kind, offset, type_id.as_deref())
    }
    #[wasm_bindgen(js_name = addCurtainWall)]
    pub fn add_curtain_wall(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_curtain_wall(level, Point::new(ax, ay), Point::new(bx, by))
    }
    /// `boundary` is `[x, y, x, y, …]`.
    #[wasm_bindgen(js_name = addSlab)]
    pub fn add_slab(&mut self, level: &str, kind: &str, boundary: &[f64], floor_type: Option<String>) -> String {
        self.inner.add_slab(level, kind, points(boundary), floor_type.as_deref())
    }
    #[wasm_bindgen(js_name = addColumn)]
    pub fn add_column(&mut self, level: &str, x: f64, y: f64) -> String {
        self.inner.add_column(level, Point::new(x, y))
    }
    #[wasm_bindgen(js_name = addStair)]
    pub fn add_stair(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_stair(level, Point::new(ax, ay), Point::new(bx, by))
    }
    #[wasm_bindgen(js_name = addRoom)]
    pub fn add_room(&mut self, level: &str, boundary: &[f64]) -> String {
        self.inner.add_room(level, points(boundary))
    }
    #[wasm_bindgen(js_name = addGrid)]
    pub fn add_grid(&mut self, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_grid(Point::new(ax, ay), Point::new(bx, by))
    }
    #[wasm_bindgen(js_name = addDimension)]
    pub fn add_dimension(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_dimension(level, Point::new(ax, ay), Point::new(bx, by))
    }
    /// `kind` is "linear", "radial", "spot" or "angular" (which also needs the end of its second arm).
    #[wasm_bindgen(js_name = addDimensionOf)]
    #[allow(clippy::too_many_arguments)]
    pub fn add_dimension_of(&mut self, level: &str, kind: &str, ax: f64, ay: f64, bx: f64, by: f64, cx: Option<f64>, cy: Option<f64>) -> Result<String, JsError> {
        let c = cx.zip(cy).map(|(x, y)| Point::new(x, y));
        self.inner.add_dimension_of(level, kind, Point::new(ax, ay), Point::new(bx, by), c).map_err(refused)
    }
    #[wasm_bindgen(js_name = addText)]
    pub fn add_text(&mut self, level: &str, x: f64, y: f64) -> String {
        self.inner.add_text(level, Point::new(x, y))
    }
    #[wasm_bindgen(js_name = addTag)]
    pub fn add_tag(&mut self, level: &str, target_kind: &str, target_id: &str, x: f64, y: f64) -> Result<String, JsError> {
        Ok(self.inner.add_tag(level, sel(target_kind, target_id)?, Point::new(x, y)))
    }
    #[wasm_bindgen(js_name = addRailing)]
    pub fn add_railing(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_railing(level, Point::new(ax, ay), Point::new(bx, by))
    }
    #[wasm_bindgen(js_name = addRamp)]
    pub fn add_ramp(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_ramp(level, Point::new(ax, ay), Point::new(bx, by))
    }
    #[wasm_bindgen(js_name = addComponent)]
    pub fn add_component(&mut self, level: &str, family: &str, x: f64, y: f64) -> Option<String> {
        self.inner.add_component(level, family, Point::new(x, y))
    }
    /// `role` is "beam", "duct" or "pipe".
    #[wasm_bindgen(js_name = addMember)]
    pub fn add_member(&mut self, level: &str, role: &str, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_member(level, role, Point::new(ax, ay), Point::new(bx, by))
    }
    /// Fill the box around a boundary with beams. Returns how many were made.
    #[wasm_bindgen(js_name = addBeamSystem)]
    pub fn add_beam_system(&mut self, level: &str, boundary: &[f64], spacing: f64) -> usize {
        self.inner.add_beam_system(level, &points(boundary), spacing)
    }
    /// A strip foundation under each selected wall. Returns how many were made.
    #[wasm_bindgen(js_name = addWallFoundations)]
    pub fn add_wall_foundations(&mut self, selection: &str) -> Result<usize, JsError> {
        Ok(self.inner.add_wall_foundations(&sels(selection)?))
    }
    /// A truss between two points, `depth` metres deep. Returns how many members it is made of.
    #[wasm_bindgen(js_name = addTruss)]
    pub fn add_truss(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64, depth: f64) -> usize {
        self.inner.add_truss(level, Point::new(ax, ay), Point::new(bx, by), depth)
    }
    #[wasm_bindgen(js_name = addFooting)]
    pub fn add_footing(&mut self, level: &str, x: f64, y: f64) -> String {
        self.inner.add_footing(level, Point::new(x, y))
    }
    #[wasm_bindgen(js_name = addExtrusion)]
    pub fn add_extrusion(&mut self, level: &str, boundary: &[f64]) -> String {
        self.inner.add_extrusion(level, points(boundary))
    }
    /// `shape` is "line", "region", "mask" or "cloud".
    #[wasm_bindgen(js_name = addDetail)]
    pub fn add_detail(&mut self, level: &str, shape: &str, boundary: &[f64]) -> String {
        self.inner.add_detail(level, shape, points(boundary))
    }
    /// A toposurface from `[x, y, height, …]`, three numbers a point.
    /// An elliptical wall round a long axis from (ax, ay) to (bx, by), `short` across. Returns how many walls it is made of.
    #[wasm_bindgen(js_name = addEllipseWalls)]
    pub fn add_ellipse_walls(&mut self, level: &str, ax: f64, ay: f64, bx: f64, by: f64, short: f64) -> usize {
        self.inner.add_ellipse_walls(level, Point::new(ax, ay), Point::new(bx, by), short).len()
    }
    /// Grade the ground inside an outline (x, y pairs) to a height above the level. Returns how many toposurfaces changed.
    #[wasm_bindgen(js_name = gradeGround)]
    pub fn grade_ground(&mut self, level: &str, xy: &[f64], height: f64) -> usize {
        let outline: Vec<Point> = xy.chunks_exact(2).map(|c| Point::new(c[0], c[1])).collect();
        self.inner.grade_ground(level, &outline, height)
    }
    #[wasm_bindgen(js_name = addTopo)]
    pub fn add_topo(&mut self, level: &str, xyz: &[f64]) -> Result<String, JsError> {
        let points = xyz.chunks_exact(3).map(|c| Point::new(c[0], c[1])).collect();
        let heights = xyz.chunks_exact(3).map(|c| c[2]).collect();
        self.inner.add_topo(level, points, heights).map_err(refused)
    }
    /// The room around a point, found from the walls. Refused if the point is not enclosed.
    #[wasm_bindgen(js_name = addRoomAt)]
    pub fn add_room_at(&mut self, level: &str, x: f64, y: f64) -> Result<String, JsError> {
        self.inner.add_room_at(level, Point::new(x, y)).map_err(refused)
    }
    /// The boundary a room placed at a point would get, as `[x, y, …]`; empty if it is not enclosed.
    #[wasm_bindgen(js_name = roomBoundaryAt)]
    pub fn room_boundary_at(&self, level: &str, x: f64, y: f64) -> Vec<f64> {
        self.inner.project.room_boundary_at(level, Point::new(x, y)).unwrap_or_default().iter().flat_map(|p| [p.x, p.y]).collect()
    }
    /// Keep every locked dimension at its length by moving the walls it is tied to. Returns how many were put right.
    #[wasm_bindgen(js_name = extendWall)]
    pub fn extend_wall(&mut self, wall: &str, boundary: &str) -> Result<(), JsError> {
        self.inner.extend_wall(wall, boundary).map_err(refused)
    }
    #[wasm_bindgen(js_name = clipboardExport)]
    pub fn clipboard_export(&self) -> String {
        self.inner.clipboard_export()
    }
    #[wasm_bindgen(js_name = clipboardImport)]
    pub fn clipboard_import(&mut self, json: &str) -> Result<usize, JsError> {
        self.inner.clipboard_import(json).map_err(refused)
    }
    /// Set a schedule's own columns: headings with formulas over its other columns.
    #[wasm_bindgen(js_name = putScheduleColumns)]
    pub fn put_schedule_columns(&mut self, schedule: &str, json: &str) -> Result<(), JsError> {
        self.inner.put_schedule_columns(schedule, json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putKeynotes)]
    pub fn put_keynotes(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_keynotes(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = extendLine)]
    pub fn extend_line(&mut self, line: &str, boundary: &str) -> Result<(), JsError> {
        let (a, b) = (sels(line)?, sels(boundary)?);
        match (a.first(), b.first()) {
            (Some(a), Some(b)) => self.inner.extend_line(a, b).map_err(refused),
            _ => Err(JsError::new("Select two lines.")),
        }
    }
    #[wasm_bindgen(js_name = splitRun)]
    pub fn split_run(&mut self, selection: &str) -> Result<String, JsError> {
        let picked = sels(selection)?;
        let Some(first) = picked.first() else { return Err(JsError::new("Select a run.")) };
        let made = self.inner.split_run(first).map_err(refused)?;
        Ok(serde_json::to_string(&made).unwrap_or_else(|_| "[]".into()))
    }
    #[wasm_bindgen(js_name = putTitleBlock)]
    pub fn put_title_block(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_title_block(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = makeSymbol)]
    pub fn make_symbol(&mut self, selection: &str, name: &str) -> Result<String, JsError> {
        self.inner.make_symbol(&sels(selection)?, name).map_err(refused)
    }
    #[wasm_bindgen(js_name = deleteSymbol)]
    pub fn delete_symbol(&mut self, id: &str) {
        self.inner.delete_symbol(id);
    }
    #[wasm_bindgen(js_name = putPlanViews)]
    pub fn put_plan_views(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_plan_views(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = group)]
    pub fn group(&mut self, selection: &str, name: &str) -> Result<String, JsError> {
        self.inner.group(&sels(selection)?, name).map_err(refused)
    }
    #[wasm_bindgen(js_name = ungroup)]
    pub fn ungroup(&mut self, selection: &str) -> Result<usize, JsError> {
        Ok(self.inner.ungroup(&sels(selection)?))
    }
    #[wasm_bindgen(js_name = beginBatch)]
    pub fn begin_batch(&mut self) {
        self.inner.begin_batch();
    }
    #[wasm_bindgen(js_name = endBatch)]
    pub fn end_batch(&mut self) {
        self.inner.end_batch();
    }
    #[wasm_bindgen(js_name = setEqualSpacing)]
    pub fn set_equal_spacing(&mut self, selection: &str) -> Result<(), JsError> {
        self.inner.set_equal_spacing(&sels(selection)?).map_err(refused)
    }
    #[wasm_bindgen(js_name = setAligned)]
    pub fn set_aligned(&mut self, selection: &str, grid: Option<String>) -> Result<(), JsError> {
        self.inner.set_aligned(&sels(selection)?, grid.as_deref()).map_err(refused)
    }
    #[wasm_bindgen(js_name = clearEqualSpacing)]
    pub fn clear_equal_spacing(&mut self, selection: &str) -> Result<(), JsError> {
        self.inner.clear_equal_spacing(&sels(selection)?);
        Ok(())
    }
    #[wasm_bindgen(js_name = solveConstraints)]
    pub fn solve_constraints(&mut self) -> usize {
        self.inner.solve_constraints()
    }
    /// Find again the boundary of every room placed from its walls. Returns how many changed.
    #[wasm_bindgen(js_name = refreshRooms)]
    pub fn refresh_rooms(&mut self) -> usize {
        self.inner.refresh_rooms()
    }
    #[wasm_bindgen(js_name = addShaft)]
    pub fn add_shaft(&mut self, level: &str, boundary: &[f64]) -> String {
        self.inner.add_shaft(level, points(boundary))
    }
    #[wasm_bindgen(js_name = addSection)]
    pub fn add_section(&mut self, ax: f64, ay: f64, bx: f64, by: f64) -> String {
        self.inner.add_section(Point::new(ax, ay), Point::new(bx, by))
    }
    #[wasm_bindgen(js_name = addLevel)]
    pub fn add_level(&mut self) -> String {
        self.inner.add_level()
    }

    // Changing.

    /// Replace an element with the one in `json`; its id stays.
    pub fn put(&mut self, kind_word: &str, id: &str, json: &str) -> Result<(), JsError> {
        self.inner.put(&sel(kind_word, id)?, json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putLevel)]
    pub fn put_level(&mut self, id: &str, json: &str) -> Result<(), JsError> {
        self.inner.put_level(id, json).map_err(refused)
    }
    #[wasm_bindgen(js_name = setName)]
    pub fn set_name(&mut self, name: &str) {
        self.inner.set_name(name);
    }
    /// From a mass: `what` is "floors" or "walls". Returns how many were made.
    #[wasm_bindgen(js_name = buildFromMass)]
    pub fn build_from_mass(&mut self, id: &str, what: &str) -> usize {
        self.inner.build_from_mass(&Sel::new(bim_core::model::Kind::Extrusion, id), what)
    }
    /// Turn by any angle about a point, or about the selection's middle when no point is given.
    #[wasm_bindgen(js_name = rotateBy)]
    pub fn rotate_by(&mut self, selection: &str, degrees: f64, cx: Option<f64>, cy: Option<f64>) -> Result<(), JsError> {
        self.inner.rotate_by(&sels(selection)?, degrees, cx.zip(cy).map(|(x, y)| Point::new(x, y)));
        Ok(())
    }
    /// Mirror across the line through two points; returns what was mirrored, as JSON.
    #[wasm_bindgen(js_name = mirrorAbout)]
    #[allow(clippy::too_many_arguments)]
    pub fn mirror_about(&mut self, selection: &str, ax: f64, ay: f64, bx: f64, by: f64, copy: bool) -> Result<String, JsError> {
        let made = self.inner.mirror_about(&sels(selection)?, Point::new(ax, ay), Point::new(bx, by), copy);
        Ok(serde_json::to_string(&made).unwrap_or_else(|_| "[]".into()))
    }
    #[wasm_bindgen(js_name = scaleBy)]
    pub fn scale_by(&mut self, selection: &str, factor: f64) -> Result<(), JsError> {
        self.inner.scale_by(&sels(selection)?, factor);
        Ok(())
    }
    /// Copies round a centre; returns the copies, as JSON.
    #[wasm_bindgen(js_name = arrayRadial)]
    pub fn array_radial(&mut self, selection: &str, cx: f64, cy: f64, count: u32, degrees: f64) -> Result<String, JsError> {
        let made = self.inner.array_radial(&sels(selection)?, Point::new(cx, cy), count, degrees);
        Ok(serde_json::to_string(&made).unwrap_or_else(|_| "[]".into()))
    }
    #[wasm_bindgen(js_name = putSystems)]
    pub fn put_systems(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_systems(json).map_err(refused)
    }
    /// `key` is "system", "load", "watts" or "rebar"; `json` is its value, or `null` to clear it.
    #[wasm_bindgen(js_name = setData)]
    pub fn set_data(&mut self, selection: &str, key: &str, json: &str) -> Result<(), JsError> {
        self.inner.set_data(&sels(selection)?, key, json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putFamily)]
    pub fn put_family(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_family(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = deleteFamily)]
    pub fn delete_family(&mut self, id: &str) -> Result<(), JsError> {
        self.inner.delete_family(id).map_err(refused)
    }
    #[wasm_bindgen(js_name = putOptions)]
    pub fn put_options(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_options(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = setOption)]
    pub fn set_option(&mut self, selection: &str, option: Option<String>) -> Result<(), JsError> {
        self.inner.set_option(&sels(selection)?, option.as_deref());
        Ok(())
    }
    #[wasm_bindgen(js_name = putWorksets)]
    pub fn put_worksets(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_worksets(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = setWorkset)]
    pub fn set_workset(&mut self, selection: &str, workset: Option<String>) -> Result<(), JsError> {
        self.inner.set_workset(&sels(selection)?, workset.as_deref());
        Ok(())
    }
    #[wasm_bindgen(js_name = putParameters)]
    pub fn put_parameters(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_parameters(json).map_err(refused)
    }
    /// `json` is the value, or `null` to clear it.
    #[wasm_bindgen(js_name = setValue)]
    pub fn set_value(&mut self, selection: &str, parameter: &str, json: &str) -> Result<(), JsError> {
        self.inner.set_value(&sels(selection)?, parameter, json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putIssues)]
    pub fn put_issues(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_issues(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putSheets)]
    pub fn put_sheets(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_sheets(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putViewMarks)]
    pub fn put_view_marks(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_view_marks(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putNotes)]
    pub fn put_notes(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_notes(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putRevisions)]
    pub fn put_revisions(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_revisions(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = putOpeningType)]
    pub fn put_opening_type(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_opening_type(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = deleteOpeningType)]
    pub fn delete_opening_type(&mut self, id: &str) -> Result<(), JsError> {
        self.inner.delete_opening_type(id).map_err(refused)
    }
    #[wasm_bindgen(js_name = putMaterial)]
    pub fn put_material(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_material(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = deleteMaterial)]
    pub fn delete_material(&mut self, id: &str) -> Result<(), JsError> {
        self.inner.delete_material(id).map_err(refused)
    }
    /// `[painted elements, type layers]` that use a material.
    #[wasm_bindgen(js_name = materialUses)]
    pub fn material_uses(&self, id: &str) -> Vec<u32> {
        let (elements, layers) = self.inner.project.material_uses(id);
        vec![elements as u32, layers as u32]
    }
    #[wasm_bindgen(js_name = putType)]
    pub fn put_type(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_type(json).map_err(refused)
    }
    #[wasm_bindgen(js_name = deleteType)]
    pub fn delete_type(&mut self, id: &str) -> Result<(), JsError> {
        self.inner.delete_type(id).map_err(refused)
    }
    #[wasm_bindgen(js_name = typeUses)]
    pub fn type_uses(&self, id: &str) -> u32 {
        self.inner.type_uses(id) as u32
    }

    /// Replace the project's phases, given as JSON `[{ id, name }, …]`, earliest first.
    #[wasm_bindgen(js_name = putPhases)]
    pub fn put_phases(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.put_phases(json).map_err(refused)
    }
    /// Say when the selected elements are built ("created") or taken down ("demolished"). No phase clears it.
    #[wasm_bindgen(js_name = setPinned)]
    pub fn set_pinned(&mut self, selection: &str, pinned: bool) -> Result<(), JsError> {
        self.inner.set_pinned(&sels(selection)?, pinned);
        Ok(())
    }
    #[wasm_bindgen(js_name = setPhase)]
    pub fn set_phase(&mut self, selection: &str, field: &str, phase: Option<String>) -> Result<(), JsError> {
        self.inner.set_phase(&sels(selection)?, field, phase.as_deref());
        Ok(())
    }
    /// How every element stands at a phase, as JSON `{ id: "existing" | "demolished" | "hidden" }`.
    /// Elements that are simply new in it are left out.
    #[wasm_bindgen(js_name = phaseStatuses)]
    pub fn phase_statuses(&self, phase: &str) -> String {
        let p = &self.inner.project;
        let mut out = serde_json::Map::new();
        let levels: Vec<Option<String>> = p.levels.iter().map(|l| Some(l.id.clone())).collect();
        let mut all: Vec<Sel> = levels.iter().flat_map(|l| p.everything(l.as_deref().unwrap_or(""))).collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        all.dedup_by(|a, b| a.id == b.id);
        bim_core::quick::with(p, || {
            for s in all {
                let status = p.phase_status(&s, phase);
                if status != "new" {
                    out.insert(s.id, serde_json::Value::String(status.into()));
                }
            }
        });
        serde_json::Value::Object(out).to_string()
    }

    // Commands on a selection, given as JSON `[{ kind, id }, …]`.

    pub fn delete(&mut self, selection: &str) -> Result<(), JsError> {
        self.inner.delete(&sels(selection)?);
        Ok(())
    }
    /// Returns the copies, as a selection.
    pub fn duplicate(&mut self, selection: &str, dx: f64, dy: f64) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.inner.duplicate(&sels(selection)?, dx, dy)).unwrap_or_default())
    }
    pub fn array(&mut self, selection: &str, count: u32, dx: f64, dy: f64) -> Result<(), JsError> {
        self.inner.array(&sels(selection)?, count, dx, dy);
        Ok(())
    }
    /// `how` is "rotate", "mirror-x" or "mirror-y".
    pub fn transform(&mut self, selection: &str, how: &str) -> Result<(), JsError> {
        self.inner.transform(&sels(selection)?, how);
        Ok(())
    }
    /// Returns the copies, as a selection.
    pub fn offset(&mut self, selection: &str, distance: f64) -> Result<String, JsError> {
        Ok(serde_json::to_string(&self.inner.offset(&sels(selection)?, distance)).unwrap_or_default())
    }
    /// Returns how many elements took the material.
    pub fn paint(&mut self, selection: &str, material_id: &str) -> Result<u32, JsError> {
        Ok(self.inner.paint(&sels(selection)?, material_id) as u32)
    }
    #[wasm_bindgen(js_name = flipWall)]
    pub fn flip_wall(&mut self, id: &str) {
        self.inner.flip_wall(id);
    }
    /// Returns the id of the new second half, or nothing if the cut is too near an end.
    #[wasm_bindgen(js_name = splitWall)]
    pub fn split_wall(&mut self, id: &str, distance: f64) -> Option<String> {
        self.inner.split_wall(id, distance)
    }
    #[wasm_bindgen(js_name = trimWalls)]
    pub fn trim_walls(&mut self, first: &str, fx: f64, fy: f64, second: &str, sx: f64, sy: f64) -> Result<(), JsError> {
        self.inner.trim_walls(first, Point::new(fx, fy), second, Point::new(sx, sy)).map_err(refused)
    }
    #[wasm_bindgen(js_name = alignWalls)]
    pub fn align_walls(&mut self, reference: &str, wall: &str) -> Result<(), JsError> {
        self.inner.align_walls(reference, wall).map_err(refused)
    }
    /// Returns how many elements were copied.
    pub fn copy(&mut self, selection: &str, level: &str) -> Result<u32, JsError> {
        Ok(self.inner.copy(&sels(selection)?, level) as u32)
    }
    /// Returns what was pasted, as a selection.
    pub fn paste(&mut self, level: &str) -> String {
        serde_json::to_string(&self.inner.paste(level)).unwrap_or_default()
    }

    // Questions.

    pub fn has(&self, kind_word: &str, id: &str) -> bool {
        sel(kind_word, id).is_ok_and(|s| self.inner.project.has(&s))
    }
    /// An element's name as the project browser lists it.
    pub fn label(&self, kind_word: &str, id: &str) -> Option<String> {
        self.inner.project.label(&sel(kind_word, id).ok()?)
    }
    /// The middle of an element, as `[x, y]`.
    pub fn anchor(&self, kind_word: &str, id: &str) -> Option<Vec<f64>> {
        self.inner.project.anchor(&sel(kind_word, id).ok()?).map(|p| vec![p.x, p.y])
    }
    /// The material an element shows, as JSON.
    pub fn material(&self, kind_word: &str, id: &str) -> Option<String> {
        let m = self.inner.project.element_material(&sel(kind_word, id).ok()?)?;
        serde_json::to_string(m).ok()
    }
    /// Snap a point, as `[x, y]`. See `Project::snap`.
    pub fn snap(&self, level: &str, x: f64, y: f64, free: bool, from_x: Option<f64>, from_y: Option<f64>, reach: f64) -> Vec<f64> {
        let from = from_x.zip(from_y).map(|(fx, fy)| Point::new(fx, fy));
        let p = self.inner.project.snap(level, Point::new(x, y), free, from, &[], reach);
        vec![p.x, p.y]
    }

    /// The whole model as triangles for the 3D view.
    pub fn scene(&self) -> Scene {
        let built = bim_core::mesh::scene(&self.inner.project);
        Scene { items: serde_json::to_string(&built.items).unwrap_or_default(), positions: built.positions }
    }

    /// The whole model ready to be drawn: each different component once, with where its copies stand.
    pub fn drawing(&mut self) -> Drawing {
        let mut d = self.drawer.draw(&self.inner.project);
        let facts = serde_json::json!({ "items": std::mem::take(&mut d.items), "shapes": std::mem::take(&mut d.shapes), "copies": std::mem::take(&mut d.copies) });
        Drawing { facts: facts.to_string(), inner: d }
    }

    /// The elements of one group that run into those of another by more than `tolerance` millimetres, as JSON:
    /// `{ found: [{ firstKind, first, secondKind, second, at }], first, second }`.
    pub fn clashes(&mut self, first: &str, second: &str, tolerance: f64) -> String {
        let d = self.drawer.draw(&self.inner.project);
        serde_json::to_string(&bim_core::clash::check(&d, first, second, tolerance)).unwrap_or_default()
    }

    // The plan view's geometry.

    /// Everything to paint for a level, in order, as JSON.
    pub fn plan(&self, level: &str) -> String {
        serde_json::to_string(&self.inner.project.plan(level)).unwrap_or_default()
    }
    /// What a click at (x, y) picks, as JSON `{ kind, id }`. `near` is the
    /// pointer's slack in metres, `scale` the pixels to a metre. With `cycle`,
    /// a click on the `current` area picks the next one under it.
    #[allow(clippy::too_many_arguments)]
    pub fn hit(&self, level: &str, x: f64, y: f64, near: f64, scale: f64, current: Option<String>, cycle: bool) -> Option<String> {
        let picked = self.inner.project.hit(level, Point::new(x, y), near, scale, current.as_deref(), cycle)?;
        serde_json::to_string(&picked).ok()
    }
    /// The id of the wall under a point.
    #[wasm_bindgen(js_name = wallAt)]
    pub fn wall_at(&self, level: &str, x: f64, y: f64, reach: f64) -> Option<String> {
        self.inner.project.wall_at(level, Point::new(x, y), reach).map(|w| w.id.clone())
    }
    /// Where a door or window of `width` dropped at (x, y) would sit, as JSON.
    pub fn host(&self, level: &str, x: f64, y: f64, width: f64, reach: f64) -> Option<String> {
        serde_json::to_string(&self.inner.project.host(level, Point::new(x, y), width, reach)?).ok()
    }
    /// An element's handles as `[x, y, x, y, …]`: a line's two ends, or a boundary's corners in order.
    pub fn handles(&self, kind_word: &str, id: &str) -> Vec<f64> {
        sel(kind_word, id).map_or(vec![], |s| self.inner.project.handles(&s).into_iter().flat_map(|(_, p)| [p.x, p.y]).collect())
    }
    /// Which handle of an element is within `reach` of a point: "a", "b" or a corner's index.
    #[wasm_bindgen(js_name = handleAt)]
    pub fn handle_at(&self, kind_word: &str, id: &str, x: f64, y: f64, reach: f64) -> Option<String> {
        let part = self.inner.project.handle_at(&sel(kind_word, id).ok()?, Point::new(x, y), reach)?;
        Some(match part {
            Part::A => "a".into(),
            Part::B => "b".into(),
            Part::Body => "body".into(),
            Part::Corner(i) => i.to_string(),
        })
    }
    /// Whether a point is inside a floor, roof, ceiling or room.
    pub fn contains(&self, kind_word: &str, id: &str, x: f64, y: f64) -> bool {
        sel(kind_word, id).is_ok_and(|s| self.inner.project.contains(&s, Point::new(x, y)))
    }
    /// The extent of a level's elements as `[minX, minY, maxX, maxY]`.
    pub fn bounds(&self, level: &str) -> Option<Vec<f64>> {
        self.inner.project.bounds(level).map(|(min, max)| vec![min.x, min.y, max.x, max.y])
    }
    /// Everything on a level whose middle is inside a box, as a selection.
    pub fn inside(&self, level: &str, min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> String {
        let found = self.inner.project.inside(level, Point::new(min_x, min_y), Point::new(max_x, max_y));
        serde_json::to_string(&found).unwrap_or_default()
    }
    /// Cut a wall in two at the point on it nearest (x, y). Returns the new half's id.
    #[wasm_bindgen(js_name = splitWallAt)]
    pub fn split_wall_at(&mut self, id: &str, x: f64, y: f64) -> Option<String> {
        self.inner.split_wall_at(id, Point::new(x, y))
    }

    // Dragging.

    /// Take hold of an element at (x, y). `part` is "a", "b", "body" or a
    /// corner's index; `group` is the whole selection when several move together.
    #[wasm_bindgen(js_name = dragBegin)]
    pub fn drag_begin(&mut self, kind_word: &str, id: &str, part: &str, x: f64, y: f64, group: &str, level: &str) -> Result<(), JsError> {
        let part = match part {
            "a" => Part::A,
            "b" => Part::B,
            "body" => Part::Body,
            corner => Part::Corner(corner.parse().map_err(|_| JsError::new("that is not a part of an element"))?),
        };
        self.inner.drag_begin(sel(kind_word, id)?, part, Point::new(x, y), sels(group)?, level);
        Ok(())
    }
    #[wasm_bindgen(js_name = dragTo)]
    pub fn drag_to(&mut self, x: f64, y: f64, free: bool, reach: f64) {
        self.inner.drag_to(Point::new(x, y), free, reach);
    }
    /// True if anything moved.
    #[wasm_bindgen(js_name = dragEnd)]
    pub fn drag_end(&mut self) -> bool {
        self.inner.drag_end()
    }
}

/// The model as triangles: one vertex buffer, and a list saying which run of
/// it belongs to which element and how to shade it.
#[wasm_bindgen]
pub struct Scene {
    positions: Vec<f32>,
    items: String,
}

#[wasm_bindgen]
impl Scene {
    /// x, y, z of every vertex, three vertices a triangle.
    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        self.positions.clone()
    }
    /// JSON: `[{ kind, id, levelId, role, color?, transparency?, start, count }, …]`.
    #[wasm_bindgen(getter)]
    pub fn items(&self) -> String {
        self.items.clone()
    }
}

/// See `bim_core::drawing`. Each list can be taken once.
#[wasm_bindgen]
pub struct Drawing {
    facts: String,
    inner: bim_core::drawing::Drawing,
}

#[wasm_bindgen]
impl Drawing {
    /// JSON: `{ items, shapes, copies }`.
    pub fn facts(&mut self) -> String {
        std::mem::take(&mut self.facts)
    }
    pub fn positions(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.inner.positions)
    }
    pub fn normals(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.inner.normals)
    }
    pub fn edges(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.inner.edges)
    }
    pub fn bounds(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.inner.bounds)
    }
    pub fn places(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.inner.places)
    }
}

/// The lines along the edges of a run of triangles, six numbers each.
#[wasm_bindgen(js_name = edgesOf)]
pub fn edges_of(run: &[f32]) -> Vec<f32> {
    bim_core::drawing::outline(run).edges
}
/// Whether a run of triangles is a closed solid.
#[wasm_bindgen(js_name = isClosed)]
pub fn is_closed(run: &[f32]) -> bool {
    bim_core::drawing::outline(run).closed
}

/// A level's plan as a text DXF drawing, in millimetres.
#[wasm_bindgen(js_name = planDxf)]
pub fn plan_dxf(project_json: &str, level: &str) -> Result<String, JsError> {
    let project = bim_core::parse::parse_project(project_json).map_err(|e| JsError::new(&e))?;
    Ok(bim_core::dxf_out::plan_dxf(&project, level))
}

/// Whether two solids, each as its triangles' corners, run into each other by more than `clear` metres.
#[wasm_bindgen(js_name = solidsClash)]
pub fn solids_clash(a: &[f32], b: &[f32], clear: f64) -> bool {
    bim_core::clash::solids_clash(a, b, clear)
}

/// A scan's points, at most `most` of them: how many the file held, what was taken off their places (three
/// numbers), then six numbers a point: its place with z up, and its colour from 0 to 1 or -1 three times.
#[wasm_bindgen(js_name = readPoints)]
pub fn read_points(text: &str, most: usize) -> Result<Vec<f32>, JsError> {
    let (cloud, origin) = bim_core::points::read_points(text, most).map_err(|e| JsError::new(&e))?;
    let mut out = Vec::with_capacity(4 + cloud.points.len());
    out.push(cloud.in_file as f32);
    out.extend(origin.map(|v| v as f32));
    out.extend(cloud.points);
    Ok(out)
}

/// The same from a file's bytes, whatever kind of scan it is: text points, a text or binary PLY, or a LAS file.
#[wasm_bindgen(js_name = readCloud)]
pub fn read_cloud(bytes: &[u8], most: usize) -> Result<Vec<f32>, JsError> {
    let (cloud, origin) = bim_core::points::read_cloud(bytes, most).map_err(|e| JsError::new(&e))?;
    let mut out = Vec::with_capacity(4 + cloud.points.len());
    out.push(cloud.in_file as f32);
    out.extend(origin.map(|v| v as f32));
    out.extend(cloud.points);
    Ok(out)
}

/// The words written in a text DXF drawing, as JSON: where each starts, its height, its turn and what it says.
#[wasm_bindgen(js_name = readDxfText)]
pub fn read_dxf_text(text: &str) -> Result<String, JsError> {
    let drawing = bim_core::dxf::read_dxf(text).map_err(|e| JsError::new(&e))?;
    serde_json::to_string(&drawing.texts).map_err(|e| JsError::new(&e.to_string()))
}

/// The line work of a text DXF drawing, for an underlay: the number of drawing entities read, then four
/// numbers a segment (x1, y1, x2, y2) in metres with y down the screen.
#[wasm_bindgen(js_name = readDxf)]
pub fn read_dxf(text: &str) -> Result<Vec<f64>, JsError> {
    let drawing = bim_core::dxf::read_dxf(text).map_err(|e| JsError::new(&e))?;
    let mut out = Vec::with_capacity(1 + drawing.segments.len());
    out.push(drawing.entities as f64);
    out.extend(drawing.segments);
    Ok(out)
}
