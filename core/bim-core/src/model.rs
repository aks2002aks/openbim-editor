//! The project: plain data, metres throughout. Plan x runs right, y runs down
//! the screen. The field names are the ones the editor saves in `.bim.json`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }
    pub fn distance(self, other: Point) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// The kinds of element a project holds, as the editor names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Wall,
    Opening,
    Slab,
    Column,
    Stair,
    Room,
    Grid,
    Dimension,
    Text,
    Tag,
    Railing,
    Ramp,
    Component,
    Member,
    Footing,
    Extrusion,
    Section,
    Shaft,
    Detail,
    Topo,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Wall => "wall",
            Kind::Opening => "opening",
            Kind::Slab => "slab",
            Kind::Column => "column",
            Kind::Stair => "stair",
            Kind::Room => "room",
            Kind::Grid => "grid",
            Kind::Dimension => "dimension",
            Kind::Text => "text",
            Kind::Tag => "tag",
            Kind::Railing => "railing",
            Kind::Ramp => "ramp",
            Kind::Component => "component",
            Kind::Member => "member",
            Kind::Footing => "footing",
            Kind::Extrusion => "extrusion",
            Kind::Section => "section",
            Kind::Shaft => "shaft",
            Kind::Detail => "detail",
            Kind::Topo => "topo",
        }
    }
}

/// One element, by kind and id: what a selection or a tag points at.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct Sel {
    pub kind: Kind,
    pub id: String,
}

impl Sel {
    pub fn new(kind: Kind, id: impl Into<String>) -> Self {
        Sel { kind, id: id.into() }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Level {
    pub id: String,
    pub name: String,
    /// Height of the floor above ground.
    pub elevation: f64,
    /// Default wall height on this level.
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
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
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    /// A material that overrides the type's, as when a wall is painted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Which line of the wall the drawn line is: 0 the centreline, 1 the exterior face, 2 the interior face,
    /// 3 the middle of its core, 4 the core's exterior face, 5 the core's interior face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<u8>,
    /// Where its core lies, kept by the program from its type's layers: how far its two faces are from the
    /// wall's exterior face. None when the whole wall is core.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<[f64; 2]>,
    /// Height of the wall's base above its level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_offset: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structural: Option<String>,
    /// The level the wall's top is tied to. Without one its `height` is its own (unconnected).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_level: Option<String>,
    /// With `top_level`: how far above that level the top is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_offset: Option<f64>,
    /// Degrees from vertical: a slanted wall leans toward its interior side when positive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slant: Option<f64>,
    /// Its top follows the underside of the roof over it, instead of stopping level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach: Option<bool>,
    /// Which ends are kept from running on to close a corner with the wall they meet: "a", "b" or "both".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unjoined: Option<String>,
    /// A curved wall: how far the middle of its arc stands off the straight line between its ends, to its left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bulge: Option<f64>,
    /// A tapered wall: its thickness at the top, where that differs from its thickness at the base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taper: Option<f64>,
    /// An edited profile: the wall's top edge as points of (distance along the wall, height above its base).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<Vec<Point>>,
    /// Set on a curtain wall: glass in a grid of mullions instead of a solid body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curtain: Option<Curtain>,
}

/// A curtain wall's grid.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Curtain {
    /// Spacing of the vertical mullions along the wall.
    pub u: f64,
    /// Spacing of the horizontal mullions up the wall.
    pub v: f64,
    /// A mullion's width on the face of the wall.
    pub mullion: f64,
    /// Its panels are solid, not glass.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solid: bool,
}

impl Wall {
    /// Where grid lines fall over a span, both ends included.
    pub fn grid_lines(span: f64, spacing: f64) -> Vec<f64> {
        let n = if spacing > 0.05 { (span / spacing).round().max(1.0) as u32 } else { 1 };
        (0..=n).map(|i| span * f64::from(i) / f64::from(n)).collect()
    }
}

impl Wall {
    pub fn length(&self) -> f64 {
        (self.bx - self.ax).hypot(self.by - self.ay)
    }
    pub fn a(&self) -> Point {
        Point::new(self.ax, self.ay)
    }
    pub fn b(&self) -> Point {
        Point::new(self.bx, self.by)
    }
}

/// A door or window hosted in a wall.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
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
    /// The id of one of the library's door or window types.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    /// Doors: which jamb the hinge is on, seen from the side the door opens to. "left" unless "right".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge: Option<String>,
    /// Doors: opens to the wall's exterior side instead of its interior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flipped: Option<bool>,
}

/// A floor, roof or ceiling, drawn as a boundary on a level.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slab {
    pub id: String,
    pub level_id: String,
    /// "floor", "roof", "ceiling" or "pad" (a building pad on the site).
    pub kind: String,
    pub points: Vec<Point>,
    pub thickness: f64,
    /// A floor that carries load as part of the structure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structural: Option<bool>,
    /// Pitched roofs: the edges that are gable ends, each by the number of the boundary point it starts at.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gables: Vec<usize>,
    /// Roofs only: slope in degrees; 0 is a flat roof.
    #[serde(default)]
    pub pitch: f64,
    /// Ceilings only: height of the underside above the level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Roofs: how far the roof runs out past its boundary, in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overhang: Option<f64>,
    /// A roof by extrusion with `shape` "profile": its section across the shorter side, as points of
    /// (how far across, from 0 to 1; height above the eaves in metres), pushed along the longer side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<Vec<Point>>,
    /// A fascia board along the eaves, and a gutter outside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fascia: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gutter: Option<bool>,
    /// A flat board closing the underside of a pitched roof's overhang.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soffit: Option<bool>,
    /// Pitched roofs: "gable" for two slopes and open ends; "shed", "butterfly", "barrel" or "profile" for a
    /// section pushed along a rectangle; otherwise every edge slopes (hip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    /// Floors only: the id of a floor type in the project.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub id: String,
    pub level_id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    /// Degrees, clockwise as seen in plan.
    #[serde(default)]
    pub rotation: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

/// A straight stair from its start up to its end, rising one level height.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stair {
    pub id: String,
    pub level_id: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    pub width: f64,
    /// "landing" (straight, with a landing half way), "l" (a quarter turn) or "u" (a half turn); otherwise one straight flight.
    /// The line from a to b is the first flight; a turning stair's second flight follows from the landing at b.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    /// A stair sketched flight by flight: the corners it goes on to after b, each flight joined to the next
    /// by a landing. With this, `shape` and `turn` are not used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<Point>>,
    /// Which way an L or U stair turns: "left", otherwise right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<String>,
    /// Which of Revit's stairs it is: "precast" or "assembled"; otherwise cast in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The type of its railings, by `solids::RAILING_KINDS`; otherwise a glass panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub railing_type: Option<String>,
    /// The balusters of its railings, by `solids::BALUSTERS`; otherwise square bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baluster: Option<String>,
    /// Handrails on its flights: "left", "right" or "both".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub railings: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub level_id: String,
    pub name: String,
    pub points: Vec<Point>,
    /// Where it was placed, if it was found from the walls around a point: it is found again when they move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<Point>,
    /// What the room belongs to, for colour-fill plans.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub department: Option<String>,
    /// An area with a boundary of its own, not a room: gross, rentable and the like. It shows in Area plans only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<bool>,
}

/// A grid line, shown on every level.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Grid {
    pub id: String,
    pub label: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
}

/// What a dimension's point can be tied to: one end of a wall, of a grid line or of a beam, or a column's centre.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct EndRef {
    pub id: String,
    /// "a" for the start, "b" for the end; "c" for a column's centre.
    pub end: String,
}

/// A dimension between two points, its line drawn `offset` metres to one side.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dimension {
    pub id: String,
    pub level_id: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    pub offset: f64,
    /// What it measures: "linear-h" or "linear-v" (across or down the plan only), "radial" (a is the
    /// centre, b a point on the circle), "angular" (a is the corner, b the end of one arm, `sweep` the
    /// angle to the other) or "spot" (the height at a; b is where the label sits). Otherwise the straight
    /// distance from a to b.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The wall ends its two points are tied to, where they were drawn on them: the dimension follows the walls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a_ref: Option<EndRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b_ref: Option<EndRef>,
    /// Angular: the angle from the first arm to the second, in degrees, clockwise on the plan when positive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep: Option<f64>,
    /// A length this dimension holds: the walls its points are tied to are moved to keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<f64>,
}

impl Dimension {
    /// The two ends of the dimension's own line: its points moved `offset` to one side.
    pub fn line(&self) -> (Point, Point) {
        match self.kind.as_deref() {
            // Level, above the higher point on the plan (or below, with a negative offset).
            Some("linear-h") => {
                let y = self.ay.min(self.by) - self.offset;
                return (Point::new(self.ax, y), Point::new(self.bx, y));
            }
            Some("linear-v") => {
                let x = self.ax.min(self.bx) - self.offset;
                return (Point::new(x, self.ay), Point::new(x, self.by));
            }
            Some("radial") | Some("diameter") | Some("spot") | Some("coord") | Some("slope") | Some("angular") => return (Point::new(self.ax, self.ay), Point::new(self.bx, self.by)),
            _ => {}
        }
        let len = match (self.bx - self.ax).hypot(self.by - self.ay) {
            l if l > 0.0 => l,
            _ => 1.0,
        };
        let nx = (self.by - self.ay) / len * self.offset;
        let ny = -(self.bx - self.ax) / len * self.offset;
        (Point::new(self.ax + nx, self.ay + ny), Point::new(self.bx + nx, self.by + ny))
    }
}

/// A line of text in plan. `size` is the letter height in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextNote {
    pub id: String,
    pub level_id: String,
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub size: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    /// Where its leader's arrow points, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leader: Option<Point>,
    /// Its lettering: "serif" or "mono"; plain otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Model text: it lies on the floor in the 3D view too, at its real size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<bool>,
}

/// A label that names another element and points at it.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: String,
    pub level_id: String,
    pub target: Sel,
    pub x: f64,
    pub y: f64,
    /// What it reads: "type", "material", "area", or "param:" and a project parameter's id (a keynote,
    /// a mark or any value of your own); otherwise the element's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<String>,
    /// Its outline: "round" or "hex"; a box otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    /// Words before and after what it reads, as a tag of your own make: "FR " and " min".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suffix: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Railing {
    pub id: String,
    pub level_id: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    pub height: f64,
    /// Its type, by `solids::RAILING_KINDS`; otherwise a rectangular guardrail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// What its balusters are, by `solids::BALUSTERS`; otherwise square bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baluster: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

/// A straight ramp from its foot up to its top, climbing `rise` metres.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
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
    /// The length of a level landing half way up, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landing: Option<f64>,
    /// A second flight leaving a square landing at the head at right angles: its length, to the right of the
    /// way up when positive and to the left when negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

