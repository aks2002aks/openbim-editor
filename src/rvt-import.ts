/**
 * Reading a Revit file into this editor's own project format.
 *
 * The open Revit reader (rvt-rs) decodes an .rvt into a model of its elements: each with its Revit name and
 * id, its level, where it stands, its size, its host and its type's layers. This file maps that model
 * straight onto our elements: levels by their Revit names, straight walls on their own lines with their
 * types and layers, curtain walls from their panels, doors and windows in their host walls, floors by their
 * outlines, rooms with their numbers and names, and placed families as components of their size.
 *
 * Kinds the model does not describe well enough to map by their own numbers (floors, roofs, stairs, columns
 * and the rest) are taken from the shapes the reader recovers, as an IFC file's are; the project handed in
 * here already holds those. What is mapped directly replaces the same element measured from its shape.
 */

import type { Component, Opening, Project, Room, Slab, Wall } from './model';

const FOOT = 0.3048;

/** One element of the reader's model, as far as this file uses it. */
interface RvtElement {
  kind: string;
  ifc_type?: string;
  name?: string;
  type_guid?: string;
  storey_index?: number | null;
  location_feet?: [number, number, number];
  rotation_radians?: number | null;
  extrusion?: { width_feet: number; depth_feet: number; height_feet: number; profile_override?: { ArbitraryClosed?: { points: [number, number][] } } | null } | null;
  property_set?: { properties?: { name: string; value?: { value?: unknown } }[] } | null;
  host_element_index?: number | null;
  material_layer_set_index?: number | null;
  whole?: number;
  parts?: number[];
  /** On an opening cut in a wall: the wall it is cut in, and its outline in that wall's own frame (along the wall from where the wall is placed, and up from its base). */
  host?: number;
  outline_feet?: [number, number][];
}

/** The reader's model of a Revit file, as far as this file uses it. */
export interface RvtModel {
  project_name?: string;
  entities?: RvtElement[];
  building_storeys?: { name: string; elevation_feet: number }[];
  materials?: { name: string; color_packed?: number; transparency?: number }[];
  material_layer_sets?: { name: string; layers: { material_index?: number | null; thickness_feet: number }[] }[];
}

/** What was mapped straight from the Revit model. */
export interface RvtMapped {
  levels: number;
  walls: number;
  curtainWalls: number;
  doors: number;
  windows: number;
  wallOpenings: number;
  wallTypes: number;
  materials: number;
  floors: number;
  rooms: number;
  components: number;
}

const round = (v: number) => Math.round(v * 10_000) / 10_000;

/** Revit keeps a colour as blue, green, red; ours is red, green, blue. */
const colour = (packed: number | undefined) => {
  const c = packed ?? 0x808080;
  return ((c & 0xff) << 16) | (c & 0xff00) | ((c >> 16) & 0xff);
};

/**
 * Map the Revit model onto `project`, which already holds what was measured from the file's shapes.
 * The project is changed in place and should be read again by the core afterwards, which checks it.
 */
