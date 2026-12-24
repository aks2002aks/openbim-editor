/**
 * Decodes a Revit file off the main thread and replies with it as glTF binary.
 *   page → worker: { bytes: Uint8Array }
 *   worker → page: { type: 'progress', stage, done, total }
 *                  { type: 'ready', glb: Uint8Array, entities: number, release: unknown }
 *                  { type: 'error', message }
 */
import { openRvt, readRvtInfo } from 'rvt-web-viewer';

self.addEventListener('message', async (ev: MessageEvent<{ bytes: Uint8Array }>) => {
  try {
    const { metadata } = await readRvtInfo(ev.data.bytes);
    const doc = await openRvt(ev.data.bytes, {
      onProgress: (stage, done, total) => self.postMessage({ type: 'progress', stage, done, total }),
    });
    const glb = doc.toGlb();
    const entities = (doc.model as { entities?: unknown[] }).entities?.length ?? 0;
    const release = metadata?.revit_version ?? null;
    (self as unknown as Worker).postMessage({ type: 'ready', glb, entities, release }, [glb.buffer]);
  } catch (err) {
    self.postMessage({ type: 'error', message: err instanceof Error ? err.message : String(err) });
  }
});
