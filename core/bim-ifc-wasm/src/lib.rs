//! Reading the shapes of an IFC file, to show it as a reference model, with
//! the Rust `ifc-lite` crates.
//!
//! This is a module of its own, apart from the modelling core, because the
//! IFC geometry kernel is large: the editor fetches it only when someone
//! links an IFC file.

use ifc_lite_core::{has_geometry_by_name, EntityDecoder, EntityScanner};
use ifc_lite_geometry::{void_index_from_content, GeometryRouter};
use wasm_bindgen::prelude::*;

pub mod import;
pub mod looks;

/// The shapes of a file: triangles as x, y, z of each corner in the file's own
/// axes (z up, metres), three corners a triangle, and how many elements had any.
pub struct Shapes {
    pub positions: Vec<f32>,
    pub elements: u32,
}

/// Read every element's shape. Spaces and the openings cut for doors and windows are left out:
/// they are not things to see.
pub fn read_ifc(text: &str) -> Result<Shapes, String> {
    if !text.contains("ISO-10303-21") {
        return Err("It is not an IFC file.".into());
    }
    let mut decoder = EntityDecoder::new(text);
    let router = GeometryRouter::with_units(text, &mut decoder);
    // Which openings are cut out of which elements: a door's or window's hole in its wall, a shaft in its floor.
    let voids = void_index_from_content(text, &mut decoder);
    let mut scanner = EntityScanner::new(text);
    let mut out = Shapes { positions: vec![], elements: 0 };
    while let Some((_, type_name, start, end)) = scanner.next_entity() {
        if !has_geometry_by_name(type_name) || matches!(type_name, "IFCOPENINGELEMENT" | "IFCSPACE") {
            continue;
        }
        let Ok(element) = decoder.decode_at(start, end) else { continue };
        // An element whose shape cannot be made is skipped; the rest of the model still shows.
        let Ok(parts) = router.process_element_with_voids_parts(&element, &mut decoder, &voids) else { continue };
        let before = out.positions.len();
        for mesh in parts {
            // A mesh's corners are kept near zero and placed by its origin, for precision.
            for triangle in mesh.indices.chunks_exact(3) {
                for &i in triangle {
                    let at = i as usize * 3;
                    let Some(p) = mesh.positions.get(at..at + 3) else { continue };
                    out.positions.extend((0..3).map(|k| (f64::from(p[k]) + mesh.origin[k]) as f32));
                }
            }
        }
        if out.positions.len() > before {
            out.elements += 1;
        }
    }
    Ok(out)
}

/// Every element with a shape, each with its IFC type and its triangles' corners in the plan's axes
/// (the file's x, minus its y, and its z as the height). Openings are not cut: an element is measured whole.
/// Of the openings themselves, those that hold no door or window are given too.
pub fn read_elements(text: &str) -> Result<Vec<import::Element>, String> {
    if !text.contains("ISO-10303-21") {
        return Err("It is not an IFC file.".into());
    }
    let mut decoder = EntityDecoder::new(text);
    let router = GeometryRouter::with_units(text, &mut decoder);
    // What each opening is cut into, for those that no door or window fills.
    let mut cut: std::collections::BTreeMap<u32, u32> = Default::default();
    let mut filled: std::collections::BTreeMap<u32, u32> = Default::default();
    let mut scanner = EntityScanner::new(text);
    while let Some((_, type_name, start, end)) = scanner.next_entity() {
        if !matches!(type_name, "IFCRELVOIDSELEMENT" | "IFCRELFILLSELEMENT") {
            continue;
        }
        let Ok(tie) = decoder.decode_at(start, end) else { continue };
        let (Some(a), Some(b)) = (tie.get_ref(4), tie.get_ref(5)) else { continue };
        if type_name == "IFCRELVOIDSELEMENT" {
            cut.insert(b, a);
        } else {
            filled.insert(a, b);
        }
    }
    cut.retain(|opening, _| !filled.contains_key(opening));
    let mut holes: std::collections::BTreeMap<u32, Vec<import::P3>> = Default::default();
    let mut scanner = EntityScanner::new(text);
    let mut out = vec![];
    while let Some((_, type_name, start, end)) = scanner.next_entity() {
        if !has_geometry_by_name(type_name) {
            continue;
        }
        let Ok(element) = decoder.decode_at(start, end) else { continue };
        if type_name == "IFCOPENINGELEMENT" && !cut.contains_key(&element.id) && !filled.contains_key(&element.id) {
            continue;
        }
        let Ok(parts) = router.process_element_parts(&element, &mut decoder) else { continue };
        let mut points = vec![];
        for mesh in parts {
            for triangle in mesh.indices.chunks_exact(3) {
                let corner = |i: u32| mesh.positions.get(i as usize * 3..i as usize * 3 + 3).map(|p| [f64::from(p[0]) + mesh.origin[0], -(f64::from(p[1]) + mesh.origin[1]), f64::from(p[2]) + mesh.origin[2]]);
                if let (Some(a), Some(b), Some(c)) = (corner(triangle[0]), corner(triangle[1]), corner(triangle[2])) {
                    points.extend([a, b, c]);
                }
            }
        }
        if let Some(filler) = filled.get(&element.id).filter(|_| type_name == "IFCOPENINGELEMENT") {
            holes.insert(*filler, points);
            continue;
        }
        if !points.is_empty() {
            // An element's name is its third attribute and its type's name its fifth, in every kind of element.
            let word = |i: usize| element.get_string(i).unwrap_or("").to_string();
            // A space's third attribute is often only its number; what the room is called is its eighth.
            let name = Some(word(7)).filter(|long| type_name == "IFCSPACE" && !long.trim().is_empty()).unwrap_or_else(|| word(2));
            out.push(import::Element { kind: type_name.to_string(), name, type_name: word(4), points, id: element.id, layers: vec![], cut_into: cut.get(&element.id).copied(), hole: vec![] });
        }
    }
    for e in &mut out {
        e.hole = holes.remove(&e.id).unwrap_or_default();
    }
    // What each element is built of, where the file says: its layers, each a material's name and a thickness in metres.
    let scale = router.unit_scale();
    let mut scanner = EntityScanner::new(text);
    while let Some((_, type_name, start, end)) = scanner.next_entity() {
        if type_name != "IFCRELASSOCIATESMATERIAL" {
            continue;
        }
        let Ok(tie) = decoder.decode_at(start, end) else { continue };
        let (Some(related), Some(material)) = (tie.get_refs(4), tie.get_ref(5)) else { continue };
        let Ok(mut set) = decoder.decode_by_id(material) else { continue };
        // A layer set may be given through its usage, which points at it.
        if let Some(inner) = set.get_ref(0) {
            let Ok(found) = decoder.decode_by_id(inner) else { continue };
            set = found;
        }
        let Some(layer_ids) = set.get_refs(0) else { continue };
        let mut layers = vec![];
        for id in layer_ids {
            let Ok(layer) = decoder.decode_by_id(id) else { continue };
            let Some(thickness) = layer.get_float(1).filter(|t| *t > 0.0) else { continue };
            let name = layer.get_ref(0).and_then(|m| decoder.decode_by_id(m).ok()).and_then(|m| m.get_string(0).map(str::to_string)).unwrap_or_default();
            layers.push((name, thickness * scale));
        }
        if layers.is_empty() {
            continue;
        }
        for e in out.iter_mut().filter(|e| related.contains(&e.id)) {
            e.layers = layers.clone();
        }
    }
    Ok(out)
}