impl Ramp {
    /// The straight pieces it is made of, each from its foot to its head with its top as (distance along,
    /// height above the level): one for a straight ramp; for one that turns, the first flight with the
    /// landing at its head, then the second flight leaving the landing's side. Both slopes are alike.
    pub fn runs(&self) -> Vec<(Point, Point, Vec<(f64, f64)>)> {
        let (a, b) = (Point::new(self.ax, self.ay), Point::new(self.bx, self.by));
        let first = a.distance(b);
        let Some(turn) = self.turn.filter(|t| t.abs() > 0.3 && first > 0.01) else { return vec![(a, b, self.profile())] };
        let (ux, uy) = ((b.x - a.x) / first, (b.y - a.y) / first);
        // To the right of the way up, on a plan whose y runs down.
        let (nx, ny) = (-uy * turn.signum(), ux * turn.signum());
        let (w, second) = (self.width, turn.abs());
        let half = self.rise * first / (first + second);
        let head = Point::new(b.x + ux * w, b.y + uy * w);
        let from = Point::new(b.x + ux * w / 2.0 + nx * w / 2.0, b.y + uy * w / 2.0 + ny * w / 2.0);
        let to = Point::new(from.x + nx * second, from.y + ny * second);
        vec![(a, head, vec![(0.0, 0.0), (first, half), (first + w, half)]), (from, to, vec![(0.0, half), (second, self.rise)])]
    }

    /// Its top from foot to head, as (distance along, height): one slope, or two with a level landing between.
    pub fn profile(&self) -> Vec<(f64, f64)> {
        let length = (self.bx - self.ax).hypot(self.by - self.ay);
        match self.landing.filter(|l| *l > 0.05 && *l < length - 0.2) {
            Some(landing) => {
                let slope = (length - landing) / 2.0;
                vec![(0.0, 0.0), (slope, self.rise / 2.0), (slope + landing, self.rise / 2.0), (length, self.rise)]
            }
            None => vec![(0.0, 0.0), (length, self.rise)],
        }
    }
}

/// A placed component: furniture, casework or a fixture, from a family.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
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
    /// How high above the level its lowest point is, in metres. Without one it stands or hangs where its family does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// The material of its second part, where its family has one: the worktop and stone of a fitted kitchen piece.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_material_id: Option<String>,
    /// Only for families that can have a hob (k-fit-base, k-fit-wall, k-fit-island): how far the hob's middle is from the piece's left end as you face its front, in metres. None means no hob. On a wall unit it is the hidden extractor over the hob.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hob_at: Option<f64>,
    /// Only for families that can have a sink (k-fit-base, k-fit-island): how far the sink's middle is from the piece's left end as you face its front, in metres. None means no sink.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sink_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A long element with a cross-section: a beam, a duct or a pipe.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub level_id: String,
    /// "beam", "strip" (a wall foundation), "duct", "pipe", "tray" (cable tray) or "conduit".
    pub role: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
    /// Across it in plan. A pipe's diameter.
    pub width: f64,
    /// Top to bottom. A pipe's diameter.
    pub depth: f64,
    /// Height of its centre line above the level, at its start.
    pub offset: f64,
    /// How much higher its end is than its start: a sloped pipe.
    #[serde(default)]
    pub rise: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

/// Every role a member can have.
pub const MEMBER_ROLES: [&str; 7] = ["beam", "strip", "brace", "duct", "pipe", "tray", "conduit"];

/// Where runs of ducts, pipes or cable meet: an elbow, a tee or a cross.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fitting {
    /// One of the runs that meet here: what is selected when the fitting is picked.
    pub member_id: String,
    pub level_id: String,
    pub role: String,
    /// "elbow", "coupling" (two runs in line), "tee" or "cross".
    pub kind: String,
    pub x: f64,
    pub y: f64,
    /// Height of its middle above the level.
    pub offset: f64,
    /// The largest section that meets here.
    pub size: f64,
}

/// A pad footing: a block under the level, centred on a point.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Footing {
    pub id: String,
    pub level_id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub depth: f64,
    pub thickness: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

/// An in-place extrusion: a boundary pushed up from `start` to `end` above its level.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extrusion {
    pub id: String,
    pub level_id: String,
    pub points: Vec<Point>,
    pub start: f64,
    pub end: f64,
    /// A void marks space to keep clear; it is shown, not built.
    #[serde(default)]
    pub void: bool,
    /// A conceptual mass: the building's volume, to study and to make floors and walls from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass: Option<bool>,
    /// A blend: its top is its outline at this size beside the base (0.5 is half the size, about the middle),
    /// the sides running straight between the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taper: Option<f64>,
    /// Its work plane tilted: degrees its sketch is turned up from level, hinged on its outline's first edge,
    /// the rest of the outline rising. The solid is pushed square to that plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

impl Extrusion {
    /// Where a point of the solid is once its work plane is tilted: given as (plan x, height above the
    /// solid's foot, plan y), and returned the same way. Unchanged when the plane is level.
    pub fn tilt_point(&self, p: [f64; 3]) -> [f64; 3] {
        let Some(angle) = self.tilt.filter(|t| t.abs() > 1e-6 && self.points.len() >= 3) else { return p };
        let (a, b) = (self.points[0], self.points[1]);
        let len = a.distance(b);
        if len < 1e-6 {
            return p;
        }
        // Turned about the first edge, the way that lifts the middle of the outline.
        let k = [(b.x - a.x) / len, 0.0, (b.y - a.y) / len];
        let n = self.points.len() as f64;
        let middle = [self.points.iter().map(|q| q.x).sum::<f64>() / n - a.x, self.points.iter().map(|q| q.y).sum::<f64>() / n - a.y];
        let way = if k[2] * middle[0] - k[0] * middle[1] >= 0.0 { 1.0 } else { -1.0 };
        let (sin, cos) = (way * angle.clamp(-89.0, 89.0)).to_radians().sin_cos();
        let v = [p[0] - a.x, p[1], p[2] - a.y];
        let cross = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
        let along = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
        let turned = [0, 1, 2].map(|i| v[i] * cos + cross[i] * sin + k[i] * along * (1.0 - cos));
        [a.x + turned[0], turned[1], a.y + turned[2]]
    }

    /// Its outline at the top: the base's own, or for a blend the base made smaller or larger about its middle.
    pub fn top_points(&self) -> Vec<Point> {
        self.points_at(1.0)
    }

    /// Its outline part of the way up, from 0 at its base to 1 at its top: for a blend, the base made smaller
    /// or larger about its middle by as much as it has changed by that height.
    pub fn points_at(&self, up: f64) -> Vec<Point> {
        let Some(k) = self.taper.filter(|k| (k - 1.0).abs() > 1e-6 && !self.points.is_empty()).map(|k| 1.0 + (k.clamp(0.02, 5.0) - 1.0) * up.clamp(0.0, 1.0)) else { return self.points.clone() };
        let n = self.points.len() as f64;
        let (cx, cy) = (self.points.iter().map(|p| p.x).sum::<f64>() / n, self.points.iter().map(|p| p.y).sum::<f64>() / n);
        self.points.iter().map(|p| Point::new(cx + (p.x - cx) * k, cy + (p.y - cy) * k)).collect()
    }
}

/// A shaft: a boundary that cuts an opening through the floors, ceilings and flat roofs it passes.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shaft {
    pub id: String,
    pub level_id: String,
    pub points: Vec<Point>,
    /// Also cuts the levels above its own.
    #[serde(default)]
    pub through: bool,
}

/// A building services system: the ducts, pipes, cable runs and equipment that work together.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct System {
    pub id: String,
    pub name: String,
    /// "supply air", "return air", "exhaust air", "cold water", "hot water", "sanitary", "rainwater", "fire", "refrigerant",
    /// "power", "lighting" or "data".
    pub kind: String,
    /// What it is sized for: litres a second for air and water; volts for a circuit.
    #[serde(default)]
    pub design: f64,
}

/// A family the project made or loaded: a component built from boxes.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyDef {
    pub id: String,
    pub name: String,
    pub category: String,
    /// The size a new one starts at, and the size its boxes are given for.
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub material_id: String,
    /// Its boxes: each one's centre (x across, y up from the floor, z front to back) and size.
    #[serde(default)]
    pub parts: Vec<crate::geometry::Part>,
    /// Its parameters: named lengths in millimetres that its formulas use, each with the value it starts at.
    /// A placed component can be given its own values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<FamilyParam>,
    /// Formulas that set a box's place or size from the parameters and the component's width, depth and height.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<FamilyRule>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct FamilyParam {
    pub name: String,
    pub value: f64,
}

/// One formula of a family: which box (counted from 0), which of its numbers ("x", "y", "z", "sx", "sy" or
/// "sz"), and the sum that gives it in millimetres.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct FamilyRule {
    pub part: usize,
    pub field: String,
    pub formula: String,
}

impl FamilyDef {
    /// Its boxes for a component of a size, in metres: stretched with the component, then set by the
    /// formulas, with the component's own values for the parameters where it has them. Err says which
    /// formula does not work.
    pub fn built(&self, width: f64, depth: f64, height: f64, own: &dyn Fn(&str) -> Option<f64>) -> Result<Vec<crate::geometry::Part>, String> {
        let (kx, ky, kz) = (width / self.width.max(1e-6), height / self.height.max(1e-6), depth / self.depth.max(1e-6));
        let mut parts: Vec<crate::geometry::Part> = self.parts.iter().map(|q| crate::geometry::Part { x: q.x * kx, y: q.y * ky, z: q.z * kz, sx: q.sx * kx, sy: q.sy * ky, sz: q.sz * kz }).collect();
        let value = |name: &str| match name {
            "width" => Some(width * 1000.0),
            "depth" => Some(depth * 1000.0),
            "height" => Some(height * 1000.0),
            _ => own(name).or_else(|| self.params.iter().find(|p| p.name == name).map(|p| p.value)),
        };
        for rule in &self.rules {
            let Some(part) = parts.get_mut(rule.part) else { return Err(format!("A formula is for box {}, which the family does not have.", rule.part + 1)) };
            let metres = crate::expr::eval(&rule.formula, &value)? / 1000.0;
            let size = matches!(rule.field.as_str(), "sx" | "sy" | "sz");
            if size && metres < 0.001 {
                return Err(format!("\"{}\" gives box {} a size of nothing or less.", rule.formula, rule.part + 1));
            }
            match rule.field.as_str() {
                "x" => part.x = metres,
                "y" => part.y = metres,
                "z" => part.z = metres,
                "sx" => part.sx = metres,
                "sy" => part.sy = metres,
                "sz" => part.sz = metres,
                other => return Err(format!("\"{other}\" is not one of a box's numbers.")),
            }
        }
        Ok(parts)
    }
}

