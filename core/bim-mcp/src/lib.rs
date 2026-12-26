//! An MCP server for OpenBIM Editor.
//!
//! It speaks the Model Context Protocol over standard input and output (one JSON-RPC message a line), so an AI
//! client such as Claude or Gemini can read a project and change it. Every change goes through the same
//! `bim_core::Editor` the interface uses, so what the client draws is validated, joined and undoable exactly as
//! if it had been drawn by hand.
//!
//! Lengths are metres. Plan positions are `[x, y]` with x to the right and y down the page, as the editor draws.
//! The server only reads and writes files inside the folder it was started for.

use bim_core::model::{Kind, Point, Sel};
use bim_core::Editor;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// The protocol versions this server can speak, newest first.
pub const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// One client's session: the project in hand and where it is kept.
pub struct Server {
    editor: Editor,
    /// The folder files may be read from and written to.
    root: PathBuf,
    /// The project's file, once it has been opened or saved.
    file: Option<PathBuf>,
    /// Counts the changes to the project, so an editor following along knows when to look again.
    version: u64,
    /// Who made the last change: "ai" through a tool, or "editor" through the live link.
    source: &'static str,
    /// Whether it works on a project of the organisation's server, where there are no files to open or save.
    hosted: bool,
    /// The tool an AI client last called, and when.
    called: Option<(String, std::time::Instant)>,
}

/// The tools that work on files, which a hosted project does not have.
pub const FILE_TOOLS: [&str; 4] = ["new_project", "open_project", "save_project", "export_ifc"];
/// The tools that only look, and so leave the project's version as it is.
pub const READ_ONLY: [&str; 4] = ["describe_project", "list_elements", "save_project", "export_ifc"];

