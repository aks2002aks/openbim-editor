//! What a new project starts with: materials, layered wall and floor types,
//! and the component families that can be placed. Projects carry their own
//! copies of the materials and types, so editing them never changes these.

use crate::model::{AssemblyType, Layer, Material, OpeningType};
use serde::Serialize;

/// How a material's cut or surface is drawn in plan.
pub const PATTERNS: &[&str] = &["solid", "none", "diagonal", "crosshatch", "horizontal", "vertical", "dots"];
pub const MATERIAL_CATEGORIES: &[&str] = &[
    "Concrete", "Masonry", "Metal", "Wood", "Glass", "Plaster", "Paint", "Flooring", "Ceramic", "Insulation",
    "Ceiling", "Fabric", "Stone", "Roofing", "Miscellaneous",
];
/// What a layer of a wall or floor is for.
pub const LAYER_FUNCTIONS: &[&str] = &["Structure", "Substrate", "Thermal/Air", "Finish 1", "Finish 2", "Membrane"];
pub const WALL_FUNCTIONS: &[&str] = &["Exterior", "Interior", "Foundation", "Retaining", "Soffit", "Core-shaft"];
pub const STRUCTURAL_USAGES: &[&str] = &["Non-bearing", "Bearing", "Shear", "Structural combined"];
pub const LOCATION_LINES: &[&str] = &["Wall centerline", "Finish face: exterior", "Finish face: interior", "Core centerline", "Core face: exterior", "Core face: interior"];

fn material(id: &str, name: &str, category: &str, color: u32, cut: &str, density: f64, conductivity: f64, transparency: f64) -> Material {
    Material {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        description: String::new(),
        manufacturer: String::new(),
        model: String::new(),
        cost: 0.0,
        url: String::new(),
        color,
        transparency,
        surface_pattern: "none".into(),
        cut_pattern: cut.into(),
        density,
        conductivity,
        // Metals shine; everything else is matt unless it is told otherwise.
        roughness: if category == "Metal" { Some(0.35) } else if category == "Glass" || category == "Stone" || category == "Ceramic" { Some(0.25) } else { None },
        metalness: if category == "Metal" { Some(0.9) } else { None },
        texture: None,
    }
}

pub fn default_materials() -> Vec<Material> {
    vec![
        material("plaster", "Plaster", "Plaster", 0xd9d4cb, "solid", 1300.0, 0.57, 0.0),
        material("brick", "Brick, common", "Masonry", 0xb5654a, "diagonal", 1900.0, 0.77, 0.0),
        material("block", "Concrete masonry unit", "Masonry", 0xbfc3c7, "crosshatch", 1400.0, 1.1, 0.0),
        material("concrete", "Concrete, cast in place", "Concrete", 0x9da3a8, "dots", 2400.0, 1.7, 0.0),
        material("screed", "Cement screed", "Concrete", 0xb4b8bc, "dots", 2100.0, 1.4, 0.0),
        material("steel", "Steel", "Metal", 0x7d8791, "solid", 7850.0, 50.0, 0.0),
        material("aluminium", "Aluminium", "Metal", 0xc3c9cf, "solid", 2700.0, 160.0, 0.0),
        material("softwood", "Softwood, lumber", "Wood", 0xc9a26b, "vertical", 500.0, 0.13, 0.0),
        material("hardwood", "Hardwood flooring", "Flooring", 0x9a6b3f, "horizontal", 700.0, 0.17, 0.0),
        material("plywood", "Plywood, sheathing", "Wood", 0xd2b383, "horizontal", 600.0, 0.13, 0.0),
        material("gypsum", "Gypsum wall board", "Plaster", 0xe9e6df, "solid", 800.0, 0.25, 0.0),
        material("glass", "Glass, clear", "Glass", 0x8fc7ea, "none", 2500.0, 1.0, 55.0),
        material("ceramic", "Ceramic tile", "Ceramic", 0xe2ded4, "crosshatch", 2300.0, 1.3, 0.0),
        material("marble", "Marble", "Stone", 0xe8e4dc, "none", 2700.0, 2.9, 0.0),
        material("insulation", "Mineral wool insulation", "Insulation", 0xe6d58a, "crosshatch", 40.0, 0.04, 0.0),
        material("paint-white", "Paint, white", "Paint", 0xf4f3ef, "none", 1200.0, 0.5, 0.0),
        material("paint-blue", "Paint, blue", "Paint", 0x4a78c2, "none", 1200.0, 0.5, 0.0),
        material("roof-tile", "Clay roof tile", "Roofing", 0xa65a44, "diagonal", 1900.0, 0.84, 0.0),
        material("ceiling-tile", "Acoustic ceiling tile", "Ceiling", 0xefece6, "none", 300.0, 0.06, 0.0),
        material("fabric", "Fabric, linen", "Fabric", 0xb9ad9a, "none", 300.0, 0.06, 0.0),
    ]
}

