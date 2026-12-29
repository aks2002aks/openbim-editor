/**
 * The shapes of an imported file, small enough to go into a saved project (.bim.json, under "filed").
 *
 * Corners are kept to a hundredth of a millimetre, each as its step from the one before, and compressed. A shape that
 * stands in the building many times, as the furniture of forty flats does, is kept once. The site's
 * floor plan page writes and reads the same, so a project saved in one opens in the other with its details.
 */

/** An imported file's shapes, what was made from which, and the project as it was imported. */
export interface FiledData {
  project: string;
  sources: Record<string, number[]>;
  /** Corners of all triangles: plan x, height, plan y, in metres. */
  positions: Float32Array;
  items: { id: number; kind: string; color?: number; clear?: number; start: number; count: number }[];
}
type Item = FiledData['items'][number];
/** A shape that is another one over again, moved and perhaps turned: which one, by how many quarter turns on plan, and where its first corner is. */
type Copy = Item & { of: number; turn: number; at: [number, number, number] };
/** Version 1 has every shape in full. Version 2 has each shape once; the others say whose copy they are. */
interface Packed { v: 1 | 2; project: unknown; sources: FiledData['sources']; items: (Item | Copy)[]; positions: string }
/** The shapes to pack: all in one row as they are kept, or handed over one at a time, so that a large building need not be in the memory twice. */
export type Unpacked = Omit<FiledData, 'positions'> & { positions: Float32Array | ((item: number) => Float32Array) };
/** A corner of a copy may be this far from where its original has it, in metres: less than anybody can see, more than rounding moves it. */
const NEAR = 5e-5;
/** Quarter turns on plan, as what x and z become: [xx, xz, zx, zz]. */
const TURNS = [[1, 0, 0, 1], [0, -1, 1, 0], [-1, 0, 0, -1], [0, 1, -1, 0]];

const STEP = 1e5;
/** More than any building this can open: a damaged file must not fill the memory. */
const MOST = 250_000_000;

async function through(bytes: Uint8Array, stream: { readable: ReadableStream; writable: WritableStream }): Promise<Uint8Array> {
  const writer = stream.writable.getWriter();
  const fed = writer.write(bytes).then(() => writer.close());
  // Damaged bytes fail on both ends; the reading end below says so.
  fed.catch(() => {});
  const reader = (stream.readable as ReadableStream<Uint8Array>).getReader();
  const parts: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MOST * 4) throw new Error('The shapes in this file are too large.');
    parts.push(value);
  }
  await fed;
  const all = new Uint8Array(size);
  let at = 0;
  for (const part of parts) {
    all.set(part, at);
    at += part.length;
  }
  return all;
}

/** Whether one shape is the other moved and turned by so many quarter turns: corner for corner, in the same order. */
function sameShape(a: Float32Array, b: Float32Array, [xx, xz, zx, zz]: number[]): boolean {
  for (let i = 3; i < a.length; i += 3) {
    const bx = b[i] - b[0];
    const bz = b[i + 2] - b[2];
    if (Math.abs(a[i] - a[0] - (bx * xx + bz * xz)) > NEAR || Math.abs(a[i + 2] - a[2] - (bx * zx + bz * zz)) > NEAR || Math.abs(a[i + 1] - a[1] - (b[i + 1] - b[1])) > NEAR) return false;
  }
  return true;
}

