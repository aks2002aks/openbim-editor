//! An MCP server for OpenBIM Editor.
//!
//! It speaks the Model Context Protocol over standard input and output (one JSON-RPC message a line), so an AI
//! client such as Claude or Gemini can read a project and change it. Every change goes through the same
//! `bim_core::Editor` the interface uses, so what the client draws is validated, joined and undoable exactly as
//! if it had been drawn by hand.
//!
//! Lengths are metres. Plan positions are `[x, y]` with x to the right and y down the page, as the editor draws.
//! The server only reads and writes files inside the folder it was started for.

mod fields;
mod picture;

use base64::Engine as _;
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
pub const READ_ONLY: [&str; 7] = ["describe_project", "list_elements", "list_library", "describe_fields", "view_project", "save_project", "export_ifc"];
/// What every client is told first: it works here, and not in the editor's window.
pub const ONLY_HERE: &str = "Do all of your work with these tools. Do not open the editor in a browser or drive its window: the person has it open and sees each change as you make it. To look at the model use view_project, for materials and furniture list_library, and for what can be set on an element describe_fields.";

/// What a tool said, as the protocol sends it. A picture goes as a picture.
pub fn content(tool: &str, said: &str) -> Value {
    if tool == "view_project" {
        if let Some((words, data)) = said.split_once('\0') {
            return json!([{ "type": "image", "data": data, "mimeType": "image/png" }, { "type": "text", "text": words }]);
        }
    }
    json!([{ "type": "text", "text": said }])
}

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
                    "instructions": format!("{} {ONLY_HERE}", "Tools to read and change an OpenBIM Editor project (.bim.json). Lengths are metres. Plan positions are [x, y], x to the right and y down the page. Start with open_project or new_project, call describe_project to see ids, make changes, then save_project. Every change can be undone with undo.")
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
                        json!({ "content": content(name, &text), "isError": false })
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
            "list_library" => self.library(args),
            "describe_fields" => {
                let kind = text(args, "kind")?.to_ascii_lowercase();
                fields::describe(&kind).map(|v| serde_json::to_string_pretty(&v).unwrap_or_default()).ok_or_else(|| format!("There is no kind \"{kind}\". {KINDS}"))
            }
            "view_project" => self.view(args),
            "add_elements" => {
                let list = args.get("elements").and_then(Value::as_array).filter(|l| !l.is_empty()).ok_or("Give elements: a list of what to add.")?;
                let level = args.get("level").cloned();
                let mut made = vec![];
                self.all_or_nothing(list, |server, one| {
                    let mut one = one.clone();
                    if let (None, Some(level)) = (one.get("level"), &level) {
                        one.insert("level".into(), level.clone());
                    }
                    made.push(server.add(&one)?);
                    Ok(())
                })?;
                Ok(format!("Added {}: {}.", made.len(), made.iter().map(|s| format!("{} {}", s.kind.word(), s.id)).collect::<Vec<_>>().join(", ")))
            }
            "update_elements" => {
                let list = args.get("elements").and_then(Value::as_array).filter(|l| !l.is_empty()).ok_or("Give elements: a list of {kind, id, changes}.")?;
                self.all_or_nothing(list, |server, one| {
                    let sel = Sel::new(kind(text(one, "kind")?)?, text(one, "id")?);
                    server.change(&sel, one.get("changes").and_then(Value::as_object).ok_or("Give changes: an object of the fields to set.")?)
                })?;
                Ok(format!("Changed {} element(s).", list.len()))
            }
            "copy_to_levels" => {
                let from = args.get("from_level").map(|l| self.level(&one_arg("level", l))).transpose()?;
                let sels = match (args.get("elements").is_some(), &from) {
                    (true, _) => sels(args)?,
                    (false, Some(level)) => self.on_level(level)?,
                    _ => return Err("Give elements, or from_level for everything on a level.".into()),
                };
                let gone: Vec<&str> = sels.iter().filter(|s| !self.editor.project.has(s)).map(|s| s.id.as_str()).collect();
                if !gone.is_empty() {
                    return Err(format!("Nothing was copied: not in the project: {}.", gone.join(", ")));
                }
                let to = args.get("to_levels").and_then(Value::as_array).filter(|l| !l.is_empty()).ok_or("Give to_levels: a list of levels.")?.iter().map(|l| self.level(&one_arg("level", l))).collect::<Result<Vec<_>, _>>()?;
                if from.as_ref().is_some_and(|f| to.contains(f)) {
                    return Err("A level cannot be copied onto itself.".into());
                }
                self.editor.begin_batch();
                self.editor.copy(&sels, from.as_deref().unwrap_or(""));
                let counts: Vec<String> = to.iter().map(|l| (l, self.editor.paste(l))).collect::<Vec<_>>().iter().map(|(l, made)| format!("{} on {}", made.len(), self.editor.project.level(l).map_or("", |l| l.name.as_str()))).collect();
                self.editor.end_batch();
                Ok(format!("Copied: {}. Doors and windows went with their walls.", counts.join(", ")))
            }
            "repeat_around" => {
                let (sels, centre) = (sels(args)?, point(args.get("centre").ok_or("Give centre: [x, y].")?)?);
                let count = args.get("count").and_then(Value::as_u64).filter(|n| (2..=360).contains(n)).ok_or("Give count: 2 to 360, the first one included.")?;
                let made = self.editor.array_radial(&sels, centre, count as u32, args.get("degrees").and_then(Value::as_f64).unwrap_or(360.0));
                if made.is_empty() {
                    return Err("Nothing was copied: the elements are not in the project, or are pinned.".into());
                }
                Ok(format!("Added {}: {}.", made.len(), made.iter().map(|s| format!("{} {}", s.kind.word(), s.id)).collect::<Vec<_>>().join(", ")))
            }
            "set_material" => {
                let named = text(args, "name")?;
                let id = args.get("id").and_then(Value::as_str).map_or_else(|| named.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-"), str::to_string);
                if id.is_empty() {
                    return Err("Give an id for this material.".into());
                }
                let had = self.editor.project.materials.iter().find(|m| m.id == id).map(serde_json::to_value).transpose().map_err(|e| e.to_string())?;
                let mut next = had.unwrap_or_else(|| json!({ "id": id, "color": 0xcccccc }));
                for (key, value) in args.iter().filter(|(k, _)| k.as_str() != "id") {
                    if !fields::names("material").contains(key) {
                        return Err(format!("A material has no field \"{key}\". Fields: {}.", fields::names("material").join(", ")));
                    }
                    next[key.as_str()] = match value.as_str().and_then(|v| v.strip_prefix('#')) {
                        Some(hex) if key == "color" && hex.len() == 6 => json!(u32::from_str_radix(hex, 16).map_err(|_| "Give color as #rrggbb.")?),
                        _ => value.clone(),
                    };
                }
                self.editor.put_material(&next.to_string())?;
                Ok(format!("The material {id} is there. Use it as materialId."))
            }
            "update_level" => {
                let id = self.level(&one_arg("level", args.get("level").ok_or("Give level: its id or name.")?))?;
                let mut level = self.editor.project.level(&id).cloned().ok_or("There is no such level.")?;
                if let Some(name) = args.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) {
                    level.name = name.into();
                }
                if args.get("elevation").is_some() {
                    level.elevation = number(args, "elevation")?;
                }
                if args.get("height").is_some() {
                    level.height = number(args, "height").ok().filter(|h| *h > 0.0).ok_or("A level's height is above zero.")?;
                }
                self.editor.put_level(&id, &serde_json::to_string(&level).map_err(|e| e.to_string())?)?;
                Ok(format!("The level \"{}\" (id {id}) is at {} m, {} m high. Walls that stood on it kept their own height unless tied to a level.", level.name, level.elevation, level.height))
            }
            "delete_level" => {
                let id = self.level(&one_arg("level", args.get("level").ok_or("Give level: its id or name.")?))?;
                let name = self.editor.project.level(&id).map_or(String::new(), |l| l.name.clone());
                self.editor.delete_level(&id)?;
                Ok(format!("Deleted the level \"{name}\" (id {id}). Nothing was on it."))
            }
            "set_system" => {
                let name = text(args, "name")?;
                let mut systems = serde_json::to_value(&self.editor.project.systems).map_err(|e| e.to_string())?;
                let list = systems.as_array_mut().ok_or("The systems cannot be read.")?;
                let id = args.get("id").and_then(Value::as_str).map_or_else(|| list.iter().find(|s| s["name"] == name).and_then(|s| s["id"].as_str()).map_or_else(|| format!("system-{}", name.to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-")), str::to_string), str::to_string);
                let at = list.iter().position(|s| s["id"] == id.as_str());
                let mut next = at.map_or_else(|| json!({ "id": id, "kind": "", "design": 0.0 }), |i| list[i].clone());
                next["name"] = json!(name);
                if let Some(kind) = args.get("kind") {
                    next["kind"] = kind.clone();
                }
                if args.get("design").is_some() {
                    next["design"] = json!(number(args, "design")?);
                }
                if !SYSTEMS.contains(&next["kind"].as_str().unwrap_or("")) {
                    return Err(format!("Give kind: {}.", SYSTEMS.join(", ")));
                }
                match at {
                    Some(i) => list[i] = next,
                    None => list.push(next),
                }
                let members = if args.get("elements").is_some() { sels(args)? } else { vec![] };
                if let Some(gone) = members.iter().find(|s| !self.editor.project.has(s)) {
                    return Err(format!("Nothing was changed: there is no {} {}.", gone.kind.word(), gone.id));
                }
                self.editor.begin_batch();
                let done = self.editor.put_systems(&systems.to_string()).and_then(|()| if members.is_empty() { Ok(()) } else { self.editor.set_data(&members, "system", &json!(id).to_string()) });
                self.editor.end_batch();
                done.map(|()| format!("The system \"{name}\" (id {id}) is there; {} element(s) were put in it.", members.len()))
            }
            "undo" => Ok(if self.editor.undo() { "Undone.".into() } else { "There is nothing to undo.".into() }),
            "redo" => Ok(if self.editor.redo() { "Redone.".into() } else { "There is nothing to redo.".into() }),
            _ => Err(format!("There is no tool called {name}.")),
        }
    }

    /// Do something for each of a list as one step, or for none of them if one cannot be done.
    fn all_or_nothing(&mut self, list: &[Value], mut each: impl FnMut(&mut Self, &Args) -> Result<(), String>) -> Result<(), String> {
        if list.len() > 1000 {
            return Err("At most 1000 at a time.".into());
        }
        self.editor.begin_batch();
        let done = list.iter().enumerate().try_for_each(|(at, one)| one.as_object().ok_or("Each one is an object.".to_string()).and_then(|o| each(self, o)).map_err(|e| format!("Nothing was changed. Number {} of the list: {e}", at + 1)));
        let steps = self.editor.undo_steps();
        self.editor.end_batch();
        // Without a change in it the batch left no step to take back.
        if done.is_err() && self.editor.undo_steps() == steps {
            self.editor.undo();
        }
        done
    }

    /// Add one element: what the editor makes by itself, then the fields that were given.
    fn add(&mut self, given: &Args) -> Result<Sel, String> {
        let word = text(given, "kind")?.to_ascii_lowercase().replace([' ', '-'], "_");
        let level = if ["door", "window", "opening", "grid"].contains(&word.as_str()) { String::new() } else { self.level(given)? };
        let line = || -> Result<(Point, Point), String> {
            if let (Some(a), Some(b)) = (given.get("from"), given.get("to")) {
                return Ok((point(a)?, point(b)?));
            }
            let n = |k: &str| number(given, k).map_err(|_| "Give from and to: [x, y] each.".to_string());
            Ok((Point::new(n("ax")?, n("ay")?), Point::new(n("bx")?, n("by")?)))
        };
        let at = || match given.get("at") {
            Some(p) => point(p),
            None => Ok(Point::new(number(given, "x").map_err(|_| "Give at: [x, y].")?, number(given, "y").map_err(|_| "Give at: [x, y].")?)),
        };
        let outline = || points(given, "points").and_then(|p| if p.len() < 3 { Err("Give at least three points.".to_string()) } else { Ok(p) });
        // The fields used up in making it.
        let mut used = vec!["kind", "level", "from", "to", "at", "ax", "ay", "bx", "by", "x", "y"];
        let e = &mut self.editor;
        let sel = match word.as_str() {
            "wall" => { let (a, b) = line()?; Sel::new(Kind::Wall, e.add_wall(&level, a, b, given.get("type").and_then(Value::as_str))) }
            "glass_wall" | "curtain_wall" => { let (a, b) = line()?; Sel::new(Kind::Wall, e.add_curtain_wall(&level, a, b)) }
            "door" | "window" => {
                used.extend(["wall", "offset", "type"]);
                let wall = text(given, "wall")?;
                e.project.wall(wall).ok_or_else(|| format!("There is no wall with the id {wall}."))?;
                Sel::new(Kind::Opening, e.add_opening(wall, &word, number(given, "offset")?, given.get("type").and_then(Value::as_str)).ok_or_else(|| format!("There is no such {word} type."))?)
            }
            "floor" | "roof" | "ceiling" | "pad" => { used.push("points"); Sel::new(Kind::Slab, e.add_slab(&level, &word, outline()?, given.get("type").and_then(Value::as_str))) }
            "column" => Sel::new(Kind::Column, e.add_column(&level, at()?)),
            "footing" => Sel::new(Kind::Footing, e.add_footing(&level, at()?)),
            "stair" => { let (a, b) = line()?; Sel::new(Kind::Stair, e.add_stair(&level, a, b)) }
            "railing" => { let (a, b) = line()?; Sel::new(Kind::Railing, e.add_railing(&level, a, b)) }
            "ramp" => { let (a, b) = line()?; Sel::new(Kind::Ramp, e.add_ramp(&level, a, b)) }
            "grid" => { let (a, b) = line()?; Sel::new(Kind::Grid, e.add_grid(a, b)) }
            "component" | "furniture" => {
                used.push("family");
                let family = text(given, "family")?;
                Sel::new(Kind::Component, e.add_component(&level, family, at()?).ok_or_else(|| format!("There is no family \"{family}\". Find one with list_library."))?)
            }
            "beam" | "brace" | "pipe" | "duct" | "tray" | "conduit" => { let (a, b) = line()?; Sel::new(Kind::Member, e.add_member(&level, &word, a, b)) }
            "extrusion" => { used.push("points"); Sel::new(Kind::Extrusion, e.add_extrusion(&level, outline()?)) }
            "shaft" => { used.push("points"); Sel::new(Kind::Shaft, e.add_shaft(&level, outline()?)) }
            "topo" => {
                used.extend(["points", "heights"]);
                let heights = given.get("heights").and_then(Value::as_array).ok_or("Give heights: one number for each point.")?.iter().filter_map(Value::as_f64).collect();
                Sel::new(Kind::Topo, e.add_topo(&level, outline()?, heights)?)
            }
            "room" => {
                e.refresh_rooms();
                Sel::new(Kind::Room, e.add_room_at(&level, at()?)?)
            }
            "text" => Sel::new(Kind::Text, e.add_text(&level, at()?)),
            _ => return Err(format!("\"{word}\" cannot be added. {ADDS}")),
        };
        let rest: Args = given.iter().filter(|(k, _)| !used.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        if !rest.is_empty() {
            self.change(&sel, &rest)?;
        }
        Ok(sel)
    }

    /// Everything that stands on a level, but for doors and windows, which go with their walls.
    fn on_level(&self, level: &str) -> Result<Vec<Sel>, String> {
        let project = serde_json::to_value(&self.editor.project).map_err(|e| e.to_string())?;
        let mut out = vec![];
        for word in ["wall", "slab", "column", "stair", "room", "railing", "ramp", "component", "member", "footing", "extrusion", "shaft"] {
            for e in project.get(format!("{word}s")).and_then(Value::as_array).into_iter().flatten().filter(|e| e["levelId"] == level) {
                out.push(Sel::new(kind(word)?, e["id"].as_str().unwrap_or("")));
            }
        }
        if out.is_empty() { Err("There is nothing on that level.".into()) } else { Ok(out) }
    }

    fn library(&self, args: &Args) -> Result<String, String> {
        let p = &self.editor.project;
        let search = args.get("search").and_then(Value::as_str).unwrap_or("").to_lowercase();
        let category = args.get("category").and_then(Value::as_str).unwrap_or("").to_lowercase();
        let fits = |all: &[&str], own: &str| (category.is_empty() || own.to_lowercase() == category) && search.split_whitespace().all(|w| all.iter().any(|t| t.to_lowercase().contains(w)));
        let mm = |v: f64| (v * 1000.0).round() / 1000.0;
        let lines: Vec<String> = match text(args, "what")? {
            "materials" => p.materials.iter().filter(|m| fits(&[&m.id, &m.name, &m.category], &m.category)).map(|m| format!("{} | {} | {} | #{:06x}{}", m.id, m.name, m.category, m.color, if m.transparency > 0.0 { format!(" | {}% clear", m.transparency) } else { String::new() })).collect::<Vec<_>>(),
            "families" | "furniture" => {
                let own = p.families.iter().map(|f| (f.id.clone(), f.name.clone(), f.category.clone(), f.width, f.depth, f.height));
                let all: Vec<_> = own.chain(bim_core::families::FAMILIES.iter().map(|f| (f.id.into(), f.name.into(), f.category.into(), f.width, f.depth, f.height))).filter(|f: &(String, String, String, f64, f64, f64)| fits(&[&f.0, &f.1, &f.2], &f.2)).collect();
                // Without a word to look for there are far too many: say which categories there are.
                if search.is_empty() && category.is_empty() {
                    let mut counts = std::collections::BTreeMap::new();
                    all.iter().for_each(|f| *counts.entry(f.2.clone()).or_insert(0) += 1);
                    return Ok(format!("{} families. Give search or category. Categories: {}.", all.len(), counts.iter().map(|(c, n)| format!("{c} ({n})")).collect::<Vec<_>>().join(", ")));
                }
                let more = all.len().saturating_sub(150);
                let settings = |id: &str| {
                    let takes = bim_core::families::family(id).map_or("", |f| f.takes);
                    let names: Vec<&str> = [("hob", "hobAt"), ("sink", "sinkAt"), ("second", "secondMaterialId")].into_iter().filter(|(word, _)| takes.split(',').any(|t| t == *word)).map(|(_, name)| name).collect();
                    if names.is_empty() { String::new() } else { format!(" | can have {}", names.join(", ")) }
                };
                let mut lines: Vec<String> = all.iter().take(150).map(|f| format!("{} | {} | {} | {} x {} x {} m{}", f.0, f.1, f.2, mm(f.3), mm(f.4), mm(f.5), settings(&f.0))).collect();
                if more > 0 {
                    lines.push(format!("and {more} more: search with another word."));
                }
                lines
            }
            "types" => p.types.iter().filter(|t| fits(&[&t.id, &t.name], &t.kind)).map(|t| format!("{} | {} type | {} | {} m thick", t.id, t.kind, t.name, mm(t.thickness()))).chain(p.opening_types.iter().filter(|t| fits(&[&t.id, &t.name], &t.kind)).map(|t| format!("{} | {} type | {} | {} x {} m", t.id, t.kind, t.name, mm(t.width), mm(t.height)))).collect(),
            other => return Err(format!("There is no list of {other}. Give what: materials, families or types.")),
        };
        Ok(if lines.is_empty() { "Nothing fits. Try one plain word, such as bed, sink, car or tree.".into() } else { lines.join("\n") })
    }

    /// A picture of the model: the words about it, a zero, and the file as text.
    fn view(&self, args: &Args) -> Result<String, String> {
        use picture::From;
        let given = args.get("from").and_then(Value::as_str).unwrap_or("south-east");
        let from = match given {
            "top" | "plan" => From::Top,
            "south" => From::Side(0.0),
            "east" => From::Side(90.0),
            "north" => From::Side(180.0),
            "west" => From::Side(270.0),
            "south-east" => From::Corner(45.0),
            "north-east" => From::Corner(135.0),
            "north-west" => From::Corner(225.0),
            "south-west" => From::Corner(315.0),
            _ => return Err("Give from: top, south, east, north, west, south-east, north-east, north-west or south-west.".into()),
        };
        let level = args.get("level").map(|_| self.level(args)).transpose()?;
        let scene = bim_core::mesh::scene(&self.editor.project);
        // One level is shown without what lies over it.
        let shot = picture::draw(&scene, from, 1000, 750, |i| i.role != "void" && i.role != "mass" && level.as_ref().is_none_or(|l| i.level_id == *l && i.role != "roof" && i.role != "ceiling")).ok_or("There is nothing to see there yet.")?;
        let what = level.and_then(|l| self.editor.project.level(&l).map(|l| l.name.clone())).unwrap_or_else(|| "The whole model".into());
        let place = if from == From::Top { format!(" The middle of the picture is at [{:.2}, {:.2}]; x goes right and y goes down.", shot.centre[0], shot.centre[1]) } else { String::new() };
        let words = format!("{what} from the {given}, {} x {} dots, {:.3} m to a dot.{place}", shot.width, shot.height, shot.metres);
        Ok(format!("{words}\0{}", base64::engine::general_purpose::STANDARD.encode(&shot.png)))
    }

    /// Set some fields of an element, through the editor so that it is checked and can be undone.
    fn change(&mut self, sel: &Sel, changes: &Args) -> Result<(), String> {
        let mut element = self.element(sel)?;
        let fields = element.as_object_mut().ok_or("That element cannot be changed.")?;
        let known = fields::names(sel.kind.word());
        for (key, value) in changes {
            if key == "id" {
                return Err("An element's id cannot be changed.".into());
            }
            if !known.contains(key) {
                return Err(format!("A {} has no field \"{key}\". Fields: {}.", sel.kind.word(), known.join(", ")));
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

const KINDS: &str = "Kinds: wall, opening, slab, column, stair, room, railing, ramp, component, member, footing, extrusion, shaft, topo, grid, dimension, text, level, material.";
const SYSTEMS: [&str; 12] = ["supply air", "return air", "exhaust air", "cold water", "hot water", "sanitary", "rainwater", "fire", "refrigerant", "power", "lighting", "data"];
const ADDS: &str = "Kinds to add: wall, glass_wall, floor, roof, ceiling, pad, column, stair, railing, ramp, beam, brace, pipe, duct, tray, conduit, footing, shaft, extrusion, topo, component, door, window, room, grid, text.";

/// A tool's arguments with one in them.
fn one_arg(key: &str, value: &Value) -> Args {
    Map::from_iter([(key.to_string(), value.clone())])
}

fn text<'a>(args: &'a Args, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(|| format!("Give {key}."))
}

fn number(args: &Args, key: &str) -> Result<f64, String> {
    args.get(key).and_then(Value::as_f64).filter(|n| n.is_finite()).ok_or_else(|| format!("Give {key}: a number."))
}

fn kind(word: &str) -> Result<Kind, String> {
    match word.to_ascii_lowercase().as_str() {
        "level" => return Err("A level is changed with update_level and deleted with delete_level.".into()),
        "material" => return Err("A material is changed with set_material, and listed with list_library.".into()),
        _ => {}
    }
    serde_json::from_value(json!(word.to_ascii_lowercase())).map_err(|_| format!("\"{word}\" is not a kind of element. {KINDS}"))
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
        tool("list_library", "What there is to build with: materials, component families (furniture, kitchen and bathroom fittings, lights, plants, cars, equipment) or wall, floor, door and window types. One to a line, the id first.", json!({ "what": { "type": "string", "enum": ["materials", "families", "types"] }, "search": { "type": "string", "description": "Words to look for, such as sofa or tree" }, "category": { "type": "string" } }), &["what"]),
        tool("describe_fields", "Every field that can be set on a kind of element, with what it means: for example how a wall is curved (bulge), leans (slant) or is made of glass (curtain).", json!({ "kind": { "type": "string", "description": "wall, opening, slab, column, stair, room, railing, ramp, component, member, footing, extrusion, shaft, topo, grid, dimension, text, level or material" } }), &["kind"]),
        tool("view_project", "A picture of the model as it now is, to check your work. With a level, only that level without its ceiling; from top that is its plan.", json!({ "from": { "type": "string", "enum": ["south-east", "south-west", "north-east", "north-west", "south", "north", "east", "west", "top"] }, "level": { "type": "string", "description": "A level's id or name. Left out: the whole model." } }), &[]),
        tool("add_elements", "Add many elements at once, as one step: all of them, or none if one cannot be made. Each has a kind and where it goes: from and to for wall, glass_wall, stair, railing, ramp, beam, brace, pipe, duct, tray, conduit and grid; points (its outline; use many for a curved edge) for floor, roof, ceiling, pad, shaft, extrusion and topo (with heights); at for column, footing, component (with family), room and text; wall and offset for door and window. Any field from describe_fields can be given too, such as height, rotation, mountHeight (how high a component hangs), materialId or bulge. A glass wall is always straight: make a curved front of short ones end to end.", json!({ "level": { "type": "string", "description": "The level for those that do not name their own" }, "elements": { "type": "array", "minItems": 1, "maxItems": 1000, "items": { "type": "object", "properties": { "kind": { "type": "string" }, "level": { "type": "string" } }, "required": ["kind"] } } }), &["elements"]),
        tool("update_elements", "Set fields of many elements at once, as one step: all, or none if one cannot be changed.", json!({ "elements": { "type": "array", "minItems": 1, "maxItems": 1000, "items": { "type": "object", "properties": { "kind": { "type": "string" }, "id": { "type": "string" }, "changes": { "type": "object" } }, "required": ["kind", "id", "changes"] } } }), &["elements"]),
        tool("copy_to_levels", "Copy elements, or everything on a level, to other levels at the same place in plan. This is how a typical floor is repeated.", json!({ "from_level": { "type": "string" }, "elements": { "type": "array", "items": { "type": "object", "properties": { "kind": { "type": "string" }, "id": { "type": "string" } }, "required": ["kind", "id"] } }, "to_levels": { "type": "array", "items": { "type": "string" }, "minItems": 1 } }), &["to_levels"]),
        tool("repeat_around", "Repeat elements round a point, such as fins round a tower. count includes the first one.", json!({ "elements": { "type": "array", "items": { "type": "object", "properties": { "kind": { "type": "string" }, "id": { "type": "string" } }, "required": ["kind", "id"] }, "minItems": 1 }, "centre": position, "count": { "type": "integer" }, "degrees": { "type": "number", "description": "360 for a full circle, which is the default" } }), &["elements", "centre", "count"]),
        tool("set_material", "Add a material, or change the one with this id.", json!({ "id": { "type": "string" }, "name": { "type": "string" }, "color": { "type": "string", "description": "#rrggbb" }, "category": { "type": "string" }, "transparency": { "type": "number", "description": "0 opaque to 100 invisible" }, "roughness": { "type": "number", "description": "0 to 1" }, "metalness": { "type": "number", "description": "0 to 1" } }), &["name"]),
        tool("update_level", "Change a level's name, elevation or storey height.", json!({ "level": { "type": "string", "description": "Its id or name" }, "name": { "type": "string" }, "elevation": { "type": "number", "description": "metres" }, "height": { "type": "number", "description": "metres" } }), &["level"]),
        tool("delete_level", "Delete a level with nothing on it. If something is on it, nothing is deleted and you are told what.", json!({ "level": { "type": "string", "description": "Its id or name" } }), &["level"]),
        tool("set_system", "Add a building services system or change the one with this name or id, and put ducts, pipes, cable runs and equipment in it.", json!({ "id": { "type": "string" }, "name": { "type": "string" }, "kind": { "type": "string", "enum": SYSTEMS }, "design": { "type": "number", "description": "What it is sized for: litres a second for air and water, volts for a circuit" }, "elements": { "type": "array", "items": { "type": "object", "properties": { "kind": { "type": "string" }, "id": { "type": "string" } }, "required": ["kind", "id"] } } }), &["name"]),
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
    fn a_client_finds_builds_repeats_and_sees_without_the_editors_window() {
        let mut server = Server::new(folder("only"));
        call(&mut server, "add_level", json!({ "name": "First", "elevation": 3 }));
        assert!(call(&mut server, "list_library", json!({ "what": "materials" })).0.contains("glass | Glass, clear"));
        assert!(call(&mut server, "list_library", json!({ "what": "families" })).0.contains("Categories: "));
        let (sofas, _) = call(&mut server, "list_library", json!({ "what": "families", "search": "sofa" }));
        let sofa = sofas.split(" | ").next().unwrap().to_string();
        assert!(call(&mut server, "describe_fields", json!({ "kind": "wall" })).0.contains("bulge"));
        assert!(!call(&mut server, "set_material", json!({ "name": "Champagne metal", "color": "#c8b28a", "metalness": 0.8 })).1);
        assert_eq!(server.editor.project.materials.iter().find(|m| m.id == "champagne-metal").unwrap().color, 0xc8b28a);
        let ring: Vec<Value> = (0..40).map(|i| { let a = f64::from(i) / 40.0 * std::f64::consts::TAU; json!([10.0 + 8.0 * a.cos(), 10.0 + 8.0 * a.sin()]) }).collect();
        let (said, failed) = call(&mut server, "add_elements", json!({ "level": "Ground floor", "elements": [
            { "kind": "floor", "points": ring },
            { "kind": "glass_wall", "from": [4, 10], "to": [16, 10], "bulge": 2.0, "height": 2.8 },
            { "kind": "column", "at": [18, 10], "width": 0.1, "depth": 0.8, "rotation": 30, "materialId": "champagne-metal" },
            { "kind": "component", "family": sofa, "at": [10, 12], "rotation": 90 },
            { "kind": "railing", "from": [4, 14], "to": [16, 14] },
            { "kind": "shaft", "points": [[9, 9], [11, 9], [11, 11], [9, 11]] },
            { "kind": "duct", "from": [6, 9], "to": [14, 9] }
        ] }));
        assert!(!failed, "{said}");
        let p = &server.editor.project;
        assert!(p.walls[0].curtain.is_some() && p.walls[0].bulge == Some(2.0) && p.columns[0].rotation == 30.0 && p.components[0].rotation == 90.0 && p.shafts.len() == 1 && p.members[0].role == "duct");
        let fin = p.columns[0].id.clone();
        assert!(!call(&mut server, "repeat_around", json!({ "elements": [{ "kind": "column", "id": fin }], "centre": [10, 10], "count": 24 })).1);
        assert_eq!(server.editor.project.columns.len(), 24);
        assert!(!call(&mut server, "update_elements", json!({ "elements": [{ "kind": "column", "id": fin, "changes": { "height": 4 } }] })).1);
        let (copied, failed) = call(&mut server, "copy_to_levels", json!({ "from_level": "Ground floor", "to_levels": ["First"] }));
        assert!(!failed && server.editor.project.columns.len() == 48 && server.editor.project.walls.len() == 2, "{copied}");
        call(&mut server, "undo", json!({}));
        assert_eq!(server.editor.project.columns.len(), 24, "one step for the whole level");
        // One that cannot be made leaves nothing of the others, and says which it was.
        let before = server.editor.project.clone();
        let (why, failed) = call(&mut server, "add_elements", json!({ "elements": [{ "kind": "column", "at": [0, 0] }, { "kind": "column", "at": [1, 0], "colour": "red" }] }));
        assert!(failed && why.contains("Number 2") && why.contains("no field \"colour\""), "{why}");
        assert_eq!(server.editor.project, before);
        // A picture is sent as a picture.
        for (from, level) in [("south-east", None), ("top", Some("Ground floor"))] {
            let mut args = json!({ "from": from });
            if let Some(l) = level { args["level"] = json!(l); }
            let answer = server.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "view_project", "arguments": args } })).unwrap();
            assert_eq!(answer["result"]["content"][0]["mimeType"], "image/png", "{answer}");
            let png = base64::engine::general_purpose::STANDARD.decode(answer["result"]["content"][0]["data"].as_str().unwrap()).unwrap();
            assert!(png.starts_with(b"\x89PNG") && png.len() > 3000);
            if let Ok(dir) = std::env::var("PICTURES") { std::fs::write(format!("{dir}/mcp-{from}.png"), png).unwrap(); }
        }
        assert!(call(&mut Server::new(folder("only")), "view_project", json!({})).1, "an empty model has no picture");
    }

    #[test]
    fn levels_are_changed_and_deleted_only_when_empty_and_services_are_put_in_systems() {
        let mut server = Server::new(folder("levels"));
        call(&mut server, "add_level", json!({ "name": "First", "elevation": 3 }));
        let (duct, _) = call(&mut server, "add_elements", json!({ "level": "First", "elements": [{ "kind": "duct", "from": [0, 0], "to": [3, 0] }] }));
        let duct = duct.trim_end_matches('.').rsplit(' ').next().unwrap().to_string();
        let (why, failed) = call(&mut server, "delete_level", json!({ "level": "First" }));
        assert!(failed && why.contains("1 members") && server.editor.project.levels.len() == 2, "{why}");
        assert!(!call(&mut server, "update_level", json!({ "level": "First", "name": "Floor 1", "elevation": 3.6 })).1);
        assert!(server.editor.project.levels.iter().any(|l| l.name == "Floor 1" && l.elevation == 3.6));
        let (said, failed) = call(&mut server, "set_system", json!({ "name": "Supply 1", "kind": "supply air", "design": 400, "elements": [{ "kind": "member", "id": duct }] }));
        assert!(!failed && server.editor.project.data[&duct]["system"] == "system-supply-1", "{said}");
        assert!(!call(&mut server, "set_system", json!({ "name": "Supply 1", "design": 500 })).1);
        assert!(server.editor.project.systems.len() == 1 && server.editor.project.systems[0].design == 500.0);
        for kind in ["fire", "refrigerant", "rainwater", "data"] {
            assert!(!call(&mut server, "set_system", json!({ "name": format!("{kind} 1"), "kind": kind })).1, "{kind}");
        }
        assert!(call(&mut server, "set_system", json!({ "name": "Odd", "kind": "magic" })).1);
        let (said, failed) = call(&mut server, "delete_level", json!({ "level": "Ground floor" }));
        assert!(!failed && server.editor.project.levels.len() == 1, "{said}");
        assert!(call(&mut server, "delete_level", json!({ "level": "Floor 1" })).1, "the only one stays");
        call(&mut server, "undo", json!({}));
        assert_eq!(server.editor.project.levels.len(), 2);
        assert!(call(&mut server, "delete_elements", json!({ "elements": [{ "kind": "level", "id": "x" }] })).0.contains("delete_level"));
        let (all, _) = call(&mut server, "list_library", json!({ "what": "families", "search": "pump" }));
        assert!(all.lines().any(|l| l.starts_with("pump | ")), "{all}");
    }

    #[test]
    fn our_own_pieces_can_be_placed_and_hung_at_any_height() {
        // Those of our own design have a letter or two before their name.
        let groups = ["h-", "eq-", "k-", "o-", "n-", "g-", "y-", "v-", "x-", "m-", "t-", "c-", "s-", "z-"];
        let of = |g: &str| bim_core::families::FAMILIES.iter().filter(|f| f.id.starts_with(g) && f.build_is_ours()).collect::<Vec<_>>();
        assert!(groups.iter().map(|g| of(g).len()).sum::<usize>() > 180);
        let mut server = Server::new(folder("homes"));
        let art = json!({ "elements": [{ "kind": "component", "family": "h-wall-art", "at": [0, 0], "mountHeight": 1.8 }] });
        assert!(!call(&mut server, "add_elements", art).1);
        let low = |s: &Server| bim_core::mesh::scene(&s.editor.project).positions.chunks_exact(3).map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((low(&server) - 1.8).abs() < 1e-3, "{}", low(&server));
        // A fitted kitchen takes its hob, its sink and its stone, and says so in the list.
        let (list, _) = call(&mut server, "list_library", json!({ "what": "families", "search": "k-fit-base" }));
        assert!(list.contains("k-fit-base | ") && list.contains("can have hobAt, sinkAt, secondMaterialId"), "{list}");
        let run = json!({ "elements": [{ "kind": "component", "family": "k-fit-base", "at": [5, 5], "width": 2.45, "hobAt": 0.5, "sinkAt": 1.7, "secondMaterialId": "concrete" }] });
        let (said, failed) = call(&mut server, "add_elements", run);
        assert!(!failed, "{said}");
        let stone = server.editor.project.material("concrete").unwrap().color;
        assert!(bim_core::mesh::scene(&server.editor.project).items.iter().any(|i| i.color == Some(stone)));
        // With PICTURES set, a sheet of each group to look at.
        let Ok(dir) = std::env::var("PICTURES") else { return };
        for g in groups {
            let mut all = of(g);
            all.sort_by(|a, b| (b.width.max(b.depth)).total_cmp(&a.width.max(a.depth)));
            for (n, list) in all.chunks(6).enumerate() {
                let mut server = Server::new(folder("homes"));
                let (dx, dy) = (list.iter().map(|f| f.width).fold(0.0, f64::max) + 0.5, list.iter().map(|f| f.depth.max(f.height * 0.8)).fold(0.0, f64::max) + 0.4);
                let items: Vec<Value> = list.iter().enumerate().map(|(i, f)| json!({ "kind": "component", "family": f.id, "at": [(i % 3) as f64 * dx, (i / 3) as f64 * dy], "mountHeight": 0.0 })).collect();
                let (said, failed) = call(&mut server, "add_elements", json!({ "elements": items }));
                assert!(!failed, "{said}");
                let seen = server.view(json!({ "from": "south-east" }).as_object().unwrap()).unwrap();
                std::fs::write(format!("{dir}/sheet-{g}{n}.png"), base64::engine::general_purpose::STANDARD.decode(seen.split_once('\0').unwrap().1).unwrap()).unwrap();
                println!("sheet-{g}{n}: {}", list.iter().map(|f| f.id).collect::<Vec<_>>().join(", "));
            }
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
