// The shapes of an imported file, packed for saving and read back (src/pack.ts).
//   npm test
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pack, unpack } from '../src/pack.ts';

// The same numbers on every run.
let seed = 7;
const any = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
/** Quarter turns on plan, as pack.ts has them. */
const TURNS = [[1, 0, 0, 1], [0, -1, 1, 0], [-1, 0, 0, -1], [0, 1, -1, 0]];

/** A shape of so many triangles, anywhere within three metres. */
function shape(triangles) {
  const corners = new Float32Array(triangles * 9);
  for (let i = 0; i < corners.length; i++) corners[i] = any() * 3;
  return corners;
}

/** The same shape with its first corner somewhere else, turned by quarter turns on plan. */
function moved(from, turn, at) {
  const [xx, xz, zx, zz] = TURNS[turn];
  const to = new Float32Array(from.length);
  for (let i = 0; i < from.length; i += 3) {
    const x = from[i] - from[0];
    const z = from[i + 2] - from[2];
    to[i] = at[0] + x * xx + z * xz;
    to[i + 1] = at[1] + from[i + 1] - from[1];
    to[i + 2] = at[2] + x * zx + z * zz;
  }
  return to;
}

/** An imported file with these shapes, one after the other. */
function filed(shapes) {
  const positions = new Float32Array(shapes.reduce((sum, s) => sum + s.length, 0));
  const items = [];
  let at = 0;
  shapes.forEach((s, i) => {
    positions.set(s, at);
    items.push({ id: i, kind: i % 2 ? 'IFCDOOR' : 'IFCFURNISHINGELEMENT', color: i * 7, start: at / 3, count: s.length / 3 });
    at += s.length;
  });
  return { project: JSON.stringify({ name: 'A building' }), sources: { a: [0, 1] }, positions, items };
}

/** As a saved project holds it: written out and read in again. */
const saved = (packed) => JSON.parse(JSON.stringify(packed));
const copies = (packed) => packed.items.filter((item) => 'of' in item).length;
/** The farthest any corner is from where it was, in metres. */
const farthest = (a, b) => a.reduce((most, value, i) => Math.max(most, Math.abs(value - b[i])), 0);
/** What is known of each shape, without what a reader leaves open. */
const plain = (items) => items.map(({ id, kind, color, start, count }) => ({ id, kind, color, start, count }));

/** A building in which twenty shapes stand six hundred times, most of them moved and turned. */
function building() {
  const first = Array.from({ length: 20 }, (_, i) => shape(4 + i));
  // Each of them once as it is, so that the number of copies is known.
  const all = [...first];
  while (all.length < 600) {
    const one = first[Math.floor(any() * first.length)];
    all.push(any() < 0.1 ? one : moved(one, Math.floor(any() * 4), [any() * 200 - 100, any() * 60, any() * 200 - 100]));
  }
  return filed(all);
}

test('a shape that stands many times is kept once, and every corner comes back', async () => {
  const data = building();
  const packed = await pack(data);
  assert.equal(packed.v, 2);
  // All but the first of each shape.
  assert.equal(copies(packed), 580);
  const back = await unpack(saved(packed));
  assert.equal(back.positions.length, data.positions.length);
  // Within 0.06 mm.
  assert.ok(farthest(back.positions, data.positions) < 6e-5, `${farthest(back.positions, data.positions)} m`);
  assert.deepEqual(plain(back.items), plain(data.items));
  assert.deepEqual([back.sources, JSON.parse(back.project)], [data.sources, { name: 'A building' }]);
  // It is the smaller for it: the same number of shapes, none like another, is several times the size.
  const whole = await pack(filed(data.items.map((item) => shape(item.count / 3))));
  assert.ok(packed.positions.length * 4 < whole.positions.length, `${packed.positions.length} against ${whole.positions.length}`);
});

test('a file in which nothing repeats is written as it always was', async () => {
  const data = filed(Array.from({ length: 30 }, (_, i) => shape(3 + i)));
  const packed = await pack(data);
  assert.deepEqual([packed.v, copies(packed)], [1, 0]);
  const back = await unpack(saved(packed));
  assert.ok(farthest(back.positions, data.positions) < 1.1e-5);
  assert.deepEqual(plain(back.items), plain(data.items));
});

test('shapes that only look alike are kept in full', async () => {
  const one = shape(6);
  // The same but for one corner, a millimetre off.
  const near = moved(one, 0, [5, 0, 5]);
  near[10] += 0.001;
  // The same seen in a mirror.
  const mirrored = Float32Array.from(one, (value, i) => (i % 3 === 0 ? -value : value));
  for (const other of [near, mirrored]) {
    const data = filed([one, other]);
    const packed = await pack(data);
    assert.equal(copies(packed), 0);
    assert.ok(farthest((await unpack(saved(packed))).positions, data.positions) < 1.1e-5);
  }
});

test('shapes handed over one at a time give the same file', async () => {
  const data = building();
  const one = (i) => data.positions.slice(data.items[i].start * 3, (data.items[i].start + data.items[i].count) * 3);
  assert.deepEqual(await pack({ ...data, positions: one }), await pack(data));
  // A shape that is not as long as it says is refused, not written.
  await assert.rejects(pack({ ...data, positions: (i) => one(i).subarray(3) }), /not as long as it says/);
});

test('a damaged file is refused, so that the project opens without its details', async () => {
  const packed = saved(await pack(building()));
  const copy = packed.items.findIndex((item) => 'of' in item);
  const damaged = (change) => {
    const file = saved(packed);
    change(file);
    return unpack(file);
  };
  const cases = {
    'a copy of a shape that is not there': (file) => { file.items[copy].of = 99999; },
    'a copy of a copy': (file) => { file.items[copy].of = packed.items.findIndex((item, i) => 'of' in item && i !== copy); },
    'a copy of a shape of another size': (file) => { file.items[copy].of = packed.items.findIndex((item) => !('of' in item) && item.count !== packed.items[copy].count); },
    'a turn that is none': (file) => { file.items[copy].turn = 7; },
    'a place that is no number': (file) => { file.items[copy].at = [0, null, 0]; },
    'a shape past the end of the corners': (file) => { file.items.find((item) => !('of' in item)).start = 1e7; },
    'corners cut short': (file) => { file.positions = file.positions.slice(0, 200); },
    'a version nobody knows': (file) => { file.v = 3; },
    'no project': (file) => { delete file.project; },
  };
  for (const [what, change] of Object.entries(cases)) assert.equal(await damaged(change), null, what);
  for (const nothing of [null, undefined, 'filed', 7, {}]) assert.equal(await unpack(nothing), null);
  // Untouched, it is read.
  assert.ok(await unpack(packed));
});
