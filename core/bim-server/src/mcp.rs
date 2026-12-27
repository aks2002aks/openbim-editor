//! The MCP server for AI clients on other machines: the editor's own tools, over HTTP, on the projects of
//! whoever's access key the client sends. What it changes shows at once to everyone who has the project open,
//! and it keeps to the same rules as people do: an element somebody else is working on is left alone.

use crate::app::{hold, no, App, Fail};
use crate::data::{now, Key, Role};
use bim_core::patch::diff;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};

/// One client's session: the project it has open and its own history of undo.
pub struct Agent {
    /// The session's own name.
    name: String,
    key: String,
    tools: bim_mcp::Server,
    project: Option<String>,
    pub used: u64,
}

/// What an AI client last did on a project. Between its tools it thinks, and nobody hears of it.
#[derive(Clone)]
pub struct AtWork {
    pub project: String,
    pub by: String,
    pub tool: String,
    pub looks: bool,
    pub at: u64,
}
/// For how long after its last tool a client still counts as being there, in seconds.
pub const STAYS: u64 = 30 * 60;

const HOW: &str = "Tools to read and change building models in OpenBIM Editor. Lengths are metres. Plan positions are [x, y], x to the right and y down the page. Start with list_projects, then open_project. Call describe_project to see what is there and the ids, before changing anything and again after, to check. Every change is saved at once and shows to everyone who has the project open. When a change is refused because somebody is working on an element, leave that element and tell the user. undo takes back your own last change.";

fn tools(key: &Key) -> Value {
    let own = json!([
        { "name": "list_projects", "description": "The projects you may open, newest change first, with their ids and what you may do.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "open_project", "description": "Open a project to work on, by its id or its exact name.", "inputSchema": { "type": "object", "properties": { "project": { "type": "string" } }, "required": ["project"] } },
        { "name": "create_project", "description": "Make a new, empty project with one level, and open it.", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] } }
    ]);
    let shared = bim_mcp::tools();
    let all = own.as_array().into_iter().chain(shared.as_array()).flatten().filter(|t| {
        let name = t["name"].as_str().unwrap_or("");
        let from_files = bim_mcp::FILE_TOOLS.contains(&name) && t["inputSchema"]["properties"].get("path").is_some() || name == "new_project";
        !from_files && (key.write || ["list_projects", "open_project"].contains(&name) || bim_mcp::READ_ONLY.contains(&name)) && (key.project.is_none() || name != "create_project")
    });
    json!(all.collect::<Vec<_>>())
}

/// Answer a request to /mcp. Returns the status, the body, and the session's name where one was just given.
pub fn answer(app: &App, bearer: &str, session: Option<&str>, body: &str) -> Result<(u16, String, Option<String>), Fail> {
    if !app.read(|d| d.setup.is_some() && d.mcp.enabled) {
        return no(403, "The MCP server is turned off. An administrator can turn it on in Settings, MCP server.");
    }
    let Some((id, key)) = app.read(|d| d.key(bearer, now())) else {
        return no(401, "This needs a working access key: Authorization: Bearer obe_... Make one in Settings, Connect AI.");
    };
    if now() > key.used + 60 {
        app.note(|d| {
            if let Some(k) = d.keys.get_mut(&id) {
                k.used = now();
            }
        });
    }
    let message: Value = serde_json::from_str(body).map_err(|_| Fail(400, "That is not JSON.".into()))?;
    let starts = message.get("method").and_then(Value::as_str) == Some("initialize");
    let mut given = None;
    let agent = {
        let mut agents = hold(&app.agents);
        // A client that keeps no session has one by its key.
        let name = match (starts, session) {
            (true, _) => {
                let name = crate::secret::token();
                given = Some(name.clone());
                name
            }
            (false, Some(s)) => match agents.get(s) {
                Some(a) if hold(a).key == id => s.to_string(),
                _ => return no(404, "That session has ended. Start again."),
            },
            (false, None) => format!("key {id}"),
        };
        if agents.len() >= 1000 && !agents.contains_key(&name) {
            return no(503, "Too many AI clients are connected. Try again later.");
        }
        Arc::clone(agents.entry(name.clone()).or_insert_with(|| Arc::new(Mutex::new(Agent { name, key: id.clone(), tools: bim_mcp::Server::hosted(), project: None, used: now() }))))
    };
    let mut agent = hold(&agent);
    agent.used = now();
    let replies: Vec<Value> = match &message {
        Value::Array(list) => list.iter().take(50).filter_map(|m| one(app, &mut agent, &key, m)).collect(),
        m => one(app, &mut agent, &key, m).into_iter().collect(),
    };
    Ok(match (&message, replies.as_slice()) {
        (_, []) => (202, String::new(), given),
        (Value::Array(_), many) => (200, json!(many).to_string(), given),
        (_, [reply, ..]) => (200, reply.to_string(), given),
    })
}

