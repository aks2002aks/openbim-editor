/**
 * The bridge to the Rust core (core/, compiled to WebAssembly in core/pkg).
 *
 * The core does the modelling work that does not depend on the screen:
 * geometry, schedules and IFC export. This module loads it once, before
 * anything that imports it runs, and gives its functions TypeScript shapes.
 * Projects cross as the JSON the editor saves.
 */

import init, * as wasm from '../core/pkg/bim_core.js';
import type { Point, Project } from './model';

await init();

/** A project with its history, clipboard and the drag in progress: where every change is made. */
export { Editor } from '../core/pkg/bim_core.js';

/** The version of the Rust core in use. */
export const coreVersion: string = wasm.coreVersion();

/** The lists the interface offers, from the core's library. */
export const library: {
  patterns: string[];
  materialCategories: string[];
  layerFunctions: string[];
  wallFunctions: string[];
  structuralUsages: string[];
  locationLines: string[];
  families: { id: string; name: string; category: string; width: number; depth: number; height: number; materialId: string }[];
  /** The door and window families, each as a type to put in a project. */
  openingFamilies: import('./model').OpeningType[];
  stairKinds: [string, string][];
  railingKinds: [string, string][];
  balusters: [string, string][];
} = JSON.parse(wasm.library());

/**
 * Check a saved project and bring it up to date. Throws with a reason a user
 * can act on when `data` is not a project this version can open.
 */
export function parseProject(data: unknown): Project {
  try {
    return JSON.parse(wasm.parseProject(JSON.stringify(data))) as Project;
  } catch (err) {
    throw new Error(err instanceof Error ? err.message : String(err));
  }
}

/** A new, empty project with one level and the library's materials and types. */
export function newProject(levelId: string): Project {
  return JSON.parse(wasm.newProject(levelId)) as Project;
}

/** The project as an IFC4 STEP file. */
export function toIfc(project: Project): string {
  // The core has no clock or randomness of its own: the page supplies both.
  const seeds = crypto.getRandomValues(new Uint32Array(2));
  return wasm.toIfc(JSON.stringify(project), new Date().toISOString().slice(0, 19), seeds[0], seeds[1]);
}

/** The same, where what is still as an imported file had it keeps that file's shapes and colours. */
export function toIfcDetailed(project: Project, pieces: { positions: Float32Array; items: object[] }): string {
  const seeds = crypto.getRandomValues(new Uint32Array(2));
  return wasm.toIfcDetailed(JSON.stringify(project), new Date().toISOString().slice(0, 19), seeds[0], seeds[1], pieces.positions, JSON.stringify(pieces.items));
}

/** A schedule: the model as a table of elements with their quantities. */
export interface Schedule {
  columns: string[];
  rows: (string | number)[][];
  /** The id of the element each row is about, in the order of `rows`; '' where a row is not one element. */
  ids: string[];
  /** One value per column: a total, or '' where a total means nothing. */
  totals: (string | number)[];
}

/** The schedules on offer, in the order to list them. */
export const SCHEDULES: string[] = wasm.scheduleNames();

export function buildSchedule(project: Project, name: string): Schedule {
  return JSON.parse(wasm.buildSchedule(JSON.stringify(project), name)) as Schedule;
}

/** A schedule as CSV, for a spreadsheet. */
export function scheduleCsv(project: Project, name: string): string {
  return wasm.scheduleCsv(JSON.stringify(project), name);
}

/** One element's triangles in the scene, and how to draw and pick them. */
export interface SceneItem {
  kind: string;
  id: string;
  levelId: string;
  /** What it is shaded as when it has no material of its own. */
  role: string;
  /** Its material's colour (0xRRGGBB) and transparency (0 to 100), if it has one. */
  color?: number;
  transparency?: number;
  roughness?: number;
  metalness?: number;
  /** Its material's id, where that material has a picture of its surface. */
  material?: string;
  /** Its first vertex in `positions`, and how many it has. */
  start: number;
  count: number;
}