/// A column the project adds to a schedule: its heading, and the sum that gives each row's value from the
/// row's other columns.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct OwnColumn {
    pub name: String,
    pub formula: String,
}

/// A parameter the project adds to its elements, such as a fire rating or a supplier.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Parameter {
    pub id: String,
    pub name: String,
    /// The kind of element it applies to ("wall", "opening", "room" and so on), or "all".
    pub category: String,
    /// "text", "number" or "yesno".
    pub kind: String,
    /// An id of its own that stays the same in every project it is shared with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
}

/// Something to sort out, noted against the model.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Issue {
    pub id: String,
    pub title: String,
    /// "open", "in progress" or "closed".
    pub status: String,
    #[serde(default)]
    pub note: String,
    /// The ids of the elements it is about.
    #[serde(default)]
    pub elements: Vec<String>,
    #[serde(default)]
    pub created: String,
}

/// A view placed on a sheet.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct SheetView {
    /// "plan" (of a level), "callout" (a callout's area, enlarged), "schedule" or "legend".
    pub kind: String,
    /// The level's id, the callout's id, the schedule's name, or for "view3d" the view ("3d", "south", a section).
    /// Empty for a legend.
    #[serde(default)]
    pub target: String,
    /// Where it sits on the sheet, if it is placed by hand: left, top, width and height as fractions of the drawing area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<[f64; 4]>,
}

/// A sheet of drawings: views laid out over a title block.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Sheet {
    pub id: String,
    /// Its number in the set, such as "A-101".
    pub number: String,
    pub name: String,
    /// "A4", "A3", "A2" or "A1".
    pub size: String,
    #[serde(default)]
    pub views: Vec<SheetView>,
}

/// An issue of the drawings, listed on every sheet.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Revision {
    pub id: String,
    pub number: String,
    pub date: String,
    pub description: String,
}

/// A toposurface: the ground, as points with a height each, joined into triangles.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Topo {
    pub id: String,
    pub level_id: String,
    pub points: Vec<Point>,
    /// The height of each point above the level, in the order of `points`.
    pub heights: Vec<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

/// Drafting on a plan that is not part of the building: a detail line, a
/// filled or masking region, or a revision cloud.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub id: String,
    pub level_id: String,
    /// "line" (an open run of segments), "region" (filled), "mask" (blanks out what is under it), "cloud", "property" (a property line) or "subregion" (an area of the ground with its own surface, such as a road).
    pub shape: String,
    pub points: Vec<Point>,
    /// Lines: "solid", "dashed" or "centre".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Regions: "hatch", "cross" or "solid".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// Callouts: the name of the view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A door or window type: its size and how it opens.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct OpeningType {
    pub id: String,
    /// "door" or "window".
    pub kind: String,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    /// One leaf or two.
    pub leaves: u8,
    /// "swing", "sliding" or "fixed".
    pub style: String,
    /// The family it is of, by its name in `openings`: how its leaves, panels and glass look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
}

/// A section line: the model is cut along it and seen from one side. On every level.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Section {
    pub id: String,
    pub name: String,
    pub ax: f64,
    pub ay: f64,
    pub bx: f64,
    pub by: f64,
}

fn solid() -> String {
    "solid".into()
}
fn none() -> String {
    "none".into()
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub model: String,
    /// Per cubic metre.
    #[serde(default)]
    pub cost: f64,
    #[serde(default)]
    pub url: String,
    /// Shading colour, as 0xRRGGBB.
    pub color: u32,
    /// 0 is opaque, 100 is invisible.
    #[serde(default)]
    pub transparency: f64,
    #[serde(default = "none")]
    pub surface_pattern: String,
    #[serde(default = "solid")]
    pub cut_pattern: String,
    /// kg/m³
    #[serde(default)]
    pub density: f64,
    /// W/(m·K)
    #[serde(default)]
    pub conductivity: f64,
    /// Appearance in the realistic style: how rough its surface is (0 mirror-smooth to 1 matt) and how metallic (0 to 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roughness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metalness: Option<f64>,
    /// A picture of its surface for the realistic style, as a data URL; a metre of the picture covers a metre of surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
}

/// One layer of a compound wall or floor, listed from the exterior (or top) inward.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    #[serde(default)]
    pub function: String,
    pub material_id: String,
    pub thickness: f64,
    /// Inside the core boundary: the structural part of the assembly.
    #[serde(default)]
    pub core: bool,
}

/// A wall or floor type: a named stack of layers.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct AssemblyType {
    pub id: String,
    /// "wall" or "floor".
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub function: String,
    pub layers: Vec<Layer>,
}

impl AssemblyType {
    pub fn thickness(&self) -> f64 {
        self.layers.iter().map(|l| l.thickness).sum()
    }
}

/// A stage of the project's life: existing work, new construction, and so on, in order.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Phase {
    pub id: String,
    pub name: String,
    /// A design option's set: the options of one set are alternatives to each other, and one of each set shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
}

/// When an element is built and, if ever, taken down. Absent means the first phase and never.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Phasing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demolished: Option<String>,
}

pub fn default_phases() -> Vec<Phase> {
    vec![
        Phase { id: "existing".into(), name: "Existing".into(), set: None },
        Phase { id: "new".into(), name: "New construction".into(), set: None },
    ]
}

fn one() -> u32 {
    1
}

/// A drafting symbol of the project's own: lines to draw between a symbol's foot and its tip.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct OwnSymbol {
    pub id: String,
    pub name: String,
    /// Four numbers a line (x1, y1, x2, y2), in a frame where the symbol runs from 0 to 1 along x.
    pub lines: Vec<f64>,
}

/// A plan view kept under a name: a level seen as a kind of plan, with what it shows.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    pub id: String,
    pub name: String,
    pub level_id: String,
    /// "floor", "ceiling", "structural", "area", "services" or "drafting" (a view of its own drafting only).
    pub kind: String,
    /// "coarse", "medium" or "fine".
    #[serde(default)]
    pub detail: String,
    /// The height the plan is cut at, above the level.
    #[serde(default)]
    pub cut_height: f64,
    /// What rooms are coloured by: "", "name", "department" or "area".
    #[serde(default)]
    pub colour_fill: String,
    /// The categories left out of it.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// The drawing scale it is shown at on screen, as the 100 of 1:100; none if it was not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
}

/// A model group: elements that are picked and moved as one.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// The ids of its elements.
    pub members: Vec<String>,
}

/// An annotation drawn on an elevation or a section view, in that view's own plane.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ViewMark {
    pub id: String,
    /// The view it is on: "south", "north", "east", "west", or "section:" and a section's id.
    pub view: String,
    /// "text", "dim" (a dimension between two points) or "spot" (a height above the project's zero).
    pub kind: String,
    /// Across the view, in metres, and the height.
    pub ax: f64,
    pub ay: f64,
    /// A dimension's second point.
    #[serde(default)]
    pub bx: f64,
    #[serde(default)]
    pub by: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// What its first point is tied to, so that it follows the model: an element, and where in the element's
    /// outline on this view the point is (0 to 1 across, 0 to 1 up).
    #[serde(default, rename = "tieA", skip_serializing_if = "Option::is_none")]
    pub tie_a: Option<MarkTie>,
    /// The same for a dimension's second point.
    #[serde(default, rename = "tieB", skip_serializing_if = "Option::is_none")]
    pub tie_b: Option<MarkTie>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct MarkTie {
    pub id: String,
    pub u: f64,
    pub v: f64,
}

/// A project as the editor saves it. Lists a saved file leaves out are empty.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Project {
    #[serde(default = "one")]
    pub version: u32,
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
    pub grids: Vec<Grid>,
    #[serde(default)]
    pub dimensions: Vec<Dimension>,
    #[serde(default)]
    pub texts: Vec<TextNote>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    #[serde(default)]
    pub railings: Vec<Railing>,
    #[serde(default)]
    pub ramps: Vec<Ramp>,
    #[serde(default)]
    pub components: Vec<Component>,
    #[serde(default)]
    pub members: Vec<Member>,
    #[serde(default)]
    pub footings: Vec<Footing>,
    #[serde(default)]
    pub extrusions: Vec<Extrusion>,
    #[serde(default)]
    pub sections: Vec<Section>,
    #[serde(default)]
    pub shafts: Vec<Shaft>,
    #[serde(default)]
    pub details: Vec<Detail>,
    #[serde(default)]
    pub topos: Vec<Topo>,
    /// Design options: alternatives for part of the design. An element in none of them is in every one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Phase>,
    /// The design option each element belongs to, by element id.
    #[serde(default, rename = "optionOf", skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub option_of: std::collections::BTreeMap<String, String>,
    /// What the sheets' title block says beyond the project's name: client, address, job number, who drew and checked.
    #[serde(default, rename = "titleBlock", skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub title_block: std::collections::BTreeMap<String, String>,
    /// Drafting symbols and detail components of the project's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<OwnSymbol>,
    /// Plan views kept under a name.
    #[serde(default, rename = "planViews", skip_serializing_if = "Vec::is_empty")]
    pub plan_views: Vec<PlanView>,
    /// Model groups: elements picked and moved as one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// Walls kept on a grid line, by wall id: the wall is moved to lie along it whenever either moves.
    #[serde(default, rename = "alignedTo", skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub aligned_to: std::collections::BTreeMap<String, String>,
    /// Columns of the project's own in its schedules, by the schedule's name: each a heading and a formula
    /// over the schedule's other columns.
    #[serde(default, rename = "scheduleColumns", skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub schedule_columns: std::collections::BTreeMap<String, Vec<OwnColumn>>,
    /// The keynote table: each key with what it says.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub keynotes: std::collections::BTreeMap<String, String>,
    /// Sets of walls kept equally spaced: the first and last stay, those between are spread evenly.
    #[serde(default, rename = "equalSpacing", skip_serializing_if = "Vec::is_empty")]
    pub equal_spacing: Vec<Vec<String>>,
    /// Worksets: named parts of the model that people check out to work on. An element in none is in the shared part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worksets: Vec<Phase>,
    /// The workset each element belongs to, by element id.
    #[serde(default, rename = "worksetOf", skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub workset_of: std::collections::BTreeMap<String, String>,
    /// The project's own parameters, and their values by element id and parameter id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<Parameter>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub values: std::collections::BTreeMap<String, std::collections::BTreeMap<String, serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<Issue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<System>,
    /// Engineering data by element id: "system" (a system's id), "load" (kN/m on a beam, kN on a column),
    /// "watts" (an electrical load) and "rebar" (bars, their diameter and the spacing of the links).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub data: std::collections::BTreeMap<String, std::collections::BTreeMap<String, serde_json::Value>>,
    /// The project's own component families, beside the built-in ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub families: Vec<FamilyDef>,
    #[serde(default)]
    pub sheets: Vec<Sheet>,
    #[serde(default)]
    pub revisions: Vec<Revision>,
    /// Annotations on elevations and sections.
    #[serde(default, rename = "viewMarks", skip_serializing_if = "Vec::is_empty")]
    pub view_marks: Vec<ViewMark>,
    /// General notes, for a note block on sheets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The ids of elements pinned in place: they are not dragged, turned, mirrored or deleted until unpinned.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pinned: Vec<String>,
    /// The project's own door and window types, seeded from the library.
    #[serde(default = "crate::library::default_opening_types", rename = "openingTypes")]
    pub opening_types: Vec<OpeningType>,
    /// The project's phases, earliest first.
    #[serde(default = "default_phases")]
    pub phases: Vec<Phase>,
    /// Phasing by element id, for the elements that are not simply "first phase, never demolished".
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub phasing: std::collections::BTreeMap<String, Phasing>,
    /// The project's own materials and wall and floor types, seeded from the library.
    #[serde(default)]
    pub materials: Vec<Material>,
    #[serde(default)]
    pub types: Vec<AssemblyType>,
}

