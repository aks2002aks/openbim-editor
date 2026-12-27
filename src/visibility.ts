/**
 * What a view shows: which categories are turned off in the plan and in 3D,
 * which elements are hidden for now, and which phase the views are looking at.
 * This is about the screen, not the model, so it lives in the interface and is
 * remembered per browser, not saved in the project.
 */

import type { PlanItem, SceneItem } from './core';
import { allFamilies, type Component, type Member, type Project, type Selection } from './model';
import { Filter, filterColours, filterLines, readFilters } from './filters';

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

/** The trades a view can leave out: what each is called, and what is part of it. */
export type Trade = 'mechanical' | 'electrical' | 'plumbing';
export const TRADES: [id: Trade, name: string, parts: string][] = [
  ['mechanical', 'Mechanical', 'ducts, refrigerant and heating pipes, air conditioners, fans, boilers and radiators'],
  ['electrical', 'Electrical', 'conduits, cable trays, lights, ceiling fans, sockets, switches, panels and alarms'],
  ['plumbing', 'Plumbing', 'water, waste and rainwater pipes, toilets, sinks, showers, water heaters, tanks, water pumps and fire pumps'],
];

const AIR = /refrigerant|chilled|condenser|heating|\b(hvac|air|ac)\b/i;
const WATER = /fire pump|jockey|water|rain|drain|sewage|septic|sewer|sanitary|waste|sprinkler|borewell/i;
const FOLDERS: Record<string, Trade> = {
  'Mechanical equipment': 'mechanical', 'Air terminals': 'mechanical', 'Duct accessories': 'mechanical',
  'Electrical equipment': 'electrical', 'Electrical fixtures': 'electrical', 'Lighting fixtures': 'electrical',
  'Plumbing fixtures': 'plumbing', 'Pipe accessories': 'plumbing',
};

/** The trade a run belongs to; null for what is no service, such as a beam. */
export function tradeOfRun(p: Project, m: Member): Trade | null {
  if (m.role === 'conduit' || m.role === 'tray') return 'electrical';
  if (m.role === 'duct') return 'mechanical';
  if (m.role !== 'pipe') return null;
  // A pipe is plumbing, unless what it is made of or its system says that it heats or cools the air.
  const system = p.systems?.find((s) => s.id === p.data?.[m.id]?.system);
  const material = p.materials.find((x) => x.id === m.materialId)?.name ?? '';
  return AIR.test(`${system?.kind ?? ''} ${system?.name ?? ''} ${material}`) ? 'mechanical' : 'plumbing';
}

/** The trade a component belongs to; null for furniture and the like. `family` is its own. */
export function tradeOfComponent(c: Component, family: { name: string; category: string } | undefined): Trade | null {
  if (!family) return null;
  const folder = FOLDERS[family.category];
  // A tank or a pump is for whatever its mark says: the library has one shape for oil, water and the rest.
  if (folder === 'mechanical') return (WATER.test(c.mark ?? '') || /fire pump|jockey/i.test(family.name)) && !AIR.test(c.mark ?? '') ? 'plumbing' : 'mechanical';
  if (folder) return folder;
  if (/smoke detector|exit sign|fire alarm|outlet annotation|switch annotation/i.test(family.name)) return 'electrical';
  return /^(sprinkler|floor drain)/i.test(family.name) ? 'plumbing' : null;
}

/** What each trade has in a project: its runs, and its fixtures and equipment, by element id. */
export function tradesOf(p: Project): Record<Trade, { runs: string[]; items: string[] }> {
  const out = { mechanical: { runs: [], items: [] }, electrical: { runs: [], items: [] }, plumbing: { runs: [], items: [] } } as Record<Trade, { runs: string[]; items: string[] }>;
  for (const m of p.members) {
    const trade = tradeOfRun(p, m);
    if (trade) out[trade].runs.push(m.id);
  }
  const families = new Map(allFamilies(p).map((f) => [f.id, f]));
  for (const c of p.components) {
    const trade = tradeOfComponent(c, families.get(c.family));
    if (trade) out[trade].items.push(c.id);
  }
  return out;
}

const STORAGE_KEY = 'web-bim-editor.view';