export function applyRvtModel(project: Project, model: RvtModel): RvtMapped {
  const made: RvtMapped = { levels: 0, walls: 0, curtainWalls: 0, doors: 0, windows: 0, wallOpenings: 0, wallTypes: 0, materials: 0, floors: 0, rooms: 0, components: 0 };
  const entities = model.entities ?? [];
  if (model.project_name) project.name = model.project_name;

  // Levels: those found from the shapes, given their Revit names; any other storey of the file is added.
  const storeys = model.building_storeys ?? [];
  const levelOf: string[] = storeys.map((storey, i) => {
    const elevation = round(storey.elevation_feet * FOOT);
    let level = project.levels.find((l) => Math.abs(l.elevation - elevation) < 0.01);
    if (!level) {
      const above = storeys.map((s) => s.elevation_feet * FOOT).filter((e) => e > elevation + 0.01).sort((a, b) => a - b)[0];
      level = { id: `rvt-level-${i + 1}`, name: storey.name, elevation, height: round(above !== undefined ? above - elevation : 3) };
      project.levels.push(level);
    }
    level.name = storey.name || level.name;
    made.levels++;
    return level.id;
  });
  project.levels.sort((a, b) => a.elevation - b.elevation);
  const levelAt = (index: number | null | undefined) => levelOf[index ?? 0] ?? project.levels[0].id;
  const elevationOf = (levelId: string) => project.levels.find((l) => l.id === levelId)?.elevation ?? 0;

  // Materials, with the colours and see-through Revit gives them.
  const materialId = (index: number | null | undefined): string => {
    const source = index === null || index === undefined ? undefined : model.materials?.[index];
    if (!source) return project.materials[0].id;
    const id = `rvt-material-${index}`;
    if (!project.materials.some((m) => m.id === id)) {
      project.materials.push({ ...project.materials[0], id, name: source.name, category: 'Revit', description: 'From the Revit file', color: colour(source.color_packed), transparency: Math.round((source.transparency ?? 0) * 100), surfacePattern: 'none', cutPattern: 'solid' });
      made.materials++;
    }
    return id;
  };

  // Wall types: a Revit type's layers, outside to inside, in their materials. The thickest layer is its core.
  const typeId = (index: number | null | undefined): string | undefined => {
    const set = index === null || index === undefined ? undefined : model.material_layer_sets?.[index];
    if (!set?.layers.length) return undefined;
    const id = `rvt-walltype-${index}`;
    if (!project.types.some((t) => t.id === id)) {
      const thickest = Math.max(...set.layers.map((l) => l.thickness_feet));
      project.types.push({
        id,
        kind: 'wall',
        name: set.name,
        function: 'Exterior',
        layers: set.layers.filter((l) => l.thickness_feet > 1e-6).map((l) => ({ function: l.thickness_feet === thickest ? 'Structure' : 'Finish 1', materialId: materialId(l.material_index), thickness: round(l.thickness_feet * FOOT), core: l.thickness_feet === thickest })),
      });
      made.wallTypes++;
    }
    return id;
  };

  // The same element measured from its shape is known by the name the reader gave it.
  const values = (project.values ??= {});
  const measured = new Map<string, string>();
  for (const [id, v] of Object.entries(values)) if (typeof v['ifc-name'] === 'string') measured.set(v['ifc-name'] as string, id);
  const replaced = new Set<string>();
  const named = (id: string, e: RvtElement) => {
    const twin = e.name ? measured.get(e.name) : undefined;
    if (twin) {
      replaced.add(twin);
      delete values[twin];
    }
    if (e.name) values[id] = { ...(values[id] ?? {}), 'rvt-name': e.name };
  };

  const walls = new Map<number, Wall>();
  /** For each wall, how far its start is along it from the point Revit places it at, in metres. */
  const startOf = new Map<number, number>();
  const add = (index: number, e: RvtElement, wall: Wall) => {
    walls.set(index, wall);
    named(wall.id, e);
  };

  entities.forEach((e, index) => {
    if (e.kind !== 'BuildingElement' || !e.location_feet) return;
    const levelId = levelAt(e.storey_index);
    if ((e.ifc_type === 'IFCWALL' || e.ifc_type === 'IFCWALLSTANDARDCASE') && e.extrusion && e.extrusion.width_feet > 0.05) {
      // A straight wall: the middle of its body, the way it runs, and its length, thickness and height.
      const [cx, cy, cz] = e.location_feet.map((v) => v * FOOT);
      // The reader gives some walls no rotation and says instead that they are thin across and long in depth: those run
      // along the other axis.
      const deep = !e.extrusion.profile_override && e.extrusion.depth_feet > e.extrusion.width_feet;
      const [long, thick] = deep ? [e.extrusion.depth_feet, e.extrusion.width_feet] : [e.extrusion.width_feet, e.extrusion.depth_feet];
      const turn = (e.rotation_radians ?? 0) + (deep ? Math.PI / 2 : 0);
      // Its two ends along its own line, from the point it is placed at: half its length each way, or for a
      // wall with an outline of its own (cut at a join, say) the middle of that outline's end at each side.
      const own = e.extrusion.profile_override?.ArbitraryClosed?.points?.map((q) => q[0]).sort((x, y) => x - y);
      const [from, to] = own && own.length >= 4 ? [((own[0] + own[1]) / 2) * FOOT, ((own[own.length - 1] + own[own.length - 2]) / 2) * FOOT] : [(-long * FOOT) / 2, (long * FOOT) / 2];
      const [ux, uy] = [Math.cos(turn), Math.sin(turn)];
      startOf.set(index, from);
      const type = typeId(e.material_layer_set_index);
      const layered = project.types.find((t) => t.id === type);
      const wall: Wall = {
        id: `rvt-wall-${e.type_guid ?? index}`,
        levelId,
        // Revit's y runs up the plan; ours runs down it.
        ax: round(cx + ux * from),
        ay: round(-(cy + uy * from)),
        bx: round(cx + ux * to),
        by: round(-(cy + uy * to)),
        thickness: round(layered ? layered.layers.reduce((t, l) => t + l.thickness, 0) : thick * FOOT),
        height: round(e.extrusion.height_feet * FOOT),
        ...(type ? { type } : {}),
      };
      const lift = round(cz - elevationOf(levelId));
      if (Math.abs(lift) > 1e-3) wall.baseOffset = lift;
      add(index, e, wall);
      made.walls++;
    } else if (e.ifc_type === 'IFCCURTAINWALL') {
      // A curtain wall is known by its panels: it runs through their middles, as long as they reach.
      const panels = (entities.find((a) => a.kind === 'Aggregate' && a.whole === index)?.parts ?? []).map((i) => entities[i]).filter((p) => p?.location_feet && p.extrusion);
      if (panels.length < 1) return;
      const turn = panels[0].rotation_radians ?? e.rotation_radians ?? 0;
      const [ux, uy] = [Math.cos(turn), Math.sin(turn)];
      const origin = panels[0].location_feet!;
      const along = panels.flatMap((p) => {
        const s = (p.location_feet![0] - origin[0]) * ux + (p.location_feet![1] - origin[1]) * uy;
        return [s - p.extrusion!.width_feet / 2, s + p.extrusion!.width_feet / 2];
      });
      const [from, to] = [Math.min(...along), Math.max(...along)];
      const foot = Math.min(...panels.map((p) => p.location_feet![2]));
      const head = Math.max(...panels.map((p) => p.location_feet![2] + p.extrusion!.height_feet));
      if (to - from < 0.2) return;
      const middle = (list: number[]) => [...list].sort((a, b) => a - b)[Math.floor(list.length / 2)];
      const wall: Wall = {
        id: `rvt-wall-${e.type_guid ?? index}`,
        levelId,
        ax: round((origin[0] + ux * from) * FOOT),
        ay: round(-(origin[1] + uy * from) * FOOT),
        bx: round((origin[0] + ux * to) * FOOT),
        by: round(-(origin[1] + uy * to) * FOOT),
        thickness: 0.1,
        height: round((head - foot) * FOOT),
        curtain: { u: round(middle(panels.map((p) => p.extrusion!.width_feet)) * FOOT), v: round(middle(panels.map((p) => p.extrusion!.height_feet)) * FOOT), mullion: 0.05 },
      };
      const lift = round(foot * FOOT - elevationOf(levelId));
      if (Math.abs(lift) > 1e-3) wall.baseOffset = lift;
      add(index, e, wall);
      // Its panels are part of it here, not elements of their own.
      for (const p of panels) if (p.name && measured.has(p.name)) replaced.add(measured.get(p.name)!);
      made.curtainWalls++;
    }
  });

  // An element's outline in plan: the one Revit keeps for it, or the rectangle of its size, set where it
  // stands and turned as it is turned. Revit's y runs up the plan; ours runs down it.
  const outline = (e: RvtElement) => {
    const [cx, cy] = e.location_feet!;
    const [w, d] = [e.extrusion!.width_feet / 2, e.extrusion!.depth_feet / 2];
    const local = e.extrusion!.profile_override?.ArbitraryClosed?.points ?? [[-w, -d], [w, -d], [w, d], [-w, d]];
    const [cos, sin] = [Math.cos(e.rotation_radians ?? 0), Math.sin(e.rotation_radians ?? 0)];
    return local.map(([x, y]) => ({ x: round((cx + x * cos - y * sin) * FOOT), y: round(-(cy + x * sin + y * cos) * FOOT) }));
  };
  const said = (e: RvtElement, name: string) => {
    const v = e.property_set?.properties?.find((p) => p.name === name)?.value?.value;
    return v === undefined || v === null ? '' : String(v);
  };
  const slabs: Slab[] = [];
  const rooms: Room[] = [];
  const components: Component[] = [];
  entities.forEach((e, index) => {
    if (e.kind !== 'BuildingElement' || !e.location_feet || !e.extrusion) return;
    const levelId = levelAt(e.storey_index);
    if (e.ifc_type === 'IFCSLAB' && said(e, 'RevitClass') === 'Floor' && e.extrusion.height_feet > 0.01) {
      // A floor: its outline, and how thick it is. Ours has its top at its level.
      const slab = { id: `rvt-floor-${e.type_guid ?? index}`, levelId, kind: 'floor', points: outline(e), thickness: round(e.extrusion.height_feet * FOOT), pitch: 0 } as Slab;
      if (slab.points.length < 3) return;
      slabs.push(slab);
      named(slab.id, e);
      made.floors++;
    } else if (e.ifc_type === 'IFCSPACE') {
      // A room: its outline, with the number and name Revit gives it.
      const points = outline(e);
      if (points.length < 3) return;
      const title = [said(e, 'RoomNumber'), said(e, 'RoomName')].filter(Boolean).join(' ') || e.name || 'Room';
      rooms.push({ id: `rvt-room-${e.type_guid ?? index}`, levelId, name: title, points });
      made.rooms++;
    } else if ((e.ifc_type === 'IFCFURNITURE' || e.ifc_type === 'IFCBUILDINGELEMENTPROXY') && said(e, 'RevitClass') === 'FamilyInstance') {
      // A placed family: a box of its size, of a family made here for its Revit type and named after it.
      const [width, depth, height] = [e.extrusion.width_feet, e.extrusion.depth_feet, e.extrusion.height_feet].map((v) => round(Math.max(v * FOOT, 0.02)));
      const title = [said(e, 'FamilyName'), said(e, 'TypeName')].filter(Boolean).join(': ') || e.name || 'Revit family';
      const family = `rvt-family-${title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || index}`;
      const families = (project.families ??= []);
      if (!families.some((f) => f.id === family)) {
        families.push({ id: family, name: title, category: e.ifc_type === 'IFCFURNITURE' ? 'Furniture' : 'Generic models', width, depth, height, materialId: project.materials[0].id, parts: [{ x: 0, y: height / 2, z: 0, sx: width, sy: height, sz: depth }] });
      }
      const component = { id: `rvt-component-${e.type_guid ?? index}`, levelId, family, x: round(e.location_feet[0] * FOOT), y: round(-e.location_feet[1] * FOOT), rotation: round((-(e.rotation_radians ?? 0) * 180) / Math.PI), width, depth, height } as Component;
      components.push(component);
      named(component.id, e);
      made.components++;
    }
  });

  // Doors and windows, each in the wall Revit hosts it in: how far along that wall, how wide and high, and its sill.
  const openings: Opening[] = [];
  entities.forEach((e, index) => {
    if (e.kind !== 'BuildingElement' || (e.ifc_type !== 'IFCDOOR' && e.ifc_type !== 'IFCWINDOW') || !e.location_feet || !e.extrusion) return;
    const host = e.host_element_index === null || e.host_element_index === undefined ? undefined : walls.get(e.host_element_index);
    if (!host) return;
    const length = Math.hypot(host.bx - host.ax, host.by - host.ay) || 1;
    const [x, y, z] = [e.location_feet[0] * FOOT, -e.location_feet[1] * FOOT, e.location_feet[2] * FOOT];
    // Measured along the wall: a door given without a rotation in a wall along the other axis has its width in its depth.
    const facing = Math.abs(Math.cos(e.rotation_radians ?? 0) * (host.bx - host.ax) - Math.sin(e.rotation_radians ?? 0) * (host.by - host.ay)) / length;
    const width = Math.min((facing < 0.5 ? e.extrusion.depth_feet : e.extrusion.width_feet) * FOOT, length - 0.02);
    const offset = Math.min(length - width / 2, Math.max(width / 2, ((x - host.ax) * (host.bx - host.ax) + (y - host.ay) * (host.by - host.ay)) / length));
    const sill = Math.max(0, z - elevationOf(host.levelId) - (host.baseOffset ?? 0));
    const height = Math.min(e.extrusion.height_feet * FOOT, host.height - sill);
    if (width < 0.05 || height < 0.05) return;
    const kind = e.ifc_type === 'IFCDOOR' ? 'door' : 'window';
    const opening = { id: `rvt-${kind}-${e.type_guid ?? index}`, wallId: host.id, kind, offset: round(offset), width: round(width), height: round(height), sill: round(sill) } as Opening;
    openings.push(opening);
    named(opening.id, e);
    if (kind === 'door') made.doors++;
    else made.windows++;
  });

  // An opening cut in a wall with no door or window in it: its outline is given in the wall's own frame.
  entities.forEach((e, index) => {
    if (e.kind !== 'WallCutOpening' || e.host === undefined || !e.outline_feet?.length) return;
    const host = walls.get(e.host);
    const start = startOf.get(e.host);
    if (!host || start === undefined) return;
    const xs = e.outline_feet.map((q) => q[0] * FOOT);
    const zs = e.outline_feet.map((q) => q[1] * FOOT);
    const length = Math.hypot(host.bx - host.ax, host.by - host.ay);
    const [x0, x1] = [Math.max(0, Math.min(...xs) - start), Math.min(length, Math.max(...xs) - start)];
    const [sill, top] = [Math.max(0, Math.min(...zs)), Math.min(host.height, Math.max(...zs))];
    if (x1 - x0 < 0.05 || top - sill < 0.05) return;
    // From the floor up it is a doorway; with a sill, a hole in the wall. Both are types with nothing in them.
    const kind = sill < 0.02 ? 'door' : 'window';
    const type = (project.openingTypes ?? []).find((t) => t.kind === kind && t.style === 'void')?.id;
    openings.push({ id: `rvt-opening-${e.host}-${index}`, wallId: host.id, kind, offset: round((x0 + x1) / 2), width: round(x1 - x0), height: round(top - sill), sill: round(sill), ...(type ? { type } : {}) } as Opening);
    made.wallOpenings++;
  });

  // What was mapped directly takes the place of the same element measured from its shape.
  const gone = new Set([...replaced]);
  const kept = <T extends { id: string }>(list: T[] | undefined) => (list ?? []).filter((x) => !gone.has(x.id));
  const lostWalls = new Set(project.walls.filter((w) => gone.has(w.id)).map((w) => w.id));
  project.openings = project.openings.filter((o) => !gone.has(o.id) && !lostWalls.has(o.wallId));
  project.walls = [...kept(project.walls), ...walls.values()];
  project.openings.push(...openings);
  project.members = kept(project.members);
  project.columns = kept(project.columns);
  project.slabs = [...kept(project.slabs), ...slabs];
  project.rooms = [...(project.rooms ?? []), ...rooms];
  project.components = [...(project.components ?? []), ...components];
  for (const id of gone) delete values[id];
  if (Object.values(values).some((v) => 'rvt-name' in v) && !(project.parameters ?? []).some((p) => p.id === 'rvt-name')) {
    project.parameters = [...(project.parameters ?? []), { id: 'rvt-name', name: 'Revit name', category: 'all', kind: 'text' }];
  }
  return made;
}