/// What every kind of element can do, so that commands work on any of them.
pub trait Element: Clone + Serialize + DeserializeOwned {
    fn id(&self) -> &str;
    fn set_id(&mut self, id: String);
    /// The level it is on. None for elements that are not on one of their own.
    fn level(&self) -> Option<&str>;
    fn set_level(&mut self, _level: &str) {}
    /// Move every point of it by a plan transform. `quarter_turn` says the transform turns things by 90°.
    fn transform(&mut self, _f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {}
    /// The middle of it, where it can say so on its own.
    fn anchor(&self) -> Option<Point> {
        None
    }
    /// Give it a material (or take its own away). False if its kind takes none.
    fn set_material(&mut self, _material: Option<String>) -> bool {
        false
    }
}

fn middle(points: &[Point]) -> Option<Point> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    Some(Point::new(points.iter().map(|p| p.x).sum::<f64>() / n, points.iter().map(|p| p.y).sum::<f64>() / n))
}

/// The parts of `Element` every kind shares, for a struct with `id` and `level_id`.
macro_rules! on_level {
    () => {
        fn id(&self) -> &str {
            &self.id
        }
        fn set_id(&mut self, id: String) {
            self.id = id;
        }
        fn level(&self) -> Option<&str> {
            Some(&self.level_id)
        }
        fn set_level(&mut self, level: &str) {
            self.level_id = level.to_string();
        }
    };
}

/// `transform` and `anchor` for a struct with two ends (`ax`, `ay`, `bx`, `by`).
macro_rules! two_ends {
    () => {
        fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
            let (a, b) = (f(Point::new(self.ax, self.ay)), f(Point::new(self.bx, self.by)));
            (self.ax, self.ay, self.bx, self.by) = (a.x, a.y, b.x, b.y);
        }
        fn anchor(&self) -> Option<Point> {
            Some(Point::new((self.ax + self.bx) / 2.0, (self.ay + self.by) / 2.0))
        }
    };
}

macro_rules! paintable {
    () => {
        fn set_material(&mut self, material: Option<String>) -> bool {
            self.material_id = material;
            true
        }
    };
}

impl Element for Wall {
    on_level!();
    two_ends!();
    paintable!();
}
impl Element for Stair {
    on_level!();
    two_ends!();
    paintable!();
}
impl Element for Railing {
    on_level!();
    two_ends!();
    paintable!();
}
impl Element for Ramp {
    on_level!();
    two_ends!();
    paintable!();
}
impl Element for Dimension {
    on_level!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        let (a, b) = (f(Point::new(self.ax, self.ay)), f(Point::new(self.bx, self.by)));
        (self.ax, self.ay, self.bx, self.by) = (a.x, a.y, b.x, b.y);
        // Moved by hand, it no longer follows the walls it was drawn on.
        (self.a_ref, self.b_ref) = (None, None);
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point::new((self.ax + self.bx) / 2.0, (self.ay + self.by) / 2.0))
    }
}
impl Element for Member {
    on_level!();
    two_ends!();
    paintable!();
}
impl Element for Footing {
    on_level!();
    paintable!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, quarter_turn: bool) {
        let p = f(Point::new(self.x, self.y));
        (self.x, self.y) = (p.x, p.y);
        if quarter_turn {
            std::mem::swap(&mut self.width, &mut self.depth);
        }
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point::new(self.x, self.y))
    }
}
impl Element for Extrusion {
    on_level!();
    paintable!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        self.points.iter_mut().for_each(|p| *p = f(*p));
    }
    fn anchor(&self) -> Option<Point> {
        middle(&self.points)
    }
}
impl Element for Shaft {
    on_level!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        self.points.iter_mut().for_each(|p| *p = f(*p));
    }
    fn anchor(&self) -> Option<Point> {
        middle(&self.points)
    }
}
impl Detail {
    /// Whether it is an open run of lines, not a closed boundary.
    pub fn open(&self) -> bool {
        matches!(self.shape.as_str(), "line" | "separator" | "model" | "refplane" | "north" | "insulation" | "symbol")
    }
}
impl Element for Detail {
    on_level!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        self.points.iter_mut().for_each(|p| *p = f(*p));
    }
    fn anchor(&self) -> Option<Point> {
        middle(&self.points)
    }
}
impl Element for Topo {
    on_level!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        self.points.iter_mut().for_each(|p| *p = f(*p));
    }
    fn anchor(&self) -> Option<Point> {
        middle(&self.points)
    }
}
impl Element for Section {
    fn id(&self) -> &str {
        &self.id
    }
    fn set_id(&mut self, id: String) {
        self.id = id;
    }
    fn level(&self) -> Option<&str> {
        None
    }
    two_ends!();
}
impl Element for Grid {
    fn id(&self) -> &str {
        &self.id
    }
    fn set_id(&mut self, id: String) {
        self.id = id;
    }
    fn level(&self) -> Option<&str> {
        None
    }
    two_ends!();
}
impl Element for Opening {
    fn id(&self) -> &str {
        &self.id
    }
    fn set_id(&mut self, id: String) {
        self.id = id;
    }
    /// A door or window is on its wall's level; ask the project.
    fn level(&self) -> Option<&str> {
        None
    }
}
impl Element for Slab {
    on_level!();
    paintable!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        self.points.iter_mut().for_each(|p| *p = f(*p));
    }
    fn anchor(&self) -> Option<Point> {
        middle(&self.points)
    }
}
impl Element for Room {
    on_level!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        self.points.iter_mut().for_each(|p| *p = f(*p));
    }
    fn anchor(&self) -> Option<Point> {
        middle(&self.points)
    }
}
impl Element for Column {
    on_level!();
    paintable!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, quarter_turn: bool) {
        let p = f(Point::new(self.x, self.y));
        (self.x, self.y) = (p.x, p.y);
        if quarter_turn {
            std::mem::swap(&mut self.width, &mut self.depth);
        }
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point::new(self.x, self.y))
    }
}
impl Element for Component {
    on_level!();
    paintable!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, quarter_turn: bool) {
        let p = f(Point::new(self.x, self.y));
        (self.x, self.y) = (p.x, p.y);
        if quarter_turn {
            self.rotation = (self.rotation + 90.0) % 360.0;
        }
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point::new(self.x, self.y))
    }
}
impl Element for TextNote {
    on_level!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        let p = f(Point::new(self.x, self.y));
        (self.x, self.y) = (p.x, p.y);
        self.leader = self.leader.map(f);
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point::new(self.x, self.y))
    }
}
impl Element for Tag {
    on_level!();
    fn transform(&mut self, f: &dyn Fn(Point) -> Point, _quarter_turn: bool) {
        let p = f(Point::new(self.x, self.y));
        (self.x, self.y) = (p.x, p.y);
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point::new(self.x, self.y))
    }
}

/// A list of elements of one kind, whatever the kind: what commands that take
/// "the selected elements" work through.
pub trait ElementList {
    fn has(&self, id: &str) -> bool;
    fn remove(&mut self, id: &str) -> bool;
    /// The element as JSON.
    fn json(&self, id: &str) -> Option<String>;
    /// Replace an element with the one in `json`. Its id cannot change.
    fn put(&mut self, id: &str, json: &str) -> Result<(), String>;
    /// Add the element in `json` under a new id, moved to `level` if one is given.
    fn push(&mut self, json: &str, new_id: String, level: Option<&str>) -> Result<(), String>;
    fn transform(&mut self, id: &str, f: &dyn Fn(Point) -> Point, quarter_turn: bool);
    fn anchor(&self, id: &str) -> Option<Point>;
    fn level(&self, id: &str) -> Option<String>;
    fn set_material(&mut self, id: &str, material: Option<String>) -> bool;
    /// Ids on a level, in order; all of them when `level` is None.
    fn ids(&self, level: Option<&str>) -> Vec<String>;
}

impl<T: Element> ElementList for Vec<T> {
    fn has(&self, id: &str) -> bool {
        self.iter().any(|x| x.id() == id)
    }
    fn remove(&mut self, id: &str) -> bool {
        let before = self.len();
        self.retain(|x| x.id() != id);
        self.len() != before
    }
    fn json(&self, id: &str) -> Option<String> {
        crate::quick::find_by(self, id, |x| x.id()).and_then(|x| serde_json::to_string(x).ok())
    }
    fn put(&mut self, id: &str, json: &str) -> Result<(), String> {
        let slot = self.iter_mut().find(|x| x.id() == id).ok_or("That element is no longer in the project.")?;
        let mut next: T = serde_json::from_str(json).map_err(|e| format!("That change is not valid: {e}"))?;
        next.set_id(id.to_string());
        *slot = next;
        Ok(())
    }
    fn push(&mut self, json: &str, new_id: String, level: Option<&str>) -> Result<(), String> {
        let mut item: T = serde_json::from_str(json).map_err(|e| format!("That element is not valid: {e}"))?;
        item.set_id(new_id);
        if let Some(level) = level {
            item.set_level(level);
        }
        self.push(item);
        Ok(())
    }
    fn transform(&mut self, id: &str, f: &dyn Fn(Point) -> Point, quarter_turn: bool) {
        if let Some(x) = self.iter_mut().find(|x| x.id() == id) {
            x.transform(f, quarter_turn);
        }
    }
    fn anchor(&self, id: &str) -> Option<Point> {
        crate::quick::find_by(self, id, |x| x.id()).and_then(Element::anchor)
    }
    fn level(&self, id: &str) -> Option<String> {
        crate::quick::find_by(self, id, |x| x.id()).and_then(|x| x.level().map(str::to_string))
    }
    fn set_material(&mut self, id: &str, material: Option<String>) -> bool {
        self.iter_mut().find(|x| x.id() == id).is_some_and(|x| x.set_material(material))
    }
    fn ids(&self, level: Option<&str>) -> Vec<String> {
        self.iter().filter(|x| level.is_none() || x.level() == level).map(|x| x.id().to_string()).collect()
    }
}

