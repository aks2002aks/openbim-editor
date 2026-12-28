// Annotation on elevations and sections: text, dimensions and spot elevations, drawn over the flat view of the
// model and kept with the project in the view's own plane (metres across the view, and height).
import { Store, ViewMark } from './model';
import { lengthText, lengthWithUnit } from './units';

/** How a place in a view's plane lands on the screen, and back. */
export interface FlatMap {
  toScreen(u: number, v: number): [number, number];
  fromScreen(x: number, y: number): [number, number];
}

export type MarkTool = '' | 'text' | 'dim' | 'spot' | 'erase';

/** Draw a view's annotations. `size` scales the lettering: 1 on screen, larger for a sheet's picture. */
export function paintMarks(ctx: CanvasRenderingContext2D, marks: ViewMark[], map: FlatMap, size = 1, ink = '#1d2733'): void {
  ctx.save();
  ctx.strokeStyle = ink;
  ctx.fillStyle = ink;
  ctx.lineWidth = size;
  ctx.font = `${11 * size}px system-ui, sans-serif`;
  ctx.textBaseline = 'alphabetic';
  // Lettering has a pale edge, so that it reads over a filled cut or a dark face.
  const label = (text: string, x: number, y: number) => {
    ctx.save();
    ctx.strokeStyle = 'rgb(255 255 255 / 0.85)';
    ctx.lineWidth = 3 * size;
    ctx.lineJoin = 'round';
    ctx.strokeText(text, x, y);
    ctx.restore();
    ctx.fillText(text, x, y);
  };
  for (const m of marks) {
    const [ax, ay] = map.toScreen(m.ax, m.ay);
    if (m.kind === 'text') {
      ctx.textAlign = 'left';
      label(m.text ?? '', ax, ay);
    } else if (m.kind === 'spot') {
      // A target on the point, a shelf beside it, and the height above the project's zero.
      const t = 5 * size;
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(ax - t, ay - t * 1.4);
      ctx.lineTo(ax + t, ay - t * 1.4);
      ctx.closePath();
      ctx.fill();
      ctx.beginPath();
      ctx.moveTo(ax - t * 2, ay);
      ctx.lineTo(ax + t * 12, ay);
      ctx.stroke();
      ctx.textAlign = 'left';
      label(`${m.ay >= 0 ? '+' : '−'}${lengthText(Math.abs(m.ay))}`, ax + t * 1.6, ay - t * 0.7);
    } else {
      const [bx, by] = map.toScreen(m.bx ?? m.ax, m.by ?? m.ay);
      const length = Math.hypot(bx - ax, by - ay) || 1;
      const [dx, dy] = [(bx - ax) / length, (by - ay) / length];
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(bx, by);
      // A slash across each end.
      const t = 4 * size;
      for (const [x, y] of [[ax, ay], [bx, by]]) {
        ctx.moveTo(x - (dx - dy) * t, y - (dy + dx) * t);
        ctx.lineTo(x + (dx - dy) * t, y + (dy + dx) * t);
      }
      ctx.stroke();
      // The figure sits along the line, on the side that reads upright.
      ctx.save();
      ctx.translate((ax + bx) / 2, (ay + by) / 2);
      let angle = Math.atan2(dy, dx);
      // An upright one reads from the bottom up.
      if (angle > Math.PI / 2 - 1e-6 || angle < -Math.PI / 2 - 1e-6) angle += Math.PI;
      ctx.rotate(angle);
      ctx.textAlign = 'center';
      label(markLength(m), 0, -4 * size);
      ctx.restore();
    }
  }
  ctx.restore();
}

/** What a dimension reads: the distance between its two points, in the unit chosen. */
export function markLength(m: ViewMark): string {
  return lengthWithUnit(Math.hypot((m.bx ?? m.ax) - m.ax, (m.by ?? m.ay) - m.ay));
}

/** The annotation layer over the 3D window while it shows an elevation or a section. */
export class ViewMarks {
  tool: MarkTool = '';
  /** A dimension's first point, while its second is awaited. */
  private first: [number, number] | null = null;
  private hover: [number, number] | null = null;
  /** The corner of the model the pointer has caught on, to show it. */
  private caught: [number, number] | null = null;
  private ctx: CanvasRenderingContext2D;

  constructor(
    private canvas: HTMLCanvasElement,
    private store: Store,
    /** The view shown and how its plane lands on a canvas of a size; null when it is not an elevation or section. */
    private flat: (w: number, h: number) => { name: string; map: FlatMap; points: [number, number][]; boxes?: Map<string, [number, number, number, number]> } | null,
    private say: (message: string, isError?: boolean) => void,
    /** Called when the tool changes, to light its button. */
    private onTool: () => void,
  ) {
    this.ctx = canvas.getContext('2d')!;
    canvas.addEventListener('pointerdown', (e) => this.down(e));
    canvas.addEventListener('pointermove', (e) => {
      this.hover = this.at(e);
    });
  }