/// Whether a page may use the live link: only one served from this machine.
pub fn local_origin(origin: &str) -> bool {
    let Some(rest) = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://")) else { return false };
    let host = if let Some(v6) = rest.strip_prefix('[') { v6.split(']').next().map(|h| format!("[{h}]")).unwrap_or_default() } else { rest.split(':').next().unwrap_or("").to_string() };
    let port_ok = rest[host.len()..].strip_prefix(':').is_none_or(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) && (rest.len() == host.len() || rest[host.len()..].starts_with(':'));
    port_ok && matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

type Args = Map<String, Value>;

impl Server {
    pub fn new(root: PathBuf) -> Self {
        // Ids made here must differ from those of every earlier session that worked on the same file.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let session = format!("m{:x}", (now ^ u128::from(std::process::id())) & 0xFFFF_FFFF_FFFF);
        Server { editor: Editor::new(&session), root, file: None, version: 0, source: "ai", hosted: false, called: None }
    }

    /// The same tools on a project that is kept elsewhere: no tool touches a file.
    pub fn hosted() -> Self {
        Server { hosted: true, ..Server::new(PathBuf::new()) }
    }

    /// The project in hand, for the server that keeps it.
    pub fn editor(&mut self) -> &mut Editor {
        &mut self.editor
    }

    /// Run one tool: what it says back, or why it could not.
    pub fn run(&mut self, name: &str, args: &Map<String, Value>) -> Result<String, String> {
        if self.hosted && FILE_TOOLS.contains(&name) {
            return Err(format!("There is no tool called {name}."));
        }
        self.call(name, args)
    }

    /// Where the project stands, for an editor following along.
    pub fn live_state(&self) -> Value {
        let agent = self.called.as_ref().map(|(tool, at)| json!({ "tool": tool, "looks": READ_ONLY.contains(&tool.as_str()), "ago": at.elapsed().as_millis() as u64 }));
        json!({ "version": self.version, "source": self.source, "name": self.editor.project.name, "agent": agent })
    }

    pub fn project_json(&self) -> String {
        serde_json::to_string(&self.editor.project).unwrap_or_default()
    }

    /// Take the project as the editor now has it, so the next tool call works on what is on screen.
    /// Returns the version it now stands at. The same project again changes nothing.
    pub fn take_from_editor(&mut self, json: &str) -> Result<u64, String> {
        let project = bim_core::parse::parse_project(json)?;
        if project != self.editor.project {
            self.editor.load(project);
            self.version += 1;
            self.source = "editor";
        }
        Ok(self.version)
    }

    /// Answer one JSON-RPC message. A notification has no answer.
    pub fn handle(&mut self, message: &Value) -> Option<Value> {
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let result = match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let version = if VERSIONS.contains(&asked) { asked } else { VERSIONS[0] };
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "openbim-editor", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Tools to read and change an OpenBIM Editor project (.bim.json). Lengths are metres. Plan positions are [x, y], x to the right and y down the page. Start with open_project or new_project, call describe_project to see ids, make changes, then save_project. Every change can be undone with undo."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let empty = Map::new();
                let args = params.get("arguments").and_then(Value::as_object).unwrap_or(&empty);
                self.called = Some((name.to_string(), std::time::Instant::now()));
                Ok(match self.call(name, args) {
                    Ok(text) => {
                        if !READ_ONLY.contains(&name) {
                            self.version += 1;
                            self.source = "ai";
                        }
                        json!({ "content": [{ "type": "text", "text": text }], "isError": false })
                    }
                    Err(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": true }),
                })
            }
            _ if id.is_none() => return None,
            _ => Err(json!({ "code": -32601, "message": format!("Unknown method: {method}") })),
        };
        let id = id?;
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
        })
    }

    /// A path the client gave, kept inside the server's folder.
    fn path(&self, given: &str) -> Result<PathBuf, String> {
        let joined = if Path::new(given).is_absolute() { PathBuf::from(given) } else { self.root.join(given) };
        let root = self.root.canonicalize().map_err(|e| format!("The server's folder cannot be read: {e}"))?;
        // The file may not exist yet, so it is its folder that has to be inside.
        let folder = joined.parent().unwrap_or(Path::new(".")).canonicalize().map_err(|_| format!("The folder of {given} does not exist."))?;
        if !folder.starts_with(&root) {
            return Err(format!("{given} is outside the folder this server was started for ({}).", root.display()));
        }
        let name = joined.file_name().ok_or_else(|| format!("{given} is not a file."))?;
        Ok(folder.join(name))
    }

    fn level(&self, args: &Args) -> Result<String, String> {
        match args.get("level").and_then(Value::as_str) {
            Some(given) => self
                .editor
                .project
                .levels
                .iter()
                .find(|l| l.id == given || l.name.eq_ignore_ascii_case(given))
                .map(|l| l.id.clone())
                .ok_or_else(|| format!("There is no level \"{given}\". Levels: {}.", self.editor.project.levels.iter().map(|l| format!("{} ({})", l.name, l.id)).collect::<Vec<_>>().join(", "))),
            // With one level, or none named, it is the lowest.
            None => {
                let mut levels: Vec<_> = self.editor.project.levels.iter().collect();
                levels.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
                levels.first().map(|l| l.id.clone()).ok_or_else(|| "The project has no levels.".to_string())
            }
        }
    }

    /// One element as JSON, by kind and id.
    fn element(&self, sel: &Sel) -> Result<Value, String> {
        let project = serde_json::to_value(&self.editor.project).map_err(|e| e.to_string())?;
        project
            .get(format!("{}s", sel.kind.word()))
            .and_then(Value::as_array)
            .and_then(|list| list.iter().find(|e| e.get("id").and_then(Value::as_str) == Some(&sel.id)))
            .cloned()
            .ok_or_else(|| format!("There is no {} with the id {}.", sel.kind.word(), sel.id))
    }

    fn call(&mut self, name: &str, args: &Args) -> Result<String, String> {
        match name {
            "new_project" => {
                self.editor.reset();
                self.file = None;
                if let Some(name) = args.get("name").and_then(Value::as_str) {
                    self.editor.set_name(name);
                }
                let level = &self.editor.project.levels[0];
                Ok(format!("A new, empty project with one level, \"{}\" (id {}).", level.name, level.id))
            }
            "open_project" => {
                let path = self.path(text(args, "path")?)?;
                let json = std::fs::read_to_string(&path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
                let project = bim_core::parse::parse_project(&json)?;
                self.editor.load(project);
                self.file = Some(path);
                Ok(format!("Opened. {}", self.summary()))
            }
            "save_project" => {
                let path = match args.get("path").and_then(Value::as_str) {
                    Some(given) => self.path(given)?,
                    None => self.file.clone().ok_or("This project has no file yet: give a path.")?,
                };
                let json = serde_json::to_string_pretty(&self.editor.project).map_err(|e| e.to_string())?;
                std::fs::write(&path, json).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
                self.file = Some(path.clone());
                Ok(format!("Saved to {}.", path.display()))
            }
            "export_ifc" => {
                let path = self.path(text(args, "path")?)?;
                let stamp = args.get("time").and_then(Value::as_str).unwrap_or("2026-01-01T00:00:00");
                let ifc = bim_core::ifc::to_ifc(&self.editor.project, stamp, 1);
                std::fs::write(&path, &ifc).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
                Ok(format!("Exported IFC4 to {} ({} entities).", path.display(), ifc.lines().filter(|l| l.starts_with('#')).count()))
            }
            "describe_project" => Ok(serde_json::to_string_pretty(&self.describe()).unwrap_or_default()),
            "list_elements" => {
                let kind = kind(text(args, "kind")?)?;
                let level = args.get("level").is_some().then(|| self.level(args)).transpose()?;
                let project = serde_json::to_value(&self.editor.project).map_err(|e| e.to_string())?;
                let list: Vec<&Value> = project
                    .get(format!("{}s", kind.word()))
                    .and_then(Value::as_array)
                    .map(|l| l.iter().filter(|e| level.as_deref().is_none_or(|id| e.get("levelId").and_then(Value::as_str).is_none_or(|l| l == id))).collect())
                    .unwrap_or_default();
                Ok(serde_json::to_string_pretty(&list).unwrap_or_default())
            }
            "add_level" => {
                let id = self.editor.add_level();
                let at = self.editor.project.levels.iter().position(|l| l.id == id).ok_or("The level was not added.")?;
                let mut level = self.editor.project.levels[at].clone();
                if let Some(name) = args.get("name").and_then(Value::as_str) {
                    level.name = name.to_string();
                }
                if let Some(elevation) = args.get("elevation").and_then(Value::as_f64) {
                    level.elevation = elevation;
                }
                if let Some(height) = args.get("height").and_then(Value::as_f64).filter(|h| *h > 0.0) {
                    level.height = height;
                }
                self.editor.project.levels[at] = level.clone();
                Ok(format!("Added the level \"{}\" (id {}) at {} m, {} m high.", level.name, level.id, level.elevation, level.height))
            }
            "add_walls" => {
                let level = self.level(args)?;
                let mut points = points(args, "points")?;
                if points.len() < 2 {
                    return Err("Give at least two points.".into());
                }
                if args.get("closed").and_then(Value::as_bool) == Some(true) && points.len() > 2 {
                    points.push(points[0]);
                }
                let ty = args.get("type").and_then(Value::as_str);
                if let Some(ty) = ty {
                    if !self.editor.project.types.iter().any(|t| t.id == ty && t.kind == "wall") {
                        return Err(format!("There is no wall type \"{ty}\". Wall types: {}.", self.type_ids("wall")));
                    }
                }
                // One undo step for the whole run of walls.
                self.editor.begin_batch();
                let ids: Vec<String> = points.windows(2).filter(|p| (p[0].x - p[1].x).hypot(p[0].y - p[1].y) > 0.001).map(|p| self.editor.add_wall(&level, p[0], p[1], ty)).collect();
                self.editor.end_batch();
                Ok(format!("Added {} wall(s): {}.", ids.len(), ids.join(", ")))
            }
            "add_door" | "add_window" => {
                let what = if name == "add_door" { "door" } else { "window" };
                let wall = text(args, "wall")?;
                let offset = number(args, "offset")?;
                let length = self.editor.project.wall(wall).map(|w| w.length()).ok_or_else(|| format!("There is no wall with the id {wall}."))?;
                let ty = args.get("type").and_then(Value::as_str);
                self.editor.begin_batch();
                let made = self.editor.add_opening(wall, what, offset, ty);
                let result = match made {
                    Some(id) => {
                        // A size of its own, where one was given.
                        let sizes: Args = ["width", "height", "sill"].iter().filter_map(|k| args.get(*k).filter(|v| v.is_number()).map(|v| (k.to_string(), v.clone()))).collect();
                        let sized = if sizes.is_empty() { Ok(()) } else { self.change(&Sel::new(Kind::Opening, id.clone()), &sizes) };
                        sized.map(|()| format!("Added a {what} (id {id}) in wall {wall}, centred {offset} m from its start (the wall is {length:.3} m long)."))
                    }
                    None => Err(format!("No {what} was added: there is no such {what} type. Types: {}.", self.editor.project.opening_types.iter().filter(|t| t.kind == what).map(|t| t.id.as_str()).collect::<Vec<_>>().join(", "))),
                };
                self.editor.end_batch();
                result
            }
            "add_slab" => {
                let level = self.level(args)?;
                let what = args.get("kind").and_then(Value::as_str).unwrap_or("floor");
                if !["floor", "roof", "ceiling"].contains(&what) {
                    return Err("kind must be floor, roof or ceiling.".into());
                }
                let points = points(args, "points")?;
                if points.len() < 3 {
                    return Err("Give at least three points for its boundary.".into());
                }
                let id = self.editor.add_slab(&level, what, points, None);
                Ok(format!("Added a {what} (id {id})."))
            }
            "add_room" => {
                let level = self.level(args)?;
                let at = point(args.get("at").ok_or("Give at: a point inside the room, [x, y].")?)?;
                let id = self.editor.add_room_at(&level, at)?;
                if let Some(name) = args.get("name").and_then(Value::as_str) {
                    let mut changes = Map::new();
                    changes.insert("name".into(), json!(name));
                    self.change(&Sel::new(Kind::Room, id.clone()), &changes)?;
                }
                let area = self.editor.project.rooms.iter().find(|r| r.id == id).map_or(0.0, |r| bim_core::geometry::polygon_area(&r.points));
                Ok(format!("Added a room (id {id}) of {area:.2} m²."))
            }
            "add_column" => {
                let level = self.level(args)?;
                let at = point(args.get("at").ok_or("Give at: [x, y].")?)?;
                Ok(format!("Added a column (id {}).", self.editor.add_column(&level, at)))
            }
            "add_stair" => {
                let level = self.level(args)?;
                let (a, b) = (point(args.get("from").ok_or("Give from: [x, y], the foot of the stair.")?)?, point(args.get("to").ok_or("Give to: [x, y], its top.")?)?);
                Ok(format!("Added a stair (id {}).", self.editor.add_stair(&level, a, b)))
            }
            "update_element" => {
                let sel = Sel::new(kind(text(args, "kind")?)?, text(args, "id")?);
                let changes = args.get("changes").and_then(Value::as_object).ok_or("Give changes: an object of the fields to set.")?;
                self.change(&sel, changes)?;
                Ok(format!("Changed. It is now: {}", self.element(&sel)?))
            }
            "delete_elements" => {
                let sels = sels(args)?;
                let missing: Vec<String> = sels.iter().filter(|s| !self.editor.project.has(s)).map(|s| format!("{} {}", s.kind.word(), s.id)).collect();
                if !missing.is_empty() {
                    return Err(format!("Nothing was deleted: not in the project: {}.", missing.join(", ")));
                }
                self.editor.delete(&sels);
                Ok(format!("Deleted {} element(s). Doors and windows of a deleted wall go with it.", sels.len()))
            }
            "undo" => Ok(if self.editor.undo() { "Undone.".into() } else { "There is nothing to undo.".into() }),
            "redo" => Ok(if self.editor.redo() { "Redone.".into() } else { "There is nothing to redo.".into() }),
            _ => Err(format!("There is no tool called {name}.")),
        }
    }

    /// Set some fields of an element, through the editor so that it is checked and can be undone.
    fn change(&mut self, sel: &Sel, changes: &Args) -> Result<(), String> {
        let mut element = self.element(sel)?;
        let fields = element.as_object_mut().ok_or("That element cannot be changed.")?;
        for (key, value) in changes {
            if key == "id" {
                return Err("An element's id cannot be changed.".into());
            }
            if value.is_null() {
                fields.remove(key);
            } else {
                fields.insert(key.clone(), value.clone());
            }
        }
        self.editor.put(sel, &element.to_string())
    }

    fn type_ids(&self, kind: &str) -> String {
        self.editor.project.types.iter().filter(|t| t.kind == kind).map(|t| format!("{} ({})", t.id, t.name)).collect::<Vec<_>>().join(", ")
    }

    fn summary(&self) -> String {
        let p = &self.editor.project;
        format!("\"{}\": {} level(s), {} wall(s), {} door(s) and window(s), {} slab(s), {} room(s).", p.name, p.levels.len(), p.walls.len(), p.openings.len(), p.slabs.len(), p.rooms.len())
    }

    /// The project in the few words a client needs to plan a change: levels, then each level's walls, openings,
    /// rooms and slabs with their ids and where they are.
    fn describe(&self) -> Value {
        let p = &self.editor.project;
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let mut levels: Vec<_> = p.levels.iter().collect();
        levels.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
        let levels: Vec<Value> = levels
            .iter()
            .map(|level| {
                let walls: Vec<Value> = p
                    .walls
                    .iter()
                    .filter(|w| w.level_id == level.id)
                    .map(|w| {
                        let openings: Vec<Value> = p
                            .openings
                            .iter()
                            .filter(|o| o.wall_id == w.id)
                            .map(|o| json!({ "id": o.id, "kind": o.kind, "offset": round(o.offset), "width": round(o.width), "height": round(o.height), "sill": round(o.sill) }))
                            .collect();
                        json!({ "id": w.id, "from": [round(w.ax), round(w.ay)], "to": [round(w.bx), round(w.by)], "length": round(w.length()), "thickness": round(w.thickness), "height": round(w.height), "type": w.type_id, "openings": openings })
                    })
                    .collect();
                let rooms: Vec<Value> = p.rooms.iter().filter(|r| r.level_id == level.id).map(|r| json!({ "id": r.id, "name": r.name, "area": round(bim_core::geometry::polygon_area(&r.points)), "points": r.points.iter().map(|q| json!([round(q.x), round(q.y)])).collect::<Vec<_>>() })).collect();
                let slabs: Vec<Value> = p.slabs.iter().filter(|s| s.level_id == level.id).map(|s| json!({ "id": s.id, "kind": s.kind, "area": round(bim_core::geometry::polygon_area(&s.points)) })).collect();
                json!({ "id": level.id, "name": level.name, "elevation": level.elevation, "height": level.height, "walls": walls, "rooms": rooms, "slabs": slabs,
                    "columns": p.columns.iter().filter(|c| c.level_id == level.id).count(), "stairs": p.stairs.iter().filter(|s| s.level_id == level.id).count() })
            })
            .collect();
        json!({
            "name": p.name,
            "file": self.file.as_ref().map(|f| f.display().to_string()),
            "units": "metres; plan positions are [x, y], x right and y down the page",
            "wallTypes": p.types.iter().filter(|t| t.kind == "wall").map(|t| json!({ "id": t.id, "name": t.name })).collect::<Vec<_>>(),
            "openingTypes": p.opening_types.iter().map(|t| json!({ "id": t.id, "kind": t.kind, "name": t.name, "width": t.width, "height": t.height, "sill": t.sill })).collect::<Vec<_>>(),
            "levels": levels,
        })
    }
}