impl Project {
    pub fn list(&self, kind: Kind) -> &dyn ElementList {
        match kind {
            Kind::Wall => &self.walls,
            Kind::Opening => &self.openings,
            Kind::Slab => &self.slabs,
            Kind::Column => &self.columns,
            Kind::Stair => &self.stairs,
            Kind::Room => &self.rooms,
            Kind::Grid => &self.grids,
            Kind::Dimension => &self.dimensions,
            Kind::Text => &self.texts,
            Kind::Tag => &self.tags,
            Kind::Railing => &self.railings,
            Kind::Ramp => &self.ramps,
            Kind::Component => &self.components,
            Kind::Member => &self.members,
            Kind::Footing => &self.footings,
            Kind::Extrusion => &self.extrusions,
            Kind::Section => &self.sections,
            Kind::Shaft => &self.shafts,
            Kind::Detail => &self.details,
            Kind::Topo => &self.topos,
        }
    }

    pub fn list_mut(&mut self, kind: Kind) -> &mut dyn ElementList {
        match kind {
            Kind::Wall => &mut self.walls,
            Kind::Opening => &mut self.openings,
            Kind::Slab => &mut self.slabs,
            Kind::Column => &mut self.columns,
            Kind::Stair => &mut self.stairs,
            Kind::Room => &mut self.rooms,
            Kind::Grid => &mut self.grids,
            Kind::Dimension => &mut self.dimensions,
            Kind::Text => &mut self.texts,
            Kind::Tag => &mut self.tags,
            Kind::Railing => &mut self.railings,
            Kind::Ramp => &mut self.ramps,
            Kind::Component => &mut self.components,
            Kind::Member => &mut self.members,
            Kind::Footing => &mut self.footings,
            Kind::Extrusion => &mut self.extrusions,
            Kind::Section => &mut self.sections,
            Kind::Shaft => &mut self.shafts,
            Kind::Detail => &mut self.details,
            Kind::Topo => &mut self.topos,
        }
    }

    pub fn has(&self, sel: &Sel) -> bool {
        self.list(sel.kind).has(&sel.id)
    }

    pub fn level(&self, id: &str) -> Option<&Level> {
        self.levels.iter().find(|l| l.id == id)
    }

    pub fn wall(&self, id: &str) -> Option<&Wall> {
        crate::quick::find(&self.walls, id)
    }

    pub fn material(&self, id: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }

    /// A wall or floor type by id, or the project's first of that kind.
    pub fn assembly(&self, kind: &str, id: Option<&str>) -> Option<&AssemblyType> {
        let mut of_kind = self.types.iter().filter(|t| t.kind == kind);
        id.and_then(|id| self.types.iter().find(|t| t.kind == kind && t.id == id)).or_else(|| of_kind.next())
    }

    /// A component family by id: one of the project's own, or a built-in one.
    pub fn family_info(&self, id: &str) -> Option<FamilyDef> {
        self.families.iter().find(|f| f.id == id).cloned().or_else(|| {
            crate::library::family(id).map(|f| FamilyDef {
                id: f.id.into(), name: f.name.into(), category: f.category.into(), width: f.width, depth: f.depth, height: f.height,
                material_id: f.material_id.into(), parts: vec![], params: vec![], rules: vec![],
            })
        })
    }

    /// The pieces a component is built from. One of the project's own families is stretched from its family's size to the component's.
    pub fn component_pieces(&self, c: &Component) -> Vec<crate::solids::Solid> {
        use crate::solids::{Form, Look, Solid};
        let forms = match self.families.iter().find(|f| f.id == c.family && !f.parts.is_empty()) {
            Some(_) => self.component_parts(c).into_iter().map(|p| (Form::Box([p.x - p.sx / 2.0, p.x + p.sx / 2.0, p.y - p.sy / 2.0, p.y + p.sy / 2.0, p.z - p.sz / 2.0, p.z + p.sz / 2.0]), Look::Own)).collect(),
            None => crate::families::fitted_parts(&c.family, c.width, c.depth, c.height, c.hob_at, c.sink_at),
        };
        let base = c.mount_height.filter(|m| m.is_finite()).map_or(0.0, |m| m - forms.iter().map(|(form, _)| form.low()).fold(f64::MAX, f64::min).min(1e6));
        forms.into_iter().map(|(form, look)| Solid { origin: Point::new(c.x, c.y), angle: c.rotation.to_radians(), slope: 0.0, base, form, look }).collect()
    }

    /// Whether a component is a cupboard, or a panel over one, hung above the height a plan is cut at.
    pub fn hung_cupboard(&self, c: &Component) -> bool {
        const CUT: f64 = 1.2;
        self.family_info(&c.family).is_some_and(|f| f.category == "Casework")
            && c.mount_height.unwrap_or_else(|| self.component_pieces(c).iter().map(|s| s.form.low()).fold(f64::MAX, f64::min)) > CUT
    }

    /// The boxes a component is built from. One of the project's own families is stretched from its family's size to the component's.
    pub fn component_parts(&self, c: &Component) -> Vec<crate::geometry::Part> {
        match self.families.iter().find(|f| f.id == c.family && !f.parts.is_empty()) {
            Some(f) => {
                // The component's own values for the family's parameters, where it has been given any.
                let own = |name: &str| self.data.get(&c.id).and_then(|d| d.get("params")).and_then(|v| v.get(name)).and_then(|v| v.as_f64());
                // A value that breaks a formula leaves the family as it is drawn, stretched to the size.
                f.built(c.width, c.depth, c.height, &own).or_else(|_| FamilyDef { rules: vec![], ..f.clone() }.built(c.width, c.depth, c.height, &own)).unwrap_or_default()
            }
            None => crate::geometry::component_parts(&c.family, c.width, c.depth, c.height),
        }
    }

    /// A component from above, in its own axes: the outline of each of its larger pieces, the lowest first.
    pub fn component_outlines(&self, c: &Component) -> Vec<Vec<[f64; 2]>> {
        if self.families.iter().any(|f| f.id == c.family && !f.parts.is_empty()) {
            return crate::families::from_above(self.component_pieces(c).into_iter().map(|s| (s.form, s.look)).collect(), c.width, c.depth);
        }
        crate::families::outlines(&c.family, c.width, c.depth, c.height, c.hob_at, c.sink_at)
    }

    /// The wall end at a point on a level, if there is one: what a dimension drawn from there is tied to.
    pub fn wall_end_at(&self, level: &str, p: Point) -> Option<EndRef> {
        let tie = |id: &str, end: &str| Some(EndRef { id: id.to_string(), end: end.into() });
        let ends = |id: &str, a: Point, b: Point| if a.distance(p) < 1e-3 { tie(id, "a") } else if b.distance(p) < 1e-3 { tie(id, "b") } else { None };
        // A wall end first; then a column's centre, a beam's end, or the end of a grid line (which is on every level).
        self.walls
            .iter()
            .filter(|w| w.level_id == level)
            .find_map(|w| ends(&w.id, w.a(), w.b()))
            .or_else(|| self.columns.iter().filter(|c| c.level_id == level).find(|c| Point::new(c.x, c.y).distance(p) < 0.05).and_then(|c| tie(&c.id, "c")))
            .or_else(|| self.members.iter().filter(|m| m.level_id == level).find_map(|m| ends(&m.id, Point::new(m.ax, m.ay), Point::new(m.bx, m.by))))
            .or_else(|| self.grids.iter().find_map(|g| ends(&g.id, Point::new(g.ax, g.ay), Point::new(g.bx, g.by))))
    }

    /// A dimension as it stands now: its tied points moved to where their wall ends are.
    pub fn dimension_now(&self, d: &Dimension) -> Dimension {
        let at = |r: &Option<EndRef>| {
            let r = r.as_ref()?;
            let pick = |a: Point, b: Point| if r.end == "a" { a } else { b };
            if let Some(w) = self.wall(&r.id) {
                return Some(pick(w.a(), w.b()));
            }
            if let Some(c) = crate::quick::find(&self.columns, &r.id) {
                return Some(Point::new(c.x, c.y));
            }
            if let Some(m) = crate::quick::find(&self.members, &r.id) {
                return Some(pick(Point::new(m.ax, m.ay), Point::new(m.bx, m.by)));
            }
            self.grids.iter().find(|g| g.id == r.id).map(|g| pick(Point::new(g.ax, g.ay), Point::new(g.bx, g.by)))
        };
        let mut now = d.clone();
        if let Some(p) = at(&d.a_ref) {
            (now.ax, now.ay) = (p.x, p.y);
        }
        if let Some(p) = at(&d.b_ref) {
            (now.bx, now.by) = (p.x, p.y);
        }
        now
    }

    /// The fittings of the services: one wherever two or more runs of the same kind meet end to end.
    pub fn fittings(&self) -> Vec<Fitting> {
        // Every end of every run: where, how high, which way it leaves, and whose it is.
        let mut ends: Vec<(Point, f64, (f64, f64), &Member)> = vec![];
        for m in self.members.iter().filter(|m| !matches!(m.role.as_str(), "beam" | "strip" | "brace")) {
            let len = (m.bx - m.ax).hypot(m.by - m.ay).max(1e-9);
            let dir = ((m.bx - m.ax) / len, (m.by - m.ay) / len);
            ends.push((Point::new(m.ax, m.ay), m.offset, dir, m));
            ends.push((Point::new(m.bx, m.by), m.offset + m.rise, (-dir.0, -dir.1), m));
        }
        // The ends by the strip of the plan they lie in, so that each is held against its neighbours only.
        let strip = |x: f64| (x / 0.05).floor() as i64;
        let mut strips: std::collections::HashMap<i64, Vec<usize>> = std::collections::HashMap::new();
        for (i, end) in ends.iter().enumerate() {
            strips.entry(strip(end.0.x)).or_default().push(i);
        }
        let mut used = vec![false; ends.len()];
        let mut out = vec![];
        for i in 0..ends.len() {
            if used[i] {
                continue;
            }
            let (at, height, _, first) = ends[i];
            let mut here: Vec<usize> = (strip(at.x - 0.02)..=strip(at.x + 0.02))
                .filter_map(|n| strips.get(&n))
                .flatten()
                .copied()
                .filter(|&j| j >= i && !used[j] && ends[j].0.distance(at) < 0.02 && (ends[j].1 - height).abs() < 0.05 && ends[j].3.level_id == first.level_id && ends[j].3.role == first.role)
                .collect();
            if here.len() < 2 {
                continue;
            }
            here.sort_unstable();
            here.iter().for_each(|&j| used[j] = true);
            let straight = here.len() == 2 && (ends[here[0]].2 .0 * ends[here[1]].2 .0 + ends[here[0]].2 .1 * ends[here[1]].2 .1) < -0.999;
            out.push(Fitting {
                member_id: first.id.clone(),
                level_id: first.level_id.clone(),
                role: first.role.clone(),
                kind: match here.len() {
                    // Two runs in line of different sizes meet in a transition.
                    2 if straight && ((ends[here[0]].3.width - ends[here[1]].3.width).abs() > 0.005 || (ends[here[0]].3.depth - ends[here[1]].3.depth).abs() > 0.005) => "transition",
                    2 if straight => "coupling",
                    2 => "elbow",
                    3 => "tee",
                    _ => "cross",
                }
                .into(),
                x: at.x,
                y: at.y,
                offset: height,
                size: here.iter().map(|&j| ends[j].3.width.max(ends[j].3.depth)).fold(0.0, f64::max),
            });
        }
        out
    }

