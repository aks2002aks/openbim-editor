/** Schedules: the model as tables of elements with their quantities. */

import { FAMILIES } from './library';
import { elementLabel, elementMaterial, polygonArea, Project, stairSteps, wallLength, wallType } from './model';

export const SCHEDULES = [
  'Walls', 'Doors', 'Windows', 'Rooms', 'Columns', 'Floors, roofs and ceilings', 'Stairs', 'Components', 'Materials',
] as const;
export type ScheduleName = (typeof SCHEDULES)[number];

export interface Schedule {
  columns: string[];
  rows: (string | number)[][];
  /** One value per column: a total, or '' where a total means nothing. */
  totals: (string | number)[];
}

const mm = (metres: number) => Math.round(metres * 1000);
const round = (value: number, places = 2) => Number(value.toFixed(places));

export function buildSchedule(p: Project, name: ScheduleName): Schedule {
  const level = (id: string) => p.levels.find((l) => l.id === id)?.name ?? '';
  const label = (kind: Parameters<typeof elementLabel>[1]['kind'], id: string) => elementLabel(p, { kind, id }) ?? '';
  let columns: string[];
  let rows: (string | number)[][];
  /** Columns that are added up in the totals row. */
  let summed: number[];

  if (name === 'Walls') {
    columns = ['Name', 'Level', 'Type', 'Function', 'Structural usage', 'Length (mm)', 'Thickness (mm)', 'Height (mm)', 'Net area (m²)', 'Volume (m³)'];
    summed = [5, 8, 9];
    rows = p.walls.map((w) => {
      const length = wallLength(w);
      // Net of the door and window openings.
      const openings = p.openings
        .filter((o) => o.wallId === w.id)
        .reduce((sum, o) => sum + o.width * Math.min(o.height, w.height - o.sill), 0);
      const area = Math.max(0, length * w.height - openings);
      const type = wallType(p, w);
      return [label('wall', w.id), level(w.levelId), type.name, type.function, w.structural ?? 'Non-bearing', mm(length), mm(w.thickness), mm(w.height), round(area), round(area * w.thickness, 3)];
    });
  } else if (name === 'Doors' || name === 'Windows') {
    const kind = name === 'Doors' ? 'door' : 'window';
    columns = ['Name', 'Level', 'Host wall', 'Width (mm)', 'Height (mm)', 'Sill height (mm)'];
    summed = [];
    rows = p.openings
      .filter((o) => o.kind === kind)
      .map((o) => {
        const wall = p.walls.find((w) => w.id === o.wallId);
        return [label('opening', o.id), wall ? level(wall.levelId) : '', wall ? label('wall', wall.id) : '', mm(o.width), mm(o.height), mm(o.sill)];
      });
  } else if (name === 'Rooms') {
    columns = ['Name', 'Level', 'Area (m²)', 'Perimeter (mm)'];
    summed = [2];
    rows = p.rooms.map((r) => {
      const perimeter = r.points.reduce((sum, q, i) => {
        const next = r.points[(i + 1) % r.points.length];
        return sum + Math.hypot(next.x - q.x, next.y - q.y);
      }, 0);
      return [r.name, level(r.levelId), round(polygonArea(r.points)), mm(perimeter)];
    });
  } else if (name === 'Columns') {
    columns = ['Name', 'Level', 'Width (mm)', 'Depth (mm)', 'Height (mm)', 'Volume (m³)'];
    summed = [5];
    rows = p.columns.map((c) => [label('column', c.id), level(c.levelId), mm(c.width), mm(c.depth), mm(c.height), round(c.width * c.depth * c.height, 3)]);
  } else if (name === 'Components') {
    columns = ['Name', 'Level', 'Family', 'Category', 'Material', 'Width (mm)', 'Depth (mm)', 'Height (mm)', 'Mark', 'Manufacturer', 'Model'];
    summed = [];
    rows = p.components.map((c) => {
      const family = FAMILIES.find((f) => f.id === c.family);
      return [
        label('component', c.id), level(c.levelId), family?.name ?? c.family, family?.category ?? '',
        elementMaterial(p, 'component', c)?.name ?? '', mm(c.width), mm(c.depth), mm(c.height), c.mark ?? '', c.manufacturer ?? '', c.model ?? '',
      ];
    });
  } else if (name === 'Materials') {
    // A take-off: the volume of each material in the walls and floors, layer by layer.
    columns = ['Material', 'Category', 'Volume (m³)', 'Mass (kg)', 'Cost'];
    summed = [2, 3, 4];
    const volumes = new Map<string, number>();
    const add = (materialId: string | undefined, volume: number) => {
      if (materialId) volumes.set(materialId, (volumes.get(materialId) ?? 0) + volume);
    };
    for (const w of p.walls) {
      const openings = p.openings
        .filter((o) => o.wallId === w.id)
        .reduce((sum, o) => sum + o.width * Math.min(o.height, w.height - o.sill), 0);
      const area = Math.max(0, wallLength(w) * w.height - openings);
      if (w.materialId) add(w.materialId, area * w.thickness);
      else for (const l of wallType(p, w).layers) add(l.materialId, area * l.thickness);
    }
    for (const s of p.slabs) {
      if (s.kind !== 'floor') continue;
      const type = p.types.find((t) => t.id === s.type);
      if (s.materialId || !type) add(s.materialId ?? 'concrete', polygonArea(s.points) * s.thickness);
      else for (const l of type.layers) add(l.materialId, polygonArea(s.points) * l.thickness);
    }
    rows = [...volumes].map(([id, volume]) => {
      const m = p.materials.find((x) => x.id === id);
      return [m?.name ?? id, m?.category ?? '', round(volume, 3), Math.round(volume * (m?.density ?? 0)), round(volume * (m?.cost ?? 0))];
    });
  } else if (name === 'Stairs') {
    columns = ['Name', 'Level', 'Width (mm)', 'Run (mm)', 'Risers', 'Riser (mm)', 'Going (mm)'];
    summed = [];
    rows = p.stairs.map((t) => {
      const rise = p.levels.find((l) => l.id === t.levelId)?.height ?? 3;
      const { count, going, riser } = stairSteps(t, rise);
      return [label('stair', t.id), level(t.levelId), mm(t.width), mm(going * count), count, mm(riser), mm(going)];
    });
  } else {
    columns = ['Name', 'Level', 'Kind', 'Area (m²)', 'Thickness (mm)', 'Volume (m³)'];
    summed = [3, 5];
    rows = p.slabs.map((s) => {
      const area = polygonArea(s.points);
      const kind = s.kind === 'roof' && s.pitch > 0 ? `Roof, ${s.pitch}° pitch` : s.kind[0].toUpperCase() + s.kind.slice(1);
      // A pitched roof is drawn as surfaces only, so it has a plan area but no volume here.
      const volume = s.kind === 'roof' && s.pitch > 0 ? 0 : area * s.thickness;
      return [label('slab', s.id), level(s.levelId), kind, round(area), mm(s.thickness), round(volume, 3)];
    });
  }

  const totals = columns.map((_, i) => {
    if (i === 0) return `${rows.length} in total`;
    if (!summed.includes(i)) return '';
    return round(rows.reduce((sum, row) => sum + Number(row[i]), 0), 3);
  });
  return { columns, rows, totals };
}

/** The schedule as CSV, for a spreadsheet. */
export function scheduleCsv(schedule: Schedule): string {
  const cell = (value: string | number) => {
    const text = String(value);
    return /[",\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
  };
  return [schedule.columns, ...schedule.rows, schedule.totals].map((row) => row.map(cell).join(',')).join('\r\n') + '\r\n';
}
