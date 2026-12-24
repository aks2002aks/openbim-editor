//! The project: plain data, metres throughout. Plan x runs right, y runs down
//! the screen. The field names are the ones the editor saves in `.bim.json`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Level {
    pub id: String,
    pub name: String,
    /// Height of the floor above ground.
    pub elevation: f64,
    /// Default wall height on this level.
    pub height: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wall {
    pub id: String,
    pub level_id: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    pub thickness: f64,
    pub height: f64,
    /// The id of a wall type in the project; walls without one are the first wall type.
    #[serde(default, rename = "type")]
    pub type_id: Option<String>,
    /// A material that overrides the type's, as when a wall is painted.
    #[serde(default)]
    pub material_id: Option<String>,
    /// Which face the drawn line is: 0 the centreline, 1 the exterior face, 2 the interior face.
    #[serde(default)]
    pub location: Option<u8>,
    /// Height of the wall's base above its level.
    #[serde(default)]
    pub base_offset: Option<f64>,
    #[serde(default)]
    pub structural: Option<String>,
}

impl Wall {
    pub fn length(&self) -> f64 {
        (self.bx - self.ax).hypot(self.by - self.ay)
    }
}

/// A door or window hosted in a wall.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opening {
    pub id: String,
    pub wall_id: String,
    /// "door" or "window".
    pub kind: String,
    /// Distance of its centre from the wall's start, along the wall.
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    /// Height of its bottom edge above the floor.
    pub sill: f64,
}

/// A floor, roof or ceiling, drawn as a boundary on a level.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slab {
    pub id: String,
    pub level_id: String,
    /// "floor", "roof" or "ceiling".
    pub kind: String,
    pub points: Vec<Point>,
    pub thickness: f64,
    /// Roofs only: slope in degrees; 0 is a flat roof.
    #[serde(default)]
    pub pitch: f64,
    /// Ceilings only: height of the underside above the level.
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default, rename = "type")]
    pub type_id: Option<String>,
    #[serde(default)]
    pub material_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub id: String,
    pub level_id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
}

/// A straight stair from its start up to its end, rising one level height.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stair {
    pub id: String,
    pub level_id: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    pub width: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub level_id: String,
    pub name: String,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Railing {
    pub id: String,
    pub level_id: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    pub height: f64,
}

/// A straight ramp from its foot up to its top, climbing `rise` metres.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ramp {
    pub id: String,
    pub level_id: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    pub width: f64,
    pub rise: f64,
}

/// A placed component: furniture, casework or a fixture, from a family.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub id: String,
    pub level_id: String,
    pub family: String,
    pub x: f64,
    pub y: f64,
    /// Degrees, clockwise as seen in plan.
    pub rotation: f64,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    #[serde(default)]
    pub material_id: Option<String>,
    #[serde(default)]
    pub mark: Option<String>,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Material {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    /// kg/m³
    #[serde(default)]
    pub density: f64,
    /// Per cubic metre.
    #[serde(default)]
    pub cost: f64,
}

/// One layer of a compound wall or floor, listed from the exterior (or top) inward.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    pub material_id: String,
    pub thickness: f64,
}

/// A wall or floor type: a named stack of layers.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssemblyType {
    pub id: String,
    /// "wall" or "floor".
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub function: String,
    pub layers: Vec<Layer>,
}

/// A project as the editor saves it. Lists a saved file leaves out are empty.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Project {
    pub name: String,
    pub levels: Vec<Level>,
    #[serde(default)]
    pub walls: Vec<Wall>,
    #[serde(default)]
    pub openings: Vec<Opening>,
    #[serde(default)]
    pub slabs: Vec<Slab>,
    #[serde(default)]
    pub columns: Vec<Column>,
    #[serde(default)]
    pub stairs: Vec<Stair>,
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub railings: Vec<Railing>,
    #[serde(default)]
    pub ramps: Vec<Ramp>,
    #[serde(default)]
    pub components: Vec<Component>,
    #[serde(default)]
    pub materials: Vec<Material>,
    #[serde(default)]
    pub types: Vec<AssemblyType>,
}

impl Project {
    pub fn level(&self, id: &str) -> Option<&Level> {
        self.levels.iter().find(|l| l.id == id)
    }

    pub fn material(&self, id: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }

    /// A wall's type, or the project's first wall type when it names none.
    pub fn wall_type(&self, wall: &Wall) -> Option<&AssemblyType> {
        let mut of_kind = self.types.iter().filter(|t| t.kind == "wall");
        match &wall.type_id {
            Some(id) => self.types.iter().find(|t| t.kind == "wall" && &t.id == id).or_else(|| of_kind.next()),
            None => of_kind.next(),
        }
    }
}