    /// A toposurface as it is built: its points with any building pad's corners worked in at the ground's
    /// own height there, their heights above the level, and its triangles with what lies inside a pad left out.
    pub fn ground(&self, t: &Topo) -> (Vec<Point>, Vec<f64>, Vec<[usize; 3]>) {
        let pads: Vec<&Vec<Point>> = self.slabs.iter().filter(|s| s.kind == "pad" && s.points.len() >= 3).map(|s| &s.points).collect();
        let mut points = t.points.clone();
        let mut heights: Vec<f64> = (0..t.points.len()).map(|i| t.heights.get(i).copied().unwrap_or(0.0)).collect();
        // A subregion's corners are points of the ground too, so that its edge is followed.
        let regions: Vec<&Vec<Point>> = self.details.iter().filter(|d| d.shape == "subregion" && d.level_id == t.level_id && d.points.len() >= 3).map(|d| &d.points).collect();
        for corner in pads.iter().chain(regions.iter()).flat_map(|pad| pad.iter()) {
            if points.iter().all(|q| q.distance(*corner) > 0.01) {
                if let Some(h) = crate::plan::topo_height(t, *corner) {
                    points.push(*corner);
                    heights.push(h);
                }
            }
        }
        let triangles = crate::geometry::delaunay(&points)
            .into_iter()
            .filter(|[i, j, k]| {
                let middle = Point::new((points[*i].x + points[*j].x + points[*k].x) / 3.0, (points[*i].y + points[*j].y + points[*k].y) / 3.0);
                !pads.iter().any(|pad| crate::geometry::in_polygon(middle, pad))
            })
            .collect();
        (points, heights, triangles)
    }

    /// A line that walls can be kept on, by its id: a grid line, or a reference plane's first run.
    pub fn guide(&self, id: &str) -> Option<(Point, Point)> {
        self.grids
            .iter()
            .find(|g| g.id == id)
            .map(|g| (Point::new(g.ax, g.ay), Point::new(g.bx, g.by)))
            .or_else(|| self.details.iter().find(|d| d.id == id && d.shape == "refplane" && d.points.len() >= 2).map(|d| (d.points[0], d.points[1])))
            .filter(|(a, b)| a.distance(*b) > 1e-6)
    }

    /// The steel connections of the model: each as (the element's id, "start", "end" or "base", its kind, the
    /// plate's width, height and thickness in metres, and its number of bolts).
    pub fn connections(&self) -> Vec<(String, &'static str, String, f64, f64, f64, u32)> {
        let mut out = vec![];
        let word = |id: &str, key: &str| self.data.get(id).and_then(|d| d.get(key)).and_then(|v| v.as_str()).map(str::to_string);
        for m in self.members.iter().filter(|m| matches!(m.role.as_str(), "beam" | "brace")) {
            for (key, end) in [("connectionA", "start"), ("connectionB", "end")] {
                let Some(kind) = word(&m.id, key) else { continue };
                let rows = ((m.depth / 0.12).floor() as u32).max(2);
                if kind == "welded" {
                    // A plate across the end, welded all round: no bolts.
                    out.push((m.id.clone(), end, kind, m.width + 0.06, m.depth + 0.06, 0.016, 0));
                } else if kind == "fin" {
                    // A plate beside the web, one line of bolts through it.
                    out.push((m.id.clone(), end, kind, 0.15, m.depth * 0.7, 0.012, rows));
                } else {
                    // A plate across the end, two lines of bolts.
                    out.push((m.id.clone(), end, kind, m.width + 0.1, m.depth + 0.1, 0.02, rows * 2));
                }
            }
        }
        for c in &self.columns {
            if self.data.get(&c.id).and_then(|d| d.get("baseplate")).and_then(|v| v.as_bool()) == Some(true) {
                out.push((c.id.clone(), "base", "baseplate".into(), c.width + 0.2, c.depth + 0.2, 0.03, 4));
            }
        }
        out
    }

    /// The panels a wall is cast in, if it is precast: each as (from, to) along the wall from its start.
    pub fn precast_panels(&self, wall: &Wall) -> Vec<(f64, f64)> {
        let Some(width) = self.data.get(&wall.id).and_then(|d| d.get("precast")).and_then(|v| v.as_f64()).filter(|w| *w >= 0.3) else { return vec![] };
        let length = wall.length();
        // Panels of equal width, none wider than asked.
        let count = (length / width - 1e-9).ceil().max(1.0) as usize;
        (0..count).map(|i| (length * i as f64 / count as f64, length * (i + 1) as f64 / count as f64)).collect()
    }

    /// The one other wall that ends at an end of a straight wall and joins it there, with which of its own
    /// ends that is (true for its end, false for its start), and the sine and cosine of the angle it leaves
    /// at, seen with this wall's body lying behind the corner. None where the end is free, marked as not
    /// joining, met by more than one wall, or by one nearly in line with it.
    fn wall_meets(&self, wall: &Wall, at_b: bool) -> Option<(&Wall, bool, f64, f64)> {
        let all = self.wall_node(wall, at_b);
        match all.as_slice() {
            [one] if one.2.abs() >= 0.17 => Some(*one),
            _ => None,
        }
    }

    /// Every other wall that ends at an end of a straight wall and joins it there: each with which of its
    /// ends that is, and the sine and cosine of the angle it leaves at, seen with this wall's body behind
    /// the point. Empty where the end is free or marked as not joining.
    fn wall_node(&self, wall: &Wall, at_b: bool) -> Vec<(&Wall, bool, f64, f64)> {
        if wall.curtain.is_some() || wall.slant.is_some() || wall.bulge.is_some() || wall.length() < 0.001 {
            return vec![];
        }
        if matches!((wall.unjoined.as_deref(), at_b), (Some("both"), _) | (Some("a"), false) | (Some("b"), true)) {
            return vec![];
        }
        let (cax, cay, cbx, cby) = crate::geometry::wall_centre(wall);
        let (here, back) = if at_b { (Point::new(cbx, cby), Point::new(cax, cay)) } else { (Point::new(cax, cay), Point::new(cbx, cby)) };
        let l = here.distance(back);
        let (ux, uy) = ((here.x - back.x) / l, (here.y - back.y) / l);
        crate::quick::walls_ending(self, here.x, here.y)
            .unwrap_or_else(|| self.walls.iter().collect())
            .into_iter()
            // Nearly all walls end elsewhere, which numbers tell sooner than names.
            .filter(|o| {
                let reach = o.thickness + 0.01;
                let near = |x: f64, y: f64| (x - here.x).abs() < reach && (y - here.y).abs() < reach;
                near(o.ax, o.ay) || near(o.bx, o.by)
            })
            .filter(|o| o.id != wall.id && o.level_id == wall.level_id && o.bulge.is_none() && o.curtain.is_none() && o.slant.is_none())
            .filter_map(|o| {
                let (oax, oay, obx, oby) = crate::geometry::wall_centre(o);
                let (a, z) = (Point::new(oax, oay), Point::new(obx, oby));
                let (other_at_b, end, far, joins) = if a.distance(here) < 0.002 {
                    (false, a, z, !matches!(o.unjoined.as_deref(), Some("a" | "both")))
                } else if z.distance(here) < 0.002 {
                    (true, z, a, !matches!(o.unjoined.as_deref(), Some("b" | "both")))
                } else {
                    return None;
                };
                if !joins || end.distance(far) < 0.01 {
                    return None;
                }
                let (vx, vy) = ((far.x - end.x) / end.distance(far), (far.y - end.y) / end.distance(far));
                Some((o, other_at_b, -vx * uy + vy * ux, vx * ux + vy * uy))
            })
            .collect()
    }

    /// Where three or more walls meet at a point, how each end of a wall is cut so that they meet there
    /// without overlapping: for its start and its end, how far along the wall its exterior face and its
    /// interior face stop from the point, and whether its middle line runs on to the point itself. A wall that
    /// carries straight on through the point is left square at it. None at any other end.
    pub fn wall_end_cuts(&self, wall: &Wall) -> [Option<(f64, f64, bool)>; 2] {
        let half = wall.thickness / 2.0;
        let cut = |at_b: bool| -> Option<(f64, f64, bool)> {
            let node = self.wall_node(wall, at_b);
            if node.len() < 2 {
                return None;
            }
            // One that carries straight on: the two are one run through the point.
            if node.iter().any(|n| n.2.abs() < 0.17 && n.3 > 0.0) {
                return Some((0.0, 0.0, false));
            }
            // The neighbour each face turns toward: the nearest round the point on that side.
            let angle = |n: &(&Wall, bool, f64, f64)| n.2.atan2(n.3);
            let toward = |side: f64| {
                let pick = if side > 0.0 { node.iter().max_by(|a, b| angle(a).total_cmp(&angle(b))) } else { node.iter().min_by(|a, b| angle(a).total_cmp(&angle(b))) };
                pick.filter(|n| n.2.abs() >= 0.17).map_or(0.0, |n| (side * (half * n.3 - n.0.thickness / 2.0) / n.2).clamp(-6.0 * half, 6.0 * half))
            };
            // Past the end, seen with the body behind the point: for the far side of the wall, then the near.
            let (minus, plus) = (toward(-1.0), toward(1.0));
            // Its end comes to a point on the middle line, unless its two neighbours are one run that it stops against.
            let (low, high) = node.iter().map(angle).fold((f64::MAX, f64::MIN), |(lo, hi), a| (lo.min(a), hi.max(a)));
            let pointed = (high - low - std::f64::consts::PI).abs() > 0.05;
            // At the wall's start the body lies the other way round: along it and across it are both reversed.
            Some(if at_b { (minus, plus, pointed) } else { (-plus, -minus, pointed) })
        };
        [cut(false), cut(true)]
    }

