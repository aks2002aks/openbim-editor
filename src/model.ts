/**
 * The project as the interface sees it, and the store the interface talks to.
 *
 * The project itself lives in the Rust core's editor (core/bim-core): every
 * change is one of its commands, and it keeps the history, the clipboard and
 * the drag in progress. `Store` is a thin proxy over it. It holds what belongs
 * to the screen (the selection, the active level, the options of the tools)
 * and a read-only snapshot of the project for the views to draw from.
 */

import * as core from './core';
import { AssemblyType, FAMILIES, Material } from './library';

// ---- the project's shape: plain data, metres throughout -------------------
// Plan x runs right, y runs down the screen. These mirror core/bim-core/src/model.rs.

export interface Point {
  x: number;
  y: number;
}

export interface Level {
  id: string;
  name: string;
  /** Height of the floor above ground. */
  elevation: number;
  /** Default wall height on this level. */
  height: number;
}

export interface Wall {
  id: string;
  levelId: string;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  thickness: number;
  height: number;
  /** The id of a wall type in the project; walls without one are the first wall type. */
  type?: string;
  /** A material that overrides the type's, as when a wall is painted. */
  materialId?: string;
  /** Which line the drawn line is: 0 the centreline, 1 the exterior face, 2 the interior face, 3 the core's middle, 4 and 5 the core's exterior and interior faces. */
  location?: 0 | 1 | 2 | 3 | 4 | 5;
  /** Where its core lies from its exterior face, kept by the program from its type's layers. */
  core?: [number, number];
  /** Height of the wall's base above its level. */
  baseOffset?: number;
  /** One of STRUCTURAL_USAGES. */
  structural?: string;
  /** The level the wall's top is tied to. Without one its `height` is its own (unconnected). */
  topLevel?: string;
  /** With `topLevel`: how far above that level the top is. */
  topOffset?: number;
  /** Degrees from vertical: a slanted wall leans toward its interior side when positive. */
  slant?: number;
  /** Its top follows the underside of the pitched roof over it. */
  attach?: boolean;
  /** Which ends are kept from running on to close a corner: 'a', 'b' or 'both'. */
  unjoined?: 'a' | 'b' | 'both';
  /** A curved wall: how far the middle of its arc stands off the straight line between its ends, to its left. */
  bulge?: number;
  /** A tapered wall: its thickness at the top. */
  taper?: number;
  /** An edited profile: the top edge as points of (distance along the wall, height above its base). */
  profile?: Point[];
  /** Set on a curtain wall: the spacing of its vertical (u) and horizontal (v) mullions, and their width. */
  curtain?: { u: number; v: number; mullion: number; solid?: boolean };
}

/** A stage of the project's life, such as existing work or new construction. */
export interface Phase {
  id: string;
  name: string;
  /** A design option's set: the options of one set are alternatives to each other. */
  set?: string;
}

export type OpeningKind = 'door' | 'window';

/** A door or window hosted in a wall. */
export interface Opening {
  id: string;
  wallId: string;
  kind: OpeningKind;
  /** Distance of its centre from the wall's start, along the wall. */
  offset: number;
  width: number;
  height: number;
  /** Height of its bottom edge above the floor. */
  sill: number;
  /** The id of one of the project's door or window types. */
  type?: string;
  /** Doors: which jamb the hinge is on. Left unless 'right'. */
  hinge?: 'left' | 'right';
  /** Doors: opens to the wall's exterior side instead of its interior. */
  flipped?: boolean;
}

/** The width a new door or window has, for the preview under the pointer. */
export const OPENING_WIDTH: Record<OpeningKind, number> = { door: 0.9, window: 1.2 };

export type SlabKind = 'floor' | 'roof' | 'ceiling' | 'pad';

/** A floor, roof or ceiling, drawn as a boundary on a level. */
export interface Slab {
  id: string;
  levelId: string;
  kind: SlabKind;
  points: Point[];
  thickness: number;
  /** Roofs only: slope in degrees; 0 is a flat roof. */
  pitch: number;
  /** Roofs: how far the roof runs out past its boundary, in metres. */
  overhang?: number;
  /** Pitched roofs: 'gable' for two slopes and upright ends; otherwise every edge slopes (hip). */
  shape?: 'gable' | 'hip' | 'shed' | 'butterfly' | 'barrel' | 'profile';
  /** A roof by extrusion with shape 'profile': its section as points of (how far across, 0 to 1; height in metres). */
  profile?: Point[];
  /** A fascia board along the eaves, and a gutter outside it. */
  fascia?: boolean;
  /** A flat board closing the underside of a pitched roof's overhang. */
  soffit?: boolean;
  gutter?: boolean;
  /** Ceilings only: height of the underside above the level. */
  height?: number;
  /** Floors only: the id of a floor type in the project. */
  type?: string;
  materialId?: string;
  /** A floor that carries load as part of the structure. */
  structural?: boolean;
  /** Pitched roofs: the edges that are gable ends, by the number of the point each starts at. */
  gables?: number[];
}

/** A rectangular column, centred on a point. */
export interface Column {
  id: string;
  levelId: string;
  x: number;
  y: number;
  width: number;
  depth: number;
  height: number;
  materialId?: string;
  /** Degrees, clockwise as seen in plan. */
  rotation?: number;
}

/** A straight stair from its start up to its end, rising one level height. */
export interface Stair {
  id: string;
  levelId: string;
  /** A stair sketched flight by flight: the corners it goes on to after its first flight, a landing at each. */
  path?: Point[];
  ax: number;
  ay: number;
  bx: number;
  by: number;
  width: number;
  /** 'landing' (straight with a landing), 'l' (quarter turn) or 'u' (half turn); otherwise one straight flight. */
  shape?: 'landing' | 'l' | 'u' | 'spiral' | 'winder';
  /** Which way an L or U stair turns: 'left', otherwise right. */
  turn?: 'left';
  /** Which of Revit's stairs it is; cast in place unless given. */
  kind?: string;
  /** The type of its railings; a glass panel unless given. */
  railingType?: string;
  /** The balusters of its railings; square bars unless given. */
  baluster?: string;
  /** Handrails on its flights. */
  railings?: 'left' | 'right' | 'both';
  materialId?: string;
}

/** A named room, drawn as a boundary. */
/** A plan view kept under a name: a level seen as a kind of plan, with what it shows. */
export interface PlanView {
  id: string;
  name: string;
  levelId: string;
  kind: string;
  detail: string;
  cutHeight: number;
  colourFill: string;
  hidden: string[];
  /** The drawing scale it is shown at on screen, as the 100 of 1:100. */
  scale?: number;
}

/** An annotation drawn on an elevation or a section view, in that view's own plane. */
export interface ViewMark {
  id: string;
  /** 'south', 'north', 'east', 'west', or 'section:' and a section's id. */
  view: string;
  kind: 'text' | 'dim' | 'spot';
  /** Across the view, in metres, and the height. */
  ax: number;
  ay: number;
  bx?: number;
  by?: number;
  text?: string;
  /** What its first point is tied to: an element, and where in that element's outline on the view the point is (0 to 1 across and up). */
  tieA?: { id: string; u: number; v: number };
  /** The same for a dimension's second point. */
  tieB?: { id: string; u: number; v: number };
}

export interface Room {
  id: string;
  levelId: string;
  name: string;
  points: Point[];
  /** What the room belongs to, for colour-fill plans. */
  department?: string;
  /** Where it was placed, if it was found from the walls around a point: it follows them when they move. */
  seed?: Point;
  /** An area with a boundary of its own, shown in Area plans only. */
  area?: boolean;
}

/** A grid line, shown on every level. */
export interface Grid {
  id: string;
  label: string;
  ax: number;
  ay: number;
  bx: number;
  by: number;
}

/** A railing along a line: posts and a top rail. */
export interface Railing {
  id: string;
  levelId: string;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  height: number;
  /** Its type; a rectangular guardrail unless given. */
  kind?: string;
  /** Its balusters; square bars unless given. */
  baluster?: string;
  materialId?: string;
}

