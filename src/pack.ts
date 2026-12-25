/**
 * The shapes of an imported file, small enough to go into a saved project (.bim.json, under "filed").
 *
 * Corners are kept to a hundredth of a millimetre, each as its step from the one before, and compressed. The site's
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
interface Packed { v: 1; project: unknown; sources: FiledData['sources']; items: FiledData['items']; positions: string }

const STEP = 1e5;
/** More than any building this can open: a damaged file must not fill the memory. */
const MOST = 60_000_000;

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

export async function pack(data: FiledData): Promise<object> {
  const { positions } = data;
  const steps = new Int32Array(positions.length);
  const last = [0, 0, 0];
  for (let i = 0; i < positions.length; i++) {
    const at = Math.round(positions[i] * STEP);
    steps[i] = at - last[i % 3];
    last[i % 3] = at;
  }
  const small = await through(new Uint8Array(steps.buffer), new CompressionStream('gzip'));
  let text = '';
  for (let i = 0; i < small.length; i += 0x8000) text += String.fromCharCode(...small.subarray(i, i + 0x8000));
  return { v: 1, project: JSON.parse(data.project), sources: data.sources, items: data.items, positions: btoa(text) } satisfies Packed;
}

/** What `pack` wrote; null if it is not that, so that the project still opens without its details. */
export async function unpack(found: unknown): Promise<FiledData | null> {
  try {
    const held = found as Packed;
    if (held?.v !== 1 || typeof held.positions !== 'string' || !Array.isArray(held.items) || !held.sources || typeof held.sources !== 'object' || !held.project) return null;
    const text = atob(held.positions);
    const bytes = await through(Uint8Array.from(text, (c) => c.charCodeAt(0)), new DecompressionStream('gzip'));
    if (bytes.length % 36) return null;
    const steps = new Int32Array(bytes.buffer, 0, bytes.length / 4);
    const positions = new Float32Array(steps.length);
    const last = [0, 0, 0];
    for (let i = 0; i < steps.length; i++) positions[i] = (last[i % 3] += steps[i]) / STEP;
    const whole = (n: unknown): n is number => Number.isInteger(n) && (n as number) >= 0;
    if (!held.items.every((x) => whole(x?.id) && typeof x.kind === 'string' && whole(x.start) && whole(x.count) && x.count % 3 === 0 && (x.start + x.count) * 3 <= positions.length)) return null;
    if (!Object.values(held.sources).every((from) => Array.isArray(from) && from.every(whole))) return null;
    return { project: JSON.stringify(held.project), sources: held.sources, items: held.items, positions };
  } catch {
    return null;
  }
}
