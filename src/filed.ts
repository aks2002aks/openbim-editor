/**
 * What an imported IFC file looks like itself.
 *
 * Importing measures a file's walls, doors and floors to make them editable, and
 * loses what they look like: a door becomes a plain leaf. So the file's own
 * shapes and colours are kept beside the project, and whatever is still as the
 * file has it is drawn with them. What was changed since is drawn from the
 * project. They are kept in this browser next to the autosave, not in the
 * saved file.
 */

import * as THREE from 'three';
import { Editor, type SceneItem } from './core';

/** The part of an element that has one colour. */
export interface FiledPart {
  /** The element of the project made from it; null for what could not be imported, such as an odd railing. */
  owner: string | null;
  /** Its IFC type without the IFC, in lower case. */
  kind: string;
  color?: number;
  clear: number;
  geometry: THREE.BufferGeometry;
  edges?: THREE.EdgesGeometry;
  closed?: boolean;
}

/** An imported file as it can be stored: its shapes, what was made from which, and the project as imported. */
export interface FiledData {
  project: string;
  sources: Record<string, number[]>;
  positions: Float32Array;
  items: { id: number; kind: string; color?: number; clear?: number; start: number; count: number }[];
}

export interface BuiltScene {
  positions: Float32Array;
  items: SceneItem[];
}

/** What the core makes of each element: the runs of the scene that are its. */
function byElement(scene: BuiltScene): Map<string, SceneItem[]> {
  const out = new Map<string, SceneItem[]>();
  for (const item of scene.items) {
    const held = out.get(item.id);
    if (held) held.push(item);
    else out.set(item.id, [item]);
  }
  return out;
}

export class Filed {
  readonly parts: FiledPart[];
  /** The elements the file has a shape for. */
  private readonly shaped = new Set<string>();
  private readonly original: BuiltScene;
  private readonly before: Map<string, SceneItem[]>;
  /** The colour that covers most of each element, glass aside, and of the walls together. */
  private readonly main = new Map<string, number>();

  constructor(data: FiledData) {
    const editor = new Editor('filed');
    try {
      editor.load(data.project);
      const built = editor.scene();
      this.original = { positions: built.positions, items: JSON.parse(built.items) as SceneItem[] };
      built.free();
    } finally {
      editor.free();
    }
    this.before = byElement(this.original);
    const has = new Set(data.items.map((i) => i.id));
    const owners = new Map<number, string>();
    for (const [id, from] of Object.entries(data.sources)) {
      if (!from.some((n) => has.has(n)) || !this.before.has(id)) continue;
      this.shaped.add(id);
      for (const n of from) if (!owners.has(n)) owners.set(n, id);
    }
    const most = new Map<string, Map<number, number>>();
    const count = (key: string, color: number, n: number) => {
      const held = most.get(key) ?? new Map<number, number>();
      held.set(color, (held.get(color) ?? 0) + n);
      most.set(key, held);
    };
    this.parts = data.items.map((item) => {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute('position', new THREE.BufferAttribute(data.positions.slice(item.start * 3, (item.start + item.count) * 3), 3));
      geometry.computeVertexNormals();
      const part: FiledPart = { owner: owners.get(item.id) ?? null, kind: item.kind.replace(/^IFC/, '').toLowerCase(), color: item.color, clear: item.clear ?? 0, geometry };
      if (item.color !== undefined && part.clear < 30) {
        if (part.owner) count(part.owner, item.color, item.count);
        if (part.kind.startsWith('wall')) count('', item.color, item.count);
      }
      return part;
    });
    for (const [key, held] of most) this.main.set(key, [...held].sort((a, b) => b[1] - a[1])[0][0]);
  }

  /** The elements drawn with the file's shapes now, each with how far it was carried since it was imported. */
  kept(now: BuiltScene): Map<string, [number, number, number]> {
    const out = new Map<string, [number, number, number]>();
    const after = byElement(now);
    for (const id of this.shaped) {
      const [was, is] = [this.before.get(id)!, after.get(id)];
      if (!is || is.length !== was.length) continue;
      const [a, b] = [was[0].start * 3, is[0].start * 3];
      const by: [number, number, number] = [0, 1, 2].map((k) => {
        const d = now.positions[b + k] - this.original.positions[a + k];
        return Math.abs(d) < 1e-3 ? 0 : d;
      }) as [number, number, number];
      if (was.every((item, i) => this.same(item, is[i], now, by))) out.set(id, by);
    }
    return out;
  }

  /** Whether a run of the scene is what it was, but for its place. */
  private same(was: SceneItem, is: SceneItem, now: BuiltScene, by: [number, number, number]): boolean {
    if (was.count !== is.count || was.role !== is.role || !sameFinish(was, is)) return false;
    const [a, b] = [was.start * 3, is.start * 3];
    for (let i = 0; i < was.count * 3; i++) {
      if (Math.abs(now.positions[b + i] - this.original.positions[a + i] - by[i % 3]) > 1e-3) return false;
    }
    return true;
  }

  /** The file's colour for something drawn from the project: a changed element keeps it, unless its material was changed. */
  colourFor(item: SceneItem): number | undefined {
    if (item.role === 'glass') return undefined;
    const was = this.before.get(item.id)?.find((x) => x.role === item.role);
    if (was) return sameFinish(was, item) ? this.main.get(item.id) : undefined;
    return undefined;
  }

  has(id: string): boolean {
    return this.shaped.has(id);
  }

  dispose(): void {
    for (const part of this.parts) {
      part.geometry.dispose();
      part.edges?.dispose();
    }
  }
}

const sameFinish = (a: SceneItem, b: SceneItem) => a.color === b.color && a.transparency === b.transparency && a.material === b.material;

// ---- kept in this browser, so that a reload shows the same ---------------

const FLAG = 'web-bim-editor.filed';

function inStore<T>(mode: IDBTransactionMode, run: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    const open = indexedDB.open('openbim-editor', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('filed');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const request = run(open.result.transaction('filed', mode).objectStore('filed'));
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
      request.transaction!.oncomplete = () => open.result.close();
    };
  });
}

/** Keep the open project's shapes, or drop them. A browser that refuses only loses them on a reload. */
export async function keepFiled(data: FiledData | null): Promise<void> {
  try {
    localStorage.removeItem(FLAG);
    if (!data) return void (await inStore('readwrite', (s) => s.delete('open')));
    await inStore('readwrite', (s) => s.put(data, 'open'));
    localStorage.setItem(FLAG, '1');
  } catch {
    // The project itself is saved apart from this.
  }
}

/** The shapes kept with the autosaved project, if it has any. */
export async function keptFiled(): Promise<FiledData | null> {
  try {
    if (localStorage.getItem(FLAG) !== '1') return null;
    return ((await inStore('readonly', (s) => s.get('open'))) as FiledData | undefined) ?? null;
  } catch {
    return null;
  }
}