/** A straight ramp from its foot up to its top, climbing `rise` metres. */
export interface Ramp {
  id: string;
  levelId: string;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  width: number;
  rise: number;
  materialId?: string;
  /** The length of a level landing half way up, if it has one. */
  landing?: number;
  /** A second flight leaving a landing at the head at right angles: its length, to the right when positive, the left when negative. */
  turn?: number;
}

export type MemberRole = 'beam' | 'strip' | 'brace' | 'duct' | 'pipe' | 'tray' | 'conduit';

/** A long element with a cross-section: a beam, a duct or a pipe. */
export interface Member {
  id: string;
  levelId: string;
  role: MemberRole;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  /** Across it in plan. A pipe's diameter. */
  width: number;
  /** Top to bottom. A pipe's diameter. */
  depth: number;
  /** Height of its centre line above the level, at its start. */
  offset: number;
  /** How much higher its end is than its start: a sloped pipe. */
  rise: number;
  materialId?: string;
}

/** A pad footing: a block under the level, centred on a point. */
export interface Footing {
  id: string;
  levelId: string;
  x: number;
  y: number;
  width: number;
  depth: number;
  thickness: number;
  materialId?: string;
}

/** A building services system: the ducts, pipes, cable runs and equipment that work together. */
export interface System {
  id: string;
  name: string;
  kind: string;
  /** What it is sized for: litres a second for air and water; volts for a circuit. */
  design: number;
}

/** A family the project made or loaded: a component built from boxes. */
export interface FamilyDef {
  id: string;
  name: string;
  category: string;
  width: number;
  depth: number;
  height: number;
  materialId: string;
  /** Its boxes: each one's centre (x across, y up from the floor, z front to back) and size. */
  parts: { x: number; y: number; z: number; sx: number; sy: number; sz: number }[];
  /** Its parameters: named lengths in millimetres that its formulas use. A component can have its own values. */
  params?: { name: string; value: number }[];
  /** Formulas that set a box's place or size (in millimetres) from the parameters and the width, depth and height. */
  rules?: { part: number; field: 'x' | 'y' | 'z' | 'sx' | 'sy' | 'sz'; formula: string }[];
}

/** Every family a component can be: the built-in ones, then the project's own. */
export const allFamilies = (p: Project): { id: string; name: string; category: string; width: number; depth: number; height: number; materialId: string; takes?: string }[] => [
  ...FAMILIES,
  ...(p.families ?? []),
];

/** A parameter the project adds to its elements. */
export interface Parameter {
  id: string;
  name: string;
  /** The kind of element it applies to, or 'all'. */
  category: string;
  kind: 'text' | 'number' | 'yesno';
  /** An id of its own that stays the same in every project it is shared with. */
  guid?: string;
}

/** Something to sort out, noted against the model. */
export interface Issue {
  id: string;
  title: string;
  status: string;
  note?: string;
  elements?: string[];
  created?: string;
}

/** A view placed on a sheet: a level's plan, a callout, a schedule (by name) or a legend. */
export interface SheetView {
  kind: 'plan' | 'callout' | 'schedule' | 'legend' | 'notes' | 'view3d' | 'keynotes' | 'drafting';
  target: string;
  /** Where it sits on the sheet, if placed by hand: left, top, width and height as fractions of the drawing area. */
  frame?: [number, number, number, number];
}

/** A sheet of drawings: views laid out over a title block. */
export interface Sheet {
  id: string;
  number: string;
  name: string;
  size: string;
  views: SheetView[];
}

/** An issue of the drawings, listed on every sheet. */
export interface Revision {
  id: string;
  number: string;
  date: string;
  description: string;
}

/** A toposurface: the ground, as points with a height each. */
export interface Topo {
  id: string;
  levelId: string;
  points: Point[];
  /** The height of each point above the level, in the order of `points`. */
  heights: number[];
  materialId?: string;
}

/** Drafting on a plan that is not part of the building: a detail line, a filled or masking region, or a revision cloud. */
export interface Detail {
  id: string;
  levelId: string;
  shape: 'line' | 'region' | 'mask' | 'cloud' | 'property' | 'subregion' | 'callout' | 'separator' | 'model' | 'refplane' | 'north' | 'insulation' | 'symbol';
  /** Callouts: the name of the view. */
  name?: string;
  points: Point[];
  /** Lines: 'solid', 'dashed' or 'centre'. */
  style?: string;
  /** Regions: 'hatch', 'cross' or 'solid'. */
  pattern?: string;
}

/** A shaft: a boundary that cuts an opening through the floors, ceilings and flat roofs it passes. */
export interface Shaft {
  id: string;
  levelId: string;
  points: Point[];
  /** Also cuts the levels above its own. */
  through: boolean;
}

/** A door or window type: its size and how it opens. */
export interface OpeningType {
  id: string;
  kind: OpeningKind;
  name: string;
  width: number;
  height: number;
  sill: number;
  /** One leaf or two. */
  leaves: number;
  style: 'swing' | 'sliding' | 'fixed' | 'void';
  /** The family it is of: how its leaves, panels and glass look. */
  family?: string;
}

/** An in-place extrusion (a solid, a void that cuts the slabs it passes, or a conceptual mass): a boundary pushed up from `start` to `end` above its level. */
export interface Extrusion {
  id: string;
  levelId: string;
  points: Point[];
  start: number;
  end: number;
  /** A void marks space to keep clear; it is shown, not built. */
  void: boolean;
  materialId?: string;
  /** A conceptual mass: the building's volume, to study and to make floors and walls from. */
  mass?: boolean;
  /** A blend: the top is the outline at this size beside the base, about its middle. */
  taper?: number;
  /** Its work plane tilted: degrees up from level, hinged on the outline's first edge. */
  tilt?: number;
}

/** A section line: the model is cut along it and seen looking to the left of its direction. */
export interface Section {
  id: string;
  name: string;
  ax: number;
  ay: number;
  bx: number;
  by: number;
}

/** A dimension between two points, its line drawn `offset` metres to one side. */
export interface Dimension {
  id: string;
  levelId: string;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  offset: number;
  /** What it measures; a straight distance from a to b unless set. */
  kind?: 'linear-h' | 'linear-v' | 'radial' | 'diameter' | 'angular' | 'spot' | 'coord' | 'slope';
  /** Angular: the angle from the first arm to the second, in degrees. */
  sweep?: number;
  /** The wall ends its points are tied to, where it was drawn on them. */
  aRef?: { id: string; end: string };
  bRef?: { id: string; end: string };
  /** A length it holds: the walls its points are tied to are moved to keep it. */
  locked?: number;
}

/** A line of text in plan. `size` is the letter height in metres. */
export interface TextNote {
  id: string;
  levelId: string;
  x: number;
  y: number;
  text: string;
  size: number;
  /** Where its leader's arrow points, if it has one. */
  leader?: Point;
  bold?: boolean;
  italic?: boolean;
  /** Its lettering: 'serif' or 'mono'; plain otherwise. */
  font?: string;
  /** Model text: it lies on the floor in the 3D view too. */
  model?: boolean;
}

/** A label that names another element and points at it. */
export interface Tag {
  id: string;
  levelId: string;
  target: { kind: SelectionKind; id: string };
  x: number;
  y: number;
  /** What it reads: 'type', 'material' or 'area'; otherwise the element's name. */
  show?: 'type' | 'material' | 'area' | `param:${string}`;
  /** Its outline: 'round' or 'hex'; a box otherwise. */
  shape?: string;
  /** Words before and after what it reads. */
  prefix?: string;
  suffix?: string;
}

/** A placed component: a piece of furniture, casework or a fixture, from a family. */
export interface Component {
  id: string;
  levelId: string;
  /** A FAMILIES id. */
  family: string;
  x: number;
  y: number;
  /** Degrees, clockwise as seen in plan. */
  rotation: number;
  width: number;
  depth: number;
  height: number;
  /** How high above the level its lowest point is, in metres; without one it stands or hangs where its family does. */
  mountHeight?: number;
  materialId?: string;
  /** The material of its second part, such as a fitted kitchen's worktop. */
  secondMaterialId?: string;
  /** Where a fitted kitchen piece has its hob and its sink, in metres from its left end as you face it; without one it has none. */
  hobAt?: number;
  sinkAt?: number;
  mark?: string;
  manufacturer?: string;
  model?: string;
  url?: string;
}