/** Kinds of plan: each shows the categories its drawing is about. */
export const PLAN_TYPES: [id: string, name: string, hidden: string[]][] = [
  ['floor', 'Floor plan', ['areaplan']],
  ['ceiling', 'Reflected ceiling plan', ['floor', 'room', 'door', 'stair', 'ramp', 'railing', 'component', 'structure', 'services', 'underlay', 'roof', 'areaplan']],
  ['structural', 'Structural plan', ['door', 'window', 'room', 'ceiling', 'roof', 'component', 'services', 'railing', 'tag', 'text', 'underlay', 'areaplan']],
  ['area', 'Area plan', ['door', 'window', 'floor', 'ceiling', 'roof', 'column', 'stair', 'ramp', 'railing', 'component', 'structure', 'services', 'underlay', 'topo', 'pad', 'shaft', 'extrusion']],
  ['services', 'Services plan', ['room', 'ceiling', 'roof', 'component', 'railing', 'structure', 'underlay', 'areaplan']],
  // A drafting view shows none of the model: only the drafting made in it, once it is kept under a name.
  ['drafting', 'Drafting view', []],
];

export class ViewSettings {
  planHidden = new Set<string>();
  /** What rooms are coloured by in the plan: nothing, their name, their department or their size. */
  colourFill: '' | 'name' | 'department' | 'area' = '';
  view3dHidden = new Set<string>();
  /** Elements hidden with Hide in view, until Unhide all. Not remembered between sessions. */
  hiddenIds = new Set<string>();
  /** Whether reinforcement is shown in 3D, with the concrete round it seen through. */
  rebar = false;
  /** The height above the level the plan is cut at, in metres. */
  cutHeight = 1.2;
  /** How much the plan shows of each element. */
  detail: 'coarse' | 'medium' | 'fine' = 'medium';
  /** What the plan is cropped to: nothing (''), the level's model ('extent') or a callout's id. */
  crop = '';

  /** View depth: whether the plan looks down to the level below and shows its walls faintly. */
  showBelow = true;
  /** How a rule draws the lines of the elements it fits: 'dashed' or 'heavy'. */
  filterLines = new Map<string, string>();

  /** Colours given to single elements in the views, by element id, as '#rrggbb'. Kept for the session. */
  overrides = new Map<string, string>();
  /** Rules that colour elements by what they are, and the colour each element takes from them. */
  filters: Filter[] = readFilters();
  filterColours = new Map<string, string>();

  /** Work out the rules' colours for a project. Returns whether any element's colour changed. */
  applyFilters(project: Project): boolean {
    const all = filterColours(project, this.filters);
    // A rule that hides gives the word 'hide' in place of a colour.
    const next = new Map([...all].filter(([, c]) => c !== 'hide'));
    this.filterLines = filterLines(project, this.filters);
    const hidden = new Set([...all].filter(([, c]) => c === 'hide').map(([id]) => id));
    const same = next.size === this.filterColours.size && [...next].every(([id, c]) => this.filterColours.get(id) === c) && hidden.size === this.filterHidden.size && [...hidden].every((id) => this.filterHidden.has(id));
    this.filterColours = next;
    this.filterHidden = hidden;
    return !same;
  }

  /** The trades left out of the plan and of 3D. */
  tradesHidden = new Set<Trade>();
  /** Whether only their lines are left out, and their fixtures and equipment stay. */
  linesOnly = false;
  private tradeHidden = new Set<string>();
  /** Work out what that leaves out of a project. Returns whether that is different now. */
  applyTrades(project: Project): boolean {
    const all = this.tradesHidden.size ? tradesOf(project) : null;
    const next = new Set(all ? [...this.tradesHidden].flatMap((t) => (this.linesOnly ? all[t].runs : [...all[t].runs, ...all[t].items])) : []);
    const same = next.size === this.tradeHidden.size && [...next].every((id) => this.tradeHidden.has(id));
    this.tradeHidden = next;
    return !same;
  }

  /** The elements a rule hides. */
  filterHidden = new Set<string>();

  /** Whether an element is left out of the views: hidden by itself, by a rule, or with its trade. */
  isHidden(id: string): boolean {
    return this.hiddenIds.has(id) || this.filterHidden.has(id) || this.tradeHidden.has(id);
  }

  /** The colour an element is drawn in, if it has one of its own or a rule gives it one. */
  colourOf(id: string): string | undefined {
    return this.overrides.get(id) ?? this.filterColours.get(id);
  }

  /** The design option the views show, or '' for the first. */
  option = '';

  /** The kept drafting view being shown, by its id; empty in every other view. */
  draftingView = '';

  /**
   * Whether something is left out because of the view it belongs to: drafting made in a drafting view shows
   * there only, and a drafting view shows nothing else. `id` is null for what belongs to no element.
   */
  inOtherView(p: Project, id: string | null): boolean {
    const own = id ? (p.data?.[id] as { view?: string } | undefined)?.view : undefined;
    return this.draftingView ? own !== this.draftingView : !!own;
  }

