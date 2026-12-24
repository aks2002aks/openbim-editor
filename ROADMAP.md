# Roadmap: feature parity with a full BIM authoring suite

The goal is an original, open-source web BIM editor that covers what Autodesk Revit offers, built as our own software with our own interface artwork. This file tracks that feature set against what the editor does today. It is organised the way Revit's ribbon is, because that is how its users think about the tools.

Status: **done** works today · **partial** works with stated limits · **todo** not started · **blocked** needs something outside this codebase.

Sources for the feature set: Autodesk's Revit feature pages and product help (links at the end), plus the feature list supplied for this project.

## Platform

| Feature | Status | Notes |
|---|---|---|
| Own project format, save/open, autosave | done | `.bim.json`; autosave is per browser |
| Undo / redo | done | one step per edit or drag |
| Levels (datum) | done | add, rename, elevation, height; no delete yet |
| Grids | done | auto-numbered or lettered; plan only |
| Properties palette | done | per element type |
| Project browser with search | done | views, schedules, elements by category |
| Tabbed and tiled views, resizable panels | partial | one plan window and one 3D window; no free tiling |
| Quick-access bar, ribbon tabs | done | Architecture, Annotate, Insert, View, Modify |
| Keyboard shortcuts | partial | tool keys, undo/redo, delete, duplicate; not customisable |
| Type system (families and types) | partial | fixed wall types only; no user-defined families |
| Parametric constraints (locks, equal spacing, aligned-to) | todo | |
| Bidirectional associativity across views | partial | plan, 3D, schedules and properties share one model; dimensions are not associative |
| Phasing and design options | todo | |
| Worksets / multi-user worksharing | todo | needs a server |
| Units and project settings | todo | millimetres only |
| Selection: multi-select, window select | done | shift-click and a selection box; group move, copy, rotate, mirror, delete |
| Selection filters, select all instances | todo | |

## Architecture tab

| Feature | Status | Notes |
|---|---|---|
| Wall | done | chained drawing, typed lengths, snapping, types |
| Wall layers / compound structure | todo | types set thickness and colour only |
| Wall joins and clean-up | partial | walls overlap at corners; joined ends follow when dragged |
| Curved walls, sloped walls, sweeps and reveals | todo | |
| Door, Window | done | hosted, cut openings, slide along the wall |
| Door and window types, swing direction, flip | todo | one size each, editable |
| Component (loadable families) | todo | needs a family system |
| Column (architectural) | done | rectangular |
| Roof by footprint | partial | flat; hip on rectangles; single peak otherwise; no overhang |
| Roof by extrusion, by face; fascia, gutter, soffit | todo | |
| Ceiling | done | boundary and height |
| Floor | done | boundary and thickness; no slope or openings |
| Curtain wall, curtain grid, mullion | todo | |
| Stair | partial | straight single flight; no landing, U or L shapes |
| Railing | partial | straight runs with posts, mid and top rail; not hosted on stairs |
| Ramp | partial | straight, solid; no landings |
| Model text, model line, model group | todo | |
| Room, room separator, room tag | partial | drawn by boundary, not detected from walls |
| Area and area boundary, colour-fill legends | todo | |
| Openings: by face, shaft, wall, vertical, dormer | todo | |
| Reference planes, work planes | todo | |

## Structure tab

| Feature | Status | Notes |
|---|---|---|
| Structural column | partial | same element as the architectural column |
| Beam, beam system, brace, truss | todo | |
| Structural wall, floor, foundation (isolated, wall, slab) | todo | |
| Rebar, area and path reinforcement, fabric | todo | |
| Analytical model, loads, boundary conditions | todo | |
| Links to analysis packages (ETABS, STAAD and others) | blocked | proprietary third-party software |

## Steel and Precast tabs

| Feature | Status | Notes |
|---|---|---|
| Steel connections, plates, bolts, welds, cuts | todo | |
| Precast segmentation and shop drawings | todo | |

## Systems tab (MEP)

| Feature | Status | Notes |
|---|---|---|
| Ducts, fittings, air terminals, mechanical equipment | todo | |
| Pipes, fittings, plumbing fixtures, sprinklers | todo | |
| Cable trays, conduits, electrical equipment, devices, lighting | todo | |
| Systems, circuits, panel schedules, sizing and analysis | todo | |
| Fabrication parts (LOD 400) | todo | |

## Insert tab

