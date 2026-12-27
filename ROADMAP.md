# Roadmap: feature parity with a full BIM authoring suite

The goal is an original, open-source web BIM editor that covers what Autodesk Revit offers, built as our own software with our own interface artwork. This file tracks that feature set against what the editor does today. It is organised the way Revit's ribbon is, because that is how its users think about the tools.

Status: **done** works today · **partial** works with stated limits · **todo** not started · **blocked** needs something outside this codebase · **backlog** set aside, to be picked up later.

The feature reference supplied for this project (tutorial walkthroughs plus Autodesk Help summaries on materials, wall behaviour, worksharing and linked models) is folded into the tables below.

Sources for the feature set: Autodesk's Revit feature pages and product help (links at the end), plus the feature list supplied for this project.

## Architecture: Rust core, TypeScript interface

The modelling core is Rust (`core/bim-core`), compiled to WebAssembly (`core/pkg`) and called from the TypeScript interface through `src/core.ts`. The core is pure: no I/O, clock or randomness of its own, so it is tested natively with `cargo test` and can later run in a command-line or server build. The interface (ribbon, panels, plan canvas, Three.js view) stays TypeScript.

All five stages of the move are done:

| Stage | What is in Rust | Status |
|---|---|---|
| 1 | Geometry helpers (roof faces, stair steps, component boxes), schedules and CSV, IFC export | done |
| 2 | The full project model, validation and migration of saved files, the library, element naming, anchors and materials | done |
| 3 | Every editing operation, undo/redo, the clipboard and drags; the TypeScript `Store` is a thin proxy | done |
| 4 | Mesh generation for the 3D view (walls cut around openings, triangulated slabs, roofs, stairs, railings, ramps, components) | done |
| 5 | Plan-view geometry: the display list, hit testing, hosting doors and windows, handles, bounds and snapping | done |

What stays in TypeScript, by design: the ribbon, panels and dialogs; painting the plan canvas from the core's display list; the Three.js view (camera, lights, picking, visual styles, glTF export, the linked RVT reference model); the selection, the active level and the tools' state machines; and a few read-only lookups on the project snapshot for showing values.

New modelling logic goes in `core/bim-core`, with a native test beside it.

Build the core with `npm run build:core` (needs a Rust toolchain with the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.118). `core/pkg` is checked in, so the editor runs without Rust installed.

## Platform

| Feature | Status | Notes |
|---|---|---|
| Own project format, save/open, autosave | done | `.bim.json`; autosave is per browser |
| Undo / redo | done | one step per edit or drag |
| Levels (datum) | done | add, rename, elevation, height; no delete yet |
| Grids | done | auto-numbered or lettered; plan only |
| Properties palette | done | per element type |
| Project browser with search | done | views, schedules, elements by category |
| Tabbed and tiled views, resizable panels | done | the plan and the 3D view as tabs or side by side, and a second plan window that floats beside them, moved and sized freely, showing another level or kind of plan and following the model (it is for looking; drawing is done in the main plan) |
| Quick-access bar, ribbon tabs | done | Architecture, Annotate, Insert, View, Modify |
| Keyboard shortcuts | done | tool keys, undo/redo, delete, duplicate; the key for each tool can be chosen |
| Type system (families and types) | done | editable wall, floor, door and window types; your own component families with a family editor: boxes, named parameters, and formulas that set a box's place or size from the parameters and the component's width, depth and height; each placed component can have its own parameter values; families are built from boxes only |
| Type selector for new elements | done | walls, floors, doors, windows and components, in Properties while the tool is active |
| Clipboard: copy, cut, paste, paste to another level | done | Ctrl/Cmd+C, X, V; pasting on another level lands in the same place |
| User Interface toggles (Properties, Project Browser, status bar) | done | View tab |
| Parametric constraints (locks, equal spacing, aligned-to) | done | a linear dimension can be locked, holding and driving the walls, columns and beams it is tied to; three or more walls can be kept equally spaced; a wall can be kept on a grid line or a reference plane and follows it |
| Bidirectional associativity across views | done | plan, 3D, schedules, sheets and properties share one model; dimensions follow the wall ends, columns, beams and grid lines they are drawn on |
| Phasing | done | named phases, created and demolished per element, a phase to view by; a phase filter sets how existing work (greyed, as new, hidden) and demolished work (red, hidden) show; schedules and the IFC export follow the phase shown |
| Design options | done | named options in option sets; elements assigned in Properties; the views show the main model plus one option of each set; accept what is shown as the design |
| Worksets / multi-user worksharing | done | a central project on the worksharing server (`npm run share`, a Rust program; this machine only by default); a shared password, or with USERS an account and password for each person so that nobody acts under another's name; worksets that elements are put in; check-outs that the editor and the server both enforce |
| Units and project settings | done | lengths in mm, cm, m, inches, feet, or feet and inches with fractions (per browser) wherever they are typed or shown: Properties, the ribbon, the lists, schedules (on screen, on sheets and as CSV) and annotations |
| Selection: multi-select, window select | done | shift-click and a selection box; group move, copy, rotate, mirror, delete |
| Selection filters, select all instances | done | Select all instances on the level by kind and type; a filter that keeps chosen kinds in the selection |

