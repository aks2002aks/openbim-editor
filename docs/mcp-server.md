# The MCP server

`bim-mcp` lets an AI client read and change an OpenBIM Editor project. It speaks the [Model Context Protocol](https://modelcontextprotocol.io) over standard input and output, so it works with any client that supports MCP: Claude Desktop, Claude Code, Gemini CLI, Cursor and others.

Every change goes through the same Rust core the editor's interface uses. A wall the AI draws is validated and joined like one drawn by hand, and each change can be undone.

## What it can do

| Tool | What it does |
|---|---|
| `new_project`, `open_project`, `save_project` | Start, open and save a `.bim.json` project |
| `describe_project` | Levels, walls with their doors and windows, rooms and slabs, with ids, positions and sizes |
| `list_elements` | Every element of one kind in full |
| `add_level` | A level above the highest |
| `add_walls` | Walls through a run of points; `closed` joins the last to the first |
| `add_door`, `add_window` | An opening in a wall, at a distance along it |
| `add_slab` | A floor, roof or ceiling |
| `add_room` | A room from the walls around a point, with a name |
| `add_column`, `add_stair` | A column; a straight stair |
| `update_element` | Set fields of an element: move a wall's ends, change a height, rename a room |
| `delete_elements` | Delete elements |
| `undo`, `redo` | Step back and forward |
| `export_ifc` | Write IFC4, which Revit and other BIM programs open |

Lengths are metres. Plan positions are `[x, y]`, x to the right and y down the page, as the editor draws.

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
      "args": ["/full/path/to/your/projects"]
    }
  }
}
```

For Claude Code:

```bash
claude mcp add openbim-editor -- /full/path/to/openbim-editor/core/target/release/bim-mcp /full/path/to/your/projects
```

Then ask, for example: *"Open sample-house.bim.json, add a 4 m by 4 m garage against the east wall with a door into the kitchen, and save it as house-with-garage.bim.json."* Open the saved file in the editor to see the result.

## What to know

- **It works on files, not on the editor's open window.** The AI changes a `.bim.json`; you open or reopen it in the editor. Driving a live editor session is not built.
- **Your model goes to the AI provider.** The server itself sends nothing anywhere, but the client passes what the tools return (wall positions, room names) to whichever AI service it uses.
- **Not every kind of element has its own tool yet.** Walls, openings, slabs, rooms, columns and stairs do. Others can be read with `list_elements` and changed with `update_element`.
- **Check the result.** A model can misjudge geometry. `describe_project` after a change shows what is really there, and `undo` takes a step back.
