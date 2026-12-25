<h1 align="center">OpenBIM Editor</h1>

<p align="center">
  <b>An open-source BIM editor that runs in your browser.</b><br>
  Model a building, open Revit and IFC files, and hand your work on as IFC. No install, no account, no upload: your model stays on your machine.
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licence: Apache-2.0" src="https://img.shields.io/badge/licence-Apache--2.0-2f6fed"></a>
  <img alt="Core: Rust and WebAssembly" src="https://img.shields.io/badge/core-Rust%20%2B%20WebAssembly-b7410e">
  <img alt="Interface: TypeScript" src="https://img.shields.io/badge/interface-TypeScript-3178c6">
  <a href="CONTRIBUTING.md"><img alt="Pull requests welcome" src="https://img.shields.io/badge/pull%20requests-welcome-2ea44f"></a>
</p>

<p align="center">
  <img alt="OpenBIM Editor showing a two-storey house in plan and 3D" src="docs/screenshot.jpg" width="900">
</p>

## What it is

OpenBIM Editor is an original building-modelling program for the web. It aims to cover what architects and engineers use a desktop BIM suite such as Autodesk Revit for, as free software anyone can run, read and improve.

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
| Collaboration | Worksharing against a small server you run yourself (`npm run share`) |
| Open a Revit file | `.rvt` files are read in the browser into editable walls, doors, windows, floors, rooms and types |
| Open an IFC file | IFC2x3 and IFC4 are read into editable elements |
| Export | IFC4 with types, materials, property sets, quantities and colours; DXF; glTF; schedules as CSV |
| Drive it with AI | An [MCP server](docs/mcp-server.md) lets Claude, Gemini and other AI clients read and change a project through the editor's own core, and the editor shows each change as it is made |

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