## Architecture tab

| Feature | Status | Notes |
|---|---|---|
| Wall | done | chained drawing, typed lengths, snapping, types |
| Wall layers / compound structure | done | Edit Assembly: layers with function, material, thickness and core flag; each layer is its own body in its own material in 3D, and a line in a fine plan; the IFC export carries each type's layers and materials; a wall's exterior finish can wrap into its openings at the jambs, the layers behind stopping short (3D and the render; not at heads and sills, and not in the IFC export) |
| Wall location line | done | centreline, either finish face, the middle of the core or either face of the core, the core being found from the wall type's layers |
| Wall function, structural usage, base offset, flip | done | function is on the type |
| Top constraint to a level | done | a wall tied to a level keeps reaching it when the level moves; top offset |
| Attach walls to a roof | done | a wall can follow the underside of a pitched roof, or stop under a flat roof or the floor of the level above, whatever is overhead or one you name, in 3D and in the IFC export |
| Slanted walls | done | angle from vertical in 3D and IFC; doors and windows lean with the wall; the plan shows the wall where it is cut, with a fine line at its foot; it is clicked and dragged by its foot |
| Tapered walls, wall profile editing | done | a thickness at the top for a taper; the top edge edited as points along the wall; rectangular cut-outs are made with wall openings |
| Wall joins and clean-up | done | two walls meeting at a corner are mitred, or butt jointed with either running through; three or more meeting at a point are cut to close on it, a wall that carries straight through staying whole; in 3D, plans and the IFC export; either end can be set not to join; joined ends follow when dragged; a wall that is both joined and attached to a roof or floor above is exported face by face, with its cut ends and the top it follows |
| Curved and elliptical walls, sweeps and reveals, embedded walls | done | curved walls by a bulge at the middle, in plan, 3D, IFC and room detection, hosting doors and windows round the arc; a sweep along a wall's face (a cornice or skirting); a reveal (a groove of a height and depth cut along the exterior face, in 3D and the render); an elliptical wall made of twelve curved walls round an ellipse, from a line drawn as its long axis (within 20 mm of the true curve) |
| Door, Window | done | hosted, cut openings, slide along the wall |
| Door and window types, swing direction, flip | done | project-owned types (name, size, sill, leaves, swing/sliding/fixed) with a type editor; hinge side and flip |
| Door and window families | done | 95 doors and 83 windows with frames, trim, panels, glass, bars and handles, among them arched, round, oval, eight-sided, bay and corner ones, which cut the wall to their own outline; the plan and the wall quantities still take a shaped one by its full width and height |
| Stair and railing types | done | cast-in-place (sloping underside, measured from a Revit file), precast and assembled (treads, risers, stringers) stairs; guardrails and handrails, rectangular or pipe, and the glass panel railing |
| Component | done | 655 built-in families under the names in Autodesk's published library index (furniture, casework, plumbing, lighting, electrical, mechanical, specialty, laboratory, kitchen and shop equipment, site, parking, planting, people, balusters, skylights, curtain wall panels, sports fields, flat symbols), each built from its own pieces and picked by picture in Load family, plus your own, with size, material and identity fields; people are simple figures, not photographs; skylights and curtain wall panels are placed as components and do not cut the roof or fill a curtain wall by themselves |
| In-place extrusion (solid and void) | done | boundary, start and end, material; a blend to a smaller or larger top, in 3D and the IFC export; a void cuts the walls and slabs it passes, in 3D and IFC; a rectangle swept along a model line through its corners (3D and the render only); a solid's work plane can be tilted about the first edge of its outline, in 3D and the IFC export (voids and masses stay level) |
| Column (architectural) | done | rectangular |
| Roof by footprint | done | flat; hip on any outline with hips, valleys and ridges; gable ends chosen edge by edge on any outline; overhang; in 3D and the IFC export |
| Roof by extrusion, by face; fascia, gutter, soffit | done | a section pushed along a rectangle (shed, butterfly, barrel vault, or your own points); fascia boards, gutters and a soffit under the overhang (3D only); a flat roof from the top of a mass; roof panels laid on the sloping faces of a mass that narrows or widens, each a thin solid on its own tilted plane (they meet at the hips without being trimmed to each other) |
| Ceiling | done | boundary and height |
| Floor | done | boundary by corners or rectangle, layered types; no slope or openings |
| Sketch aids: rectangle, polygon, circle | done | for floors, roofs, ceilings, rooms and extrusions: corner by corner with straight edges or arcs through a point, a rectangle, a regular polygon or a circle (arcs and circles are kept as short straight edges) |
| Curtain wall, curtain grid, mullion | done | glass or solid panels in a grid of mullions, evenly spaced or with the upright lines at places of your own; doors and windows stand in it, framed by mullions |
| Stair | done | straight, straight with a landing, L (quarter turn round a landing), winder (quarter turn on three treads), U (half turn), spiral round a post, and sketched flight by flight along any corners with a landing at each turn (flights are added and sized in Properties); zooming to fit goes by the first flight |
| Railing | done | runs with posts, mid and top rail, drawn click by click along a path, level or climbing to their end; handrails on a stair's flights, round its landings and round a spiral |
| Ramp | done | straight and solid, with an optional level landing half way up, or turning left or right round a landing at the head of its first flight; in plan, 3D and the IFC export (a turning ramp is exported flight by flight); zooming to fit and clicking go by the first flight |
| Model text, model line, model group | done | model lines in plan and 3D; model text lying on its floor in 3D; model groups picked and moved as one, copied as groups, and saved to and loaded from files |
| Room, room separator, room tag | done | click inside walls to place a room at their faces, and it follows those walls when they move; room separation lines; sketch as an alternative; name, department, area, tags |
| Area and area boundary, colour-fill legends | done | colour fill by name, department or area band, with a legend; areas with a boundary of their own, shown in Area plans only and listed in an Areas schedule |
| Openings: by face, shaft, wall, vertical, dormer | done | shaft openings through floors, ceilings, flat roofs and the sloping faces of pitched roofs (a skylight or chimney opening), in 3D and the IFC export; empty wall openings (door height or with a sill); a flat-roofed dormer over an opening in a pitched roof (walls standing on the roof, a flat roof on them and a window to the front), in 3D and the render; it is not in the IFC export, and has no gabled form |
| Reference planes, work planes | done | named reference planes as guide lines in plan; points snap onto them and onto grid lines; a wall can be kept on a reference plane and follows it; an in-place solid can be drawn on a work plane tilted about its first edge, and sweeps and extrusions lifted off the level; walls, floors and the other elements are always drawn on a level |

