/**
 * Reading the line work of a DXF drawing, to show it under the plan.
 * Lines, polylines, circles and arcs in model space are read; blocks, text,
 * hatches and splines are not.
 */

/** Metres per drawing unit, by the file's $INSUNITS code. Unitless drawings are taken as millimetres. */
const UNIT: Record<number, number> = { 1: 0.0254, 2: 0.3048, 4: 0.001, 5: 0.01, 6: 1, 14: 0.1 };

/** A DXF's lines in plan, four numbers a segment (x1, y1, x2, y2) in metres, y down the screen. */
export function readDxf(text: string): { segments: Float32Array; entities: number } {
  const lines = text.split(/\r?\n/);
  const pairs: [number, string][] = [];
  for (let i = 0; i + 1 < lines.length; i += 2) pairs.push([Number(lines[i].trim()), lines[i + 1].trim()]);
  if (!pairs.some(([code, value]) => code === 0 && value === 'SECTION')) throw new Error('It is not a text DXF file.');

  let scale = 0.001;
  const units = pairs.findIndex(([code, value]) => code === 9 && value === '$INSUNITS');
  if (units >= 0 && pairs[units + 1]) scale = UNIT[Number(pairs[units + 1][1])] ?? 0.001;

  const start = pairs.findIndex(([code, value], i) => code === 2 && value === 'ENTITIES' && pairs[i - 1]?.[1] === 'SECTION');
  const out: number[] = [];
  let entities = 0;
  const seg = (x1: number, y1: number, x2: number, y2: number) => out.push(x1 * scale, -y1 * scale, x2 * scale, -y2 * scale);
  const path = (points: [number, number][], closed: boolean) => {
    for (let i = 0; i + 1 < points.length; i++) seg(...points[i], ...points[i + 1]);
    if (closed && points.length > 2) seg(...points[points.length - 1], ...points[0]);
  };
  const arc = (cx: number, cy: number, r: number, from: number, to: number) => {
    const sweep = ((to - from + 360) % 360 || 360) * (Math.PI / 180);
    const steps = Math.max(4, Math.ceil(sweep / (Math.PI / 16)));
    const at = (i: number): [number, number] => {
      const a = (from * Math.PI) / 180 + (sweep * i) / steps;
      return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
    };
    path(Array.from({ length: steps + 1 }, (_, i) => at(i)), false);
  };

  let i = start < 0 ? pairs.length : start + 1;
  /** A polyline being gathered from VERTEX entities. */
  let open: { points: [number, number][]; closed: boolean } | null = null;
  while (i < pairs.length) {
    const [code, type] = pairs[i];
    if (code !== 0) {
      i++;
      continue;
    }
    if (type === 'ENDSEC') break;
    // An entity's values run to the next code 0.
    let j = i + 1;
    const all: [number, number][] = [];
    while (j < pairs.length && pairs[j][0] !== 0) {
      all.push([pairs[j][0], Number(pairs[j][1])]);
      j++;
    }
    const get = (c: number, fallback = 0) => all.find(([k]) => k === c)?.[1] ?? fallback;
    if (type === 'LINE') {
      seg(get(10), get(20), get(11), get(21));
      entities++;
    } else if (type === 'LWPOLYLINE') {
      const xs = all.filter(([k]) => k === 10).map(([, v]) => v);
      const ys = all.filter(([k]) => k === 20).map(([, v]) => v);
      path(xs.map((x, k) => [x, ys[k] ?? 0] as [number, number]), (get(70) & 1) === 1);
      entities++;
    } else if (type === 'POLYLINE') {
      open = { points: [], closed: (get(70) & 1) === 1 };
    } else if (type === 'VERTEX' && open) {
      open.points.push([get(10), get(20)]);
    } else if (type === 'SEQEND' && open) {
      path(open.points, open.closed);
      open = null;
      entities++;
    } else if (type === 'CIRCLE') {
      arc(get(10), get(20), get(40), 0, 360);
      entities++;
    } else if (type === 'ARC') {
      arc(get(10), get(20), get(40), get(50), get(51));
      entities++;
    }
    i = j;
  }
  return { segments: new Float32Array(out.filter(Number.isFinite).length === out.length ? out : []), entities };
}
