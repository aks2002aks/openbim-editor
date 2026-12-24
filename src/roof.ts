import { Point } from './model';

/**
 * The sloped surfaces of a pitched roof over a boundary, as triangles: nine
 * numbers each, three corners of (plan x, height above the eaves, plan y).
 * A rectangle gets a hip roof with a ridge along its longer side; any other
 * boundary gets faces rising to a single peak over its centre.
 */
export function roofTriangles(boundary: Point[], pitchDegrees: number): number[] {
  const slope = Math.tan((Math.min(pitchDegrees, 80) * Math.PI) / 180);
  const tris: number[] = [];
  const tri = (a: Point & { h?: number }, b: Point & { h?: number }, c: Point & { h?: number }) => {
    for (const p of [a, b, c]) tris.push(p.x, p.h ?? 0, p.y);
  };
  let pts = boundary;
  const edge = (i: number) => {
    const a = pts[i % pts.length];
    const b = pts[(i + 1) % pts.length];
    return { x: b.x - a.x, y: b.y - a.y, len: Math.hypot(b.x - a.x, b.y - a.y) };
  };
  const square = (i: number) => {
    const e = edge(i);
    const f = edge(i + 1);
    return Math.abs(e.x * f.x + e.y * f.y) < 1e-6 * Math.max(1, e.len * f.len);
  };
  if (pts.length === 4 && [0, 1, 2, 3].every(square)) {
    if (edge(1).len > edge(0).len) pts = [pts[1], pts[2], pts[3], pts[0]]; // long side first
    const [p0, p1, p2, p3] = pts;
    const long = edge(0);
    const half = edge(1).len / 2;
    const ux = long.x / long.len;
    const uy = long.y / long.len;
    const h = slope * half;
    const r0 = { x: (p0.x + p3.x) / 2 + ux * half, y: (p0.y + p3.y) / 2 + uy * half, h };
    const r1 = { x: (p1.x + p2.x) / 2 - ux * half, y: (p1.y + p2.y) / 2 - uy * half, h };
    tri(p0, p1, r1);
    tri(p0, r1, r0);
    tri(p1, p2, r1);
    tri(p2, p3, r0);
    tri(p2, r0, r1);
    tri(p3, p0, r0);
  } else {
    const cx = pts.reduce((sum, p) => sum + p.x, 0) / pts.length;
    const cy = pts.reduce((sum, p) => sum + p.y, 0) / pts.length;
    let reach = Infinity;
    pts.forEach((a, i) => {
      const e = edge(i);
      if (e.len > 0) reach = Math.min(reach, Math.abs((cx - a.x) * e.y - (cy - a.y) * e.x) / e.len);
    });
    const peak = { x: cx, y: cy, h: slope * (Number.isFinite(reach) ? reach : 0) };
    pts.forEach((a, i) => tri(a, pts[(i + 1) % pts.length], peak));
  }
  return tris;
}
