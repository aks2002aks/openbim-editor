/**
 * The library: every component, door and window family, by category, with a picture of each. Picking one puts it
 * in hand, ready to place; a door or window is first added to the project's types.
 */

import { Editor, library, newProject } from './core';
import { dialog, el } from './dialogs';
import { FAMILIES } from './library';
import type { OpeningType, Project, Store } from './model';

interface Entry {
  name: string;
  category: string;
  size: string;
  model: () => Project;
  pick: () => void;
}

/** One family by itself: a component standing on a floor, or a door or window in a piece of wall. */
function alone(put: (p: Project, level: string) => void): Project {
  const p = newProject('l');
  put(p, 'l');
  return p;
}

let editor: Editor | null = null;
/** The model as a small picture, seen from a corner above. */
function picture(canvas: HTMLCanvasElement, project: Project, front: number): void {
  editor ??= new Editor('library');
  editor.load(JSON.stringify(project));
  const built = editor.scene();
  const at = built.positions;
  const items = JSON.parse(built.items) as { role: string; color?: number; transparency?: number; start: number; count: number }[];
  built.free();
  // Turned a little and looked down on; no perspective.
  const [turn, tilt] = [front + 0.55, 0.42];
  const [ct, st, ci, si] = [Math.cos(turn), Math.sin(turn), Math.cos(tilt), Math.sin(tilt)];
  const faces: { v: number[][]; rgb: number[]; alpha: number }[] = [];
  let [x0, x1, y0, y1] = [Infinity, -Infinity, Infinity, -Infinity];
  const ROLE: Record<string, number> = { door: 0xa9784a, glass: 0x9fd0ea, wall: 0xe3dfd6 };
  for (const item of items) {
    const colour = item.color ?? ROLE[item.role] ?? 0xcfc8ba;
    const alpha = 1 - Math.min(75, item.role === 'glass' ? Math.max(55, item.transparency ?? 0) : (item.transparency ?? 0)) / 100;
    for (let i = item.start; i < item.start + item.count; i += 3) {
      const v: number[][] = [];
      for (let k = 0; k < 3; k++) {
        const [x, y, z] = [at[(i + k) * 3], at[(i + k) * 3 + 1], at[(i + k) * 3 + 2]];
        const [a, b] = [x * ct - z * st, x * st + z * ct];
        v.push([a, y * ci - b * si, b * ci + y * si]);
      }
      const [u, w] = [v[1].map((n, k) => n - v[0][k]), v[2].map((n, k) => n - v[0][k])];
      const n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
      const l = Math.hypot(...n) || 1;
      if (n[2] <= 0) continue; // it faces away
      const light = 0.62 + 0.38 * Math.max(0, (n[0] * 0.35 + n[1] * 0.75 + n[2] * 0.55) / l);
      faces.push({ v, rgb: [16, 8, 0].map((s) => ((colour >> s) & 255) * light), alpha });
      for (const q of v) [x0, x1, y0, y1] = [Math.min(x0, q[0]), Math.max(x1, q[0]), Math.min(y0, q[1]), Math.max(y1, q[1])];
    }
  }
  // Point by point with a depth each, so that nothing shows through what stands before it; glass last, over the rest.
  const { width, height } = canvas;
  const ctx = canvas.getContext('2d')!;
  const image = ctx.createImageData(width, height);
  const depth = new Float32Array(width * height).fill(-Infinity);
  const scale = Math.min((width - 16) / Math.max(x1 - x0, 0.01), (height - 16) / Math.max(y1 - y0, 0.01));
  const [ox, oy] = [width / 2 - ((x0 + x1) / 2) * scale, height / 2 + ((y0 + y1) / 2) * scale];
  for (const f of [...faces.filter((x) => x.alpha === 1), ...faces.filter((x) => x.alpha < 1)]) {
    const [a, b, c] = f.v.map((q) => [ox + q[0] * scale, oy - q[1] * scale, q[2]]);
    const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (Math.abs(area) < 1e-9) continue;
    const [left, right] = [Math.max(0, Math.floor(Math.min(a[0], b[0], c[0]))), Math.min(width - 1, Math.ceil(Math.max(a[0], b[0], c[0])))];
    const [top, bottom] = [Math.max(0, Math.floor(Math.min(a[1], b[1], c[1]))), Math.min(height - 1, Math.ceil(Math.max(a[1], b[1], c[1])))];
    for (let y = top; y <= bottom; y++) {
      for (let x = left; x <= right; x++) {
        const s = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area;
        const t = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area;
        // `s` is the share of c and `t` of b; a hair over the edge closes the joints between triangles.
        if (s < -1e-3 || t < -1e-3 || s + t > 1.001) continue;
        const z = a[2] + t * (b[2] - a[2]) + s * (c[2] - a[2]);
        const i = y * width + x;
        if (z < depth[i] - 1e-6) continue;
        if (f.alpha === 1) depth[i] = z;
        const [p, was] = [i * 4, image.data[i * 4 + 3] / 255];
        for (let k = 0; k < 3; k++) image.data[p + k] = f.rgb[k] * f.alpha + (was ? image.data[p + k] : f.rgb[k]) * (1 - f.alpha);
        image.data[p + 3] = 255 * (f.alpha + was * (1 - f.alpha));
      }
    }
  }
  ctx.putImageData(image, 0, 0);
}

