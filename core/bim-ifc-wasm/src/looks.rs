//! How an IFC file itself draws a building: every shape with the colour the
//! file gives it, cut by its openings, and the element it belongs to.

use ifc_lite_core::{has_geometry_by_name, EntityDecoder, EntityScanner};
use ifc_lite_geometry::{void_index_from_content, GeometryRouter};
use std::collections::BTreeMap;

/// A surface colour: 0xRRGGBB, and how clear it is from 0 to 100.
pub type Paint = (u32, u8);

/// One piece of an element: a solid or a mesh of its own in the file, in one colour.
pub struct Part {
    /// The element's number in the file, and its IFC type.
    pub id: u32,
    pub kind: String,
    /// None where the file gives no colour.
    pub paint: Option<Paint>,
    /// Corners of its triangles in the file's axes: x, y, and z for the height, in metres.
    pub points: Vec<f32>,
}

/// The colour a surface style gives, or a style assignment that holds one.
fn paint_of(decoder: &mut EntityDecoder, style: u32, depth: u8) -> Option<Paint> {
    let entity = decoder.decode_by_id(style).ok()?;
    let kind = entity.ifc_type.as_str().to_ascii_uppercase();
    match kind.as_str() {
        "IFCSURFACESTYLERENDERING" | "IFCSURFACESTYLESHADING" => {
            let clear = entity.get_float(1).unwrap_or(0.0).clamp(0.0, 1.0);
            let colour = decoder.decode_by_id(entity.get_ref(0)?).ok()?;
            let part = |i: usize| (colour.get_float(i).unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u32;
            Some(((part(1) << 16) | (part(2) << 8) | part(3), (clear * 100.0).round() as u8))
        }
        "IFCSURFACESTYLE" | "IFCPRESENTATIONSTYLEASSIGNMENT" if depth < 4 => {
            let held = entity.get_refs(if kind == "IFCSURFACESTYLE" { 2 } else { 0 })?;
            held.into_iter().find_map(|id| paint_of(decoder, id, depth + 1))
        }
        _ => None,
    }
}

/// The colour of a styled item.
fn styled(decoder: &mut EntityDecoder, item: u32) -> Option<Paint> {
    let styles = decoder.decode_by_id(item).ok()?.get_refs(1)?;
    styles.into_iter().find_map(|id| paint_of(decoder, id, 0))
}

/// The colour of a piece of geometry; one cut out of another has the colour of what it was cut from.
fn item_paint(decoder: &mut EntityDecoder, mut item: u32) -> Option<Paint> {
    for _ in 0..8 {
        let styles = decoder.styled_item_ids(item).map(<[u32]>::to_vec).unwrap_or_default();
        if let Some(paint) = styles.into_iter().find_map(|id| styled(decoder, id)) {
            return Some(paint);
        }
        let entity = decoder.decode_by_id(item).ok()?;
        if !matches!(entity.ifc_type.as_str().to_ascii_uppercase().as_str(), "IFCBOOLEANRESULT" | "IFCBOOLEANCLIPPINGRESULT") {
            return None;
        }
        item = entity.get_ref(1)?;
    }
    None
}

/// The material behind a material association: itself, or the first of a layer set, a profile set or a list.
fn material_of(decoder: &mut EntityDecoder, mut id: u32) -> Option<u32> {
    for _ in 0..6 {
        let entity = decoder.decode_by_id(id).ok()?;
        let at = match entity.ifc_type.as_str().to_ascii_uppercase().as_str() {
            "IFCMATERIAL" => return Some(id),
            "IFCMATERIALCONSTITUENTSET" | "IFCMATERIALCONSTITUENT" | "IFCMATERIALPROFILESET" | "IFCMATERIALPROFILE" => 2,
            _ => 0,
        };
        id = entity.get_ref(at).or_else(|| entity.get_refs(at)?.first().copied())?;
    }
    None
}

/// Every element's shape as the file draws it. Spaces and openings are not things to see, and are left out.
pub fn read_parts(text: &str) -> Result<Vec<Part>, String> {
    if !text.contains("ISO-10303-21") {
        return Err("It is not an IFC file.".into());
    }
    let mut decoder = EntityDecoder::new(text);
    let router = GeometryRouter::with_units(text, &mut decoder);
    let voids = void_index_from_content(text, &mut decoder);

    // What a material looks like, and which material an element is of: for shapes with no colour of their own.
    let mut material_paint: BTreeMap<u32, Paint> = BTreeMap::new();
    let mut material: BTreeMap<u32, u32> = BTreeMap::new();
    let mut scanner = EntityScanner::new(text);
    while let Some((_, type_name, start, end)) = scanner.next_entity() {
        if type_name == "IFCMATERIALDEFINITIONREPRESENTATION" {
            let Ok(tie) = decoder.decode_at(start, end) else { continue };
            let (Some(shown), Some(of)) = (tie.get_refs(2), tie.get_ref(3)) else { continue };
            let items: Vec<u32> = shown.into_iter().filter_map(|id| decoder.decode_by_id(id).ok()?.get_refs(3)).flatten().collect();
            if let Some(paint) = items.into_iter().find_map(|id| styled(&mut decoder, id)) {
                material_paint.insert(of, paint);
            }
        } else if type_name == "IFCRELASSOCIATESMATERIAL" {
            let Ok(tie) = decoder.decode_at(start, end) else { continue };
            let (Some(related), Some(of)) = (tie.get_refs(4), tie.get_ref(5)) else { continue };
            if let Some(found) = material_of(&mut decoder, of) {
                material.extend(related.into_iter().map(|id| (id, found)));
            }
        }
    }

    let mut out: Vec<Part> = vec![];
    let mut known: BTreeMap<u32, Option<Paint>> = BTreeMap::new();
    let mut scanner = EntityScanner::new(text);
    while let Some((_, type_name, start, end)) = scanner.next_entity() {
        if !has_geometry_by_name(type_name) || matches!(type_name, "IFCOPENINGELEMENT" | "IFCSPACE") {
            continue;
        }
        let Ok(element) = decoder.decode_at(start, end) else { continue };
        let own = material.get(&element.id).and_then(|m| material_paint.get(m)).copied();
        let mut looks: Vec<(Option<Paint>, Vec<f32>)> = vec![];
        // The library answers for elements with openings by one call and for those without by another.
        let cut = router.process_element_with_styled_submeshes_and_voids(&element, &mut decoder, &voids).ok().filter(|parts| !parts.is_empty());
        if let Some(parts) = cut.or_else(|| router.process_element_with_styled_submeshes_textured(&element, &mut decoder, &Default::default()).ok()) {
            let of_material = parts.ids_are_materials();
            for (sub, within) in parts.into_iter_with_occurrences() {
                let paint = if of_material {
                    material_paint.get(&sub.geometry_id).copied()
                } else {
                    let mut find = |id: u32| *known.entry(id).or_insert_with(|| item_paint(&mut decoder, id));
                    find(sub.geometry_id).or_else(|| within.iter().rev().find_map(|id| find(*id)))
                };
                looks.push((paint.or(own), corners(&sub.mesh)));
            }
        }
        // A shape the library gives only as a whole is still drawn, in its material's colour.
        if looks.iter().all(|(_, points)| points.is_empty()) {
            let Ok(parts) = router.process_element_with_voids_parts(&element, &mut decoder, &voids) else { continue };
            for mesh in parts {
                looks.push((own, corners(&mesh)));
            }
        }
        out.extend(looks.into_iter().filter(|(_, points)| !points.is_empty()).map(|(paint, points)| Part { id: element.id, kind: type_name.to_string(), paint, points }));
    }
    Ok(out)
}

fn corners(mesh: &ifc_lite_geometry::Mesh) -> Vec<f32> {
    let mut points = Vec::with_capacity(mesh.indices.len() * 3);
    for triangle in mesh.indices.chunks_exact(3) {
        let corner = |i: u32| mesh.positions.get(i as usize * 3..i as usize * 3 + 3).map(|p| [0, 1, 2].map(|k| (f64::from(p[k]) + mesh.origin[k]) as f32));
        if let (Some(a), Some(b), Some(c)) = (corner(triangle[0]), corner(triangle[1]), corner(triangle[2])) {
            points.extend([a, b, c].concat());
        }
    }
    points
}
