/**
 * Reading an IFC file's geometry, to show it as a reference model.
 *
 * The file is read by the editor's own Rust reader (the `ifc-lite` crates,
 * compiled to WebAssembly). It is a module of its own, a few megabytes,
 * fetched the first time an IFC file is linked.
 */

import * as THREE from 'three';
import type { FiledData } from './pack';

/** The shapes of an IFC file as one object, in the editor's axes (metres, +Y up), and how many elements had any. */
export async function readIfc(bytes: Uint8Array): Promise<{ root: THREE.Group; elements: number; levels: { name: string; elevation: number }[] }> {
  const reader = await import('../core/pkg-ifc/bim_ifc.js');
  await reader.default();
  const text = new TextDecoder().decode(bytes);
  const out = reader.readIfc(text);
  const corners = out.subarray(1);
  // The file's axes have z up; the editor's have y up and the plan's y running away from the eye.
  const positions = new Float32Array(corners.length);
  for (let i = 0; i < corners.length; i += 3) {
    positions[i] = corners[i];
    positions[i + 1] = corners[i + 2];
    positions[i + 2] = -corners[i + 1];
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  const root = new THREE.Group();
  if (positions.length) root.add(new THREE.Mesh(geometry));
  return { root, elements: out[0] ?? 0, levels: storeysOf(text) };
}

/** The storeys an IFC file names, with their heights in metres. */
export function storeysOf(text: string): { name: string; elevation: number }[] {
  // Metres, or thousandths of one, or feet or inches by the size of the unit the file gives.
  const si = /IFCSIUNIT\s*\(\s*\*\s*,\s*\.LENGTHUNIT\.\s*,\s*(\$|\.\w+\.)/i.exec(text)?.[1];
  const imperial = /IFCCONVERSIONBASEDUNIT\s*\([^;]*\.LENGTHUNIT\.\s*,\s*'(\w+)'/i.exec(text)?.[1]?.toUpperCase();
  const unit = imperial === 'FOOT' ? 0.3048 : imperial === 'INCH' ? 0.0254 : si === '.MILLI.' ? 0.001 : si === '.CENTI.' ? 0.01 : 1;
  const out: { name: string; elevation: number }[] = [];
  for (const [, body] of text.matchAll(/=\s*IFCBUILDINGSTOREY\s*\(((?:'(?:[^']|'')*'|[^';])*)\)\s*;/gi)) {
    const values = body.match(/'(?:[^']|'')*'|[^,']+/g) ?? [];
    const elevation = Number(values[values.length - 1]);
    if (Number.isFinite(elevation)) out.push({ name: (values[2] ?? '').trim().replace(/^'|'$/g, '').replace(/''/g, "'") || `Storey ${out.length + 1}`, elevation: elevation * unit });
  }
  return out;
}

/** What an IFC file became when it was imported: the project, how many of each element, and what was left out by IFC type. */
export interface IfcImport {
  project: unknown;
  made: { levels: number; walls: number; doors: number; windows: number; slabs: number; shafts: number; roofs: number; stairs: number; ramps: number; railings: number; footings: number; beams: number; columns: number; wallTypes: number; names: number };
  left: Record<string, number>;
  /** What each element was made from: the numbers of the file's elements. */
  sources: Record<string, number[]>;
}

/** The file as it draws itself, for what was imported from it. Null if its shapes cannot be read that way. */
export async function readParts(bytes: Uint8Array): Promise<Pick<FiledData, 'positions' | 'items'> | null> {
  const reader = await import('../core/pkg-ifc/bim_ifc.js');
  await reader.default();
  try {
    const parts = reader.readParts(new TextDecoder().decode(bytes));
    const out = { positions: parts.positions, items: JSON.parse(parts.items) as FiledData['items'] };
    parts.free();
    return out.items.length ? out : null;
  } catch {
    return null;
  }
}

/**
 * Make an editable project from an IFC file: its walls, floors, doors, windows and columns are measured from
 * their shapes. What cannot be measured that way is counted in `left`.
 */
export async function importIfc(bytes: Uint8Array, name: string): Promise<IfcImport> {
  const reader = await import('../core/pkg-ifc/bim_ifc.js');
  await reader.default();
  return JSON.parse(reader.importIfc(new TextDecoder().decode(bytes), name)) as IfcImport;
}