    /// A straight wall's outline in plan: its corners, with its middle point at an end where three or more
    /// walls meet, so that the walls there close on the point. Along the wall, and across it from -1 to 1.
    pub fn wall_outline(&self, wall: &Wall) -> Vec<(f64, f64)> {
        let corners = self.wall_corners(wall);
        let cuts = self.wall_end_cuts(wall);
        let mut out = vec![corners[0], corners[1]];
        // Only an end whose two faces stop at different places comes to a point.
        let pointed = |c: Option<(f64, f64, bool)>| c.is_some_and(|c| c.2);
        if pointed(cuts[1]) {
            out.push((wall.length(), 0.0));
        }
        out.extend([corners[2], corners[3]]);
        if pointed(cuts[0]) {
            out.push((0.0, 0.0));
        }
        out
    }

    /// Path reinforcement: the bars laid along a model line that is marked for it, each as (where it starts,
    /// where it ends), with their diameter in metres. The bars lie square to the line, to its left as drawn,
    /// one at each spacing along every stretch of it.
    pub fn path_bars(&self, line: &Detail) -> (Vec<(Point, Point)>, f64) {
        let Some(r) = self.data.get(&line.id).and_then(|d| d.get("pathRebar")).filter(|_| line.shape == "model") else { return (vec![], 0.0) };
        let mm = |k: &str| r.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0;
        let (diameter, spacing, length) = (mm("diameter"), mm("spacing").max(0.05), mm("length"));
        let mut bars = vec![];
        for s in line.points.windows(2) {
            let run = s[0].distance(s[1]);
            if run < 0.01 || length <= 0.0 {
                continue;
            }
            let (ux, uy) = ((s[1].x - s[0].x) / run, (s[1].y - s[0].y) / run);
            // To the left of the way it is drawn, on a plan whose y runs down.
            let (nx, ny) = (uy, -ux);
            let count = ((run / spacing).floor() as usize).min(2000);
            for i in 0..=count {
                let at = Point::new(s[0].x + ux * spacing * i as f64, s[0].y + uy * spacing * i as f64);
                bars.push((at, Point::new(at.x + nx * length, at.y + ny * length)));
            }
        }
        (bars, diameter)
    }

    /// Bring every wall's note of where its core lies up to date with its type's layers.
    pub fn refresh_wall_cores(&mut self) {
        let cores: Vec<Option<[f64; 2]>> = self
            .walls
            .iter()
            .map(|w| {
                let ty = self.assembly("wall", w.type_id.as_deref()).filter(|_| w.curtain.is_none())?;
                let whole: f64 = ty.layers.iter().map(|l| l.thickness).sum();
                if (whole - w.thickness).abs() > 1e-6 || !ty.layers.iter().any(|l| l.core) {
                    return None;
                }
                // From the exterior face in: the core runs from its first core layer to its last.
                let mut at = 0.0;
                let (mut from, mut to) = (f64::MAX, 0.0_f64);
                for layer in &ty.layers {
                    if layer.core {
                        from = from.min(at);
                        to = to.max(at + layer.thickness);
                    }
                    at += layer.thickness;
                }
                (from > 1e-9 || to < whole - 1e-9).then_some([from, to])
            })
            .collect();
        for (wall, core) in self.walls.iter_mut().zip(cores) {
            wall.core = core;
        }
    }

    /// Where a curtain wall's upright mullions stand along it, both ends included: at the places given for
    /// this wall, or failing those evenly at about its grid spacing.
    pub fn curtain_lines(&self, wall: &Wall) -> Vec<f64> {
        let length = wall.length();
        let Some(grid) = wall.curtain else { return vec![] };
        let mut own: Vec<f64> = self.data.get(&wall.id).and_then(|d| d.get("gridLines")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(serde_json::Value::as_f64).filter(|x| *x > 0.02 && *x < length - 0.02).collect()).unwrap_or_default();
        if own.is_empty() {
            return Wall::grid_lines(length, grid.u);
        }
        own.sort_by(f64::total_cmp);
        own.dedup_by(|a, b| (*a - *b).abs() < 0.02);
        let mut lines = vec![0.0];
        lines.extend(own);
        lines.push(length);
        lines
    }

    /// Whether a wall is set to run through at one of its ends: a butt join, the other wall stopping against it.
    fn runs_through(&self, wall: &Wall, at_b: bool) -> bool {
        let set = self.data.get(&wall.id).and_then(|d| d.get("butt")).and_then(|v| v.as_str()).unwrap_or("");
        set == "both" || set == if at_b { "b" } else { "a" }
    }

    /// At a butt join, how far a wall's end runs past its line, square: on to the other wall's far face if it
    /// is the one that runs through, back to the other's near face if it is the one that stops. None at any
    /// other end.
    fn wall_butt(&self, wall: &Wall, at_b: bool) -> Option<f64> {
        let (other, other_at_b, sin, _) = self.wall_meets(wall, at_b)?;
        let reach = other.thickness / 2.0 / sin.abs().max(0.5);
        if self.runs_through(wall, at_b) {
            Some(reach)
        } else if self.runs_through(other, other_at_b) {
            Some(-reach)
        } else {
            None
        }
    }

    /// How each end of a straight wall is mitred with the one other wall that ends there at an angle: for its
    /// start and its end, how far the interior face (the right of its direction) runs past the end of its line;
    /// the exterior face stops as far short. None where the end is square: free, marked as not joining, met by
    /// more than one wall or by one nearly in line with it, or set to a butt join.
    pub fn wall_mitres(&self, wall: &Wall) -> [Option<f64>; 2] {
        let half = wall.thickness / 2.0;
        let mitre = |at_b: bool| -> Option<f64> {
            let (other, _, sin, cos) = self.wall_meets(wall, at_b)?;
            if self.wall_butt(wall, at_b).is_some() {
                return None;
            }
            Some(((half * cos - other.thickness / 2.0) / sin).clamp(-6.0 * half, 6.0 * half))
        };
        [mitre(false), mitre(true)]
    }

    /// A straight wall's four corners: along it from before its start to past its end, and across it from its
    /// exterior face (-1) to its interior (1). A free end runs half a thickness past the line, square; a
    /// mitred end is cut to meet the other wall; at a butt join the wall that runs through goes on to the
    /// other's far face and the other stops against it; an end marked as not joining stops at the line.
    /// In order: exterior start, exterior end, interior end, interior start.
    pub fn wall_corners(&self, wall: &Wall) -> [(f64, f64); 4] {
        let (half, length) = (wall.thickness / 2.0, wall.length());
        let mitres = self.wall_mitres(wall);
        let square = |at_b: bool| match (wall.unjoined.as_deref(), at_b) {
            (Some("both"), _) | (Some("a"), false) | (Some("b"), true) => 0.0,
            _ => self.wall_butt(wall, at_b).unwrap_or(half),
        };
        let cuts = self.wall_end_cuts(wall);
        let side = |cut: (f64, f64, bool), across: f64| if across < 0.0 { cut.0 } else { cut.1 };
        let start = |across: f64| cuts[0].map_or_else(|| mitres[0].map_or(-square(false), |k| across * k), |c| side(c, across));
        let end = |across: f64| length + cuts[1].map_or_else(|| mitres[1].map_or(square(true), |k| across * k), |c| side(c, across));
        [(start(-1.0), -1.0), (end(-1.0), -1.0), (end(1.0), 1.0), (start(1.0), 1.0)]
    }

    /// Where void extrusions cut through a straight wall: each as (from, to) along its centre line from its
    /// start, and (bottom, top) above its base.
    pub fn wall_void_cuts(&self, wall: &Wall) -> Vec<(f64, f64, f64, f64)> {
        let length = wall.length();
        let Some(level) = self.level(&wall.level_id) else { return vec![] };
        if length < 0.001 {
            return vec![];
        }
        let (cax, cay, cbx, cby) = crate::geometry::wall_centre(wall);
        let (ux, uy) = ((cbx - cax) / length, (cby - cay) / length);
        let on_line = |x: f64| Point::new(cax + ux * x, cay + uy * x);
        let wall_base = level.elevation + wall.base_offset.unwrap_or(0.0);
        let mut cuts = vec![];
        // What cuts it: each void extrusion, and each column that is joined into the walls it stands in, as an
        // outline in plan between two heights.
        let mut cutters: Vec<(Vec<Point>, f64, f64)> = self
            .extrusions
            .iter()
            .filter(|x| x.void && x.points.len() >= 3)
            .filter_map(|x| self.level(&x.level_id).map(|l| (x.points.clone(), l.elevation + x.start.min(x.end), l.elevation + x.start.max(x.end))))
            .collect();
        // A column can only cut the wall where it reaches it.
        let near = |c: &&Column| {
            let reach = c.width + c.depth;
            c.x > cax.min(cbx) - reach && c.x < cax.max(cbx) + reach && c.y > cay.min(cby) - reach && c.y < cay.max(cby) + reach
        };
        for c in self.columns.iter().filter(near).filter(|c| self.data.get(&c.id).and_then(|d| d.get("join")).and_then(|v| v.as_bool()) == Some(true)) {
            let Some(base) = self.level(&c.level_id).map(|l| l.elevation) else { continue };
            let (sin, cos) = c.rotation.to_radians().sin_cos();
            let corner = |x: f64, y: f64| Point::new(c.x + x * cos - y * sin, c.y + x * sin + y * cos);
            let (hw, hd) = (c.width / 2.0, c.depth / 2.0);
            cutters.push((vec![corner(-hw, -hd), corner(hw, -hd), corner(hw, hd), corner(-hw, hd)], base, base + c.height));
        }
        for (outline, from, to) in &cutters {
            let (low, high) = (from - wall_base, to - wall_base);
            let (sill, top) = (low.max(0.0), high.min(wall.height));
            if top - sill < 0.01 {
                continue;
            }
            // Where the wall's line crosses the void's boundary, and so which stretches of it are inside.
            let n = outline.len();
            let mut crossings = vec![0.0, length];
            for i in 0..n {
                let (a, z) = (outline[i], outline[(i + 1) % n]);
                let den = ux * (z.y - a.y) - uy * (z.x - a.x);
                if den.abs() < 1e-12 {
                    continue;
                }
                let t = ((a.x - cax) * (z.y - a.y) - (a.y - cay) * (z.x - a.x)) / den;
                let s = ((a.x - cax) * uy - (a.y - cay) * ux) / den;
                if (0.0..=1.0).contains(&s) && t > 0.0 && t < length {
                    crossings.push(t);
                }
            }
            crossings.sort_by(f64::total_cmp);
            for w in crossings.windows(2) {
                if w[1] - w[0] > 0.01 && crate::geometry::in_polygon(on_line((w[0] + w[1]) / 2.0), outline) {
                    cuts.push((w[0], w[1], sill, top));
                }
            }
        }
        cuts.extend(self.corner_returns(wall).into_iter().map(|(_, x0, x1, sill, top)| (x0, x1, sill, top)));
        cuts
    }

