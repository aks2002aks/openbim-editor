/* tslint:disable */
/* eslint-disable */

/**
 * See `bim_core::drawing`. Each list can be taken once.
 */
export class Drawing {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    bounds(): Float32Array;
    edges(): Float32Array;
    /**
     * JSON: `{ items, shapes, copies }`.
     */
    facts(): string;
    normals(): Float32Array;
    places(): Float32Array;
    positions(): Float32Array;
}

/**
 * A project with its history, clipboard and the drag in progress. Every
 * change the interface makes to a project is a method here.
 */
export class Editor {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * A patch the server has accepted: `own` when it was made here.
     */
    accept(patch: string, own: boolean): boolean;
    /**
     * Fill the box around a boundary with beams. Returns how many were made.
     */
    addBeamSystem(level: string, boundary: Float64Array, spacing: number): number;
    addColumn(level: string, x: number, y: number): string;
    addComponent(level: string, family: string, x: number, y: number): string | undefined;
    addCurtainWall(level: string, ax: number, ay: number, bx: number, by: number): string;
    /**
     * `shape` is "line", "region", "mask" or "cloud".
     */
    addDetail(level: string, shape: string, boundary: Float64Array): string;
    addDimension(level: string, ax: number, ay: number, bx: number, by: number): string;
    /**
     * `kind` is "linear", "radial", "spot" or "angular" (which also needs the end of its second arm).
     */
    addDimensionOf(level: string, kind: string, ax: number, ay: number, bx: number, by: number, cx?: number | null, cy?: number | null): string;
    /**
     * A toposurface from `[x, y, height, …]`, three numbers a point.
     * An elliptical wall round a long axis from (ax, ay) to (bx, by), `short` across. Returns how many walls it is made of.
     */
    addEllipseWalls(level: string, ax: number, ay: number, bx: number, by: number, short: number): number;
    addExtrusion(level: string, boundary: Float64Array): string;
    addFooting(level: string, x: number, y: number): string;
    addGrid(ax: number, ay: number, bx: number, by: number): string;
    addLevel(): string;
    /**
     * `role` is "beam", "duct" or "pipe".
     */
    addMember(level: string, role: string, ax: number, ay: number, bx: number, by: number): string;
    addOpening(wall_id: string, kind: string, offset: number, type_id?: string | null): string | undefined;
    addRailing(level: string, ax: number, ay: number, bx: number, by: number): string;
    addRamp(level: string, ax: number, ay: number, bx: number, by: number): string;
    addRoom(level: string, boundary: Float64Array): string;
    /**
     * The room around a point, found from the walls. Refused if the point is not enclosed.
     */
    addRoomAt(level: string, x: number, y: number): string;
    addSection(ax: number, ay: number, bx: number, by: number): string;
    addShaft(level: string, boundary: Float64Array): string;
    /**
     * `boundary` is `[x, y, x, y, …]`.
     */
    addSlab(level: string, kind: string, boundary: Float64Array, floor_type?: string | null): string;
    addStair(level: string, ax: number, ay: number, bx: number, by: number): string;
    addTag(level: string, target_kind: string, target_id: string, x: number, y: number): string;
    addText(level: string, x: number, y: number): string;
    addTopo(level: string, xyz: Float64Array): string;
    /**
     * A truss between two points, `depth` metres deep. Returns how many members it is made of.
     */
    addTruss(level: string, ax: number, ay: number, bx: number, by: number, depth: number): number;
    addWall(level: string, ax: number, ay: number, bx: number, by: number, type_id?: string | null): string;
    /**
     * A strip foundation under each selected wall. Returns how many were made.
     */
    addWallFoundations(selection: string): number;
    alignWalls(reference: string, wall: string): void;
    /**
     * The middle of an element, as `[x, y]`.
     */
    anchor(kind_word: string, id: string): Float64Array | undefined;
    array(selection: string, count: number, dx: number, dy: number): void;
    /**
     * Copies round a centre; returns the copies, as JSON.
     */
    arrayRadial(selection: string, cx: number, cy: number, count: number, degrees: number): string;
    beginBatch(): void;
    /**
     * The extent of a level's elements as `[minX, minY, maxX, maxY]`.
     */
    bounds(level: string): Float64Array | undefined;
    /**
     * From a mass: `what` is "floors" or "walls". Returns how many were made.
     */
    buildFromMass(id: string, what: string): number;
    canRedo(): boolean;
    canUndo(): boolean;
    /**
     * Take in the server's whole copy, keeping what was done here since.
     */
    catchUp(json: string): void;
    /**
     * The elements of one group that run into those of another by more than `tolerance` millimetres, as JSON:
     * `{ found: [{ firstKind, first, secondKind, second, at }], first, second }`.
     */
    clashes(first: string, second: string, tolerance: number): string;
    clearEqualSpacing(selection: string): void;
    clipboardExport(): string;
    clipboardImport(json: string): number;
    /**
     * Whether a point is inside a floor, roof, ceiling or room.
     */
    contains(kind_word: string, id: string, x: number, y: number): boolean;
    /**
     * Returns how many elements were copied.
     */
    copy(selection: string, level: string): number;
    delete(selection: string): void;
    deleteFamily(id: string): void;
    deleteMaterial(id: string): void;
    deleteOpeningType(id: string): void;
    deleteSymbol(id: string): void;
    deleteType(id: string): void;
    /**
     * Take hold of an element at (x, y). `part` is "a", "b", "body" or a
     * corner's index; `group` is the whole selection when several move together.
     */
    dragBegin(kind_word: string, id: string, part: string, x: number, y: number, group: string, level: string): void;
    /**
     * True if anything moved.
     */
    dragEnd(): boolean;
    dragTo(x: number, y: number, free: boolean, reach: number): void;
    /**
     * The whole model ready to be drawn: each different component once, with where its copies stand.
     */
    drawing(): Drawing;
    /**
     * Returns the copies, as a selection.
     */
    duplicate(selection: string, dx: number, dy: number): string;
    endBatch(): void;
    extendLine(line: string, boundary: string): void;
    /**
     * Keep every locked dimension at its length by moving the walls it is tied to. Returns how many were put right.
     */
    extendWall(wall: string, boundary: string): void;
    flipWall(id: string): void;
    /**
     * Go back to what the server has: a change made here was refused.
     */
    giveWay(): void;
    /**
     * Grade the ground inside an outline (x, y pairs) to a height above the level. Returns how many toposurfaces changed.
     */
    gradeGround(level: string, xy: Float64Array, height: number): number;
    group(selection: string, name: string): string;
    /**
     * Which handle of an element is within `reach` of a point: "a", "b" or a corner's index.
     */
    handleAt(kind_word: string, id: string, x: number, y: number, reach: number): string | undefined;
    /**
     * An element's handles as `[x, y, x, y, …]`: a line's two ends, or a boundary's corners in order.
     */
    handles(kind_word: string, id: string): Float64Array;
    has(kind_word: string, id: string): boolean;
    /**
     * What a click at (x, y) picks, as JSON `{ kind, id }`. `near` is the
     * pointer's slack in metres, `scale` the pixels to a metre. With `cycle`,
     * a click on the `current` area picks the next one under it.
     */
    hit(level: string, x: number, y: number, near: number, scale: number, current: string | null | undefined, cycle: boolean): string | undefined;
    /**
     * Where a door or window of `width` dropped at (x, y) would sit, as JSON.
     */
    host(level: string, x: number, y: number, width: number, reach: number): string | undefined;
    /**
     * Everything on a level whose middle is inside a box, as a selection.
     */
    inside(level: string, min_x: number, min_y: number, max_x: number, max_y: number): string;
    /**
     * The project as JSON, as the editor saves it.
     */
    json(): string;
    /**
     * An element's name as the project browser lists it.
     */
    label(kind_word: string, id: string): string | undefined;
    /**
     * Open a saved project. Clears the history. The error says why a file cannot be opened.
     */
    load(json: string): void;
    /**
     * What was changed here and is not at the server yet, as a patch in JSON. Undefined when nothing was.
     */
    localChanges(): string | undefined;
    makeSymbol(selection: string, name: string): string;
    /**
     * The material an element shows, as JSON.
     */
    material(kind_word: string, id: string): string | undefined;
    /**
     * `[painted elements, type layers]` that use a material.
     */
    materialUses(id: string): Uint32Array;
    /**
     * Mirror across the line through two points; returns what was mirrored, as JSON.
     */
    mirrorAbout(selection: string, ax: number, ay: number, bx: number, by: number, copy: boolean): string;
    /**
     * A new editor on an empty project. `session` makes its ids unlike any other session's.
     */
    constructor(session: string);
    /**
     * Returns the copies, as a selection.
     */
    offset(selection: string, distance: number): string;
    /**
     * Returns how many elements took the material.
     */
    paint(selection: string, material_id: string): number;
    /**
     * Returns what was pasted, as a selection.
     */
    paste(level: string): string;
    /**
     * How every element stands at a phase, as JSON `{ id: "existing" | "demolished" | "hidden" }`.
     * Elements that are simply new in it are left out.
     */
    phaseStatuses(phase: string): string;
    /**
     * Everything to paint for a level, in order, as JSON.
     */
    plan(level: string): string;
    /**
     * Replace an element with the one in `json`; its id stays.
     */
    put(kind_word: string, id: string, json: string): void;
    putFamily(json: string): void;
    putIssues(json: string): void;
    putKeynotes(json: string): void;
    putLevel(id: string, json: string): void;
    putMaterial(json: string): void;
    putNotes(json: string): void;
    putOpeningType(json: string): void;
    putOptions(json: string): void;
    putParameters(json: string): void;
    /**
     * Replace the project's phases, given as JSON `[{ id, name }, …]`, earliest first.
     */
    putPhases(json: string): void;
    putPlanViews(json: string): void;
    putRevisions(json: string): void;
    /**
     * Set a schedule's own columns: headings with formulas over its other columns.
     */
    putScheduleColumns(schedule: string, json: string): void;
    putSheets(json: string): void;
    putSystems(json: string): void;
    putTitleBlock(json: string): void;
    putType(json: string): void;
    putViewMarks(json: string): void;
    putWorksets(json: string): void;
    redo(): boolean;
    /**
     * Find again the boundary of every room placed from its walls. Returns how many changed.
     */
    refreshRooms(): number;
    /**
     * Start over with an empty project.
     */
    reset(): void;
    /**
     * The boundary a room placed at a point would get, as `[x, y, …]`; empty if it is not enclosed.
     */
    roomBoundaryAt(level: string, x: number, y: number): Float64Array;
    /**
     * Turn by any angle about a point, or about the selection's middle when no point is given.
     */
    rotateBy(selection: string, degrees: number, cx?: number | null, cy?: number | null): void;
    scaleBy(selection: string, factor: number): void;
    /**
     * The whole model as triangles for the 3D view.
     */
    scene(): Scene;
    setAligned(selection: string, grid?: string | null): void;
    /**
     * `key` is "system", "load", "watts" or "rebar"; `json` is its value, or `null` to clear it.
     */
    setData(selection: string, key: string, json: string): void;
    setEqualSpacing(selection: string): void;
    setName(name: string): void;
    setOption(selection: string, option?: string | null): void;
    setPhase(selection: string, field: string, phase?: string | null): void;
    /**
     * Say when the selected elements are built ("created") or taken down ("demolished"). No phase clears it.
     */
    setPinned(selection: string, pinned: boolean): void;
    /**
     * `json` is the value, or `null` to clear it.
     */
    setValue(selection: string, parameter: string, json: string): void;
    setWorkset(selection: string, workset?: string | null): void;
    /**
     * Take the project as it stands as what the server has.
     */
    share(): void;
    /**
     * Snap a point, as `[x, y]`. See `Project::snap`.
     */
    snap(level: string, x: number, y: number, free: boolean, from_x: number | null | undefined, from_y: number | null | undefined, reach: number): Float64Array;
    solveConstraints(): number;
    splitRun(selection: string): string;
    /**
     * Returns the id of the new second half, or nothing if the cut is too near an end.
     */
    splitWall(id: string, distance: number): string | undefined;
    /**
     * Cut a wall in two at the point on it nearest (x, y). Returns the new half's id.
     */
    splitWallAt(id: string, x: number, y: number): string | undefined;
    /**
     * `how` is "rotate", "mirror-x" or "mirror-y".
     */
    transform(selection: string, how: string): void;
    trimWalls(first: string, fx: number, fy: number, second: string, sx: number, sy: number): void;
    typeUses(id: string): number;
    undo(): boolean;
    ungroup(selection: string): number;
    /**
     * Stop measuring against the server's copy.
     */
    unshare(): void;
    /**
     * The id of the wall under a point.
     */
    wallAt(level: string, x: number, y: number, reach: number): string | undefined;
}