## Structure tab

| Feature | Status | Notes |
|---|---|---|
| Structural column | done | the same element as the architectural column; can be turned to any angle; base plate, load and reinforcement |
| Beam | done | rectangular, rolled I, channel or tube section hung from the top of the level, in 3D and in the IFC export as its own profile; beam systems; braces; trusses from a line |
| Structural wall and floor | done | structural usage on walls; a floor can be marked structural, shown in its schedule and in the IFC export |
| Foundation: isolated | done | pad footings, strip foundations under walls and slab foundations (the pad element, exported as a base slab) |
| Rebar, area and path reinforcement, fabric | done | main bars and links on columns, beams and wall foundations, mesh in floors and slab foundations, and path reinforcement (bars square to a model line at a spacing), drawn in 3D; a schedule with steel weight |
| Analytical model, loads, boundary conditions | done | line loads on beams and axial loads on columns; each beam checked for how it is held (resting on both ends, built in at both, or a cantilever); beams in one line with the columns under them solved together as a plane frame by the stiffness method, under gravity and a sideways load at each floor (end and span moments, axial force, shear, joint movement), checked against textbook cases; frames are taken plane by plane, not in three dimensions |
| Links to analysis packages (ETABS, STAAD and others) | backlog | set aside until there is more information on which packages and how they are to be linked; they are proprietary third-party software |

