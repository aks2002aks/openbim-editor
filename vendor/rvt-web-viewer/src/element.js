/**
 * <rvt-viewer>: a custom element that opens a Revit file and draws it with
 * Three.js. Importing this module registers it.
 *
 *   <rvt-viewer src="/models/house.rvt" style="height: 600px"></rvt-viewer>
 *
 *   const el = document.querySelector('rvt-viewer');
 *   await el.load(fileFromAnInput);          // File, Blob, ArrayBuffer, URL
 *   el.addEventListener('rvt-select', (e) => console.log(e.detail.info));
 *
 * Attributes: src, mode (scaffold | typed-no-geometry | geometry | strict),
 *             no-drop (turn off drag and drop), background (CSS colour).
 * Events:     rvt-info, rvt-progress, rvt-load, rvt-error, rvt-select.
 */

import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { toBytes } from './index.js';

const STYLE = `
:host { display: block; position: relative; min-height: 200px; overflow: hidden;
        font: 13px/1.4 system-ui, sans-serif; color: #1f2933; }
canvas { display: block; width: 100%; height: 100%; outline: none; }
.status { position: absolute; left: 12px; bottom: 12px; max-width: calc(100% - 24px);
          padding: 6px 10px; border-radius: 6px; background: rgba(255,255,255,.9);
          box-shadow: 0 1px 4px rgba(0,0,0,.18); pointer-events: none; }
.status:empty { display: none; }
.status.error { color: #b42318; pointer-events: auto; user-select: text; }
:host(.dragover)::after { content: 'Drop a Revit file'; position: absolute; inset: 8px;
          display: grid; place-items: center; font-size: 18px; border-radius: 10px;
          border: 2px dashed #3b82f6; background: rgba(59,130,246,.08); }
`;

const HIGHLIGHT = new THREE.Color(0x2f7bf6);

export class RvtViewerElement extends HTMLElement {
  static observedAttributes = ['src', 'background'];

  constructor() {
    super();
    const root = this.attachShadow({ mode: 'open' });
    root.innerHTML = `<style>${STYLE}</style><canvas tabindex="0"></canvas><div class="status" part="status"></div>`;
    this._canvas = root.querySelector('canvas');
    this._status = root.querySelector('.status');
    this._worker = null;
    this._nextId = 1;
    this._openId = 0;
    this._calls = new Map();
    this._modelRoot = null;
    this._selected = [];
    this._frame = 0;
    this._hiddenTypes = new Set();
    /** Filled once a file is open. */
    this.metadata = null;
    this.summary = null;
    this.sceneGraph = null;
    this.ifcTypes = [];
    this.diagnostics = null;
    this.glb = null;
  }

  connectedCallback() {
    if (!this._renderer) this._setup();
    this._resizeObserver = new ResizeObserver(() => this._resize());
    this._resizeObserver.observe(this);
    this._resize();
    this._tick();
    const src = this.getAttribute('src');
    if (src && !this._openId) this.load(src).catch(() => {});
  }

  disconnectedCallback() {
    cancelAnimationFrame(this._frame);
    this._resizeObserver?.disconnect();
  }

  attributeChangedCallback(name, old, value) {
    if (old === value) return;
    if (name === 'src' && value && this.isConnected) this.load(value).catch(() => {});
    if (name === 'background' && this._scene) this._scene.background = new THREE.Color(value || '#f3f5f8');
  }

  /** Free the worker and the GPU resources. */
  dispose() {
    this._worker?.terminate();
    this._worker = null;
    this._clearModel();
    this._renderer?.dispose();
  }

  // ---- public API -------------------------------------------------------

  /**
   * Open a file. Resolves once it is drawn.
   * @param input File, Blob, ArrayBuffer, Uint8Array, Response or URL
   * @param {{ mode?: string, limits?: object }} [options]
   */
  async load(input, options = {}) {
    const id = (this._openId = this._nextId++);
    this._say('Reading file…');
    try {
      // Copy, so that transferring to the worker never empties the caller's buffer.
      const bytes = (await toBytes(input)).slice();
      if (id !== this._openId) return;
      const done = new Promise((resolve, reject) => this._calls.set(id, { resolve, reject }));
      this._ensureWorker().postMessage(
        {
          type: 'open',
          id,
          bytes,
          mode: options.mode ?? this.getAttribute('mode') ?? 'scaffold',
          limits: options.limits ?? null,
        },
        [bytes.buffer],
      );
      const ready = await done;
      if (id !== this._openId) return;
      this._say('Building scene…');
      await this._show(ready);
      let drawn = false;
      this._modelRoot.traverse((obj) => (drawn ||= !!obj.isMesh));
      this._say(drawn ? '' : 'The file opened, but no drawable geometry was recovered from it.');
      this._emit('rvt-load', {
        metadata: this.metadata,
        summary: this.summary,
        scene: this.sceneGraph,
        ifcTypes: this.ifcTypes,
        diagnostics: this.diagnostics,
      });
    } catch (err) {
      if (id !== this._openId) return;
      const message = err instanceof Error ? err.message : String(err);
      this._say(`Could not open this file: ${message}`, true);
      this._emit('rvt-error', { message });
      throw err;
    }
  }

