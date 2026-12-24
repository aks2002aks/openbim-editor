/**
 * A ray-traced picture of a model given as triangles: for every pixel a ray is sent from the eye; where it
 * lands it is lit by the sun unless something stands in the way, by the sky as far as the sky can be seen
 * from there, and by light thrown back once from what is near; glass lets most of the ray through.
 * It runs here in the page, a little at a time, so the editor stays usable while it draws.
 */

export interface RayScene {
  /** Nine numbers a triangle: three corners, x y z each. */
  triangles: Float32Array;
  /** Three numbers a triangle: its colour, each from 0 to 1 as shown on screen. */
  colours: Float32Array;
  /** One number a triangle: 1 solid, less for glass. */
  alphas: Float32Array;
  /** Where the eye is, and the four corners of the picture on a plane in front of it: top left, top right, bottom left, bottom right. */
  eye: [number, number, number];
  corners: [number, number, number][];
  /** The way to the sun, or null for an overcast sky. */
  sun: [number, number, number] | null;
}

type V = [number, number, number];
const sub = (a: V, b: V): V => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: V, b: V) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V, b: V): V => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: V): V => {
  const l = Math.hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

/** A tree of boxes over the triangles, so that a ray tests few of them. */
export class Bvh {
  private order: Uint32Array;
  private lo: number[] = [];
  private hi: number[] = [];
  /** For each box: its second child (the first is the box made straight after it), or -1 for a leaf. */
  private child: number[] = [];
  private first: number[] = [];
  private count: number[] = [];

  constructor(private t: Float32Array) {
    const n = t.length / 9;
    this.order = new Uint32Array(n);
    for (let i = 0; i < n; i++) this.order[i] = i;
    const mid = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) mid[i * 3 + k] = (t[i * 9 + k] + t[i * 9 + 3 + k] + t[i * 9 + 6 + k]) / 3;
    const build = (from: number, to: number): number => {
      const at = this.child.length;
      const lo = [Infinity, Infinity, Infinity];
      const hi = [-Infinity, -Infinity, -Infinity];
      for (let i = from; i < to; i++) {
        const tri = this.order[i] * 9;
        for (let v = 0; v < 9; v++) {
          const c = t[tri + v];
          if (c < lo[v % 3]) lo[v % 3] = c;
          if (c > hi[v % 3]) hi[v % 3] = c;
        }
      }
      this.lo.push(...lo);
      this.hi.push(...hi);
      this.child.push(-1);
      this.first.push(from);
      this.count.push(to - from);
      if (to - from > 4) {
        // Cut across its longest side, half the triangles each way.
        const axis = hi[0] - lo[0] > hi[1] - lo[1] ? (hi[0] - lo[0] > hi[2] - lo[2] ? 0 : 2) : hi[1] - lo[1] > hi[2] - lo[2] ? 1 : 2;
        const part = Array.from(this.order.subarray(from, to)).sort((a, b) => mid[a * 3 + axis] - mid[b * 3 + axis]);
        this.order.set(part, from);
        const half = (from + to) >> 1;
        build(from, half);
        this.child[at] = build(half, to);
      }
      return at;
    };
    if (n) build(0, n);
  }

  /**
   * The nearest triangle a ray meets between `near` and `far`: how far along, and which triangle; or null.
   * With `any`, the first one found will do (for a shadow); glass does not stop such a ray when `skip` says so.
   */
  hit(o: V, d: V, near: number, far: number, any = false, skip?: (triangle: number) => boolean): { t: number; triangle: number } | null {
    if (!this.child.length) return null;
    const t = this.t;
    const inv: V = [1 / d[0], 1 / d[1], 1 / d[2]];
    const stack = [0];
    let best = far;
    let found = -1;
    while (stack.length) {
      const node = stack.pop()!;
      // Does the ray pass through this box before the nearest hit so far?
      let t0 = near;
      let t1 = best;
      for (let k = 0; k < 3; k++) {
        const a = (this.lo[node * 3 + k] - o[k]) * inv[k];
        const b = (this.hi[node * 3 + k] - o[k]) * inv[k];
        t0 = Math.max(t0, Math.min(a, b));
        t1 = Math.min(t1, Math.max(a, b));
      }
      if (t0 > t1) continue;
      const kid = this.child[node];
      if (kid >= 0) {
        stack.push(kid, node + 1);
        continue;
      }
      for (let i = this.first[node], end = i + this.count[node]; i < end; i++) {
        const tri = this.order[i];
        const p = tri * 9;
        const e1: V = [t[p + 3] - t[p], t[p + 4] - t[p + 1], t[p + 5] - t[p + 2]];
        const e2: V = [t[p + 6] - t[p], t[p + 7] - t[p + 1], t[p + 8] - t[p + 2]];
        const h = cross(d, e2);
        const det = dot(e1, h);
        if (Math.abs(det) < 1e-12) continue;
        const s: V = [o[0] - t[p], o[1] - t[p + 1], o[2] - t[p + 2]];
        const u = dot(s, h) / det;
        if (u < 0 || u > 1) continue;
        const q = cross(s, e1);
        const v = dot(d, q) / det;
        if (v < 0 || u + v > 1) continue;
        const dist = dot(e2, q) / det;
        if (dist <= near || dist >= best || skip?.(tri)) continue;
        best = dist;
        found = tri;
        if (any) return { t: best, triangle: found };
      }
    }
    return found < 0 ? null : { t: best, triangle: found };
  }
}