/// The storeys a file names, each with its height in metres.
pub fn read_storeys(text: &str) -> Vec<(String, f64)> {
    let mut decoder = EntityDecoder::new(text);
    let scale = GeometryRouter::with_units(text, &mut decoder).unit_scale();
    let mut scanner = EntityScanner::new(text);
    let mut out = vec![];
    while let Some((_, type_name, start, end)) = scanner.next_entity() {
        if type_name != "IFCBUILDINGSTOREY" {
            continue;
        }
        let Ok(storey) = decoder.decode_at(start, end) else { continue };
        if let Some(height) = storey.get_float(9) {
            out.push((storey.get_string(2).unwrap_or("").trim().to_string(), height * scale));
        }
    }
    out
}

/// An IFC file as a project the editor can open and change, with what was made and what was left out:
/// `{"project": {...}, "made": {...}, "left": {...}}`.
pub fn import_ifc(text: &str, name: &str) -> Result<String, String> {
    Ok(import::build(&read_elements(text)?, &read_storeys(text), name))
}

#[wasm_bindgen(js_name = importIfc)]
pub fn import_ifc_js(text: &str, name: &str) -> Result<String, JsError> {
    import_ifc(text, name).map_err(|e| JsError::new(&e))
}

/// A file as it draws itself: `positions` holds the corners of every part in turn, in the editor's axes
/// (metres, y up), and `items` says in JSON what each part is: `[{"id", "kind", "color"?, "clear"?, "start", "count"}]`.
#[wasm_bindgen]
pub struct Parts {
    positions: Vec<f32>,
    items: String,
}

#[wasm_bindgen]
impl Parts {
    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        self.positions.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn items(&self) -> String {
        self.items.clone()
    }
}

#[wasm_bindgen(js_name = readParts)]
pub fn read_parts_js(text: &str) -> Result<Parts, JsError> {
    let parts = looks::read_parts(text).map_err(|e| JsError::new(&e))?;
    let mut positions = Vec::with_capacity(parts.iter().map(|p| p.points.len()).sum());
    let mut items = vec![];
    for part in &parts {
        let mut item = serde_json::json!({ "id": part.id, "kind": part.kind, "start": positions.len() / 3, "count": part.points.len() / 3 });
        if let Some((color, clear)) = part.paint {
            item["color"] = color.into();
            item["clear"] = clear.into();
        }
        items.push(item);
        // The file has z up; the editor has y up, with the plan's y coming towards the eye.
        positions.extend(part.points.chunks_exact(3).flat_map(|p| [p[0], p[2], -p[1]]));
    }
    Ok(Parts { positions, items: serde_json::Value::from(items).to_string() })
}

