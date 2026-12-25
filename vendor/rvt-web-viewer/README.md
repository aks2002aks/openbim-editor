# rvt-web-viewer

Open and render Autodesk Revit files (`.rvt`, `.rfa`, `.rte`, `.rft`) in the browser or in Node. No Revit install, no cloud conversion, no upload: the file is decoded inside the tab.

The decoding is done by [rvt-rs](https://github.com/DrunkOnJava/rvt-rs) (Apache-2.0), a clean-room Rust reader, compiled to WebAssembly and shipped in `wasm/`. This package adds a small JavaScript API, a `<rvt-viewer>` custom element drawn with Three.js, and a command-line converter.

## What to expect

rvt-rs does not recover everything Revit would show. How much geometry comes out depends on the Revit release that saved the file and on the element type: some elements are drawn from their real profile or Revit's saved mesh, others as their bounding box, and some are left out. Every open returns `diagnostics` that say what was approximated or omitted. See rvt-rs's README and `docs/support-matrix.json` for the current state per release.

## Build the decoder

`wasm/` is not checked in until you build it:

```bash
npm run build:wasm
```

This clones rvt-rs at the commit pinned in `scripts/build-wasm.sh`, compiles it for `wasm32-unknown-unknown` and runs `wasm-bindgen`. It needs a Rust toolchain (1.87 or newer) with that target.

## Use

```bash
npm install rvt-web-viewer three
```

The element:

```html
<rvt-viewer src="/models/house.rvt" style="height: 600px"></rvt-viewer>
<script type="module">
  import 'rvt-web-viewer/element';
  const viewer = document.querySelector('rvt-viewer');
  viewer.addEventListener('rvt-select', (e) => console.log(e.detail.info));
  // viewer.load(file) takes a File, Blob, ArrayBuffer, Uint8Array, Response or URL
</script>
```

Events: `rvt-info` (metadata, before the model is decoded), `rvt-progress`, `rvt-load`, `rvt-error`, `rvt-select`. Methods: `load`, `fit`, `select`, `setTypeVisible`, `elementInfo`, `exportGlb`, `exportIfc`, `exportScheduleCsv`, `exportPlanSvg`, `dispose`. It decodes in a module worker and accepts a dropped file unless `no-drop` is set.

The API, without a DOM (browser, worker or Node 20+):

```js
import { openRvt, readRvtInfo } from 'rvt-web-viewer';

const { metadata } = await readRvtInfo(file);   // fast, no model decode
const doc = await openRvt(file);
const glb = doc.toGlb();                        // glTF 2.0 binary, metres, +Y up
const ifc = doc.toIfc();                        // IFC4 STEP
console.log(doc.ifcTypes, doc.diagnostics);
```

The command line:

```bash
npx rvt-convert model.rvt --info --glb model.glb --ifc model.ifc
```

## Develop

```bash
npm install
npm run dev      # demo page
npm test
```

Bundlers: the worker and the `.wasm` are referenced with `new URL(..., import.meta.url)`, which Vite and webpack 5 resolve. Elsewhere, call `initRvt(urlOrBytes)` first to say where `rvt_bg.wasm` is.

## License

Apache-2.0, as rvt-rs. Autodesk and Revit are trademarks of Autodesk, Inc.; this project is not affiliated with Autodesk.
