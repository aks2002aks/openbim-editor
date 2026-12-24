//! Schedules: the model as tables of elements with their quantities.

use crate::geometry::{polygon_area, polygon_perimeter, stair_steps};
use crate::model::{Project, Wall};
use serde::Serialize;

/// The schedules on offer, in the order the editor lists them.
pub const SCHEDULES: &[&str] = &[
    "Walls", "Doors", "Windows", "Rooms", "Columns", "Floors, roofs and ceilings", "Stairs", "Components", "Beams, ducts and pipes", "Fittings", "Materials", "Project parameters",
];

/// A word with its first letter raised.
fn capitalise_word(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// A cell: words, or a number the table can add up and align.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Cell {
    Text(String),
    Number(f64),
}

impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        Cell::Text(s.to_string())
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Self {
        Cell::Text(s)
    }
}
impl From<f64> for Cell {
    fn from(n: f64) -> Self {
        Cell::Number(n)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Schedule {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    /// The id of the element each row is about, in the order of `rows`; empty where a row is not one element.
    pub ids: Vec<String>,
    /// One value per column: a total, or empty text where a total means nothing.
    pub totals: Vec<Cell>,
}

fn mm(metres: f64) -> f64 {
    (metres * 1000.0).round()
}

fn round(value: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (value * k).round() / k
}

/// "Wall 3": an element's place among those like it on its level.
fn numbered<'a, T: 'a>(word: &str, peers: impl Iterator<Item = &'a T>, is_it: impl Fn(&T) -> bool) -> String {
    let at = peers.take_while(|x| !is_it(x)).count();
    format!("{word} {}", at + 1)
}

fn wall_label(p: &Project, wall: &Wall) -> String {
    numbered("Wall", p.walls.iter().filter(|w| w.level_id == wall.level_id), |w| w.id == wall.id)
}

/// A wall's face area less its door and window openings.
fn net_wall_area(p: &Project, wall: &Wall) -> f64 {
    let openings: f64 = p
        .openings
        .iter()
        .filter(|o| o.wall_id == wall.id)
        .map(|o| o.width * o.height.min(wall.height - o.sill))
        .sum();
    (wall.length() * wall.height - openings).max(0.0)
}

/// Build one of [`SCHEDULES`]. An unknown name gives the slab schedule, as the last in the list.
pub fn build_schedule(p: &Project, name: &str) -> Schedule {
    let level = |id: &str| p.level(id).map_or(String::new(), |l| l.name.clone());
    let columns: Vec<&str>;
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    // Columns that are added up in the totals row, each with the places it is rounded to.
    let summed: Vec<usize>;

    match name {
        "Walls" => {
            columns = vec!["Name", "Level", "Type", "Function", "Structural usage", "Length (mm)", "Thickness (mm)", "Height (mm)", "Net area (m²)", "Volume (m³)"];
            summed = vec![5, 8, 9];
            for w in &p.walls {
                let area = net_wall_area(p, w);
                let ty = p.wall_type(w);
                ids.push(w.id.clone());
                rows.push(vec![
                    wall_label(p, w).into(),
                    level(&w.level_id).into(),
                    if w.curtain.is_some() { "Curtain wall" } else { ty.map_or("", |t| t.name.as_str()) }.into(),
                    ty.map_or("", |t| t.function.as_str()).into(),
                    w.structural.as_deref().unwrap_or("Non-bearing").into(),
                    mm(w.length()).into(),
                    mm(w.thickness).into(),
                    mm(w.height).into(),
                    round(area, 2).into(),
                    round(area * w.thickness, 3).into(),
                ]);
            }
        }
        "Doors" | "Windows" => {
            let (kind, word) = if name == "Doors" { ("door", "Door") } else { ("window", "Window") };
            columns = vec!["Name", "Level", "Host wall", "Type", "Width (mm)", "Height (mm)", "Sill height (mm)"];
            summed = vec![];
            for o in p.openings.iter().filter(|o| o.kind == kind) {
                let wall = p.walls.iter().find(|w| w.id == o.wall_id);
                // Numbered among the openings of its kind on its level.
                let label = match wall {
                    Some(host) => numbered(
                        word,
                        p.openings.iter().filter(|x| {
                            x.kind == kind && p.walls.iter().any(|w| w.id == x.wall_id && w.level_id == host.level_id)
                        }),
                        |x| x.id == o.id,
                    ),
                    None => word.to_string(),
                };
                ids.push(o.id.clone());
                rows.push(vec![
                    label.into(),
                    wall.map_or(String::new(), |w| level(&w.level_id)).into(),
                    wall.map_or(String::new(), |w| wall_label(p, w)).into(),
                    p.opening_type(&o.kind, o.type_id.as_deref()).map_or("", |t| t.name.as_str()).into(),
                    mm(o.width).into(),
                    mm(o.height).into(),
                    mm(o.sill).into(),
                ]);
            }
        }
        "Rooms" => {
            columns = vec!["Name", "Level", "Area (m²)", "Perimeter (mm)"];
            summed = vec![2];
            for r in &p.rooms {
                ids.push(r.id.clone());
                rows.push(vec![
                    r.name.as_str().into(),
                    level(&r.level_id).into(),
                    round(polygon_area(&r.points), 2).into(),
                    mm(polygon_perimeter(&r.points)).into(),
                ]);
            }
        }
        "Columns" => {
            columns = vec!["Name", "Level", "Width (mm)", "Depth (mm)", "Height (mm)", "Volume (m³)"];
            summed = vec![5];
            for c in &p.columns {
                ids.push(c.id.clone());
                rows.push(vec![
                    numbered("Column", p.columns.iter().filter(|x| x.level_id == c.level_id), |x| x.id == c.id).into(),
                    level(&c.level_id).into(),
                    mm(c.width).into(),
                    mm(c.depth).into(),
                    mm(c.height).into(),
                    round(c.width * c.depth * c.height, 3).into(),
                ]);
            }
        }
        "Stairs" => {
            columns = vec!["Name", "Level", "Width (mm)", "Run (mm)", "Risers", "Riser (mm)", "Going (mm)"];
            summed = vec![];
            for t in &p.stairs {
                let rise = p.level(&t.level_id).map_or(3.0, |l| l.height);
                let run = (t.bx - t.ax).hypot(t.by - t.ay);
                let steps = stair_steps(run, rise);
                ids.push(t.id.clone());
                rows.push(vec![
                    numbered("Stair", p.stairs.iter().filter(|x| x.level_id == t.level_id), |x| x.id == t.id).into(),
                    level(&t.level_id).into(),
                    mm(t.width).into(),
                    mm(run).into(),
                    f64::from(steps.count).into(),
                    mm(steps.riser).into(),
                    mm(steps.going).into(),
                ]);
            }
        }
        "Components" => {
            columns = vec!["Name", "Level", "Family", "Category", "Material", "Width (mm)", "Depth (mm)", "Height (mm)", "Mark", "Manufacturer", "Model"];
            summed = vec![];
            for c in &p.components {
                let fam = p.family_info(&c.family);
                let material = c.material_id.as_deref().or(fam.as_ref().map(|f| f.material_id.as_str())).and_then(|id| p.material(id));
                ids.push(c.id.clone());
                rows.push(vec![
                    numbered("Component", p.components.iter().filter(|x| x.level_id == c.level_id), |x| x.id == c.id).into(),
                    level(&c.level_id).into(),
                    fam.as_ref().map_or(c.family.as_str(), |f| f.name.as_str()).into(),
                    fam.as_ref().map_or("", |f| f.category.as_str()).into(),
                    material.map_or("", |m| m.name.as_str()).into(),
                    mm(c.width).into(),
                    mm(c.depth).into(),
                    mm(c.height).into(),
                    c.mark.as_deref().unwrap_or("").into(),
                    c.manufacturer.as_deref().unwrap_or("").into(),
                    c.model.as_deref().unwrap_or("").into(),
                ]);
            }
        }
        "Beams, ducts and pipes" => {
            columns = vec!["Name", "Level", "Kind", "Length (mm)", "Width (mm)", "Depth (mm)", "Offset (mm)", "Volume (m³)"];
            summed = vec![3, 7];
            for m in &p.members {
                let length = (m.bx - m.ax).hypot(m.by - m.ay);
                // A pipe is round: its section is a circle on its diameter.
                let section = if m.role == "pipe" || m.role == "conduit" { std::f64::consts::PI * m.width * m.width / 4.0 } else { m.width * m.depth };
                ids.push(m.id.clone());
                rows.push(vec![
                    p.label(&crate::model::Sel::new(crate::model::Kind::Member, &m.id)).unwrap_or_default().into(),
                    level(&m.level_id).into(),
                    match m.role.as_str() {
                        "beam" => "Beam",
                        "duct" => "Duct",
                        "strip" => "Wall foundation",
                        "brace" => "Brace",
                        "tray" => "Cable tray",
                        "conduit" => "Conduit",
                        _ => "Pipe",
                    }
                    .into(),
                    mm(length).into(),
                    mm(m.width).into(),
                    mm(m.depth).into(),
                    mm(m.offset).into(),
                    round(length * section, 3).into(),
                ]);
            }
        }
        "Fittings" => {
            // Where runs of ducts, pipes and cable meet.
            columns = vec!["Kind", "Of", "Level", "Size (mm)", "Height (mm)"];
            summed = vec![];
            for f in p.fittings() {
                ids.push(f.member_id.clone());
                rows.push(vec![capitalise_word(&f.kind).into(), capitalise_word(&f.role).into(), level(&f.level_id).into(), mm(f.size).into(), mm(f.offset).into()]);
            }
        }
        "Project parameters" => {
            // Every value the project's own parameters have been given.
            columns = vec!["Element", "Level", "Parameter", "Value"];
            summed = vec![];
            for (id, values) in &p.values {
                let Some(sel) = p.find(id) else { continue };
                for param in p.parameters.iter().filter(|q| values.contains_key(&q.id)) {
                    let value = &values[&param.id];
                    ids.push(id.clone());
                    rows.push(vec![
                        p.label(&sel).unwrap_or_default().into(),
                        p.level_of(&sel).map(|l| level(&l)).unwrap_or_default().into(),
                        param.name.clone().into(),
                        match value {
                            serde_json::Value::Number(n) => Cell::Number(n.as_f64().unwrap_or(0.0)),
                            serde_json::Value::Bool(b) => (if *b { "Yes" } else { "No" }).into(),
                            other => other.as_str().unwrap_or_default().into(),
                        },
                    ]);
                }
            }
        }
        "Materials" => {
            // A take-off: the volume of each material in everything built, layer by layer where there are layers.
            columns = vec!["Material", "Category", "Volume (m³)", "Mass (kg)", "Cost"];
            summed = vec![2, 3, 4];
            let mut volumes: Vec<(String, f64)> = Vec::new();
            let mut add = |id: &str, volume: f64| match volumes.iter_mut().find(|(m, _)| m == id) {
                Some((_, v)) => *v += volume,
                None => volumes.push((id.to_string(), volume)),
            };
            for w in &p.walls {
                let area = net_wall_area(p, w);
                match (&w.material_id, p.wall_type(w)) {
                    (Some(id), _) => add(id, area * w.thickness),
                    (None, Some(ty)) => ty.layers.iter().for_each(|l| add(&l.material_id, area * l.thickness)),
                    (None, None) => {}
                }
            }
            for s in &p.slabs {
                // A pitched roof's surface is larger than its plan.
                let area = polygon_area(&s.points) / if s.kind == "roof" { s.pitch.min(80.0).to_radians().cos() } else { 1.0 };
                let ty = s.type_id.as_ref().and_then(|id| p.types.iter().find(|t| t.kind == "floor" && &t.id == id));
                match (&s.material_id, ty) {
                    (Some(id), _) => add(id, area * s.thickness),
                    (None, Some(ty)) => ty.layers.iter().for_each(|l| add(&l.material_id, area * l.thickness)),
                    (None, None) => add("concrete", area * s.thickness),
                }
            }
            // What has one material: its own, or concrete where none is given (steel for a brace).
            let of = |own: &Option<String>, fallback: &str| own.clone().unwrap_or_else(|| fallback.to_string());
            for c in &p.columns {
                add(&of(&c.material_id, "concrete"), c.width * c.depth * c.height);
            }
            for m in p.members.iter().filter(|m| matches!(m.role.as_str(), "beam" | "strip" | "brace")) {
                let length = ((m.bx - m.ax).hypot(m.by - m.ay).powi(2) + m.rise * m.rise).sqrt();
                add(&of(&m.material_id, if m.role == "brace" { "steel" } else { "concrete" }), m.width * m.depth * length);
            }
            for f in &p.footings {
                add(&of(&f.material_id, "concrete"), f.width * f.depth * f.thickness);
            }
            for (id, volume) in volumes {
                let m = p.material(&id);
                ids.push(String::new());
                rows.push(vec![
                    m.map_or(id.as_str(), |m| m.name.as_str()).into(),
                    m.map_or("", |m| m.category.as_str()).into(),
                    round(volume, 3).into(),
                    (volume * m.map_or(0.0, |m| m.density)).round().into(),
                    round(volume * m.map_or(0.0, |m| m.cost), 2).into(),
                ]);
            }
        }
        _ => {
            columns = vec!["Name", "Level", "Kind", "Area (m²)", "Thickness (mm)", "Volume (m³)"];
            summed = vec![3, 5];
            for s in &p.slabs {
                let area = polygon_area(&s.points);
                let pitched = s.kind == "roof" && s.pitch > 0.0;
                let word = match s.kind.as_str() {
                    "floor" => "Floor",
                    "roof" => "Roof",
                    "pad" => "Pad",
                    _ => "Ceiling",
                };
                let kind = if pitched { format!("Roof, {}° pitch", s.pitch) } else { word.to_string() };
                ids.push(s.id.clone());
                rows.push(vec![
                    numbered(word, p.slabs.iter().filter(|x| x.level_id == s.level_id && x.kind == s.kind), |x| x.id == s.id).into(),
                    level(&s.level_id).into(),
                    kind.into(),
                    round(area, 2).into(),
                    mm(s.thickness).into(),
                    // A pitched roof is drawn as surfaces only, so it has a plan area but no volume here.
                    round(if pitched { 0.0 } else { area * s.thickness }, 3).into(),
                ]);
            }
        }
    }

    let totals = (0..columns.len())
        .map(|i| {
            if i == 0 {
                Cell::Text(format!("{} in total", rows.len()))
            } else if summed.contains(&i) {
                let sum: f64 = rows.iter().map(|row| if let Cell::Number(n) = row[i] { n } else { 0.0 }).sum();
                Cell::Number(round(sum, 3))
            } else {
                Cell::Text(String::new())
            }
        })
        .collect();
    Schedule { columns: columns.into_iter().map(String::from).collect(), rows, ids, totals }
}

/// A number as a spreadsheet reads it: whole numbers without a decimal point.
fn plain(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{n}") }
}

/// The schedule as CSV, for a spreadsheet.
pub fn schedule_csv(schedule: &Schedule) -> String {
    let cell = |c: &Cell| -> String {
        let s = match c {
            Cell::Text(s) => s.clone(),
            Cell::Number(n) => plain(*n),
        };
        if s.contains(['"', ',', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let line = |cells: Vec<String>| cells.join(",");
    let mut lines = vec![line(schedule.columns.iter().map(|c| cell(&Cell::Text(c.clone()))).collect())];
    lines.extend(schedule.rows.iter().map(|row| line(row.iter().map(cell).collect())));
    lines.push(line(schedule.totals.iter().map(cell).collect()));
    lines.join("\r\n") + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Project {
        serde_json::from_str(
            r#"{"name":"Test","levels":[{"id":"l","name":"Ground","elevation":0,"height":3}],
            "walls":[{"id":"a","levelId":"l","ax":0,"ay":0,"bx":4,"by":0,"thickness":0.23,"height":3,"type":"brick"},
                     {"id":"b","levelId":"l","ax":4,"ay":0,"bx":4,"by":3,"thickness":0.23,"height":3,"type":"brick","materialId":"paint"}],
            "openings":[{"id":"d","wallId":"a","kind":"door","offset":2,"width":0.9,"height":2.1,"sill":0}],
            "slabs":[{"id":"f","levelId":"l","kind":"floor","points":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":3},{"x":0,"y":3}],"thickness":0.15,"pitch":0}],
            "materials":[{"id":"brick","name":"Brick","category":"Masonry","color":1,"density":1900,"cost":100},
                         {"id":"plaster","name":"Plaster, \"fine\"","category":"Plaster","color":1,"density":1300},
                         {"id":"paint","name":"Paint","category":"Paint","color":1,"density":1200}],
            "types":[{"id":"brick","kind":"wall","name":"Brick 230","function":"Exterior",
                      "layers":[{"materialId":"plaster","thickness":0.03},{"materialId":"brick","thickness":0.2}]}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn wall_areas_are_net_of_openings_and_totalled() {
        let s = build_schedule(&sample(), "Walls");
        assert_eq!(s.rows.len(), 2);
        assert_eq!(s.rows[0][0], Cell::Text("Wall 1".into()));
        assert_eq!(s.rows[0][2], Cell::Text("Brick 230".into()));
        assert_eq!(s.rows[0][8], Cell::Number(10.11)); // 4 × 3 less a 0.9 × 2.1 door
        assert_eq!(s.totals[0], Cell::Text("2 in total".into()));
        assert_eq!(s.totals[5], Cell::Number(7000.0));
        assert_eq!(s.totals[8], Cell::Number(19.11));
        assert_eq!(s.totals[1], Cell::Text(String::new()));
    }

    #[test]
    fn doors_name_their_host_wall() {
        let s = build_schedule(&sample(), "Doors");
        assert_eq!(s.rows, vec![vec![
            Cell::Text("Door 1".into()), Cell::Text("Ground".into()), Cell::Text("Wall 1".into()),
            Cell::Text("Single flush 900 × 2100".into()), Cell::Number(900.0), Cell::Number(2100.0), Cell::Number(0.0),
        ]]);
        assert!(build_schedule(&sample(), "Windows").rows.is_empty());
    }

    #[test]
    fn materials_are_taken_off_layer_by_layer_unless_painted() {
        let s = build_schedule(&sample(), "Materials");
        let volume = |name: &str| {
            s.rows.iter().find(|r| r[0] == Cell::Text(name.into())).map(|r| r[2].clone())
        };
        assert_eq!(volume("Brick"), Some(Cell::Number(2.022))); // 10.11 m² × 0.2
        assert_eq!(volume("Plaster, \"fine\""), Some(Cell::Number(0.303)));
        assert_eq!(volume("Paint"), Some(Cell::Number(2.07))); // the painted wall, whole: 9 m² × 0.23
        assert_eq!(volume("concrete"), Some(Cell::Number(1.8))); // a floor with no type
        let brick = s.rows.iter().find(|r| r[0] == Cell::Text("Brick".into())).unwrap();
        assert_eq!(brick[3], Cell::Number(3842.0));
        assert_eq!(brick[4], Cell::Number(202.2));
    }

    #[test]
    fn csv_quotes_what_needs_quoting() {
        let csv = schedule_csv(&build_schedule(&sample(), "Materials"));
        assert!(csv.starts_with("Material,Category,Volume (m³),Mass (kg),Cost\r\n"));
        assert!(csv.contains("\"Plaster, \"\"fine\"\"\",Plaster,0.303,394,0\r\n"));
        assert!(csv.ends_with("\r\n"));
    }
}