  /** Display-ready properties of one element. */
  elementInfo(entityIndex) {
    return this._call('elementInfo', [entityIndex]);
  }

  /** The open model as IFC4 STEP text. */
  exportIfc() {
    return this._call('toIfc', []);
  }

  /** The open model as glTF binary. */
  exportGlb() {
    return this.glb ? this.glb.slice() : null;
  }

  /** @param {'elements'|'rooms'} kind */
  exportScheduleCsv(kind = 'elements', options = {}) {
    return this._call('scheduleCsv', [kind, options]);
  }

  exportPlanSvg(options = null) {
    return this._call('toPlanSvg', [options]);
  }

  /** Show or hide every element of an IFC type, e.g. 'IFCWALL'. */
  setTypeVisible(ifcType, visible) {
    if (visible) this._hiddenTypes.delete(ifcType);
    else this._hiddenTypes.add(ifcType);
    this._modelRoot?.traverse((obj) => {
      if (obj.userData.ifcType === ifcType) obj.visible = visible;
    });
  }

  /** Select an element by entity index (null clears), and optionally zoom to it. */
  select(entityIndex, { zoom = false } = {}) {
    for (const { mesh, material } of this._selected) mesh.material = material;
    this._selected = [];
    if (entityIndex === null || entityIndex === undefined || !this._modelRoot) return;
    const box = new THREE.Box3();
    this._modelRoot.traverse((obj) => {
      if (!obj.isMesh || entityOf(obj) !== entityIndex) return;
      this._selected.push({ mesh: obj, material: obj.material });
      const lit = obj.material.clone();
      lit.color?.copy(HIGHLIGHT);
      lit.emissive?.copy(HIGHLIGHT).multiplyScalar(0.35);
      lit.transparent = false;
      lit.opacity = 1;
      obj.material = lit;
      box.expandByObject(obj);
    });
    if (zoom && !box.isEmpty()) this._frameBox(box);
  }

  /** Frame the whole model. */
  fit() {
    if (!this._modelRoot) return;
    const box = new THREE.Box3().setFromObject(this._modelRoot);
    if (!box.isEmpty()) this._frameBox(box);
  }

  // ---- internals --------------------------------------------------------

