import { AssemblyType, DEFAULT_MATERIALS, DEFAULT_TYPES, FAMILIES, Material, typeThickness } from './library';

/** The project: plain data, metres throughout. Plan x runs right, y runs down the screen. */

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
  /** Which face the drawn line is: 0 the centreline, 1 the exterior face, 2 the interior face. */
  location?: 0 | 1 | 2;
  /** Height of the wall's base above its level. */
  baseOffset?: number;
  /** One of STRUCTURAL_USAGES. */
  structural?: string;
}

/** A project's wall or floor type by id, or its first of that kind. */
export function assemblyType(p: Project, kind: 'wall' | 'floor', id: string | undefined): AssemblyType {
  const ofKind = p.types.filter((t) => t.kind === kind);
  return ofKind.find((t) => t.id === id) ?? ofKind[0] ?? DEFAULT_TYPES.find((t) => t.kind === kind)!;
}
export const wallType = (p: Project, wall: Wall): AssemblyType => assemblyType(p, 'wall', wall.type);
export const materialOf = (p: Project, id: string | undefined): Material | undefined =>
  p.materials.find((m) => m.id === id);

/**
 * Where a wall's body runs: its drawn line moved half a thickness when that
 * line is one of its faces. The exterior is to the left of the wall's direction.
 */
export function wallCentre(wall: Wall): { ax: number; ay: number; bx: number; by: number } {
  const { ax, ay, bx, by } = wall;
  if (!wall.location) return { ax, ay, bx, by };
  const len = Math.hypot(bx - ax, by - ay) || 1;
  const shift = (wall.location === 1 ? -1 : 1) * (wall.thickness / 2);
  const nx = ((by - ay) / len) * shift;
  const ny = (-(bx - ax) / len) * shift;
  return { ax: ax + nx, ay: ay + ny, bx: bx + nx, by: by + ny };
}
/** A wall as drawn: the same wall with its ends on the centre of its body. */
export const centred = (wall: Wall): Wall => ({ ...wall, ...wallCentre(wall) });

/** The material an element shows: its own if it has one, else its type's outermost layer. */
export function elementMaterial(
  p: Project,
  kind: SelectionKind,
  item: { materialId?: string; type?: string; kind?: string; family?: string },
): Material | undefined {
  if (item.materialId) return materialOf(p, item.materialId);
  if (kind === 'wall') return materialOf(p, assemblyType(p, 'wall', item.type).layers[0]?.materialId);
  if (kind === 'slab' && item.kind === 'floor' && item.type) {
    return materialOf(p, assemblyType(p, 'floor', item.type).layers[0]?.materialId);
  }
  if (kind === 'component') return materialOf(p, FAMILIES.find((f) => f.id === item.family)?.materialId);
  return undefined;
}

/** Give every wall and floor of a type the thickness of its layers, after they change. */
export function syncTypeThickness(p: Project, typeId: string): void {
  const type = p.types.find((t) => t.id === typeId);
  if (!type) return;
  const thickness = typeThickness(type);
  if (type.kind === 'wall') {
    const first = p.types.find((t) => t.kind === 'wall')?.id;
    for (const w of p.walls) if ((w.type ?? first) === typeId) w.thickness = thickness;
  } else for (const s of p.slabs) if (s.kind === 'floor' && s.type === typeId) s.thickness = thickness;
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
  materialId?: string;
  mark?: string;
  manufacturer?: string;
  model?: string;
  url?: string;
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
}

export const OPENING_DEFAULTS: Record<OpeningKind, { width: number; height: number; sill: number }> = {
  door: { width: 0.9, height: 2.1, sill: 0 },
  window: { width: 1.2, height: 1.2, sill: 0.9 },
};

export type SlabKind = 'floor' | 'roof' | 'ceiling';
export interface Point {
  x: number;
  y: number;
}

/**
 * A floor or a roof, drawn as a boundary on a level. A floor's top is at the
 * level's elevation; a roof sits on top of the level's walls.
 */
export interface Slab {
  id: string;
  levelId: string;
  kind: SlabKind;
  points: Point[];
  thickness: number;
  /** Roofs only: slope in degrees; 0 is a flat roof. */
  pitch: number;
  /** Ceilings only: height of the underside above the level. */
  height?: number;
  /** Floors only: the id of a floor type in the project. */
  type?: string;
  materialId?: string;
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
}

/** A straight stair from its start up to its end, rising one level height. */
export interface Stair {
  id: string;
  levelId: string;
  ax: number;
  ay: number;
  bx: number;
  by: number;
  width: number;
  materialId?: string;
}