| Feature | Status | Notes |
|---|---|---|
| Link Revit model | partial | `.rvt` shown as a read-only reference; geometry depends on the file's Revit release |
| Export IFC | done | IFC4; validated by parsing with web-ifc |
| Export glTF | done | |
| Export `.rvt` | blocked | no open tool writes a file Revit opens; Autodesk's cloud Revit engine is the one real route |
| Link or import IFC | todo | |
| Link or import CAD (DWG, DXF, DGN), SKP, 3DM, OBJ, STEP | todo | DWG and DGN are proprietary formats |
| Import PDF and images as underlays | todo | |
| Point clouds | todo | |
| Load family, load as group | todo | |

## Annotate tab

| Feature | Status | Notes |
|---|---|---|
| Aligned dimension | partial | between two points; not tied to elements |
| Linear, angular, radial, diameter, arc-length dimensions | todo | |
| Spot elevation, spot coordinate, spot slope | todo | |
| Text | partial | single line; no leaders or formatting |
| Tag by category | partial | names the element; no tag families or parameters |
| Tag all, room tag, area tag, material tag, keynotes | todo | |
| Detail line, region (filled, masking), detail component, insulation | todo | |
| Symbols, revision cloud | todo | |

## View tab

| Feature | Status | Notes |
|---|---|---|
| Floor plan per level | done | |
| 3D view (perspective orbit) | done | |
| Elevations (north, south, east, west) and top view | partial | camera views of the 3D model; not annotatable drawings |
| Visual styles | partial | shaded, shaded with edges, hidden line, wireframe; no realistic or ray trace |
| Section, callout, drafting view, legend | todo | |
| Reflected ceiling plan, structural plan, area plan | todo | |
| Camera and walkthrough | todo | |
| Schedules / quantities | partial | fixed columns per category, totals, CSV export; not editable, no filter or sort |
| Material take-off, sheet list, note block | todo | |
| Sheets, title blocks, print to PDF | partial | one floor-plan sheet per level at a standard scale, A4 to A1; fixed title block, one view per sheet |
| Viewports, sheet list, revisions on sheets | todo | |
| Visibility/graphics overrides, view templates, filters | todo | |
| View range, crop region, scale, detail level | todo | |
| Section box | todo | |
| Rendering, sun and shadows | todo | |

## Modify tab

| Feature | Status | Notes |
|---|---|---|
| Move (drag), stretch by handles | done | plan only |
| Copy | done | offset copy; Ctrl/Cmd+D |
| Rotate | partial | quarter turns about the element's middle |
| Mirror | partial | about the element's middle; no pick-axis or draw-axis |
| Array | partial | linear; no radial |
| Delete | done | |
| Align, offset, trim/extend to corner, split | partial | walls only; offset also on other lines; no trim to a single boundary |
| Scale, pin | todo | |
| Join / unjoin geometry, cut, paint, wall joins | todo | |
| Copy / paste between levels, match type, create similar | todo | |
| Measure | todo | |

## Massing & Site tab

| Feature | Status | Notes |
|---|---|---|
| Conceptual mass, mass floors, model by face | todo | |
| Toposolid / toposurface, building pad, property line | todo | |
| Site and parking components | todo | |

## Collaborate, Analyze, Manage, Add-ins

| Feature | Status | Notes |
|---|---|---|
| Worksharing, sync with central, coordination review | todo | needs a server |
| Clash detection | todo | |
| Energy, daylight, heating and cooling loads, carbon | todo | |
| Materials library and editor | todo | |
| Project parameters, shared parameters, project units | todo | |
| Purge, transfer project standards, warnings review | todo | |
| Visual programming (Dynamo-style) | todo | |
| Scripting API and plug-ins | todo | |
| Issue tracking, mobile and offline field sync | todo | needs a server |

## Sources

- [Key features of Autodesk Revit](https://www.autodesk.com/in/products/revit/features)
- [Key features of Revit LT](https://www.autodesk.com/in/products/revit-lt/features)
- [Revit help: Align, Offset and other Modify tools](https://help.autodesk.com/cloudhelp/2025/ENU/Revit-Model/files/GUID-33CE9B38-CACD-47D6-936B-01776C4BC324.htm)
- [Revit help: detail views and callouts](https://help.autodesk.com/cloudhelp/2018/ENU/Revit-DocumentPresent/files/GUID-34B3A4F2-8D79-4475-8AFD-D8C108F30130.htm)