  /** Whether an element is left out of the views because it belongs to a design option other than the one shown. */
  inOtherOption(p: Project, id: string): boolean {
    const own = p.optionOf?.[id];
    if (!own || !p.options?.length) return false;
    return own !== this.shownOption(p, p.options.find((o) => o.id === own)?.set ?? '');
  }

  /** The option shown for each named set of options; the options in no set go by `option`. */
  optionBySet = new Map<string, string>();

  /** The option of a set that the views show: the one chosen, or the set's first. */
  shownOption(p: Project, set: string): string {
    const inSet = (p.options ?? []).filter((o) => (o.set ?? '') === set);
    const chosen = set ? this.optionBySet.get(set) : this.option;
    return inSet.some((o) => o.id === chosen) ? chosen! : (inSet[0]?.id ?? '');
  }

  /** How a phase's view shows work that was there before it, and work it takes down. */
  phaseShow: { existing: 'grey' | 'normal' | 'hide'; demolished: 'red' | 'hide' } = { existing: 'grey', demolished: 'red' };

  /** Each element's status as this view shows it, from its status at the phase. */
  shownStatuses<T extends Record<string, 'existing' | 'demolished' | 'hidden'>>(statuses: T): Record<string, 'existing' | 'demolished' | 'hidden'> {
    const out: Record<string, 'existing' | 'demolished' | 'hidden'> = {};
    for (const [id, status] of Object.entries(statuses)) {
      if (status === 'existing') {
        if (this.phaseShow.existing === 'grey') out[id] = 'existing';
        else if (this.phaseShow.existing === 'hide') out[id] = 'hidden';
      } else if (status === 'demolished') out[id] = this.phaseShow.demolished === 'hide' ? 'hidden' : 'demolished';
      else out[id] = status;
    }
    return out;
  }

  /** The phase the views look at, or '' to show everything as it is. */
  phase = '';
  private listeners = new Set<() => void>();

  constructor() {
    try {
      const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}');
      this.planHidden = new Set(saved.planHidden ?? []);
      this.view3dHidden = new Set(saved.view3dHidden ?? []);
      this.tradesHidden = new Set(saved.tradesHidden ?? []);
      this.linesOnly = saved.linesOnly === true;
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
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ planHidden: [...this.planHidden], view3dHidden: [...this.view3dHidden], tradesHidden: [...this.tradesHidden], linesOnly: this.linesOnly }));
    } catch {
      // The settings still apply for this session.
    }
    for (const fn of this.listeners) fn();
  }
}

/** The colours a colour-fill plan gives its values, in the order the values are met. */
const FILL_COLOURS = ['#7fb3d5', '#f0b27a', '#82c99d', '#c39bd3', '#f7dc6f', '#f1948a', '#76d7c4', '#b2babb', '#e59866', '#85929e'];

/** What a room is coloured by under a scheme: its name, its department, or the band its area falls in. */
export function fillValue(room: { name: string; department?: string; points: { x: number; y: number }[] }, scheme: string): string {
  if (scheme === 'name') return room.name;
  if (scheme === 'department') return room.department || 'No department';
  const area = Math.abs(room.points.reduce((sum, p, i) => sum + p.x * room.points[(i + 1) % room.points.length].y - room.points[(i + 1) % room.points.length].x * p.y, 0)) / 2;
  return area < 10 ? 'Under 10 m²' : area < 20 ? '10 to 20 m²' : area < 40 ? '20 to 40 m²' : 'Over 40 m²';
}

/** The legend of a colour-fill plan for a level: each value met, with its colour. */
export function fillLegend(p: Project, levelId: string, scheme: string): [value: string, colour: string][] {
  const values: string[] = [];
  for (const room of p.rooms.filter((r) => r.levelId === levelId)) {
    const v = fillValue(room, scheme);
    if (!values.includes(v)) values.push(v);
  }
  return values.map((v, i) => [v, FILL_COLOURS[i % FILL_COLOURS.length]]);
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
      return (item as { own?: boolean }).own ? 'areaplan' : 'room';
    case 'member':
      return item.role === 'beam' || item.role === 'strip' || item.role === 'brace' ? 'structure' : 'services';
    case 'fitting':
      return 'services';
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
  if (sel.kind === 'member') return ['beam', 'strip', 'brace'].includes(p.members.find((m) => m.id === sel.id)?.role ?? '') ? 'structure' : 'services';
  if (sel.kind === 'footing') return 'structure';
  return sel.kind;
}