fn text<'a>(args: &'a Args, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| format!("Give {key}."))
}

fn number(args: &Args, key: &str) -> Result<f64, String> {
    args.get(key).and_then(Value::as_f64).filter(|n| n.is_finite()).ok_or_else(|| format!("Give {key}: a number."))
}

fn kind(word: &str) -> Result<Kind, String> {
    serde_json::from_value(json!(word.to_ascii_lowercase())).map_err(|_| format!("\"{word}\" is not a kind of element. Kinds: wall, opening, slab, column, stair, room, railing, ramp, component, member, footing, grid, dimension, text."))
}

/// A plan position: `[x, y]` or `{"x": .., "y": ..}`, in metres.
fn point(value: &Value) -> Result<Point, String> {
    let pair = match value {
        Value::Array(a) if a.len() == 2 => a[0].as_f64().zip(a[1].as_f64()),
        Value::Object(o) => o.get("x").and_then(Value::as_f64).zip(o.get("y").and_then(Value::as_f64)),
        _ => None,
    };
    pair.filter(|(x, y)| x.is_finite() && y.is_finite() && x.abs() < 1e5 && y.abs() < 1e5).map(|(x, y)| Point { x, y }).ok_or_else(|| format!("{value} is not a position: give [x, y] in metres."))
}