  _setup() {
    this._renderer = new THREE.WebGLRenderer({ canvas: this._canvas, antialias: true });
    this._renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this._scene = new THREE.Scene();
    this._scene.background = new THREE.Color(this.getAttribute('background') || '#f3f5f8');
    this._camera = new THREE.PerspectiveCamera(45, 1, 0.1, 5000);
    this._camera.position.set(20, 15, 20);
    this._controls = new OrbitControls(this._camera, this._canvas);
    this._controls.enableDamping = true;
    this._scene.add(new THREE.HemisphereLight(0xffffff, 0x8a8f98, 1.1));
    const sun = new THREE.DirectionalLight(0xffffff, 1.6);
    sun.position.set(30, 60, 20);
    this._scene.add(sun);
    const fill = new THREE.DirectionalLight(0xffffff, 0.5);
    fill.position.set(-25, 20, -30);
    this._scene.add(fill);

    // A click picks; a drag orbits.
    let down = null;
    this._canvas.addEventListener('pointerdown', (e) => (down = [e.clientX, e.clientY]));
    this._canvas.addEventListener('pointerup', (e) => {
      if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) < 4) this._pick(e);
      down = null;
    });

    this.addEventListener('dragover', (e) => {
      if (this.hasAttribute('no-drop')) return;
      e.preventDefault();
      this.classList.add('dragover');
    });
    this.addEventListener('dragleave', () => this.classList.remove('dragover'));
    this.addEventListener('drop', (e) => {
      if (this.hasAttribute('no-drop')) return;
      e.preventDefault();
      this.classList.remove('dragover');
      const file = e.dataTransfer?.files?.[0];
      if (file) this.load(file).catch(() => {});
    });
  }

  _ensureWorker() {
    if (this._worker) return this._worker;
    const worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
    worker.addEventListener('message', (ev) => this._onMessage(ev.data));
    worker.addEventListener('error', (ev) => {
      const err = new Error(ev.message || 'the decoder worker failed to start');
      for (const call of this._calls.values()) call.reject(err);
      this._calls.clear();
      this._worker = null;
    });
    return (this._worker = worker);
  }

  _onMessage(msg) {
    if (msg.type === 'info') {
      if (msg.id !== this._openId) return;
      this.metadata = msg.metadata;
      this.summary = msg.summary;
      this._say('Decoding model…');
      this._emit('rvt-info', { metadata: msg.metadata, summary: msg.summary });
    } else if (msg.type === 'progress') {
      if (msg.id !== this._openId) return;
      const pct = msg.total ? ` ${Math.round((100 * msg.done) / msg.total)}%` : '';
      this._say(`Decoding: ${msg.stage}${pct}`);
      this._emit('rvt-progress', { stage: msg.stage, done: msg.done, total: msg.total });
    } else {
      const call = this._calls.get(msg.id);
      if (!call) return;
      this._calls.delete(msg.id);
      if (msg.type === 'error') call.reject(new Error(msg.message));
      else call.resolve(msg.type === 'result' ? msg.value : msg);
    }
  }

  _call(method, args) {
    if (!this._worker || !this.glb) return Promise.reject(new Error('no file is open'));
    const id = this._nextId++;
    return new Promise((resolve, reject) => {
      this._calls.set(id, { resolve, reject });
      this._worker.postMessage({ type: 'call', id, method, args });
    });
  }

  async _show(ready) {
    this.glb = ready.glb;
    this.sceneGraph = ready.scene;
    this.ifcTypes = ready.ifcTypes;
    this.diagnostics = ready.diagnostics;
    this._hiddenTypes.clear();
    const buffer = ready.glb.buffer.slice(
      ready.glb.byteOffset,
      ready.glb.byteOffset + ready.glb.byteLength,
    );
    const gltf = await new GLTFLoader().parseAsync(buffer, '');
    this._clearModel();
    this._modelRoot = gltf.scene;
    this._scene.add(gltf.scene);
    this.fit();
  }

  _clearModel() {
    this._selected = [];
    if (!this._modelRoot) return;
    this._scene.remove(this._modelRoot);
    this._modelRoot.traverse((obj) => {
      if (!obj.isMesh) return;
      obj.geometry?.dispose();
      for (const m of [].concat(obj.material)) m?.dispose();
    });
    this._modelRoot = null;
  }

  _frameBox(box) {
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    const radius = Math.max(sphere.radius, 0.5);
    const distance = radius / Math.sin((this._camera.fov * Math.PI) / 360);
    const dir = new THREE.Vector3(1, 0.7, 1).normalize();
    this._camera.near = Math.max(radius / 500, 0.01);
    this._camera.far = distance + radius * 20;
    this._camera.position.copy(sphere.center).addScaledVector(dir, distance * 1.1);
    this._camera.updateProjectionMatrix();
    this._controls.target.copy(sphere.center);
    this._controls.update();
  }

  _pick(event) {
    if (!this._modelRoot) return;
    const rect = this._canvas.getBoundingClientRect();
    const point = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      -((event.clientY - rect.top) / rect.height) * 2 + 1,
    );
    const ray = new THREE.Raycaster();
    ray.setFromCamera(point, this._camera);
    const hit = ray
      .intersectObject(this._modelRoot, true)
      .find((h) => isShown(h.object) && entityOf(h.object) !== undefined);
    const entityIndex = hit ? entityOf(hit.object) : null;
    this.select(entityIndex);
    if (entityIndex === null) {
      this._emit('rvt-select', { entityIndex: null, ifcType: null, info: null });
      return;
    }
    const ifcType = typeOf(hit.object);
    this.elementInfo(entityIndex)
      .catch(() => null)
      .then((info) => this._emit('rvt-select', { entityIndex, ifcType, info }));
  }

  _resize() {
    if (!this._renderer) return;
    const w = Math.max(this.clientWidth, 1);
    const h = Math.max(this.clientHeight, 1);
    this._renderer.setSize(w, h, false);
    this._camera.aspect = w / h;
    this._camera.updateProjectionMatrix();
  }

  _tick() {
    this._frame = requestAnimationFrame(() => this._tick());
    this._controls.update();
    this._renderer.render(this._scene, this._camera);
  }

  _say(message, isError = false) {
    this._status.textContent = message;
    this._status.classList.toggle('error', isError);
  }

  _emit(name, detail) {
    this.dispatchEvent(new CustomEvent(name, { detail, bubbles: true, composed: true }));
  }
}

/** The glTF node extras land on the node; a multi-material mesh's parts are its children. */
function tagged(obj) {
  for (let o = obj; o; o = o.parent) {
    if (o.userData && o.userData.entityIndex !== undefined) return o.userData;
  }
  return null;
}
const entityOf = (obj) => tagged(obj)?.entityIndex;
const typeOf = (obj) => tagged(obj)?.ifcType ?? null;
function isShown(obj) {
  for (let o = obj; o; o = o.parent) if (!o.visible) return false;
  return true;
}

if (!customElements.get('rvt-viewer')) customElements.define('rvt-viewer', RvtViewerElement);
