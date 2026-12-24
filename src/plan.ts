/** The 2D plan view: draws the active level and handles the drawing and select tools. */

import { FAMILIES, Pattern } from './library';
import {
  centred,
  clampOffset,
  Component,
  elementMaterial,
  paint,
  Dimension,
  elementAnchor,
  elementLabel,
  findElement,
  Railing,
  Ramp,
  splitWall,
  transformElement,
  OPENING_DEFAULTS,
  OpeningKind,
  Point,
  Project,
  pointInPolygon,
  polygonArea,
  Selection,
  SlabKind,
  Stair,
  stairSteps,
  Store,
  Wall,
  wallLength,
} from './model';

/** Tools that draw from one point to another. */
type LineTool = 'wall' | 'stair' | 'grid' | 'dimension' | 'railing' | 'ramp';
/** Tools that act on walls already drawn. */
type WallTool = 'split' | 'trim' | 'align';
/** Tools that draw a closed boundary. */
type AreaTool = SlabKind | 'room';
export type Tool =
  | 'select' | LineTool | OpeningKind | AreaTool | WallTool
  | 'column' | 'text' | 'tag' | 'component' | 'paint';

const isLine = (tool: Tool): tool is LineTool =>
  tool === 'wall' || tool === 'stair' || tool === 'grid' || tool === 'dimension' || tool === 'railing' || tool === 'ramp';
const isWallTool = (tool: Tool): tool is WallTool => tool === 'split' || tool === 'trim' || tool === 'align';
/** Where each kind of two-point element is kept. */
const LINE_LISTS = {
  wall: 'walls',
  stair: 'stairs',
  grid: 'grids',
  dimension: 'dimensions',
  railing: 'railings',
  ramp: 'ramps',
} as const;
const isOpening = (tool: Tool): tool is OpeningKind => tool === 'door' || tool === 'window';
const isArea = (tool: Tool): tool is AreaTool =>
  tool === 'floor' || tool === 'roof' || tool === 'ceiling' || tool === 'room';

const GRID = 0.1; // metres
const SNAP_PX = 10;

/** A line's start or end, a boundary's corner by index, or the whole element. */
type Part = 'a' | 'b' | 'body' | number;
type Ends = { id: string; ax: number; ay: number; bx: number; by: number };

/** An element being dragged in the plan. */
interface Drag {
  sel: NonNullable<Selection>;
  part: Part;
  /** Where the pointer went down, in the plan and on screen. */
  from: Point;
  screen: Point;
  /** The project as it was when the drag began; every move is worked out from it. */
  base: Project;
  /** Ends of other walls that sat on a dragged wall end, and so follow it. */
  links: { wallId: string; end: 'a' | 'b'; follows: 'a' | 'b' }[];
  /** Several selected elements moving together, or null for one. */
  group: NonNullable<Selection>[] | null;
  moved: boolean;
}

const css = (name: string): string =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** The two ends of a dimension's own line: its points moved `offset` to one side. */
function dimensionLine(d: Dimension): [Point, Point] {
  const len = Math.hypot(d.bx - d.ax, d.by - d.ay) || 1;
  const nx = ((d.by - d.ay) / len) * d.offset;
  const ny = (-(d.bx - d.ax) / len) * d.offset;
  return [
    { x: d.ax + nx, y: d.ay + ny },
    { x: d.bx + nx, y: d.by + ny },
  ];
}

