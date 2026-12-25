/**
 * Module worker: decodes off the main thread so a large model does not freeze
 * the page. Used by <rvt-viewer>; usable directly:
 *
 *   const w = new Worker(new URL('rvt-web-viewer/worker', import.meta.url), { type: 'module' });
 *   w.postMessage({ type: 'open', id: 1, bytes, mode, limits }, [bytes.buffer]);
 *
 * worker → page: { type: 'info', id, metadata, summary }
 *                { type: 'progress', id, stage, done, total }
 *                { type: 'ready', id, glb, scene, ifcTypes, diagnostics, phases }
 *                { type: 'result', id, value }      (reply to a 'call')
 *                { type: 'error', id, message }
 * page → worker: { type: 'call', id, method, args } with method one of
 *                elementInfo, toIfc, toPlanSvg, schedule, scheduleCsv, savedParameters
 */

import { initRvt, openRvt, readRvtInfo } from './index.js';

let doc = null;
const CALLABLE = new Set([
  'elementInfo',
  'toIfc',
  'toPlanSvg',
  'schedule',
  'scheduleCsv',
  'savedParameters',
]);

const text = (err) => (err instanceof Error ? err.message : String(err));

self.addEventListener('message', async (ev) => {
  const msg = ev.data;
  try {
    if (msg.type === 'open') {
      await initRvt(msg.wasm);
      doc = null;
      self.postMessage({ type: 'info', id: msg.id, ...(await readRvtInfo(msg.bytes)) });
      const opened = await openRvt(msg.bytes, {
        mode: msg.mode,
        limits: msg.limits ?? null,
        onProgress: (stage, done, total) =>
          self.postMessage({ type: 'progress', id: msg.id, stage, done, total }),
      });
      doc = opened;
      const glb = opened.toGlb();
      self.postMessage(
        {
          type: 'ready',
          id: msg.id,
          glb,
          scene: opened.scene,
          ifcTypes: opened.ifcTypes,
          diagnostics: opened.diagnostics,
          phases: opened.phases,
        },
        [glb.buffer],
      );
    } else if (msg.type === 'call') {
      if (!doc) throw new Error('no file is open');
      if (!CALLABLE.has(msg.method)) throw new Error(`unknown method ${msg.method}`);
      self.postMessage({ type: 'result', id: msg.id, value: doc[msg.method](...(msg.args ?? [])) });
    }
  } catch (err) {
    self.postMessage({ type: 'error', id: msg.id, message: text(err) });
  }
});