/** A named room, drawn as a boundary. */
export interface Room {
  id: string;
  levelId: string;
  name: string;
  points: Point[];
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
}

/** A line of text in plan. `size` is the letter height in metres. */
export interface TextNote {
  id: string;
  levelId: string;
  x: number;
  y: number;
  text: string;
  size: number;
}

/** A label that names another element and points at it. */
export interface Tag {
  id: string;
  levelId: string;
  target: { kind: SelectionKind; id: string };
  x: number;
  y: number;
}

/** The steps of a stair climbing `rise` metres: how many, and each one's going and riser. */
export function stairSteps(stair: Stair, rise: number): { count: number; going: number; riser: number } {
  const count = Math.max(2, Math.round(rise / 0.17));
  return { count, going: Math.hypot(stair.bx - stair.ax, stair.by - stair.ay) / count, riser: rise / count };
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
  /** The project's own materials and wall and floor types, seeded from the library. */
  materials: Material[];
  types: AssemblyType[];
}

export type SelectionKind =
  | 'wall' | 'opening' | 'slab' | 'column' | 'stair' | 'room' | 'grid'
  | 'dimension' | 'text' | 'tag' | 'railing' | 'ramp' | 'component';
export type Selection = { kind: SelectionKind; id: string } | null;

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
} as const satisfies Record<SelectionKind, keyof Project>;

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

export function pointInPolygon(p: Point, points: Point[]): boolean {
  let inside = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const a = points[i];
    const b = points[j];
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) {
      inside = !inside;
    }
  }
  return inside;
}

const STORAGE_KEY = 'web-bim-editor.project';
let counter = 0;
export const newId = (prefix: string): string =>
  `${prefix}-${Date.now().toString(36)}-${(counter++).toString(36)}`;

export function emptyProject(): Project {
  return {
    version: 1,
    name: 'Untitled house',
    levels: [{ id: newId('level'), name: 'Ground floor', elevation: 0, height: 3 }],
    walls: [],
    openings: [],
    slabs: [],
    columns: [],
    stairs: [],
    rooms: [],
    grids: [],
    dimensions: [],
    texts: [],
    tags: [],
    railings: [],
    ramps: [],
    components: [],
    materials: structuredClone(DEFAULT_MATERIALS),
    types: structuredClone(DEFAULT_TYPES),
  };
}

export const wallLength = (w: Wall): number => Math.hypot(w.bx - w.ax, w.by - w.ay);