/** A run of the drawing with its lines (core/bim-core/src/drawing.rs). */
export interface DrawnRun extends SceneItem {
  /** Its first corner among the lines, and how many it has there. */
  edgeStart: number;
  edgeCount: number;
  closed: boolean;
  /** The same for two runs with the very same triangles. */
  key: string;
}
/** The model ready to be drawn: each different component once, with where its copies stand. */
export interface Drawing {
  items: DrawnRun[];
  shapes: { full: DrawnRun[]; plain: DrawnRun[]; plainest: DrawnRun[]; middle: [number, number, number]; reach: number }[];
  copies: { id: string; levelId: string; shape: number }[];
  positions: Float32Array;
  normals: Float32Array;
  edges: Float32Array;
  /** Six numbers for each of `items`: its least and greatest x, y and z. */
  bounds: Float32Array;
  /** Four numbers for each copy: x, y, z, and the angle it is turned by. */
  places: Float32Array;
}
/** The lines along the edges of a run of triangles, six numbers each. */
export const edgesOf = wasm.edgesOf;
/** Whether a run of triangles is a closed solid: every edge is walked as often one way as the other. */
export const isClosed = wasm.isClosed;

/** One thing for the plan view to paint, worked out by the core: in plan metres, in painting order. */
export type PlanItem =
  | { t: 'fitting'; id: string; role: string; kind: 'elbow' | 'coupling' | 'tee' | 'cross'; x: number; y: number; size: number }
  | { t: 'topo'; id: string; points: Point[]; heights: number[]; triangles: [number, number, number][] }
  | { t: 'detail'; id: string; shape: 'line' | 'region' | 'mask' | 'cloud' | 'property' | 'subregion' | 'callout' | 'separator' | 'model' | 'refplane' | 'north' | 'insulation' | 'symbol'; points: Point[]; style: string }
  | { t: 'area'; id: string; kind: 'floor' | 'room' | 'roof' | 'ceiling' | 'pad' | 'extrusion' | 'void' | 'shaft'; points: Point[] }
  | { t: 'wallBelow'; ax: number; ay: number; bx: number; by: number; thickness: number }
  | { t: 'wall'; id: string; ax: number; ay: number; bx: number; by: number; thickness: number; pattern: string; curtain: boolean; ticks: number[]; arc: Point[]; outline?: Point[]; lean?: number }
  | { t: 'opening'; id: string; kind: 'door' | 'window'; x: number; y: number; angle: number; width: number; thickness: number; leaves: number; style: string; hingeRight: boolean; flipped: boolean }
  | { t: 'stair'; id: string; ax: number; ay: number; bx: number; by: number; width: number; treads: Point[][] }
  | { t: 'ramp'; id: string; ax: number; ay: number; bx: number; by: number; width: number; landing: number[] }
  | { t: 'railing'; id: string; ax: number; ay: number; bx: number; by: number }
  | { t: 'component'; id: string; x: number; y: number; rotation: number; width: number; depth: number; label: string; lines: [number, number][][] }
  | { t: 'column'; id: string; x: number; y: number; width: number; depth: number; rotation: number }
  | { t: 'member'; id: string; role: 'beam' | 'strip' | 'brace' | 'duct' | 'pipe' | 'tray' | 'conduit'; ax: number; ay: number; bx: number; by: number; width: number }
  | { t: 'footing'; id: string; x: number; y: number; width: number; depth: number }
  | { t: 'section'; id: string; ax: number; ay: number; bx: number; by: number; name: string }
  | { t: 'roomLabel'; id: string; name: string; area: number; x: number; y: number }
  | { t: 'grid'; id: string; ax: number; ay: number; bx: number; by: number; label: string }
  | { t: 'dimension'; id: string; ax: number; ay: number; bx: number; by: number; px: number; py: number; qx: number; qy: number; millimetres: number; kind: 'aligned' | 'linear' | 'radial' | 'diameter' | 'angular' | 'spot' | 'coord'; text: string; radius: number; start: number; sweep: number }
  | { t: 'text'; id: string; x: number; y: number; text: string; size: number; leader: Point | null; bold: boolean; italic: boolean; font: string }
  | { t: 'tag'; id: string; x: number; y: number; label: string; tx: number; ty: number; shape: string };

