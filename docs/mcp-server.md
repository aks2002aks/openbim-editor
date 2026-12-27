# The MCP server

`bim-mcp` lets an AI client read and change an OpenBIM Editor project. It speaks the [Model Context Protocol](https://modelcontextprotocol.io) over standard input and output, so it works with any client that supports MCP: Claude Desktop, Claude Code, Gemini CLI, Cursor and others.

Every change goes through the same Rust core the editor's interface uses. A wall the AI draws is validated and joined like one drawn by hand, and each change can be undone.

## What it can do

| Tool | What it does |
|---|---|
| `new_project`, `open_project`, `save_project` | Start, open and save a `.bim.json` project |
| `describe_project` | Levels, walls with their doors and windows, rooms and slabs, with ids, positions and sizes |
| `list_elements` | Every element of one kind in full |
| `list_library` | What there is to build with: materials, families (furniture, fittings, plants, cars) and types |
| `describe_fields` | Every field that can be set on a kind of element, with what it means |
| `view_project` | A picture of the model or of one level, so that the AI can check its work without opening the editor |
| `add_elements` | Many elements of any kind in one step: all of them, or none if one cannot be made |
| `add_level`, `update_level`, `delete_level` | A level above the highest; change one; delete one with nothing on it |
| `set_system` | A services system, with the ducts, pipes and equipment in it |
| `add_walls` | Walls through a run of points; `closed` joins the last to the first |
| `add_door`, `add_window` | An opening in a wall, at a distance along it |
| `add_slab` | A floor, roof or ceiling |
| `add_room` | A room from the walls around a point, with a name |
| `add_column`, `add_stair` | A column; a straight stair |
| `update_element` | Set fields of an element: move a wall's ends, change a height, rename a room |
| `update_elements` | The same for many at once |
| `copy_to_levels` | Repeat a floor, or some elements, on other levels |
| `repeat_around` | Copies round a point, such as fins round a tower |
| `set_material` | Add or change a material |
| `delete_elements` | Delete elements |
| `undo`, `redo` | Step back and forward |
| `export_ifc` | Write IFC4, which Revit and other BIM programs open |

Lengths are metres. Plan positions are `[x, y]`, x to the right and y down the page, as the editor draws.

Most people need none of this page. Start the [organisation server](organisation-server.md), which is for one person too, and open Settings, Connect AI in the editor: it gives you one command with everything filled in, and projects stay on the server. What follows is for working on project files in a folder, without that server.

## Build it

You need a Rust toolchain.

```bash
cd core && cargo build --release -p bim-mcp
```

The program is then at `core/target/release/bim-mcp`.

## Connect a client

The server takes one argument: the folder whose project files it may read and write. It refuses any path outside that folder.

Most clients take a block like this in their MCP settings (use full paths):

```json
{
  "mcpServers": {
    "openbim-editor": {
      "command": "/full/path/to/openbim-editor/core/target/release/bim-mcp",
      "args": ["/full/path/to/your/projects", "--live"]
    }
  }
}
```

For Claude Code:

```bash
claude mcp add openbim-editor -- /full/path/to/openbim-editor/core/target/release/bim-mcp /full/path/to/your/projects --live
```

Then ask, for example: *"Open sample-house.bim.json, add a 4 m by 4 m garage against the east wall with a door into the kitchen, and save it as house-with-garage.bim.json."* Open the saved file in the editor to see the result.

## Watch it happen: the AI link

Start the server with `--live` (as above) and it also listens on this machine only, at `http://127.0.0.1:5186` (give another port after `--live` to change it).

In the editor, click **AI link: off** in the status bar. It turns to **AI link: live**, and from then on:

- each change the AI makes shows in the open editor as it is made, with no reload;
- what you draw by hand is handed to the server about a third of a second after you stop, so the AI's next step starts from what is on screen.

When the link first connects, the editor shows the server's project if the AI has already done something; otherwise it gives the server the project that is on screen.

The link is refused to any page that is not served from this machine, and the server never listens on the network.

## What to know

- **One editor, one server.** The AI link joins one open editor to one running server. It is not worksharing: with two editors linked, the last to change wins.
- **A change taken from the other side clears undo history** on the side that takes it. The AI can undo its own steps until you draw something; you can undo yours until the AI changes something.
- **Your model goes to the AI provider.** The server itself sends nothing anywhere, but the client passes what the tools return (wall positions, room names) to whichever AI service it uses.
- **It works through these tools only.** The server tells every client not to open the editor's window: you have it open, and see each change as it is made.
- **Check the result.** A model can misjudge geometry. `describe_project` after a change shows what is really there, and `undo` takes a step back.