/**
 * The model as triangles: one vertex buffer, and a list saying which run of
 * it belongs to which element and how to shade it.
 */
export class Scene {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * JSON: `[{ kind, id, levelId, role, color?, transparency?, start, count }, …]`.
     */
    readonly items: string;
    /**
     * x, y, z of every vertex, three vertices a triangle.
     */
    readonly positions: Float32Array;
}

/**
 * A schedule as JSON: `{ columns, rows, totals }`.
 */
export function buildSchedule(project_json: string, name: string): string;

/**
 * The boxes of a component: six numbers each, centre (x, y, z) then size (x, y, z).
 */
export function componentParts(family: string, width: number, depth: number, height: number): Float64Array;

/**
 * The version of the core, for the editor's About line.
 */
export function coreVersion(): string;

/**
 * The lines along the edges of a run of triangles, six numbers each.
 */
export function edgesOf(run: Float32Array): Float32Array;

/**
 * Whether a run of triangles is a closed solid.
 */
export function isClosed(run: Float32Array): boolean;

/**
 * The lists the interface offers (families, patterns, categories and so on), as JSON.
 */
export function library(): string;

/**
 * A new, empty project as JSON, its one level given this id.
 */
export function newProject(level_id: string): string;

/**
 * Check a saved project and bring it up to date. Returns it as JSON; the
 * error says why the file cannot be opened.
 */
