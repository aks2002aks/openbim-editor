/**
 * What a view shows: which categories are turned off in the plan and in 3D,
 * which elements are hidden for now, and which phase the views are looking at.
 * This is about the screen, not the model, so it lives in the interface and is
 * remembered per browser, not saved in the project.
 */

import type { PlanItem, SceneItem } from './core';
import type { Project, Selection } from './model';

/** The categories a view can turn off, with the names shown for them. */
export const CATEGORIES: [id: string, name: string][] = [
  ['wall', 'Walls'], ['door', 'Doors'], ['window', 'Windows'], ['floor', 'Floors'], ['roof', 'Roofs'],
  ['ceiling', 'Ceilings'], ['room', 'Rooms'], ['column', 'Columns'], ['stair', 'Stairs'], ['railing', 'Railings'],
  ['ramp', 'Ramps'], ['component', 'Components'], ['structure', 'Beams and footings'], ['services', 'Ducts and pipes'],
  ['extrusion', 'Extrusions'], ['shaft', 'Shaft openings'], ['topo', 'Toposurfaces'], ['pad', 'Building pads'], ['detail', 'Detail lines and regions'], ['grid', 'Grids'], ['section', 'Sections'], ['dimension', 'Dimensions'],
  ['text', 'Text'], ['tag', 'Tags'], ['underlay', 'Level below'],
];
/** The categories that have something to show in 3D. */
export const CATEGORIES_3D = new Set([
  'wall', 'door', 'window', 'floor', 'roof', 'ceiling', 'column', 'stair', 'railing', 'ramp', 'component',
  'structure', 'services', 'extrusion', 'topo',
]);

const STORAGE_KEY = 'web-bim-editor.view';

/** Kinds of plan: each shows the categories its drawing is about. */
export const PLAN_TYPES: [id: string, name: string, hidden: string[]][] = [
  ['floor', 'Floor plan', []],
  ['ceiling', 'Reflected ceiling plan', ['floor', 'room', 'door', 'stair', 'ramp', 'railing', 'component', 'structure', 'services', 'underlay', 'roof']],
  ['structural', 'Structural plan', ['door', 'window', 'room', 'ceiling', 'roof', 'component', 'services', 'railing', 'tag', 'text', 'underlay']],
  ['services', 'Services plan', ['room', 'ceiling', 'roof', 'component', 'railing', 'structure', 'underlay']],
];

export class ViewSettings {
  planHidden = new Set<string>();
  view3dHidden = new Set<string>();
  /** Elements hidden with Hide in view, until Unhide all. Not remembered between sessions. */
  hiddenIds = new Set<string>();
  /** The phase the views look at, or '' to show everything as it is. */
  phase = '';
  private listeners = new Set<() => void>();

  constructor() {
    try {
      const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}');
      this.planHidden = new Set(saved.planHidden ?? []);
      this.view3dHidden = new Set(saved.view3dHidden ?? []);
    } catch {
      // Unreadable settings: start with everything shown.
    }
  }

  subscribe(fn: () => void): void {
    this.listeners.add(fn);
  }

  /** Tell the views something changed, and remember the category settings. */
  changed(): void {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ planHidden: [...this.planHidden], view3dHidden: [...this.view3dHidden] }));
    } catch {
      // The settings still apply for this session.
    }
    for (const fn of this.listeners) fn();
  }
}

/** The category of something in the plan's display list. */
export function planCategory(item: PlanItem): string {
  switch (item.t) {
    case 'area':
      return item.kind === 'void' ? 'extrusion' : item.kind;
    case 'wallBelow':
      return 'underlay';
    case 'opening':
      return item.kind;
    case 'roomLabel':
      return 'room';
    case 'member':
      return item.role === 'beam' || item.role === 'strip' ? 'structure' : 'services';
    case 'footing':
      return 'structure';
    default:
      return item.t;
  }
}

/** The category of an element's triangles in the 3D scene. */
export function sceneCategory(item: SceneItem): string {
  if (item.kind === 'opening') return item.role === 'door' ? 'door' : 'window';
  if (item.kind === 'slab') return item.role;
  if (item.kind === 'member') return item.role === 'service' ? 'services' : 'structure';
  if (item.kind === 'footing') return 'structure';
  return item.kind;
}

/** The category of a selected element. */
export function selectionCategory(p: Project, sel: NonNullable<Selection>): string {
  if (sel.kind === 'opening') return p.openings.find((o) => o.id === sel.id)?.kind ?? 'door';
  if (sel.kind === 'slab') return p.slabs.find((s) => s.id === sel.id)?.kind ?? 'floor';
  if (sel.kind === 'member') return ['beam', 'strip'].includes(p.members.find((m) => m.id === sel.id)?.role ?? '') ? 'structure' : 'services';
  if (sel.kind === 'footing') return 'structure';
  return sel.kind;
}