## Steel and Precast tabs

| Feature | Status | Notes |
|---|---|---|
| Steel connections, plates, bolts, welds, cuts | done | an end plate (bolted, or welded all round) or a fin plate with its bolts at either end of a beam or brace, and a base plate with anchors under a column, built in 3D, listed in a Steel connections schedule and exported to IFC as plates; a cope (the top cut away for a length and depth) at either end of a beam, in 3D |
| Precast segmentation and shop drawings | done | a wall can be cast in panels no wider than a width given: joints and lifting inserts show in 3D, a Precast panels schedule lists each panel's size, weight and inserts, and a shop drawing of each panel (its size, the openings cast into it, its inserts and its weight) can be looked over and saved as SVG; panels are of equal width, and reinforcement is not drawn on them |

## Systems tab (MEP)

| Feature | Status | Notes |
|---|---|---|
| Ducts | done | straight rectangular runs at a height, or flexible round ones, with fittings (elbow, tee, cross, and a transition where sizes change) where runs meet; diffuser, damper, fan and air handling unit families |
| Pipes | done | straight round runs with a slope, with fittings where runs meet; plumbing fixtures, valve and pump families as components; pressure lost along a system's runs and at its fittings |
| Cable trays, conduits, electrical equipment, devices, lighting | done | straight cable trays and conduits with fittings where they meet; panelboard, socket, switch and light families; circuits through Systems |
| Systems, circuits, panel schedules, sizing and analysis | done | named systems with elements assigned in Properties; flow shared among the terminals of a network and each run sized for what it feeds; pressure lost along the runs and at the fittings; circuit load, current, breaker and cable; the index run that the fan or pump must overcome, and how far each other branch is throttled to balance |
| Fabrication parts (LOD 400) | done | a Fabrication parts schedule cuts each duct, pipe, tray and conduit run into stock lengths with its cut piece and joints; a run can be cut into those lengths as runs of their own |

## Insert tab