fn layer(function: &str, material_id: &str, thickness: f64, core: bool) -> Layer {
    Layer { function: function.into(), material_id: material_id.into(), thickness, core }
}

fn assembly(id: &str, kind: &str, name: &str, function: &str, layers: Vec<Layer>) -> AssemblyType {
    AssemblyType { id: id.into(), kind: kind.into(), name: name.into(), function: function.into(), layers }
}

pub fn default_types() -> Vec<AssemblyType> {
    vec![
        assembly("generic230", "wall", "Generic 230", "Exterior", vec![layer("Structure", "plaster", 0.23, true)]),
        assembly("brick230", "wall", "Brick 230, plastered", "Exterior", vec![
            layer("Finish 1", "plaster", 0.015, false), layer("Structure", "brick", 0.2, true), layer("Finish 2", "plaster", 0.015, false),
        ]),
        assembly("brick115", "wall", "Brick partition 115", "Interior", vec![
            layer("Finish 1", "plaster", 0.0125, false), layer("Structure", "brick", 0.09, true), layer("Finish 2", "plaster", 0.0125, false),
        ]),
        assembly("concrete200", "wall", "Concrete 200", "Exterior", vec![layer("Structure", "concrete", 0.2, true)]),
        assembly("block150", "wall", "Concrete block 150", "Interior", vec![layer("Structure", "block", 0.15, true)]),
        assembly("timber100", "wall", "Timber stud 100", "Interior", vec![
            layer("Finish 1", "gypsum", 0.0125, false), layer("Structure", "softwood", 0.075, true), layer("Finish 2", "gypsum", 0.0125, false),
        ]),
        assembly("cavity300", "wall", "Insulated cavity wall 300", "Exterior", vec![
            layer("Finish 1", "brick", 0.1, false), layer("Thermal/Air", "insulation", 0.075, false),
            layer("Structure", "block", 0.11, true), layer("Finish 2", "plaster", 0.015, false),
        ]),
        assembly("slab150", "floor", "Concrete slab 150", "Interior", vec![layer("Structure", "concrete", 0.15, true)]),
        assembly("slab-tiled200", "floor", "Tiled concrete floor 200", "Interior", vec![
            layer("Finish 1", "ceramic", 0.01, false), layer("Substrate", "screed", 0.04, false), layer("Structure", "concrete", 0.15, true),
        ]),
        assembly("timber-floor", "floor", "Timber floor 120", "Interior", vec![
            layer("Finish 1", "hardwood", 0.02, false), layer("Structure", "softwood", 0.1, true),
        ]),
    ]
}

/// A family of placeable components: its category and the size a new one starts at.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub material_id: &'static str,
}

const fn fam(id: &'static str, name: &'static str, category: &'static str, width: f64, depth: f64, height: f64, material_id: &'static str) -> Family {
    Family { id, name, category, width, depth, height, material_id }
}

