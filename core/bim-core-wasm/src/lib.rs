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
    geometry::roof_triangles(&points, pitch_degrees)
}

/// The boxes of a component: six numbers each, centre (x, y, z) then size (x, y, z).
#[wasm_bindgen(js_name = componentParts)]
pub fn component_parts(family: &str, width: f64, depth: f64, height: f64) -> Vec<f64> {
    geometry::component_parts(family, width, depth, height)
        .iter()
        .flat_map(|p| [p.x, p.y, p.z, p.sx, p.sy, p.sz])
        .collect()
}