/** Throws with a readable reason when `data` is not a project this version can open. */
export function parseProject(data: unknown): Project {
  const p = data as Project;
  if (!p || p.version !== 1 || !Array.isArray(p.levels) || !Array.isArray(p.walls)) {
    throw new Error('This is not a web-bim-editor project file.');
  }
  if (!p.levels.length) throw new Error('The project has no levels.');
  const num = (v: unknown) => typeof v === 'number' && Number.isFinite(v);
  for (const l of p.levels) {
    if (typeof l.id !== 'string' || !num(l.elevation) || !num(l.height)) {
      throw new Error('The project has a damaged level.');
    }
  }
  const levelIds = new Set(p.levels.map((l) => l.id));
  for (const w of p.walls) {
    if (![w.ax, w.ay, w.bx, w.by, w.thickness, w.height].every(num) || !levelIds.has(w.levelId)) {
      throw new Error('The project has a damaged wall.');
    }
  }
  if (p.openings === undefined) p.openings = []; // projects saved before doors and windows
  if (!Array.isArray(p.openings)) throw new Error('The project has damaged doors or windows.');
  const wallIds = new Set(p.walls.map((w) => w.id));
  for (const o of p.openings) {
    const known = o.kind === 'door' || o.kind === 'window';
    if (!known || ![o.offset, o.width, o.height, o.sill].every(num) || !wallIds.has(o.wallId)) {
      throw new Error('The project has a damaged door or window.');
    }
  }
  if (p.slabs === undefined) p.slabs = []; // projects saved before floors and roofs
  if (!Array.isArray(p.slabs)) throw new Error('The project has damaged floors or roofs.');
  for (const s of p.slabs) {
    const ok =
      (s.kind === 'floor' || s.kind === 'roof' || s.kind === 'ceiling') &&
      (s.height === undefined || num(s.height)) &&
      levelIds.has(s.levelId) &&
      num(s.thickness) &&
      num(s.pitch) &&
      Array.isArray(s.points) &&
      s.points.length >= 3 &&
      s.points.every((q) => q && num(q.x) && num(q.y));
    if (!ok) throw new Error('The project has a damaged floor or roof.');
  }
  // Projects saved before materials and types existed get the library's.
  if (!Array.isArray(p.materials) || !p.materials.length) p.materials = structuredClone(DEFAULT_MATERIALS);
  if (!Array.isArray(p.types) || !p.types.some((t) => t.kind === 'wall')) p.types = structuredClone(DEFAULT_TYPES);
  // Projects saved before these existed have none.
  for (const key of ['columns', 'stairs', 'rooms', 'grids', 'dimensions', 'texts', 'tags', 'railings', 'ramps', 'components'] as const) {
    if (p[key] === undefined) (p[key] as unknown[]) = [];
    if (!Array.isArray(p[key])) throw new Error(`The project has damaged ${key}.`);
  }
  const onLevel = (e: { levelId: string }) => levelIds.has(e.levelId);
  const fine =
    p.columns.every((c) => onLevel(c) && [c.x, c.y, c.width, c.depth, c.height].every(num)) &&
    p.stairs.every((t) => onLevel(t) && [t.ax, t.ay, t.bx, t.by, t.width].every(num)) &&
    p.rooms.every(
      (r) => onLevel(r) && typeof r.name === 'string' && Array.isArray(r.points) &&
        r.points.length >= 3 && r.points.every((q) => q && num(q.x) && num(q.y)),
    ) &&
    p.grids.every((g) => typeof g.label === 'string' && [g.ax, g.ay, g.bx, g.by].every(num)) &&
    p.dimensions.every((d) => onLevel(d) && [d.ax, d.ay, d.bx, d.by, d.offset].every(num)) &&
    p.texts.every((t) => onLevel(t) && typeof t.text === 'string' && [t.x, t.y, t.size].every(num)) &&
    p.tags.every((t) => onLevel(t) && typeof t.target?.id === 'string' && [t.x, t.y].every(num)) &&
    p.railings.every((r) => onLevel(r) && [r.ax, r.ay, r.bx, r.by, r.height].every(num)) &&
    p.ramps.every((r) => onLevel(r) && [r.ax, r.ay, r.bx, r.by, r.width, r.rise].every(num)) &&
    p.components.every((c) => onLevel(c) && [c.x, c.y, c.rotation, c.width, c.depth, c.height].every(num)) &&
    p.materials.every((m) => typeof m.id === 'string' && typeof m.name === 'string' && num(m.color)) &&
    p.types.every((t) => typeof t.id === 'string' && Array.isArray(t.layers) && t.layers.every((l) => num(l.thickness)));
  if (!fine) throw new Error('The project has a damaged column, stair, room, grid or annotation.');
  return p;
}

/** The level an element is on, or null for a grid line (every level) or a missing element. */
function levelOf(p: Project, sel: NonNullable<Selection>): string | null {
  if (sel.kind === 'grid') return null;
  if (sel.kind === 'opening') {
    const o = p.openings.find((x) => x.id === sel.id);
    return p.walls.find((w) => w.id === o?.wallId)?.levelId ?? null;
  }
  const list = p[LISTS[sel.kind]] as { id: string; levelId: string }[];
  return list.find((x) => x.id === sel.id)?.levelId ?? null;
}

/** An element's name as the project browser lists it, such as "Door 2"; null if it is gone. */
export function elementLabel(p: Project, sel: NonNullable<Selection>): string | null {
  const levelId = levelOf(p, sel);
  if (sel.kind === 'grid') {
    const g = p.grids.find((x) => x.id === sel.id);
    return g ? `Grid ${g.label}` : null;
  }
  if (!levelId) return null;
  if (sel.kind === 'room') return p.rooms.find((r) => r.id === sel.id)?.name ?? null;
  const name = (word: string, peers: { id: string }[]) => `${word} ${peers.findIndex((x) => x.id === sel.id) + 1}`;
  const here = <T extends { levelId: string }>(all: T[]) => all.filter((x) => x.levelId === levelId);
  if (sel.kind === 'opening') {
    const kind = p.openings.find((o) => o.id === sel.id)!.kind;
    const walls = new Set(here(p.walls).map((w) => w.id));
    return name(kind === 'door' ? 'Door' : 'Window', p.openings.filter((o) => o.kind === kind && walls.has(o.wallId)));
  }
  if (sel.kind === 'slab') {
    const kind = p.slabs.find((s) => s.id === sel.id)!.kind;
    return name(kind[0].toUpperCase() + kind.slice(1), here(p.slabs).filter((s) => s.kind === kind));
  }
  const word = sel.kind[0].toUpperCase() + sel.kind.slice(1);
  return name(word, here(p[LISTS[sel.kind]] as { id: string; levelId: string }[]));
}

