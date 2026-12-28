<h1 align="center">OpenBIM Editor</h1>

<p align="center">
  <a href="docs/milenium-build.mp4"><img alt="Four residential towers rising floor by floor in OpenBIM Editor, from the empty site to the roof gardens" src="docs/milenium-build.gif" width="960"></a>
</p>

<p align="center">
  <sub>Four towers on 11 levels, about 36,000 elements, modelled by an AI agent through the MCP server in this repository. The finished model is replayed here floor by floor; click it for the video.</sub>
</p>

<p align="center">
  <b>The open-source BIM editor with an AI door built in.</b><br>
  Model a building in your browser, or tell an AI what to draw and watch it appear. An MCP server ships in the box, so Claude, Gemini and any other MCP client can read and change your model through the editor's own core.<br>
  Open Revit and IFC files, hand your work on as IFC. No install, no account, no upload.
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licence: Apache-2.0" src="https://img.shields.io/badge/licence-Apache--2.0-2f6fed"></a>
  <a href="docs/mcp-server.md"><img alt="MCP server: built in" src="https://img.shields.io/badge/MCP%20server-built%20in-12a5f4"></a>
  <img alt="Core: Rust and WebAssembly" src="https://img.shields.io/badge/core-Rust%20%2B%20WebAssembly-b7410e">
  <img alt="Interface: TypeScript" src="https://img.shields.io/badge/interface-TypeScript-3178c6">
  <a href="CONTRIBUTING.md"><img alt="Pull requests welcome" src="https://img.shields.io/badge/pull%20requests-welcome-2ea44f"></a>
</p>

## Draw with AI

> *"Draw me a two-storey family house, 10 by 8 metres. Ground floor: living room, kitchen, dining room, a bathroom and a hall with a stair. Upstairs: three bedrooms and a bathroom. Doors, windows on every side, floors and a roof. Name the rooms and export it to IFC."*

<p align="center">
  <a href="docs/draw-with-ai.mp4"><img alt="Side by side: the request and Claude's steps on the left, and the house appearing wall by wall in OpenBIM Editor, in plan and 3D, on the right" src="docs/draw-with-ai.gif" width="1000"></a>
</p>

Left, what was asked and the tools Claude called. Right, the open editor following each call through the AI link: 16 walls, 10 doors, 17 windows, a stair, floors, a roof and ten named rooms, then the IFC file. The calls were written by Claude and sent through the MCP server in this repository. The left side is drawn from their log, thinking time is left out, and it plays 1.4 times faster than it was recorded. [Watch it as a video](docs/draw-with-ai.mp4).

It works on a model you already have, too:

> *"Open the sample house. Add a 4 m by 5 m garage against the east wall with a 2.4 m door, and a store room behind it. Name the rooms and save."*

<p align="center">
  <img alt="A garage and a store room added to the sample house through the MCP server, with the AI link live" src="docs/ai-link.jpg" width="900">
</p>

The garage and the store in this picture were drawn that way: every wall, door, floor and room through the MCP server, with the editor open and showing each one as it arrived.

| | |
|---|---|
| **Built in, not bolted on** | The MCP server is part of this repository and written in Rust on the same core as the editor. There is no plug-in to install into another program and nothing to license. |
| **Real modelling, not a picture** | The AI calls the editor's own operations. Walls join, doors stay inside their walls, rooms are found from the walls around them, and every step can be undone. |
| **Watch it live** | Turn on **AI link** in the status bar and each change shows in the open editor as it is made. What you draw by hand is handed back, so you and the AI work on the same model in turn. |
| **Any AI, your choice** | It speaks the open Model Context Protocol, so it works with Claude, Gemini CLI, Cursor and whatever comes next. No vendor is wired in. |
| **Stays on your machine** | The server reads and writes only the folder you start it for, and its live link listens on this machine only. |
| **Out to Revit** | One more tool call exports IFC, which Revit and other BIM programs open. |

18 tools today: open, describe, draw walls, doors, windows, floors, roofs, rooms, columns, stairs and levels, change, delete, undo, save and export. Set-up takes one line: see **[the MCP server guide](docs/mcp-server.md)**.

## What it is

OpenBIM Editor is an original building-modelling program for the web. It aims to cover what architects and engineers use a desktop BIM suite such as Autodesk Revit for, as free software anyone can run, read and improve.

<p align="center">
  <img alt="OpenBIM Editor showing a two-storey house in plan and 3D" src="docs/screenshot.jpg" width="900">
</p>

