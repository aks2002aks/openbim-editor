#!/usr/bin/env node
// rvt-convert model.rvt [--glb out.glb] [--ifc out.ifc] [--info]
import { writeFile } from 'node:fs/promises';
import { openRvt, readRvtInfo } from './index.js';

const args = process.argv.slice(2);
const flag = (name) => {
  const i = args.indexOf(name);
  return i === -1 ? null : args.splice(i, 2)[1];
};
const glbOut = flag('--glb');
const ifcOut = flag('--ifc');
const infoOnly = args.includes('--info');
const input = args.find((a) => !a.startsWith('--'));

if (!input || (!infoOnly && !glbOut && !ifcOut)) {
  console.error('usage: rvt-convert <file.rvt> [--info] [--glb out.glb] [--ifc out.ifc]');
  process.exit(2);
}

try {
  if (infoOnly) console.log(JSON.stringify(await readRvtInfo(input), null, 2));
  if (glbOut || ifcOut) {
    const doc = await openRvt(input);
    if (glbOut) await writeFile(glbOut, doc.toGlb());
    if (ifcOut) await writeFile(ifcOut, doc.toIfc());
    console.error(`${doc.model.entities?.length ?? 0} entities, IFC types: ${doc.ifcTypes.join(', ')}`);
  }
} catch (err) {
  console.error(`rvt-convert: ${err instanceof Error ? err.message : err}`);
  process.exit(1);
}