export async function pack(data: Unpacked): Promise<object> {
  const { positions, items } = data;
  const run = typeof positions === 'function' ? positions : (item: number) => positions.subarray(items[item].start * 3, (items[item].start + items[item].count) * 3);
  // Each shape is looked for among those of its size that were seen before; what is new is kept, in the order it came.
  const alike = new Map<string, number[]>();
  const kept: Float32Array[] = [];
  const first = new Map<number, number>();
  const out: (Item | Copy)[] = [];
  let length = 0;
  items.forEach((item, index) => {
    const own = run(index);
    if (own.length !== item.count * 3) throw new Error('A shape is not as long as it says.');
    const low = [Infinity, Infinity, Infinity];
    const high = [-Infinity, -Infinity, -Infinity];
    for (let i = 0; i < own.length; i++) {
      if (own[i] < low[i % 3]) low[i % 3] = own[i];
      if (own[i] > high[i % 3]) high[i % 3] = own[i];
    }
    // To the centimetre, and with its two sizes on plan in order: a turned copy is as wide as its original is deep.
    const size = [0, 1, 2].map((axis) => Math.round((high[axis] - low[axis]) * 100));
    const key = `${item.count}|${Math.min(size[0], size[2])}|${Math.max(size[0], size[2])}|${size[1]}`;
    const known = alike.get(key) ?? alike.set(key, []).get(key)!;
    if (own.length)
      for (let at = known.length - 1; at >= Math.max(0, known.length - 32); at--) {
        const turn = TURNS.findIndex((way) => sameShape(own, kept[first.get(known[at])!], way));
        if (turn < 0) continue;
        out.push({ id: item.id, kind: item.kind, color: item.color, clear: item.clear, start: 0, count: item.count, of: known[at], turn, at: [own[0], own[1], own[2]].map((value) => Math.round(value * STEP) / STEP) as [number, number, number] });
        return;
      }
    known.push(index);
    first.set(index, kept.length);
    // A view into a larger row is enough; a shape that was made for this call is kept as it is.
    kept.push(own);
    out.push({ id: item.id, kind: item.kind, color: item.color, clear: item.clear, start: length / 3, count: item.count });
    length += own.length;
  });
  const steps = new Int32Array(length);
  const last = [0, 0, 0];
  let i = 0;
  for (const own of kept)
    for (let k = 0; k < own.length; k++, i++) {
      const at = Math.round(own[k] * STEP);
      steps[i] = at - last[i % 3];
      last[i % 3] = at;
    }
  const small = await through(new Uint8Array(steps.buffer), new CompressionStream('gzip'));
  let text = '';
  for (let at = 0; at < small.length; at += 0x8000) text += String.fromCharCode(...small.subarray(at, at + 0x8000));
  // A file in which nothing repeats is written as it always was, so that older copies of both programs still read it.
  return { v: kept.length < items.length ? 2 : 1, project: JSON.parse(data.project), sources: data.sources, items: out, positions: btoa(text) } satisfies Packed;
}

/** What `pack` wrote; null if it is not that, so that the project still opens without its details. */
export async function unpack(found: unknown): Promise<FiledData | null> {
  try {
    const held = found as Packed;
    if ((held?.v !== 1 && held?.v !== 2) || typeof held.positions !== 'string' || !Array.isArray(held.items) || !held.sources || typeof held.sources !== 'object' || !held.project) return null;
    const text = atob(held.positions);
    const bytes = await through(Uint8Array.from(text, (c) => c.charCodeAt(0)), new DecompressionStream('gzip'));
    if (bytes.length % 36) return null;
    const steps = new Int32Array(bytes.buffer, 0, bytes.length / 4);
    const once = new Float32Array(steps.length);
    const last = [0, 0, 0];
    for (let i = 0; i < steps.length; i++) once[i] = (last[i % 3] += steps[i]) / STEP;
    const whole = (n: unknown): n is number => Number.isInteger(n) && (n as number) >= 0;
    const copied = (x: Item | Copy): x is Copy => held.v === 2 && 'of' in x && x.of !== undefined;
    const sound = (x: Item | Copy) => whole(x?.id) && typeof x.kind === 'string' && whole(x.start) && whole(x.count) && x.count % 3 === 0;
    if (!held.items.every((x) => sound(x) && (copied(x) ? whole(x.of) && x.of < held.items.length && !copied(held.items[x.of]) && held.items[x.of].count === x.count && whole(x.turn) && x.turn < 4 && Array.isArray(x.at) && x.at.length === 3 && x.at.every(Number.isFinite) : (x.start + x.count) * 3 <= once.length))) return null;
    if (!Object.values(held.sources).every((from) => Array.isArray(from) && from.every(whole))) return null;
    if (held.v === 1) return { project: JSON.stringify(held.project), sources: held.sources, items: held.items, positions: once };
    // Every shape in full again, one after the other. A damaged file must not ask for more memory than a building needs.
    const corners = held.items.reduce((sum, { count }) => sum + count, 0);
    if (corners * 12 > MOST * 4) return null;
    const positions = new Float32Array(corners * 3);
    let at = 0;
    const items = held.items.map((x) => {
      const start = at / 3;
      if (copied(x)) {
        const from = held.items[x.of].start * 3;
        const [xx, xz, zx, zz] = TURNS[x.turn];
        for (let i = 0; i < x.count * 3; i += 3) {
          const bx = once[from + i] - once[from];
          const bz = once[from + i + 2] - once[from + 2];
          positions[at + i] = x.at[0] + bx * xx + bz * xz;
          positions[at + i + 1] = x.at[1] + once[from + i + 1] - once[from + 1];
          positions[at + i + 2] = x.at[2] + bx * zx + bz * zz;
        }
      } else positions.set(once.subarray(x.start * 3, (x.start + x.count) * 3), at);
      at += x.count * 3;
      return { id: x.id, kind: x.kind, color: x.color, clear: x.clear, start, count: x.count };
    });
    return { project: JSON.stringify(held.project), sources: held.sources, items, positions };
  } catch {
    return null;
  }
}