  /** The annotations of one view. */
  of(name: string): ViewMark[] {
    return (this.store.project.viewMarks ?? []).filter((m) => m.view === name);
  }

  setTool(tool: MarkTool): void {
    this.tool = this.flat(1, 1) ? tool : '';
    this.first = null;
    this.caught = null;
    this.canvas.style.pointerEvents = this.tool ? 'auto' : 'none';
    this.canvas.style.cursor = this.tool === 'erase' ? 'not-allowed' : this.tool ? 'crosshair' : '';
    this.onTool();
  }

  /** Redraw: called after each frame of the view under it. */
  draw(): void {
    const [w, h] = [this.canvas.clientWidth, this.canvas.clientHeight];
    const ratio = window.devicePixelRatio || 1;
    if (this.canvas.width !== Math.round(w * ratio) || this.canvas.height !== Math.round(h * ratio)) {
      this.canvas.width = Math.round(w * ratio);
      this.canvas.height = Math.round(h * ratio);
    }
    this.ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    this.ctx.clearRect(0, 0, w, h);
    const view = this.flat(w, h);
    if (!view) {
      if (this.tool) this.setTool('');
      return;
    }
    const marks = this.of(view.name);
    paintMarks(this.ctx, marks.length ? follow(marks, view.boxes) : [], view.map);
    if (this.tool && this.tool !== 'erase' && this.caught) {
      // A small square on the corner the next click will take.
      const [x, y] = view.map.toScreen(this.caught[0], this.caught[1]);
      this.ctx.strokeStyle = '#12a5f4';
      this.ctx.lineWidth = 1.5;
      this.ctx.strokeRect(x - 4, y - 4, 8, 8);
    }
    if (this.tool === 'dim' && this.first && this.hover) {
      const end = this.squared(this.first, this.hover, view.map);
      paintMarks(this.ctx, [{ id: '', view: view.name, kind: 'dim', ax: this.first[0], ay: this.first[1], bx: end[0], by: end[1] }], view.map, 1, '#12a5f4');
    }
  }

  private at(e: PointerEvent): [number, number] | null {
    const rect = this.canvas.getBoundingClientRect();
    const view = this.flat(rect.width, rect.height);
    if (!view) return null;
    const [u, v] = view.map.fromScreen(e.clientX - rect.left, e.clientY - rect.top);
    // A point catches on the nearest corner of the model, if one is close.
    const [x, y] = view.map.toScreen(u, v);
    let best: [number, number] | null = null;
    let reach = 9;
    for (const q of view.points) {
      const [qx, qy] = view.map.toScreen(q[0], q[1]);
      const d = Math.hypot(qx - x, qy - y);
      if (d < reach) [best, reach] = [q, d];
    }
    this.caught = best;
    if (best) return best;
    // Otherwise heights catch on the levels: their floors and the tops of their walls.
    const levels = this.store.project.levels.flatMap((l) => [l.elevation, l.elevation + l.height]);
    const near = levels.find((h) => Math.abs(view.map.toScreen(u, h)[1] - y) < 7);
    return [Math.round(u * 1000) / 1000, near ?? Math.round(v * 1000) / 1000];
  }

  /** A dimension drawn nearly upright or nearly level is made exactly so. */
  private squared(a: [number, number], b: [number, number], map: FlatMap): [number, number] {
    const [ax, ay] = map.toScreen(a[0], a[1]);
    const [bx, by] = map.toScreen(b[0], b[1]);
    if (Math.abs(bx - ax) < 8) return [a[0], b[1]];
    if (Math.abs(by - ay) < 8) return [b[0], a[1]];
    return b;
  }