/** Distance from a point to a segment. */
function toSegment(p: Point, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax;
  const dy = by - ay;
  const t = Math.max(0, Math.min(1, ((p.x - ax) * dx + (p.y - ay) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(p.x - (ax + t * dx), p.y - (ay + t * dy));
}

export class PlanView {
  tool: Tool = 'select';
  private ctx: CanvasRenderingContext2D;
  private scale = 60; // pixels per metre
  private cx = 0;
  private cy = 0;
  /** First point of the line being drawn. */
  private start: Point | null = null;
  private cursor: Point = { x: 0, y: 0 };
  /** Length typed while drawing a line, in millimetres. */
  private typed = '';
  private pan: Point | null = null;
  /** Where a door or window would go under the cursor. */
  private ghost: { wall: Wall; offset: number } | null = null;
  /** Corners placed so far of the boundary being drawn. */
  private poly: Point[] = [];
  /** Edges of a reference model, four numbers a segment (x1, y1, x2, y2), or null. */
  private underlay: Float32Array | null = null;
  private drag: Drag | null = null;
  /** Set when a press landed on the selected area: a click without a drag picks the next area under it. */
  private cycle: Point | null = null;
  /** A selection box being dragged out over empty plan. */
  private marquee: { from: Point; to: Point } | null = null;
  /** The first wall picked by a two-pick tool (trim, align), and where it was clicked. */
  private first: { wallId: string; at: Point } | null = null;
  /** Set while drawing onto a sheet instead of the screen: its size in pixels. */
  private paper: { w: number; h: number } | null = null;
  /** How a floor, roof, ceiling or room boundary is sketched: corner by corner, or as a rectangle from two corners. */
  areaShape: 'line' | 'rect' = 'line';
  /** The material the Paint tool applies. */
  paintMaterial = '';
  private patterns = new Map<string, CanvasPattern | null>();
  /** Called with something the user should be told, such as why a tool did nothing. */
  onMessage: (text: string, isError?: boolean) => void = () => {};
  onToolChange: () => void = () => {};
  /** Called with the cursor's plan position in metres. */
  onCursor: (x: number, y: number) => void = () => {};
  /** Called when the plan is zoomed, with the zoom in percent (100 is 60 px to a metre). */
  onZoom: (percent: number) => void = () => {};
  /** Called when a text note has just been placed, so its words can be typed. */
  onTextPlaced: () => void = () => {};

  constructor(
    private canvas: HTMLCanvasElement,
    private store: Store,
  ) {
    this.ctx = canvas.getContext('2d')!;
    new ResizeObserver(() => this.draw()).observe(canvas);
    canvas.addEventListener('pointerdown', (e) => this.down(e));
    canvas.addEventListener('pointermove', (e) => this.move(e));
    canvas.addEventListener('pointerup', () => this.up());
    canvas.addEventListener('pointercancel', () => this.up());
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    canvas.addEventListener('wheel', (e) => this.wheel(e), { passive: false });
    store.subscribe(() => this.draw());
  }

  setTool(tool: Tool): void {
    this.tool = tool;
    this.cancel();
    this.canvas.style.cursor = tool === 'select' ? 'default' : 'crosshair';
    this.onToolChange();
  }

  /** Show (or with null, remove) a reference model's edges under the plan, and zoom to them. */
  setUnderlay(segments: Float32Array | null): void {
    this.underlay = segments;
    if (segments && segments.length) return this.fit();
    this.draw();
  }

  /** The plan extent of everything on the active level, or null when it is empty. */
  private bounds(): { minX: number; minY: number; maxX: number; maxY: number } | null {
    const { project, activeLevelId } = this.store;
    let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    const add = (x: number, y: number) => {
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    };
    for (const s of [...project.slabs, ...project.rooms]) {
      if (s.levelId === activeLevelId) for (const q of s.points) add(q.x, q.y);
    }
    for (const c of [...project.columns, ...project.components, ...project.texts, ...project.tags]) {
      if (c.levelId === activeLevelId) add(c.x, c.y);
    }
    const lines = [project.walls, project.stairs, project.railings, project.ramps, project.dimensions].flat();
    for (const l of lines) {
      if (l.levelId !== activeLevelId) continue;
      add(l.ax, l.ay);
      add(l.bx, l.by);
    }
    for (const g of project.grids) {
      add(g.ax, g.ay);
      add(g.bx, g.by);
    }
    const u = this.underlay;
    if (u) for (let i = 0; i < u.length; i += 2) add(u[i], u[i + 1]);
    return minX === Infinity ? null : { minX, minY, maxX, maxY };
  }

  /** Zoom to everything on the active level, or back to the origin when it is empty. */
  fit(): void {
    const b = this.bounds();
    if (!b) {
      this.cx = this.cy = 0;
      this.scale = 60;
    } else {
      this.cx = (b.minX + b.maxX) / 2;
      this.cy = (b.minY + b.maxY) / 2;
      const fit = Math.min(this.viewW / Math.max(b.maxX - b.minX, 1), this.viewH / Math.max(b.maxY - b.minY, 1));
      this.scale = Math.min(400, Math.max(8, fit * 0.8));
    }
    this.onZoom(Math.round((this.scale / 60) * 100));
    this.draw();
  }

  /**
   * Draw the active level for a sheet: `wPx` by `hPx` pixels at `pxPerMm`
   * pixels to a millimetre of paper, at the largest standard scale that fits.
   * Returns the picture and the scale, as in 1:100.
   */
  renderSheet(wPx: number, hPx: number, pxPerMm: number): { url: string; scale: number } {
    const sheet = document.createElement('canvas');
    sheet.width = wPx;
    sheet.height = hPx;
    const saved = { ctx: this.ctx, scale: this.scale, cx: this.cx, cy: this.cy };
    const b = this.bounds() ?? { minX: -1, minY: -1, maxX: 1, maxY: 1 };
    let scale = 1000;
    for (const candidate of [20, 50, 100, 200, 500, 1000]) {
      const pxPerMetre = (1000 / candidate) * pxPerMm;
      // Leave a margin for dimensions, tags and grid bubbles outside the walls.
      if ((b.maxX - b.minX + 2) * pxPerMetre <= wPx && (b.maxY - b.minY + 2) * pxPerMetre <= hPx) {
        scale = candidate;
        break;
      }
    }
    this.paper = { w: wPx, h: hPx };
    this.ctx = sheet.getContext('2d')!;
    this.scale = (1000 / scale) * pxPerMm;
    this.cx = (b.minX + b.maxX) / 2;
    this.cy = (b.minY + b.maxY) / 2;
    try {
      this.draw();
    } finally {
      this.paper = null;
      Object.assign(this, saved);
      this.draw();
    }
    return { url: sheet.toDataURL('image/png'), scale };
  }

  /** Stop whatever is being drawn. */
  cancel(): void {
    this.ghost = null;
    this.first = null;
    this.poly = [];
    this.start = null;
    this.typed = '';
    this.draw();
  }

  /** Keys while drawing. True if the key was used. */
  key(e: KeyboardEvent): boolean {
    if (isArea(this.tool) && this.poly.length) {
      if (e.key === 'Enter') this.closePoly();
      else if (e.key === 'Escape') this.cancel();
      else if (e.key === 'Backspace') this.poly.pop();
      else return false;
      this.draw();
      return true;
    }
    if (!isLine(this.tool) || !this.start) return false;
    if (/^[0-9]$/.test(e.key)) this.typed += e.key;
    else if (e.key === 'Backspace') this.typed = this.typed.slice(0, -1);
    else if (e.key === 'Enter' && this.typed) this.place(this.endPoint());
    else if (e.key === 'Escape') this.cancel();
    else return false;
    this.draw();
    return true;
  }

  // ---- coordinates ------------------------------------------------------

  private get viewW(): number {
    return this.paper?.w ?? this.canvas.clientWidth;
  }
  private get viewH(): number {
    return this.paper?.h ?? this.canvas.clientHeight;
  }

  private toScreen(x: number, y: number): [number, number] {
    return [
      (x - this.cx) * this.scale + this.viewW / 2,
      (y - this.cy) * this.scale + this.viewH / 2,
    ];
  }

  /** An event's position in the plan, in metres. */
  private world(e: MouseEvent): Point {
    const rect = this.canvas.getBoundingClientRect();
    return {
      x: (e.clientX - rect.left - this.viewW / 2) / this.scale + this.cx,
      y: (e.clientY - rect.top - this.viewH / 2) / this.scale + this.cy,
    };
  }

  /** The level's walls as they are drawn: each on the centre of its body, wherever its location line is. */
  private drawnWalls(): Wall[] {
    return this.levelWalls().map(centred);
  }

  private levelWalls(): Wall[] {
    return this.store.project.walls.filter((w) => w.levelId === this.store.activeLevelId);
  }

  private onLevel<T extends { levelId: string }>(list: T[]): T[] {
    return list.filter((x) => x.levelId === this.store.activeLevelId);
  }

  /** Snap to a wall end if one is near, else to the grid; lock to 45° steps from `from` unless `free`. */
  private snap(p: Point, free: boolean, from: Point | null = this.start, skip?: Set<string>): Point {
    const reach = SNAP_PX / this.scale;
    for (const w of this.levelWalls()) {
      if (skip?.has(w.id)) continue; // a wall being dragged must not snap to itself
      for (const [x, y] of [
        [w.ax, w.ay],
        [w.bx, w.by],
      ]) {
        if (Math.hypot(p.x - x, p.y - y) < reach) return { x, y };
      }
    }
    const round = (v: number) => Math.round(v / GRID) * GRID;
    if (from && !free) {
      const dx = p.x - from.x;
      const dy = p.y - from.y;
      const step = Math.PI / 4;
      const angle = Math.round(Math.atan2(dy, dx) / step) * step;
      const len = round(Math.hypot(dx, dy));
      return { x: from.x + Math.cos(angle) * len, y: from.y + Math.sin(angle) * len };
    }
    return { x: round(p.x), y: round(p.y) };
  }

  /** Where the line being drawn ends: the cursor, or the typed length along its direction. */
  private endPoint(): Point {
    const s = this.start!;
    if (!this.typed) return this.cursor;
    const dx = this.cursor.x - s.x;
    const dy = this.cursor.y - s.y;
    const d = Math.hypot(dx, dy) || 1;
    const len = Number(this.typed) / 1000;
    return { x: s.x + (dx / d) * len, y: s.y + (dy / d) * len };
  }

  /** Snap a boundary corner: to the first corner (to close), else as lines snap. */
  private polySnap(p: Point, free: boolean): Point {
    const first = this.poly[0];
    if (this.poly.length >= 3 && Math.hypot(p.x - first.x, p.y - first.y) < SNAP_PX / this.scale) {
      return first;
    }
    return this.snap(p, free, this.poly[this.poly.length - 1] ?? null);
  }

  // ---- input ------------------------------------------------------------

  /** Finish the line being drawn at `end`. Walls chain; stairs and grid lines do not. */
  private place(end: Point): void {
    const s = this.start!;
    const tool = this.tool;
    this.typed = '';
    if (Math.hypot(end.x - s.x, end.y - s.y) < 0.01) return;
    this.start = tool === 'wall' ? end : null;
    if (tool === 'railing') this.start = end; // railings chain too
    if (tool === 'wall') this.store.addWall(s.x, s.y, end.x, end.y);
    else if (tool === 'railing') this.store.addRailing(s.x, s.y, end.x, end.y);
    else if (tool === 'ramp') this.store.addRamp(s.x, s.y, end.x, end.y);
    else if (tool === 'stair') this.store.addStair(s.x, s.y, end.x, end.y);
    else if (tool === 'grid') this.store.addGrid(s.x, s.y, end.x, end.y);
    else if (tool === 'dimension') this.store.addDimension(s.x, s.y, end.x, end.y);
  }

  /** Finish the boundary being drawn. */
  private closePoly(): void {
    const points = this.poly;
    const tool = this.tool;
    this.poly = [];
    if (points.length < 3 || !isArea(tool)) return;
    if (tool === 'room') this.store.addRoom(points);
    else this.store.addSlab(tool, points);
  }

  private down(e: PointerEvent): void {
    this.canvas.focus();
    if (e.button === 1 || e.button === 2) {
      if (e.button === 2 && (this.start || this.poly.length)) return this.cancel();
      this.pan = { x: e.clientX, y: e.clientY };
      this.capture(e);
      return;
    }
    const tool = this.tool;
    const world = this.world(e);
    if (tool === 'select') {
      this.press(world, e);
    } else if (isLine(tool)) {
      const p = this.snap(world, e.altKey);
      this.cursor = p;
      if (!this.start) this.start = p;
      else this.place(this.endPoint());
    } else if (isOpening(tool)) {
      this.ghost = this.host(world, tool);
      if (this.ghost) this.store.addOpening(this.ghost.wall, tool, this.ghost.offset);
    } else if (tool === 'column') {
      const p = this.snap(world, true, null);
      this.store.addColumn(p.x, p.y);
    } else if (isWallTool(tool)) {
      this.wallTool(tool, world);
    } else if (tool === 'component') {
      const p = this.snap(world, true, null);
      this.store.addComponent(p.x, p.y);
    } else if (tool === 'paint') {
      const target = this.hit(world, false);
      let painted = false;
      if (target) this.store.edit((p) => (painted = paint(p, target, this.paintMaterial)));
      if (target && !painted) this.store.undo();
      if (!painted) this.onMessage('Click a wall, floor, roof, ceiling, column, stair, ramp, railing or component to paint it.', true);
    } else if (tool === 'text') {
      const id = this.store.addText(world.x, world.y);
      this.setTool('select');
      this.store.select({ kind: 'text', id });
      this.onTextPlaced();
    } else if (tool === 'tag') {
      // Tag what is under the pointer, the tag itself a little up and to the right of it.
      const target = this.hit(world, false);
      const taggable = target && target.kind !== 'tag' && target.kind !== 'text' && target.kind !== 'dimension';
      if (taggable) this.store.addTag(target, world.x + 28 / this.scale, world.y - 28 / this.scale);
    } else if (this.areaShape === 'rect') {
      // Two opposite corners make the boundary.
      const p = this.snap(world, true, null);
      this.cursor = p;
      const a = this.poly[0];
      if (!a) this.poly = [p];
      else if (Math.abs(p.x - a.x) > 0.01 && Math.abs(p.y - a.y) > 0.01) {
        this.poly = [a, { x: p.x, y: a.y }, p, { x: a.x, y: p.y }];
        this.closePoly();
      }
    } else {
      const p = this.polySnap(world, e.altKey);
      this.cursor = p;
      const first = this.poly[0];
      if (this.poly.length >= 3 && first.x === p.x && first.y === p.y) this.closePoly();
      else if (!this.poly.some((q) => q.x === p.x && q.y === p.y)) this.poly.push(p);
    }
    this.draw();
  }

  private move(e: PointerEvent): void {
    if (this.pan) {
      this.cx -= (e.clientX - this.pan.x) / this.scale;
      this.cy -= (e.clientY - this.pan.y) / this.scale;
      this.pan = { x: e.clientX, y: e.clientY };
      return this.draw();
    }
    const tool = this.tool;
    const world = this.world(e);
    if (this.marquee) {
      this.marquee.to = world;
      this.draw();
    }
    if (this.drag) this.dragTo(world, e);
    if (tool === 'select') return this.onCursor(world.x, world.y);
    if (isOpening(tool)) {
      this.ghost = this.host(world, tool);
      this.cursor = world;
    } else if (isLine(tool)) this.cursor = this.snap(world, e.altKey);
    else if (tool === 'column' || tool === 'component') this.cursor = this.snap(world, true, null);
    else if (isArea(tool) && this.areaShape === 'rect') this.cursor = this.snap(world, true, null);
    else if (tool === 'text' || tool === 'tag' || tool === 'paint' || isWallTool(tool)) this.cursor = world;
    else this.cursor = this.polySnap(world, e.altKey);
    this.onCursor(this.cursor.x, this.cursor.y);
    this.draw();
  }

  private wheel(e: WheelEvent): void {
    e.preventDefault();
    const before = this.world(e);
    this.scale = Math.min(400, Math.max(8, this.scale * Math.exp(-e.deltaY * 0.0015)));
    const after = this.world(e);
    this.cx += before.x - after.x;
    this.cy += before.y - after.y;
    this.onZoom(Math.round((this.scale / 60) * 100));
    this.draw();
  }

  // ---- dragging ---------------------------------------------------------

  /** Keep receiving this pointer's moves outside the canvas, where the browser allows it. */
  private capture(e: PointerEvent): void {
    try {
      this.canvas.setPointerCapture(e.pointerId);
    } catch {
      // The pointer is already gone; moves over the canvas still arrive.
    }
  }

  /** The points an element can be stretched by: a line's ends or a boundary's corners. */
  private handles(sel: Selection, project = this.store.project): { part: Part; at: Point }[] {
    if (!sel) return [];
    if (sel.kind === 'slab' || sel.kind === 'room') {
      const list: { id: string; points: Point[] }[] = sel.kind === 'slab' ? project.slabs : project.rooms;
      return (list.find((x) => x.id === sel.id)?.points ?? []).map((at, part) => ({ part, at }));
    }
    const line = this.line(sel, project);
    if (!line) return [];
    return [
      { part: 'a', at: { x: line.ax, y: line.ay } },
      { part: 'b', at: { x: line.bx, y: line.by } },
    ];
  }

  /** A wall, stair or grid line by selection. */
  private line(sel: NonNullable<Selection>, project: Project): Ends | null {
    const key = (LINE_LISTS as Record<string, (typeof LINE_LISTS)[keyof typeof LINE_LISTS] | undefined>)[sel.kind];
    return key ? ((project[key] as Ends[]).find((x) => x.id === sel.id) ?? null) : null;
  }

  /** A press with the select tool: pick what is under it and get ready to drag it. */
  private press(world: Point, e: PointerEvent): void {
    const reach = SNAP_PX / this.scale;
    if (e.shiftKey) {
      // Shift adds what is under the pointer to the selection, or takes it out.
      const picked = this.hit(world, false);
      if (picked) this.store.select(picked, true);
      return;
    }
    const current = this.store.selection;
    const several = this.store.others.length > 0;
    // A handle of what is already selected wins over whatever else is under the pointer.
    const handle = several
      ? undefined
      : this.handles(current).find((h) => Math.hypot(h.at.x - world.x, h.at.y - world.y) < reach);
    let sel = current;
    let part: Part = 'body';
    this.cycle = null;
    if (handle && current) part = handle.part;
    else {
      const area =
        current && (current.kind === 'slab' || current.kind === 'room')
          ? this.handles(current).map((h) => h.at)
          : null;
      const first = this.hit(world, false);
      if (area && pointInPolygon(world, area) && (!first || first.kind === 'slab' || first.kind === 'room')) {
        this.cycle = world; // stay on it for a drag; a plain click moves on to the next area
      } else {
        sel = first;
        // Pressing one of several selected elements keeps them all, to move together.
        if (!(first && several && this.store.isSelected(first.id))) this.store.select(sel);
      }
    }
    if (!sel) {
      this.marquee = { from: world, to: world };
      this.capture(e);
      return;
    }
    const group = this.store.others.length && part === 'body' ? this.store.allSelected : null;
    const base = structuredClone(this.store.project);
    const links: Drag['links'] = [];
    if (sel.kind === 'wall') {
      const wall = base.walls.find((w) => w.id === sel!.id);
      for (const follows of part === 'body' ? (['a', 'b'] as const) : wall && typeof part === 'string' ? [part as 'a' | 'b'] : []) {
        const px = wall![`${follows}x`];
        const py = wall![`${follows}y`];
        for (const other of base.walls) {
          if (other.id === wall!.id || other.levelId !== wall!.levelId) continue;
          for (const end of ['a', 'b'] as const) {
            if (Math.hypot(other[`${end}x`] - px, other[`${end}y`] - py) < 1e-6) {
              links.push({ wallId: other.id, end, follows });
            }
          }
        }
      }
    }
    this.drag = { sel, part, from: world, screen: { x: e.clientX, y: e.clientY }, base, links, group, moved: false };
    this.capture(e);
  }

  /** Move what is being dragged so that the pointer, at `world`, still holds it. */
  private dragTo(world: Point, e: PointerEvent): void {
    const drag = this.drag!;
    if (!drag.moved) {
      if (Math.hypot(e.clientX - drag.screen.x, e.clientY - drag.screen.y) < 4) return;
      drag.moved = true;
      this.store.beginChange();
    }
    const { sel, part, base } = drag;
    const step = (v: number) => (e.altKey ? v : Math.round(v / GRID) * GRID);
    const dx = step(world.x - drag.from.x);
    const dy = step(world.y - drag.from.y);
    const skip = new Set([sel.id, ...drag.links.map((l) => l.wallId)]);
    const corner = () => (e.altKey ? world : this.snap(world, true, null, skip));

    this.store.applyChange((p) => {
      if (drag.group) {
        // Each one back to where it began, then all moved by the same amount.
        for (const one of drag.group) {
          const item = findElement(p, one);
          const was = findElement(base, one);
          if (!item || !was) continue;
          Object.assign(item, structuredClone(was));
          transformElement(p, one, (q) => ({ x: q.x + dx, y: q.y + dy }));
        }
        return;
      }
      if (sel.kind === 'opening') {
        const o = p.openings.find((x) => x.id === sel.id);
        const wall = o && p.walls.find((w) => w.id === o.wallId);
        if (!o || !wall) return;
        const length = wallLength(wall) || 1;
        const along = ((world.x - wall.ax) * (wall.bx - wall.ax) + (world.y - wall.ay) * (wall.by - wall.ay)) / length;
        o.offset = clampOffset(wall, e.altKey ? along : Math.round(along / 0.05) * 0.05, o.width);
      } else if (sel.kind === 'column' || sel.kind === 'text' || sel.kind === 'tag' || sel.kind === 'component') {
        const find = (q: Project): (Point & { id: string }) | undefined =>
          (sel.kind === 'column' ? q.columns : sel.kind === 'component' ? q.components : sel.kind === 'text' ? q.texts : q.tags).find((x) => x.id === sel.id);
        const c = find(p);
        const was = find(base);
        // Annotations move freely; a column keeps to the grid.
        const free = sel.kind === 'text' || sel.kind === 'tag';
        if (c && was) {
          c.x = was.x + (free ? world.x - drag.from.x : dx);
          c.y = was.y + (free ? world.y - drag.from.y : dy);
        }
      } else if (sel.kind === 'slab' || sel.kind === 'room') {
        const find = (q: Project) => (sel.kind === 'slab' ? q.slabs : q.rooms).find((x) => x.id === sel.id);
        const item = find(p);
        const was = find(base);
        if (!item || !was) return;
        if (typeof part === 'number') item.points[part] = corner();
        else item.points = was.points.map((q) => ({ x: q.x + dx, y: q.y + dy }));
      } else {
        const item = this.line(sel, p);
        const was = this.line(sel, base);
        if (!item || !was) return;
        if (part === 'body') {
          item.ax = was.ax + dx;
          item.ay = was.ay + dy;
          item.bx = was.bx + dx;
          item.by = was.by + dy;
        } else if (part === 'a' || part === 'b') {
          const to = corner();
          const other = part === 'a' ? 'b' : 'a';
          if (Math.hypot(to.x - was[`${other}x`], to.y - was[`${other}y`]) < 0.05) return; // would collapse it
          item[`${part}x`] = to.x;
          item[`${part}y`] = to.y;
        }
        if (sel.kind !== 'wall') return;
        // Walls that met a dragged end keep meeting it, and doors and windows stay inside their walls.
        for (const link of drag.links) {
          const wall = p.walls.find((w) => w.id === link.wallId);
          const wasWall = base.walls.find((w) => w.id === link.wallId);
          if (!wall || !wasWall) continue;
          wall[`${link.end}x`] = wasWall[`${link.end}x`] + item[`${link.follows}x`] - was[`${link.follows}x`];
          wall[`${link.end}y`] = wasWall[`${link.end}y`] + item[`${link.follows}y`] - was[`${link.follows}y`];
        }
        for (const o of p.openings) {
          if (!skip.has(o.wallId)) continue;
          const wall = p.walls.find((w) => w.id === o.wallId);
          if (wall) o.offset = clampOffset(wall, o.offset, o.width);
        }
      }
    });
  }

  /** Every element that can be picked on the active level, grid lines included. */
  private everything(): NonNullable<Selection>[] {
    const p = this.store.project;
    const here = <T extends { id: string; levelId: string }>(kind: NonNullable<Selection>['kind'], list: T[]) =>
      this.onLevel(list).map((x) => ({ kind, id: x.id }));
    const walls = new Set(this.levelWalls().map((w) => w.id));
    return [
      ...here('wall', p.walls),
      ...p.openings.filter((o) => walls.has(o.wallId)).map((o) => ({ kind: 'opening' as const, id: o.id })),
      ...here('slab', p.slabs),
      ...here('column', p.columns),
      ...here('component', p.components),
      ...here('stair', p.stairs),
      ...here('room', p.rooms),
      ...here('railing', p.railings),
      ...here('ramp', p.ramps),
      ...here('dimension', p.dimensions),
      ...here('text', p.texts),
      ...here('tag', p.tags),
      ...p.grids.map((g) => ({ kind: 'grid' as const, id: g.id })),
    ];
  }

  // ---- wall tools: split, trim, align -----------------------------------

  /** The wall under a point, if any. */
  private wallAt(p: Point): Wall | null {
    let best: Wall | null = null;
    let bestDist = Infinity;
    for (const w of this.drawnWalls()) {
      const d = toSegment(p, w.ax, w.ay, w.bx, w.by);
      if (d < Math.max(w.thickness / 2, 8 / this.scale) && d < bestDist) {
        best = w;
        bestDist = d;
      }
    }
    return best;
  }

  private wallTool(tool: WallTool, world: Point): void {
    const wall = this.wallAt(world);
    if (!wall) return this.onMessage('Click on a wall.', true);
    const along = (w: Wall, q: Point) => {
      const len = wallLength(w) || 1;
      return ((q.x - w.ax) * (w.bx - w.ax) + (q.y - w.ay) * (w.by - w.ay)) / len;
    };
    if (tool === 'split') {
      const at = Math.round(along(wall, world) / 0.05) * 0.05;
      let made: Wall | null = null;
      this.store.edit((p) => (made = splitWall(p, wall.id, at)));
      if (!made) {
        this.store.undo();
        this.onMessage('That is too close to the end of the wall to split it.', true);
      } else this.onMessage('Wall split in two.');
      return;
    }
    if (!this.first) {
      this.first = { wallId: wall.id, at: world };
      return this.onMessage(tool === 'trim' ? 'Now click the wall it should meet.' : 'Now click the wall to bring into line with it.');
    }
    const firstWall = this.levelWalls().find((w) => w.id === this.first!.wallId);
    const firstAt = this.first.at;
    this.first = null;
    if (!firstWall || firstWall.id === wall.id) return;
    const dir = (w: Wall) => {
      const len = wallLength(w) || 1;
      return { x: (w.bx - w.ax) / len, y: (w.by - w.ay) / len };
    };
    const u = dir(firstWall);
    const v = dir(wall);
    const cross = u.x * v.y - u.y * v.x;
    if (tool === 'align') {
      if (Math.abs(cross) > 0.02) return this.onMessage('Align needs two parallel walls.', true);
      // How far the second wall sits to the side of the first wall's line.
      const side = -(wall.ax - firstWall.ax) * u.y + (wall.ay - firstWall.ay) * u.x;
      this.store.edit((p) => transformElement(p, { kind: 'wall', id: wall.id }, (q) => ({ x: q.x + u.y * side, y: q.y - u.x * side })));
      return this.onMessage('Wall aligned.');
    }
    if (Math.abs(cross) < 0.02) return this.onMessage('Parallel walls never meet, so they cannot be trimmed to a corner.', true);
    // Where the two walls' lines cross.
    const t = ((wall.ax - firstWall.ax) * v.y - (wall.ay - firstWall.ay) * v.x) / cross;
    const corner = { x: firstWall.ax + u.x * t, y: firstWall.ay + u.y * t };
    this.store.edit((p) => {
      for (const [id, clicked] of [[firstWall.id, firstAt], [wall.id, world]] as const) {
        const w = p.walls.find((x) => x.id === id);
        if (!w) continue;
        const cornerAt = along(w, corner);
        // The side that was clicked stays; the other end goes to the corner.
        if (cornerAt > along(w, clicked)) {
          w.bx = corner.x;
          w.by = corner.y;
        } else {
          w.ax = corner.x;
          w.ay = corner.y;
          for (const o of p.openings) if (o.wallId === id) o.offset -= cornerAt;
        }
        for (const o of p.openings) if (o.wallId === id) o.offset = clampOffset(w, o.offset, o.width);
      }
    });
    this.onMessage('Walls trimmed to a corner.');
  }

  private up(): void {
    this.pan = null;
    const drag = this.drag;
    this.drag = null;
    const box = this.marquee;
    this.marquee = null;
    if (box) {
      // Everything whose middle is inside the box, if it was dragged out to any size.
      const minX = Math.min(box.from.x, box.to.x), maxX = Math.max(box.from.x, box.to.x);
      const minY = Math.min(box.from.y, box.to.y), maxY = Math.max(box.from.y, box.to.y);
      if ((maxX - minX) * this.scale > 4 || (maxY - minY) * this.scale > 4) {
        const inside = this.everything().filter((sel) => {
          const at = elementAnchor(this.store.project, sel);
          return at && at.x >= minX && at.x <= maxX && at.y >= minY && at.y <= maxY;
        });
        this.store.selectMany(inside);
        if (inside.length > 1) this.onMessage(`${inside.length} elements selected. Drag one to move them all.`);
      }
      this.draw();
    }
    if (drag?.moved) this.store.endChange();
    else if (this.cycle) this.store.select(this.hit(this.cycle));
    this.cycle = null;
  }

  /** The wall a door or window dropped at `p` would sit in, and where along it. */
  private host(p: Point, kind: OpeningKind): { wall: Wall; offset: number } | null {
    let best: { wall: Wall; offset: number } | null = null;
    let bestDist = Math.max(0.4, 24 / this.scale);
    for (const wall of this.drawnWalls()) {
      const length = wallLength(wall);
      if (length < 0.05) continue;
      const ux = (wall.bx - wall.ax) / length;
      const uy = (wall.by - wall.ay) / length;
      const t = Math.max(0, Math.min(length, (p.x - wall.ax) * ux + (p.y - wall.ay) * uy));
      const dist = Math.hypot(p.x - (wall.ax + ux * t), p.y - (wall.ay + uy * t));
      if (dist < bestDist) {
        bestDist = dist;
        const snapped = Math.round(t / 0.05) * 0.05;
        best = { wall, offset: clampOffset(wall, snapped, OPENING_DEFAULTS[kind].width) };
      }
    }
    return best;
  }

  /** What a click at `p` selects: small things first, then lines, then areas. */
  private hit(p: Point, cycle = true): Selection {
    const { project } = this.store;
    const near = 6 / this.scale;
    const walls = new Map(this.drawnWalls().map((w) => [w.id, w]));

    // Annotations sit on top of the model, so they are picked first.
    for (const tag of this.onLevel(project.tags)) {
      const label = elementLabel(project, tag.target);
      if (!label) continue;
      const { w, h } = this.tagSize(label);
      if (Math.abs(p.x - tag.x) <= w / 2 / this.scale && Math.abs(p.y - tag.y) <= h / 2 / this.scale) {
        return { kind: 'tag', id: tag.id };
      }
    }
    for (const t of this.onLevel(project.texts)) {
      const width = Math.max(t.text.length * t.size * 0.6, t.size);
      if (p.x >= t.x - near && p.x <= t.x + width + near && p.y <= t.y + near && p.y >= t.y - t.size - near) {
        return { kind: 'text', id: t.id };
      }
    }
    for (const d of this.onLevel(project.dimensions)) {
      const [a, b] = dimensionLine(d);
      if (toSegment(p, a.x, a.y, b.x, b.y) <= near * 1.5) return { kind: 'dimension', id: d.id };
    }

    for (const o of project.openings) {
      const wall = walls.get(o.wallId);
      if (!wall) continue;
      const length = wallLength(wall) || 1;
      const ux = (wall.bx - wall.ax) / length;
      const uy = (wall.by - wall.ay) / length;
      const along = (p.x - wall.ax) * ux + (p.y - wall.ay) * uy;
      const across = Math.abs(-(p.x - wall.ax) * uy + (p.y - wall.ay) * ux);
      if (Math.abs(along - o.offset) <= o.width / 2 && across <= Math.max(wall.thickness / 2, near)) {
        return { kind: 'opening', id: o.id };
      }
    }
    for (const c of this.onLevel(project.components)) {
      // The point in the component's own frame, undoing its rotation.
      const turn = (-c.rotation * Math.PI) / 180;
      const lx = (p.x - c.x) * Math.cos(turn) - (p.y - c.y) * Math.sin(turn);
      const ly = (p.x - c.x) * Math.sin(turn) + (p.y - c.y) * Math.cos(turn);
      if (Math.abs(lx) <= Math.max(c.width / 2, near) && Math.abs(ly) <= Math.max(c.depth / 2, near)) {
        return { kind: 'component', id: c.id };
      }
    }
    for (const c of this.onLevel(project.columns)) {
      if (Math.abs(p.x - c.x) <= Math.max(c.width / 2, near) && Math.abs(p.y - c.y) <= Math.max(c.depth / 2, near)) {
        return { kind: 'column', id: c.id };
      }
    }
    let best: Selection = null;
    let bestDist = Infinity;
    for (const w of walls.values()) {
      const d = toSegment(p, w.ax, w.ay, w.bx, w.by);
      if (d < Math.max(w.thickness / 2, near) && d < bestDist) {
        best = { kind: 'wall', id: w.id };
        bestDist = d;
      }
    }
    if (best) return best;
    for (const t of this.onLevel(project.stairs)) {
      if (toSegment(p, t.ax, t.ay, t.bx, t.by) <= Math.max(t.width / 2, near)) return { kind: 'stair', id: t.id };
    }
    for (const r of this.onLevel(project.railings)) {
      if (toSegment(p, r.ax, r.ay, r.bx, r.by) <= near) return { kind: 'railing', id: r.id };
    }
    for (const r of this.onLevel(project.ramps)) {
      if (toSegment(p, r.ax, r.ay, r.bx, r.by) <= Math.max(r.width / 2, near)) return { kind: 'ramp', id: r.id };
    }
    for (const g of project.grids) {
      if (toSegment(p, g.ax, g.ay, g.bx, g.by) <= near) return { kind: 'grid', id: g.id };
    }
    // Areas overlap (a room over a floor under a ceiling): each click picks the next one.
    const under: NonNullable<Selection>[] = [
      ...this.onLevel(project.rooms)
        .filter((r) => pointInPolygon(p, r.points))
        .map((r) => ({ kind: 'room' as const, id: r.id })),
      ...this.onLevel(project.slabs)
        .filter((s) => pointInPolygon(p, s.points))
        .map((s) => ({ kind: 'slab' as const, id: s.id })),
    ];
    const current = cycle ? under.findIndex((s) => s.id === this.store.selection?.id) : -1;
    return under[(current + 1) % under.length] ?? null;
  }

  // ---- drawing ----------------------------------------------------------

  draw(): void {
    const ctx = this.ctx;
    const w = this.viewW;
    const h = this.viewH;
    if (!this.paper) {
      const canvas = this.canvas;
      const dpr = window.devicePixelRatio || 1;
      if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
        canvas.width = Math.round(w * dpr);
        canvas.height = Math.round(h * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    }
    ctx.fillStyle = css('--plan-bg');
    ctx.fillRect(0, 0, w, h);
    if (!this.paper) this.grid(w, h); // paper has no background grid

    if (this.underlay) {
      const u = this.underlay;
      ctx.beginPath();
      for (let i = 0; i < u.length; i += 4) {
        const [x1, y1] = this.toScreen(u[i], u[i + 1]);
        const [x2, y2] = this.toScreen(u[i + 2], u[i + 3]);
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
      }
      ctx.strokeStyle = css('--reference');
      ctx.lineWidth = 1;
      ctx.stroke();
    }

    const { project } = this.store;
    const level = this.store.activeLevel;
    // Nothing is shown as selected on a sheet.
    const selected = new Set(this.paper ? [] : this.store.allSelected.map((x) => x.id));
    if (this.first) selected.add(this.first.wallId);
    const slabs = this.onLevel(project.slabs);
    const rooms = this.onLevel(project.rooms);
    for (const s of slabs) if (s.kind === 'floor') this.area(s.points, 'floor', selected.has(s.id), true);
    for (const r of rooms) this.area(r.points, 'room', selected.has(r.id), true);

    const below = project.levels
      .filter((l) => l.elevation < level.elevation)
      .sort((a, b) => b.elevation - a.elevation)[0];
    if (below) {
      for (const wall of project.walls) {
        if (wall.levelId === below.id) this.wall(centred(wall), css('--wall-below'), false);
      }
    }
    const walls = new Map(this.drawnWalls().map((x) => [x.id, x]));
    for (const wall of walls.values()) {
      this.wall(wall, css(selected.has(wall.id) ? '--accent' : '--wall'), true);
    }
    for (const o of project.openings) {
      const wall = walls.get(o.wallId);
      if (wall) this.opening(wall, o.kind, o.offset, o.width, selected.has(o.id), false);
    }
    for (const t of this.onLevel(project.stairs)) this.stair(t, level.height, selected.has(t.id));
    for (const r of this.onLevel(project.ramps)) this.ramp(r, selected.has(r.id));
    for (const r of this.onLevel(project.railings)) this.railing(r, selected.has(r.id));
    for (const c of this.onLevel(project.components)) this.component(c, selected.has(c.id));
    for (const c of this.onLevel(project.columns)) this.column(c.x, c.y, c.width, c.depth, selected.has(c.id));
    for (const s of slabs) if (s.kind !== 'floor') this.area(s.points, s.kind, selected.has(s.id), true);
    for (const r of rooms) this.roomLabel(r.name, r.points);
    for (const g of project.grids) this.gridLine(g.ax, g.ay, g.bx, g.by, g.label, selected.has(g.id));
    for (const d of this.onLevel(project.dimensions)) this.dimension(d, selected.has(d.id));
    for (const t of this.onLevel(project.texts)) {
      ctx.font = `${Math.max(6, t.size * this.scale)}px system-ui, sans-serif`;
      ctx.fillStyle = css(selected.has(t.id) ? '--accent' : '--annotation');
      ctx.fillText(t.text, ...this.toScreen(t.x, t.y));
    }
    for (const tag of this.onLevel(project.tags)) {
      const label = elementLabel(project, tag.target);
      const anchor = elementAnchor(project, tag.target);
      if (label && anchor) this.tag(label, tag.x, tag.y, anchor, selected.has(tag.id));
    }

    if (this.paper) return;
    if (this.marquee) {
      const [x1, y1] = this.toScreen(this.marquee.from.x, this.marquee.from.y);
      const [x2, y2] = this.toScreen(this.marquee.to.x, this.marquee.to.y);
      ctx.fillStyle = css('--accent');
      ctx.globalAlpha = 0.08;
      ctx.fillRect(x1, y1, x2 - x1, y2 - y1);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = css('--accent');
      ctx.lineWidth = 1;
      ctx.setLineDash([5, 3]);
      ctx.strokeRect(x1, y1, x2 - x1, y2 - y1);
      ctx.setLineDash([]);
    }
    if (this.tool === 'select' && !this.store.others.length) {
      // Handles: drag one to stretch a line or move a boundary's corner.
      ctx.fillStyle = css('--plan-bg');
      ctx.strokeStyle = css('--accent');
      ctx.lineWidth = 1.5;
      for (const { at } of this.handles(this.store.selection)) {
        const [x, y] = this.toScreen(at.x, at.y);
        ctx.fillRect(x - 4, y - 4, 8, 8);
        ctx.strokeRect(x - 4, y - 4, 8, 8);
      }
    }
    this.preview();
  }

  private grid(w: number, h: number): void {
    const { ctx } = this;
    const step = this.scale >= 40 ? 0.5 : this.scale >= 15 ? 1 : 5;
    const left = -w / 2 / this.scale + this.cx;
    const top = -h / 2 / this.scale + this.cy;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let x = Math.floor(left / step) * step; ; x += step) {
      const [sx] = this.toScreen(x, 0);
      if (sx > w) break;
      ctx.moveTo(Math.round(sx) + 0.5, 0);
      ctx.lineTo(Math.round(sx) + 0.5, h);
    }
    for (let y = Math.floor(top / step) * step; ; y += step) {
      const [, sy] = this.toScreen(0, y);
      if (sy > h) break;
      ctx.moveTo(0, Math.round(sy) + 0.5);
      ctx.lineTo(w, Math.round(sy) + 0.5);
    }
    ctx.strokeStyle = css('--grid');
    ctx.stroke();
  }

  /** A cut pattern as a canvas fill, in a colour. Null for patterns drawn solid or empty. */
  private pattern(kind: Pattern, colour: string): CanvasPattern | null {
    const key = `${kind}:${colour}`;
    if (this.patterns.has(key)) return this.patterns.get(key)!;
    let made: CanvasPattern | null = null;
    if (kind !== 'solid' && kind !== 'none') {
      const tile = document.createElement('canvas');
      tile.width = tile.height = 8;
      const t = tile.getContext('2d')!;
      t.strokeStyle = t.fillStyle = colour;
      t.lineWidth = 1;
      t.beginPath();
      if (kind === 'diagonal' || kind === 'crosshatch') {
        // Drawn past the tile's edges so the lines join from tile to tile.
        t.moveTo(-2, 10);
        t.lineTo(10, -2);
        t.moveTo(-2, 2);
        t.lineTo(2, -2);
        t.moveTo(6, 10);
        t.lineTo(10, 6);
      }
      if (kind === 'crosshatch') {
        t.moveTo(-2, -2);
        t.lineTo(10, 10);
        t.moveTo(6, -2);
        t.lineTo(10, 2);
        t.moveTo(-2, 6);
        t.lineTo(2, 10);
      }
      if (kind === 'horizontal') {
        t.moveTo(0, 4.5);
        t.lineTo(8, 4.5);
      }
      if (kind === 'vertical') {
        t.moveTo(4.5, 0);
        t.lineTo(4.5, 8);
      }
      t.stroke();
      if (kind === 'dots') {
        t.fillRect(1, 1, 1.5, 1.5);
        t.fillRect(5, 5, 1.5, 1.5);
      }
      made = this.ctx.createPattern(tile, 'repeat');
    }
    this.patterns.set(key, made);
    return made;
  }

  /** A wall in plan. With `hatched`, a wall wide enough on screen shows its material's cut pattern. */
  private wall(wall: Wall, colour: string, hatched: boolean): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(wall.ax, wall.ay);
    const [bx, by] = this.toScreen(wall.bx, wall.by);
    const width = Math.max(2, wall.thickness * this.scale);
    const cut = hatched ? (elementMaterial(this.store.project, 'wall', wall)?.cutPattern ?? 'solid') : 'solid';
    const stroke = (style: string | CanvasPattern, w: number) => {
      ctx.strokeStyle = style;
      ctx.lineWidth = w;
      ctx.lineCap = 'square';
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(bx, by);
      ctx.stroke();
    };
    stroke(colour, width);
    if (cut === 'solid' || width < 7) return;
    // An outline, cleared inside, then the pattern over the clearing.
    stroke(css('--plan-bg'), width - 2.5);
    const fill = this.pattern(cut, colour);
    if (fill) stroke(fill, width - 2.5);
  }

  /** A filled floor or room, or the dashed outline of a roof or ceiling. */
  private area(points: Point[], kind: AreaTool, lit: boolean, closed: boolean): void {
    const { ctx } = this;
    ctx.beginPath();
    points.forEach((p, i) => {
      const [x, y] = this.toScreen(p.x, p.y);
      if (i) ctx.lineTo(x, y);
      else ctx.moveTo(x, y);
    });
    if (closed) ctx.closePath();
    const filled = kind === 'floor' || kind === 'room';
    ctx.fillStyle = css(`--${kind}`);
    ctx.globalAlpha = lit ? 0.5 : 0.28;
    if (filled || lit) ctx.fill();
    ctx.globalAlpha = 1;
    ctx.strokeStyle = css(lit ? '--accent' : `--${kind}`);
    ctx.lineWidth = lit ? 2 : 1.25;
    ctx.setLineDash(kind === 'roof' ? [8, 5] : kind === 'ceiling' ? [2, 4] : []);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  /** A room's name and area at the middle of its boundary. */
  private roomLabel(name: string, points: Point[]): void {
    const { ctx } = this;
    const cx = points.reduce((sum, p) => sum + p.x, 0) / points.length;
    const cy = points.reduce((sum, p) => sum + p.y, 0) / points.length;
    const [x, y] = this.toScreen(cx, cy);
    ctx.textAlign = 'center';
    ctx.fillStyle = css('--text');
    ctx.font = '600 12px system-ui, sans-serif';
    ctx.fillText(name, x, y - 2);
    ctx.font = '11px system-ui, sans-serif';
    ctx.fillText(`${polygonArea(points).toFixed(1)} m²`, x, y + 12);
    ctx.textAlign = 'left';
  }

  private column(x: number, y: number, width: number, depth: number, lit: boolean): void {
    const { ctx } = this;
    const [sx, sy] = this.toScreen(x, y);
    const w = Math.max(4, width * this.scale);
    const d = Math.max(4, depth * this.scale);
    ctx.fillStyle = css(lit ? '--accent' : '--wall');
    ctx.fillRect(sx - w / 2, sy - d / 2, w, d);
  }

  /** A component: its outline in plan, its back edge drawn heavy to show which way it faces. */
  private component(c: Component, lit: boolean): void {
    const { ctx } = this;
    const [x, y] = this.toScreen(c.x, c.y);
    const w = c.width * this.scale;
    const d = c.depth * this.scale;
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate((c.rotation * Math.PI) / 180);
    ctx.fillStyle = css('--component');
    ctx.fillRect(-w / 2, -d / 2, w, d);
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineWidth = lit ? 1.75 : 1;
    ctx.strokeRect(-w / 2, -d / 2, w, d);
    ctx.lineWidth = 3;
    ctx.lineCap = 'butt';
    ctx.beginPath();
    ctx.moveTo(-w / 2, -d / 2 + 1.5);
    ctx.lineTo(w / 2, -d / 2 + 1.5);
    ctx.stroke();
    if (w > 46 && c.id) {
      ctx.fillStyle = css(lit ? '--accent' : '--muted');
      ctx.font = '10px system-ui, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(FAMILIES.find((f) => f.id === c.family)?.name.split(',')[0] ?? '', 0, 4);
      ctx.textAlign = 'left';
    }
    ctx.restore();
  }

  /** A stair: its outline, a line per tread, and an arrow pointing up the flight. */
  private stair(stair: Stair, rise: number, lit: boolean): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(stair.ax, stair.ay);
    const [bx, by] = this.toScreen(stair.bx, stair.by);
    const length = Math.hypot(bx - ax, by - ay);
    const half = (stair.width * this.scale) / 2;
    const { count } = stairSteps(stair, rise);
    ctx.save();
    ctx.translate(ax, ay);
    ctx.rotate(Math.atan2(by - ay, bx - ax));
    ctx.fillStyle = css('--plan-bg');
    ctx.fillRect(0, -half, length, half * 2);
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineWidth = lit ? 1.75 : 1;
    ctx.lineCap = 'butt';
    ctx.beginPath();
    ctx.rect(0, -half, length, half * 2);
    for (let i = 1; i < count; i++) {
      const x = (length * i) / count;
      ctx.moveTo(x, -half);
      ctx.lineTo(x, half);
    }
    // Arrow up the flight.
    ctx.moveTo(4, 0);
    ctx.lineTo(length - 4, 0);
    ctx.moveTo(length - 12, -5);
    ctx.lineTo(length - 4, 0);
    ctx.lineTo(length - 12, 5);
    ctx.stroke();
    ctx.restore();
  }

  /** A railing: two thin lines close together. */
  private railing(r: Railing, lit: boolean): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(r.ax, r.ay);
    const [bx, by] = this.toScreen(r.bx, r.by);
    const len = Math.hypot(bx - ax, by - ay) || 1;
    const nx = (-(by - ay) / len) * 2;
    const ny = ((bx - ax) / len) * 2;
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineWidth = lit ? 1.5 : 1;
    ctx.lineCap = 'butt';
    ctx.beginPath();
    ctx.moveTo(ax + nx, ay + ny);
    ctx.lineTo(bx + nx, by + ny);
    ctx.moveTo(ax - nx, ay - ny);
    ctx.lineTo(bx - nx, by - ny);
    ctx.stroke();
  }

  /** A ramp: its outline with an arrow pointing up the slope. */
  private ramp(r: Ramp, lit: boolean): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(r.ax, r.ay);
    const [bx, by] = this.toScreen(r.bx, r.by);
    const length = Math.hypot(bx - ax, by - ay);
    const half = (r.width * this.scale) / 2;
    ctx.save();
    ctx.translate(ax, ay);
    ctx.rotate(Math.atan2(by - ay, bx - ax));
    ctx.fillStyle = css('--plan-bg');
    ctx.fillRect(0, -half, length, half * 2);
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineWidth = lit ? 1.75 : 1;
    ctx.lineCap = 'butt';
    ctx.beginPath();
    ctx.rect(0, -half, length, half * 2);
    ctx.moveTo(6, 0);
    ctx.lineTo(length - 6, 0);
    ctx.moveTo(length - 16, -6);
    ctx.lineTo(length - 6, 0);
    ctx.lineTo(length - 16, 6);
    ctx.stroke();
    ctx.fillStyle = css(lit ? '--accent' : '--wall');
    ctx.font = '10px system-ui, sans-serif';
    ctx.fillText('UP', 8, -4);
    ctx.restore();
  }

  /** A grid line: dash-dot, with its label in a bubble at the end. */
  private gridLine(ax: number, ay: number, bx: number, by: number, label: string, lit: boolean): void {
    const { ctx } = this;
    const [x1, y1] = this.toScreen(ax, ay);
    const [x2, y2] = this.toScreen(bx, by);
    const colour = css(lit ? '--accent' : '--gridline');
    ctx.strokeStyle = colour;
    ctx.lineWidth = lit ? 1.75 : 1;
    ctx.lineCap = 'butt';
    ctx.setLineDash([14, 4, 2, 4]);
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
    ctx.setLineDash([]);
    const d = Math.hypot(x2 - x1, y2 - y1) || 1;
    const r = 10;
    const bubbleX = x2 + ((x2 - x1) / d) * r;
    const bubbleY = y2 + ((y2 - y1) / d) * r;
    ctx.fillStyle = css('--plan-bg');
    ctx.beginPath();
    ctx.arc(bubbleX, bubbleY, r, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = colour;
    ctx.font = '600 11px system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(label, bubbleX, bubbleY + 0.5);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'alphabetic';
  }

  /** A dimension: witness lines out from the two points, a ticked line between them, the length above it. */
  private dimension(d: Dimension, lit: boolean): void {
    const { ctx } = this;
    const [p, q] = dimensionLine(d);
    const [ax, ay] = this.toScreen(d.ax, d.ay);
    const [bx, by] = this.toScreen(d.bx, d.by);
    const [px, py] = this.toScreen(p.x, p.y);
    const [qx, qy] = this.toScreen(q.x, q.y);
    const colour = css(lit ? '--accent' : '--annotation');
    ctx.strokeStyle = colour;
    ctx.fillStyle = colour;
    ctx.lineWidth = lit ? 1.5 : 1;
    ctx.lineCap = 'butt';
    const len = Math.hypot(qx - px, qy - py) || 1;
    const ux = (qx - px) / len;
    const uy = (qy - py) / len;
    ctx.beginPath();
    // Witness lines, running a little past the dimension line.
    for (const [fx, fy, tx, ty] of [[ax, ay, px, py], [bx, by, qx, qy]]) {
      const w = Math.hypot(tx - fx, ty - fy) || 1;
      ctx.moveTo(fx + ((tx - fx) / w) * 4, fy + ((ty - fy) / w) * 4);
      ctx.lineTo(tx + ((tx - fx) / w) * 5, ty + ((ty - fy) / w) * 5);
    }
    ctx.moveTo(px - ux * 5, py - uy * 5);
    ctx.lineTo(qx + ux * 5, qy + uy * 5);
    // Ticks: a short slash across each end.
    for (const [x, y] of [[px, py], [qx, qy]]) {
      ctx.moveTo(x - (ux - uy) * 4, y - (uy + ux) * 4);
      ctx.lineTo(x + (ux - uy) * 4, y + (uy + ux) * 4);
    }
    ctx.stroke();
    // The length, along the line and the right way up.
    let angle = Math.atan2(qy - py, qx - px);
    if (angle > Math.PI / 2 || angle <= -Math.PI / 2) angle += Math.PI;
    ctx.save();
    ctx.translate((px + qx) / 2, (py + qy) / 2);
    ctx.rotate(angle);
    ctx.font = '11px system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText(String(Math.round(Math.hypot(d.bx - d.ax, d.by - d.ay) * 1000)), 0, -4);
    ctx.restore();
    ctx.textAlign = 'left';
  }

  /** A tag's box on screen, in pixels. */
  private tagSize(label: string): { w: number; h: number } {
    this.ctx.font = '11px system-ui, sans-serif';
    return { w: this.ctx.measureText(label).width + 12, h: 18 };
  }

  /** A tag: a boxed name with a leader to the element it names. */
  private tag(label: string, x: number, y: number, anchor: Point, lit: boolean): void {
    const { ctx } = this;
    const { w, h } = this.tagSize(label);
    const [sx, sy] = this.toScreen(x, y);
    const [tx, ty] = this.toScreen(anchor.x, anchor.y);
    const colour = css(lit ? '--accent' : '--annotation');
    ctx.strokeStyle = colour;
    ctx.lineWidth = lit ? 1.5 : 1;
    if (Math.abs(tx - sx) > w / 2 || Math.abs(ty - sy) > h / 2) {
      ctx.beginPath();
      ctx.moveTo(sx, sy);
      ctx.lineTo(tx, ty);
      ctx.stroke();
      ctx.fillStyle = colour;
      ctx.beginPath();
      ctx.arc(tx, ty, 2, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.fillStyle = css('--plan-bg');
    ctx.fillRect(sx - w / 2, sy - h / 2, w, h);
    ctx.strokeRect(sx - w / 2, sy - h / 2, w, h);
    ctx.fillStyle = colour;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(label, sx, sy + 0.5);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'alphabetic';
  }

  /** A door (leaf and swing) or a window (glass lines) in its wall, drawn in the wall's frame. */
  private opening(wall: Wall, kind: OpeningKind, offset: number, width: number, lit: boolean, ghost: boolean): void {
    const { ctx } = this;
    const length = wallLength(wall) || 1;
    const [cx, cy] = this.toScreen(
      wall.ax + ((wall.bx - wall.ax) / length) * offset,
      wall.ay + ((wall.by - wall.ay) / length) * offset,
    );
    const w = width * this.scale;
    const t = Math.max(2, wall.thickness * this.scale);
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(Math.atan2(wall.by - wall.ay, wall.bx - wall.ax));
    ctx.globalAlpha = ghost ? 0.75 : 1;
    ctx.fillStyle = css('--plan-bg');
    ctx.fillRect(-w / 2, -t / 2 - 1, w, t + 2);
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineCap = 'butt';
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    // Jambs.
    ctx.moveTo(-w / 2, -t / 2);
    ctx.lineTo(-w / 2, t / 2);
    ctx.moveTo(w / 2, -t / 2);
    ctx.lineTo(w / 2, t / 2);
    if (kind === 'door') {
      // Leaf open at 90° from the hinge, and its swing.
      ctx.moveTo(-w / 2, t / 2);
      ctx.lineTo(-w / 2, t / 2 + w);
      ctx.moveTo(w / 2, t / 2);
      ctx.arc(-w / 2, t / 2, w, 0, Math.PI / 2);
    } else {
      for (const y of [-t / 2, 0, t / 2]) {
        ctx.moveTo(-w / 2, y);
        ctx.lineTo(w / 2, y);
      }
    }
    ctx.stroke();
    ctx.restore();
  }

  /** What the active tool would draw at the cursor. */
  private preview(): void {
    const { ctx } = this;
    const tool = this.tool;
    if (tool === 'select') return;
    if (isOpening(tool)) {
      if (this.ghost) {
        this.opening(this.ghost.wall, tool, this.ghost.offset, OPENING_DEFAULTS[tool].width, true, true);
      }
      return;
    }
    if (tool === 'column') return this.column(this.cursor.x, this.cursor.y, 0.3, 0.3, true);
    if (tool === 'text' || tool === 'tag' || tool === 'paint' || isWallTool(tool)) return;
    if (tool === 'component') {
      const f = FAMILIES.find((x) => x.id === this.store.family) ?? FAMILIES[0];
      return this.component({ ...f, id: '', levelId: '', family: f.id, x: this.cursor.x, y: this.cursor.y, rotation: 0 }, true);
    }
    if (isArea(tool) && this.areaShape === 'rect' && this.poly.length === 1) {
      const a = this.poly[0];
      const c = this.cursor;
      this.area([a, { x: c.x, y: a.y }, c, { x: a.x, y: c.y }], tool, true, true);
    } else if (isArea(tool) && this.poly.length) this.area([...this.poly, this.cursor], tool, true, false);

    const end = isLine(tool) && this.start ? this.endPoint() : this.cursor;
    const [ex, ey] = this.toScreen(end.x, end.y);
    ctx.fillStyle = css('--accent');
    ctx.beginPath();
    ctx.arc(ex, ey, 3.5, 0, Math.PI * 2);
    ctx.fill();
    if (!isLine(tool) || !this.start) return;

    const [sx, sy] = this.toScreen(this.start.x, this.start.y);
    ctx.strokeStyle = css('--accent');
    ctx.lineWidth = 2;
    ctx.lineCap = 'butt';
    ctx.setLineDash([6, 4]);
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(ex, ey);
    ctx.stroke();
    ctx.setLineDash([]);
    const mm = Math.round(Math.hypot(end.x - this.start.x, end.y - this.start.y) * 1000);
    const label = this.typed ? `${this.typed} mm ⏎` : `${mm} mm`;
    ctx.font = '12px system-ui, sans-serif';
    const tw = ctx.measureText(label).width;
    const lx = (sx + ex) / 2 - tw / 2;
    const ly = (sy + ey) / 2 - 12;
    ctx.fillStyle = css('--panel');
    ctx.fillRect(lx - 5, ly - 13, tw + 10, 18);
    ctx.fillStyle = css('--text');
    ctx.fillText(label, lx, ly);
  }
}
