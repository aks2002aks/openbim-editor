/**
 * The 2D plan view. The Rust core says what is on the level, what is under
 * the pointer and where things snap; this module paints, and runs the tools:
 * which click of which tool means what.
 */

import { onPaper } from './theme';
import { type Host, type PlanItem, regularPolygon } from './core';
import { FAMILIES } from './library';
import { allFamilies, OpeningKind, Part, Point, Selection, SlabKind, Store } from './model';
import { fillLegend, fillValue, planCategory, selectionCategory, ViewSettings } from './visibility';

/** Tools that draw from one point to another. */
type LineTool = 'mirroraxis' | 'dimlinear' | 'dimradial' | 'dimdiameter' | 'measure' | 'wall' | 'curtain' | 'stair' | 'grid' | 'dimension' | 'railing' | 'ramp' | 'beam' | 'truss' | 'brace' | 'duct' | 'pipe' | 'tray' | 'conduit' | 'section';
/** Tools that act on walls already drawn. */
type WallTool = 'split' | 'trim' | 'align';
/** Tools that draw a closed boundary. */
type AreaTool = SlabKind | 'room' | 'extrusion' | 'shaft' | 'beamsystem' | 'topo' | 'dimangular' | DetailTool;
/** Tools that draft on the plan: a detail line, a filled region, a masking region, a revision cloud. */
type DetailTool = 'detail' | 'region' | 'mask' | 'cloud' | 'property' | 'subregion' | 'separator' | 'callout' | 'model' | 'refplane' | 'north' | 'insulation' | 'symbol';
/** Detail tools that draw an open run of lines, not a boundary. */
const isOpenDetail = (tool: Tool): boolean => tool === 'detail' || tool === 'separator' || tool === 'model' || tool === 'refplane' || tool === 'north' || tool === 'insulation' || tool === 'symbol';
/** The height the Toposurface tool gives the next point, in metres above the level. */
export const topoTool = { elevation: 0 };
/** How the Mirror and Radial array tools act: keep the originals when mirroring; how many round the centre, over what angle. */
export const modifyTool = { copy: true, count: 6, degrees: 360 };
/** Spacing of the beams the Beam system tool lays, in metres. */
export const beamSystem = { spacing: 0.6, trussDepth: 1 };
const isDetail = (tool: Tool): tool is DetailTool => tool === 'detail' || tool === 'region' || tool === 'mask' || tool === 'cloud' || tool === 'property' || tool === 'subregion' || tool === 'separator' || tool === 'callout' || tool === 'model' || tool === 'refplane' || tool === 'north' || tool === 'insulation' || tool === 'symbol';
export type Tool =
  | 'select' | LineTool | OpeningKind | AreaTool | WallTool
  | 'column' | 'footing' | 'roomauto' | 'spot' | 'coord' | 'radial' | 'text' | 'tag' | 'component' | 'paint';

const isLine = (tool: Tool): tool is LineTool =>
  ['mirroraxis', 'dimlinear', 'dimradial', 'dimdiameter', 'measure', 'wall', 'curtain', 'stair', 'grid', 'dimension', 'railing', 'ramp', 'beam', 'truss', 'brace', 'duct', 'pipe', 'tray', 'conduit', 'section'].includes(tool);
const isWallTool = (tool: Tool): tool is WallTool => tool === 'split' || tool === 'trim' || tool === 'align';
const isOpening = (tool: Tool): tool is OpeningKind => tool === 'door' || tool === 'window';
const isArea = (tool: Tool): tool is AreaTool =>
  tool === 'floor' || tool === 'roof' || tool === 'ceiling' || tool === 'pad' || tool === 'topo' || tool === 'dimangular' || tool === 'room' || tool === 'extrusion' || tool === 'shaft' || tool === 'beamsystem' || isDetail(tool);

/** How near, in pixels, the pointer must be to a wall end or a handle to catch it. */
/** The farthest the plan zooms out, in pixels to a metre: two kilometres across an ordinary screen. */
const FAR = 0.5;
const SNAP_PX = 10;
/** The pointer's slack, in pixels, when picking thin things. */
const PICK_PX = 6;

/** While set, every line and fill colour is this one: an element with a colour override is being drawn. */
let tint: string | null = null;
const css = (name: string): string =>
  tint && name !== '--plan-bg' && name !== '--panel' && name !== '--line' && name !== '--text' && name !== '--accent'
    ? tint
    : getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** An element held by the pointer. The core moves it; this is what the screen needs to know. */
interface Drag {
  /** Where the pointer went down on screen: a press only becomes a drag once it has moved a little. */
  screen: Point;
  moved: boolean;
}