/** A number from 0 to 1 that is the same every time for the same three whole numbers. */
function chance(a: number, b: number, c: number): number {
  let h = (a * 374761393 + b * 668265263 + c * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

/**
 * Draw the scene into a picture `width` by `height`, as RGBA bytes. `passes` pictures are averaged, each with
 * its rays a little differently placed, so edges and soft light come out smooth. `step` is called as it goes
 * with how far it has got, from 0 to 1; if it answers false the drawing stops, and what is done is returned.
 */
export async function trace(scene: RayScene, width: number, height: number, passes: number, step: (done: number) => boolean | void): Promise<Uint8ClampedArray> {
  const bvh = new Bvh(scene.triangles);
  const t = scene.triangles;
  const sum = new Float32Array(width * height * 3);
  const out = new Uint8ClampedArray(width * height * 4);
  const sky = (d: V): V => {
    const up = Math.max(0, d[1]);
    return [0.74 - 0.3 * up, 0.83 - 0.22 * up, 0.97 - 0.07 * up];
  };
  const normal = (tri: number, toward: V): V => {
    const p = tri * 9;
    const n = unit(cross([t[p + 3] - t[p], t[p + 4] - t[p + 1], t[p + 5] - t[p + 2]], [t[p + 6] - t[p], t[p + 7] - t[p + 1], t[p + 8] - t[p + 2]]));
    return dot(n, toward) < 0 ? [-n[0], -n[1], -n[2]] : n;
  };
  const glass = (tri: number) => scene.alphas[tri] < 0.95;
  // A way out from a surface, more often near its normal: for the sky's light and the light thrown back.
  const scatter = (n: V, r1: number, r2: number): V => {
    const side: V = Math.abs(n[0]) > 0.9 ? [0, 1, 0] : [1, 0, 0];
    const a = unit(cross(n, side));
    const b = cross(n, a);
    const [r, turn] = [Math.sqrt(r1), 2 * Math.PI * r2];
    const [x, y, z] = [r * Math.cos(turn), r * Math.sin(turn), Math.sqrt(1 - r1)];
    return [a[0] * x + b[0] * y + n[0] * z, a[1] * x + b[1] * y + n[1] * z, a[2] * x + b[2] * y + n[2] * z];
  };
  // The light arriving at a point on a surface: from the sun if nothing is in the way, and from the sky and
  // from nearby surfaces along a few scattered rays.
  const lit = (at: V, n: V, seed: number[], bounces: number): V => {
    const light: V = [0, 0, 0];
    if (scene.sun) {
      const facing = dot(n, scene.sun);
      if (facing > 0 && !bvh.hit(at, scene.sun, 1e-3, 1e4, true, glass)) for (let k = 0; k < 3; k++) light[k] += facing * [2.6, 2.45, 2.2][k];
    }
    const rays = bounces > 0 ? 5 : 1;
    for (let i = 0; i < rays; i++) {
      const d = scatter(n, chance(seed[0], seed[1], seed[2] * 31 + i * 2 + bounces * 97), chance(seed[0], seed[1], seed[2] * 31 + i * 2 + 1 + bounces * 97));
      const found = bvh.hit(at, d, 1e-3, 60, false, glass);
      let got: V;
      if (!found) got = sky(d);
      else if (bounces > 0) {
        // Light thrown back once from what the ray lands on.
        const where: V = [at[0] + d[0] * found.t, at[1] + d[1] * found.t, at[2] + d[2] * found.t];
        const back = lit(where, normal(found.triangle, [-d[0], -d[1], -d[2]]), seed, bounces - 1);
        got = [0, 1, 2].map((k) => back[k] * scene.colours[found.triangle * 3 + k] * 0.8) as V;
      } else got = [0, 0, 0];
      for (let k = 0; k < 3; k++) light[k] += (got[k] * (scene.sun ? 0.9 : 1.6)) / rays;
    }
    return light;
  };
  const [tl, tr, bl, br] = scene.corners;
  let last = performance.now();
  for (let pass = 0; pass < passes; pass++) {
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const [fx, fy] = [(x + chance(x, y, pass * 2 + 1)) / width, (y + chance(x, y, pass * 2 + 2)) / height];
        const on: V = [0, 1, 2].map((k) => (tl[k] * (1 - fx) + tr[k] * fx) * (1 - fy) + (bl[k] * (1 - fx) + br[k] * fx) * fy) as V;
        const d = unit(sub(on, scene.eye));
        let from: V = scene.eye;
        const colour: V = [0, 0, 0];
        let share = 1;
        // Through as many panes of glass as it takes, to the first solid thing or the sky.
        for (let depth = 0; depth < 6 && share > 0.02; depth++) {
          const found = bvh.hit(from, d, 1e-3, 1e5);
          if (!found) {
            const s = sky(d);
            for (let k = 0; k < 3; k++) colour[k] += share * s[k] * 1.25;
            share = 0;
            break;
          }
          const where: V = [from[0] + d[0] * found.t, from[1] + d[1] * found.t, from[2] + d[2] * found.t];
          const n = normal(found.triangle, [-d[0], -d[1], -d[2]]);
          const light = lit(where, n, [x, y, pass * 7 + depth], 1);
          const alpha = scene.alphas[found.triangle];
          for (let k = 0; k < 3; k++) colour[k] += share * alpha * light[k] * scene.colours[found.triangle * 3 + k] ** 2.2;
          share *= 1 - alpha;
          from = where;
        }
        const at = (y * width + x) * 3;
        for (let k = 0; k < 3; k++) sum[at + k] += colour[k];
      }
      if (performance.now() - last > 40) {
        // Let the page breathe, and say how far it has got.
        if (step((pass + (y + 1) / height) / passes) === false) passes = pass + 1;
        await new Promise((r) => setTimeout(r));
        last = performance.now();
        if (passes === pass + 1 && y < height - 1) break;
      }
    }
    // The picture so far: averaged, its brights eased down, and made ready for the screen.
    for (let i = 0; i < width * height; i++) {
      for (let k = 0; k < 3; k++) {
        const v = sum[i * 3 + k] / (pass + 1);
        out[i * 4 + k] = 255 * Math.min(1, (v / (1 + v * 0.35)) ** (1 / 2.2));
      }
      out[i * 4 + 3] = 255;
    }
  }
  step(1);
  return out;
}