pub const FAMILIES: &[Family] = &[
    fam("table", "Dining table", "Furniture", 1.6, 0.9, 0.75, "hardwood"),
    fam("chair", "Chair", "Furniture", 0.45, 0.45, 0.9, "softwood"),
    fam("desk", "Desk", "Furniture", 1.4, 0.7, 0.75, "plywood"),
    fam("bed", "Bed, double", "Furniture", 1.5, 2.0, 0.55, "fabric"),
    fam("sofa", "Sofa, three seat", "Furniture", 2.1, 0.9, 0.8, "fabric"),
    fam("wardrobe", "Wardrobe", "Casework", 1.2, 0.6, 2.1, "plywood"),
    fam("counter", "Kitchen counter", "Casework", 2.0, 0.6, 0.9, "marble"),
    fam("wc", "Water closet", "Plumbing fixtures", 0.4, 0.7, 0.8, "ceramic"),
    fam("basin", "Wash basin", "Plumbing fixtures", 0.55, 0.45, 0.85, "ceramic"),
    fam("fridge", "Refrigerator", "Specialty equipment", 0.7, 0.7, 1.8, "steel"),
    // Services. For what hangs from a ceiling or sits on a wall, the height is where it is mounted.
    fam("diffuser", "Supply diffuser", "Air terminals", 0.6, 0.6, 2.7, "aluminium"),
    fam("ahu", "Air handling unit", "Mechanical equipment", 2.0, 1.0, 1.4, "steel"),
    fam("sprinkler", "Sprinkler head", "Sprinklers", 0.08, 0.08, 2.75, "steel"),
    fam("light", "Ceiling light", "Lighting fixtures", 0.6, 0.6, 2.7, "aluminium"),
    fam("panel", "Panelboard", "Electrical equipment", 0.6, 0.15, 1.8, "steel"),
    fam("socket", "Socket outlet", "Electrical fixtures", 0.09, 0.03, 0.35, "plaster"),
    fam("switch", "Light switch", "Lighting devices", 0.09, 0.03, 1.2, "plaster"),
    fam("valve", "Valve", "Pipe accessories", 0.25, 0.12, 2.5, "steel"),
    fam("pump", "Pump", "Mechanical equipment", 0.6, 0.4, 0.5, "steel"),
    fam("damper", "Damper", "Duct accessories", 0.4, 0.2, 2.5, "aluminium"),
    fam("fan", "Extract fan", "Mechanical equipment", 0.5, 0.5, 2.6, "steel"),
    // Site.
    fam("site-bench", "Bench", "Site", 1.8, 0.5, 0.45, "hardwood"),
    fam("lamp", "Lamp post", "Site", 0.15, 0.15, 4.0, "steel"),
    fam("bollard", "Bollard", "Site", 0.15, 0.15, 0.9, "steel"),
    fam("bikes", "Cycle stand", "Site", 0.8, 0.05, 0.8, "steel"),
    fam("tree", "Tree", "Planting", 3.0, 3.0, 5.0, "softwood"),
    fam("car", "Car", "Site", 1.8, 4.4, 1.5, "steel"),
    fam("parking", "Parking space", "Parking", 2.5, 5.0, 0.02, "screed"),
];

fn opening(id: &str, kind: &str, name: &str, width: f64, height: f64, sill: f64, leaves: u8, style: &str) -> OpeningType {
    OpeningType { id: id.into(), kind: kind.into(), name: name.into(), width, height, sill, leaves, style: style.into() }
}

/// The door and window types a new project starts with. The first of each
/// kind is what a new door or window is unless another is chosen.
pub fn default_opening_types() -> Vec<OpeningType> {
    vec![
        opening("door-900", "door", "Single flush 900 × 2100", 0.9, 2.1, 0.0, 1, "swing"),
        opening("door-800", "door", "Single flush 800 × 2100", 0.8, 2.1, 0.0, 1, "swing"),
        opening("door-750", "door", "Single flush 750 × 2000", 0.75, 2.0, 0.0, 1, "swing"),
        opening("door-double-1500", "door", "Double flush 1500 × 2100", 1.5, 2.1, 0.0, 2, "swing"),
        opening("door-double-1800", "door", "Double glass 1800 × 2400", 1.8, 2.4, 0.0, 2, "swing"),
        opening("door-sliding-1800", "door", "Sliding 1800 × 2100", 1.8, 2.1, 0.0, 2, "sliding"),
        // An opening with nothing in it.
        opening("door-opening-1000", "door", "Opening 1000 × 2100", 1.0, 2.1, 0.0, 1, "void"),
        opening("window-1200", "window", "Fixed 1200 × 1200", 1.2, 1.2, 0.9, 1, "fixed"),
        opening("window-600", "window", "Fixed 600 × 600", 0.6, 0.6, 1.5, 1, "fixed"),
        opening("window-casement-1200", "window", "Casement 1200 × 1500", 1.2, 1.5, 0.75, 2, "swing"),
        opening("window-sliding-1800", "window", "Sliding 1800 × 1200", 1.8, 1.2, 0.9, 2, "sliding"),
        opening("window-full-1500", "window", "Full height 1500 × 2400", 1.5, 2.4, 0.0, 1, "fixed"),
        opening("window-opening-1000", "window", "Wall opening 1000 × 1000", 1.0, 1.0, 1.0, 1, "void"),
    ]
}

pub fn family(id: &str) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| f.id == id)
}

/// Everything the interface lists from the library, as one JSON document.
pub fn library_json() -> String {
    serde_json::json!({
        "patterns": PATTERNS,
        "materialCategories": MATERIAL_CATEGORIES,
        "layerFunctions": LAYER_FUNCTIONS,
        "wallFunctions": WALL_FUNCTIONS,
        "structuralUsages": STRUCTURAL_USAGES,
        "locationLines": LOCATION_LINES,
        "families": FAMILIES,
    })
    .to_string()
}