export interface Project {
  version: 1;
  name: string;
  levels: Level[];
  walls: Wall[];
  openings: Opening[];
  slabs: Slab[];
  columns: Column[];
  stairs: Stair[];
  rooms: Room[];
  grids: Grid[];
  dimensions: Dimension[];
  texts: TextNote[];
  tags: Tag[];
  railings: Railing[];
  ramps: Ramp[];
  components: Component[];
  members: Member[];
  footings: Footing[];
  extrusions: Extrusion[];
  sections: Section[];
  shafts: Shaft[];
  details: Detail[];
  topos: Topo[];
  sheets: Sheet[];
  systems?: System[];
  /** Engineering data by element id: 'system', 'load', 'watts' and 'rebar'. */
  data?: Record<string, { system?: string; load?: number; watts?: number; rebar?: { bars: number; diameter: number; links: number }; connectionA?: string; connectionB?: string; baseplate?: boolean; precast?: number; butt?: string; section?: string; rise?: number; sweep?: { height: number; size: number; depth: number }; attachTo?: string; flex?: boolean; gridLines?: number[]; supports?: string; pathRebar?: { diameter: number; spacing: number; length: number }; params?: Record<string, number>; paintExterior?: string; paintInterior?: string; pathSweep?: { width: number; height: number; lift: number }; reveal?: { height: number; size: number; depth: number }; copeA?: { length: number; depth: number }; copeB?: { length: number; depth: number }; wrap?: boolean; join?: boolean; dormer?: number }>;
  /** The project's own component families, beside the built-in ones. */
  families?: FamilyDef[];
  /** Design options, and the option each element is in, by element id. */
  options?: Phase[];
  optionOf?: Record<string, string>;
  /** What the sheets' title block says beyond the project's name. */
  titleBlock?: Record<string, string>;
  /** Drafting symbols and detail components of the project's own. */
  symbols?: { id: string; name: string; lines: number[] }[];
  /** Plan views kept under a name. */
  planViews?: PlanView[];
  /** Model groups: elements picked and moved as one. */
  groups?: { id: string; name: string; members: string[] }[];
  /** The keynote table: each key with what it says. */
  keynotes?: Record<string, string>;
  /** Columns of the project's own in its schedules, by the schedule's name: a heading and a formula each. */
  scheduleColumns?: Record<string, { name: string; formula: string }[]>;
  /** Walls kept on a grid line, by wall id. */
  alignedTo?: Record<string, string>;
  /** Sets of walls kept equally spaced, by id. */
  equalSpacing?: string[][];
  /** Worksets: named parts of the model that people check out to work on. */
  worksets?: Phase[];
  /** The workset each element belongs to, by element id. */
  worksetOf?: Record<string, string>;
  /** The project's own parameters, and their values by element id and parameter id. */
  parameters?: Parameter[];
  values?: Record<string, Record<string, string | number | boolean>>;
  issues?: Issue[];
  revisions: Revision[];
  /** General notes, for a note block on sheets. */
  notes?: string[];
  /** Annotations on elevations and sections. */
  viewMarks?: ViewMark[];
  /** The ids of elements pinned in place. */
  pinned?: string[];
  /** The project's own door and window types. The first of each kind is what a new one is unless another is chosen. */
  openingTypes: OpeningType[];
  /** The project's phases, earliest first. */
  phases: Phase[];
  /** Phasing by element id, for the elements that are not simply "first phase, never demolished". */
  phasing?: Record<string, { created?: string; demolished?: string }>;
  /** The project's own materials and wall and floor types, seeded from the library. */
  materials: Material[];
  types: AssemblyType[];
}

export type SelectionKind =
  | 'wall' | 'opening' | 'slab' | 'column' | 'stair' | 'room' | 'grid'
  | 'dimension' | 'text' | 'tag' | 'railing' | 'ramp' | 'component'
  | 'member' | 'footing' | 'extrusion' | 'section' | 'shaft' | 'detail' | 'topo';
export type Selection = { kind: SelectionKind; id: string } | null;
type Picked = NonNullable<Selection>;

/** Where each kind of element is kept in the project. */
const LISTS = {
  wall: 'walls',
  opening: 'openings',
  slab: 'slabs',
  column: 'columns',
  stair: 'stairs',
  room: 'rooms',
  grid: 'grids',
  dimension: 'dimensions',
  text: 'texts',
  tag: 'tags',
  railing: 'railings',
  ramp: 'ramps',
  component: 'components',
  member: 'members',
  footing: 'footings',
  extrusion: 'extrusions',
  section: 'sections',
  shaft: 'shafts',
  detail: 'details',
  topo: 'topos',
} as const satisfies Record<SelectionKind, keyof Project>;
type ElementOf<K extends SelectionKind> = Project[(typeof LISTS)[K]][number];

/** Which part of an element a drag has hold of: a line's end, a boundary's corner by index, or all of it. */
export type Part = 'a' | 'b' | 'body' | number;

// ---- reading a snapshot ---------------------------------------------------
// Small lookups for showing things. Anything that decides or changes something is in the core.

const STORAGE_KEY = 'web-bim-editor.project';
let counter = 0;
/** An id for something the interface creates itself: a material or a type. */
export const newId = (prefix: string): string =>
  `${prefix}-${Date.now().toString(36)}-${(counter++).toString(36)}`;

/** A new, empty project with one level and the library's materials and types. */
export const emptyProject = (): Project => core.newProject(newId('level'));

/** Throws with a readable reason when `data` is not a project this version can open. */
export const parseProject = (data: unknown): Project => core.parseProject(data);

export const wallLength = (w: Wall): number => Math.hypot(w.bx - w.ax, w.by - w.ay);

/** An element of a project by selection, or undefined if it is gone. */
export function findElement(p: Project, sel: Picked): { id: string } | undefined {
  return (p[LISTS[sel.kind]] as { id: string }[]).find((x) => x.id === sel.id);
}

/** A project's wall or floor type by id, or its first of that kind. */
export function assemblyType(p: Project, kind: 'wall' | 'floor', id: string | undefined): AssemblyType {
  const ofKind = p.types.filter((t) => t.kind === kind);
  return ofKind.find((t) => t.id === id) ?? ofKind[0];
}
export const wallType = (p: Project, wall: Wall): AssemblyType => assemblyType(p, 'wall', wall.type);
export const materialOf = (p: Project, id: string | undefined): Material | undefined =>
  p.materials.find((m) => m.id === id);

/** The steps of a stair climbing `rise` metres: how many, and each one's going and riser. */
export function stairSteps(stair: Stair, rise: number): { count: number; going: number; riser: number } {
  return core.stairSteps(Math.hypot(stair.bx - stair.ax, stair.by - stair.ay), rise);
}

/** Area of a boundary in square metres. */
export function polygonArea(points: Point[]): number {
  let twice = 0;
  for (let i = 0; i < points.length; i++) {
    const a = points[i];
    const b = points[(i + 1) % points.length];
    twice += a.x * b.y - b.x * a.y;
  }
  return Math.abs(twice) / 2;
}

// ---- the store ------------------------------------------------------------

/**
 * What the interface talks to. Changes go to the core's editor; after each
 * one the snapshot in `project` is refreshed and the views are told.
 */
export class Store {
  /** A read-only snapshot of the project. Change it through the methods below, never directly. */
  project!: Project;
  activeLevelId = '';
  /** The selected element: the one Properties shows. More may be selected with it, in `others`. */
  selection: Selection = null;
  others: Picked[] = [];
  /** The family the Component tool places, and the types the Wall and Floor tools draw with. */
  family = FAMILIES[0].id;
  wallTypeId: string | undefined;
  floorTypeId: string | undefined;
  /** The types the Door and Window tools place. */
  doorTypeId: string | undefined;
  windowTypeId: string | undefined;