export function parseProject(json: string): string;

/**
 * A level's plan as a text DXF drawing, in millimetres.
 */
export function planDxf(project_json: string, level: string): string;

/**
 * The same from a file's bytes, whatever kind of scan it is: text points, a text or binary PLY, or a LAS file.
 */
export function readCloud(bytes: Uint8Array, most: number): Float32Array;

/**
 * The line work of a text DXF drawing, for an underlay: the number of drawing entities read, then four
 * numbers a segment (x1, y1, x2, y2) in metres with y down the screen.
 */
export function readDxf(text: string): Float64Array;

/**
 * The words written in a text DXF drawing, as JSON: where each starts, its height, its turn and what it says.
 */
export function readDxfText(text: string): string;

/**
 * A scan's points, at most `most` of them: how many the file held, what was taken off their places (three
 * numbers), then six numbers a point: its place with z up, and its colour from 0 to 1 or -1 three times.
 */
export function readPoints(text: string, most: number): Float32Array;

/**
 * A regular polygon as `[x, y, …]`: `sides` corners on a circle about the centre through the corner given.
 */
export function regularPolygon(cx: number, cy: number, px: number, py: number, sides: number): Float64Array;

/**
 * A pitched roof's faces over a boundary given as `[x, y, x, y, …]`: nine
 * numbers a triangle, three corners of (plan x, height above the eaves, plan y).
 */