/** What covers whole stretches of the plan, so that a press on it is mostly meant for the plan. */
const isGround = (sel: NonNullable<Selection>): boolean => ['slab', 'room', 'topo'].includes(sel.kind);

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
  private ghost: Host | null = null;
  /** Corners placed so far of the boundary being drawn. */
  private poly: Point[] = [];
  /** Edges of a reference model, four numbers a segment (x1, y1, x2, y2), or null. */
  private underlay: Float32Array | null = null;
  /** The words of a drawing shown under the plan. */
  private underlayText: { x: number; y: number; height: number; angle: number; text: string }[] = [];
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
  areaShape: 'line' | 'rect' | 'polygon' | 'circle' | 'arc' = 'line';
  /** Sketching by arcs: the end of the arc being drawn, waiting for a point the arc passes through. */
  private arcEnd: Point | null = null;
  /** How many sides the polygon sketch shape has. */
  polygonSides = 6;
  /** The material the Paint tool applies. */
  paintMaterial = '';
  private patterns = new Map<string, CanvasPattern | null>();
  /** Called with something the user should be told, such as why a tool did nothing. */
  onMessage: (text: string, isError?: boolean) => void = () => {};
  /** The last distance measured, shown until the tool changes. */
  private measured: [Point, Point] | null = null;
  /** The height each sketched point was clicked at, for the Toposurface tool. */
  private polyHeights: number[] = [];
  onToolChange: () => void = () => {};
  /** Called with the cursor's plan position in metres. */
  onCursor: (x: number, y: number) => void = () => {};
  /** Called when the plan on screen has been drawn, for what floats above it. */
  onDrawn: () => void = () => {};
  /** Where a point of the plan is on the canvas, in pixels from its corner. */
  screenAt(p: Point): { x: number; y: number } {
    const [x, y] = this.toScreen(p.x, p.y);
    return { x, y };
  }
  /** Called when the plan is zoomed, with the zoom in percent (100 is 60 px to a metre). */
  onZoom: (percent: number) => void = () => {};
  /** Called when a text note has just been placed, so its words can be typed. */
  onTextPlaced: () => void = () => {};

  constructor(
    private canvas: HTMLCanvasElement,
    private store: Store,
    private view: ViewSettings,
  ) {
    this.ctx = canvas.getContext('2d')!;
    view.subscribe(() => this.draw());
    new ResizeObserver(() => this.draw()).observe(canvas);
    canvas.addEventListener('pointerdown', (e) => this.down(e));
    canvas.addEventListener('pointermove', (e) => this.move(e));
    canvas.addEventListener('pointerup', () => this.up());
    canvas.addEventListener('pointercancel', () => this.up());
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    const space = (on: boolean) => (e: Event) => {
      if (e instanceof KeyboardEvent && e.code !== 'Space') return;
      if (on) e.preventDefault();
      if (this.space === on) return;
      this.space = on;
      if (!this.pan) this.pointer();
    };
    canvas.addEventListener('keydown', space(true));
    canvas.addEventListener('keyup', space(false));
    canvas.addEventListener('blur', space(false));
    canvas.addEventListener('wheel', (e) => this.wheel(e), { passive: false });
    store.subscribe(() => this.draw());
    store.onDragged = () => this.drawSoon();
  }

  setTool(tool: Tool): void {
    this.tool = tool;
    this.measured = null;
    this.cancel();
    this.pointer();
    this.onToolChange();
  }

  /** A picture under the plan: its top left corner in the model and its width in metres. */
  private image: { picture: HTMLImageElement; x: number; y: number; width: number } | null = null;

  /** Show a picture under the plan, `width` metres wide and centred on the view; null removes it. */
  setImage(picture: HTMLImageElement | null, width = 20): void {
    this.image = picture ? { picture, width, x: this.cx - width / 2, y: this.cy - (width * picture.height) / picture.width / 2 } : null;
    this.draw();
  }

  /** Make the linked picture `width` metres wide, keeping its middle where it is. */
  setImageWidth(width: number): void {
    if (!this.image) return;
    const { picture, x, y, width: old } = this.image;
    const ratio = picture.height / picture.width;
    this.image = { picture, width, x: x + (old - width) / 2, y: y + ((old - width) * ratio) / 2 };
    this.draw();
  }

  /** Show (or with null, remove) a reference model's edges under the plan, and zoom to them. */
  setUnderlay(segments: Float32Array | null, texts: { x: number; y: number; height: number; angle: number; text: string }[] = []): void {
    this.underlay = segments;
    this.underlayText = segments ? texts : [];
    if (segments && segments.length) return this.fit();
    this.draw();
  }

  /** The plan extent of the active level and the reference model, or null when both are empty. */
  private bounds(): { minX: number; minY: number; maxX: number; maxY: number } | null {
    const b = this.store.bounds() ?? { minX: Infinity, minY: Infinity, maxX: -Infinity, maxY: -Infinity };
    const u = this.underlay;
    if (u) {
      for (let i = 0; i < u.length; i += 2) {
        b.minX = Math.min(b.minX, u[i]);
        b.maxX = Math.max(b.maxX, u[i]);
        b.minY = Math.min(b.minY, u[i + 1]);
        b.maxY = Math.max(b.maxY, u[i + 1]);
      }
    }
    return b.minX === Infinity ? null : b;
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
      this.scale = Math.min(400, Math.max(FAR, fit * 0.8));
    }
    this.onZoom(Math.round((this.scale / 60) * 100));
    this.draw();
  }

  /**
   * Draw the active level for a sheet: `wPx` by `hPx` pixels at `pxPerMm`
   * pixels to a millimetre of paper, at the largest standard scale that fits.
   * Returns the picture and the scale, as in 1:100.
   */
  renderSheet(wPx: number, hPx: number, pxPerMm: number, of: { levelId?: string; bounds?: { minX: number; minY: number; maxX: number; maxY: number } } = {}): { url: string; scale: number } {
    const sheet = document.createElement('canvas');
    sheet.width = wPx;
    sheet.height = hPx;
    const saved = { ctx: this.ctx, scale: this.scale, cx: this.cx, cy: this.cy };
    // Another level's plan is drawn by looking at that level for the length of the drawing.
    const level = this.store.activeLevelId;
    if (of.levelId) this.store.activeLevelId = of.levelId;
    // A callout is drawn tight to its frame; a whole plan with a margin for what sits outside the walls.
    const margin = of.bounds ? 0.1 : 2;
    const b = of.bounds ?? this.bounds() ?? { minX: -1, minY: -1, maxX: 1, maxY: 1 };
    let scale = 1000;
    for (const candidate of [5, 10, 20, 50, 100, 200, 500, 1000]) {
      const pxPerMetre = (1000 / candidate) * pxPerMm;
      // Leave a margin for dimensions, tags and grid bubbles outside the walls.
      if ((b.maxX - b.minX + margin) * pxPerMetre <= wPx && (b.maxY - b.minY + margin) * pxPerMetre <= hPx) {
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
      onPaper(() => this.draw());
    } finally {
      this.paper = null;
      this.store.activeLevelId = level;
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

  /** The line style a rule gives the element being painted: 'dashed', 'heavy' or none. */
  private ruleLine = '';

  /** Show the plan at a paper scale on screen, 1 to `one`, taking a screen as 96 dots to the inch. */
  setPaperScale(one: number): void {
    this.scale = Math.min(4000, Math.max(FAR, 96 / 0.0254 / one));
    this.onZoom?.(Math.round((this.scale / 60) * 100));
    this.draw();
  }

  private toScreen(x: number, y: number): [number, number] {
    return [(x - this.cx) * this.scale + this.viewW / 2, (y - this.cy) * this.scale + this.viewH / 2];
  }

  /** An event's position in the plan, in metres. */
  private world(e: MouseEvent): Point {
    const rect = this.canvas.getBoundingClientRect();
    return {
      x: (e.clientX - rect.left - this.viewW / 2) / this.scale + this.cx,
      y: (e.clientY - rect.top - this.viewH / 2) / this.scale + this.cy,
    };
  }

  /** Snap as the core says: to a wall end if one is near, else the grid, locked to 45° from `from` unless `free`. */
  private snap(p: Point, free: boolean, from: Point | null = this.start): Point {
    // A point of what is shown under the plan (a drawing's line ends, a scan's slice) catches first, so that
    // it can be traced; a very large underlay is left out, to keep the pointer quick.
    const u = this.underlay;
    if (u && u.length <= 400_000) {
      const reach = SNAP_PX / this.scale;
      let best = reach;
      let found: Point | null = null;
      for (let i = 0; i < u.length; i += 2) {
        const d = Math.hypot(u[i] - p.x, u[i + 1] - p.y);
        if (d < best) [best, found] = [d, { x: u[i], y: u[i + 1] }];
      }
      if (found) return found;
    }
    return this.store.snap(p, free, from, SNAP_PX / this.scale);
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

  private hit(p: Point, cycle: boolean): Selection {
    const found = this.store.hit(p, PICK_PX / this.scale, this.scale, cycle);
    // What the view is not showing cannot be picked in it.
    if (!found || this.view.isHidden(found.id) || this.view.inOtherOption(this.store.project, found.id) || this.view.inOtherView(this.store.project, found.id)) return null;
    if (this.view.planHidden.has(selectionCategory(this.store.project, found))) return null;
    if (this.view.phase && this.view.shownStatuses(this.store.phaseStatuses(this.view.phase))[found.id] === 'hidden') return null;
    return found;
  }

  /** The door or window type the tool is placing. */
  private openingType(kind: OpeningKind) {
    const wanted = kind === 'door' ? this.store.doorTypeId : this.store.windowTypeId;
    const ofKind = this.store.project.openingTypes.filter((t) => t.kind === kind);
    return ofKind.find((t) => t.id === wanted) ?? ofKind[0];
  }

  // ---- input ------------------------------------------------------------

  /** Finish the line being drawn at `end`. Walls and railings chain; the others do not. */
  private place(end: Point): void {
    const s = this.start!;
    const tool = this.tool;
    this.typed = '';
    if (Math.hypot(end.x - s.x, end.y - s.y) < 0.01) return;
    this.start = tool === 'wall' || tool === 'curtain' || tool === 'railing' ? end : null;
    if (tool === 'mirroraxis') {
      const made = this.store.mirrorAbout(s, end, modifyTool.copy);
      this.setTool('select');
      this.onMessage(made ? `Mirrored ${made} element${made === 1 ? '' : 's'} across the line${modifyTool.copy ? ', keeping the originals' : ''}.` : 'Select what to mirror first, then draw the mirror line.', !made);
    } else if (tool === 'measure') {
      // Measuring changes nothing in the model: the line stays on screen until the next one or another tool.
      this.measured = [s, end];
      this.onMessage(
        `Distance ${Math.round(Math.hypot(end.x - s.x, end.y - s.y) * 1000)} mm (across ${Math.round(Math.abs(end.x - s.x) * 1000)}, down ${Math.round(Math.abs(end.y - s.y) * 1000)}).`,
      );
      this.draw();
    } else if (tool === 'wall') this.store.addWall(s.x, s.y, end.x, end.y);
    else if (tool === 'curtain') this.store.addCurtainWall(s.x, s.y, end.x, end.y);
    else if (tool === 'railing') this.store.addRailing(s.x, s.y, end.x, end.y);
    else if (tool === 'ramp') this.store.addRamp(s.x, s.y, end.x, end.y);
    else if (tool === 'stair') this.store.addStair(s.x, s.y, end.x, end.y);
    else if (tool === 'grid') this.store.addGrid(s.x, s.y, end.x, end.y);
    else if (tool === 'truss') this.onMessage(`Truss of ${this.store.addTruss(s, end, beamSystem.trussDepth)} members, ${Math.round(beamSystem.trussDepth * 1000)} mm deep.`);
    else if (tool === 'dimension') this.store.addDimension(s.x, s.y, end.x, end.y);
    else if (tool === 'dimlinear') this.store.addDimensionOf('linear', s, end);
    else if (tool === 'dimradial') this.store.addDimensionOf('radial', s, end);
    else if (tool === 'dimdiameter') this.store.addDimensionOf('diameter', s, end);
    else if (tool === 'beam' || tool === 'brace' || tool === 'duct' || tool === 'pipe' || tool === 'tray' || tool === 'conduit') this.store.addMember(tool, s.x, s.y, end.x, end.y);
    else if (tool === 'section') this.store.addSection(s.x, s.y, end.x, end.y);
  }

  /** A circle is sketched as a polygon of many sides. */
  private sketchSides(): number {
    return this.areaShape === 'circle' ? 48 : this.polygonSides;
  }

  /** Finish the boundary being drawn. */
  private closePoly(): void {
    const points = this.poly;
    const heights = this.polyHeights.slice(-points.length);
    const tool = this.tool;
    this.poly = [];
    this.polyHeights = [];
    // A detail line is an open run and needs only two points; everything else is a boundary.
    if (!isArea(tool) || points.length < (isOpenDetail(tool) ? 2 : 3)) return;
    if (tool === 'dimangular') {
      // The corner, then a point on each arm.
      this.store.addDimensionOf('angular', points[0], points[1], points[2]);
    } else if (tool === 'topo') {
      // A sketched shape (rectangle, polygon) has no clicked heights: it is level at the current one.
      this.store.addTopo(points, heights.length === points.length ? heights : points.map(() => topoTool.elevation));
    } else if (isDetail(tool)) this.store.addDetail(tool === 'detail' ? 'line' : tool, points);
    else if (tool === 'beamsystem') this.onMessage(`Beam system: ${this.store.addBeamSystem(points, beamSystem.spacing)} beams at about ${Math.round(beamSystem.spacing * 1000)} mm.`);
    else if (tool === 'room') this.store.addRoom(points);
    else if (tool === 'extrusion') this.store.addExtrusion(points);
    else if (tool === 'shaft') this.store.addShaft(points);
    else this.store.addSlab(tool, points);
  }

  /** Keep receiving this pointer's moves outside the canvas, where the browser allows it. */
  private capture(e: PointerEvent): void {
    try {
      this.canvas.setPointerCapture(e.pointerId);
    } catch {
      // The pointer is already gone; moves over the canvas still arrive.
    }
  }

  /** Take hold of the plan itself, to move it. `tap` is what a press that does not move picks. */
  private takeHold(e: PointerEvent, tap: { sel: Selection | null } | null = null): void {
    this.pan = { x: e.clientX, y: e.clientY };
    this.tap = tap && { ...tap, x: e.clientX, y: e.clientY };
    this.store.holding = true;
    if (!tap) this.canvas.style.cursor = 'grabbing';
    this.capture(e);
  }
  /** A floor or room under a box that was begun with Shift. */
  private under: Selection | null = null;
  private tap: { sel: Selection | null; x: number; y: number } | null = null;
  /** The space bar is down: the plan is moved with any tool in hand. */
  private space = false;
  /** Called when the plan is let go. */
  onRest: () => void = () => {};
  private pointer(): void {
    this.canvas.style.cursor = this.space ? 'grab' : this.tool === 'select' ? 'default' : 'crosshair';
  }
  private soon = 0;
  /** Draw once before the next picture, however many moves come in until then. */
  private drawSoon(): void {
    this.soon ||= requestAnimationFrame(() => {
      this.soon = 0;
      this.draw();
    });
  }

  private down(e: PointerEvent): void {
    this.canvas.focus();
    if (e.button === 1 || e.button === 2 || this.space) {
      if (e.button === 2 && (this.start || this.poly.length)) return this.cancel();
      return this.takeHold(e);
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
      this.ghost = this.store.host(world, tool, Math.max(0.4, 24 / this.scale));
      if (this.ghost) this.store.addOpening(this.ghost.wallId, tool, this.ghost.offset);
    } else if (tool === 'radial') {
      const centre = this.snap(world, e.altKey, null);
      const made = this.store.arrayRadial(centre, modifyTool.count, modifyTool.degrees);
      this.setTool('select');
      this.onMessage(made ? `Made ${made} cop${made === 1 ? 'y' : 'ies'} round the centre.` : 'Select what to copy first, then click the centre.', !made);
    } else if (tool === 'spot' || tool === 'coord') {
      // The height at the point (or where it is), with its label up and to the right.
      const p = this.snap(world, true, null);
      this.store.addDimensionOf(tool, p, { x: p.x + 0.5, y: p.y - 0.5 });
    } else if (tool === 'roomauto') {
      try {
        this.store.addRoomAt(world.x, world.y);
        this.onMessage('Room placed. Name it in Properties; click inside another enclosed space for the next.');
      } catch (err) {
        this.onMessage((err as Error).message, true);
      }
    } else if (tool === 'column' || tool === 'footing') {
      const p = this.snap(world, true, null);
      if (tool === 'column') this.store.addColumn(p.x, p.y);
      else this.store.addFooting(p.x, p.y);
    } else if (isWallTool(tool)) {
      this.wallTool(tool, world);
    } else if (tool === 'component') {
      const p = this.snap(world, true, null);
      this.store.addComponent(p.x, p.y);
    } else if (tool === 'paint') {
      const target = this.hit(world, false);
      const painted = !!target && this.store.paint(target, this.paintMaterial);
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
    } else if (this.areaShape === 'polygon' || this.areaShape === 'circle') {
      // The centre, then a point on the circle the corners lie on.
      const p = this.snap(world, true, null);
      this.cursor = p;
      const centre = this.poly[0];
      if (!centre) this.poly = [p];
      else if (Math.hypot(p.x - centre.x, p.y - centre.y) > 0.05) {
        this.poly = regularPolygon(centre, p, this.sketchSides());
        this.closePoly();
      }
    } else if (this.areaShape === 'arc') {
      // Corner by corner, each edge an arc: its end, then a point it passes through.
      const p = this.polySnap(world, e.altKey);
      this.cursor = p;
      if (!this.poly.length) this.arcEnd = null;
      const first = this.poly[0];
      if (!first) {
        this.poly.push(p);
        this.polyHeights.push(topoTool.elevation);
      } else if (!this.arcEnd) {
        if (this.poly.length >= 3 && first.x === p.x && first.y === p.y) this.closePoly();
        else {
          this.arcEnd = p;
          this.onMessage('Now click a point the arc passes through. Click its end again for a straight edge.', false);
        }
      } else {
        for (const q of arcThrough(this.poly[this.poly.length - 1], p, this.arcEnd)) {
          this.poly.push(q);
          this.polyHeights.push(topoTool.elevation);
        }
        this.arcEnd = null;
      }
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
      else if (!this.poly.some((q) => q.x === p.x && q.y === p.y)) {
        this.poly.push(p);
        // A toposurface point takes the height set in Properties when it is clicked.
        this.polyHeights.push(topoTool.elevation);
      }
    }
    this.draw();
  }

  private move(e: PointerEvent): void {
    if (this.pan) {
      if (this.tap) {
        // A press becomes a move once the pointer has gone a little way.
        if (Math.hypot(e.clientX - this.tap.x, e.clientY - this.tap.y) < 4) return;
        this.tap = null;
        this.canvas.style.cursor = 'grabbing';
      }
      this.cx -= (e.clientX - this.pan.x) / this.scale;
      this.cy -= (e.clientY - this.pan.y) / this.scale;
      this.pan = { x: e.clientX, y: e.clientY };
      return this.drawSoon();
    }
    const tool = this.tool;
    const world = this.world(e);
    if (this.marquee) {
      this.marquee.to = world;
      this.drawSoon();
    }
    if (this.drag) {
      // A press becomes a drag once the pointer has moved a little.
      if (this.drag.moved || Math.hypot(e.clientX - this.drag.screen.x, e.clientY - this.drag.screen.y) >= 4) {
        this.drag.moved = true;
        // Only the last place the pointer was at before each picture counts.
        this.carry = { world, free: e.altKey };
        this.carrying ||= requestAnimationFrame(() => this.carryOn());
      }
    }
    if (tool === 'select') return this.onCursor(world.x, world.y);
    if (isOpening(tool)) {
      this.ghost = this.store.host(world, tool, Math.max(0.4, 24 / this.scale));
      this.cursor = world;
    } else if (isLine(tool)) this.cursor = this.snap(world, e.altKey);
    else if (tool === 'roomauto' || tool === 'spot' || tool === 'coord' || tool === 'radial') this.cursor = world;
    else if (tool === 'column' || tool === 'footing' || tool === 'component') this.cursor = this.snap(world, true, null);
    else if (isArea(tool) && this.areaShape !== 'line') this.cursor = this.snap(world, true, null);
    else if (tool === 'text' || tool === 'tag' || tool === 'paint' || isWallTool(tool)) this.cursor = world;
    else this.cursor = this.polySnap(world, e.altKey);
    this.onCursor(this.cursor.x, this.cursor.y);
    this.draw();
  }

  private wheel(e: WheelEvent): void {
    e.preventDefault();
    const before = this.world(e);
    this.scale = Math.min(400, Math.max(FAR, this.scale * Math.exp(-e.deltaY * 0.0015)));
    const after = this.world(e);
    this.cx += before.x - after.x;
    this.cy += before.y - after.y;
    this.onZoom(Math.round((this.scale / 60) * 100));
    this.draw();
  }

  /** A press with the select tool: pick what is under it and take hold of it. */
  private press(world: Point, e: PointerEvent): void {
    if (e.shiftKey) {
      // Shift adds what is under the pointer to the selection, or takes it out. Dragged over open plan it is a box.
      const picked = this.hit(world, false);
      if (picked && !isGround(picked)) return this.store.select(picked, true);
      this.marquee = { from: world, to: world };
      this.under = picked;
      this.capture(e);
      return;
    }
    const current = this.store.selection;
    const several = this.store.others.length > 0;
    // A handle of what is already selected wins over whatever else is under the pointer.
    let part: Part | null = current && !several ? this.store.handleAt(current, world, SNAP_PX / this.scale) : null;
    let sel = current;
    this.cycle = null;
    if (part === null) {
      part = 'body';
      const onArea = !!current && (current.kind === 'slab' || current.kind === 'room') && this.store.contains(current, world);
      const first = this.hit(world, false);
      if (onArea && (!first || first.kind === 'slab' || first.kind === 'room')) {
        this.cycle = world; // stay on it for a drag; a plain click moves on to the next area
      } else {
        sel = first;
        // Open plan, or a floor or room that is not selected: a drag moves the plan, a click picks what is there.
        if (!first || (isGround(first) && !this.store.isSelected(first.id))) return this.takeHold(e, { sel: first });
        // Pressing one of several selected elements keeps them all, to move together.
        if (!(first && several && this.store.isSelected(first.id))) this.store.select(sel);
      }
    }
    if (!sel) return;
    this.store.dragBegin(sel, part, world);
    this.drag = { screen: { x: e.clientX, y: e.clientY }, moved: false };
    this.capture(e);
  }

  private carry: { world: Point; free: boolean } | null = null;
  private carrying = 0;
  /** Bring what is held to where the pointer is now. */
  private carryOn(): void {
    this.carrying = 0;
    const to = this.carry;
    this.carry = null;
    if (to && this.drag) this.store.dragTo(to.world, to.free, SNAP_PX / this.scale);
  }

  private up(): void {
    this.carryOn();
    const [held, tap, under] = [this.pan, this.tap, this.under];
    this.pan = this.tap = this.under = null;
    if (held) {
      this.store.holding = false;
      this.pointer();
      if (tap) this.store.select(tap.sel);
      this.onRest();
      return;
    }
    const drag = this.drag;
    this.drag = null;
    const box = this.marquee;
    this.marquee = null;
    if (box) {
      // Everything whose middle is inside the box, if it was dragged out to any size.
      const min = { x: Math.min(box.from.x, box.to.x), y: Math.min(box.from.y, box.to.y) };
      const max = { x: Math.max(box.from.x, box.to.x), y: Math.max(box.from.y, box.to.y) };
      if ((max.x - min.x) * this.scale > 4 || (max.y - min.y) * this.scale > 4) {
        const inside = this.store.inside(min, max);
        this.store.selectMany(inside);
        if (inside.length > 1) this.onMessage(`${inside.length} elements selected. Drag one to move them all.`);
      } else if (under) this.store.select(under, true);
      this.draw();
    }
    if (drag) this.store.dragEnd();
    if (drag) this.onRest();
    if (!drag?.moved && this.cycle) this.store.select(this.hit(this.cycle, true));
    this.cycle = null;
  }

  /** Split, trim and align: tools that work on walls already drawn. */
  private wallTool(tool: WallTool, world: Point): void {
    const wallId = this.store.wallAt(world, 8 / this.scale);
    if (!wallId) return this.onMessage('Click on a wall.', true);
    if (tool === 'split') {
      if (this.store.splitWallAt(wallId, world)) this.onMessage('Wall split in two.');
      else this.onMessage('That is too close to the end of the wall to split it.', true);
      return;
    }
    if (!this.first) {
      this.first = { wallId, at: world };
      return this.onMessage(tool === 'trim' ? 'Now click the wall it should meet.' : 'Now click the wall to bring into line with it.');
    }
    const first = this.first;
    this.first = null;
    if (first.wallId === wallId) return;
    try {
      if (tool === 'align') this.store.alignWalls(first.wallId, wallId);
      else this.store.trimWalls(first.wallId, first.at, wallId, world);
      this.onMessage(tool === 'align' ? 'Wall aligned.' : 'Walls trimmed to a corner.');
    } catch (err) {
      // The core says why: the walls are not parallel, or never meet.
      this.onMessage((err as Error).message, true);
    }
  }

  // ---- painting ---------------------------------------------------------

  draw(): void {
    this.redraw();
    if (!this.paper) this.onDrawn();
  }

  /** Paints plan items one after another on the canvas in hand. */
  private paintAll(items: PlanItem[], selected: Set<string>): void {
    const ctx = this.ctx;
    for (const item of items) {
      const id = 'id' in item ? item.id : null;
      tint = (id && !this.paper && this.view.colourOf(id)) || null;
      // A rule can ask for dashed or heavy lines: every line of the element is drawn so.
      const ruled = id && !this.paper ? this.view.filterLines.get(id) : undefined;
      this.ruleLine = ruled ?? '';
      if (ruled) {
        // Every line the element draws goes through here: dashed, or twice as heavy.
        const plain = CanvasRenderingContext2D.prototype.stroke;
        (ctx as { stroke: unknown }).stroke = function (this: CanvasRenderingContext2D, path?: Path2D) {
          const [dash, width] = [this.getLineDash(), this.lineWidth];
          const cap = this.lineCap;
          // Dashes as long as the line is thick, with square ends that do not close the gaps.
          if (ruled === 'dashed') {
            this.lineCap = 'butt';
            this.setLineDash([Math.max(7, width), Math.max(4, width * 0.6)]);
          }
          else this.lineWidth = Math.max(width * 2, 2.5);
          if (path) plain.call(this, path);
          else (plain as unknown as (this: CanvasRenderingContext2D) => void).call(this);
          this.setLineDash(dash);
          this.lineWidth = width;
          this.lineCap = cap;
        };
      }
      try {
        this.paint(item, !!id && selected.has(id));
      } finally {
        tint = null;
        if (ruled) delete (ctx as { stroke?: unknown }).stroke;
      }
    }
  }

  /** Tells which plan items reach into the window. What is written beside elements, such as names and dimensions, always counts. */
  private inView(): (item: PlanItem) => boolean {
    const slack = 40 / this.scale;
    const [w, h] = [this.viewW / 2 / this.scale + slack, this.viewH / 2 / this.scale + slack];
    const [x0, y0, x1, y1] = [this.cx - w, this.cy - h, this.cx + w, this.cy + h];
    return (item) => {
      let box = this.reaches.get(item);
      if (box === undefined) this.reaches.set(item, (box = reachOf(item)));
      return !box || (box[0] <= x1 && box[2] >= x0 && box[1] <= y1 && box[3] >= y0);
    };
  }
  private reaches = new WeakMap<PlanItem, [number, number, number, number] | null>();

  private redraw(): void {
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

    if (this.image) {
      // A linked picture, under everything, at the size it was given.
      const { picture, x, y, width } = this.image;
      const [sx, sy] = this.toScreen(x, y);
      ctx.globalAlpha = 0.55;
      ctx.drawImage(picture, sx, sy, width * this.scale, (width * picture.height * this.scale) / picture.width);
      ctx.globalAlpha = 1;
    }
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
      // The drawing's own words, at their size; those too small to read are left out.
      ctx.fillStyle = css('--reference');
      ctx.textAlign = 'left';
      ctx.textBaseline = 'alphabetic';
      for (const t of this.underlayText) {
        const size = (t.height || 0.2) * this.scale;
        if (size < 4) continue;
        const [x, y] = this.toScreen(t.x, t.y);
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate((-t.angle * Math.PI) / 180);
        ctx.font = `${Math.min(size, 200)}px system-ui, sans-serif`;
        ctx.fillText(t.text, 0, 0);
        ctx.restore();
      }
    }

    // Nothing is shown as selected on a sheet.
    const selected = new Set(this.paper ? [] : this.store.allSelected.map((x) => x.id));
    if (this.first) selected.add(this.first.wallId);
    // On a sheet everything prints as built; on screen the view's phase greys what is existing and reddens what is coming down.
    const statuses = this.view.phase ? this.view.shownStatuses(this.store.phaseStatuses(this.view.phase)) : {};
    // A cropped view shows only what is inside its frame.
    const crop = this.paper ? null : this.cropBox();
    if (crop) {
      const [x0, y0] = this.toScreen(crop.minX, crop.minY);
      const [x1, y1] = this.toScreen(crop.maxX, crop.maxY);
      ctx.save();
      ctx.beginPath();
      ctx.rect(x0, y0, x1 - x0, y1 - y0);
      ctx.clip();
    }
    const sills = new Map(this.store.project.openings.map((o) => [o.id, o.sill]));
    /** What a phase greys or reddens is painted by itself and laid on in one go: a filter on each stroke would keep the graphics chip busy for minutes. */
    const layers: { filter: string; items: PlanItem[] }[] = [];
    const inView = this.paper ? () => true : this.inView();
    for (const item of this.store.plan()) {
      if (!inView(item)) continue;
      // A door or window wholly above the cut plane is not cut by it: the wall shows unbroken.
      if (item.t === 'opening' && (sills.get(item.id) ?? 0) >= this.view.cutHeight) continue;
      if (this.view.planHidden.has(planCategory(item))) continue;
      const id = 'id' in item ? item.id : null;
      if (this.view.inOtherView(this.store.project, id)) continue;
      if (id && (this.view.isHidden(id) || this.view.inOtherOption(this.store.project, id))) continue;
      const status = id ? statuses[id] : undefined;
      if (status === 'hidden') continue;
      if (item.t === 'wallBelow' && !this.view.showBelow) continue;
      const filter = status === 'existing' ? 'opacity(0.4) grayscale(1)' : status === 'demolished' ? 'opacity(0.75) sepia(1) saturate(8) hue-rotate(-50deg)' : 'none';
      if (layers.at(-1)?.filter === filter) layers.at(-1)!.items.push(item);
      else layers.push({ filter, items: [item] });
    }
    // Where they are mixed all through, what is there already goes first, then what is new, then what comes down.
    if (layers.length > 12) {
      const sorted = ['opacity(0.4) grayscale(1)', 'none', 'opacity(0.75) sepia(1) saturate(8) hue-rotate(-50deg)'].map((filter) => ({ filter, items: layers.filter((l) => l.filter === filter).flatMap((l) => l.items) }));
      layers.splice(0, layers.length, ...sorted.filter((l) => l.items.length));
    }
    for (const { filter, items } of layers) {
      if (filter === 'none') {
        this.paintAll(items, selected);
        continue;
      }
      const sheet = document.createElement('canvas');
      [sheet.width, sheet.height] = [ctx.canvas.width, ctx.canvas.height];
      this.ctx = sheet.getContext('2d')!;
      this.ctx.setTransform(ctx.getTransform());
      try {
        this.paintAll(items, selected);
      } finally {
        this.ctx = ctx;
      }
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.filter = filter;
      ctx.drawImage(sheet, 0, 0);
      ctx.restore();
    }
    if (crop) {
      ctx.restore();
      const [x0, y0] = this.toScreen(crop.minX, crop.minY);
      const [x1, y1] = this.toScreen(crop.maxX, crop.maxY);
      ctx.strokeStyle = css('--text');
      ctx.lineWidth = 1;
      ctx.setLineDash([]);
      ctx.strokeRect(x0, y0, x1 - x0, y1 - y0);
    }

    if (this.view.colourFill) this.legend();
    if (this.paper) return;
    if (this.measured) {
      const [a, b] = this.measured;
      const [x1, y1] = this.toScreen(a.x, a.y);
      const [x2, y2] = this.toScreen(b.x, b.y);
      ctx.strokeStyle = ctx.fillStyle = css('--accent');
      ctx.lineWidth = 1.5;
      ctx.setLineDash([6, 4]);
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.font = '600 12px system-ui, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(`${Math.round(Math.hypot(b.x - a.x, b.y - a.y) * 1000)}`, (x1 + x2) / 2, (y1 + y2) / 2 - 6);
      ctx.textAlign = 'left';
    }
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
      for (const at of this.store.handles(this.store.selection)) {
        const [x, y] = this.toScreen(at.x, at.y);
        ctx.fillRect(x - 4, y - 4, 8, 8);
        ctx.strokeRect(x - 4, y - 4, 8, 8);
      }
    }
    this.preview();
  }

  /** Paint one thing from the core's list. */
  private paint(item: PlanItem, lit: boolean): void {
    const { ctx } = this;
    switch (item.t) {
      case 'area': {
        if (item.kind === 'room' && this.view.colourFill) {
          // A colour-fill plan: the room in the colour of its value.
          const room = this.store.project.rooms.find((r) => r.id === item.id);
          const legend = fillLegend(this.store.project, this.store.activeLevelId, this.view.colourFill);
          const colour = room && legend.find(([v]) => v === fillValue(room, this.view.colourFill))?.[1];
          if (colour) return this.area(item.points, item.kind, lit, true, colour);
        }
        return this.area(item.points, item.kind, lit, true);
      }
      case 'detail':
        return this.detail(item.shape, item.points, item.style, lit);
      case 'topo':
        return this.topo(item.points, item.heights, item.triangles, lit);
      case 'wallBelow':
        return this.wall(item, css('--wall-below'), null);
      case 'wall': {
        // A slanted wall is drawn where the plan cuts it: moved toward the side it leans to, by its lean at
        // the cut height, with a fine line left at its foot.
        let drawn = item;
        const move = (item.lean ?? 0) * this.view.cutHeight;
        const len = Math.hypot(item.bx - item.ax, item.by - item.ay) || 1;
        if (Math.abs(move) > 1e-4 && !item.arc?.length) {
          const [nx, ny] = [(-(item.by - item.ay) / len) * move, ((item.bx - item.ax) / len) * move];
          const { ctx } = this;
          const [x1, y1] = this.toScreen(item.ax, item.ay);
          const [x2, y2] = this.toScreen(item.bx, item.by);
          ctx.beginPath();
          ctx.moveTo(x1, y1);
          ctx.lineTo(x2, y2);
          ctx.setLineDash([5, 4]);
          ctx.strokeStyle = css(lit ? '--accent' : '--wall');
          ctx.lineWidth = 1;
          ctx.stroke();
          ctx.setLineDash([]);
          drawn = { ...item, ax: item.ax + nx, ay: item.ay + ny, bx: item.bx + nx, by: item.by + ny, outline: item.outline?.map((q) => ({ x: q.x + nx, y: q.y + ny })) };
        }
        this.wall(drawn, css(lit ? '--accent' : '--wall'), this.view.detail === 'coarse' && !this.paper ? 'solid' : item.pattern);
        if (this.view.detail === 'fine' && !this.paper) this.layers(drawn);
        return;
      }
      case 'opening':
        // A coarse plan leaves the door swings out.
        return this.opening(this.view.detail === 'coarse' && !this.paper ? { ...item, style: item.kind === 'door' ? 'fixed' : item.style } : item, lit, false);
      case 'stair':
        return this.stair(item, lit);
      case 'ramp':
        return this.ramp(item, lit);
      case 'railing':
        return this.railing(item, lit);
      case 'component':
        return this.component(item, lit);
      case 'column':
        if (item.rotation) return this.columnTurned(item, lit);
        return this.column(item.x, item.y, item.width, item.depth, lit);
      case 'fitting': {
        // Where runs meet: a filled block, a little larger than the runs.
        const [x, y] = this.toScreen(item.x, item.y);
        const r = Math.max(this.least(3), item.size * this.scale * 0.65);
        ctx.fillStyle = css(lit ? '--accent' : '--service');
        ctx.setLineDash([]);
        if (item.role === 'pipe' || item.role === 'conduit') {
          ctx.beginPath();
          ctx.arc(x, y, r, 0, Math.PI * 2);
          ctx.fill();
        } else ctx.fillRect(x - r, y - r, r * 2, r * 2);
        return;
      }
      case 'member':
        return this.member(item, lit);
      case 'footing':
        return this.footing(item.x, item.y, item.width, item.depth, lit);
      case 'section':
        return this.section(item, lit);
      case 'roomLabel':
        return this.roomLabel(item.name, item.area, item.x, item.y);
      case 'grid':
        return this.gridLine(item, lit);
      case 'dimension':
        return this.dimension(item, lit);
      case 'text':
        if (item.leader) this.leader(item.x, item.y, item.leader, lit);
        ctx.font = `${item.italic ? 'italic ' : ''}${item.bold ? '700 ' : ''}${Math.max(6, item.size * this.scale)}px ${item.font === 'serif' ? 'Georgia, "Times New Roman", serif' : item.font === 'mono' ? 'ui-monospace, Menlo, Consolas, monospace' : 'system-ui, sans-serif'}`;
        ctx.fillStyle = css(lit ? '--accent' : '--annotation');
        {
          // One line under another.
          const [x, y] = this.toScreen(item.x, item.y);
          item.text.split('\n').forEach((row, i) => ctx.fillText(row, x, y + i * Math.max(6, item.size * this.scale) * 1.3));
        }
        return;
      case 'tag':
        return this.tag(item, lit);
    }
  }

  private grid(w: number, h: number): void {
    const { ctx } = this;
    const step = this.scale >= 40 ? 0.5 : this.scale >= 15 ? 1 : this.scale >= 3 ? 5 : this.scale >= 0.6 ? 25 : 100;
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
  private pattern(kind: string, colour: string): CanvasPattern | null {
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

  /** A wall in plan. With a `pattern`, a wall wide enough on screen shows its material's cut pattern. */
  /** What the plan is cropped to, if anything. */
  private cropBox(): { minX: number; minY: number; maxX: number; maxY: number } | null {
    if (!this.view.crop) return null;
    if (this.view.crop === 'extent') {
      const b = this.store.bounds();
      return b && { minX: b.minX - 0.5, minY: b.minY - 0.5, maxX: b.maxX + 0.5, maxY: b.maxY + 0.5 };
    }
    const frame = this.store.project.details.find((d) => d.id === this.view.crop && d.levelId === this.store.activeLevelId);
    if (!frame) return null;
    const xs = frame.points.map((p) => p.x);
    const ys = frame.points.map((p) => p.y);
    return { minX: Math.min(...xs), minY: Math.min(...ys), maxX: Math.max(...xs), maxY: Math.max(...ys) };
  }

  /** A fine plan: the lines between a straight wall's layers, from its exterior face in. */
  private layers(item: { id: string; ax: number; ay: number; bx: number; by: number; thickness: number; curtain: boolean; arc: Point[] }): void {
    if (item.curtain || item.arc.length || item.thickness * this.scale < 8) return;
    const p = this.store.project;
    const wall = p.walls.find((w) => w.id === item.id);
    const type = p.types.find((t) => t.kind === 'wall' && t.id === wall?.type) ?? p.types.find((t) => t.kind === 'wall');
    if (!type || type.layers.length < 2) return;
    const { ctx } = this;
    const [ax, ay] = this.toScreen(item.ax, item.ay);
    const [bx, by] = this.toScreen(item.bx, item.by);
    const len = Math.hypot(bx - ax, by - ay) || 1;
    // Across the wall, from its centre line toward its exterior (its left).
    const [nx, ny] = [(by - ay) / len, -(bx - ax) / len];
    const total = type.layers.reduce((s, l) => s + l.thickness, 0) || 1;
    ctx.strokeStyle = css('--plan-bg');
    ctx.lineWidth = 1;
    ctx.setLineDash([]);
    ctx.beginPath();
    let from = 0;
    for (const layer of type.layers.slice(0, -1)) {
      from += layer.thickness;
      const off = (0.5 - from / total) * item.thickness * this.scale;
      ctx.moveTo(ax + nx * off, ay + ny * off);
      ctx.lineTo(bx + nx * off, by + ny * off);
    }
    ctx.stroke();
  }

  private wall(
    wall: { ax: number; ay: number; bx: number; by: number; thickness: number; curtain?: boolean; ticks?: number[]; arc?: Point[]; outline?: Point[] },
    colour: string,
    pattern: string | null,
  ): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(wall.ax, wall.ay);
    const [bx, by] = this.toScreen(wall.bx, wall.by);
    const width = Math.max(this.least(2), wall.thickness * this.scale);
    if (wall.arc?.length) {
      // A curved wall: its arc, as thick as the wall.
      ctx.strokeStyle = colour;
      ctx.lineCap = 'butt';
      ctx.lineJoin = 'round';
      ctx.lineWidth = width;
      ctx.beginPath();
      wall.arc.forEach((p, i) => {
        const [x, y] = this.toScreen(p.x, p.y);
        if (i) ctx.lineTo(x, y);
        else ctx.moveTo(x, y);
      });
      ctx.stroke();
      ctx.lineJoin = 'miter';
      return;
    }
    if (wall.curtain) {
      // A curtain wall: a fine line of glass, with a tick across it at each mullion.
      const len = Math.hypot(bx - ax, by - ay) || 1;
      const ux = (bx - ax) / len;
      const uy = (by - ay) / len;
      const half = Math.max(4, width / 2 + 2);
      ctx.strokeStyle = colour;
      ctx.lineCap = 'butt';
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(bx, by);
      for (const t of wall.ticks ?? []) {
        const x = ax + ux * t * this.scale;
        const y = ay + uy * t * this.scale;
        ctx.moveTo(x - uy * half, y + ux * half);
        ctx.lineTo(x + uy * half, y - ux * half);
      }
      ctx.stroke();
      return;
    }
    if (wall.outline?.length && width >= 3) {
      // A wall mitred with another: drawn by its corners, so the corner comes to a point at any angle.
      const trace = () => {
        ctx.beginPath();
        wall.outline!.forEach((p, i) => {
          const [x, y] = this.toScreen(p.x, p.y);
          if (i) ctx.lineTo(x, y);
          else ctx.moveTo(x, y);
        });
        ctx.closePath();
      };
      if (this.ruleLine === 'dashed') {
        // A rule asks for dashed lines: the wall's outline, dashed, in place of its solid body.
        trace();
        ctx.strokeStyle = colour;
        ctx.lineWidth = 1.5;
        ctx.stroke();
        return;
      }
      trace();
      ctx.fillStyle = colour;
      ctx.fill();
      if (!pattern || pattern === 'solid' || width < 7) return;
      // Cleared inside its outline, then the pattern over the clearing.
      ctx.save();
      trace();
      ctx.clip();
      ctx.fillStyle = css('--plan-bg');
      ctx.fill();
      const fill = this.pattern(pattern, colour);
      if (fill) {
        ctx.fillStyle = fill;
        ctx.fill();
      }
      ctx.strokeStyle = colour;
      ctx.lineWidth = 2.5;
      ctx.lineJoin = 'miter';
      ctx.stroke();
      ctx.restore();
      return;
    }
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
    if (!pattern || pattern === 'solid' || width < 7) return;
    // An outline, cleared inside, then the pattern over the clearing.
    stroke(css('--plan-bg'), width - 2.5);
    const fill = this.pattern(pattern, colour);
    if (fill) stroke(fill, width - 2.5);
  }

  /** A filled floor or room, or the dashed outline of a roof or ceiling. */
  /** The legend of a colour-fill plan, in the corner of the view. */
  private legend(): void {
    const { ctx } = this;
    const rows = fillLegend(this.store.project, this.store.activeLevelId, this.view.colourFill);
    if (!rows.length) return;
    const title = { name: 'Rooms by name', department: 'Rooms by department', area: 'Rooms by area' }[this.view.colourFill as 'name'];
    ctx.font = '11px system-ui, sans-serif';
    const width = Math.max(ctx.measureText(title).width + 10, ...rows.map(([v]) => ctx.measureText(v).width + 34)) + 12;
    const [x, y] = [12, 12];
    ctx.fillStyle = css('--panel');
    ctx.strokeStyle = css('--line');
    ctx.lineWidth = 1;
    ctx.setLineDash([]);
    ctx.fillRect(x, y, width, 24 + rows.length * 16);
    ctx.strokeRect(x, y, width, 24 + rows.length * 16);
    ctx.fillStyle = css('--text');
    ctx.font = '600 11px system-ui, sans-serif';
    ctx.fillText(title, x + 8, y + 15);
    ctx.font = '11px system-ui, sans-serif';
    rows.forEach(([value, colour], i) => {
      ctx.fillStyle = colour;
      ctx.fillRect(x + 8, y + 23 + i * 16, 16, 11);
      ctx.strokeRect(x + 8, y + 23 + i * 16, 16, 11);
      ctx.fillStyle = css('--text');
      ctx.fillText(value, x + 30, y + 32 + i * 16);
    });
  }

  /** Drafting: a detail line, a hatched or masking region, or a revision cloud. */
  /** The ground: its triangles faintly, and each point with its height. */
  private topo(points: Point[], heights: number[], triangles: [number, number, number][], lit: boolean): void {
    const { ctx } = this;
    const screen = points.map((p) => this.toScreen(p.x, p.y));
    ctx.beginPath();
    for (const [a, b, c] of triangles) {
      ctx.moveTo(...screen[a]);
      ctx.lineTo(...screen[b]);
      ctx.lineTo(...screen[c]);
      ctx.closePath();
    }
    ctx.fillStyle = css('--topo');
    ctx.globalAlpha = lit ? 0.3 : 0.14;
    ctx.fill();
    ctx.globalAlpha = lit ? 0.9 : 0.45;
    ctx.strokeStyle = css(lit ? '--accent' : '--topo');
    ctx.lineWidth = 0.75;
    ctx.stroke();
    // Contour lines: where the ground is at each whole step of height.
    const [low, high] = [Math.min(...heights), Math.max(...heights)];
    const step = [0.1, 0.25, 0.5, 1, 2, 5, 10].find((s) => (high - low) / s <= 12) ?? 20;
    if (high - low > step / 2) {
      ctx.beginPath();
      for (let z = Math.ceil(low / step) * step; z < high; z += step) {
        for (const tri of triangles) {
          const cross: [number, number][] = [];
          for (let k = 0; k < 3; k++) {
            const [i, j] = [tri[k], tri[(k + 1) % 3]];
            const [hi, hj] = [heights[i], heights[j]];
            if (hi < z !== hj < z) {
              const t = (z - hi) / (hj - hi);
              cross.push([screen[i][0] + (screen[j][0] - screen[i][0]) * t, screen[i][1] + (screen[j][1] - screen[i][1]) * t]);
            }
          }
          if (cross.length === 2) {
            ctx.moveTo(...cross[0]);
            ctx.lineTo(...cross[1]);
          }
        }
      }
      ctx.lineWidth = 1;
      ctx.globalAlpha = 0.8;
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    ctx.fillStyle = css('--topo');
    ctx.font = '10px system-ui, sans-serif';
    screen.forEach(([x, y], i) => {
      ctx.fillRect(x - 2, y - 2, 4, 4);
      ctx.fillText(`${heights[i] >= 0 ? '+' : ''}${Math.round((heights[i] ?? 0) * 1000)}`, x + 5, y - 4);
    });
  }

  private detail(shape: 'line' | 'region' | 'mask' | 'cloud' | 'property' | 'subregion' | 'callout' | 'separator' | 'model' | 'refplane' | 'north' | 'insulation' | 'symbol', points: Point[], style: string, lit: boolean): void {
    const { ctx } = this;
    const screen = points.map((p) => this.toScreen(p.x, p.y));
    const trace = (closed: boolean) => {
      ctx.beginPath();
      screen.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
      if (closed) ctx.closePath();
    };
    ctx.lineWidth = lit ? 2 : 1.25;
    if (shape === 'insulation') {
      // Batt insulation: a band of loops along the line, 100 mm wide.
      ctx.strokeStyle = css(lit ? '--accent' : '--detail');
      ctx.setLineDash([]);
      ctx.lineWidth = 1;
      const half = Math.max(3, 0.05 * this.scale);
      ctx.beginPath();
      for (let i = 0; i + 1 < screen.length; i++) {
        const [[x0, y0], [x1, y1]] = [screen[i], screen[i + 1]];
        const len = Math.hypot(x1 - x0, y1 - y0) || 1;
        const [ux, uy] = [(x1 - x0) / len, (y1 - y0) / len];
        const loops = Math.max(1, Math.round(len / (half * 2)));
        ctx.moveTo(x0 - uy * half, y0 + ux * half);
        for (let k = 0; k < loops; k++) {
          // Each loop swings across the band and back.
          const side = k % 2 ? 1 : -1;
          const [mx, my] = [x0 + ux * (len * (k + 0.5)) / loops, y0 + uy * (len * (k + 0.5)) / loops];
          const [ex, ey] = [x0 + ux * (len * (k + 1)) / loops, y0 + uy * (len * (k + 1)) / loops];
          ctx.quadraticCurveTo(mx + uy * half * 3 * side, my - ux * half * 3 * side, ex + uy * half * side, ey - ux * half * side);
        }
      }
      ctx.stroke();
      return;
    }
    if (shape === 'symbol') {
      // A drafting symbol from its foot to its tip: a break line, a centre line, a level mark, a slope or an arrow.
      const [[x0, y0], [x1, y1]] = [screen[0], screen[screen.length - 1]];
      const len = Math.hypot(x1 - x0, y1 - y0) || 1;
      const [ux, uy] = [(x1 - x0) / len, (y1 - y0) / len];
      ctx.strokeStyle = ctx.fillStyle = css(lit ? '--accent' : '--text');
      ctx.setLineDash([]);
      ctx.lineWidth = 1.25;
      const head = (x: number, y: number) => {
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(x - ux * 11 - uy * 4.5, y - uy * 11 + ux * 4.5);
        ctx.lineTo(x - ux * 11 + uy * 4.5, y - uy * 11 - ux * 4.5);
        ctx.closePath();
        ctx.fill();
      };
      const at = (along: number, across = 0): [number, number] => [x0 + ux * along - uy * across, y0 + uy * along + ux * across];
      ctx.beginPath();
      if (style === 'centre') {
        // Long and short dashes, with CL at its tip.
        ctx.setLineDash([14, 4, 3, 4]);
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.font = '700 11px system-ui, sans-serif';
        ctx.textAlign = 'center';
        ctx.fillText('CL', x1 + ux * 12, y1 + uy * 12 + 4);
        ctx.textAlign = 'left';
      } else if (style === 'level') {
        // A level mark: a filled triangle standing on its foot, and a shelf to its tip.
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(x0, y0);
        ctx.lineTo(...at(-6, 10));
        ctx.lineTo(...at(6, 10));
        ctx.closePath();
        ctx.fill();
      } else if (style === 'slope') {
        // An arrow the way it falls, with a small right triangle over its middle.
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
        ctx.moveTo(...at(len / 2 - 10, 5));
        ctx.lineTo(...at(len / 2 + 10, 5));
        ctx.lineTo(...at(len / 2 - 10, 11));
        ctx.closePath();
        ctx.stroke();
        head(x1, y1);
      } else if (style === 'arrow') {
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
        ctx.stroke();
        head(x1, y1);
      } else if (style.startsWith('own:')) {
        // A symbol of the project's own: its lines, as long as from foot to tip.
        const own = this.store.project.symbols?.find((x) => `own:${x.id}` === style);
        for (let i = 0; own && i + 3 < own.lines.length; i += 4) {
          ctx.moveTo(...at(own.lines[i] * len, own.lines[i + 1] * len));
          ctx.lineTo(...at(own.lines[i + 2] * len, own.lines[i + 3] * len));
        }
        ctx.stroke();
      } else if (style === 'steel' || style === 'timber' || style === 'block') {
        // A detail component, as long as the symbol and a third as deep: a steel I section, a timber
        // section with its cross, or a masonry unit with its hatch.
        const d = len / 3;
        const box = (a0: number, a1: number, c0: number, c1: number) => {
          ctx.moveTo(...at(a0, c0));
          ctx.lineTo(...at(a1, c0));
          ctx.lineTo(...at(a1, c1));
          ctx.lineTo(...at(a0, c1));
          ctx.closePath();
        };
        if (style === 'steel') {
          const t = Math.max(1.5, d / 8);
          box(0, len, -d / 2, -d / 2 + t);
          box(0, len, d / 2 - t, d / 2);
          box(len / 2 - t / 2, len / 2 + t / 2, -d / 2 + t, d / 2 - t);
          ctx.fill();
        } else {
          box(0, len, -d / 2, d / 2);
          if (style === 'timber') {
            ctx.moveTo(...at(0, -d / 2));
            ctx.lineTo(...at(len, d / 2));
            ctx.moveTo(...at(0, d / 2));
            ctx.lineTo(...at(len, -d / 2));
          } else {
            for (let x = d / 2; x < len + d / 2; x += Math.max(5, d / 2)) {
              ctx.moveTo(...at(Math.min(x, len), x > len ? -d / 2 + (x - len) : -d / 2));
              ctx.lineTo(...at(Math.max(x - d, 0), x - d < 0 ? d / 2 + (x - d) : d / 2));
            }
          }
          ctx.stroke();
        }
      } else {
        // A break line: straight, with a zigzag at its middle.
        ctx.moveTo(x0, y0);
        ctx.lineTo(...at(len / 2 - 8));
        ctx.lineTo(...at(len / 2 - 3, 8));
        ctx.lineTo(...at(len / 2 + 3, -8));
        ctx.lineTo(...at(len / 2 + 8));
        ctx.lineTo(x1, y1);
        ctx.stroke();
      }
      return;
    }
    if (shape === 'north') {
      // A north arrow: a circle at its foot, an arrow to its tip, and an N beyond.
      const [[x0, y0], [x1, y1]] = [screen[0], screen[screen.length - 1]];
      const len = Math.hypot(x1 - x0, y1 - y0) || 1;
      const [ux, uy] = [(x1 - x0) / len, (y1 - y0) / len];
      ctx.strokeStyle = ctx.fillStyle = css(lit ? '--accent' : '--text');
      ctx.setLineDash([]);
      ctx.lineWidth = 1.25;
      ctx.beginPath();
      ctx.arc(x0, y0, len / 2, 0, Math.PI * 2);
      ctx.moveTo(x0 - ux * len * 0.5, y0 - uy * len * 0.5);
      ctx.lineTo(x1, y1);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x1 - ux * 14 - uy * 6, y1 - uy * 14 + ux * 6);
      ctx.lineTo(x1 - ux * 14 + uy * 6, y1 - uy * 14 - ux * 6);
      ctx.closePath();
      ctx.fill();
      ctx.font = '700 13px system-ui, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText('N', x1 + ux * 12, y1 + uy * 12 + 5);
      ctx.textAlign = 'left';
      return;
    }
    if (shape === 'model' || shape === 'refplane') {
      // A model line is part of the building: heavier. A reference plane is a green dashed guide with its name.
      ctx.strokeStyle = ctx.fillStyle = css(lit ? '--accent' : shape === 'model' ? '--wall' : '--gridline');
      ctx.lineWidth = shape === 'model' ? (lit ? 2.5 : 2) : 1;
      ctx.setLineDash(shape === 'model' ? [] : [8, 4]);
      trace(false);
      ctx.stroke();
      ctx.setLineDash([]);
      if (shape === 'refplane' && style) {
        ctx.font = '10px system-ui, sans-serif';
        ctx.fillText(style, screen[0][0] + 4, screen[0][1] - 4);
      }
      return;
    }
    if (shape === 'line' || shape === 'separator') {
      ctx.strokeStyle = css(lit ? '--accent' : shape === 'separator' ? '--room' : '--detail');
      ctx.setLineDash(shape === 'separator' ? [10, 3, 2, 3] : style === 'dashed' ? [7, 4] : style === 'centre' ? [14, 4, 3, 4] : []);
      trace(false);
      ctx.stroke();
      ctx.setLineDash([]);
      return;
    }
    if (shape === 'subregion') {
      // An area of the ground with its own surface: a grey wash inside a fine outline.
      trace(true);
      ctx.globalAlpha = 0.25;
      ctx.fillStyle = css('--subregion');
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.strokeStyle = css(lit ? '--accent' : '--subregion');
      ctx.stroke();
      return;
    }
    if (shape === 'property' || shape === 'callout') {
      // A property line: long dash, two short. A callout: a dashed frame.
      ctx.strokeStyle = css(lit ? '--accent' : shape === 'property' ? '--property' : '--annotation');
      ctx.setLineDash(shape === 'property' ? [16, 4, 3, 4, 3, 4] : [6, 4]);
      trace(true);
      ctx.stroke();
      ctx.setLineDash([]);
      if (shape === 'callout' && style) {
        const [x, y] = screen.reduce((m, p) => (p[1] < m[1] ? p : m));
        ctx.fillStyle = ctx.strokeStyle;
        ctx.font = '600 11px system-ui, sans-serif';
        ctx.fillText(style, x + 4, y - 5);
      }
      return;
    }
    if (shape === 'cloud') {
      // Scallops along each edge, bulging outward.
      ctx.strokeStyle = css(lit ? '--accent' : '--cloud');
      const area = screen.reduce((sum, [x, y], i) => sum + x * screen[(i + 1) % screen.length][1] - screen[(i + 1) % screen.length][0] * y, 0);
      ctx.beginPath();
      screen.forEach(([x1, y1], i) => {
        const [x2, y2] = screen[(i + 1) % screen.length];
        const len = Math.hypot(x2 - x1, y2 - y1);
        const bumps = Math.max(1, Math.round(len / 16));
        const angle = Math.atan2(y2 - y1, x2 - x1);
        for (let b = 0; b < bumps; b++) {
          const t = (b + 0.5) / bumps;
          ctx.arc(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, len / bumps / 2, angle + Math.PI, angle, area < 0);
        }
      });
      ctx.closePath();
      ctx.stroke();
      return;
    }
    trace(true);
    if (shape === 'mask') {
      ctx.fillStyle = css('--plan-bg');
      ctx.fill();
      ctx.strokeStyle = css(lit ? '--accent' : '--mask');
      ctx.setLineDash(lit ? [] : [3, 3]);
      ctx.stroke();
      ctx.setLineDash([]);
      return;
    }
    ctx.strokeStyle = css(lit ? '--accent' : '--region');
    if (style === 'solid') {
      ctx.fillStyle = css('--region');
      ctx.globalAlpha = 0.45;
      ctx.fill();
      ctx.globalAlpha = 1;
    } else {
      // Hatch lines, clipped to the region.
      const xs = screen.map(([x]) => x);
      const ys = screen.map(([, y]) => y);
      const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      ctx.save();
      ctx.clip();
      ctx.lineWidth = 0.75;
      ctx.beginPath();
      for (let d = x0 - (y1 - y0); d < x1; d += 8) {
        ctx.moveTo(d, y1);
        ctx.lineTo(d + (y1 - y0), y0);
        if (style === 'cross') {
          ctx.moveTo(d, y0);
          ctx.lineTo(d + (y1 - y0), y1);
        }
      }
      ctx.stroke();
      ctx.restore();
      trace(true);
      ctx.lineWidth = lit ? 2 : 1.25;
    }
    ctx.stroke();
  }

  private area(points: Point[], kind: AreaTool | 'void', lit: boolean, closed: boolean, fill?: string): void {
    const { ctx } = this;
    ctx.beginPath();
    points.forEach((p, i) => {
      const [x, y] = this.toScreen(p.x, p.y);
      if (i) ctx.lineTo(x, y);
      else ctx.moveTo(x, y);
    });
    if (closed) ctx.closePath();
    const filled = kind === 'floor' || kind === 'room' || kind === 'extrusion' || kind === 'void';
    ctx.fillStyle = fill ?? css(`--${kind}`);
    ctx.globalAlpha = fill ? (lit ? 0.9 : 0.7) : lit ? 0.5 : 0.28;
    if (filled || lit) ctx.fill();
    ctx.globalAlpha = 1;
    ctx.strokeStyle = css(lit ? '--accent' : `--${kind}`);
    ctx.lineWidth = lit ? 2 : 1.25;
    ctx.setLineDash(kind === 'roof' ? [8, 5] : kind === 'ceiling' ? [2, 4] : kind === 'void' ? [4, 3] : []);
    ctx.stroke();
    ctx.setLineDash([]);
    if (kind === 'shaft' && closed && points.length >= 3) {
      // An opening is shown the drafting way: crossed from its first corner and the one after to the corners opposite.
      const half = Math.floor(points.length / 2);
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (const i of [0, 1]) {
        const [x0, y0] = this.toScreen(points[i].x, points[i].y);
        const far = points[(i + half) % points.length];
        const [x1, y1] = this.toScreen(far.x, far.y);
        ctx.moveTo(x0, y0);
        ctx.lineTo(x1, y1);
      }
      ctx.stroke();
    }
  }

  /** A room's name and area at its middle. */
  private roomLabel(name: string, area: number, mx: number, my: number): void {
    const { ctx } = this;
    // From far away a small room has no space for its name, and the names would lie on each other.
    const side = Math.sqrt(area) * this.scale;
    if (!this.paper && (side < 30 || name.length * 6.5 > side * 2.5)) return;
    const [x, y] = this.toScreen(mx, my);
    ctx.textAlign = 'center';
    ctx.fillStyle = css('--text');
    ctx.font = '600 12px system-ui, sans-serif';
    ctx.fillText(name, x, y - 2);
    ctx.font = '11px system-ui, sans-serif';
    ctx.fillText(`${area.toFixed(1)} m²`, x, y + 12);
    ctx.textAlign = 'left';
  }

  /** A column turned from the plan's axes. */
  private columnTurned(c: { x: number; y: number; width: number; depth: number; rotation: number }, lit: boolean): void {
    const { ctx } = this;
    const [sx, sy] = this.toScreen(c.x, c.y);
    const w = Math.max(this.least(4), c.width * this.scale);
    const d = Math.max(this.least(4), c.depth * this.scale);
    ctx.save();
    ctx.translate(sx, sy);
    ctx.rotate((c.rotation * Math.PI) / 180);
    ctx.fillStyle = css(lit ? '--accent' : '--wall');
    ctx.fillRect(-w / 2, -d / 2, w, d);
    ctx.restore();
  }

  /** The least size something small is drawn at, so that it stays visible. Smaller from far away, where the pieces would run into each other. */
  private least(px: number): number {
    return this.paper || this.scale >= 8 ? px : Math.max(0.6, (px * this.scale) / 8);
  }

  private column(x: number, y: number, width: number, depth: number, lit: boolean): void {
    const { ctx } = this;
    const [sx, sy] = this.toScreen(x, y);
    const w = Math.max(this.least(4), width * this.scale);
    const d = Math.max(this.least(4), depth * this.scale);
    ctx.fillStyle = css(lit ? '--accent' : '--wall');
    ctx.fillRect(sx - w / 2, sy - d / 2, w, d);
  }

  /** A beam (dashed, overhead), a duct (its width, with a centre line) or a pipe (a heavy line). */
  private member(m: { role: string; ax: number; ay: number; bx: number; by: number; width: number }, lit: boolean): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(m.ax, m.ay);
    const [bx, by] = this.toScreen(m.bx, m.by);
    const length = Math.hypot(bx - ax, by - ay);
    const half = Math.max(this.least(1.5), (m.width * this.scale) / 2);
    ctx.save();
    ctx.translate(ax, ay);
    ctx.rotate(Math.atan2(by - ay, bx - ax));
    ctx.strokeStyle = css(lit ? '--accent' : m.role === 'beam' || m.role === 'strip' || m.role === 'brace' ? '--wall' : '--service');
    ctx.lineCap = 'butt';
    ctx.beginPath();
    if (m.role === 'pipe' || m.role === 'conduit') {
      ctx.lineWidth = Math.max(this.least(m.role === 'pipe' ? 2.5 : 1.5), half * 2);
      ctx.moveTo(0, 0);
      ctx.lineTo(length, 0);
    } else {
      ctx.lineWidth = lit ? 1.75 : 1.1;
      ctx.setLineDash(m.role === 'beam' ? [9, 4] : m.role === 'strip' ? [3, 3] : m.role === 'brace' ? [9, 3, 2, 3] : []);
      ctx.rect(0, -half, length, half * 2);
      if (m.role === 'tray') {
        // A ladder: rungs across it.
        for (let x = 0; x <= length; x += Math.max(8, half * 2)) {
          ctx.moveTo(x, -half);
          ctx.lineTo(x, half);
        }
      }
      if (m.role === 'duct') {
        ctx.moveTo(0, 0);
        ctx.lineTo(length, 0);
      }
    }
    ctx.stroke();
    ctx.restore();
  }

  /** A footing: a dashed outline, since it is under the floor. */
  private footing(x: number, y: number, width: number, depth: number, lit: boolean): void {
    const { ctx } = this;
    const [sx, sy] = this.toScreen(x, y);
    const w = width * this.scale;
    const d = depth * this.scale;
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineWidth = lit ? 1.75 : 1;
    ctx.setLineDash([5, 4]);
    ctx.strokeRect(sx - w / 2, sy - d / 2, w, d);
    ctx.setLineDash([]);
  }

  /** A section line: its name at each end, with arrows the way the view looks (to the left of its direction). */
  private section(s: { ax: number; ay: number; bx: number; by: number; name: string }, lit: boolean): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(s.ax, s.ay);
    const [bx, by] = this.toScreen(s.bx, s.by);
    const len = Math.hypot(bx - ax, by - ay) || 1;
    // To the left of the line's direction, on screen.
    const nx = (by - ay) / len;
    const ny = -(bx - ax) / len;
    const colour = css(lit ? '--accent' : '--section');
    ctx.strokeStyle = colour;
    ctx.fillStyle = colour;
    ctx.lineWidth = lit ? 2 : 1.25;
    ctx.lineCap = 'butt';
    ctx.setLineDash([16, 5, 3, 5]);
    ctx.beginPath();
    ctx.moveTo(ax, ay);
    ctx.lineTo(bx, by);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.font = '600 11px system-ui, sans-serif';
    ctx.textAlign = 'center';
    for (const [x, y] of [[ax, ay], [bx, by]]) {
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x + nx * 16, y + ny * 16);
      ctx.stroke();
      // An arrow head at the end of each tail.
      const tx = x + nx * 16;
      const ty = y + ny * 16;
      ctx.beginPath();
      ctx.moveTo(tx + nx * 7, ty + ny * 7);
      ctx.lineTo(tx - ny * 4, ty + nx * 4);
      ctx.lineTo(tx + ny * 4, ty - nx * 4);
      ctx.fill();
      ctx.fillText(s.name, x - nx * 12, y - ny * 12 + 4);
    }
    ctx.textAlign = 'left';
  }

  /** A component: its outline in plan, its back edge drawn heavy to show which way it faces. */
  private component(c: { x: number; y: number; rotation: number; width: number; depth: number; label: string; lines?: [number, number][][] }, lit: boolean): void {
    const { ctx } = this;
    const [x, y] = this.toScreen(c.x, c.y);
    const w = c.width * this.scale;
    const d = c.depth * this.scale;
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate((c.rotation * Math.PI) / 180);
    ctx.fillStyle = css('--component');
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineWidth = lit ? 1.5 : 0.8;
    // Seen from above, each piece over those below it.
    for (const line of c.lines?.length ? c.lines : [[[-c.width / 2, -c.depth / 2], [c.width / 2, -c.depth / 2], [c.width / 2, c.depth / 2], [-c.width / 2, c.depth / 2]]]) {
      ctx.beginPath();
      line.forEach(([px, py], i) => (i ? ctx.lineTo(px * this.scale, py * this.scale) : ctx.moveTo(px * this.scale, py * this.scale)));
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
    }
    if (w > 90 && lit && c.label) {
      ctx.fillStyle = css(lit ? '--accent' : '--muted');
      ctx.font = '10px system-ui, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(c.label, 0, 4);
      ctx.textAlign = 'left';
    }
    ctx.restore();
  }

  /** A stair: its outline, a line per tread, and an arrow pointing up the flight. */
  private stair(s: { ax: number; ay: number; bx: number; by: number; width: number; treads: Point[][] | number }, lit: boolean): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(s.ax, s.ay);
    const [bx, by] = this.toScreen(s.bx, s.by);
    const length = Math.hypot(bx - ax, by - ay);
    const half = (s.width * this.scale) / 2;
    ctx.strokeStyle = css(lit ? '--accent' : '--wall');
    ctx.lineWidth = lit ? 1.75 : 1;
    ctx.lineCap = 'butt';
    if (Array.isArray(s.treads)) {
      // Every step and landing, as the core laid them out.
      ctx.fillStyle = css('--plan-bg');
      ctx.beginPath();
      for (const tread of s.treads) {
        tread.forEach((p, i) => {
          const [x, y] = this.toScreen(p.x, p.y);
          if (i) ctx.lineTo(x, y);
          else ctx.moveTo(x, y);
        });
        ctx.closePath();
      }
      ctx.fill();
      ctx.stroke();
    }
    ctx.save();
    ctx.translate(ax, ay);
    ctx.rotate(Math.atan2(by - ay, bx - ax));
    ctx.beginPath();
    if (!Array.isArray(s.treads)) {
      // The tool's preview: a straight flight.
      ctx.rect(0, -half, length, half * 2);
      for (let i = 1; i < s.treads; i++) {
        const x = (length * i) / s.treads;
        ctx.moveTo(x, -half);
        ctx.lineTo(x, half);
      }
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
  private railing(r: { ax: number; ay: number; bx: number; by: number }, lit: boolean): void {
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
  private ramp(r: { ax: number; ay: number; bx: number; by: number; width: number; landing?: number[] }, lit: boolean): void {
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
    // A level landing: a line across at each of its ends.
    for (const at of r.landing ?? []) {
      ctx.moveTo(at * this.scale, -half);
      ctx.lineTo(at * this.scale, half);
    }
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
  private gridLine(g: { ax: number; ay: number; bx: number; by: number; label: string }, lit: boolean): void {
    const { ctx } = this;
    const [x1, y1] = this.toScreen(g.ax, g.ay);
    const [x2, y2] = this.toScreen(g.bx, g.by);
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
    ctx.fillText(g.label, bubbleX, bubbleY + 0.5);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'alphabetic';
  }

  /** A dimension: witness lines out from the two points, a ticked line between them, the length above it. */
  private dimension(
    d: { ax: number; ay: number; bx: number; by: number; px: number; py: number; qx: number; qy: number; millimetres: number; kind?: string; text?: string; radius?: number; start?: number; sweep?: number },
    lit: boolean,
  ): void {
    const { ctx } = this;
    const [ax, ay] = this.toScreen(d.ax, d.ay);
    const [bx, by] = this.toScreen(d.bx, d.by);
    if (d.kind === 'angular' || d.kind === 'spot' || d.kind === 'coord' || d.kind === 'radial' || d.kind === 'diameter') {
      const colour = css(lit ? '--accent' : '--annotation');
      ctx.strokeStyle = ctx.fillStyle = colour;
      ctx.lineWidth = lit ? 1.5 : 1;
      ctx.setLineDash([]);
      ctx.font = '11px system-ui, sans-serif';
      ctx.beginPath();
      if (d.kind === 'angular') {
        // The two arms, lightly, and the arc between them with its angle.
        const r = (d.radius ?? 0.8) * this.scale;
        const [start, sweep] = [d.start ?? 0, d.sweep ?? 0];
        const arm = Math.max(r + 8, Math.hypot(bx - ax, by - ay));
        for (const a of [start, start + sweep]) {
          ctx.moveTo(ax, ay);
          ctx.lineTo(ax + Math.cos(a) * arm, ay + Math.sin(a) * arm);
        }
        ctx.moveTo(ax + Math.cos(start) * r, ay + Math.sin(start) * r);
        ctx.arc(ax, ay, r, start, start + sweep, sweep < 0);
        ctx.stroke();
        const mid = start + sweep / 2;
        ctx.textAlign = 'center';
        ctx.fillText(d.text ?? '', ax + Math.cos(mid) * (r + 14), ay + Math.sin(mid) * (r + 14) + 4);
      } else if (d.kind === 'radial' || d.kind === 'diameter') {
        // From the centre to the circle, with an arrow at the circle.
        const len = Math.hypot(bx - ax, by - ay) || 1;
        const [ux, uy] = [(bx - ax) / len, (by - ay) / len];
        ctx.moveTo(ax - 4, ay);
        ctx.lineTo(ax + 4, ay);
        ctx.moveTo(ax, ay - 4);
        ctx.lineTo(ax, ay + 4);
        ctx.moveTo(ax, ay);
        ctx.lineTo(bx, by);
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(bx, by);
        ctx.lineTo(bx - ux * 9 - uy * 3.5, by - uy * 9 + ux * 3.5);
        ctx.lineTo(bx - ux * 9 + uy * 3.5, by - uy * 9 - ux * 3.5);
        ctx.closePath();
        ctx.fill();
        ctx.textAlign = 'center';
        ctx.fillText(d.text ?? '', (ax + bx) / 2 - uy * 10, (ay + by) / 2 + ux * 10 + 4);
      } else {
        // A spot elevation: a target at the point, a leader, and the height on a shelf.
        ctx.arc(ax, ay, 4, 0, Math.PI * 2);
        ctx.moveTo(ax - 6, ay);
        ctx.lineTo(ax + 6, ay);
        ctx.moveTo(ax, ay - 6);
        ctx.lineTo(ax, ay + 6);
        ctx.moveTo(ax, ay);
        ctx.lineTo(bx, by);
        const width = ctx.measureText(d.text ?? '').width + 6;
        ctx.lineTo(bx + width, by);
        ctx.stroke();
        ctx.textAlign = 'left';
        ctx.fillText(d.text ?? '', bx + 3, by - 4);
      }
      ctx.textAlign = 'left';
      return;
    }
    const [px, py] = this.toScreen(d.px, d.py);
    const [qx, qy] = this.toScreen(d.qx, d.qy);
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
    ctx.fillText(String(d.millimetres), 0, -4);
    ctx.restore();
    ctx.textAlign = 'left';
  }

  /** A text note's leader: a line from the text to an arrow at the point it is about. */
  private leader(x: number, y: number, to: Point, lit: boolean): void {
    const { ctx } = this;
    const [fx, fy] = this.toScreen(x, y);
    const [tx, ty] = this.toScreen(to.x, to.y);
    const len = Math.hypot(tx - fx, ty - fy) || 1;
    const [ux, uy] = [(tx - fx) / len, (ty - fy) / len];
    ctx.strokeStyle = ctx.fillStyle = css(lit ? '--accent' : '--annotation');
    ctx.lineWidth = 1;
    ctx.setLineDash([]);
    ctx.beginPath();
    ctx.moveTo(fx - 3, fy + 3);
    ctx.lineTo(tx, ty);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(tx, ty);
    ctx.lineTo(tx - ux * 9 - uy * 3.5, ty - uy * 9 + ux * 3.5);
    ctx.lineTo(tx - ux * 9 + uy * 3.5, ty - uy * 9 - ux * 3.5);
    ctx.closePath();
    ctx.fill();
  }

  /** A tag: a boxed name with a leader to the element it names. Sized by the rule the core picks it by. */
  private tag(tag: { x: number; y: number; label: string; tx: number; ty: number; shape?: string }, lit: boolean): void {
    const { ctx } = this;
    const w = tag.label.length * 6.2 + 12;
    const h = 18;
    const [sx, sy] = this.toScreen(tag.x, tag.y);
    const [tx, ty] = this.toScreen(tag.tx, tag.ty);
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
    // Its outline: a box, a box with round ends, or one with pointed ends.
    ctx.beginPath();
    if (tag.shape === 'round') {
      ctx.moveTo(sx - w / 2 + h / 2, sy - h / 2);
      ctx.lineTo(sx + w / 2 - h / 2, sy - h / 2);
      ctx.arc(sx + w / 2 - h / 2, sy, h / 2, -Math.PI / 2, Math.PI / 2);
      ctx.lineTo(sx - w / 2 + h / 2, sy + h / 2);
      ctx.arc(sx - w / 2 + h / 2, sy, h / 2, Math.PI / 2, (3 * Math.PI) / 2);
    } else if (tag.shape === 'hex') {
      ctx.moveTo(sx - w / 2 - 5, sy);
      ctx.lineTo(sx - w / 2 + 3, sy - h / 2);
      ctx.lineTo(sx + w / 2 - 3, sy - h / 2);
      ctx.lineTo(sx + w / 2 + 5, sy);
      ctx.lineTo(sx + w / 2 - 3, sy + h / 2);
      ctx.lineTo(sx - w / 2 + 3, sy + h / 2);
    } else ctx.rect(sx - w / 2, sy - h / 2, w, h);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = colour;
    ctx.font = '11px system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(tag.label, sx, sy + 0.5);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'alphabetic';
  }

  /**
   * A door or window in its wall's frame. A swing door shows its leaf open and
   * the arc it sweeps (two of each for a double door); a sliding one its two
   * panels side by side; a fixed door is a plain opening. Windows show their glass.
   */
  private opening(
    o: { kind: OpeningKind; x: number; y: number; angle: number; width: number; thickness: number; leaves: number; style: string; hingeRight: boolean; flipped: boolean },
    lit: boolean,
    ghost: boolean,
  ): void {
    const { ctx } = this;
    const [cx, cy] = this.toScreen(o.x, o.y);
    const w = o.width * this.scale;
    const t = Math.max(this.least(2), o.thickness * this.scale);
    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(o.angle);
    // The hinge on the other jamb, or the swing to the other side, is the same drawing mirrored.
    ctx.scale(o.hingeRight ? -1 : 1, o.flipped ? -1 : 1);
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
    if (o.style === 'sliding') {
      // Two panels, one behind the other, overlapping in the middle.
      ctx.moveTo(-w / 2, -t / 6);
      ctx.lineTo(w * 0.05, -t / 6);
      ctx.moveTo(-w * 0.05, t / 6);
      ctx.lineTo(w / 2, t / 6);
    } else if (o.kind === 'door' && o.style === 'swing') {
      // Each leaf open at 90° from its hinge, and its swing.
      const leaf = w / o.leaves;
      ctx.moveTo(-w / 2, t / 2);
      ctx.lineTo(-w / 2, t / 2 + leaf);
      ctx.moveTo(-w / 2 + leaf, t / 2);
      ctx.arc(-w / 2, t / 2, leaf, 0, Math.PI / 2);
      if (o.leaves === 2) {
        ctx.moveTo(w / 2, t / 2);
        ctx.lineTo(w / 2, t / 2 + leaf);
        ctx.arc(w / 2, t / 2, leaf, Math.PI / 2, Math.PI);
      }
    } else if (o.kind === 'window' && o.style !== 'void') {
      for (const y of [-t / 2, 0, t / 2]) {
        ctx.moveTo(-w / 2, y);
        ctx.lineTo(w / 2, y);
      }
      if (o.leaves === 2) {
        // The meeting stile of a pair of casements.
        ctx.moveTo(0, -t / 2);
        ctx.lineTo(0, t / 2);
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
        const type = this.openingType(tool);
        this.opening({ ...this.ghost, kind: tool, width: type.width, leaves: type.leaves, style: type.style, hingeRight: false, flipped: false }, true, true);
      }
      return;
    }
    if (tool === 'roomauto') {
      // The room the click would make, if the pointer is inside closed walls.
      const boundary = this.store.roomBoundaryAt(this.cursor);
      if (boundary) this.area(boundary, 'room', true, true);
      return;
    }
    if (tool === 'column') return this.column(this.cursor.x, this.cursor.y, 0.3, 0.3, true);
    if (tool === 'footing') return this.footing(this.cursor.x, this.cursor.y, 1, 1, true);
    if (tool === 'text' || tool === 'tag' || tool === 'paint' || isWallTool(tool)) return;
    if (tool === 'component') {
      const f = allFamilies(this.store.project).find((x) => x.id === this.store.family) ?? FAMILIES[0];
      return this.component({ x: this.cursor.x, y: this.cursor.y, rotation: 0, width: f.width, depth: f.depth, label: '' }, true);
    }
    if (isArea(tool) && (this.areaShape === 'polygon' || this.areaShape === 'circle') && this.poly.length === 1) {
      const centre = this.poly[0];
      if (Math.hypot(this.cursor.x - centre.x, this.cursor.y - centre.y) > 0.05) {
        this.area(regularPolygon(centre, this.cursor, this.sketchSides()), tool, true, true);
      }
    } else if (isArea(tool) && this.areaShape === 'rect' && this.poly.length === 1) {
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

/**
 * The points of an arc from `a` to `b` that passes through `through`, as short chords: `a` itself is left
 * out and `b` is the last. Three points in a line give the straight edge.
 */
export function arcThrough(a: Point, through: Point, b: Point): Point[] {
  const d = 2 * (a.x * (through.y - b.y) + through.x * (b.y - a.y) + b.x * (a.y - through.y));
  if (Math.abs(d) < 1e-9) return [b];
  const sq = (p: Point) => p.x * p.x + p.y * p.y;
  const cx = (sq(a) * (through.y - b.y) + sq(through) * (b.y - a.y) + sq(b) * (a.y - through.y)) / d;
  const cy = (sq(a) * (b.x - through.x) + sq(through) * (a.x - b.x) + sq(b) * (through.x - a.x)) / d;
  const r = Math.hypot(a.x - cx, a.y - cy);
  if (!Number.isFinite(r) || r > 1e5) return [b];
  const angle = (p: Point) => Math.atan2(p.y - cy, p.x - cx);
  const turn = (from: number, to: number) => (((to - from) % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  const a0 = angle(a);
  // Round the way that passes the middle point.
  let sweep = turn(a0, angle(b));
  if (turn(a0, angle(through)) > sweep) sweep -= 2 * Math.PI;
  const steps = Math.max(2, Math.ceil(Math.abs(sweep) / (Math.PI / 12)));
  const out: Point[] = [];
  for (let i = 1; i < steps; i++) out.push({ x: cx + r * Math.cos(a0 + (sweep * i) / steps), y: cy + r * Math.sin(a0 + (sweep * i) / steps) });
  out.push(b);
  return out;
}

/** The box round a plan item in plan metres. Null for what has no size of its own there. */
function reachOf(item: PlanItem): [number, number, number, number] | null {
  let points: [number, number][];
  let round = 0;
  switch (item.t) {
    case 'area':
      points = item.points.map((p) => [p.x, p.y]);
      break;
    case 'wall':
      points = [[item.ax, item.ay], [item.bx, item.by], ...item.arc.map((p): [number, number] => [p.x, p.y]), ...(item.outline ?? []).map((p): [number, number] => [p.x, p.y])];
      round = item.thickness + (item.lean ?? 0) + 0.3;
      break;
    case 'wallBelow':
    case 'member':
    case 'stair':
    case 'ramp':
    case 'railing':
      points = [[item.ax, item.ay], [item.bx, item.by]];
      round = item.t === 'wallBelow' ? item.thickness : 'width' in item ? item.width : 0.3;
      break;
    case 'component':
    case 'column':
    case 'footing':
      points = [[item.x, item.y]];
      round = item.width + item.depth;
      break;
    case 'opening':
      points = [[item.x, item.y]];
      round = item.width * 1.5 + item.thickness;
      break;
    case 'fitting':
      points = [[item.x, item.y]];
      round = item.size * 2;
      break;
    default:
      return null;
  }
  const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
  return points.length ? [Math.min(...xs) - round, Math.min(...ys) - round, Math.max(...xs) + round, Math.max(...ys) + round] : null;
}