/// The same for the browser: the number of elements with a shape, then the corners.
#[wasm_bindgen(js_name = readIfc)]
pub fn read_ifc_js(text: &str) -> Result<Vec<f32>, JsError> {
    let shapes = read_ifc(text).map_err(|e| JsError::new(&e))?;
    let mut out = Vec::with_capacity(1 + shapes.positions.len());
    out.push(shapes.elements as f32);
    out.extend(shapes.positions);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room the editor's own exporter writes: four walls 6 by 4 metres and 3 high, a door, a floor.
    fn sample() -> String {
        let walls: Vec<String> = [(0, 0, 6, 0), (6, 0, 6, 4), (6, 4, 0, 4), (0, 4, 0, 0)]
            .iter()
            .enumerate()
            .map(|(i, w)| format!(r#"{{"id":"w{i}","levelId":"l","ax":{},"ay":{},"bx":{},"by":{},"thickness":0.2,"height":3}}"#, w.0, w.1, w.2, w.3))
            .collect();
        let project = bim_core::parse::parse_project(&format!(
            r#"{{"version":1,"name":"t","levels":[{{"id":"l","name":"G","elevation":0,"height":3}}],"walls":[{}],
            "openings":[{{"id":"d","wallId":"w0","kind":"door","offset":3,"width":0.9,"height":2.1,"sill":0}}],
            "slabs":[{{"id":"f","levelId":"l","kind":"floor","points":[{{"x":0,"y":0}},{{"x":6,"y":0}},{{"x":6,"y":4}},{{"x":0,"y":4}}],"thickness":0.2,"pitch":0}}]}}"#,
            walls.join(",")
        ))
        .unwrap();
        bim_core::ifc::to_ifc(&project, "2026-01-01T00:00:00", 1)
    }

    #[test]
    fn the_editors_own_export_reads_back_at_its_size() {
        let shapes = read_ifc(&sample()).unwrap();
        // Four walls, a door and a floor.
        assert_eq!(shapes.elements, 6);
        let bounds = |k: usize| shapes.positions.iter().skip(k).step_by(3).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        let (x, y, z) = (bounds(0), bounds(1), bounds(2));
        // 6 by 4 metres to the walls' centre lines, so 6.2 by 4.2 over their faces, and the door's trim 20 mm beyond; from under the floor to the wall tops.
        assert!((x.1 - x.0 - 6.2).abs() < 0.01 && (y.1 - y.0 - 4.22).abs() < 0.01, "{x:?} {y:?}");
        assert!((z.0 + 0.2).abs() < 0.01 && (z.1 - 3.0).abs() < 0.01, "{z:?}");
        // The door is cut out of its wall, and the wall is mitred with the two it meets: its outer face is
        // 6.2 by 3 and its inner face 5.8 by 3, each less the 0.9 by 2.1 opening.
        let face: f32 = shapes
            .positions
            .chunks_exact(9)
            .filter(|t| [t[1], t[4], t[7]].iter().all(|y| (y - 0.1).abs() < 1e-3) || [t[1], t[4], t[7]].iter().all(|y| (y + 0.1).abs() < 1e-3))
            .map(|t| (((t[3] - t[0]) * (t[8] - t[2]) - (t[5] - t[2]) * (t[6] - t[0])) / 2.0).abs())
            .sum();
        // On both of them lies the back of the door's trim, 75 wide round its sides and head.
        let trim = 2.0 * (2.0 * 0.075 * 2.175 + 0.9 * 0.075);
        assert!((face - ((6.2 + 5.8) * 3.0 - 2.0 * 0.9 * 2.1 + trim)).abs() < 0.01, "{face}");
    }

    #[test]
    fn a_void_through_a_wall_is_cut_in_the_export_too() {
        let project = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3}],
            "extrusions":[{"id":"v","levelId":"l","points":[{"x":2,"y":-1},{"x":3,"y":-1},{"x":3,"y":1},{"x":2,"y":1}],"start":1,"end":2,"void":true}]}"#,
        )
        .unwrap();
        let shapes = read_ifc(&bim_core::ifc::to_ifc(&project, "2026-01-01T00:00:00", 1)).unwrap();
        assert_eq!(shapes.elements, 1);
        // One face of the wall is its 6.2 by 3, less the void's metre by a metre.
        let face: f32 = shapes
            .positions
            .chunks_exact(9)
            .filter(|t| [t[1], t[4], t[7]].iter().all(|y| (y - 0.1).abs() < 1e-3))
            .map(|t| (((t[3] - t[0]) * (t[8] - t[2]) - (t[5] - t[2]) * (t[6] - t[0])) / 2.0).abs())
            .sum();
        assert!((face - (6.2 * 3.0 - 1.0)).abs() < 0.01, "{face}");
    }

    /// What a closed set of triangles holds, and how high it reaches.
    fn volume_and_top(shapes: &Shapes) -> (f32, f32) {
        let volume: f32 = shapes
            .positions
            .chunks_exact(9)
            .map(|t| (t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6])) / 6.0)
            .sum();
        (volume.abs(), shapes.positions.chunks_exact(3).map(|p| p[2]).fold(f32::MIN, f32::max))
    }

    fn exported(json: &str) -> Shapes {
        read_ifc(&bim_core::ifc::to_ifc(&bim_core::parse::parse_project(json).unwrap(), "2026-01-01T00:00:00", 1)).unwrap()
    }

    #[test]
    fn mitred_corners_attached_tops_and_any_roof_are_in_the_export() {
        // Two walls at a corner: mitred, they hold their own volume once, with no overlap at the corner.
        let corner = exported(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3},
            {"id":"b","levelId":"l","ax":4,"ay":0,"bx":4,"by":3,"thickness":0.2,"height":3}]}"#,
        );
        let (volume, top) = volume_and_top(&corner);
        assert!((volume - (4.1 + 3.1) * 0.2 * 3.0).abs() < 0.01 && (top - 3.0).abs() < 1e-4, "{volume} {top}");
        // A wall attached under the floor above stops at its underside there, and keeps its height beyond.
        let attached = exported(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3},{"id":"u","name":"F","elevation":3,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3.5,"attach":true}]}"#,
        );
        assert!((volume_and_top(&attached).0 - 4.2 * 0.2 * 3.5).abs() < 0.01, "nothing overhead: its own height");
        // A hip roof on an L: its ridges are 2 m in from the eaves, so at 45 degrees it tops out 2 m over the walls.
        let roof = exported(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "slabs":[{"id":"r","levelId":"l","kind":"roof","thickness":0.2,"pitch":45,
            "points":[{"x":0,"y":0},{"x":10,"y":0},{"x":10,"y":4},{"x":4,"y":4},{"x":4,"y":10},{"x":0,"y":10}]}]}"#,
        );
        assert_eq!(roof.elements, 1);
        assert!((volume_and_top(&roof).1 - 5.0).abs() < 1e-3);
    }

    #[test]
    fn a_wall_under_a_floor_is_exported_with_the_top_it_follows() {
        let wall = exported(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3},{"id":"u","name":"F","elevation":3,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3.5,"attach":true}],
            "slabs":[{"id":"f","levelId":"u","kind":"floor","points":[{"x":0,"y":-2},{"x":2,"y":-2},{"x":2,"y":2},{"x":0,"y":2}],"thickness":0.2,"pitch":0}]}"#,
        );
        // Only the wall's triangles: those within its thickness of its line and below the floor above.
        let only_wall = Shapes {
            elements: 1,
            positions: wall.positions.chunks_exact(9).filter(|t| [t[1], t[4], t[7]].iter().all(|y| y.abs() < 0.11)).flatten().copied().collect(),
        };
        let (volume, top) = volume_and_top(&only_wall);
        assert!((volume - 0.2 * (0.1 * 3.5 + 2.0 * 2.8 + 2.1 * 3.5)).abs() < 0.02 && (top - 3.5).abs() < 1e-4, "{volume} {top}");
    }

    #[test]
    fn a_wall_both_joined_and_under_a_floor_keeps_its_mitre_and_its_top() {
        // Two walls meeting at a corner; a floor above over half of the first, which stops under it.
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3},{"id":"u","name":"F","elevation":3,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.2,"height":3.5,"attach":true,"unjoined":"a"},{"id":"v","levelId":"l","ax":4,"ay":0,"bx":4,"by":3,"thickness":0.2,"height":3.5,"unjoined":"b"}],
            "slabs":[{"id":"f","levelId":"u","kind":"floor","points":[{"x":0,"y":-2},{"x":2,"y":-2},{"x":2,"y":2},{"x":0,"y":2}],"thickness":0.2,"pitch":0}]}"#,
        )
        .unwrap();
        let elements = read_elements(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1)).unwrap();
        let wall = elements.iter().filter(|e| e.kind.starts_with("IFCWALL")).find(|e| e.points.iter().any(|p| p[0] < 1.0)).expect("the first wall");
        // Its top: 2.8 under the floor, 3.5 beyond it.
        let top_at = |x0: f64, x1: f64| wall.points.iter().filter(|p| p[0] > x0 && p[0] < x1).map(|p| p[2]).fold(f64::MIN, f64::max);
        assert!((top_at(-1.0, 1.9) - 2.8).abs() < 1e-6 && (top_at(2.1, 5.0) - 3.5).abs() < 1e-6, "{} {}", top_at(-1.0, 1.9), top_at(2.1, 5.0));
        // Its mitred end: the outer corner 100 past the corner point, the inner 100 short of it.
        let end = wall.points.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        let short = wall.points.iter().filter(|p| p[0] > 3.5).map(|p| p[0]).fold(f64::MAX, f64::min);
        assert!((end - 4.1).abs() < 1e-6 && (short - 3.9).abs() < 1e-6, "{end} {short}");
    }

    #[test]
    fn a_solid_on_a_tilted_work_plane_is_exported_tilted() {
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3}],
            "extrusions":[{"id":"x","levelId":"g","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":2},{"x":0,"y":2}],"start":0,"end":0.2,"void":false,"tilt":30}]}"#,
        )
        .unwrap();
        let elements = read_elements(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1)).unwrap();
        let solid = elements.iter().find(|e| e.kind == "IFCBUILDINGELEMENTPROXY").expect("the solid is read back");
        // Its far edge is lifted by its 2 m at 30 degrees, and its top stands square to the plane above that.
        let top = solid.points.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
        assert!((top - (1.0 + 0.2 * 30f64.to_radians().cos())).abs() < 1e-6, "{top}");
        assert!(solid.points.iter().map(|p| p[2]).fold(f64::MAX, f64::min).abs() < 1e-6);
    }

    #[test]
    fn a_stair_that_turns_comes_back_sketched_along_its_line() {
        // An L stair turning right, and a straight one beside it.
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3}],
            "stairs":[{"id":"l","levelId":"g","ax":0,"ay":0,"bx":3,"by":0,"width":1.0,"shape":"l"},{"id":"s","levelId":"g","ax":0,"ay":10,"bx":4,"by":10,"width":1.0}]}"#,
        )
        .unwrap();
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1), "Back").unwrap()).unwrap();
        assert_eq!(made["left"], serde_json::json!({}), "{}", made["made"]);
        let back = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        assert_eq!(back.stairs.len(), 2);
        let turned = back.stairs.iter().find(|s| s.path.is_some()).expect("the L stair is sketched");
        // Its foot where the stair began, its corner at the middle of the landing, and then down the plan.
        let path = turned.path.as_ref().unwrap();
        assert!(turned.ax.abs() < 0.05 && turned.ay.abs() < 0.05 && (turned.bx - 3.5).abs() < 0.1 && turned.by.abs() < 0.1, "{turned:?}");
        assert!(path.len() == 1 && (path[0].x - 3.5).abs() < 0.1 && path[0].y > 1.0 && (turned.width - 1.0).abs() < 0.02, "{turned:?}");
        // The straight one is still one flight.
        let straight = back.stairs.iter().find(|s| s.path.is_none()).expect("the straight stair");
        assert!((straight.bx - straight.ax - 4.0).abs() < 0.02);
    }

    #[test]
    fn a_curved_wall_comes_back_curved() {
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"c","levelId":"g","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3,"bulge":1.5,"unjoined":"both"},{"id":"d","levelId":"g","ax":0,"ay":8,"bx":6,"by":8,"thickness":0.2,"height":3,"bulge":-1,"unjoined":"both"}]}"#,
        )
        .unwrap();
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1), "Back").unwrap()).unwrap();
        assert_eq!(made["left"], serde_json::json!({}), "{}", made["made"]);
        let back = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        assert_eq!(back.walls.len(), 2);
        // Each is on the same arc as the wall it came from: the middles of the two arcs agree.
        for original in &source.walls {
            let middle = |w: &bim_core::model::Wall| {
                let arc = bim_core::geometry::wall_arc(w).expect("curved");
                arc[arc.len() / 2]
            };
            let m = middle(original);
            let found = back.walls.iter().map(|w| middle(w).distance(m)).fold(f64::MAX, f64::min);
            assert!(found < 0.03, "{found}");
        }
        assert!(back.walls.iter().all(|w| (w.thickness - 0.2).abs() < 0.005 && (w.height - 3.0).abs() < 1e-6));
    }

    #[test]
    fn loose_glass_panels_become_one_curtain_wall() {
        // Two storeys-high rows of three panels in one plane, a mullion between them, and one panel far away.
        let panel = |id: u32, x0: f64, x1: f64, y: f64, z0: f64, z1: f64, kind: &str| import::Element {
            kind: kind.into(), name: String::new(), type_name: String::new(), id, cut_into: None, hole: vec![], layers: vec![],
            points: (0..8).map(|i| [if i & 1 == 0 { x0 } else { x1 }, if i & 2 == 0 { y } else { y + 0.02 }, if i & 4 == 0 { z0 } else { z1 }]).collect(),
        };
        let mut parts = vec![];
        for i in 0..3u32 {
            for j in 0..2u32 {
                let (x, z) = (f64::from(i) * 1.05, f64::from(j) * 1.25);
                parts.push(panel(10 + i * 2 + j, x, x + 1.0, 5.0, z, z + 1.2, "IFCPLATE"));
            }
        }
        parts.push(panel(20, 1.0, 1.05, 5.0, 0.0, 2.45, "IFCMEMBER"));
        parts.push(panel(21, 30.0, 31.0, 5.0, 0.0, 2.0, "IFCPLATE"));
        let made: serde_json::Value = serde_json::from_str(&import::build(&parts, &[], "Glass")).unwrap();
        assert_eq!(made["made"]["curtainWalls"], 2);
        assert_eq!(made["left"], serde_json::json!({}));
        let wall = &made["project"]["walls"][0];
        let long = (wall["bx"].as_f64().unwrap() - wall["ax"].as_f64().unwrap()).abs();
        assert!((long - 3.1).abs() < 0.01 && (wall["height"].as_f64().unwrap() - 2.45).abs() < 0.01, "{wall}");
        assert!((wall["curtain"]["u"].as_f64().unwrap() - 1.05).abs() < 0.01);
        bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        // A door between two glazed runs gets a frame of its own.
        let with_door = [panel(1, 0.0, 1.0, 0.0, 0.0, 2.3, "IFCPLATE"), panel(2, 2.2, 3.2, 0.0, 0.0, 2.3, "IFCPLATE"), panel(3, 1.05, 2.15, 0.0, 0.0, 2.3, "IFCDOOR")];
        let made: serde_json::Value = serde_json::from_str(&import::build(&with_door, &[], "Entrance")).unwrap();
        assert_eq!((&made["made"]["doors"], &made["made"]["curtainWalls"], &made["left"]), (&1.into(), &3.into(), &serde_json::json!({})), "{made}");
        let frame = made["project"]["openings"][0]["wallId"].as_str().unwrap();
        let wall = made["project"]["walls"].as_array().unwrap().iter().find(|w| w["id"] == frame).unwrap();
        assert!((wall["ax"].as_f64().unwrap() - 1.0).abs() < 0.01 && (wall["bx"].as_f64().unwrap() - 2.2).abs() < 0.01, "{wall}");
    }

    #[test]
    fn a_way_through_a_wall_comes_back_without_a_door_in_it() {
        let project = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3}],
            "openings":[{"id":"d","wallId":"w","kind":"door","type":"door-opening-1000","offset":2,"width":1.4,"height":2.2,"sill":0}]}"#,
        )
        .unwrap();
        let text = bim_core::ifc::to_ifc(&project, "2026-01-01T00:00:00", 1);
        let back: serde_json::Value = serde_json::from_str(&import_ifc(&text, "t").unwrap()).unwrap();
        let hole = &back["project"]["openings"][0];
        assert_eq!((hole["kind"].as_str(), hole["type"].as_str()), (Some("door"), Some("door-opening-1000")), "{hole}");
        assert!((hole["width"].as_f64().unwrap() - 1.4).abs() < 0.01 && hole["sill"] == 0.0, "{hole}");
        assert_eq!(back["sources"]["ifc-wall-1"].as_array().unwrap().len(), 1);
        bim_core::parse::parse_project(&back["project"].to_string()).unwrap();
    }

    #[test]
    fn a_shape_has_the_colour_and_clearness_the_file_gives_it() {
        // The editor's own export, with its first colour changed to a clear orange, tied on the way Revit does it.
        let plain = sample();
        let mut lines: Vec<String> = plain.lines().map(str::to_string).collect();
        let colour = lines.iter().position(|l| l.contains("=IFCCOLOURRGB(")).unwrap();
        let number = |l: &str| l.split('=').next().unwrap().to_string();
        let rgb = number(&lines[colour]);
        lines[colour] = format!("{rgb}=IFCCOLOURRGB($,1.,0.5,0.);");
        let rendering = lines.iter().position(|l| l.contains("=IFCSURFACESTYLERENDERING(")).unwrap();
        lines[rendering] = format!("{}=IFCSURFACESTYLERENDERING({rgb},0.9,$,$,$,$,$,$,.NOTDEFINED.);", number(&lines[rendering]));
        let style = number(lines.iter().find(|l| l.contains("=IFCSURFACESTYLE(")).unwrap());
        for l in lines.iter_mut().filter(|l| l.contains("=IFCSTYLEDITEM(")) {
            *l = l.replace(&format!("({style})"), "(#900004)");
        }
        let end = lines.iter().rposition(|l| l.starts_with("ENDSEC")).unwrap();
        lines.insert(end, format!("#900004=IFCPRESENTATIONSTYLEASSIGNMENT(({style}));"));
        let parts = looks::read_parts(&lines.join("\n")).unwrap();
        let painted: Vec<&str> = parts.iter().filter(|p| p.paint == Some((0xff8000, 90))).map(|p| p.kind.as_str()).collect();
        // The first colour the file gives is that of the door's trim.
        assert_eq!(painted, ["IFCDOOR"], "{:?}", parts.iter().map(|p| (&p.kind, p.paint)).collect::<Vec<_>>());
        assert!(parts.iter().all(|p| p.paint.is_some()));
        // Four walls, a door and a floor, each with triangles.
        assert_eq!(parts.iter().map(|p| p.id).collect::<std::collections::BTreeSet<_>>().len(), 6);
        assert!(parts.iter().all(|p| p.points.len() % 9 == 0 && !p.points.is_empty()));
    }

    #[test]
    fn a_glass_wall_in_one_piece_comes_back_with_its_grid_and_its_door() {
        let project = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":1,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3},
                     {"id":"g","levelId":"l","ax":6,"ay":0,"bx":9,"by":4,"thickness":0.1,"height":3,"curtain":{"u":1.25,"v":1.5,"mullion":0.05}},
                     {"id":"h","levelId":"l","ax":9,"ay":4,"bx":9,"by":8,"thickness":0.1,"height":3,"curtain":{"u":1,"v":3,"mullion":0.05}}],
            "openings":[{"id":"d","wallId":"g","kind":"door","offset":2.5,"width":1,"height":2.1,"sill":0}],
            "components":[{"id":"a","levelId":"l","family":"table","x":2,"y":2,"rotation":0,"width":1.6,"depth":0.9,"height":0.75},{"id":"b","levelId":"l","family":"table","x":4,"y":2,"rotation":90,"width":1.6,"depth":0.9,"height":0.75}]}"#,
        )
        .unwrap();
        let text = bim_core::ifc::to_ifc(&project, "2026-01-01T00:00:00", 1);
        let back: serde_json::Value = serde_json::from_str(&import_ifc(&text, "t").unwrap()).unwrap();
        assert_eq!((back["made"]["walls"].as_u64(), back["made"]["curtainWalls"].as_u64(), back["made"]["doors"].as_u64()), (Some(1), Some(2), Some(1)), "{}", back["made"]);
        assert!(back["left"].get("IFCCURTAINWALL").is_none() && back["left"].get("IFCDOOR").is_none(), "{}", back["left"]);
        let walls = back["project"]["walls"].as_array().unwrap();
        let near = |v: &serde_json::Value, to: f64| (v.as_f64().unwrap() - to).abs() < 0.03;
        let slant = walls.iter().find(|w| near(&w["bx"], 9.0) && near(&w["by"], 4.0) || near(&w["ax"], 9.0) && near(&w["ay"], 4.0) && near(&w["bx"], 6.0)).expect("the slanting glass wall");
        assert!(near(&slant["curtain"]["u"], 1.25) && near(&slant["curtain"]["v"], 1.5) && near(&slant["thickness"], 0.1), "{slant}");
        let door = &back["project"]["openings"][0];
        assert_eq!(door["wallId"], slant["id"]);
        assert!(near(&door["offset"], 2.5) && near(&door["width"], 1.0) && near(&door["height"], 2.1), "{door}");
    }

    #[test]
    fn details_of_an_imported_file_are_written_and_come_back() {
        let project = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":1,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3},
                     {"id":"g","levelId":"l","ax":6,"ay":0,"bx":6,"by":4,"thickness":0.1,"height":3,"curtain":{"u":1,"v":1,"mullion":0.05}}],
            "openings":[{"id":"d","wallId":"w","kind":"door","offset":2,"width":1,"height":2,"sill":0}]}"#,
        )
        .unwrap();
        // A box in plan axes: plan x, height, plan y.
        let piece = |owner: &str, kind: &str, source: u32, color: u32, clear: f64, a: [f32; 3], b: [f32; 3]| {
            let c = |k: usize| [if k & 1 == 0 { a[0] } else { b[0] }, if k & 2 == 0 { a[1] } else { b[1] }, if k & 4 == 0 { a[2] } else { b[2] }];
            let faces = [[0, 1, 3], [0, 3, 2], [4, 7, 5], [4, 6, 7], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]];
            bim_core::ifc::Detail { owner: owner.into(), kind: kind.into(), source, color: Some(color), clear, points: faces.iter().flatten().flat_map(|k| c(*k)).collect(), ..Default::default() }
        };
        let pieces = vec![
            piece("d", "door", 7, 0x764633, 0.0, [1.5, 1.0, -0.02], [2.5, 3.0, 0.02]),
            piece("d", "door", 7, 0xc0c0c0, 0.0, [2.38, 2.0, 0.02], [2.42, 2.05, 0.08]),
            piece("g", "plate", 8, 0x0080c0, 90.0, [5.99, 1.0, 0.0], [6.01, 4.0, 4.0]),
            piece("g", "member", 9, 0x794b33, 0.0, [5.97, 1.0, 1.97], [6.03, 4.0, 2.03]),
            bim_core::ifc::Detail { name: "Sofa".into(), tag: "obf|sofa".into(), level: "l".into(), ..piece("", "furniture", 11, 0x808080, 0.0, [1.0, 3.9, 1.0], [2.0, 4.8, 1.5]) },
            piece("", "railing", 10, 0xecefef, 0.0, [0.0, 1.0, 2.0], [3.0, 2.1, 2.05]),
        ];
        let text = bim_core::ifc::to_ifc_detailed(&project, "2026-01-01T00:00:00", 1, pieces.clone());
        let back = looks::read_parts(&text).unwrap();
        for p in &pieces {
            let range = |points: &[f32], k: usize| points.iter().skip(k).step_by(3).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
            let found = back.iter().filter(|b| b.paint == Some((p.color.unwrap(), p.clear as u8)) && b.kind.to_lowercase() == format!("ifc{}", p.kind)).find(|b| {
                // In the file z is up and y runs the other way.
                let (x, h, y) = (range(&p.points, 0), range(&p.points, 1), range(&p.points, 2));
                let (fx, fy, fz) = (range(&b.points, 0), range(&b.points, 1), range(&b.points, 2));
                [(x.0, fx.0), (x.1, fx.1), (h.0, fz.0), (h.1, fz.1), (-y.1, fy.0), (-y.0, fy.1)].iter().all(|(a, b)| (a - b).abs() < 1e-3)
            });
            assert!(found.is_some_and(|b| b.points.len() == p.points.len()), "{} {:?} is not in {:?}", p.kind, p.color, back.iter().map(|b| (&b.kind, b.paint)).collect::<Vec<_>>());
        }
        // The glazing and the door are elements to change again, and the wall keeps its plain solid.
        let again: serde_json::Value = serde_json::from_str(&import_ifc(&text, "t").unwrap()).unwrap();
        assert_eq!((again["made"]["curtainWalls"].as_u64(), again["made"]["doors"].as_u64(), again["made"]["railings"].as_u64()), (Some(1), Some(1), Some(1)), "{again}");
        assert!(text.contains("'Body','SweptSolid'") && text.contains("'Sofa'") && text.contains("'obf|sofa'"));
    }

    #[test]
    fn a_wall_that_starts_between_storeys_makes_no_storey_of_its_own() {
        let project = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"Ground","elevation":0.6,"height":3}],
            "walls":[{"id":"w","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3},
                     {"id":"b","levelId":"l","ax":0,"ay":4,"bx":6,"by":4,"thickness":0.2,"height":0.6,"baseOffset":2.4}]}"#,
        )
        .unwrap();
        let back: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&project, "2026-01-01T00:00:00", 1), "t").unwrap()).unwrap();
        let levels = back["project"]["levels"].as_array().unwrap();
        assert_eq!((levels.len(), levels[0]["name"].as_str()), (1, Some("Ground")), "{levels:?}");
        assert!((back["project"]["walls"][1]["baseOffset"].as_f64().unwrap() - 2.4).abs() < 0.001);
    }

    #[test]
    fn a_beam_just_under_a_floor_does_not_hide_its_storey() {
        let project = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"b","name":"Basement","elevation":-2.7,"height":3},{"id":"g","name":"Ground","elevation":0.3,"height":3.3}],
            "walls":[{"id":"w","levelId":"b","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3},
                     {"id":"beam","levelId":"b","ax":0,"ay":4,"bx":6,"by":4,"thickness":0.2,"height":0.3,"baseOffset":2.7},
                     {"id":"v","levelId":"g","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3.3}]}"#,
        )
        .unwrap();
        let back: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&project, "2026-01-01T00:00:00", 1), "t").unwrap()).unwrap();
        let levels = back["project"]["levels"].as_array().unwrap();
        let found: Vec<_> = levels.iter().map(|l| (l["name"].as_str().unwrap(), l["elevation"].as_f64().unwrap())).collect();
        assert_eq!(found, [("Basement", -2.7), ("Ground", 0.3)]);
        // The beam stays with the storey it closes.
        let on: Vec<_> = back["project"]["walls"].as_array().unwrap().iter().map(|w| w["levelId"].as_str().unwrap()).collect();
        assert_eq!(on, ["ifc-level-1", "ifc-level-1", "ifc-level-2"]);
    }

    #[test]
    fn rooms_come_with_their_names_and_outlines() {
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3}],
            "rooms":[{"id":"r","levelId":"l","name":"Main bedroom","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3},{"x":0,"y":3}]}]}"#,
        )
        .unwrap();
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1), "Back").unwrap()).unwrap();
        assert_eq!((&made["made"]["rooms"], &made["left"]), (&1.into(), &serde_json::json!({})));
        let back = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        assert_eq!(back.rooms[0].name, "Main bedroom");
        assert!((bim_core::geometry::polygon_area(&back.rooms[0].points) - 12.0).abs() < 0.01);
    }

    #[test]
    fn an_export_comes_back_as_the_elements_it_was_made_from() {
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&sample(), "Back").unwrap()).unwrap();
        assert_eq!(made["made"], serde_json::json!({ "levels": 1, "walls": 4, "curtainWalls": 0, "rooms": 0, "doors": 1, "windows": 0, "slabs": 1, "shafts": 0, "roofs": 0, "stairs": 0, "ramps": 0, "railings": 0, "footings": 0, "beams": 0, "columns": 0, "wallTypes": 1, "names": 6 }));
        // It is a sound project, and the editor reads it.
        let project = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        assert_eq!((project.walls.len(), project.openings.len(), project.slabs.len()), (4, 1, 1));
        // The walls are back on their lines, 6 by 4 metres, joined at the corners, 0.2 thick and 3 high.
        let mut ends: Vec<(i64, i64)> = project.walls.iter().flat_map(|w| [(w.ax, w.ay), (w.bx, w.by)]).map(|(x, y)| ((x * 1000.0).round() as i64, (y * 1000.0).round() as i64)).collect();
        ends.sort();
        ends.dedup();
        assert_eq!(ends, vec![(0, 0), (0, 4000), (6000, 0), (6000, 4000)]);
        assert!(project.walls.iter().all(|w| (w.thickness - 0.2).abs() < 1e-3 && (w.height - 3.0).abs() < 1e-3 && w.unjoined.is_none()));
        // The door is in its wall where it was: 0.9 by 2.1, three metres along, on the floor.
        let door = &project.openings[0];
        let host = project.walls.iter().find(|w| w.id == door.wall_id).unwrap();
        assert!((host.ay.abs() < 1e-6 && host.by.abs() < 1e-6) && (door.width - 0.9).abs() < 1e-3 && (door.height - 2.1).abs() < 1e-3 && door.sill.abs() < 1e-3);
        let along = if host.ax < host.bx { door.offset } else { 6.0 - door.offset };
        assert!((along - 3.0).abs() < 1e-3, "{along}");
        // The floor has its outline and thickness.
        let floor = &project.slabs[0];
        assert!(floor.kind == "floor" && floor.points.len() == 4 && (floor.thickness - 0.2).abs() < 1e-3);
        assert!((bim_core::geometry::polygon_area(&floor.points) - 24.0).abs() < 1e-3);
        // Exported again, it is the same building: the same volume of wall and floor.
        let again = read_ifc(&bim_core::ifc::to_ifc(&project, "2026-01-01T00:00:00", 1)).unwrap();
        let first = read_ifc(&sample()).unwrap();
        assert!((volume_and_top(&again).0 - volume_and_top(&first).0).abs() < 0.02, "{} {}", volume_and_top(&again).0, volume_and_top(&first).0);
    }

    #[test]
    fn walls_at_odd_angles_and_on_two_levels_come_back_true() {
        // An L of walls with a partition into one side, a wall upstairs, a window and a column.
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3},{"id":"f","name":"F","elevation":3,"height":2.8}],
            "walls":[{"id":"a","levelId":"g","ax":0,"ay":0,"bx":8,"by":0,"thickness":0.25,"height":3},{"id":"b","levelId":"g","ax":8,"ay":0,"bx":8,"by":4,"thickness":0.25,"height":3},
            {"id":"c","levelId":"g","ax":8,"ay":4,"bx":4,"by":4,"thickness":0.25,"height":3},{"id":"d","levelId":"g","ax":4,"ay":4,"bx":3,"by":7,"thickness":0.25,"height":3},
            {"id":"e","levelId":"g","ax":3,"ay":7,"bx":0,"by":7,"thickness":0.25,"height":3},{"id":"f","levelId":"g","ax":0,"ay":7,"bx":0,"by":0,"thickness":0.25,"height":3},
            {"id":"t","levelId":"g","ax":4,"ay":0,"bx":4,"by":4,"thickness":0.12,"height":3},{"id":"u","levelId":"f","ax":0,"ay":0,"bx":8,"by":0,"thickness":0.2,"height":2.8}],
            "openings":[{"id":"n","wallId":"b","kind":"window","offset":2,"width":1.2,"height":1.2,"sill":0.9}],
            "columns":[{"id":"k","levelId":"g","x":2,"y":5.5,"width":0.3,"depth":0.4,"height":3}]}"#,
        )
        .unwrap();
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1), "Back").unwrap()).unwrap();
        let back = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        assert_eq!((back.levels.len(), back.walls.len(), back.openings.len(), back.columns.len()), (2, 8, 1, 1));
        assert!((back.levels[1].elevation - 3.0).abs() < 1e-3 && (back.levels[1].height - 2.8).abs() < 1e-3);
        // Each wall of the source has one in what came back with its thickness and its ends, either way round.
        for w in &source.walls {
            let same = |x: f64, y: f64, bx: f64, by: f64| (x - bx).abs() < 2e-3 && (y - by).abs() < 2e-3;
            let found = back.walls.iter().any(|b| {
                (b.thickness - w.thickness).abs() < 2e-3 && ((same(w.ax, w.ay, b.ax, b.ay) && same(w.bx, w.by, b.bx, b.by)) || (same(w.ax, w.ay, b.bx, b.by) && same(w.bx, w.by, b.ax, b.ay)))
            });
            // The wall upstairs stands alone: it comes back as long as its body, half a thickness past each end of its line.
            let alone = w.id == "u" && back.walls.iter().any(|b| b.unjoined.as_deref() == Some("both") && (b.thickness - 0.2).abs() < 2e-3 && ((b.bx - b.ax).abs() - 8.2).abs() < 2e-3);
            assert!(found || alone, "wall {} did not come back: {:?}", w.id, back.walls.iter().map(|b| (b.ax, b.ay, b.bx, b.by, b.thickness)).collect::<Vec<_>>());
        }
        let window = &back.openings[0];
        assert!((window.width - 1.2).abs() < 2e-3 && (window.sill - 0.9).abs() < 2e-3 && (window.offset - 2.0).abs() < 2e-3, "{window:?}");
    }

    #[test]
    fn roofs_stairs_beams_types_and_names_come_back_too() {
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"g","ax":0,"ay":0,"bx":10,"by":0,"thickness":0.23,"height":3,"type":"brick230"},{"id":"b","levelId":"g","ax":10,"ay":0,"bx":10,"by":4,"thickness":0.23,"height":3,"type":"brick230"},
            {"id":"p","levelId":"g","ax":5,"ay":0,"bx":5,"by":4,"thickness":0.115,"height":3,"type":"brick115"}],
            "slabs":[{"id":"h","levelId":"g","kind":"roof","thickness":0.2,"pitch":30,"points":[{"x":0,"y":0},{"x":10,"y":0},{"x":10,"y":4},{"x":4,"y":4},{"x":4,"y":10},{"x":0,"y":10}]},
            {"id":"k","levelId":"g","kind":"roof","thickness":0.2,"pitch":40,"shape":"gable","points":[{"x":20,"y":0},{"x":28,"y":0},{"x":28,"y":5},{"x":20,"y":5}]}],
            "stairs":[{"id":"s","levelId":"g","ax":1,"ay":6,"bx":1,"by":9,"width":1.1}],
            "members":[{"id":"m","levelId":"g","role":"beam","ax":0,"ay":2,"bx":10,"by":2,"width":0.25,"depth":0.5,"offset":2.75}]}"#,
        )
        .unwrap();
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1), "Back").unwrap()).unwrap();
        let back = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        assert_eq!(made["left"], serde_json::json!({}), "{}", made["made"]);
        // The L roof keeps its six corners and its pitch as a hip; the other comes back a gable.
        let roofs: Vec<_> = back.slabs.iter().filter(|s| s.kind == "roof").collect();
        assert_eq!(roofs.len(), 2);
        let (l, gable) = if roofs[0].points.len() == 6 { (roofs[0], roofs[1]) } else { (roofs[1], roofs[0]) };
        assert!(l.points.len() == 6 && (l.pitch - 30.0).abs() < 0.5 && l.shape.is_none(), "{} {}", l.points.len(), l.pitch);
        assert!((bim_core::geometry::polygon_area(&l.points) - 64.0).abs() < 0.01);
        assert!(gable.points.len() == 4 && (gable.pitch - 40.0).abs() < 0.5 && gable.shape.as_deref() == Some("gable"), "{} {:?}", gable.pitch, gable.shape);
        // The stair climbs the way it did, at its width.
        let stair = &back.stairs[0];
        assert!((stair.ax - 1.0).abs() < 0.01 && (stair.ay - 6.0).abs() < 0.01 && (stair.by - 9.0).abs() < 0.01 && (stair.width - 1.1).abs() < 0.01, "{stair:?}");
        // The beam has its line, its section and its height.
        let beam = &back.members[0];
        assert!((beam.width - 0.25).abs() < 2e-3 && (beam.depth - 0.5).abs() < 2e-3 && (beam.offset - 2.75).abs() < 2e-3 && ((beam.bx - beam.ax).abs() - 10.0).abs() < 2e-3, "{beam:?}");
        // The thicker wall's three layers came across with their thicknesses and materials.
        let brick = back.types.iter().find(|t| t.id.starts_with("ifc-walltype") && t.layers.len() == 3).expect("a three-layer type");
        assert!((brick.layers[1].thickness - 0.2).abs() < 1e-6 && brick.layers[1].material_id == "brick" && brick.layers[0].material_id == "plaster", "{:?}", brick.layers);
        // Two kinds of wall in the file are two wall types here, named from the file's, and each wall has its name.
        let named: Vec<&str> = back.types.iter().filter(|t| t.id.starts_with("ifc-walltype")).map(|t| t.name.as_str()).collect();
        assert_eq!(named.len(), 2, "{named:?}");
        assert!(named.iter().any(|n| n.contains("230")) && named.iter().any(|n| n.contains("115")), "{named:?}");
        assert!(back.walls.iter().all(|w| w.type_id.as_deref().is_some_and(|id| back.types.iter().any(|t| t.id == id && (t.thickness() - w.thickness).abs() < 1e-3))));
        assert_eq!(back.values.get("ifc-wall-1").and_then(|v| v.get("ifc-name")).and_then(|v| v.as_str()), Some("Wall 1"));
        // Floor types from the library are still there for new floors.
        assert!(back.types.iter().any(|t| t.kind == "floor"));
    }

    #[test]
    fn a_hole_in_a_floor_comes_back_as_a_shaft_and_plates_are_exported() {
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"g","ax":0,"ay":0,"bx":8,"by":0,"thickness":0.2,"height":3}],
            "slabs":[{"id":"f","levelId":"g","kind":"floor","thickness":0.2,"pitch":0,"points":[{"x":0,"y":0},{"x":8,"y":0},{"x":8,"y":6},{"x":0,"y":6}]}],
            "shafts":[{"id":"s","levelId":"g","points":[{"x":3,"y":2},{"x":5,"y":2},{"x":5,"y":4},{"x":3,"y":4}]}],
            "columns":[{"id":"c","levelId":"g","x":1,"y":5,"width":0.3,"depth":0.3,"height":3}],
            "members":[{"id":"m","levelId":"g","role":"beam","ax":1,"ay":5,"bx":7,"by":5,"width":0.2,"depth":0.4,"offset":2.8}],
            "data":{"m":{"connectionA":"endplate","connectionB":"fin"},"c":{"baseplate":true}}}"#,
        )
        .unwrap();
        let ifc = bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1);
        // The three plates are in the file, each a solid of its size.
        assert_eq!(ifc.matches("IFCPLATE(").count(), 3);
        let plates: Vec<_> = read_elements(&ifc).unwrap().into_iter().filter(|e| e.kind == "IFCPLATE").collect();
        assert_eq!(plates.len(), 3);
        let size = |e: &import::Element, k: usize| e.points.iter().map(|p| p[k]).fold(f64::MIN, f64::max) - e.points.iter().map(|p| p[k]).fold(f64::MAX, f64::min);
        let end = plates.iter().find(|e| e.name.starts_with("End plate")).unwrap();
        assert!((size(end, 0) - 0.02).abs() < 1e-3 && (size(end, 1) - 0.3).abs() < 1e-3 && (size(end, 2) - 0.5).abs() < 1e-3, "{} {} {}", size(end, 0), size(end, 1), size(end, 2));
        // Read back, the floor has its hole again as a shaft, 2 by 2 metres.
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&ifc, "Back").unwrap()).unwrap();
        let back = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        assert_eq!(back.shafts.len(), 1);
        assert!((bim_core::geometry::polygon_area(&back.shafts[0].points) - 4.0).abs() < 1e-3);
        assert!((bim_core::geometry::polygon_area(&back.slabs[0].points) - 48.0).abs() < 1e-3);
    }

    #[test]
    fn the_exported_ground_is_cut_under_a_building_pad() {
        let ground = |pad: &str| {
            read_elements(&bim_core::ifc::to_ifc(
                &bim_core::parse::parse_project(&format!(
                    r#"{{"version":1,"name":"t","levels":[{{"id":"l","name":"G","elevation":0,"height":3}}],
                    "topos":[{{"id":"t","levelId":"l","points":[{{"x":0,"y":0}},{{"x":20,"y":0}},{{"x":20,"y":20}},{{"x":0,"y":20}}],"heights":[0,0,2,2]}}]{pad}}}"#
                ))
                .unwrap(),
                "2026-01-01T00:00:00",
                1,
            ))
            .unwrap()
        };
        let area = |elements: &[import::Element]| -> f64 {
            let e = elements.iter().find(|e| e.kind == "IFCGEOGRAPHICELEMENT").unwrap();
            e.points.chunks_exact(3).map(|t| ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0])).abs() / 2.0).sum()
        };
        assert!((area(&ground("")) - 400.0).abs() < 0.01);
        let cut = ground(r#","slabs":[{"id":"p","levelId":"l","kind":"pad","points":[{"x":5,"y":5},{"x":11,"y":5},{"x":11,"y":9},{"x":5,"y":9}],"thickness":0.3,"pitch":0}]"#);
        assert!((area(&cut) - 376.0).abs() < 0.01, "{}", area(&cut));
    }

    #[test]
    fn rolled_sections_are_exported_as_their_own_shapes() {
        let beam = |section: &str| {
            let data = if section.is_empty() { String::new() } else { format!(r#","data":{{"m":{{"section":"{section}"}}}}"#) };
            exported(&format!(
                r#"{{"version":1,"name":"t","levels":[{{"id":"l","name":"G","elevation":0,"height":3}}],
                "members":[{{"id":"m","levelId":"l","role":"beam","ax":0,"ay":0,"bx":5,"by":0,"width":0.2,"depth":0.4,"offset":2.8}}]{data}}}"#
            ))
        };
        let size = |s: &Shapes, k: usize| s.positions.chunks_exact(3).map(|p| p[k]).fold(f32::MIN, f32::max) - s.positions.chunks_exact(3).map(|p| p[k]).fold(f32::MAX, f32::min);
        let solid = volume_and_top(&beam("")).0;
        assert!((solid - 5.0 * 0.2 * 0.4).abs() < 1e-3);
        for section in ["i", "channel", "tube"] {
            let shape = beam(section);
            // The same length, width and depth, in the same place, with far less steel in it.
            assert!((size(&shape, 0) - 5.0).abs() < 1e-3 && (size(&shape, 1) - 0.2).abs() < 1e-3 && (size(&shape, 2) - 0.4).abs() < 1e-3, "{section}: {} {} {}", size(&shape, 0), size(&shape, 1), size(&shape, 2));
            let (volume, top) = volume_and_top(&shape);
            assert!(volume < solid * 0.5 && volume > solid * 0.05 && (top - 3.0).abs() < 1e-3, "{section}: {volume} {top}");
        }
    }

    #[test]
    fn a_blend_is_exported_with_its_smaller_top() {
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3}],
            "extrusions":[{"id":"x","levelId":"g","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":4},{"x":0,"y":4}],"start":0,"end":3,"void":false,"taper":0.5}]}"#,
        )
        .unwrap();
        let elements = read_elements(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1)).unwrap();
        let blend = elements.iter().find(|e| e.kind == "IFCBUILDINGELEMENTPROXY").expect("the blend is read back");
        // At the top it is 2 m across (from 1 to 3); at the base 4 m.
        let across = |z: f64| {
            let xs: Vec<f64> = blend.points.iter().filter(|p| (p[2] - z).abs() < 1e-6).map(|p| p[0]).collect();
            xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min)
        };
        assert!((across(3.0) - 2.0).abs() < 1e-6 && (across(0.0) - 4.0).abs() < 1e-6, "{} {}", across(3.0), across(0.0));
    }

    #[test]
    fn ramps_railings_and_pad_footings_come_back_too() {
        let source = bim_core::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"g","name":"G","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"g","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3}],
            "ramps":[{"id":"r","levelId":"g","ax":0,"ay":4,"bx":6,"by":4,"width":1.2,"rise":0.5}],
            "railings":[{"id":"h","levelId":"g","ax":0,"ay":8,"bx":3,"by":8,"height":1}],
            "footings":[{"id":"f","levelId":"g","x":10,"y":2,"width":1.2,"depth":1.0,"thickness":0.4}]}"#,
        )
        .unwrap();
        let made: serde_json::Value = serde_json::from_str(&import_ifc(&bim_core::ifc::to_ifc(&source, "2026-01-01T00:00:00", 1), "Back").unwrap()).unwrap();
        assert_eq!(made["left"], serde_json::json!({}), "{}", made["made"]);
        let back = bim_core::parse::parse_project(&made["project"].to_string()).unwrap();
        let ramp = &back.ramps[0];
        assert!((ramp.ax - 0.0).abs() < 0.01 && (ramp.bx - 6.0).abs() < 0.01 && (ramp.width - 1.2).abs() < 0.01 && (ramp.rise - 0.5).abs() < 0.01, "{ramp:?}");
        let rail = &back.railings[0];
        assert!(((rail.bx - rail.ax).abs() - 3.0).abs() < 0.06 && (rail.height - 1.0).abs() < 0.01, "{rail:?}");
        let pad = &back.footings[0];
        assert!((pad.x - 10.0).abs() < 0.01 && (pad.width - 1.2).abs() < 0.01 && (pad.thickness - 0.4).abs() < 0.01, "{pad:?}");
    }

    #[test]
    fn what_is_not_an_ifc_file_is_refused() {
        assert!(read_ifc("hello").is_err());
    }
}

#[cfg(test)]
mod on_a_file {
    /// Reads the file named by IFC_FILE and prints what was found, to compare with another reader.
    /// Run with: IFC_FILE=path cargo test -p bim-ifc-wasm -- --ignored --nocapture
    #[test]
    #[ignore = "needs IFC_FILE"]
    fn report() {
        let path = std::env::var("IFC_FILE").expect("set IFC_FILE");
        let shapes = super::read_ifc(&std::fs::read_to_string(path).unwrap()).unwrap();
        let bounds = |k: usize| shapes.positions.iter().skip(k).step_by(3).fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        println!("RUST elements={} triangles={} x={:?} y={:?} z={:?}", shapes.elements, shapes.positions.len() / 9, bounds(0), bounds(1), bounds(2));
        let made: serde_json::Value = serde_json::from_str(&super::import_ifc(&std::fs::read_to_string(std::env::var("IFC_FILE").unwrap()).unwrap(), "t").unwrap()).unwrap();
        println!("IMPORT made={} left={} sound={:?}", made["made"], made["left"], bim_core::parse::parse_project(&made["project"].to_string()).map(|p| p.walls.len()));
    }
}