/** The point in plan a tag's leader points at: the middle of the element. */
export function elementAnchor(p: Project, sel: NonNullable<Selection>): Point | null {
  const middle = (pts: Point[]) => ({
    x: pts.reduce((sum, q) => sum + q.x, 0) / pts.length,
    y: pts.reduce((sum, q) => sum + q.y, 0) / pts.length,
  });
  if (sel.kind === 'opening') {
    const o = p.openings.find((x) => x.id === sel.id);
    const w = p.walls.find((x) => x.id === o?.wallId);
    if (!o || !w) return null;
    const t = o.offset / (wallLength(w) || 1);
    return { x: w.ax + (w.bx - w.ax) * t, y: w.ay + (w.by - w.ay) * t };
  }
  const item = (p[LISTS[sel.kind]] as { id: string }[]).find((x) => x.id === sel.id) as
    | (Partial<Point> & { points?: Point[]; ax?: number; ay?: number; bx?: number; by?: number })
    | undefined;
  if (!item) return null;
  if (item.points) return middle(item.points);
  if (item.ax !== undefined) return { x: (item.ax + item.bx!) / 2, y: (item.ay! + item.by!) / 2 };
  return item.x !== undefined ? { x: item.x, y: item.y! } : null;
}

/**
 * Move an element by a plan transform, in place. `quarterTurn` says the
 * transform turns things by 90°, so a column's width and depth swap. A door or
 * window is left alone: it lives in its wall.
 */
export function transformElement(
  p: Project,
  sel: NonNullable<Selection>,
  f: (q: Point) => Point,
  quarterTurn = false,
): void {
  if (sel.kind === 'opening') return;
  const item = (p[LISTS[sel.kind]] as { id: string }[]).find((x) => x.id === sel.id) as
    | { points?: Point[]; ax?: number; ay?: number; bx?: number; by?: number; x?: number; y?: number; width?: number; depth?: number; rotation?: number }
    | undefined;
  if (!item) return;
  if (item.points) item.points = item.points.map(f);
  else if (item.ax !== undefined) {
    const a = f({ x: item.ax, y: item.ay! });
    const b = f({ x: item.bx!, y: item.by! });
    Object.assign(item, { ax: a.x, ay: a.y, bx: b.x, by: b.y });
  } else if (item.x !== undefined) {
    Object.assign(item, f({ x: item.x, y: item.y! }));
    if (quarterTurn && sel.kind === 'column') Object.assign(item, { width: item.depth, depth: item.width });
    if (quarterTurn && sel.kind === 'component') item.rotation = ((item.rotation ?? 0) + 90) % 360;
  }
}

/** Copy an element, the copy moved by (dx, dy). A wall takes its doors and windows along. */
export function duplicateElement(p: Project, sel: NonNullable<Selection>, dx: number, dy: number): Selection {
  const list = p[LISTS[sel.kind]] as { id: string }[];
  const original = list.find((x) => x.id === sel.id);
  if (!original) return null;
  const copy = structuredClone(original);
  copy.id = newId(sel.kind);
  list.push(copy);
  const made = { kind: sel.kind, id: copy.id };
  if (sel.kind === 'opening') {
    // Along the same wall, clear of the original.
    const o = copy as unknown as Opening;
    const wall = p.walls.find((w) => w.id === o.wallId);
    if (wall) o.offset = clampOffset(wall, o.offset + o.width + 0.2, o.width);
    return made;
  }
  transformElement(p, made, (q) => ({ x: q.x + dx, y: q.y + dy }));
  if (sel.kind === 'wall') {
    for (const o of p.openings.filter((x) => x.wallId === sel.id)) {
      p.openings.push({ ...o, id: newId(o.kind), wallId: copy.id });
    }
  }
  if (sel.kind === 'room') (copy as unknown as Room).name += ' copy';
  if (sel.kind === 'grid') (copy as unknown as Grid).label += "'";
  return made;
}

/** An element of the project by selection, or undefined if it is gone. */
export function findElement(p: Project, sel: NonNullable<Selection>): { id: string } | undefined {
  return (p[LISTS[sel.kind]] as { id: string }[]).find((x) => x.id === sel.id);
}

