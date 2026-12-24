/**
 * Reading an IFC file's geometry, to show it as a reference model.
 * The reader (web-ifc) is fetched only when a file is linked.
 */

import * as THREE from 'three';
import wasmUrl from 'web-ifc/web-ifc.wasm?url';

/** The shapes of an IFC file as one object, in the editor's axes (metres, +Y up), and how many elements had any. */
export async function readIfc(bytes: Uint8Array): Promise<{ root: THREE.Group; elements: number }> {
  const { IfcAPI } = await import('web-ifc');
  const api = new IfcAPI();
  await api.Init((path: string, prefix: string) => (path.endsWith('.wasm') ? wasmUrl : prefix + path), true);
  const model = api.OpenModel(bytes);
  if (model < 0) throw new Error('It is not an IFC file this reader understands.');
  const root = new THREE.Group();
  let elements = 0;
  try {
    api.StreamAllMeshes(model, (mesh) => {
      const placed = mesh.geometries;
      if (placed.size()) elements++;
      for (let i = 0; i < placed.size(); i++) {
        const part = placed.get(i);
        const data = api.GetGeometry(model, part.geometryExpressID);
        // Six numbers a vertex: where it is and which way it faces.
        const vertices = api.GetVertexArray(data.GetVertexData(), data.GetVertexDataSize());
        const indices = api.GetIndexArray(data.GetIndexData(), data.GetIndexDataSize());
        const positions = new Float32Array(vertices.length / 2);
        for (let v = 0; v < vertices.length / 6; v++) positions.set(vertices.subarray(v * 6, v * 6 + 3), v * 3);
        const geometry = new THREE.BufferGeometry();
        geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
        geometry.setIndex(new THREE.BufferAttribute(Uint32Array.from(indices), 1));
        geometry.applyMatrix4(new THREE.Matrix4().fromArray(part.flatTransformation));
        geometry.computeVertexNormals();
        root.add(new THREE.Mesh(geometry));
        data.delete();
      }
    });
  } finally {
    api.CloseModel(model);
  }
  return { root, elements };
}