  private editor = new core.Editor(`${Date.now().toString(36)}${Math.floor(Math.random() * 1e6).toString(36)}`);
  private listeners = new Set<() => void>();

  constructor() {
    let saved: string | null = null;
    try {
      saved = localStorage.getItem(STORAGE_KEY);
      if (saved) this.editor.load(saved);
    } catch {
      // Keep what could not be read: the next edit overwrites the autosave.
      try {
        if (saved) localStorage.setItem(`${STORAGE_KEY}.unreadable`, saved);
      } catch {
        // Nothing more can be done from here.
      }
      this.editor.reset();
    }
    this.refresh();
    this.activeLevelId = this.project.levels[0].id;
  }

  subscribe(fn: () => void): void {
    this.listeners.add(fn);
  }

  /** Take a fresh snapshot from the core and drop any selection that no longer exists. */
  private refresh(): void {
    this.drawn = this.pictured = null;
    this.project = JSON.parse(this.editor.json()) as Project;
    if (!this.project.levels.some((l) => l.id === this.activeLevelId)) {
      this.activeLevelId = this.project.levels[0].id;
    }
    const alive = (s: Picked) => this.editor.has(s.kind, s.id);
    this.others = this.others.filter(alive);
    if (this.selection && !alive(this.selection)) this.selection = this.others.shift() ?? null;
  }

