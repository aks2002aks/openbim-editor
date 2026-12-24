//! Reading the shapes of an IFC file, to show it as a reference model, with
//! the Rust `ifc-lite` crates.
//!
//! This is a module of its own, apart from the modelling core, because the
//! IFC geometry kernel is large: the editor fetches it only when someone
//! links an IFC file.

use ifc_lite_core::{has_geometry_by_name, EntityDecoder, EntityScanner};
use ifc_lite_geometry::{void_index_from_content, GeometryRouter};
use wasm_bindgen::prelude::*;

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
        // 6 by 4 metres to the walls' centre lines, so 6.2 by 4.2 over their faces; from under the floor to the wall tops.
        assert!((x.1 - x.0 - 6.2).abs() < 0.01 && (y.1 - y.0 - 4.2).abs() < 0.01, "{x:?} {y:?}");
        assert!((z.0 + 0.2).abs() < 0.01 && (z.1 - 3.0).abs() < 0.01, "{z:?}");
        // The door is cut out of its wall. On the planes of that wall's two faces lie the faces themselves, each
        // 6.2 by 3 less the 0.9 by 2.1 opening, and the ends of the two walls that meet it, 0.2 by 3 each.
        let face: f32 = shapes
            .positions
            .chunks_exact(9)
            .filter(|t| [t[1], t[4], t[7]].iter().all(|y| (y - 0.1).abs() < 1e-3) || [t[1], t[4], t[7]].iter().all(|y| (y + 0.1).abs() < 1e-3))
            .map(|t| (((t[3] - t[0]) * (t[8] - t[2]) - (t[5] - t[2]) * (t[6] - t[0])) / 2.0).abs())
            .sum();
        assert!((face - (2.0 * (6.2 * 3.0 - 0.9 * 2.1) + 2.0 * 0.2 * 3.0)).abs() < 0.01, "{face}");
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
    }
}