- **The modelling core is Rust**, compiled to WebAssembly. It holds the model, every editing operation, undo and redo, plan and 3D geometry, schedules and file export.
- **The interface is TypeScript** with Three.js: a ribbon, a Properties panel, a Project Browser, and plan, 3D, schedule and sheet views in resizable tabs.
- **Nothing leaves your computer.** Files are read and written in the browser.

## What works today

| Area | What you can do |
|---|---|
| Architecture | Walls (layered, curved, curtain), doors, windows, floors, roofs, ceilings, stairs, ramps, railings, rooms, components and families |
| Structure | Columns, beams, braces, footings, reinforcement, steel connections, a plane-frame solver |
| Systems | Ducts, pipes, cable trays, fittings, systems and loads |
| Documentation | Plans, sections, elevations, 3D views, dimensions, tags, schedules, sheets, PDF and DXF |
| Families | Over 1,000. Most are in the folders and under the names of Autodesk's library index, and all are built here: furniture, casework, plumbing, lighting, equipment, laboratory, kitchen and shop fittings, site, people, flat symbols, and doors and windows (arched, round, bay and corner ones too), each built here from its size, with a picture to pick by (Insert, Load family). Cast-in-place, precast and assembled stairs, and five railing types with a choice of eleven balusters. Another 201 are of our own design, for luxury homes, malls, offices, housing estates and plant rooms |
| Collaboration | An [organisation server](docs/organisation-server.md) you run yourself (`npm run server`): sign-in with a code to your work email, sharing, and live collaboration in which changing an element borrows it. Also worksharing by hand against a central copy (`npm run share`) |
| Open a Revit file | `.rvt` files are read in the browser into editable walls, doors, windows, floors, rooms and types |
| Open an IFC file | IFC2x3 and IFC4 are read into editable elements |
| Export | IFC4 with types, materials, property sets, quantities and colours; DXF; glTF; schedules as CSV |
| AI (MCP server) | 18 tools for any MCP client to read and change a project, with a live link that shows each change in the open editor. See [Draw with AI](#draw-with-ai) |

The full list, with the limits of each item, is in [ROADMAP.md](ROADMAP.md).

## Working with Revit

| | Status |
|---|---|
| **Open a `.rvt`** | Works, using the open-source [rvt-rs](https://github.com/DrunkOnJava/rvt-rs) reader. Tried on small sample files; not yet on a full building model. |
| **Send a model to Revit** | Export IFC and open it in Revit. The export has been checked in Autodesk's own online viewer, which reads its geometry, colours, materials and wall layers. It has not been checked in Revit itself. |
| **Write a `.rvt`** | Not possible today. Each stream of a `.rvt` carries an integrity block that nobody outside Autodesk can compute; a file with any stream changed is refused as corrupt. The tests behind this are written up in [docs/rvt-export-design.md](docs/rvt-export-design.md). Help is very welcome here. |

## Try it

You need [Node.js](https://nodejs.org) 20 or newer.

```bash
git clone https://github.com/aks2002aks/openbim-editor.git
```

```bash
cd openbim-editor && npm install && npm run dev
```

Then open the address it prints. To see a finished model, use **Open** and pick [`samples/sample-house.bim.json`](samples/sample-house.bim.json).

Rust is **not** needed to run or to change the interface: the built core is checked in under `core/pkg`. To change the core you need a Rust toolchain with the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.118, then:

```bash
npm run build:core
```

## How it is built

```
src/                 TypeScript interface: ribbon, panels, plan canvas, 3D view, dialogs
core/bim-core/       The model and every operation on it (Rust, with tests beside the code)
core/bim-core-wasm/  The core's WebAssembly bindings        -> core/pkg
core/bim-ifc-wasm/   IFC reader                             -> core/pkg-ifc
core/bim-pdf-wasm/   PDF reader for linked drawings         -> core/pkg-pdf
core/bim-server/     Organisation server: sign-in, projects, sharing, live collaboration, MCP online
core/bim-share/      Worksharing server
core/bim-mcp/        MCP server: lets an AI client read and change a project
vendor/              The Revit file reader (rvt-rs, built to WebAssembly)
samples/             A sample house in the editor's own format and as IFC
docs/                Design notes
```

A project is saved as a plain JSON file, `.bim.json`, that you can read and diff.

## Contributing

Improvements are welcome, large or small. Every change reaches `main` through a pull request that is reviewed; nobody pushes to `main` directly. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and look at [ROADMAP.md](ROADMAP.md) for things to pick up.

## Licence

[Apache-2.0](LICENSE). See [NOTICE](NOTICE) for third-party parts.

Autodesk, Revit and AutoCAD are trademarks of Autodesk, Inc. This project is independent and is not affiliated with or endorsed by Autodesk.