  private add(mark: Omit<ViewMark, 'id'>): void {
    const id = `vm-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
    // Each point is tied to the element whose outline it is on, so that it follows that element afterwards.
    const rect = this.canvas.getBoundingClientRect();
    const boxes = this.flat(rect.width, rect.height)?.boxes;
    const tieA = tieTo(boxes, mark.ax, mark.ay);
    const tieB = mark.kind === 'dim' ? tieTo(boxes, mark.bx ?? mark.ax, mark.by ?? mark.ay) : undefined;
    // What is already there is kept where it now stands on the model.
    const kept = (this.store.project.viewMarks ?? []).map((m) => (m.view === mark.view ? follow([m], boxes)[0] : m));
    this.store.putViewMarks([...kept, { id, ...mark, ...(tieA ? { tieA } : {}), ...(tieB ? { tieB } : {}) }]);
  }

  private down(e: PointerEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    const view = this.flat(rect.width, rect.height);
    const p = this.at(e);
    if (!view || !p || !this.tool) return;
    e.preventDefault();
    if (this.tool === 'spot') {
      this.add({ view: view.name, kind: 'spot', ax: p[0], ay: p[1] });
      this.say(`Spot elevation placed at ${p[1] >= 0 ? '+' : '−'}${lengthText(Math.abs(p[1]))}.`);
    } else if (this.tool === 'dim') {
      if (!this.first) {
        this.first = p;
        return this.say('Dimension: click its second point. One drawn nearly upright or level is made exactly so.');
      }
      const end = this.squared(this.first, p, view.map);
      const mark = { view: view.name, kind: 'dim' as const, ax: this.first[0], ay: this.first[1], bx: end[0], by: end[1] };
      this.first = null;
      if (Math.hypot(mark.bx - mark.ax, mark.by - mark.ay) < 0.005) return this.say('The two points are in the same place.', true);
      this.add(mark);
      this.say(`Dimension placed: ${markLength({ id: '', ...mark })}.`);
    } else if (this.tool === 'text') {
      this.typeText(view.name, p, e.clientX - rect.left, e.clientY - rect.top);
    } else if (this.tool === 'erase') {
      // The annotation nearest the click, if one is close.
      const [x, y] = [e.clientX - rect.left, e.clientY - rect.top];
      const reach = (m: ViewMark): number => {
        const spots: [number, number][] = [view.map.toScreen(m.ax, m.ay)];
        if (m.kind === 'dim') {
          const b = view.map.toScreen(m.bx ?? m.ax, m.by ?? m.ay);
          spots.push(b, [(spots[0][0] + b[0]) / 2, (spots[0][1] + b[1]) / 2]);
        }
        return Math.min(...spots.map(([sx, sy]) => Math.hypot(sx - x, sy - y)));
      };
      const found = follow(this.of(view.name), view.boxes).map((m) => [reach(m), m] as const).sort((a, b) => a[0] - b[0])[0];
      if (!found || found[0] > 14) return this.say('Nothing to erase there: click on an annotation.', true);
      this.store.putViewMarks((this.store.project.viewMarks ?? []).filter((m) => m.id !== found[1].id));
      this.say('Annotation erased.');
    }
  }

  /** A box to type a text into, where it was clicked. Enter places it; Escape gives up. */
  private typeText(view: string, p: [number, number], x: number, y: number): void {
    const input = document.createElement('input');
    input.className = 'mark-text';
    input.placeholder = 'Text, then Enter';
    input.style.left = `${x}px`;
    input.style.top = `${y - 18}px`;
    this.canvas.parentElement!.append(input);
    let done = false;
    const finish = (keep: boolean) => {
      if (done) return;
      done = true;
      const text = input.value.trim();
      input.remove();
      if (keep && text) {
        this.add({ view, kind: 'text', ax: p[0], ay: p[1], text });
        this.say('Text placed.');
      }
    };
    input.addEventListener('keydown', (k) => {
      if (k.key === 'Enter') finish(true);
      else if (k.key === 'Escape') finish(false);
      k.stopPropagation();
    });
    input.addEventListener('blur', () => finish(true));
    // Focus after the click that made it has finished, or the click takes the focus back.
    setTimeout(() => input.focus(), 0);
  }
}

/**
 * The element a point of an annotation is on, and where in that element's outline on the view it is: the
 * smallest element whose outline holds the point. Undefined where the point is on nothing.
 */
export function tieTo(boxes: Map<string, [number, number, number, number]> | undefined, u: number, v: number): { id: string; u: number; v: number } | undefined {
  let best: { id: string; u: number; v: number; size: number } | undefined;
  for (const [id, [u0, v0, u1, v1]] of boxes ?? []) {
    if (u < u0 - 0.002 || u > u1 + 0.002 || v < v0 - 0.002 || v > v1 + 0.002) continue;
    const size = (u1 - u0) * (v1 - v0);
    if (!best || size < best.size) best = { id, u: u1 - u0 > 1e-6 ? (u - u0) / (u1 - u0) : 0, v: v1 - v0 > 1e-6 ? (v - v0) / (v1 - v0) : 0, size };
  }
  return best && { id: best.id, u: best.u, v: best.v };
}

/** Annotations moved to where the elements they are tied to now are. One tied to an element that has gone stays put. */
export function follow(marks: ViewMark[], boxes: Map<string, [number, number, number, number]> | undefined): ViewMark[] {
  if (!boxes?.size) return marks;
  const at = (tie: { id: string; u: number; v: number } | undefined): [number, number] | null => {
    const box = tie && boxes.get(tie.id);
    return box ? [box[0] + tie.u * (box[2] - box[0]), box[1] + tie.v * (box[3] - box[1])] : null;
  };
  return marks.map((m) => {
    const [a, b] = [at(m.tieA), at(m.tieB)];
    if (!a && !b) return m;
    return { ...m, ...(a ? { ax: a[0], ay: a[1] } : {}), ...(b ? { bx: b[0], by: b[1] } : {}) };
  });
}