const mm = (v: number): string => String(Math.round(v * 1000));

export function openLibrary(store: Store, start: 'component' | 'door' | 'window', use: (tool: 'component' | 'door' | 'window') => void): void {
  const { box, body, foot } = dialog('Load family', true);
  box.classList.add('library');
  const entries: Entry[] = [
    ...FAMILIES.map((f) => ({
      name: f.name,
      category: f.category,
      size: `${mm(f.width)} × ${mm(f.depth)} × ${mm(f.height)}`,
      model: () => alone((p, levelId) => p.components.push({ id: 'c', levelId, family: f.id, x: 0, y: 0, rotation: 0, width: f.width, depth: f.depth, height: f.height } as Project['components'][number])),
      pick: () => {
        store.family = f.id;
        use('component');
      },
    })),
    ...library.openingFamilies.map((t) => ({
      name: t.family ?? t.name,
      category: t.kind === 'door' ? 'Doors' : 'Windows',
      size: `${mm(t.width)} × ${mm(t.height)}`,
      model: () =>
        alone((p, levelId) => {
          const length = t.width + 0.5;
          p.openingTypes.push(t);
          p.walls.push({ id: 'w', levelId, ax: 0, ay: 0, bx: length, by: 0, thickness: 0.15, height: t.sill + t.height + 0.3 } as Project['walls'][number]);
          p.openings.push({ id: 'o', wallId: 'w', kind: t.kind, offset: length / 2, width: t.width, height: t.height, sill: t.sill, type: t.id } as Project['openings'][number]);
        }),
      pick: () => {
        // Once in the project it is a type like any other: its size can be changed in Door & window types.
        if (!store.project.openingTypes.some((x) => x.id === t.id)) store.putOpeningType(t as OpeningType);
        if (t.kind === 'door') store.doorTypeId = t.id;
        else store.windowTypeId = t.id;
        use(t.kind);
      },
    })),
  ];
  const categories = [...new Set(entries.map((e) => e.category))].sort();
  let shown = start === 'door' ? 'Doors' : start === 'window' ? 'Windows' : 'Furniture';
  const search = el('input', { type: 'search', placeholder: 'Search all families' });
  const list = el('div', { class: 'settings-tabs' });
  const grid = el('div', { class: 'library-grid' });
  body.append(list, el('div', { class: 'settings-page' }, search, grid));
  // A picture is drawn when it comes into view: there are hundreds.
  const waiting = new Map<Element, () => void>();
  const seen = new IntersectionObserver((found) => {
    for (const f of found) {
      if (!f.isIntersecting) continue;
      waiting.get(f.target)?.();
      waiting.delete(f.target);
      seen.unobserve(f.target);
    }
  });
  box.addEventListener('close', () => seen.disconnect());
  const draw = () => {
    const words = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const found = entries.filter((e) => (words.length ? words.every((w) => `${e.name} ${e.category}`.toLowerCase().includes(w)) : e.category === shown));
    for (const b of list.children) b.setAttribute('aria-selected', String(!words.length && (b as HTMLElement).dataset.category === shown));
    waiting.clear();
    grid.replaceChildren(
      ...found.map((e) => {
        const canvas = el('canvas', { width: 300, height: 220 });
        const card = el('button', { type: 'button', class: 'family', title: `${e.name}, ${e.size} mm` }, canvas, el('strong', { textContent: e.name }), el('small', { textContent: words.length ? `${e.category} · ${e.size}` : e.size }));
        waiting.set(canvas, () => picture(canvas, e.model(), 0));
        seen.observe(canvas);
        card.addEventListener('click', () => {
          e.pick();
          box.close();
        });
        return card;
      }),
    );
    foot.textContent = found.length ? `${found.length} famil${found.length === 1 ? 'y' : 'ies'}. Click one, then click in the plan to place it.` : 'Nothing is called that.';
  };
  for (const c of categories) {
    const b = el('button', { type: 'button', textContent: `${c} (${entries.filter((e) => e.category === c).length})` });
    b.dataset.category = c;
    b.addEventListener('click', () => {
      shown = c;
      search.value = '';
      draw();
    });
    list.append(b);
  }
  search.addEventListener('input', draw);
  draw();
  search.focus();
}
