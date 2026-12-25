/**
 * Fitting a door or window, as an imported file drew it, to a new size or place.
 *
 * Its rim, hinges, handles and sashes keep their size: only the stretch between them grows or shrinks, the way a
 * joiner would make the same door wider. It knows nothing of the screen, so other programs can use it as it is.
 */

interface HostWall { id: string; levelId: string; ax: number; ay: number; bx: number; by: number; baseOffset?: number }
interface Hosted { id: string; wallId: string; kind: string; offset: number; width: number; height: number; sill: number; type?: string; hinge?: string; flipped?: boolean }
interface Holder { levels: { id: string; elevation: number }[]; walls: HostWall[]; openings: Hosted[] }

/** Where an opening stands: the middle of its foot, the way its wall runs, and its size. */
export interface Frame {
  x: number; y: number; z: number;
  ux: number; uy: number;
  wide: number; high: number;
  kind: string; type: string; mirrored: boolean; flipped: boolean;
}

export function frameOf(project: Holder, id: string): Frame | null {
  const o = project.openings.find((x) => x.id === id);
  const wall = o && project.walls.find((w) => w.id === o.wallId);
  const level = wall && project.levels.find((l) => l.id === wall.levelId);
  if (!o || !wall || !level) return null;
  const long = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay);
  if (long < 1e-6) return null;
  const [ux, uy] = [(wall.bx - wall.ax) / long, (wall.by - wall.ay) / long];
  return {
    x: wall.ax + ux * o.offset, y: wall.ay + uy * o.offset, z: level.elevation + (wall.baseOffset ?? 0) + o.sill,
    ux, uy, wide: o.width, high: o.height, kind: o.kind, type: o.type ?? '', mirrored: o.hinge === 'right', flipped: !!o.flipped,
  };
}

/** A place along one side that is `was` long, on the same side when it is `now` long. `low` and `high` at its ends keep their size. */
function along(at: number, was: number, now: number, low: number, high: number): number {
  if (Math.abs(was - now) < 1e-6) return at;
  // Too small for that: all of it shrinks alike.
  if (was < low + high + 0.05 || now < low + high + 0.05) return (at * now) / was;
  if (at <= low) return at;
  if (at >= was - high) return at + now - was;
  return low + ((at - low) * (now - low - high)) / (was - low - high);
}

/** How one piece is carried along one side: a small one, such as a lever or a glazing bar, moves and keeps its size. */
function carrier(low: number, high: number, was: number, now: number, foot: number, rim: number): (at: number) => number {
  if (high - low > 0.35 || high - low > was * 0.4) return (at) => along(at, was, now, foot, rim);
  // It keeps its distance from the end it is nearest to; one in the middle stays there.
  const near = low < was - high ? low : high;
  const held = near <= foot || near >= was - rim ? near : (low + high) / 2;
  const by = along(held, was, now, foot, rim) - held;
  return (at) => at + by;
}

/**
 * One piece's corners (plan x, height, plan y) carried from one frame to another; null when it became something
 * else, such as a door of another type, whose old shape would be wrong.
 */
export function fitted(positions: Float32Array, from: Frame, to: Frame): Float32Array | null {
  if (from.kind !== to.kind || from.type !== to.type) return null;
  const rim = 0.15;
  // A door's handle is within the lower part, which keeps its height; its head keeps its own.
  const foot = from.kind === 'door' ? Math.min(1.2, from.high * 0.6) : rim;
  const [turned, swapped] = [from.mirrored !== to.mirrored, from.flipped !== to.flipped];
  const out = new Float32Array(positions.length);
  const across = (i: number) => (positions[i] - from.x) * from.ux + (positions[i + 2] - from.y) * from.uy + from.wide / 2;
  let [u0, u1, h0, h1] = [Infinity, -Infinity, Infinity, -Infinity];
  for (let i = 0; i < positions.length; i += 3) {
    const [u, h] = [across(i), positions[i + 1] - from.z];
    [u0, u1, h0, h1] = [Math.min(u0, u), Math.max(u1, u), Math.min(h0, h), Math.max(h1, h)];
  }
  const [sideways, upwards] = [carrier(u0, u1, from.wide, to.wide, rim, rim), carrier(h0, h1, from.high, to.high, foot, rim)];
  for (let i = 0; i < positions.length; i += 3) {
    const [dx, dy] = [positions[i] - from.x, positions[i + 2] - from.y];
    const u = sideways(across(i)) - to.wide / 2;
    const v = -dx * from.uy + dy * from.ux;
    const h = upwards(positions[i + 1] - from.z);
    const [a, b] = [turned ? -u : u, swapped ? -v : v];
    out[i] = to.x + a * to.ux - b * to.uy;
    out[i + 1] = to.z + h;
    out[i + 2] = to.y + a * to.uy + b * to.ux;
  }
  // Mirrored once, its faces would look inwards.
  if (turned !== swapped) for (let t = 0; t + 8 < out.length; t += 9) for (let k = 0; k < 3; k++) [out[t + 3 + k], out[t + 6 + k]] = [out[t + 6 + k], out[t + 3 + k]];
  return out;
}