export function roofTriangles(boundary: Float64Array, pitch_degrees: number): Float64Array;

/**
 * A schedule as CSV.
 */
export function scheduleCsv(project_json: string, name: string): string;

/**
 * The names of the schedules, in the order to list them.
 */
export function scheduleNames(): string[];

/**
 * Whether two solids, each as its triangles' corners, run into each other by more than `clear` metres.
 */
export function solidsClash(a: Float32Array, b: Float32Array, clear: number): boolean;

/**
 * A stair's steps as `[count, going, riser]`, for a run of `length` climbing `rise`.
 */
export function stairSteps(length: number, rise: number): Float64Array;

/**
 * The project as an IFC4 STEP file. `stamp` is the file's timestamp; the two
 * seeds are random numbers from the page, which start the stream of GlobalIds.
 */
export function toIfc(project_json: string, stamp: string, seed_high: number, seed_low: number): string;

/**
 * The same, with the shapes of an imported file for what is still drawn with them: `items` says in JSON what each
 * run of `positions` is (`[{"owner", "kind", "source", "color"?, "clear", "start", "count"}]`).
 */
export function toIfcDetailed(project_json: string, stamp: string, seed_high: number, seed_low: number, positions: Float32Array, items: string): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_drawing_free: (a: number, b: number) => void;
    readonly __wbg_editor_free: (a: number, b: number) => void;
    readonly __wbg_scene_free: (a: number, b: number) => void;
    readonly buildSchedule: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly componentParts: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly coreVersion: (a: number) => void;
    readonly drawing_bounds: (a: number, b: number) => void;
    readonly drawing_edges: (a: number, b: number) => void;
    readonly drawing_facts: (a: number, b: number) => void;
    readonly drawing_normals: (a: number, b: number) => void;
    readonly drawing_places: (a: number, b: number) => void;
    readonly drawing_positions: (a: number, b: number) => void;
    readonly edgesOf: (a: number, b: number, c: number) => void;
    readonly editor_accept: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly editor_addBeamSystem: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly editor_addColumn: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addComponent: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_addCurtainWall: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_addDetail: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_addDimension: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_addDimensionOf: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number) => void;
    readonly editor_addEllipseWalls: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly editor_addExtrusion: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addFooting: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addGrid: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addLevel: (a: number, b: number) => void;
    readonly editor_addMember: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly editor_addOpening: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly editor_addRailing: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_addRamp: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_addRoom: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addRoomAt: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addSection: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addShaft: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addSlab: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly editor_addStair: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_addTag: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly editor_addText: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addTopo: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_addTruss: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly editor_addWall: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly editor_addWallFoundations: (a: number, b: number, c: number, d: number) => void;
    readonly editor_alignWalls: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_anchor: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_array: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly editor_arrayRadial: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_beginBatch: (a: number) => void;
    readonly editor_bounds: (a: number, b: number, c: number, d: number) => void;
    readonly editor_buildFromMass: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly editor_canRedo: (a: number) => number;
    readonly editor_canUndo: (a: number) => number;
    readonly editor_catchUp: (a: number, b: number, c: number, d: number) => void;
    readonly editor_clashes: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly editor_clearEqualSpacing: (a: number, b: number, c: number, d: number) => void;
    readonly editor_clipboardExport: (a: number, b: number) => void;
    readonly editor_clipboardImport: (a: number, b: number, c: number, d: number) => void;
    readonly editor_contains: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => number;
    readonly editor_copy: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_delete: (a: number, b: number, c: number, d: number) => void;
    readonly editor_deleteFamily: (a: number, b: number, c: number, d: number) => void;
    readonly editor_deleteMaterial: (a: number, b: number, c: number, d: number) => void;
    readonly editor_deleteOpeningType: (a: number, b: number, c: number, d: number) => void;
    readonly editor_deleteSymbol: (a: number, b: number, c: number) => void;
    readonly editor_deleteType: (a: number, b: number, c: number, d: number) => void;
    readonly editor_dragBegin: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number) => void;
    readonly editor_dragEnd: (a: number) => number;
    readonly editor_dragTo: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly editor_drawing: (a: number) => number;
    readonly editor_duplicate: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_endBatch: (a: number) => void;
    readonly editor_extendLine: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_extendWall: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_flipWall: (a: number, b: number, c: number) => void;
    readonly editor_giveWay: (a: number, b: number) => void;
    readonly editor_gradeGround: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly editor_group: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_handleAt: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly editor_handles: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_has: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly editor_hit: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number) => void;
    readonly editor_host: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_inside: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_json: (a: number, b: number) => void;
    readonly editor_label: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_load: (a: number, b: number, c: number, d: number) => void;
    readonly editor_localChanges: (a: number, b: number) => void;
    readonly editor_makeSymbol: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_material: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_materialUses: (a: number, b: number, c: number, d: number) => void;
    readonly editor_mirrorAbout: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly editor_new: (a: number, b: number) => number;
    readonly editor_offset: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly editor_paint: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_paste: (a: number, b: number, c: number, d: number) => void;
    readonly editor_phaseStatuses: (a: number, b: number, c: number, d: number) => void;
    readonly editor_plan: (a: number, b: number, c: number, d: number) => void;
    readonly editor_put: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_putFamily: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putIssues: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putKeynotes: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putLevel: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_putMaterial: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putNotes: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putOpeningType: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putOptions: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putParameters: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putPhases: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putPlanViews: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putRevisions: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putScheduleColumns: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_putSheets: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putSystems: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putTitleBlock: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putType: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putViewMarks: (a: number, b: number, c: number, d: number) => void;
    readonly editor_putWorksets: (a: number, b: number, c: number, d: number) => void;
    readonly editor_redo: (a: number) => number;
    readonly editor_refreshRooms: (a: number) => number;
    readonly editor_reset: (a: number) => void;
    readonly editor_roomBoundaryAt: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_rotateBy: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly editor_scaleBy: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly editor_scene: (a: number) => number;
    readonly editor_setAligned: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_setData: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_setEqualSpacing: (a: number, b: number, c: number, d: number) => void;
    readonly editor_setName: (a: number, b: number, c: number) => void;
    readonly editor_setOption: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_setPhase: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_setPinned: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly editor_setValue: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly editor_setWorkset: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_share: (a: number) => void;
    readonly editor_snap: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => void;
    readonly editor_solveConstraints: (a: number) => number;
    readonly editor_splitRun: (a: number, b: number, c: number, d: number) => void;
    readonly editor_splitWall: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly editor_splitWallAt: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_transform: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly editor_trimWalls: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly editor_typeUses: (a: number, b: number, c: number) => number;
    readonly editor_undo: (a: number) => number;
    readonly editor_ungroup: (a: number, b: number, c: number, d: number) => void;
    readonly editor_unshare: (a: number) => void;
    readonly editor_wallAt: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly isClosed: (a: number, b: number) => number;
    readonly library: (a: number) => void;
    readonly newProject: (a: number, b: number, c: number) => void;
    readonly parseProject: (a: number, b: number, c: number) => void;
    readonly planDxf: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly readCloud: (a: number, b: number, c: number, d: number) => void;
    readonly readDxf: (a: number, b: number, c: number) => void;
    readonly readDxfText: (a: number, b: number, c: number) => void;
    readonly readPoints: (a: number, b: number, c: number, d: number) => void;
    readonly regularPolygon: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly roofTriangles: (a: number, b: number, c: number, d: number) => void;
    readonly scene_items: (a: number, b: number) => void;
    readonly scene_positions: (a: number, b: number) => void;
    readonly scheduleCsv: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly scheduleNames: (a: number) => void;
    readonly solidsClash: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly stairSteps: (a: number, b: number, c: number) => void;
    readonly toIfc: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly toIfcDetailed: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number) => void;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export: (a: number, b: number) => number;
    readonly __wbindgen_export2: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number) => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