/**
 * Cut a wall in two, `distance` metres from its start. Its doors and windows
 * stay with the half they are in. Returns the new second half, or null if the
 * cut is too near an end.
 */
export function splitWall(p: Project, wallId: string, distance: number): Wall | null {
  const wall = p.walls.find((w) => w.id === wallId);
  if (!wall) return null;
  const length = wallLength(wall);
  if (distance < 0.05 || distance > length - 0.05) return null;
  const t = distance / length;
  const mid = { x: wall.ax + (wall.bx - wall.ax) * t, y: wall.ay + (wall.by - wall.ay) * t };
  const second: Wall = { ...wall, id: newId('wall'), ax: mid.x, ay: mid.y };
  wall.bx = mid.x;
  wall.by = mid.y;
  p.walls.push(second);
  for (const o of p.openings) {
    if (o.wallId !== wallId) continue;
    if (o.offset > distance) {
      o.wallId = second.id;
      o.offset = clampOffset(second, o.offset - distance, o.width);
    } else o.offset = clampOffset(wall, o.offset, o.width);
  }
  return second;
}

/** Give an element a material, if its kind can take one. */
export function paint(p: Project, sel: NonNullable<Selection>, materialId: string): boolean {
  const paintable: SelectionKind[] = ['wall', 'slab', 'column', 'stair', 'ramp', 'railing', 'component'];
  const item = findElement(p, sel) as { materialId?: string } | undefined;
  if (!item || !paintable.includes(sel.kind)) return false;
  item.materialId = materialId;
  return true;
}

/** Keep an opening inside its wall. */
export function clampOffset(wall: Wall, offset: number, width: number): number {
  const length = wallLength(wall);
  if (width >= length) return length / 2;
  return Math.min(length - width / 2, Math.max(width / 2, offset));
}

/** Holds the project, the selection and the undo history. */
export class Store {
  project: Project;
  activeLevelId: string;
  /** The selected element: the one Properties shows. More may be selected with it, in `others`. */
  selection: Selection = null;
  others: NonNullable<Selection>[] = [];
  private undoStack: string[] = [];
  private redoStack: string[] = [];
  private listeners = new Set<() => void>();

  constructor() {
    this.project = Store.restore() ?? emptyProject();
    this.activeLevelId = this.project.levels[0].id;
  }

  private static restore(): Project | null {
    let saved: string | null = null;
    try {
      saved = localStorage.getItem(STORAGE_KEY);
      return saved ? parseProject(JSON.parse(saved)) : null;
    } catch {
      // Keep what could not be read: the next edit overwrites the autosave.
      try {
        if (saved) localStorage.setItem(`${STORAGE_KEY}.unreadable`, saved);
      } catch {
        // Nothing more can be done from here.
      }
      return null;
    }
  }

  subscribe(fn: () => void): void {
    this.listeners.add(fn);
  }

