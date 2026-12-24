/* tslint:disable */
/* eslint-disable */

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
 * A stair's steps as `[count, going, riser]`, for a run of `length` climbing `rise`.
 */
export function stairSteps(length: number, rise: number): Float64Array;

/**
 * The project as an IFC4 STEP file. `stamp` is the file's timestamp; the two
 * seeds are random numbers from the page, which start the stream of GlobalIds.
 */
export function toIfc(project_json: string, stamp: string, seed_high: number, seed_low: number): string;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly buildSchedule: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly componentParts: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly coreVersion: (a: number) => void;
    readonly library: (a: number) => void;
    readonly newProject: (a: number, b: number, c: number) => void;
    readonly parseProject: (a: number, b: number, c: number) => void;
    readonly roofTriangles: (a: number, b: number, c: number, d: number) => void;
    readonly scheduleCsv: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly scheduleNames: (a: number) => void;
    readonly stairSteps: (a: number, b: number, c: number) => void;
    readonly toIfc: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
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