/** How large a piece is, in millimetres, the longest side first. */
export function sizeOf(positions: Float32Array): [number, number, number] {
  const [low, high] = [[Infinity, Infinity, Infinity], [-Infinity, -Infinity, -Infinity]];
  for (let i = 0; i < positions.length; i++) {
    low[i % 3] = Math.min(low[i % 3], positions[i]);
    high[i % 3] = Math.max(high[i % 3], positions[i]);
  }
  return high.map((v, k) => Math.round((v - low[k]) * 1000)).sort((a, b) => b - a) as [number, number, number];
}

/** Where a glazed wall runs, how long and how high it is. */
export interface Span { x: number; y: number; z: number; ux: number; uy: number; long: number; high: number; grid: string }

export function spanOf(project: Holder, id: string): Span | null {
  const wall = project.walls.find((w) => w.id === id) as (HostWall & { height?: number; curtain?: object; bulge?: number }) | undefined;
  const level = wall && project.levels.find((l) => l.id === wall.levelId);
  if (!wall?.curtain || wall.bulge || !level) return null;
  const long = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay);
  if (long < 1e-6) return null;
  return { x: wall.ax, y: wall.ay, z: level.elevation + (wall.baseOffset ?? 0), ux: (wall.bx - wall.ax) / long, uy: (wall.by - wall.ay) / long, long, high: wall.height ?? level.elevation, grid: JSON.stringify(wall.curtain) };
}

/** Stretches one side so that every bar keeps its width and all the panes share what is gained or lost. Null when there is no glass left. */
function shared(bars: [number, number][], was: number, now: number): ((at: number) => number) | null {
  if (Math.abs(was - now) < 1e-6) return (at) => at;
  const fixed: [number, number][] = [];
  for (const [low, high] of bars.map(([a, b]): [number, number] => [Math.max(0, a), Math.min(was, b)]).filter(([a, b]) => b > a).sort((a, b) => a[0] - b[0])) {
    const last = fixed[fixed.length - 1];
    if (last && low <= last[1]) last[1] = Math.max(last[1], high);
    else fixed.push([low, high]);
  }
  const free = was - fixed.reduce((sum, [a, b]) => sum + b - a, 0);
  if (free < 0.05 || free + now - was < 0.05) return null;
  const by = (free + now - was) / free;
  return (at) => {
    if (at <= 0) return at;
    if (at >= was) return at + now - was;
    const held = fixed.reduce((sum, [a, b]) => sum + Math.max(0, Math.min(at, b) - a), 0);
    return held + (at - held) * by;
  };
}

/** A glazed wall's own panes and bars for another length, height or place, given all of its pieces; null when that cannot be. */
export function glazed(pieces: Float32Array[], from: Span, to: Span): ((positions: Float32Array) => Float32Array) | null {
  if (from.grid !== to.grid) return null;
  const upright: [number, number][] = [];
  const level: [number, number][] = [];
  for (const p of pieces) {
    let [u0, u1, h0, h1] = [Infinity, -Infinity, Infinity, -Infinity];
    for (let i = 0; i < p.length; i += 3) {
      const u = (p[i] - from.x) * from.ux + (p[i + 2] - from.y) * from.uy;
      [u0, u1, h0, h1] = [Math.min(u0, u), Math.max(u1, u), Math.min(h0, p[i + 1] - from.z), Math.max(h1, p[i + 1] - from.z)];
    }
    if (u1 - u0 < 0.2) upright.push([u0, u1]);
    if (h1 - h0 < 0.2) level.push([h0, h1]);
  }
  const [sideways, upwards] = [shared(upright, from.long, to.long), shared(level, from.high, to.high)];
  if (!sideways || !upwards) return null;
  return (positions) => {
    const out = new Float32Array(positions.length);
    for (let i = 0; i < positions.length; i += 3) {
      const [dx, dy] = [positions[i] - from.x, positions[i + 2] - from.y];
      const [u, v] = [sideways(dx * from.ux + dy * from.uy), -dx * from.uy + dy * from.ux];
      out[i] = to.x + u * to.ux - v * to.uy;
      out[i + 1] = to.z + upwards(positions[i + 1] - from.z);
      out[i + 2] = to.y + u * to.uy + v * to.ux;
    }
    return out;
  };
}