/** Where a door or window would sit in a wall, with what is needed to preview it. */
export interface Host {
  wallId: string;
  offset: number;
  x: number;
  y: number;
  angle: number;
  thickness: number;
}

/** The steps of a stair with a run of `length` climbing `rise`. */
export function stairSteps(length: number, rise: number): { count: number; going: number; riser: number } {
  const [count, going, riser] = wasm.stairSteps(length, rise);
  return { count, going, riser };
}

/**
 * The sloped surfaces of a pitched roof over a boundary, as triangles: nine
 * numbers each, three corners of (plan x, height above the eaves, plan y).
 */
/** The line work of a text DXF drawing: its segments for an underlay, and how many drawing entities they came from. Throws if it is not a DXF. */
export interface DxfLabel {
  x: number;
  y: number;
  height: number;
  angle: number;
  text: string;
}

export function readDxfLines(text: string): { segments: Float32Array; entities: number; texts: DxfLabel[] } {
  const out = wasm.readDxf(text);
  return { entities: out[0] ?? 0, segments: Float32Array.from(out.subarray(1)), texts: JSON.parse(wasm.readDxfText(text)) as DxfLabel[] };
}

export function roofTriangles(boundary: Point[], pitchDegrees: number): Float64Array {
  return wasm.roofTriangles(Float64Array.from(boundary.flatMap((p) => [p.x, p.y])), pitchDegrees);
}

/** A regular polygon: `sides` corners on a circle about `centre` through `corner`. */
export function regularPolygon(centre: Point, corner: Point, sides: number): Point[] {
  const flat = wasm.regularPolygon(centre.x, centre.y, corner.x, corner.y, sides);
  const points: Point[] = [];
  for (let i = 0; i < flat.length; i += 2) points.push({ x: flat[i], y: flat[i + 1] });
  return points;
}

/** A box of a component, in its own frame: x across its width, y up, z across its depth, from its centre on the floor. */
export interface Part {
  x: number;
  y: number;
  z: number;
  sx: number;
  sy: number;
  sz: number;
}

/** The boxes a component is built from, for its family and size. */
export function componentParts(family: string, width: number, depth: number, height: number): Part[] {
  const flat = wasm.componentParts(family, width, depth, height);
  const parts: Part[] = [];
  for (let i = 0; i < flat.length; i += 6) {
    parts.push({ x: flat[i], y: flat[i + 1], z: flat[i + 2], sx: flat[i + 3], sy: flat[i + 4], sz: flat[i + 5] });
  }
  return parts;
}

/** A level's plan as a text DXF drawing, in millimetres. */
export function planDxf(project: Project, levelId: string): string {
  return wasm.planDxf(JSON.stringify(project), levelId);
}

/** Whether two solids, each as its triangles' corners, run into each other by more than `clear` metres. */
export function solidsClash(a: Float32Array, b: Float32Array, clear: number): boolean {
  return wasm.solidsClash(a, b, clear);
}

/** Read a scan from its file's bytes: text points, a text or binary PLY, or a LAS file. */
export function readCloudBytes(bytes: Uint8Array, most: number): { points: Float32Array; inFile: number; origin: [number, number, number] } {
  const out = wasm.readCloud(bytes, most);
  return { points: out.subarray(4), inFile: out[0], origin: [out[1], out[2], out[3]] };
}

/** Read a scan's points: at most `most` of them, six numbers each (x, y, z with z up, then red, green, blue or -1s). */
export function readPointCloud(text: string, most: number): { points: Float32Array; inFile: number; origin: [number, number, number] } {
  const out = wasm.readPoints(text, most);
  return { points: out.subarray(4), inFile: out[0], origin: [out[1], out[2], out[3]] };
}
