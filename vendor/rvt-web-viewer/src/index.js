/**
 * rvt-web-viewer: read Autodesk Revit files in the browser or Node.
 *
 * The decoding is done by rvt-rs (https://github.com/DrunkOnJava/rvt-rs,
 * Apache-2.0) compiled to WebAssembly and shipped in ../wasm. This module is
 * the small JavaScript API over it. Nothing is uploaded: the file's bytes go
 * from memory into the wasm instance and nowhere else.
 */

import init, * as rvt from '../wasm/rvt.js';

const isNode =
  typeof process !== 'undefined' && !!process.versions?.node && typeof window === 'undefined';

let ready = null;

/**
 * Load the decoder. Called for you by every other function; call it yourself
 * to preload, or to say where the .wasm is when your bundler moves it.
 *
 * @param {string | URL | Request | Response | BufferSource | WebAssembly.Module} [source]
 */
export function initRvt(source) {
  if (!ready) {
    ready = (async () => {
      let src = source;
      if (src === undefined) {
        const url = new URL('../wasm/rvt_bg.wasm', import.meta.url);
        if (isNode && url.protocol === 'file:') {
          const { readFile } = await import('node:fs/promises');
          src = await readFile(url);
        } else {
          src = url;
        }
      }
      return init({ module_or_path: src });
    })();
    ready.catch(() => {
      ready = null;
    });
  }
  return ready;
}

/** Anything that holds a file's bytes. */
export async function toBytes(input) {
  if (input instanceof Uint8Array) return input;
  if (input instanceof ArrayBuffer) return new Uint8Array(input);
  if (ArrayBuffer.isView(input)) {
    return new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
  }
  if (typeof Blob !== 'undefined' && input instanceof Blob) {
    return new Uint8Array(await input.arrayBuffer());
  }
  if (typeof Response !== 'undefined' && input instanceof Response) {
    if (!input.ok) throw new Error(`could not fetch the file: HTTP ${input.status}`);
    return new Uint8Array(await input.arrayBuffer());
  }
  if (typeof input === 'string' || input instanceof URL) {
    if (isNode && !/^https?:/i.test(String(input))) {
      const { readFile } = await import('node:fs/promises');
      return new Uint8Array(await readFile(input));
    }
    return toBytes(await fetch(input));
  }
  throw new TypeError('expected a File, Blob, ArrayBuffer, Uint8Array, Response, URL or path');
}

/** serde-wasm-bindgen hands maps over as `Map`; make them plain for JSON. */
export function plain(value) {
  if (value instanceof Map) {
    return Object.fromEntries([...value].map(([k, v]) => [String(k), plain(v)]));
  }
  if (Array.isArray(value)) return value.map(plain);
  if (value && typeof value === 'object' && Object.getPrototypeOf(value) === Object.prototype) {
    const out = {};
    for (const [k, v] of Object.entries(value)) out[k] = plain(v);
    return out;
  }
  return value;
}

/**
 * What a file says about itself (release, build, title, GUID, stream list),
 * read without decoding the model. Fast even on very large files.
 */
export async function readRvtInfo(input) {
  await initRvt();
  const bytes = await toBytes(input);
  let metadata = null;
  try {
    metadata = plain(rvt.fileMetadata(bytes));
  } catch {
    metadata = null; // an unreadable BasicFileInfo is not a failed open
  }
  return { metadata, summary: plain(rvt.quickSummary(bytes)) };
}

/**
 * Decode a Revit file into a model.
 *
 * @param input File, Blob, ArrayBuffer, Uint8Array, Response, URL or (Node) path
 * @param {object} [options]
 * @param {'scaffold'|'typed-no-geometry'|'geometry'|'strict'} [options.mode]
 *   Export quality bar. 'scaffold' (default) always opens what it can; the
 *   stronger ones throw when the file cannot meet them.
 * @param {object} [options.limits] { largeModel, maxStreamBytes, maxInflateBytes, savedMeshes, phase }
 * @param {(stage: string, done: number, total: number|null) => void} [options.onProgress]
 */
export async function openRvt(input, options = {}) {
  await initRvt();
  const bytes = await toBytes(input);
  const { mode = 'scaffold', limits = null, onProgress } = options;
  const result = rvt.openRvtBytesWithDiagnosticsModeAndOpenLimits(
    bytes,
    mode,
    limits,
    onProgress ?? (() => {}),
  );
  return new RvtDocument(bytes, result);
}

/** A decoded Revit file. `model` is rvt-rs's IfcModel, as it serialises it. */
export class RvtDocument {
  constructor(bytes, result) {
    this.bytes = bytes;
    this.model = result.model;
    this.diagnostics = plain(result.diagnostics);
    this.phases = result.phases ?? [];
    this._scene = null;
  }

  /** Project → storey → element tree. */
  get scene() {
    return (this._scene ??= rvt.buildSceneGraph(this.model));
  }

  /** The IFC types present, for layer toggles. */
  get ifcTypes() {
    return rvt.distinctIfcTypes(this.scene);
  }

  /** glTF 2.0 binary (metres, +Y up). Each mesh node's extras carry entityIndex and ifcType. */
  toGlb() {
    return rvt.modelToGlb(this.model);
  }

  /** IFC4 STEP text. */
  toIfc() {
    return rvt.modelToIfcStep(this.model);
  }

  /** A plan view as an SVG string. */
  toPlanSvg(options = null) {
    return rvt.renderPlanSvg(this.model, options);
  }

  /** Flat element table. */
  schedule() {
    return plain(rvt.buildSchedule(this.model));
  }

  /** @param {'elements'|'rooms'} kind */
  scheduleCsv(kind = 'elements', { metric = true, excel = false } = {}) {
    return rvt.scheduleCsv(this.model, kind, metric, excel);
  }

  /** Display-ready properties of one element, by its entity index. */
  elementInfo(entityIndex) {
    try {
      return plain(rvt.elementInfoPanel(this.model, entityIndex)) ?? null;
    } catch {
      return null;
    }
  }

  /** Saved Revit parameters of elements, by ElementId. */
  savedParameters(elementIds, limits = null) {
    return JSON.parse(rvt.savedParameters(this.bytes, Float64Array.from(elementIds), limits));
  }
}

export { rvt as bindings };