| Feature | Status | Notes |
|---|---|---|
| Link or import Revit model | partial | `.rvt` shown as a read-only reference, or imported into this editor's own format with the open rvt-rs reader: levels by their Revit names, straight walls on their lines with their Revit types, layers and materials, curtain walls from their panels, doors and windows in their host walls, floors by their outlines, rooms with their numbers and names, placed families as components of their size, and Revit names kept, all mapped from what the reader decodes; roofs, stairs, columns and beams are measured from the shapes it recovers; openings cut in walls come in as empty openings; how much is read depends on the file's Revit release (the reader covers 2024 to 2027 best); tried on six small sample files from Revit 2019, 2020 and 2023, not on a full building model |
| Export IFC | done | IFC4; validated by parsing with web-ifc |
| Export glTF | done | |
| Export `.rvt` | blocked | no open tool writes a file Revit opens; the file format was studied and a staged design for a Rust writer is in `docs/rvt-export-design.md`, with what stops it: tested on Autodesk's own online viewer, a file with any stream re-packed is refused as corrupt, even with unchanged content, because each stream carries an integrity block that cannot be computed; the routes that work are IFC opened in Revit, or a script run inside Revit |
| Link or import IFC | done | an `.ifc` shown as a read-only reference (read in Rust by the `ifc-lite` crates), or imported as an editable project: straight walls with a wall type for each kind and its layers and materials where the file gives them, flat slabs with their holes as shafts, hip and gable roofs, doors, windows, columns, straight stairs, ramps, railings, pad footings and beams are measured from their shapes, with levels from where the walls stand and each element's IFC name kept as a parameter; curved walls come back curved, from the circles their faces lie on; a stair that turns comes back sketched along its line of travel, with a landing at each turn (a half-turn stair only roughly); kinds of element the editor has no match for are counted and left out, to be seen by linking the file as well What is imported is drawn in 3D with the file's own shapes and colours (frames, handles, mullions, glass) until it is changed; a door or window made larger keeps its handle and frame; every piece can be listed and seen alone; an exported IFC keeps the shapes and colours of doors, windows, glazing, stairs and railings. A glazed wall of another length keeps its panes and bars. A saved `.bim.json` keeps the shapes too |
| Link or import CAD (DWG, DXF, DGN), SKP, 3DM, OBJ, STEP | partial | text DXF line work (lines, polylines, circles, arcs and placed blocks) and its text as a plan underlay, with ellipses and splines as short lines, and drawing catches on its line ends so that it can be traced; a level's plan exported as DXF on a layer for each kind of element; hatches as their boundaries; OBJ and STL models as a reference in 3D and under the plan; no SKP, 3DM or STEP; DWG and DGN are proprietary formats |
| Import PDF and images as underlays | done | a picture (PNG, JPEG, SVG) or a page of a PDF under the plan at a set width; PDF pages are drawn by the Rust `hayro` crate in its own WebAssembly module, fetched when first used; not saved with the project |
| Point clouds | done | a scan as a .las, .laz or .e57 file, a text or binary .ply, or a text file of points (.xyz, .pts, .txt, .csv), read in Rust, is shown in 3D in its own colours or by height, with a slice a metre up under the plan; thinned evenly above 1.5 million points; drawing catches on the points of the slice; a scan on show is kept in the saved project file, thinned to 40,000 points at most, and shown again when the file is opened (the browser's autosave and the worksharing server do not keep it); no .rcp, which is Autodesk's own closed format |
| Load family, load as group | done | load and save family files (.family.json); load a group file onto a level as one group |

## Annotate tab

| Feature | Status | Notes |
|---|---|---|
| Aligned dimension | done | between two points; drawn between wall ends, column centres, beam ends or grid lines it is tied to them and follows them |
| Linear, angular, radial, diameter, arc-length dimensions | done | linear (across or down), angular, radial and diameter; linear ones tie to wall ends, column centres, beam ends and grid lines; drawn between the two ends of a curved wall, a dimension reads the length round its arc |
| Spot elevation, spot coordinate, spot slope | done | spot elevation (the level's height, plus the ground's over a toposurface), spot coordinate, and spot slope reading the ramp, pitched roof or ground under it |
| Text | done | several lines, bold and italic, plain, serif or fixed-width lettering, with an optional leader arrow |
| Tag by category | done | reads the element's name, type or family, material, area or any project parameter, with words of your own before and after, in a box, round or pointed outline |
| Tag all, room tag, area tag, material tag, keynotes | done | Tag all not tagged; material and area tags; keynotes as a parameter a tag reads, with a keynote table loaded from a file and a keynote legend on sheets |
| Detail line, region (filled, masking), detail component, insulation | done | detail lines, filled and masking regions, and batt insulation on plans; detail components for a steel I section, a timber section and a masonry unit, and ones of your own made from drawn lines |
| Symbols, revision cloud | done | revision clouds and a revision table on sheets; a north arrow; drafting symbols on plans (break line, centre line, level mark, slope arrow, arrow), and symbols of your own made from drawn lines |

## View tab

| Feature | Status | Notes |
|---|---|---|
| Floor plan per level | done | |
| 3D view (perspective orbit) | done | |
| Elevations (north, south, east, west) and top view | done | camera views of the 3D model, placed on sheets as hidden-line drawings; text, dimensions and spot elevations can be drawn on the four elevations, catching on the model's corners, and show on sheets; a point placed on an element is tied to it and follows it when it moves or changes size (by the element's outline on the view, so a point part-way along a sloping edge follows less exactly) |
| Visual styles | done | shaded, realistic (soft sun shadows, a lit sky, and materials' own roughness, metal and surface pictures), shaded with edges, hidden line, wireframe; and a ray-traced still of the view from the Render button |
| Section | done | a line in plan gives a cut, flat view of the model, each cut element filled in a shade of its own material; it can be placed on a sheet and annotated with text, dimensions and spot elevations |
| Callout, drafting view, legend | done | callouts framed on a plan and shown enlarged on a sheet; a legend view of materials, line types and colour fill; drafting views kept under a name, showing only the lines, regions, text and dimensions drawn in them, which show in no other view, and placed on sheets |
| Reflected ceiling plan, structural plan, area plan | done | plan kinds (floor, reflected ceiling, structural, services, area) as category presets; a plan can be kept as a named view in the project, listed under Floor Plans, with its level, kind, detail, cut height and what it shows; a second plan window shows another kind or level beside the first |
| Camera and walkthrough | done | a walkthrough view at eye height, walked with the keyboard; saved cameras (per browser), a path that glides through them in turn, and that walk saved as a video |
| Schedules / quantities | done | columns per category with a column chooser, totals, CSV export; sort and filter; rows gathered by any column with a count and subtotals; columns of your own worked out by a formula over the others, kept in the project; a row selects its element; rows follow the phase and design option shown; sizes, names and marks can be typed over in the cells (values that come from a type or are measured are not typed over) |
| Sheet list, note block | done | sheet list; general notes as a note block on sheets |
| Sheets, title blocks, print to PDF | done | sheets stored in the project with several views, shared evenly or dragged into place; a title block with fields you set, as a strip across the foot or a block in the corner |
| Viewports, sheet list, revisions on sheets | done | sheet list, revisions with a table on every sheet; views dragged and sized on the sheet, or placed by typed position |
| Visibility/Graphics by category, per view kind | done | plan and 3D; remembered per browser |
| Hide in view, reveal hidden | done | until the session ends |
| Graphic overrides per element, view templates, filters | done | a colour per element in the views (per session); view templates saved in the browser; view filters that colour, hide, dash or thicken elements by rule, in plan and 3D |
| View range, crop region, scale, detail level | done | plan cut plane height; view depth; a drawing scale on screen, kept with a saved view; coarse, medium and fine detail; crop to the model or to a callout |
| Section box | done | six sliders cut into the 3D model from each side; the whole building or one floor by itself, without its ceilings or the roof over it, also for linked `.rvt` and IFC files by the storeys they name |
| Services by trade | done | mechanical, electrical and plumbing each shown or hidden in the plan and 3D with a box in the Project Browser: lines, fixtures and equipment, or the lines only |
| Rendering, sun and shadows | done | sun shadows for a latitude, date and hour; a ray-traced render of the 3D view, drawn in the page a pass at a time and saved as a PNG: sunlight with true shadows, light from the sky and thrown back once from nearby surfaces, and glass that lets light through; plain colours only (no surface pictures, mirror reflections or artificial lights) |

## Modify tab

| Feature | Status | Notes |
|---|---|---|
| Move (drag), stretch by handles | done | plan only |
| Copy | done | offset copy; Ctrl/Cmd+D |
| Rotate | done | quarter turns, or by any angle about the middle of the selection; columns and components turn with it |
| Mirror | done | left to right, top to bottom, or across a line you draw, keeping the original if wanted |
| Array | done | linear, and radial round a centre you click |
| Delete | done | |
| Align, offset, trim/extend to corner, split | done | walls, beams, ducts, pipes, railings, ramps and grid lines can be extended or trimmed to the line of another; offset; trim two walls to a corner; split |
| Scale, pin | done | scale about the middle of the selection (lines and boundaries stretch, sections stay); pin in place |
| Join / unjoin geometry, cut, paint, wall joins | done | a void extrusion cuts the walls, floors, ceilings, pads and flat roofs it passes, in 3D and in the IFC export; paint; a column can be joined into the walls it stands in, which are then cut away where it is (3D, quantities and the IFC export), and unjoined again; walls join at their ends as above |
| Copy / paste between levels, match type, create similar | done | copy, cut and paste to the same place on another level; Create similar; Match type |
| Measure | done | between two points in plan |

## Massing & Site tab

| Feature | Status | Notes |
|---|---|---|
| Conceptual mass, mass floors, model by face | done | an extrusion as a mass, with its mass floors and gross floor area; floors, walls, a curtain system and a flat roof made from the mass on the levels it passes; a mass may narrow or widen toward its top, each level taking the outline and area it has at that height; roof panels on its sloping faces; curved sides come from arcs in its outline, as short flat faces; masses are extrusions and blends: there are no doubly curved or freely shaped faces |
| Toposolid / toposurface, building pad, property line | done | toposurface from points with heights (plan with contour lines, 3D, IFC), building pad that cuts the ground in 3D and in the IFC export, subregions of the ground with their own surface (a road or paving) in plan and 3D, grading the ground inside a subregion to a height, property line |
| Site and parking components | done | tree, car, parking space, bench, lamp post, bollard and cycle stand families, beside the toposurface, building pad and property line tools |

## Collaborate, Analyze, Manage, Add-ins

| Feature | Status | Notes |
|---|---|---|
| Worksharing, sync with central, coordination review | done | create, open and synchronise with central; element-by-element merge, first to synchronise wins a conflict; what came in from others is named and selected; a notice when someone else synchronises; an optional server password |
| Organisation server and live collaboration | done | `npm run server`: set up for one person or an organisation; sign-in with an emailed code for the allowed domains; projects saved on the server, shared by email or link; everyone editing at once, an element borrowed by changing it, with requests to hand it over; an MCP server online with access keys; see `docs/organisation-server.md` |
| Clash detection | done | Interference check between two groups on the elements' real shapes (one passing through the other, or lying inside it; touching is not reported), with a tolerance you set; click a result to select the pair, or save the list as a CSV report |
| Energy, daylight, heating and cooling loads, carbon | done | a steady-state heat-loss estimate (fabric and ventilation); a peak cooling load with sun through the windows by the way they face and internal gains; an average daylight factor for each room; embodied carbon of walls and slabs from typical figures; a summer day hour by hour (sun moving round the windows, the fabric's weight storing heat, the cooling to hold 24 °C and the temperature if left alone); and a whole year hour by hour from an EnergyPlus weather file (.epw), giving heating and cooling by month and their peaks; the building is one zone, with no blinds, plant or schedules beyond people in by day |
| Material Browser | done | project materials with Identity, Graphics, Physical and Thermal properties, roughness and metal, and a picture of the surface laid by the metre in 3D; search, categories, new, duplicate, delete; a material library saved to a file and loaded into other projects |
| Paint | done | paints whole elements with the Paint tool; a wall can also be painted on its exterior or its interior face alone, from Properties (shown in 3D and the render; the IFC export keeps the wall's own material) |
| Material take-off | done | Materials schedule: volume, mass and cost of every material in walls, slabs and roofs (layer by layer), columns, beams, braces and footings |
| Project parameters, shared parameters, project units | done | project parameters (text, number, yes/no) by category, edited in Properties and listed in a schedule; saved to a file and loaded into other projects, each with an id of its own that stays the same across them |
| Purge, transfer project standards, warnings review | done | Purge unused materials and types; transfer materials, types and families from another project file; a warnings review |
| Visual programming (Dynamo-style) | done | a Graph editor on the Manage tab: nodes for numbers, ranges, points, grids and circles and a formula node of your own, wired by clicking, that build walls, columns and floors; a run is one undo step; graphs kept in the browser and saved to files |
| Scripting API and plug-ins | done | a script console running JavaScript against the editor's own commands, a run being one undo step; saved scripts appear as buttons of their own on the Manage tab and are passed on as a pack file |
| Issue tracking | done | issues with status and note, tied to elements and saved in the project, and saved as a CSV list |

## Sources

- [Key features of Autodesk Revit](https://www.autodesk.com/in/products/revit/features)
- [Key features of Revit LT](https://www.autodesk.com/in/products/revit-lt/features)
- [Revit help: Align, Offset and other Modify tools](https://help.autodesk.com/cloudhelp/2025/ENU/Revit-Model/files/GUID-33CE9B38-CACD-47D6-936B-01776C4BC324.htm)
- [Revit help: detail views and callouts](https://help.autodesk.com/cloudhelp/2018/ENU/Revit-DocumentPresent/files/GUID-34B3A4F2-8D79-4475-8AFD-D8C108F30130.htm)