  private changed(persist: boolean): void {
    if (persist) {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(this.project));
      } catch {
        // Storage full or unavailable: the project is still in memory and can be saved to a file.
      }
    }
    for (const fn of this.listeners) fn();
  }

  /** Change the project as one undoable step. */
  edit(change: (p: Project) => void): void {
    this.undoStack.push(JSON.stringify(this.project));
    if (this.undoStack.length > 200) this.undoStack.shift();
    this.redoStack = [];
    change(this.project);
    this.changed(true);
  }

  /**
   * A change made in many small moves, such as a drag, as one undoable step:
   * beginChange once, applyChange for each move, endChange when it is over.
   */
  beginChange(): void {
    this.undoStack.push(JSON.stringify(this.project));
    if (this.undoStack.length > 200) this.undoStack.shift();
    this.redoStack = [];
  }
  applyChange(change: (p: Project) => void): void {
    change(this.project);
    this.changed(false);
  }
  endChange(): void {
    this.changed(true);
  }

  private swap(from: string[], to: string[]): void {
    const snapshot = from.pop();
    if (!snapshot) return;
    to.push(JSON.stringify(this.project));
    this.load(JSON.parse(snapshot), false);
  }
  undo(): void {
    this.swap(this.undoStack, this.redoStack);
  }
  redo(): void {
    this.swap(this.redoStack, this.undoStack);
  }
  get canUndo(): boolean {
    return this.undoStack.length > 0;
  }
  get canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  /** Replace the whole project. `fresh` clears the undo history (open, new). */
  load(project: Project, fresh = true): void {
    this.project = project;
    if (fresh) this.undoStack = this.redoStack = [];
    if (!project.levels.some((l) => l.id === this.activeLevelId)) {
      this.activeLevelId = project.levels[0].id;
    }
    this.others = this.others.filter((s) => findElement(project, s));
    if (this.selection && !findElement(project, this.selection)) {
      this.selection = this.others.shift() ?? null;
    }
    this.changed(true);
  }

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
    this.changed(false);
  }

  /** Select several elements at once; the first is the one Properties shows. */
  selectMany(list: NonNullable<Selection>[]): void {
    this.selection = list[0] ?? null;
    this.others = list.slice(1);
    this.changed(false);
  }

  /** Everything selected. */
  get allSelected(): NonNullable<Selection>[] {
    return this.selection ? [this.selection, ...this.others] : [];
  }

  isSelected(id: string): boolean {
    return this.selection?.id === id || this.others.some((s) => s.id === id);
  }

  setActiveLevel(id: string): void {
    this.activeLevelId = id;
    this.selection = null;
    this.others = [];
    this.changed(false);
  }

  get activeLevel(): Level {
    return this.project.levels.find((l) => l.id === this.activeLevelId) ?? this.project.levels[0];
  }

  get selectedWall(): Wall | null {
    const sel = this.selection;
    return sel?.kind === 'wall' ? (this.project.walls.find((w) => w.id === sel.id) ?? null) : null;
  }

  get selectedOpening(): Opening | null {
    const sel = this.selection;
    if (sel?.kind !== 'opening') return null;
    return this.project.openings.find((o) => o.id === sel.id) ?? null;
  }

  get selectedSlab(): Slab | null {
    const sel = this.selection;
    return sel?.kind === 'slab' ? (this.project.slabs.find((s) => s.id === sel.id) ?? null) : null;
  }

  /** The selected element, if it is of this kind. */
  selected<K extends SelectionKind>(kind: K): Project[(typeof LISTS)[K]][number] | null {
    const sel = this.selection;
    if (sel?.kind !== kind) return null;
    const list: { id: string }[] = this.project[LISTS[kind]];
    return (list.find((x) => x.id === sel.id) as Project[(typeof LISTS)[K]][number]) ?? null;
  }

  /** Copy what is selected, moved by (dx, dy), and select the copies. */
  duplicateSelection(dx = 0.5, dy = 0.5): void {
    const all = this.allSelected;
    if (!all.length) return;
    const made: NonNullable<Selection>[] = [];
    this.edit((p) => {
      for (const sel of all) {
        const copy = duplicateElement(p, sel, dx, dy);
        if (copy) made.push(copy);
      }
    });
    this.selectMany(made);
  }

  /** Make `count` copies of what is selected in a row, each (dx, dy) from the last. */
  arraySelection(count: number, dx: number, dy: number): void {
    const all = this.allSelected;
    if (!all.length) return;
    this.edit((p) => {
      for (const sel of all) for (let i = 1; i <= count; i++) duplicateElement(p, sel, dx * i, dy * i);
    });
  }

  /** Turn or flip what is selected about its middle (the middle of the group, for several). */
  transformSelection(how: 'rotate' | 'mirror-x' | 'mirror-y'): void {
    const all = this.allSelected;
    const anchors = all.map((sel) => elementAnchor(this.project, sel)).filter((q): q is Point => !!q);
    if (!anchors.length) return;
    const c = {
      x: anchors.reduce((sum, q) => sum + q.x, 0) / anchors.length,
      y: anchors.reduce((sum, q) => sum + q.y, 0) / anchors.length,
    };
    const f = {
      // A quarter turn clockwise as seen in plan.
      rotate: (q: Point) => ({ x: c.x - (q.y - c.y), y: c.y + (q.x - c.x) }),
      'mirror-x': (q: Point) => ({ x: 2 * c.x - q.x, y: q.y }),
      'mirror-y': (q: Point) => ({ x: q.x, y: 2 * c.y - q.y }),
    }[how];
    this.edit((p) => {
      for (const sel of all) transformElement(p, sel, f, how === 'rotate');
    });
  }

  /** Copy the selected lines (walls, railings and the like) `distance` metres to one side. */
  offsetSelection(distance: number): number {
    const made: NonNullable<Selection>[] = [];
    const all = this.allSelected;
    this.edit((p) => {
      for (const sel of all) {
        const line = findElement(p, sel) as { ax?: number; ay?: number; bx?: number; by?: number } | undefined;
        if (!line || line.ax === undefined) continue;
        const len = Math.hypot(line.bx! - line.ax, line.by! - line.ay!) || 1;
        // To the left of the line's direction, as drawn in plan.
        const copy = duplicateElement(p, sel, ((line.by! - line.ay!) / len) * distance, (-(line.bx! - line.ax) / len) * distance);
        if (copy) made.push(copy);
      }
    });
    if (made.length) this.selectMany(made);
    else this.undo();
    return made.length;
  }

  /** The family the Component tool places, and the types the Wall and Floor tools draw with. */
  family = FAMILIES[0].id;
  wallTypeId: string | undefined;
  floorTypeId: string | undefined;

  addComponent(x: number, y: number): void {
    const f = FAMILIES.find((x) => x.id === this.family) ?? FAMILIES[0];
    const levelId = this.activeLevelId;
    this.edit((p) =>
      p.components.push({ id: newId('component'), levelId, family: f.id, x, y, rotation: 0, width: f.width, depth: f.depth, height: f.height }),
    );
  }

  /** Give everything selected a material, where it can take one. Returns how many took it. */
  paintSelection(materialId: string): number {
    let painted = 0;
    const all = this.allSelected;
    this.edit((p) => {
      for (const sel of all) if (paint(p, sel, materialId)) painted++;
    });
    if (!painted) this.undo();
    return painted;
  }

  /** Turn a wall end for end, which swaps its exterior and interior sides. */
  flipWall(id: string): void {
    this.edit((p) => {
      const w = p.walls.find((x) => x.id === id);
      if (!w) return;
      const length = wallLength(w);
      Object.assign(w, { ax: w.bx, ay: w.by, bx: w.ax, by: w.ay });
      for (const o of p.openings) if (o.wallId === id) o.offset = length - o.offset;
    });
  }

  private clipboard: { kind: SelectionKind; item: { id: string }; openings: Opening[] }[] = [];
  private clipboardLevel = '';
  private pastes = 0;

  /** Copy what is selected to the clipboard. Doors, windows and tags go with their wall or element, not alone. */
  copySelection(): number {
    const p = this.project;
    this.clipboard = this.allSelected
      .filter((sel) => sel.kind !== 'opening' && sel.kind !== 'tag')
      .flatMap((sel) => {
        const item = findElement(p, sel);
        if (!item) return [];
        const openings = sel.kind === 'wall' ? p.openings.filter((o) => o.wallId === sel.id) : [];
        return [structuredClone({ kind: sel.kind, item, openings })];
      });
    this.clipboardLevel = this.activeLevelId;
    this.pastes = 0;
    return this.clipboard.length;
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
    if (!this.clipboard.length) return 0;
    const levelId = this.activeLevelId;
    const step = levelId === this.clipboardLevel ? 0.5 * ++this.pastes : 0;
    const made: NonNullable<Selection>[] = [];
    this.edit((p) => {
      for (const entry of structuredClone(this.clipboard)) {
        const item = entry.item as { id: string; levelId?: string };
        const oldId = item.id;
        item.id = newId(entry.kind);
        if (item.levelId !== undefined) item.levelId = levelId;
        (p[LISTS[entry.kind]] as { id: string }[]).push(item);
        const sel = { kind: entry.kind, id: item.id };
        transformElement(p, sel, (q) => ({ x: q.x + step, y: q.y + step }));
        for (const o of entry.openings) if (o.wallId === oldId) p.openings.push({ ...o, id: newId(o.kind), wallId: item.id });
        made.push(sel);
      }
    });
    this.selectMany(made);
    return made.length;
  }

  addRailing(ax: number, ay: number, bx: number, by: number): void {
    const levelId = this.activeLevelId;
    this.edit((p) => p.railings.push({ id: newId('railing'), levelId, ax, ay, bx, by, height: 1 }));
  }

  addRamp(ax: number, ay: number, bx: number, by: number): void {
    const levelId = this.activeLevelId;
    this.edit((p) => p.ramps.push({ id: newId('ramp'), levelId, ax, ay, bx, by, width: 1.2, rise: 0.45 }));
  }

  addDimension(ax: number, ay: number, bx: number, by: number): void {
    const levelId = this.activeLevelId;
    this.edit((p) => p.dimensions.push({ id: newId('dimension'), levelId, ax, ay, bx, by, offset: 0.6 }));
  }

  /** Add a text note and return its id. */
  addText(x: number, y: number): string {
    const id = newId('text');
    const levelId = this.activeLevelId;
    this.edit((p) => p.texts.push({ id, levelId, x, y, text: 'Text', size: 0.25 }));
    return id;
  }

  /** Tag an element with its name, the tag placed at (x, y). */
  addTag(target: NonNullable<Selection>, x: number, y: number): void {
    const levelId = this.activeLevelId;
    this.edit((p) => p.tags.push({ id: newId('tag'), levelId, target: { ...target }, x, y }));
  }

  addColumn(x: number, y: number): void {
    const level = this.activeLevel;
    this.edit((p) =>
      p.columns.push({ id: newId('column'), levelId: level.id, x, y, width: 0.3, depth: 0.3, height: level.height }),
    );
  }

  addStair(ax: number, ay: number, bx: number, by: number): void {
    const levelId = this.activeLevelId;
    this.edit((p) => p.stairs.push({ id: newId('stair'), levelId, ax, ay, bx, by, width: 1 }));
  }

  addRoom(points: Point[]): void {
    const levelId = this.activeLevelId;
    const name = `Room ${this.project.rooms.length + 1}`;
    this.edit((p) => p.rooms.push({ id: newId('room'), levelId, name, points }));
  }

  /** Add a grid line. Lines running up the plan are numbered; lines running across are lettered. */
  addGrid(ax: number, ay: number, bx: number, by: number): void {
    const numbered = Math.abs(bx - ax) < Math.abs(by - ay);
    const used = new Set(this.project.grids.map((g) => g.label));
    let label = '';
    for (let i = 0; !label || used.has(label); i++) {
      label = numbered ? String(i + 1) : String.fromCharCode(65 + (i % 26)) + (i >= 26 ? Math.floor(i / 26) : '');
    }
    this.edit((p) => p.grids.push({ id: newId('grid'), label, ax, ay, bx, by }));
  }

  /** Add a floor, roof or ceiling with this boundary on the active level. */
  addSlab(kind: SlabKind, points: Point[]): void {
    const levelId = this.activeLevelId;
    const height = kind === 'ceiling' ? Math.max(2, this.activeLevel.height - 0.3) : undefined;
    const floorType = kind === 'floor' ? assemblyType(this.project, 'floor', this.floorTypeId) : null;
    this.edit((p) =>
      p.slabs.push({
        id: newId(kind),
        levelId,
        kind,
        points,
        thickness: floorType ? typeThickness(floorType) : kind === 'roof' ? 0.2 : 0.02,
        pitch: 0,
        ...(floorType ? { type: floorType.id } : {}),
        ...(height === undefined ? {} : { height }),
      }),
    );
  }

  /** Place a door or window in a wall, centred `offset` metres from its start. */
  addOpening(wall: Wall, kind: OpeningKind, offset: number): void {
    const d = OPENING_DEFAULTS[kind];
    const height = Math.min(d.height, Math.max(0.1, wall.height - d.sill));
    this.edit((p) =>
      p.openings.push({
        id: newId(kind),
        wallId: wall.id,
        kind,
        offset: clampOffset(wall, offset, d.width),
        width: d.width,
        height,
        sill: d.sill,
      }),
    );
  }

  addWall(ax: number, ay: number, bx: number, by: number): void {
    const level = this.activeLevel;
    const type = assemblyType(this.project, 'wall', this.wallTypeId);
    this.edit((p) =>
      p.walls.push({
        id: newId('wall'),
        levelId: level.id,
        ax,
        ay,
        bx,
        by,
        thickness: typeThickness(type),
        height: level.height,
        type: type.id,
      }),
    );
  }

  /** Delete everything selected, as one undoable step. */
  deleteSelection(): void {
    const all = this.allSelected;
    if (!all.length) return;
    this.selection = null;
    this.others = [];
    this.edit((p) => {
      for (const sel of all) {
        const key = LISTS[sel.kind];
        (p[key] as { id: string }[]) = (p[key] as { id: string }[]).filter((x) => x.id !== sel.id);
        if (sel.kind === 'wall') p.openings = p.openings.filter((o) => o.wallId !== sel.id);
      }
      // A tag goes with the element it names.
      p.tags = p.tags.filter((t) => elementAnchor(p, t.target) !== null);
    });
  }

  addLevel(): void {
    const top = this.project.levels.reduce((a, b) => (b.elevation > a.elevation ? b : a));
    const level: Level = {
      id: newId('level'),
      name: `Floor ${this.project.levels.length}`,
      elevation: top.elevation + top.height,
      height: top.height,
    };
    this.edit((p) => p.levels.push(level));
    this.setActiveLevel(level.id);
  }
}