fn points(args: &Args, key: &str) -> Result<Vec<Point>, String> {
    args.get(key).and_then(Value::as_array).ok_or_else(|| format!("Give {key}: a list of [x, y] positions."))?.iter().map(point).collect()
}

fn sels(args: &Args) -> Result<Vec<Sel>, String> {
    let list = args.get("elements").and_then(Value::as_array).filter(|l| !l.is_empty()).ok_or("Give elements: a list of {kind, id}.")?;
    list.iter()
        .map(|e| {
            let word = e.get("kind").and_then(Value::as_str).ok_or("Each element needs a kind.")?;
            let id = e.get("id").and_then(Value::as_str).ok_or("Each element needs an id.")?;
            Ok(Sel::new(kind(word)?, id))
        })
        .collect()
}

/// The tools, as the protocol lists them.
pub fn tools() -> Value {
    let position = json!({ "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "[x, y] in metres; x to the right, y down the page" });
    let level = json!({ "type": "string", "description": "A level's id or name. Left out: the lowest level." });
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| json!({ "name": name, "description": description, "inputSchema": { "type": "object", "properties": properties, "required": required } });
    json!([
        tool("new_project", "Start a new, empty project with one level. Discards the project in hand unless it was saved.", json!({ "name": { "type": "string" } }), &[]),
        tool("open_project", "Open a project file (.bim.json) from the server's folder.", json!({ "path": { "type": "string" } }), &["path"]),
        tool("save_project", "Save the project. Without a path, to the file it was opened from or last saved to.", json!({ "path": { "type": "string" } }), &[]),
        tool("export_ifc", "Write the project as an IFC4 file, which Revit and other BIM programs open.", json!({ "path": { "type": "string" } }), &["path"]),
        tool("describe_project", "The project in brief: levels, and each level's walls (with their doors and windows), rooms and slabs, with ids, positions and sizes. Call it before changing anything, and after, to check.", json!({}), &[]),
        tool("list_elements", "Every element of one kind in full, as the project file holds them.", json!({ "kind": { "type": "string", "description": "wall, opening, slab, column, stair, room, railing, ramp, component, member, footing, grid, dimension or text" }, "level": level }), &["kind"]),
        tool("add_level", "Add a level above the highest one.", json!({ "name": { "type": "string" }, "elevation": { "type": "number", "description": "metres" }, "height": { "type": "number", "description": "storey height in metres" } }), &[]),
        tool("add_walls", "Draw walls through a run of points, one wall between each pair. Walls that meet at a point join. With closed, the last point is joined back to the first, which makes a room's outline.", json!({ "level": level, "points": { "type": "array", "items": position, "minItems": 2 }, "closed": { "type": "boolean" }, "type": { "type": "string", "description": "A wall type's id, from describe_project. Left out: the project's first wall type." } }), &["points"]),
        tool("add_door", "Place a door in a wall. offset is the distance in metres from the wall's start (its 'from' point) to the door's centre.", json!({ "wall": { "type": "string" }, "offset": { "type": "number" }, "type": { "type": "string" }, "width": { "type": "number" }, "height": { "type": "number" } }), &["wall", "offset"]),
        tool("add_window", "Place a window in a wall. offset is the distance in metres from the wall's start to the window's centre.", json!({ "wall": { "type": "string" }, "offset": { "type": "number" }, "type": { "type": "string" }, "width": { "type": "number" }, "height": { "type": "number" }, "sill": { "type": "number" } }), &["wall", "offset"]),
        tool("add_slab", "Add a floor, roof or ceiling with this boundary.", json!({ "level": level, "kind": { "type": "string", "enum": ["floor", "roof", "ceiling"] }, "points": { "type": "array", "items": position, "minItems": 3 } }), &["points"]),
        tool("add_room", "Make a room from the walls that enclose a point, and name it.", json!({ "level": level, "at": position, "name": { "type": "string" } }), &["at"]),
        tool("add_column", "Place a column.", json!({ "level": level, "at": position }), &["at"]),
        tool("add_stair", "Add a straight stair from its foot to its top.", json!({ "level": level, "from": position, "to": position }), &["from", "to"]),
        tool("update_element", "Set fields of one element, such as a wall's ax, ay, bx, by, height or thickness, an opening's offset or width, or a room's name. See list_elements for an element's fields. A field set to null is cleared.", json!({ "kind": { "type": "string" }, "id": { "type": "string" }, "changes": { "type": "object" } }), &["kind", "id", "changes"]),
        tool("delete_elements", "Delete elements. A wall's doors and windows go with it.", json!({ "elements": { "type": "array", "items": { "type": "object", "properties": { "kind": { "type": "string" }, "id": { "type": "string" } }, "required": ["kind", "id"] }, "minItems": 1 } }), &["elements"]),
        tool("undo", "Undo the last change.", json!({}), &[]),
        tool("redo", "Redo the change last undone.", json!({}), &[]),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(server: &mut Server, name: &str, arguments: Value) -> (String, bool) {
        let answer = server.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })).unwrap();
        let result = &answer["result"];
        (result["content"][0]["text"].as_str().unwrap().to_string(), result["isError"].as_bool().unwrap())
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bim-mcp-test-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn says_what_it_is_and_lists_its_tools() {
        let mut server = Server::new(folder("hello"));
        let hello = server.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } })).unwrap();
        assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(hello["result"]["serverInfo"]["name"], "openbim-editor");
        // A notification has no answer; an unknown request has an error.
        assert!(server.handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
        assert_eq!(server.handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "nope" })).unwrap()["error"]["code"], -32601);
        let list = server.handle(&json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" })).unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        assert!(tools.len() >= 15 && tools.iter().all(|t| t["inputSchema"]["type"] == "object" && t["description"].as_str().is_some_and(|d| !d.is_empty())));
    }

    #[test]
    fn draws_a_room_with_a_door_saves_it_and_reads_it_back() {
        let dir = folder("room");
        let mut server = Server::new(dir.clone());
        call(&mut server, "new_project", json!({ "name": "Test" }));
        let (walls, failed) = call(&mut server, "add_walls", json!({ "points": [[0, 0], [4, 0], [4, 3], [0, 3]], "closed": true }));
        assert!(!failed && walls.starts_with("Added 4 wall(s)"), "{walls}");
        let first = server.editor.project.walls[0].id.clone();
        let (door, failed) = call(&mut server, "add_door", json!({ "wall": first, "offset": 2.0, "width": 1.0 }));
        assert!(!failed, "{door}");
        assert!((server.editor.project.openings[0].width - 1.0).abs() < 1e-9);
        let (room, failed) = call(&mut server, "add_room", json!({ "at": [2, 1.5], "name": "Bedroom" }));
        assert!(!failed && server.editor.project.rooms[0].name == "Bedroom", "{room}");
        // It describes what is there, with ids to act on.
        let (described, _) = call(&mut server, "describe_project", json!({}));
        let described: Value = serde_json::from_str(&described).unwrap();
        assert_eq!(described["levels"][0]["walls"].as_array().unwrap().len(), 4);
        assert_eq!(described["levels"][0]["walls"][0]["openings"][0]["kind"], "door");
        // A change through update_element, then one undo takes it back.
        let (changed, failed) = call(&mut server, "update_element", json!({ "kind": "wall", "id": first, "changes": { "height": 3.6 } }));
        assert!(!failed && (server.editor.project.walls[0].height - 3.6).abs() < 1e-9, "{changed}");
        call(&mut server, "undo", json!({}));
        assert!((server.editor.project.walls[0].height - 3.6).abs() > 1e-6);
        // Saved, opened again and exported.
        assert!(!call(&mut server, "save_project", json!({ "path": "room.bim.json" })).1);
        let mut again = Server::new(dir.clone());
        let (opened, failed) = call(&mut again, "open_project", json!({ "path": "room.bim.json" }));
        assert!(!failed && opened.contains("4 wall(s)"), "{opened}");
        assert!(!call(&mut again, "export_ifc", json!({ "path": "room.ifc" })).1);
        assert!(std::fs::read_to_string(dir.join("room.ifc")).unwrap().contains("=IFCDOOR("));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_editor_can_follow_along_and_hand_its_project_back() {
        let mut server = Server::new(folder("live"));
        assert_eq!(server.live_state()["version"], 0);
        assert!(server.live_state()["agent"].is_null(), "no AI client has called yet");
        call(&mut server, "add_walls", json!({ "points": [[0, 0], [4, 0]] }));
        assert_eq!(server.live_state()["version"], 1);
        assert!(server.live_state()["agent"]["ago"].as_u64().is_some_and(|ms| ms < 5000), "an AI client was just at work");
        assert_eq!(server.live_state()["source"], "ai");
        // Looking changes nothing.
        call(&mut server, "describe_project", json!({}));
        assert_eq!(server.live_state()["version"], 1);
        // The editor hands back the same project: nothing changes. A different one: the server takes it.
        let same = server.project_json();
        assert_eq!(server.take_from_editor(&same).unwrap(), 1);
        let mut other: Value = serde_json::from_str(&same).unwrap();
        other["name"] = json!("Renamed on screen");
        assert_eq!(server.take_from_editor(&other.to_string()).unwrap(), 2);
        assert_eq!(server.live_state()["source"], "editor");
        assert_eq!(server.live_state()["name"], "Renamed on screen");
        assert!(server.take_from_editor("{}").is_err());
        // Only a page on this machine may use the link.
        for ok in ["http://localhost:5184", "http://127.0.0.1:5173", "http://localhost", "http://[::1]:8080"] {
            assert!(local_origin(ok), "{ok}");
        }
        for no in ["https://example.com", "http://localhost.example.com", "http://127.0.0.1.evil.test:80", "null", "http://localhost:80@evil.test", ""] {
            assert!(!local_origin(no), "{no}");
        }
    }

    #[test]
    fn refuses_what_it_should() {
        let dir = folder("refuse");
        let mut server = Server::new(dir.clone());
        // A file outside its folder.
        let (outside, failed) = call(&mut server, "save_project", json!({ "path": "../escaped.bim.json" }));
        assert!(failed && outside.contains("outside"), "{outside}");
        // Things that are not there, said in words.
        assert!(call(&mut server, "add_door", json!({ "wall": "nope", "offset": 1 })).1);
        assert!(call(&mut server, "add_walls", json!({ "points": [[0, 0], [1, 0]], "level": "Mezzanine" })).1);
        assert!(call(&mut server, "delete_elements", json!({ "elements": [{ "kind": "wall", "id": "nope" }] })).1);
        assert!(call(&mut server, "update_element", json!({ "kind": "wall", "id": "nope", "changes": {} })).1);
        assert!(call(&mut server, "add_room", json!({ "at": [50, 50] })).1, "a point no walls enclose");
        assert!(call(&mut server, "no_such_tool", json!({})).1);
        std::fs::remove_dir_all(dir).ok();
    }
}