    /// The windows of other walls that turn the corner into this one: each with the stretch of this wall it opens,
    /// its sill and its top. It does so when it stands at the very end of its wall and this wall ends there too.
    pub fn corner_returns(&self, wall: &Wall) -> Vec<(&Opening, f64, f64, f64, f64)> {
        let mut out = vec![];
        if !self.opening_types.iter().any(|t| crate::openings::turns_corner(Some(t), &t.kind)) {
            return out;
        }
        for o in self.openings.iter().filter(|o| o.wall_id != wall.id && crate::openings::turns_corner(self.opening_type(&o.kind, o.type_id.as_deref()), &o.kind)) {
            let Some(host) = self.wall(&o.wall_id).filter(|h| h.level_id == wall.level_id) else { continue };
            let (length, own) = (host.length(), wall.length());
            let ends = [(o.offset - o.width / 2.0, host.a()), (length - o.offset - o.width / 2.0, host.b())];
            for (gap, corner) in ends {
                if gap > wall.thickness.max(0.3) {
                    continue;
                }
                let (from_a, from_b) = (wall.a().distance(corner), wall.b().distance(corner));
                let reach = o.width.min(own * 0.9);
                let top = (o.sill + o.height).min(wall.height);
                if from_a < 0.05 && top > o.sill {
                    out.push((o, gap.max(0.0), reach, o.sill, top));
                } else if from_b < 0.05 && top > o.sill {
                    out.push((o, own - reach, own - gap.max(0.0), o.sill, top));
                }
            }
        }
        out
    }

    /// A door or window type by id, or the first of that kind.
    pub fn opening_type(&self, kind: &str, id: Option<&str>) -> Option<&OpeningType> {
        let mut of_kind = self.opening_types.iter().filter(|t| t.kind == kind);
        id.and_then(|id| self.opening_types.iter().find(|t| t.kind == kind && t.id == id)).or_else(|| of_kind.next())
    }

    /// The openings shafts cut through a pitched roof: each shaft on its level (or passing up through it)
    /// that lies wholly inside it and has no corner turning inward.
    pub fn roof_holes(&self, slab: &Slab) -> Vec<Vec<Point>> {
        if slab.kind != "roof" || slab.pitch <= 0.0 {
            return vec![];
        }
        let elevation = |id: &str| self.level(id).map_or(0.0, |l| l.elevation);
        let convex = |p: &[Point]| {
            let n = p.len();
            let turns: Vec<f64> = (0..n).map(|i| (p[(i + 1) % n].x - p[i].x) * (p[(i + 2) % n].y - p[(i + 1) % n].y) - (p[(i + 1) % n].y - p[i].y) * (p[(i + 2) % n].x - p[(i + 1) % n].x)).collect();
            turns.iter().all(|t| *t >= -1e-9) || turns.iter().all(|t| *t <= 1e-9)
        };
        self.shafts
            .iter()
            .filter(|s| s.points.len() >= 3 && convex(&s.points))
            .filter(|s| s.level_id == slab.level_id || (s.through && elevation(&slab.level_id) > elevation(&s.level_id)))
            .filter(|s| s.points.iter().all(|p| crate::geometry::in_polygon(*p, &slab.points)))
            .map(|s| s.points.clone())
            .collect()
    }

    /// The openings shafts cut in a slab: each shaft that passes it and lies wholly inside it.
    /// Pitched roofs are cut by `roof_holes`.
    pub fn slab_holes(&self, slab: &Slab) -> Vec<Vec<Point>> {
        if slab.kind == "roof" && slab.pitch > 0.0 {
            return vec![];
        }
        let elevation = |id: &str| self.level(id).map_or(0.0, |l| l.elevation);
        self.shafts
            .iter()
            .filter(|s| s.points.len() >= 3)
            .filter(|s| s.level_id == slab.level_id || (s.through && elevation(&slab.level_id) > elevation(&s.level_id)))
            .filter(|s| s.points.iter().all(|p| crate::geometry::in_polygon(*p, &slab.points)))
            .map(|s| s.points.clone())
            // A void extrusion cuts the slabs it passes through, where it lies wholly inside them.
            .chain(self.extrusions.iter().filter(|x| x.void && x.points.len() >= 3).filter_map(|x| {
                let level = self.level(&slab.level_id)?;
                let (low, high) = match slab.kind.as_str() {
                    "floor" => (-slab.thickness, 0.0),
                    "pad" => (slab.height.unwrap_or(0.0) - slab.thickness, slab.height.unwrap_or(0.0)),
                    "ceiling" => {
                        let under = slab.height.unwrap_or(level.height - 0.3);
                        (under, under + slab.thickness)
                    }
                    _ => (level.height, level.height + slab.thickness),
                };
                let base = elevation(&x.level_id);
                let (bottom, top) = (base + x.start.min(x.end), base + x.start.max(x.end));
                let passes = bottom < level.elevation + high - 1e-6 && top > level.elevation + low + 1e-6;
                (passes && x.points.iter().all(|p| crate::geometry::in_polygon(*p, &slab.points))).then(|| x.points.clone())
            }))
            .collect()
    }

    /// The top of a wall along its length, as runs of (from, to, top at from, top at to),
    /// measured along its centre line from `from` to `to` and up from its base.
    /// A plain wall is one level run; one attached to a roof follows the roof's underside
    /// wherever a pitched roof of its level is over it.
    pub fn wall_tops(&self, wall: &Wall, from: f64, to: f64) -> Vec<(f64, f64, f64, f64)> {
        let plain = vec![(from, to, wall.height, wall.height)];
        if let Some(profile) = wall.profile.as_ref().filter(|p| p.len() >= 2) {
            // The top edge as drawn: straight between its points, level beyond the first and last.
            let mut pts = profile.clone();
            pts.sort_by(|a, b| a.x.total_cmp(&b.x));
            let top = |x: f64| {
                let i = pts.iter().position(|p| p.x >= x).unwrap_or(pts.len());
                match i {
                    0 => pts[0].y,
                    i if i == pts.len() => pts[i - 1].y,
                    i => {
                        let (a, b) = (pts[i - 1], pts[i]);
                        if (b.x - a.x).abs() < 1e-9 { b.y } else { a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x) }
                    }
                }
                .max(0.0)
            };
            let mut cuts = vec![from, to];
            cuts.extend(pts.iter().map(|p| p.x).filter(|x| *x > from && *x < to));
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
            return cuts.windows(2).map(|w| (w[0], w[1], top(w[0] + 1e-9), top(w[1] - 1e-9))).collect();
        }
        let (true, Some(level)) = (wall.attach == Some(true), self.level(&wall.level_id)) else { return plain };
        let length = wall.length();
        if length < 0.001 {
            return plain;
        }
        // The one roof or floor it is told to attach to, if it is told; otherwise whatever is overhead.
        let chosen = self.data.get(&wall.id).and_then(|d| d.get("attachTo")).and_then(|v| v.as_str()).filter(|id| self.slabs.iter().any(|s| s.id == *id));
        let wanted = |s: &Slab| chosen.is_none_or(|id| s.id == id);
        let roofs: Vec<Vec<f64>> = self
            .slabs
            .iter()
            .filter(|s| wanted(s) && s.kind == "roof" && s.pitch > 0.0 && (chosen.is_some() || s.level_id == wall.level_id) && s.points.len() >= 3)
            .map(crate::geometry::roof_faces)
            .collect();
        // What is flat above the wall: this level's flat roofs, and the floors of the next level up, each with
        // the height of its underside above the wall's base.
        let base = level.elevation + wall.base_offset.unwrap_or(0.0);
        let above = self.levels.iter().filter(|l| l.elevation > level.elevation + 1e-6).min_by(|a, b| a.elevation.total_cmp(&b.elevation));
        let flats: Vec<(&Vec<Point>, f64)> = self
            .slabs
            .iter()
            .filter(|s| s.points.len() >= 3 && wanted(s))
            .filter_map(|s| {
                if s.kind == "roof" && s.pitch <= 0.0 && s.level_id == wall.level_id {
                    Some((&s.points, level.elevation + level.height - base))
                } else if s.kind == "floor" && above.is_some_and(|l| l.id == s.level_id) {
                    Some((&s.points, above?.elevation - s.thickness - base))
                } else {
                    None
                }
            })
            .filter(|(_, h)| *h > 0.05)
            .collect();
        if roofs.is_empty() && flats.is_empty() {
            return plain;
        }
        let (ax, ay, bx, by) = crate::geometry::wall_centre(wall);
        let (ux, uy) = ((bx - ax) / length, (by - ay) / length);
        let at = |x: f64| Point::new(ax + ux * x, ay + uy * x);
        let eaves = level.height - wall.base_offset.unwrap_or(0.0);
        // A pitched roof comes first; under none, the lowest flat thing overhead; under nothing, the wall's own height.
        let top = |x: f64| {
            roofs.iter().find_map(|t| crate::geometry::roof_height(t, at(x))).map(|h| (eaves + h).max(0.0)).unwrap_or_else(|| {
                // Just inside its edge counts as under it: a wall on a floor's boundary is under that floor.
                let (nx, ny) = (-uy * 0.01, ux * 0.01);
                let under = |pts: &Vec<Point>| {
                    let p = at(x);
                    [0.0, 1.0, -1.0].iter().any(|k| crate::geometry::in_polygon(Point::new(p.x + nx * k, p.y + ny * k), pts))
                };
                flats.iter().filter(|(pts, _)| under(pts)).map(|(_, h)| *h).fold(None, |m: Option<f64>, h| Some(m.map_or(h, |m| m.min(h)))).unwrap_or(wall.height)
            })
        };
        let mut cuts = vec![from, to];
        for t in &roofs {
            cuts.extend(crate::geometry::roof_breaks(t, at(from), at(to)).into_iter().map(|d| from + d));
        }
        // Where the wall's line passes a flat thing's edge.
        let (a, z) = (at(from), at(to));
        for (pts, _) in &flats {
            for i in 0..pts.len() {
                let (c, d) = (pts[i], pts[(i + 1) % pts.len()]);
                let den = (z.x - a.x) * (d.y - c.y) - (z.y - a.y) * (d.x - c.x);
                if den.abs() < 1e-12 {
                    continue;
                }
                let t = ((c.x - a.x) * (d.y - c.y) - (c.y - a.y) * (d.x - c.x)) / den;
                let s = ((c.x - a.x) * (z.y - a.y) - (c.y - a.y) * (z.x - a.x)) / den;
                if t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&s) {
                    cuts.push(from + t * (to - from));
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
        // Just inside each run's ends, so that a run beside an edge takes its own side's height.
        cuts.windows(2).map(|w| (w[0], w[1], top(w[0] + 1e-6), top(w[1] - 1e-6))).collect()
    }

    /// A wall's type, or the project's first wall type when it names none.
    pub fn wall_type(&self, wall: &Wall) -> Option<&AssemblyType> {
        self.assembly("wall", wall.type_id.as_deref())
    }
}