fn one(app: &App, agent: &mut Agent, key: &Key, message: &Value) -> Option<Value> {
    let id = message.get("id").cloned()?;
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match message.get("method").and_then(Value::as_str).unwrap_or("") {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            let version = if bim_mcp::VERSIONS.contains(&asked) { asked } else { bim_mcp::VERSIONS[0] };
            json!({ "protocolVersion": version, "capabilities": { "tools": {} }, "serverInfo": { "name": "openbim-editor", "version": env!("CARGO_PKG_VERSION") }, "instructions": format!("{HOW} {}", bim_mcp::ONLY_HERE) })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools(key) }),
        "tools/call" => {
            let none = Map::new();
            let args = params.get("arguments").and_then(Value::as_object).unwrap_or(&none);
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let (said, wrong) = match call(app, agent, key, name, args) {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            };
            json!({ "content": if wrong { json!([{ "type": "text", "text": said }]) } else { bim_mcp::content(name, &said) }, "isError": wrong })
        }
        method => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("Unknown method: {method}") } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn call(app: &App, agent: &mut Agent, key: &Key, name: &str, args: &Map<String, Value>) -> Result<String, String> {
    let me = key.email.as_str();
    let said = |f: Fail| f.1;
    let given = |k: &str| args.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let mine = || -> Vec<Value> { app.projects(me).into_iter().filter(|p| key.project.as_deref().is_none_or(|only| p["id"] == only)).collect() };
    if !key.write && !["list_projects", "open_project"].contains(&name) && !bim_mcp::READ_ONLY.contains(&name) {
        return Err("This access key may only read projects. Its owner can make one that may edit in Settings, Connect AI.".into());
    }
    match name {
        "list_projects" => {
            let list: Vec<Value> = mine().iter().map(|p| json!({ "id": p["id"], "name": p["name"], "owner": p["ownerName"], "you may": if p["role"] == "view" || !key.write { "read" } else { "edit" } })).collect();
            return Ok(if list.is_empty() { "There are no projects yet. create_project makes one.".into() } else { serde_json::to_string_pretty(&list).unwrap_or_default() });
        }
        "open_project" => {
            let wanted = given("project").ok_or("Give project: an id or a name from list_projects.")?;
            let list = mine();
            let found: Vec<&Value> = match list.iter().find(|p| p["id"] == wanted) {
                Some(p) => vec![p],
                None => list.iter().filter(|p| p["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(wanted))).collect(),
            };
            let [p] = found.as_slice() else {
                return Err(if found.is_empty() { format!("There is no project \"{wanted}\" you may open. See list_projects.") } else { format!("{} projects are called \"{wanted}\". Give the id instead.", found.len()) });
            };
            let id = p["id"].as_str().unwrap_or("").to_string();
            open(app, agent, me, &id)?;
            return Ok(format!("Opened \"{}\". {}", p["name"].as_str().unwrap_or(""), counts(agent)));
        }
        "create_project" => {
            if key.project.is_some() {
                return Err("This access key opens one project only.".into());
            }
            let title = given("name").ok_or("Give the new project a name.")?;
            let mut project = bim_core::parse::new_project(&format!("level-{}", crate::secret::id()));
            project.name = title.chars().filter(|c| !c.is_control()).take(120).collect();
            let made = app.create(me, &serde_json::to_string(&project).map_err(|e| e.to_string())?).map_err(said)?;
            let id = made["id"].as_str().unwrap_or("").to_string();
            open(app, agent, me, &id)?;
            return Ok(format!("Made \"{title}\" (id {id}) and opened it. {}", counts(agent)));
        }
        _ => {}
    }
    // A key for one project has it open from the start.
    if agent.project.is_none() {
        if let Some(only) = &key.project {
            open(app, agent, me, only)?;
        }
    }
    let id = agent.project.clone().ok_or("Open a project first: see list_projects and open_project.")?;
    let role = app.role(me, &id).map_err(said)?;
    let looks = bim_mcp::READ_ONLY.contains(&name);
    if !looks && role < Role::Edit {
        return Err("You may only read this project. Its owner can let you edit it.".into());
    }
    let room = app.room(&id).map_err(said)?;
    // Said first and let go of, so that everyone sees it while the tool is at work.
    let by = format!("{} (AI)", app.read(|d| d.name_of(me)));
    hold(&app.at_work).insert(agent.name.clone(), AtWork { project: id.clone(), by: by.clone(), tool: name.into(), looks, at: now() });
    hold(&room).say_agent(&by, name, looks);
    let mut room = hold(&room);
    // Start from the project as everyone now has it.
    let since = diff(&agent.tools.editor().project, &room.project);
    agent.tools.editor().apply_remote(&since)?;
    if looks {
        // Looking takes a while on a large model, and nobody has to wait for it.
        drop(room);
        return agent.tools.run(name, args);
    }
    let out = agent.tools.run(name, args);
    agent.tools.editor().refresh_rooms();
    let change = diff(&room.project, &agent.tools.editor().project);
    let taken = room.change(me, None, &by, &change, now(), |e| app.read(|d| d.name_of(e)));
    // What was put right, or put back, is so here too.
    let after = diff(&agent.tools.editor().project, &room.project);
    agent.tools.editor().apply_remote(&after)?;
    if taken.is_err() {
        agent.tools.editor().drop_empty_steps();
    }
    taken.map_err(|r| r.0)?;
    out
}

fn open(app: &App, agent: &mut Agent, me: &str, id: &str) -> Result<(), String> {
    let room = app.room(id).map_err(|f| f.1)?;
    let by = format!("{} (AI)", app.read(|d| d.name_of(me)));
    let project = {
        let mut room = hold(&room);
        room.say_agent(&by, "open_project", true);
        room.project.clone()
    };
    agent.tools.editor().load(project);
    agent.project = Some(id.to_string());
    hold(&app.at_work).insert(agent.name.clone(), AtWork { project: id.into(), by, tool: "open_project".into(), looks: true, at: now() });
    Ok(())
}

fn counts(agent: &mut Agent) -> String {
    let p = &agent.tools.editor().project;
    format!("It has {} level(s), {} wall(s), {} door(s) and window(s), {} floor(s), roof(s) and ceiling(s), and {} room(s).", p.levels.len(), p.walls.len(), p.openings.len(), p.slabs.len(), p.rooms.len())
}