  /** The project changed: snapshot, autosave, tell the views. */
  private changed(back: (() => void) | null = () => this.editor.undo()): void {
    const from = performance.now();
    // Locked dimensions hold their walls, and rooms placed from their walls follow them: both are part of
    // whatever just changed. A drag is put right when it is let go, so that it does not fight the pointer.
    if (!this.dragging) this.editor.solveConstraints();
    this.editor.refreshRooms();
    this.refresh();
    // What someone else has checked out stays as it was. A drag is judged when it is let go.
    if (back && !this.dragging) this.guard(back);
    try {
      if (this.keepHere) {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(this.project));
        this.onKept?.();
      }
    } catch {
      // Storage full or unavailable: the project is still in memory and can be saved to a file.
    }
    this.notify();
    this.cost = performance.now() - from;
  }
  /** How long the last change took to show everywhere, in milliseconds. */
  private cost = 0;
  /** A drag of a large model is shown on the plan alone; everything else is brought up to date when it is let go. */
  private behind = false;
  /** Told of each step of such a drag. */
  onDragged: () => void = () => {};

  private notify(): void {
    for (const fn of this.listeners) fn();
  }

  // ---- history, and the project as a whole --------------------------------

  /** Take back the last change made here. False when there was nothing to take back. */
  undo(): boolean {
    if (!this.editor.undo()) return false;
    this.changed(() => this.editor.redo());
    return true;
  }
  redo(): void {
    if (this.editor.redo()) this.changed(() => this.editor.undo());
  }
  get canUndo(): boolean {
    return this.editor.canUndo();
  }
  get canRedo(): boolean {
    return this.editor.canRedo();
  }

  /** Replace the whole project and clear the history. Throws if it is not a project. */
  load(project: Project): void {
    this.onReplaced?.();
    this.editor.load(JSON.stringify(project));
    this.selection = null;
    this.others = [];
    this.keptFresh = false;
    this.changed(null);
    this.acceptHeld();
  }

  // ---- working on a project of the server ----------------------------------

  /** Told just before another project takes this one's place. */
  onReplaced: (() => void) | null = null;
  /** Why nothing can be changed at the moment; null when it can. */
  readOnly: string | null = null;
  /** Told when the project has just been kept in this browser. */
  onKept: (() => void) | null = null;
  /** Whether the project is kept in this browser. One of the server's is not: the server keeps it. */
  keepHere = true;

  /** Whether an element is being dragged: what others do waits until it is let go. */
  get isDragging(): boolean {
    return this.dragging || this.holding;
  }
  /** The plan itself is being moved: what others do waits then too, so that it follows the hand. */
  holding = false;
  /** Open the server's copy: what is changed from here on is measured against it. */
  loadShared(project: unknown): void {
    this.load(core.parseProject(project));
    this.editor.share();
  }
  unshare(): void {
    this.editor.unshare();
  }
  /** What was changed here and is not at the server yet, as JSON; null when nothing was. */
  localChanges(): string | null {
    return this.editor.localChanges() ?? null;
  }
  /** Take in a change the server has accepted: `own` when it was made here and so shows already. */
  accept(patch: unknown, own: boolean): void {
    if (!this.editor.accept(JSON.stringify(patch), own)) return;
    // On a large model showing a change takes a while. What others do in quick succession, an AI client above
    // all, is shown together, so that the screen stays free to work on in between.
    if (own || this.cost < 120) return this.fromServer();
    this.shownLater ||= window.setTimeout(() => this.fromServer(), Math.min(2500, this.cost * 3));
  }
  private shownLater = 0;
  /** Take in the server's whole copy after a pause in the connection, keeping what was done here since. */
  catchUp(project: unknown): void {
    this.editor.catchUp(JSON.stringify(project));
    this.fromServer();
  }
  /** Go back to what the server has, after it refused a change. */
  giveWay(): void {
    this.editor.giveWay();
    this.fromServer();
  }
  private fromServer(): void {
    window.clearTimeout(this.shownLater);
    this.shownLater = 0;
    const from = performance.now();
    this.refresh();
    this.acceptHeld();
    this.notify();
    this.cost = performance.now() - from;
  }

  rename(name: string): void {
    this.editor.setName(name);
    this.changed();
  }

  // ---- selection and level: these belong to the screen --------------------

  /**
   * Select an element (null clears). With `add`, the element joins the
   * selection, or leaves it if it was already in.
   */
  select(selection: Selection, add = false): void {
    const same = (a: Selection, b: Selection) => !!a && !!b && a.kind === b.kind && a.id === b.id;
    if (!add || !selection || !this.selection) {
      this.selection = selection;
      this.others = [];
    } else if (same(this.selection, selection)) {
      this.selection = this.others.shift() ?? null;
    } else if (this.others.some((s) => same(s, selection))) {
      this.others = this.others.filter((s) => !same(s, selection));
    } else {
      // The newest pick is the one Properties shows.
      this.others.push(this.selection);
      this.selection = selection;
    }
    // Picking one element of a group picks the group: the one clicked is what Properties shows.
    if (!add && selection && !this.pickInsideGroups) {
      const group = (this.project.groups ?? []).find((g) => g.members.includes(selection.id));
      const rest = (group?.members ?? []).filter((id) => id !== selection.id).map((id) => this.find(id)).filter((s): s is Picked => !!s);
      this.others = rest;
    }
    this.notify();
  }

  /** When set, a click picks the single element even if it is in a group. */
  pickInsideGroups = false;

  /** The group an element is in, if any. */
  groupOf(id: string): { id: string; name: string; members: string[] } | undefined {
    return (this.project.groups ?? []).find((g) => g.members.includes(id));
  }

  /** Make a group of everything selected. Throws with the reason if it cannot be. */
  group(name = ''): void {
    this.editor.group(this.picked, name);
    this.changed();
  }

  /** Break up the groups the selected elements are in. Returns how many. */
  ungroup(): number {
    const broken = this.editor.ungroup(this.picked);
    if (broken) this.changed();
    return broken;
  }

  /** Select several elements at once; the first is the one Properties shows. */
  selectMany(list: Picked[]): void {
    this.selection = list[0] ?? null;
    this.others = list.slice(1);
    this.notify();
  }

  /** Everything selected. */
  get allSelected(): Picked[] {
    return this.selection ? [this.selection, ...this.others] : [];
  }

  isSelected(id: string): boolean {
    return this.selection?.id === id || this.others.some((s) => s.id === id);
  }

  /** The selected element, if it is of this kind. */
  selected<K extends SelectionKind>(kind: K): ElementOf<K> | null {
    const sel = this.selection;
    if (sel?.kind !== kind) return null;
    return (findElement(this.project, sel) as ElementOf<K> | undefined) ?? null;
  }

  setActiveLevel(id: string): void {
    this.activeLevelId = id;
    this.selection = null;
    this.others = [];
    this.notify();
  }

  get activeLevel(): Level {
    return this.project.levels.find((l) => l.id === this.activeLevelId) ?? this.project.levels[0];
  }

  // ---- questions for the core ---------------------------------------------

  /** An element's name as the project browser lists it, such as "Door 2"; null if it is gone. */
  label(sel: Picked): string | null {
    return this.editor.label(sel.kind, sel.id) ?? null;
  }

  /** The middle of an element in plan; null if it is gone. */
  anchor(sel: Picked): Point | null {
    const at = this.editor.anchor(sel.kind, sel.id);
    return at ? { x: at[0], y: at[1] } : null;
  }

  /** How many painted elements and how many type layers use a material. */
  materialUses(id: string): { elements: number; layers: number } {
    const [elements, layers] = this.editor.materialUses(id);
    return { elements, layers };
  }

  typeUses(id: string): number {
    return this.editor.typeUses(id);
  }

  /** The model ready to be drawn in 3D. Kept until something changes, so that choosing something does not build it anew. */
  drawing(): core.Drawing {
    if (this.pictured) return this.pictured;
    const made = this.editor.drawing();
    try {
      return (this.pictured = { ...JSON.parse(made.facts()), positions: made.positions(), normals: made.normals(), edges: made.edges(), bounds: made.bounds(), places: made.places() } as core.Drawing);
    } finally {
      made.free();
    }
  }
  private pictured: core.Drawing | null = null;

  /** The elements of one group that run into those of another by more than `tolerance` millimetres, and how many of each group there are. */
  clashes(first: string, second: string, tolerance: number): { found: { firstKind: SelectionKind; first: string; secondKind: SelectionKind; second: string; at: number }[]; first: number; second: number } {
    return JSON.parse(this.editor.clashes(first, second, tolerance));
  }

  /** The whole model as triangles: one vertex buffer and the run of it each element owns. */
  scene(): { positions: Float32Array; items: (core.SceneItem & { kind: SelectionKind })[] } {
    const built = this.editor.scene();
    try {
      return { positions: built.positions, items: JSON.parse(built.items) };
    } finally {
      built.free();
    }
  }

  // ---- the plan view's geometry: all of it is the core's -------------------

  /** Everything to paint for the active level, in painting order. */
  private drawn: { level: string; items: core.PlanItem[] } | null = null;
  plan(): core.PlanItem[] {
    // Kept until something changes, so that moving about the plan does not work it out again for every frame.
    if (this.drawn?.level !== this.activeLevelId) this.drawn = { level: this.activeLevelId, items: JSON.parse(this.editor.plan(this.activeLevelId)) as core.PlanItem[] };
    return this.drawn.items;
  }

  /**
   * What a click at `p` picks. `near` is the pointer's slack in metres and
   * `scale` the pixels to a metre. With `cycle`, a click on the selected area
   * picks the next one under it.
   */
  hit(p: Point, near: number, scale: number, cycle: boolean): Selection {
    const found = this.editor.hit(this.activeLevelId, p.x, p.y, near, scale, this.selection?.id, cycle);
    return found ? (JSON.parse(found) as Picked) : null;
  }

  /** The id of the wall under a point on the active level. */
  wallAt(p: Point, reach: number): string | null {
    return this.editor.wallAt(this.activeLevelId, p.x, p.y, reach) ?? null;
  }

  /** Where a door or window dropped at `p` would sit. */
  host(p: Point, kind: OpeningKind, reach: number): core.Host | null {
    const found = this.editor.host(this.activeLevelId, p.x, p.y, OPENING_WIDTH[kind], reach);
    return found ? (JSON.parse(found) as core.Host) : null;
  }

  /** The points an element can be stretched by: a line's two ends, or a boundary's corners. */
  handles(sel: Selection): Point[] {
    if (!sel) return [];
    const flat = this.editor.handles(sel.kind, sel.id);
    const points: Point[] = [];
    for (let i = 0; i < flat.length; i += 2) points.push({ x: flat[i], y: flat[i + 1] });
    return points;
  }

  /** Which handle of an element is within `reach` of a point, if any. */
  handleAt(sel: Picked, p: Point, reach: number): Part | null {
    const part = this.editor.handleAt(sel.kind, sel.id, p.x, p.y, reach);
    return part === undefined ? null : part === 'a' || part === 'b' ? part : Number(part);
  }

  /** Whether a point is inside a floor, roof, ceiling or room. */
  contains(sel: Picked, p: Point): boolean {
    return this.editor.contains(sel.kind, sel.id, p.x, p.y);
  }

  /** The plan extent of the active level's elements, or null when it is empty. */
  bounds(): { minX: number; minY: number; maxX: number; maxY: number } | null {
    const b = this.editor.bounds(this.activeLevelId);
    return b ? { minX: b[0], minY: b[1], maxX: b[2], maxY: b[3] } : null;
  }

  /** Everything on the active level whose middle is inside a box. */
  inside(min: Point, max: Point): Picked[] {
    return JSON.parse(this.editor.inside(this.activeLevelId, min.x, min.y, max.x, max.y)) as Picked[];
  }

  /**
   * Snap a point: to a wall end within `reach` if there is one, else to the
   * grid. With `from` and not `free`, the line from `from` is locked to 45° steps.
   */
  snap(p: Point, free: boolean, from: Point | null, reach: number): Point {
    const [x, y] = this.editor.snap(this.activeLevelId, p.x, p.y, free, from?.x, from?.y, reach);
    return { x, y };
  }

  // ---- changing elements --------------------------------------------------

  /**
   * Change one element as an undoable step: `mutate` edits a copy, which the
   * core then checks and puts in place of the original.
   */
  change<K extends SelectionKind>(sel: { kind: K; id: string }, mutate: (item: ElementOf<K>) => void): void {
    const current = findElement(this.project, sel);
    if (!current) return;
    const next = structuredClone(current) as ElementOf<K>;
    mutate(next);
    this.editor.put(sel.kind, sel.id, JSON.stringify(next));
    this.changed();
  }

  changeLevel(id: string, mutate: (level: Level) => void): void {
    const current = this.project.levels.find((l) => l.id === id);
    if (!current) return;
    const next = structuredClone(current);
    mutate(next);
    this.editor.putLevel(id, JSON.stringify(next));
    this.changed();
  }

  /** Say when everything selected is built ('created') or taken down ('demolished'). Null clears it. */
  setPhase(field: 'created' | 'demolished', phaseId: string | null): void {
    if (!this.selection) return;
    this.editor.setPhase(this.picked, field, phaseId ?? undefined);
    this.changed();
  }

  /** Replace the project's phases, earliest first. Throws with the reason if they are not valid. */
  putPhases(phases: Phase[]): void {
    this.editor.putPhases(JSON.stringify(phases));
    this.changed();
  }

  /** How elements stand at a phase, by id. Those that are simply new in it are left out. */
  phaseStatuses(phaseId: string): Record<string, 'existing' | 'demolished' | 'hidden'> {
    return JSON.parse(this.editor.phaseStatuses(phaseId));
  }

  /** Add a material, or replace the one with its id. */
  putMaterial(material: Material): void {
    this.editor.putMaterial(JSON.stringify(material));
    this.changed();
  }

  /** Throws with the reason when the material cannot be deleted. */
  deleteMaterial(id: string): void {
    this.editor.deleteMaterial(id);
    this.changed();
  }

  /** Add a wall or floor type, or replace the one with its id. Elements of the type take its thickness. */
  putType(type: AssemblyType): void {
    this.editor.putType(JSON.stringify(type));
    this.changed();
  }

  /** Throws with the reason when the type cannot be deleted. */
  deleteType(id: string): void {
    this.editor.deleteType(id);
    this.changed();
  }

  // ---- adding -------------------------------------------------------------

  addWall(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addWall(this.activeLevelId, ax, ay, bx, by, this.wallTypeId);
    this.changed();
  }

  /** Add a curtain wall: glass in a grid of mullions. */
  addCurtainWall(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addCurtainWall(this.activeLevelId, ax, ay, bx, by);
    this.changed();
  }

  /** Place a door or window in a wall, centred `offset` metres from its start. */
  addOpening(wallId: string, kind: OpeningKind, offset: number): void {
    this.editor.addOpening(wallId, kind, offset, kind === 'door' ? this.doorTypeId : this.windowTypeId);
    this.changed();
  }

  /** Add a floor, roof or ceiling with this boundary on the active level. */
  addSlab(kind: SlabKind, points: Point[]): void {
    const flat = Float64Array.from(points.flatMap((p) => [p.x, p.y]));
    this.editor.addSlab(this.activeLevelId, kind, flat, kind === 'floor' ? this.floorTypeId : undefined);
    this.changed();
  }

  addColumn(x: number, y: number): void {
    this.editor.addColumn(this.activeLevelId, x, y);
    this.changed();
  }

  addStair(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addStair(this.activeLevelId, ax, ay, bx, by);
    this.changed();
  }

  addRoom(points: Point[]): void {
    this.editor.addRoom(this.activeLevelId, Float64Array.from(points.flatMap((p) => [p.x, p.y])));
    this.changed();
  }

  /** Add a grid line. Lines running up the plan are numbered; lines running across are lettered. */
  addGrid(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addGrid(ax, ay, bx, by);
    this.changed();
  }

  /** Add a linear, radial, spot or angular dimension. An angular one also needs the end of its second arm. */
  addDimensionOf(kind: 'linear' | 'radial' | 'diameter' | 'spot' | 'coord' | 'angular', a: Point, b: Point, c?: Point): void {
    this.editor.addDimensionOf(this.activeLevelId, kind, a.x, a.y, b.x, b.y, c?.x, c?.y);
    this.changed();
  }

  addDimension(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addDimension(this.activeLevelId, ax, ay, bx, by);
    this.changed();
  }

  /** Add a text note and return its id. */
  addText(x: number, y: number): string {
    const id = this.editor.addText(this.activeLevelId, x, y);
    this.changed();
    return id;
  }

  /** Tag an element with its name, the tag placed at (x, y). */
  addTag(target: Picked, x: number, y: number): void {
    this.editor.addTag(this.activeLevelId, target.kind, target.id, x, y);
    this.changed();
  }

  addRailing(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addRailing(this.activeLevelId, ax, ay, bx, by);
    this.changed();
  }

  addRamp(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addRamp(this.activeLevelId, ax, ay, bx, by);
    this.changed();
  }

  addComponent(x: number, y: number): void {
    this.editor.addComponent(this.activeLevelId, this.family, x, y);
    this.changed();
  }

  /** Add a beam, duct or pipe on the active level. */
  addMember(role: MemberRole, ax: number, ay: number, bx: number, by: number): void {
    this.editor.addMember(this.activeLevelId, role, ax, ay, bx, by);
    this.changed();
  }

  addFooting(x: number, y: number): void {
    this.editor.addFooting(this.activeLevelId, x, y);
    this.changed();
  }

  addExtrusion(points: Point[]): void {
    this.editor.addExtrusion(this.activeLevelId, Float64Array.from(points.flatMap((p) => [p.x, p.y])));
    this.changed();
  }

  /** Fill the box around a boundary with beams at a spacing. Returns how many were made. */
  addBeamSystem(points: Point[], spacing: number): number {
    const made = this.editor.addBeamSystem(this.activeLevelId, Float64Array.from(points.flatMap((p) => [p.x, p.y])), spacing);
    if (made) this.changed();
    return made;
  }

  /** A truss between two points under the top of the level. Returns how many members it is made of. */
  addTruss(a: Point, b: Point, depth: number): number {
    const made = this.editor.addTruss(this.activeLevelId, a.x, a.y, b.x, b.y, depth);
    if (made) this.changed();
    return made;
  }

  /** Put a strip foundation under each selected wall. Returns how many were made. */
  addWallFoundations(): number {
    if (!this.selection) return 0;
    const made = this.editor.addWallFoundations(this.picked);
    if (made) this.changed();
    return made;
  }

  /** Replace the services systems. Throws with the reason if they are not valid. */
  putSystems(systems: System[]): void {
    this.editor.putSystems(JSON.stringify(systems));
    this.changed();
  }

  /** Mark drafting as belonging to one kept view only, so that it shows there and nowhere else. */
  setViewOf(sels: NonNullable<Selection>[], viewId: string): void {
    if (!sels.length) return;
    this.editor.setData(JSON.stringify(sels), 'view', JSON.stringify(viewId));
    this.changed();
  }

  /** Set a piece of engineering data on everything selected; null clears it. Throws if it does not fit. */
  setData(key: 'system' | 'load' | 'watts' | 'rebar' | 'connectionA' | 'connectionB' | 'baseplate' | 'precast' | 'butt' | 'section' | 'rise' | 'sweep' | 'attachTo' | 'flex' | 'gridLines' | 'supports' | 'pathRebar' | 'params' | 'paintExterior' | 'paintInterior' | 'pathSweep' | 'reveal' | 'copeA' | 'copeB' | 'wrap' | 'join' | 'dormer' | 'comments', value: unknown): void {
    if (!this.selection) return;
    this.editor.setData(this.picked, key, JSON.stringify(value));
    this.changed();
  }

  /** Add a family of the project's own, or replace the one with its id. Throws with the reason if it is not valid. */
  putFamily(family: FamilyDef): void {
    this.editor.putFamily(JSON.stringify(family));
    this.changed();
  }

  /** Remove one of the project's own families. Throws if it is in use. */
  deleteFamily(id: string): void {
    this.editor.deleteFamily(id);
    this.changed();
  }

  /** Extend or trim a wall to another wall's line. Throws with the reason if they never meet. */
  extendWall(wallId: string, boundaryId: string): void {
    this.editor.extendWall(wallId, boundaryId);
    this.changed();
  }

  /** Everything selected, as a text to keep in a file and load into another project. */
  exportSelection(): string {
    this.editor.copy(this.picked, this.activeLevelId);
    return this.editor.clipboardExport();
  }

  /** Put the elements of a group file on the active level, in the place they had, as one group. Returns how many. */
  importGroup(text: string, name: string): number {
    this.editor.clipboardImport(text);
    const made = JSON.parse(this.editor.paste(this.activeLevelId)) as Picked[];
    if (!made.length) return 0;
    this.selection = made[0];
    this.others = made.slice(1);
    if (made.length > 1) this.editor.group(JSON.stringify(made), name);
    this.changed();
    return made.length;
  }

  /** Replace the keynote table. */
  /** Set a schedule's own columns: headings with formulas over its other columns. Throws with the reason if one does not work. */
  putScheduleColumns(schedule: string, columns: { name: string; formula: string }[]): void {
    this.editor.putScheduleColumns(schedule, JSON.stringify(columns));
    this.changed();
  }

  putKeynotes(table: Record<string, string>): void {
    this.editor.putKeynotes(JSON.stringify(table));
    this.changed();
  }

  /** Extend or trim any line element to another line. Throws with the reason if they never meet. */
  extendLine(line: Picked, boundary: Picked): void {
    this.editor.extendLine(JSON.stringify([line]), JSON.stringify([boundary]));
    this.changed();
  }

  /** Cut the selected run of duct, pipe, tray or conduit into stock lengths. Returns how many pieces. */
  splitRun(): number {
    const made = JSON.parse(this.editor.splitRun(this.picked)) as Picked[];
    this.changed();
    this.selectMany(made);
    return made.length;
  }

  /** Set what the sheets' title block says: client, address, job number, who drew and checked. */
  putTitleBlock(fields: Record<string, string>): void {
    this.editor.putTitleBlock(JSON.stringify(fields));
    this.changed();
  }

  /** Make a symbol of the project's own from the detail lines selected. Returns its id. */
  makeSymbol(name: string): string {
    const id = this.editor.makeSymbol(this.picked, name);
    this.changed();
    return id;
  }

  /** Remove a symbol of the project's own. */
  deleteSymbol(id: string): void {
    this.editor.deleteSymbol(id);
    this.changed();
  }

  /** Replace the plan views kept under a name. */
  putPlanViews(views: PlanView[]): void {
    this.editor.putPlanViews(JSON.stringify(views));
    this.changed();
  }

  /** Run several commands as one undo step, as a script or a graph does. */
  batch(run: () => void): void {
    this.editor.beginBatch();
    try {
      run();
    } finally {
      this.editor.endBatch();
      this.refresh();
      this.notify();
    }
  }

  /** Keep the walls selected equally spaced from now on. Throws with the reason if they cannot be. */
  setEqualSpacing(): void {
    this.editor.setEqualSpacing(this.picked);
    this.changed();
  }

  /** Keep the walls selected on a grid line, or with null let them go. Throws if a wall does not run its way. */
  setAligned(gridId: string | null): void {
    this.editor.setAligned(this.picked, gridId ?? undefined);
    this.changed();
  }

  /** Release the equal spacing the walls selected are held in. */
  clearEqualSpacing(): void {
    this.editor.clearEqualSpacing(this.picked);
    this.changed();
  }

  /** The ids of everything selected. */
  selectedIds(): string[] {
    return [...(this.selection ? [this.selection] : []), ...this.others].map((s) => s.id);
  }

  /** Replace the worksets. Throws with the reason if they are not valid. */
  putWorksets(worksets: Phase[]): void {
    this.editor.putWorksets(JSON.stringify(worksets));
    this.changed();
  }

  /** Put everything selected in a workset, or with null back in the shared part. */
  setWorkset(worksetId: string | null): void {
    if (!this.selection) return;
    this.editor.setWorkset(this.picked, worksetId ?? undefined);
    this.changed();
  }

  // ---- what others have checked out ----------------------------------------

  /** Who else holds an element, if anyone. Set by worksharing; null when this copy is not shared. */
  heldBy: ((id: string) => string | null) | null = null;
  /** Told when a change is put back because it touched what someone else holds. */
  onRefused: ((message: string) => void) | null = null;
  /** Each element someone else holds, as it stood when last accepted. */
  private kept = new Map<string, string>();
  private keptFresh = false;
  private dragging = false;

  /** The elements someone else holds, as they stand now. */
  private heldNow(): Map<string, string> {
    const out = new Map<string, string>();
    if (!this.heldBy) return out;
    for (const kind of Object.keys(LISTS) as SelectionKind[]) {
      for (const item of this.project[LISTS[kind]] as { id: string }[]) {
        // A room's outline follows its walls by itself, so that alone is nobody's change to the room.
        if (this.heldBy(item.id)) out.set(item.id, JSON.stringify(kind === 'room' ? { ...item, points: null } : item));
      }
    }
    return out;
  }

  /** Take the model as it stands as the accepted state of what others hold: after loading, and when check-outs change. */
  acceptHeld(): void {
    this.kept = this.heldNow();
    this.keptFresh = true;
  }

  /**
   * After a change: if it altered or removed something someone else holds, put it back. `back` undoes the
   * change just made. Returns true if it was put back.
   */
  private guard(back: () => void): boolean {
    if (this.readOnly) {
      back();
      this.refresh();
      this.onRefused?.(this.readOnly);
      return true;
    }
    if (!this.heldBy || !this.keptFresh) {
      this.acceptHeld();
      return false;
    }
    const now = this.heldNow();
    const broken = [...this.kept].find(([id, was]) => now.get(id) !== was);
    if (!broken) {
      this.kept = now;
      return false;
    }
    const holder = this.heldBy(broken[0]) ?? 'someone else';
    back();
    this.refresh();
    // Named once it is back: a removed element has no name while it is gone.
    const found = this.find(broken[0]);
    const name = (found && this.label(found)) ?? 'An element';
    this.kept = this.heldNow();
    this.onRefused?.(`${name} is checked out by ${holder}, so that change was put back. Ask them to give it back, or work on something else.`);
    return true;
  }

  /** Replace the design options. Throws with the reason if they are not valid. */
  putOptions(options: Phase[]): void {
    this.editor.putOptions(JSON.stringify(options));
    this.changed();
  }

  /** Put everything selected in a design option, or with null in every option. */
  setOption(optionId: string | null): void {
    if (!this.selection) return;
    this.editor.setOption(this.picked, optionId ?? undefined);
    this.changed();
  }

  /** Replace the project's parameters. Throws with the reason if they are not valid. */
  putParameters(parameters: Parameter[]): void {
    this.editor.putParameters(JSON.stringify(parameters));
    this.changed();
  }

  /** Give everything selected a value for a parameter; null clears it. Throws if the value does not fit. */
  setValue(parameterId: string, value: string | number | boolean | null): void {
    if (!this.selection) return;
    this.editor.setValue(this.picked, parameterId, JSON.stringify(value));
    this.changed();
  }

  /** Replace the annotations on elevations and sections. */
  putViewMarks(marks: ViewMark[]): void {
    this.editor.putViewMarks(JSON.stringify(marks));
    this.changed();
  }

  /** Replace the project's issues. */
  putIssues(issues: Issue[]): void {
    this.editor.putIssues(JSON.stringify(issues));
    this.changed();
  }

  /** The element with an id, whatever kind it is. */
  find(id: string): Picked | null {
    for (const kind of Object.keys(LISTS) as SelectionKind[]) {
      if ((this.project[LISTS[kind]] as { id: string }[]).some((x) => x.id === id)) return { kind, id };
    }
    return null;
  }

  /** Replace the project's sheets. Throws with the reason if they are not valid. */
  putSheets(sheets: Sheet[]): void {
    this.editor.putSheets(JSON.stringify(sheets));
    this.changed();
  }

  /** Replace the project's general notes. */
  putNotes(notes: string[]): void {
    this.editor.putNotes(JSON.stringify(notes));
    this.changed();
  }

  /** Replace the project's revisions. Throws with the reason if they are not valid. */
  putRevisions(revisions: Revision[]): void {
    this.editor.putRevisions(JSON.stringify(revisions));
    this.changed();
  }

  /** Add a toposurface from points and the height of each above the level. */
  /** An elliptical wall on the active level: its long axis from a to b, `short` across. Returns how many walls it is made of. */
  addEllipseWalls(a: Point, b: Point, short: number): number {
    const made = this.editor.addEllipseWalls(this.activeLevelId, a.x, a.y, b.x, b.y, short);
    if (made) this.changed();
    return made;
  }

  /** Bring the ground inside an outline to one height above the active level. Returns how many toposurfaces changed. */
  gradeGround(outline: Point[], height: number): number {
    const changed = this.editor.gradeGround(this.activeLevelId, Float64Array.from(outline.flatMap((p) => [p.x, p.y])), height);
    if (changed) this.changed();
    return changed;
  }

  addTopo(points: Point[], heights: number[]): void {
    this.editor.addTopo(this.activeLevelId, Float64Array.from(points.flatMap((p, i) => [p.x, p.y, heights[i] ?? 0])));
    this.changed();
  }

  /** Add drafting to the active level's plan. */
  addDetail(shape: Detail['shape'], points: Point[]): void {
    this.editor.addDetail(this.activeLevelId, shape, Float64Array.from(points.flatMap((p) => [p.x, p.y])));
    this.changed();
  }

  /** Pin everything selected in place, or let it go. */
  setPinned(pinned: boolean): void {
    if (!this.selection) return;
    this.editor.setPinned(this.picked, pinned);
    this.changed();
  }

  /** Add the room around a point, found from the walls. Throws with the reason if the point is not enclosed. */
  addRoomAt(x: number, y: number): void {
    this.editor.addRoomAt(this.activeLevelId, x, y);
    this.changed();
  }

  /** The boundary a room placed at a point would get, or null if the point is not enclosed. */
  roomBoundaryAt(p: Point): Point[] | null {
    const flat = this.editor.roomBoundaryAt(this.activeLevelId, p.x, p.y);
    if (!flat.length) return null;
    return Array.from({ length: flat.length / 2 }, (_, i) => ({ x: flat[i * 2], y: flat[i * 2 + 1] }));
  }

  /** From a mass: a floor on every level it passes, or walls round it on each. Returns how many were made. */
  buildFromMass(id: string, what: 'floors' | 'walls' | 'curtain' | 'roof' | 'faces'): number {
    const made = this.editor.buildFromMass(id, what);
    if (made) this.changed();
    return made;
  }

  /** Turn everything selected by an angle (degrees, clockwise on the plan), about a point or its own middle. */
  rotateBy(degrees: number, about?: Point): void {
    if (!this.selection) return;
    this.editor.rotateBy(this.picked, degrees, about?.x, about?.y);
    this.changed();
  }

  /** Mirror everything selected across the line through two points, keeping the originals if `copy`. */
  mirrorAbout(a: Point, b: Point, copy: boolean): number {
    if (!this.selection) return 0;
    const made = JSON.parse(this.editor.mirrorAbout(this.picked, a.x, a.y, b.x, b.y, copy)) as Picked[];
    if (!made.length) return 0;
    this.changed();
    this.selectMany(made);
    return made.length;
  }

  /** Make everything selected bigger or smaller about its middle. */
  scaleBy(factor: number): void {
    if (!this.selection) return;
    this.editor.scaleBy(this.picked, factor);
    this.changed();
  }

  /** Copy everything selected round a centre: `count` in all, spread over `degrees`. Returns how many copies. */
  arrayRadial(centre: Point, count: number, degrees: number): number {
    if (!this.selection) return 0;
    const made = JSON.parse(this.editor.arrayRadial(this.picked, centre.x, centre.y, count, degrees)) as Picked[];
    if (made.length) this.changed();
    return made.length;
  }

  /** Add a shaft: an opening through the floors it passes. */
  addShaft(points: Point[]): void {
    this.editor.addShaft(this.activeLevelId, Float64Array.from(points.flatMap((p) => [p.x, p.y])));
    this.changed();
  }

  /** Add a door or window type, or replace the one with its id. Throws with the reason if it is not valid. */
  putOpeningType(type: OpeningType): void {
    this.editor.putOpeningType(JSON.stringify(type));
    this.changed();
  }

  /** Remove a door or window type. Throws with the reason if it is in use or the last of its kind. */
  deleteOpeningType(id: string): void {
    this.editor.deleteOpeningType(id);
    this.changed();
  }

  /** Add a section line. It cuts every level. */
  addSection(ax: number, ay: number, bx: number, by: number): void {
    this.editor.addSection(ax, ay, bx, by);
    this.changed();
  }

  /** Add a level above the top one and make it the active level. */
  addLevel(): void {
    const id = this.editor.addLevel();
    this.changed();
    this.setActiveLevel(id);
  }

  // ---- commands on the selection ------------------------------------------

  private get picked(): string {
    return JSON.stringify(this.allSelected);
  }

  /** Delete everything selected, as one undoable step. */
  deleteSelection(): void {
    if (!this.selection) return;
    this.editor.delete(this.picked);
    this.changed();
  }

  /** Copy what is selected, moved by (dx, dy), and select the copies. */
  duplicateSelection(dx = 0.5, dy = 0.5): void {
    if (!this.selection) return;
    const made = JSON.parse(this.editor.duplicate(this.picked, dx, dy)) as Picked[];
    this.changed();
    if (made.length) this.selectMany(made);
  }

  /** Make `count` copies of what is selected in a row, each (dx, dy) from the last. */
  arraySelection(count: number, dx: number, dy: number): void {
    if (!this.selection) return;
    this.editor.array(this.picked, count, dx, dy);
    this.changed();
  }

  /** Turn or flip what is selected about its middle (the middle of the group, for several). */
  transformSelection(how: 'rotate' | 'mirror-x' | 'mirror-y'): void {
    if (!this.selection) return;
    this.editor.transform(this.picked, how);
    this.changed();
  }

  /** Copy the selected lines (walls, railings and the like) `distance` metres to one side. Returns how many. */
  offsetSelection(distance: number): number {
    const made = JSON.parse(this.editor.offset(this.picked, distance)) as Picked[];
    this.changed();
    if (made.length) this.selectMany(made);
    return made.length;
  }

  /** Give everything selected a material, where it can take one. Returns how many took it. */
  paintSelection(materialId: string): number {
    const painted = this.editor.paint(this.picked, materialId);
    if (painted) this.changed();
    return painted;
  }

  /** Give one element a material. False if its kind takes none. */
  paint(sel: Picked, materialId: string): boolean {
    const painted = this.editor.paint(JSON.stringify([sel]), materialId) > 0;
    if (painted) this.changed();
    return painted;
  }

  /** Turn a wall end for end, which swaps its exterior and interior sides. */
  flipWall(id: string): void {
    this.editor.flipWall(id);
    this.changed();
  }

  /** Cut a wall in two at the point on it nearest `at`. False if that is too near an end. */
  splitWallAt(id: string, at: Point): boolean {
    const made = this.editor.splitWallAt(id, at.x, at.y) !== undefined;
    if (made) this.changed();
    return made;
  }

  /** Bring two walls to a corner, each keeping the side it was clicked on. Throws with the reason if they cannot meet. */
  trimWalls(first: string, firstAt: Point, second: string, secondAt: Point): void {
    this.editor.trimWalls(first, firstAt.x, firstAt.y, second, secondAt.x, secondAt.y);
    this.changed();
  }

  /** Move a wall onto the line of a parallel one. Throws with the reason if they are not parallel. */
  alignWalls(reference: string, wall: string): void {
    this.editor.alignWalls(reference, wall);
    this.changed();
  }

  // ---- clipboard ----------------------------------------------------------

  /** Copy what is selected to the clipboard. Doors, windows and tags go with their wall or element, not alone. */
  copySelection(): number {
    return this.editor.copy(this.picked, this.activeLevelId);
  }

  cutSelection(): number {
    const count = this.copySelection();
    if (count) this.deleteSelection();
    return count;
  }

  /**
   * Paste the clipboard onto the active level and select what was pasted. On
   * the level it came from each paste steps aside; on another level it lands
   * in the same place, which is how a floor is repeated upward.
   */
  paste(): number {
    const made = JSON.parse(this.editor.paste(this.activeLevelId)) as Picked[];
    if (!made.length) return 0;
    this.changed();
    this.selectMany(made);
    return made.length;
  }

  // ---- dragging -----------------------------------------------------------

  /** Take hold of an element at `from`. With several selected and the body held, they all move. */
  dragBegin(sel: Picked, part: Part, from: Point): void {
    this.editor.dragBegin(sel.kind, sel.id, String(part), from.x, from.y, this.picked, this.activeLevelId);
    this.dragging = true;
  }

  /** Move what is held so the pointer, at `to`, still holds it. `reach` is the snap distance in metres. */
  dragTo(to: Point, free: boolean, reach: number): void {
    this.editor.dragTo(to.x, to.y, free, reach);
    if (!this.behind && this.cost < 25) return this.changed();
    this.behind = true;
    this.drawn = this.pictured = null;
    this.onDragged();
  }

  /** Let go. True if anything moved. */
  dragEnd(): boolean {
    const moved = this.editor.dragEnd();
    this.dragging = false;
    const behind = this.behind;
    this.behind = false;
    // Locked dimensions take hold again now that the drag is over.
    if ((moved && this.editor.solveConstraints()) || (moved && behind)) {
      this.editor.refreshRooms();
      this.refresh();
      this.notify();
    }
    // A drag that moved what someone else holds, itself or a wall joined to it, is put back whole.
    if (moved && this.guard(() => this.editor.undo())) {
      this.notify();
      return false;
    }
    return moved;
  }
}
