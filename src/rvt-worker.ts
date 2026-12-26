/**
 * Decodes a Revit file off the main thread and replies with it as glTF binary.
 *   page → worker: { bytes: Uint8Array, want?: 'model' }
 *   worker → page: { type: 'progress', stage, done, total }
 *                  { type: 'ready', glb: Uint8Array, entities: number, release: unknown,
 *                    levels: { name, elevation in metres }[] }
 *                  { type: 'model', model, ifc: string, entities: number, release: unknown } when asked
 *                    for 'model': the reader's own model of the file's elements, and the shapes it
 *                    recovers as IFC4, for turning into editable elements
 *                  { type: 'error', message }
 */
import { openRvt, plain, readRvtInfo } from 'rvt-web-viewer';

self.addEventListener('message', async (ev: MessageEvent<{ bytes: Uint8Array; want?: 'model' }>) => {
  try {
    const { metadata } = await readRvtInfo(ev.data.bytes);
    const doc = await openRvt(ev.data.bytes, {
      onProgress: (stage, done, total) => self.postMessage({ type: 'progress', stage, done, total }),
    });
    const entities = (doc.model as { entities?: unknown[] }).entities?.length ?? 0;
    const release = metadata?.revit_version ?? null;
    if (ev.data.want === 'model') return void self.postMessage({ type: 'model', model: plain(doc.model), ifc: doc.toIfc(), entities, release });
    const storeys = (plain(doc.model) as { building_storeys?: { name: string; elevation_feet: number }[] }).building_storeys ?? [];
    const levels = storeys.map((s) => ({ name: s.name, elevation: s.elevation_feet * 0.3048 }));
    const glb = doc.toGlb();
    (self as unknown as Worker).postMessage({ type: 'ready', glb, entities, release, levels }, [glb.buffer]);
  } catch (err) {
    self.postMessage({ type: 'error', message: err instanceof Error ? err.message : String(err) });
  }
});
