import { applyRvtModel, type RvtModel } from './rvt-import';
import { OBJLoader } from 'three/addons/loaders/OBJLoader.js';
import { STLLoader } from 'three/addons/loaders/STLLoader.js';
import * as THREE from 'three';
import {
  Column,
  Dimension,
  Detail,
  Extrusion,
  Shaft,
  SheetView,
  Topo,
  Footing,
  Member,
  Section,
  Railing,
  Ramp,
  Tag,
  TextNote,
  emptyProject,
  Grid,
  Level,
  Opening,
  parseProject,
  polygonArea,
  Project,
  Room,
  Slab,
  Stair,
  stairSteps,
  Store,
  Wall,
  assemblyType,
  Component,
  allFamilies,
  findElement,
  Selection,
  SelectionKind,
  wallLength,
  wallType,
} from './model';
import { openRender, openShopDrawings, openWorksharing, openEnergy, openScriptConsole, openViewProperties, openStructure, openSystems, openFamilies, openViewTemplates, openSelectionFilter, openShortcuts, openWarnings, openNotes, openDesignOptions, openIssues, openParameters, openRevisions, openSheetEditor, openSheetList, sheetViewName, openAssemblyEditor, openClashCheck, openMaterialBrowser, openOpeningTypes, openPhases, openVisibility } from './dialogs';
import { LOCATION_LINES, STRUCTURAL_USAGES, typeThickness } from './library';
import { Filed, keepFiled, keptFiled } from './filed';
import { pack, unpack, type FiledData } from './pack';
import { importIfc, readIfc, readParts } from './ifc-link';
import { openGraph, readGraph, runGraph } from './graph';
import { openFilters } from './filters';
import { readCloud } from './points-link';
import { fillLegend, PLAN_TYPES, TRADES, tradesOf, type Trade, ViewSettings } from './visibility';
import { readDxf } from './dxf';
import { readPdfPage } from './pdf-link';
import { fetchCentral, merge, readLink, sendCentral, watchCentral, writeLink } from './share';
import { MarkTool, paintMarks, ViewMarks, follow } from './marks';
import { changeLocks, fetchLocks, heldByOther, Locks } from './share';
import { currentUnit, feetInches, fromUnit, lengthText, lengthWithUnit, parseFeetInches, parseLength, setUnit, toUnit, Unit, UNIT_NAMES, unitLabel, unitStep } from './units';
import { beamSystem, modifyTool, PlanView, Tool, topoTool } from './plan';
import { openLibrary } from './family-library';
import { buildSchedule, coreVersion, library, planDxf, scheduleCsv, SCHEDULES, toIfc, toIfcDetailed } from './core';
import { startLive } from './live';
import { isDark, onTheme, setTheme } from './theme';
import { addProject, badge, openCollaborate, openProjects, openSetup, openShare, openSignIn } from './account';
import { get, post, refreshStatus, server } from './server';
import { openSettings } from './settings';
import { Together } from './together';
import { View3D, ViewName, VisualStyle } from './view3d';

const $ = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;
const mm = (metres: number): number => Math.round(metres * 1000);

const store = new Store();
/** What the views show: categories, hidden elements, phase. */
const view = new ViewSettings();
const plan = new PlanView($<HTMLCanvasElement>('plan'), store, view);
const view3d = new View3D($<HTMLCanvasElement>('view3d'), store, view);
// Annotation on elevations and sections, drawn over the 3D window and on the pictures made for sheets.
const markTools = $('mark-tools');
const marks: ViewMarks = new ViewMarks(
  $<HTMLCanvasElement>('view3d-marks'),
  store,
  (w, h) => {
    const map = view3d.flatMap(w, h);
    // Worked out only where something asks for them, which a view without annotation never does.
    const flat = { name: view3d.viewName, get points() { return view3d.flatPoints(); }, get boxes() { return view3d.flatBoxes(); } };
    return map ? Object.assign(Object.create(flat) as typeof flat, { map }) : null;
  },
  (message, isError) => status(message, isError),
  () => markTools.querySelectorAll<HTMLButtonElement>('button').forEach((b) => b.classList.toggle('on', b.dataset.mark === marks.tool)),
);
view3d.onFrame = () => {
  markTools.hidden = !view3d.flatMap(1, 1);
  marks.draw();
};
view3d.overlay = (ctx, _w, h, name, map) => paintMarks(ctx, follow(marks.of(name), view3d.flatBoxes(true)), map, Math.max(1, h / 420));
markTools.addEventListener('click', (e) => {
  const button = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-mark]');
  if (!button) return;
  const tool = button.dataset.mark as MarkTool;
  marks.setTool(marks.tool === tool ? '' : tool);
  const hints: Record<string, string> = {
    text: 'Text: click where it goes, type it, then Enter.',
    dim: 'Dimension: click its two points. Heights catch on the levels.',
    spot: 'Spot elevation: click a height; it catches on the levels.',
    erase: 'Erase: click an annotation to remove it.',
  };
  status(marks.tool ? `${hints[marks.tool]} Escape or the button again ends it.` : 'Annotation ended: drag pans the view again.');
});
window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && marks.tool) marks.setTool('');
});

const HINTS: Record<Tool, string> = {
  select: 'Modify: click to select. Drag open plan or a floor to move about, or hold the space bar; with Shift a drag selects in a box. Drag an element to move it, or drag a handle to stretch it; walls that meet stay joined. Alt turns snapping off. Delete removes it.',
  wall: 'Wall: click to start, click again to place. Type a length in mm and press Enter. Alt frees the angle. Esc stops.',
  door: 'Door: move over a wall and click to place. Esc returns to Select.',
  window: 'Window: move over a wall and click to place. Esc returns to Select.',
  floor: 'Floor: click each corner of the boundary; click the first corner or press Enter to finish. Backspace removes a corner.',
  roof: 'Roof: click each corner of the boundary; click the first corner or press Enter to finish. Set a pitch in Properties.',
  ceiling: 'Ceiling: click each corner of the boundary; click the first corner or press Enter to finish.',
  room: 'Room: click each corner of the boundary; click the first corner or press Enter to finish. Name it in Properties.',
  column: 'Column: click to place one. Esc returns to Modify.',
  stair: 'Stair: click the foot of the flight, then the top. It climbs one level height. Type a length in mm and press Enter.',
  grid: 'Grid: click the start of the line, then its end. Lines up the plan are numbered, lines across are lettered.',
  dimension: 'Aligned dimension: click the two points to measure between. Points snap to wall ends. Alt frees the angle.',
  text: 'Text: click where the note goes, then type its words in Properties.',
  tag: 'Tag: click an element to label it with its name. Drag the tag to move it; its leader follows.',
  railing: 'Railing: click along its path; each click adds a run. Esc stops.',
  ramp: 'Ramp: click the foot of the ramp, then the top. Set its rise and width in Properties.',
  split: 'Split: click a wall where it should be cut in two.',
  trim: 'Trim/Extend to corner: click the part of one wall to keep, then the part of the other.',
  align: 'Align: click the wall to align to, then a parallel wall to move onto its line.',
  component: 'Component: choose a family in Properties, then click to place it. Rotate it from the Modify tab.',
  curtain: 'Curtain wall: click along its path; each click adds a run. Set its grid in Properties. Esc stops.',
  beam: 'Beam: click its two ends. It hangs from the top of the level; set its size and height in Properties.',
  duct: 'Duct: click its two ends. It runs below the top of the level; set its size and height in Properties.',
  pipe: 'Pipe: click its two ends. Give it a rise in Properties to slope it.',
  truss: 'Truss: click its two ends. Set its depth in Properties before drawing.',
  brace: 'Brace: click its foot, then its head. It climbs from the floor to the top of the level; set its rise and section in Properties.',
  tray: 'Cable tray: click its two ends. It runs below the top of the level; set its size and height in Properties.',
  conduit: 'Conduit: click its two ends. Set its diameter and height in Properties.',
  beamsystem: 'Beam system: sketch a bay. Beams fill the box around it, spanning its shorter side, at the spacing in Properties.',
  footing: 'Isolated footing: click to place a pad under the level.',
  roomauto: 'Room: click inside a closed loop of walls. The boundary it would take is shown as you move. Use a room separator where a wall is missing.',
  separator: 'Room separator: click along the line; Enter or double-click finishes. It bounds rooms where there is no wall.',
  topo: 'Toposurface: click points on the ground. Each takes the height set in Properties, so change it as you go. Enter or double-click finishes.',
  pad: 'Building pad: sketch its boundary. Set its offset from the level and its thickness in Properties.',
  property: 'Property line: sketch the boundary of the plot; Enter or double-click finishes.',
  subregion: 'Subregion: sketch an area of the ground that has its own surface, such as a road or paving; Enter or double-click finishes.',
  dimlinear: 'Linear dimension: click two points. It measures across or down the plan, whichever is longer.',
  dimangular: 'Angular dimension: click the corner, then a point on each arm, then press Enter.',
  dimradial: 'Radial dimension: click the centre, then a point on the circle.',
  spot: 'Spot elevation: click a point. It reads the level\'s height, plus the ground\'s where a toposurface is under it.',
  model: 'Model line: click along a run of lines; Enter or double-click finishes. It is part of the building and shows in 3D.',
  refplane: 'Reference plane: click its two ends, then Enter. Name it in Properties.',
  dimdiameter: 'Diameter dimension: click the centre, then a point on the circle.',
  coord: 'Spot coordinate: click a point. It reads how far east and north of the origin the point is.',
  insulation: 'Insulation: click along its run; Enter or double-click finishes.',
  north: 'North arrow: click its foot, then a point the way north, then press Enter.',
  symbol: 'Symbol: click its foot, then its tip, then press Enter. Choose which symbol it is in Properties.',
  mirroraxis: 'Mirror: with elements selected, click two points of the line to mirror them across.',
  radial: 'Radial array: with elements selected, click the centre to copy them round.',
  callout: 'Callout: sketch a frame around part of the plan. Add it to a sheet to show it enlarged. Name it in Properties.',
  detail: 'Detail line: click along a run of lines; Enter or double-click finishes. It is drafting, not part of the building.',
  region: 'Filled region: sketch its boundary; Enter or double-click finishes. Set its pattern in Properties.',
  mask: 'Masking region: sketch its boundary to blank out the floors and rooms under it.',
  cloud: 'Revision cloud: sketch a boundary around what changed.',
  measure: 'Measure: click two points. The distance shows in the status bar; nothing is added to the model.',
  shaft: 'Shaft: sketch the opening’s boundary inside a floor. It cuts the floors, ceilings and flat roofs it passes. Enter or double-click finishes.',
  extrusion: 'Extrusion: sketch its boundary, then set where it starts and ends, and solid or void, in Properties.',
  section: 'Section: click the two ends of the cut line. The view looks to the left of the way you draw it; open it from the 3D view list.',
  paint: 'Paint: choose a material in Properties, then click elements to paint them.',
};

function status(message: string, isError = false): void {
  const el = $('status');
  el.textContent = message;
  el.classList.toggle('error', isError);
}

/** A message over the drawing for something just asked for: at work until the next one, gone soon after it is done. */
let noticeTimer = 0;
function notice(message: string, state: 'busy' | 'done' | 'error'): void {
  const el = $('notice');
  el.hidden = false;
  el.dataset.state = state;
  el.textContent = message;
  window.clearTimeout(noticeTimer);
  if (state !== 'busy') noticeTimer = window.setTimeout(() => (el.hidden = true), state === 'done' ? 3000 : 9000);
}

/**
 * What an AI client is doing, in the footer. It is said to work only while it builds or changes something. When it
 * only looks, or has gone quiet, the sign is grey and says that, with how long ago its last step was: nothing is
 * heard of a client between its tools, so whether it thinks or has finished is not known here. It goes with the
 * client, or after half an hour of silence.
 */
let agentTimer = 0;
const AGENT_STAYS = 30 * 60;
function agentGone(): void {
  window.clearInterval(agentTimer);
  $('agent-at-work').hidden = true;
}
function agentAtWork(tool: string, looks: boolean, by = '', ago = 0): void {
  const el = $('agent-at-work');
  const [verb, ...rest] = tool.split('_');
  const doing = { set: 'setting', split: 'splitting', cut: 'cutting', undo: 'undoing', redo: 'redoing', copy: 'copying' }[verb] ?? `${verb.replace(/e$/, '')}ing`;
  const step = [doing, ...rest].join(' ');
  const at = Date.now() - ago * 1000;
  el.title = by ? `An AI client has this project open for ${by.replace(/ \(AI\)$/, '')}` : 'An AI client has this project open';
  const show = () => {
    const since = (Date.now() - at) / 1000;
    if (since > AGENT_STAYS) return agentGone();
    const recent = since < 20;
    const minutes = Math.floor(since / 60);
    const text = recent && !looks ? `Agent is working: ${step}` : recent ? 'Agent connected, looking at the project' : `Agent connected, idle. Last step ${minutes ? `${minutes} min` : 'a moment'} ago`;
    el.hidden = false;
    el.dataset.state = recent && !looks ? 'busy' : 'idle';
    // Set only when it changes, so that it is not read out again and again.
    if (el.lastElementChild!.textContent !== text) el.lastElementChild!.textContent = text;
  };
  window.clearInterval(agentTimer);
  agentTimer = window.setInterval(show, 5000);
  show();
}

// ---- ribbon -------------------------------------------------------------

const toolButtons = [...document.querySelectorAll<HTMLButtonElement>('[data-tool]')];
const layoutButtons = [...document.querySelectorAll<HTMLButtonElement>('[data-layout].tool')];

function showTool(): void {
  for (const b of toolButtons) b.setAttribute('aria-pressed', String(b.dataset.tool === plan.tool));
  status(HINTS[plan.tool]);
  // Starting a drawing tool lets go of the selection, so Properties can show the tool's options.
  // The tools that act on the selection keep it.
  if (plan.tool !== 'select' && plan.tool !== 'mirroraxis' && plan.tool !== 'radial' && store.selection) store.select(null);
  else renderProps();
}
plan.onToolChange = showTool;
for (const b of toolButtons) b.addEventListener('click', () => plan.setTool(b.dataset.tool as Tool));

// ---- views: tabs and tiling ----------------------------------------------

/** An open view: '3d', or `plan:` and a level's id. */
type ViewId = string;
const planView = (levelId: string): ViewId => `plan:${levelId}`;
const VIEW_ICONS = {
  plan: 'M3 5h18v14H3zM3 11h8v8M15 5v6h6',
  '3d': 'M4 20V10l8-6 8 6v10h-5v-6H9v6z',
  schedule: 'M3 5h18v14H3zM3 10h18M3 15h18M9 5v14',
  sheet: 'M3 5h18v14H3zM13 15h8M13 15v4',
};

let openViews: ViewId[] = [planView(store.activeLevelId), '3d'];
let activeView: ViewId = openViews[0];
/** Tiled: the active level's plan and the 3D view side by side. Otherwise only the active tab. */
let tiled = true;
let lastLevelId = store.activeLevelId;

function icon(path: string): SVGSVGElement {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  p.setAttribute('d', path);
  svg.append(p);
  return svg;
}

/** Which views are on screen, from the open tabs, the active one and the tiling. */
function shownViews(): { plan: boolean; view3d: boolean } {
  const current = planView(store.activeLevelId);
  if (activeView === 'schedule' || activeView === 'sheet') return { plan: false, view3d: false };
  return tiled
    ? { plan: openViews.includes(current), view3d: openViews.includes('3d') }
    : { plan: activeView === current, view3d: activeView === '3d' };
}

function renderViews(): void {
  const levels = new Map(store.project.levels.map((l) => [l.id, l]));
  openViews = openViews.filter((v) => v === '3d' || v === 'schedule' || v === 'sheet' || levels.has(v.slice(5)));
  // The active level changed elsewhere (a new level, a pick in 3D): its plan comes forward.
  if (store.activeLevelId !== lastLevelId) {
    lastLevelId = store.activeLevelId;
    const current = planView(lastLevelId);
    if (!openViews.includes(current)) openViews.push(current);
    if (activeView !== '3d' || !tiled) activeView = current;
  }
  if (!openViews.includes(activeView)) activeView = openViews[openViews.length - 1] ?? '';

  const shown = shownViews();
  $('panes').dataset.layout =
    activeView === 'schedule' || activeView === 'sheet'
      ? activeView
      : shown.plan && shown.view3d ? 'split' : shown.plan ? 'plan' : shown.view3d ? '3d' : 'none';
  if (activeView === 'schedule') renderSchedule();
  if (activeView === 'sheet') renderSheet();
  const mode = tiled ? 'split' : activeView === '3d' ? '3d' : 'plan';
  for (const b of layoutButtons) b.setAttribute('aria-pressed', String(b.dataset.layout === mode));

  $('viewtabs').replaceChildren(
    ...openViews.map((id) => {
      const is3d = id === '3d';
      const isSchedule = id === 'schedule' || id === 'sheet';
      const name = is3d
        ? '{3D}'
        : id === 'schedule' ? 'Schedules' : id === 'sheet' ? 'Sheet' : (levels.get(id.slice(5))?.name ?? 'Plan');
      const tab = document.createElement('div');
      tab.className = 'viewtab';
      tab.setAttribute('role', 'tab');
      const onScreen = isSchedule
        ? activeView === id
        : is3d ? shown.view3d : shown.plan && id === planView(store.activeLevelId);
      tab.setAttribute('aria-selected', String(onScreen));
      const label = document.createElement('button');
      label.className = 'label';
      label.append(
        icon(is3d ? VIEW_ICONS['3d'] : id === 'sheet' ? VIEW_ICONS.sheet : isSchedule ? VIEW_ICONS.schedule : VIEW_ICONS.plan),
        is3d || isSchedule ? name : `Floor Plan: ${name}`,
      );
      label.addEventListener('click', () => openView(id));
      const close = document.createElement('button');
      close.className = 'close';
      close.textContent = '×';
      close.title = 'Close this view';
      close.setAttribute('aria-label', `Close ${name}`);
      close.addEventListener('click', () => closeView(id));
      tab.append(label, close);
      return tab;
    }),
  );
}

/** Open a view as a tab (or bring its tab forward). */
function openView(id: ViewId): void {
  if (!openViews.includes(id)) openViews.push(id);
  activeView = id;
  const levelId = id === '3d' || id === 'schedule' || id === 'sheet' ? null : id.slice(5);
  if (levelId && levelId !== store.activeLevelId) {
    // Another level's plan is not the drafting view that was shown.
    enterDrafting('');
    lastLevelId = levelId;
    store.setActiveLevel(levelId); // renders
  } else render();
}

function closeView(id: ViewId): void {
  openViews = openViews.filter((v) => v !== id);
  if (activeView === id) activeView = openViews[openViews.length - 1] ?? '';
  // Another plan tab takes over the plan window.
  const nextPlan = [activeView, ...openViews].find((v) => v.startsWith('plan:'));
  if (id === planView(store.activeLevelId) && nextPlan) {
    lastLevelId = nextPlan.slice(5);
    store.setActiveLevel(lastLevelId);
  } else render();
}

function setLayout(layout: string): void {
  tiled = layout === 'split';
  if (layout !== '3d' && !openViews.includes(planView(store.activeLevelId))) {
    openViews.push(planView(store.activeLevelId));
  }
  if (layout !== 'plan' && !openViews.includes('3d')) openViews.push('3d');
  if (layout === '3d') activeView = '3d';
  else if (layout === 'plan' || activeView === '' || activeView === 'schedule' || activeView === 'sheet') {
    activeView = planView(store.activeLevelId);
  }
  render();
}
for (const b of layoutButtons) b.addEventListener('click', () => setLayout(b.dataset.layout!));
$('quick-tile').addEventListener('click', () => setLayout('split'));
$('quick-3d').addEventListener('click', () => openView('3d'));
$('open-schedule').addEventListener('click', () => openView('schedule'));
$('open-sheet').addEventListener('click', () => openView('sheet'));
plan.onMessage = (text, isError) => status(text, isError);
const sidesInput = $<HTMLInputElement>('sketch-sides');
$<HTMLSelectElement>('sketch-shape').addEventListener('change', (e) => {
  plan.areaShape = (e.target as HTMLSelectElement).value as typeof plan.areaShape;
  sidesInput.hidden = plan.areaShape !== 'polygon';
  plan.cancel();
  if (plan.areaShape === 'polygon' || plan.areaShape === 'circle') status('Click the centre, then a point on the edge.');
  if (plan.areaShape === 'arc') status('Click the first corner; then for each edge, its end and a point the arc passes through. Enter or double-click finishes.');
});
sidesInput.addEventListener('change', () => {
  const sides = Number(sidesInput.value);
  if (!Number.isInteger(sides) || sides < 3 || sides > 64) {
    sidesInput.value = String(plan.polygonSides);
    return status('A polygon has from 3 to 64 sides.', true);
  }
  plan.polygonSides = sides;
});
$('open-materials').addEventListener('click', () => openMaterialBrowser(store, status));
$('open-phases').addEventListener('click', () => openPhases(store, status));
$('open-energy').addEventListener('click', () => openEnergy(store));
$('open-systems').addEventListener('click', () => openSystems(store, status));
$('open-structure').addEventListener('click', () => openStructure(store));
$('show-rebar').addEventListener('click', (e) => {
  view.rebar = !view.rebar;
  (e.currentTarget as HTMLElement).setAttribute('aria-pressed', String(view.rebar));
  view.changed();
  const count = Object.values(store.project.data ?? {}).filter((d) => d.rebar).length;
  status(view.rebar ? (count ? `Reinforcement shown in ${count} element${count === 1 ? '' : 's'}; their concrete is seen through.` : 'Nothing is reinforced yet: select a column, beam or wall foundation and tick Reinforced in Properties.') : 'Reinforcement hidden.');
});
$('load-family').addEventListener('click', () => openLibrary(store, 'component', (tool) => plan.setTool(tool)));
$('open-families').addEventListener('click', () => openFamilies(store, status, (text, fileName) => {
  // Under its own name, not the project's: the file is for other projects too.
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(link.href);
}));

// ---- the organisation server ----------------------------------------------

/** The project of the server that is open, if one is: see together.ts. */
const together = new Together(store, plan, $('plan'), status, () => void signedOut());

// ---- worksharing ----------------------------------------------------------

let stopWatching: (() => void) | null = null;
/** Listen for others synchronising with the central project this copy is linked to. */
function watchLink(): void {
  stopWatching?.();
  stopWatching = null;
  const link = readLink();
  if (!link.base || !link.name) return;
  stopWatching = watchCentral(
    link,
    (revision, user) => {
      if (revision > readLink().revision && user !== readLink().user) status(`${user} synchronised "${link.name}". Synchronise (Manage, Worksharing) to take in their changes.`);
    },
    // Someone checked something out or gave it back: read the check-outs again.
    () => void refreshLocks().catch(() => undefined),
  );
  void refreshLocks().catch(() => undefined);
}

/** Who has checked out what in the central project this copy is linked to. */
let locks: Locks = {};
function setLocks(next: Locks): void {
  locks = next;
  store.acceptHeld();
  renderProps();
}
async function refreshLocks(): Promise<Locks> {
  const link = readLink();
  setLocks(link.base && link.name ? await fetchLocks(link) : {});
  return locks;
}
// What someone else holds cannot be changed here: the store puts such a change back and says why.
store.heldBy = (id) => (together.project ? together.heldBy(id) : heldByOther(store.project, locks, readLink().user, id));
store.onRefused = (message) => status(message, true);
const checkOuts = {
  locks: () => locks,
  me: () => readLink().user,
  refresh: refreshLocks,
  /** Check out and give back. Resolves to what to tell the user. */
  async change(take: string[], give: string[]): Promise<string> {
    const link = linked();
    if (!link.base) throw new Error('This copy is not linked yet: open the central project, or create one from this project.');
    if (!link.user) throw new Error('Give your name first: a check-out is held under it.');
    const result = await changeLocks(link, take, give);
    setLocks(result.locks);
    if (!result.ok) {
      const who = [...new Set(result.held.map((k) => result.locks[k]))].join(', ');
      throw new Error(`Not checked out: ${who} already ${result.held.length === 1 ? 'holds it' : `holds ${result.held.length} of them`}. Nothing was taken.`);
    }
    return take.length ? `Checked out ${take.length}. Others cannot change ${take.length === 1 ? 'it' : 'them'} until you give ${take.length === 1 ? 'it' : 'them'} back.` : `Gave back ${give.length}.`;
  },
};
const linked = () => {
  const link = readLink();
  if (!link.name) throw new Error('Give the project a name first.');
  return link;
};
const workshare = {
  /** Publish this project as a new central project. */
  async create(): Promise<string> {
    const link = linked();
    const project = structuredClone(store.project);
    const { ok, revision } = await sendCentral(link, project, 0);
    if (!ok) throw new Error(`There is already a central project called "${link.name}". Open it, or choose another name.`);
    writeLink({ ...link, revision, base: project });
    watchLink();
    return `"${link.name}" is now a central project on ${link.server}. Others can open it by that name.`;
  },
  /** Replace this copy with the central project. */
  async open(): Promise<string> {
    const link = linked();
    const central = await fetchCentral(link);
    showFiled(null);
    store.load(parseProject(central.project));
    writeLink({ ...link, revision: central.revision, base: central.project });
    watchLink();
    return `Opened "${link.name}" at revision ${central.revision}${central.user ? `, last synchronised by ${central.user}` : ''}.`;
  },
  /** Take in what others sent, then send this copy's changes. */
  async sync(): Promise<string> {
    let link = linked();
    if (!link.base) throw new Error('This copy is not linked yet: open the central project, or create one from this project.');
    for (let attempt = 0; attempt < 4; attempt++) {
      const central = await fetchCentral(link);
      const merged = merge(link.base!, store.project, central.project);
      // The merged model must still be a sound project: a door needs its wall, and so on.
      let project: Project;
      try {
        project = parseProject(merged.project);
      } catch (err) {
        throw new Error(`Your changes do not fit the central project as it now is (${(err as Error).message}). Open the central project and redo them.`);
      }
      const nothingToSend = JSON.stringify(project) === JSON.stringify(parseProject(central.project));
      const sent = nothingToSend ? { ok: true, revision: central.revision } : await sendCentral(link, project, central.revision);
      if (!sent.ok) continue; // someone synchronised in between: take that in too
      // Show what came from the others. With nothing taken in, the model on screen is already right and keeps its undo history.
      if (merged.taken || JSON.stringify(project) !== JSON.stringify(parseProject(store.project))) store.load(project);
      link = { ...link, revision: sent.revision, base: structuredClone(project) };
      writeLink(link);
      watchLink();
      // What came in, by name, and selected so that it can be seen.
      const arrived = merged.changed.map((id) => store.find(id)).filter((s): s is NonNullable<typeof s> => !!s);
      if (arrived.length) store.selectMany(arrived);
      const names = arrived.slice(0, 5).map((s) => store.label(s) ?? s.kind);
      const reviewed = names.length ? ` (${names.join(', ')}${arrived.length > 5 ? ` and ${arrived.length - 5} more` : ''}, now selected)` : '';
      const parts = [
        merged.taken ? `took in ${merged.taken} change${merged.taken === 1 ? '' : 's'} from others${reviewed}` : '',
        nothingToSend ? '' : `sent ${merged.sent} of yours`,
        merged.conflicts.length ? `${merged.conflicts.length} of your changes gave way to someone else's on the same element` : '',
      ].filter(Boolean);
      return `Synchronised at revision ${sent.revision}: ${parts.join('; ') || 'nothing had changed'}.`;
    }
    throw new Error('Others kept synchronising at the same moment. Try again.');
  },
};
$('open-share').addEventListener('click', () => together.project ? openCollaborate(store, together) : openWorksharing(workshare, status, store, checkOuts));
watchLink();
$('open-script').addEventListener('click', () => openScriptConsole(store, status, renderMyTools));
/** Saved scripts as buttons of their own on the Manage tab: a click runs one, as one undo step. */
function renderMyTools(): void {
  let saved: Record<string, string> = {};
  try {
    saved = JSON.parse(localStorage.getItem('web-bim-editor.scripts') ?? '{}');
  } catch {
    // No tools of your own.
  }
  const holder = $('my-tools');
  holder.replaceChildren(
    ...Object.entries(saved).map(([name, code]) => {
      const button = document.createElement('button');
      button.className = 'tool';
      button.title = `Run your script "${name}"`;
      button.innerHTML = '<svg viewBox="0 0 24 24"><path d="M5 4l14 8-14 8z" /></svg>';
      const label = document.createElement('span');
      label.textContent = name.length > 14 ? `${name.slice(0, 13)}…` : name;
      button.append(label);
      button.addEventListener('click', () => {
        const lines: string[] = [];
        const api = { store, project: store.project, log: (...parts: unknown[]) => lines.push(parts.map((x) => (typeof x === 'string' ? x : JSON.stringify(x))).join(' ')) };
        try {
          store.batch(() => new Function('bim', `"use strict";\n${code}`)(api));
          status(`${name} ran.${lines.length ? ` ${lines.slice(-2).join(' ')}` : ''}`);
        } catch (err) {
          status(`${name}: ${(err as Error).message}`, true);
        }
      });
      return button;
    }),
  );
  holder.hidden = !holder.children.length;
}
renderMyTools();
$('open-graph').addEventListener('click', () => openGraph(store, status));
$('open-options').addEventListener('click', () => openDesignOptions(store, view, status));
$('open-parameters').addEventListener('click', () =>
  openParameters(store, status, (text, fileName) => {
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
    link.download = fileName;
    link.click();
    URL.revokeObjectURL(link.href);
  }),
);
$('open-issues').addEventListener('click', () => openIssues(store, status));
$('wall-foundation').addEventListener('click', () => {
  const made = store.addWallFoundations();
  status(made ? `Added a strip foundation under ${made} wall${made === 1 ? '' : 's'}.` : 'Select the walls to put a foundation under first.', !made);
});
$('open-clash').addEventListener('click', () => openClashCheck(store, status));

/** The ribbon's length fields: typed and shown in the unit chosen, kept in metres. */
const RIBBON_LENGTHS = ['image-width', 'offset-distance', 'array-spacing'];
const ribbonMetres = new Map<string, number>(RIBBON_LENGTHS.map((id) => [id, Number($<HTMLInputElement>(id).value) / 1000]));
/** A ribbon length field's value, in metres. NaN if what is typed is not a length. */
function ribbonLength(id: string): number {
  const typed = parseLength($<HTMLInputElement>(id).value);
  if (typed !== null) ribbonMetres.set(id, typed);
  return typed ?? NaN;
}
/** Show the ribbon's length fields in the unit chosen. */
function showRibbonLengths(): void {
  for (const id of RIBBON_LENGTHS) {
    const input = $<HTMLInputElement>(id);
    // Feet and inches are typed as text.
    input.type = currentUnit() === 'ftin' ? 'text' : 'number';
    input.step = currentUnit() === 'ftin' ? '' : unitStep();
    input.removeAttribute('min');
    input.value = lengthText(ribbonMetres.get(id) ?? 1);
    const label = input.parentElement?.querySelector('[data-length-label]');
    if (label) label.textContent = (label.textContent ?? '').replace(/\([^)]*\)/, `(${unitLabel() || 'ft-in'})`);
  }
}
for (const id of RIBBON_LENGTHS) $<HTMLInputElement>(id).addEventListener('change', () => void ribbonLength(id));
const unitSelect = $<HTMLSelectElement>('units');
unitSelect.append(...UNIT_NAMES.map(([value, text]) => new Option(text, value)));
unitSelect.value = currentUnit();
unitSelect.addEventListener('change', () => {
  setUnit(unitSelect.value as Unit);
  render();
  if (activeView === 'schedule') renderSchedule();
  marks.draw();
  showRibbonLengths();
  status(`Lengths are now in ${UNIT_NAMES.find(([u]) => u === currentUnit())![1].toLowerCase()}, everywhere they are typed or shown. Files for other programs (IFC, DXF) keep their own units.`);
});

const colourFill = $<HTMLSelectElement>('colour-fill');
colourFill.addEventListener('change', () => {
  view.colourFill = colourFill.value as typeof view.colourFill;
  view.changed();
  status(view.colourFill ? 'Rooms are coloured, with a legend in the corner of the plan. It prints on the sheet too.' : 'Colour fill off.');
});
const planType = $<HTMLSelectElement>('plan-type');
planType.append(...PLAN_TYPES.map(([value, text]) => new Option(text, value)));
// Plan views kept under a name, in the project: a level as a kind of plan, with what it shows.
let currentPlanView = '';
/** The drawing scale the plan was last set to on screen, kept with a view that is saved; 0 if none. */
let planScale = 0;
$('save-plan-view').addEventListener('click', () => {
  const kindName = PLAN_TYPES.find(([id]) => id === planType.value)?.[1] ?? 'Plan';
  const list = store.project.planViews ?? [];
  let name = `${store.activeLevel.name} - ${kindName}`;
  for (let n = 2; list.some((v) => v.name === name); n++) name = `${store.activeLevel.name} - ${kindName} ${n}`;
  const id = `view-${Date.now().toString(36)}`;
  store.putPlanViews([...list, { id, name, levelId: store.activeLevelId, kind: planType.value, detail: view.detail, cutHeight: view.cutHeight, colourFill: view.colourFill, hidden: [...view.planHidden], ...(planScale ? { scale: planScale } : {}) }]);
  currentPlanView = id;
  enterDrafting(planType.value === 'drafting' ? id : '');
  status(planType.value === 'drafting' ? `Kept as "${name}". It is a drafting view: lines, regions, text and dimensions drawn in it now belong to it and show nowhere else.` : `Kept as "${name}" under Floor Plans in the Project Browser. Click it there to come back to this plan as it is now.`);
});
/** Show a kept plan view: its level, as its kind of plan, with what it shows. */
function showPlanView(id: string): void {
  const saved = store.project.planViews?.find((v) => v.id === id);
  if (!saved) return;
  openView(planView(saved.levelId));
  planType.value = PLAN_TYPES.some(([kind]) => kind === saved.kind) ? saved.kind : 'floor';
  view.planHidden = new Set(saved.hidden);
  view.colourFill = (['', 'name', 'department', 'area'].includes(saved.colourFill) ? saved.colourFill : '') as typeof view.colourFill;
  colourFill.value = view.colourFill;
  if (['coarse', 'medium', 'fine'].includes(saved.detail)) view.detail = saved.detail as typeof view.detail;
  if (saved.cutHeight > 0) view.cutHeight = saved.cutHeight;
  // Its drawing scale, if it was kept at one.
  if (saved.scale) {
    planScale = saved.scale;
    plan.setPaperScale(saved.scale);
  }
  currentPlanView = id;
  enterDrafting(saved.kind === 'drafting' ? id : '');
  view.changed();
  render();
  status(saved.kind === 'drafting' ? `${saved.name}: a drafting view. What is drawn here belongs to it. Shift-click it in the Project Browser to remove it.` : `${saved.name}. Shift-click it in the Project Browser to remove it.`);
}
/** The drafting elements there were when the drafting view was entered or last changed, so that new ones are known. */
let draftingKnown = new Set<string>();
const draftingIds = (): NonNullable<Selection>[] => {
  const p = store.project;
  const on = <T extends { id: string; levelId?: string }>(list: T[] | undefined, kind: NonNullable<Selection>['kind']) => (list ?? []).filter((x) => x.levelId === undefined || x.levelId === store.activeLevelId).map((x) => ({ kind, id: x.id }));
  return [...on(p.details, 'detail'), ...on(p.texts, 'text'), ...on(p.dimensions, 'dimension')];
};
/** Show a kept drafting view (or with '', leave it): only its own drafting is shown, and what is drawn joins it. */
function enterDrafting(id: string): void {
  view.draftingView = id;
  draftingKnown = new Set(draftingIds().map((s) => s.id));
}
// What is drawn while a drafting view is shown belongs to that view.
store.subscribe(() => {
  if (!view.draftingView) return;
  const made = draftingIds().filter((s) => !draftingKnown.has(s.id));
  draftingKnown = new Set(draftingIds().map((s) => s.id));
  if (made.length) store.setViewOf(made, view.draftingView);
});
// A second plan window: another level, or another kind of plan, in a panel that floats beside the first and
// keeps up with the model. It is for looking, not drawing: work is done in the main plan.
{
  let panel: HTMLElement | null = null;
  $('second-plan').addEventListener('click', () => {
    if (panel) return void panel.remove();
    const box = document.createElement('section');
    panel = box;
    box.className = 'floating-plan';
    const head = document.createElement('header');
    const level = document.createElement('select');
    level.setAttribute('aria-label', 'Level shown in the second window');
    const kind = document.createElement('select');
    kind.setAttribute('aria-label', 'Kind of plan shown in the second window');
    kind.append(...PLAN_TYPES.filter(([id]) => id !== 'drafting').map(([id, text]) => new Option(text, id)));
    const close = document.createElement('button');
    close.textContent = '✕';
    close.title = 'Close the second plan window';
    const title = document.createElement('strong');
    title.textContent = 'Second plan';
    head.append(title, level, kind, close);
    const picture = document.createElement('img');
    picture.alt = 'Second plan';
    box.append(head, picture);
    document.body.append(box);
    let queued = 0;
    const paint = () => {
      const levels = store.project.levels;
      const chosen = levels.some((l) => l.id === level.value) ? level.value : (levels.find((l) => l.id !== store.activeLevelId) ?? levels[0]).id;
      level.replaceChildren(...levels.map((l) => new Option(l.name, l.id)));
      level.value = chosen;
      // Drawn as its own kind of plan, whatever the main window shows.
      const was = { hidden: view.planHidden, drafting: view.draftingView };
      view.planHidden = new Set(PLAN_TYPES.find(([id]) => id === kind.value)?.[2] ?? []);
      view.draftingView = '';
      try {
        const w = Math.max(200, picture.clientWidth || box.clientWidth - 16);
        const h = Math.max(150, box.clientHeight - head.offsetHeight - 16);
        const { url, scale } = plan.renderSheet(w * 2, h * 2, 6, { levelId: chosen });
        picture.src = url;
        title.textContent = `Second plan, 1:${scale}`;
      } finally {
        view.planHidden = was.hidden;
        view.draftingView = was.drafting;
      }
    };
    const later = () => {
      // Not while the box is closed; and once for a burst of changes.
      if (!box.isConnected || queued) return;
      queued = window.setTimeout(() => {
        queued = 0;
        if (box.isConnected) paint();
      }, 150);
    };
    store.subscribe(later);
    view.subscribe(later);
    new ResizeObserver(later).observe(box);
    level.addEventListener('change', paint);
    kind.addEventListener('change', paint);
    close.addEventListener('click', () => {
      box.remove();
      panel = null;
    });
    // Dragged by its heading.
    head.addEventListener('pointerdown', (e) => {
      if (e.target !== head && e.target !== title) return;
      const [dx, dy] = [e.clientX - box.offsetLeft, e.clientY - box.offsetTop];
      const move = (m: PointerEvent) => {
        box.style.left = `${Math.max(0, m.clientX - dx)}px`;
        box.style.top = `${Math.max(0, m.clientY - dy)}px`;
        box.style.right = 'auto';
      };
      const up = () => {
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', up);
      };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    });
    paint();
    status('A second plan window: choose its level and kind in its heading, drag it by the heading and size it by its corner. It follows the model; drawing is done in the main plan.');
  });
}
// Areas with their own boundary show in Area plans only, from the start.
view.planHidden.add('areaplan');
planType.addEventListener('change', () => {
  const [, name, hidden] = PLAN_TYPES.find(([id]) => id === planType.value)!;
  enterDrafting('');
  if (planType.value === 'drafting') {
    view.planHidden = new Set(hidden);
    view.changed();
    return status('Drafting view: press + View to keep it under a name. Lines, regions, text and dimensions drawn in it then belong to it, and the model is not shown.');
  }
  view.planHidden = new Set(hidden);
  // An area plan is about the rooms: it colours them.
  view.colourFill = planType.value === 'area' ? 'name' : '';
  colourFill.value = view.colourFill;
  view.changed();
  status(`${name}: ${hidden.length ? 'showing the categories this drawing is about. Visibility/Graphics adjusts them.' : 'every category is shown.'}`);
});

const cloudInput = $<HTMLInputElement>('cloud-file');
$('open-cloud').addEventListener('click', () => cloudInput.click());
cloudInput.addEventListener('change', async () => {
  const file = cloudInput.files?.[0];
  cloudInput.value = '';
  if (!file) return;
  try {
    status(`Reading ${file.name}…`);
    status(openCloud(new Uint8Array(await file.arrayBuffer()), file.name));
  } catch (err) {
    status(`Could not open ${file.name}. ${(err as Error).message}`, true);
  }
});

/** Read a scan and show it as the reference: its points in 3D, and a slice of them under the plan. */
function openCloud(bytes: Uint8Array, fileName: string): string {
  const cloud = readCloud(bytes);
  const shown = cloud.points.length / 6;
  plan.setUnderlay(view3d.setReferenceCloud(cloud.points));
  $<HTMLButtonElement>('clear-rvt').disabled = false;
  plan.fit();
  view3d.fit();
  const moved = cloud.origin.some((v) => Math.abs(v) > 0.001) ? ` Its lowest corner was moved to the project's zero (from ${cloud.origin.map((v) => v.toFixed(2)).join(', ')}).` : '';
  return `${fileName} is shown as a point cloud: ${shown.toLocaleString()} points${shown < cloud.inFile ? ` of its ${cloud.inFile.toLocaleString()}, thinned evenly` : ''}.${moved} A slice a metre up shows under the plan. It is not saved with the project.`;
}

const dxfInput = $<HTMLInputElement>('dxf-file');
$('open-dxf').addEventListener('click', () => dxfInput.click());
dxfInput.addEventListener('change', async () => {
  const file = dxfInput.files?.[0];
  dxfInput.value = '';
  if (!file) return;
  try {
    if (/\.(obj|stl)$/i.test(file.name)) return status(await openMeshFile(file));
    status(openDxf(await file.text(), file.name));
  } catch (err) {
    status(`Could not open ${file.name}. ${(err as Error).message}`, true);
  }
});

/**
 * Show an OBJ or STL model as a reference: in 3D, with its edges under the plan. Such files carry no unit, so
 * a model more than 500 across is taken to be in millimetres; and one whose height runs along z is stood up.
 */
async function openMeshFile(file: File): Promise<string> {
  const isObj = /\.obj$/i.test(file.name);
  let root: THREE.Object3D;
  if (isObj) {
    root = new OBJLoader().parse(await file.text());
  } else {
    root = new THREE.Mesh(new STLLoader().parse(await file.arrayBuffer()));
    // STL files are drawn with z up.
    root.rotation.x = -Math.PI / 2;
  }
  let triangles = 0;
  const grey = new THREE.MeshStandardMaterial({ color: 0xaab3c2, roughness: 0.9, side: THREE.DoubleSide });
  root.traverse((node) => {
    const mesh = node as THREE.Mesh;
    if (!mesh.isMesh) return;
    mesh.material = grey;
    mesh.geometry.computeVertexNormals();
    triangles += (mesh.geometry.index?.count ?? mesh.geometry.getAttribute('position').count) / 3;
  });
  if (!triangles) throw new Error('It has no faces to show.');
  const holder = new THREE.Group();
  holder.add(root);
  holder.updateMatrixWorld(true);
  const size = new THREE.Box3().setFromObject(holder).getSize(new THREE.Vector3());
  const inMillimetres = Math.max(size.x, size.y, size.z) > 500;
  if (inMillimetres) holder.scale.setScalar(0.001);
  // Stand it on the level, with its middle where the plan's origin is.
  holder.updateMatrixWorld(true);
  const box = new THREE.Box3().setFromObject(holder);
  holder.position.y -= box.min.y;
  plan.setUnderlay(view3d.setReferenceObject(holder));
  $<HTMLButtonElement>('clear-rvt').disabled = false;
  return `${file.name} is shown as a reference: ${Math.round(triangles)} triangles${inMillimetres ? ', taken to be in millimetres' : ', taken to be in metres'}. It is not editable and is not saved with the project.`;
}

/** Show a DXF drawing's lines under the plan and on the ground in 3D. Returns a line about it. */
function openDxf(text: string, fileName: string): string {
  const { segments, entities, texts } = readDxf(text);
  if (!segments.length) throw new Error('No lines, polylines, circles or arcs were found in its model space.');
  const positions = new Float32Array((segments.length / 2) * 3);
  for (let i = 0; i < segments.length / 2; i++) positions.set([segments[i * 2], 0, segments[i * 2 + 1]], i * 3);
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  const root = new THREE.Group();
  root.add(new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color: 0x3f7fd6 })));
  view3d.setReferenceObject(root);
  plan.setUnderlay(segments, texts);
  $<HTMLButtonElement>('clear-rvt').disabled = false;
  return `${fileName} is shown under the plan: ${entities} drawing entities, ${segments.length / 4} line segments${texts.length ? `, ${texts.length} pieces of text` : ''}. It is not editable and is not saved with the project.`;
}
$('open-opening-types').addEventListener('click', () => openOpeningTypes(store, status));
$('open-visibility').addEventListener('click', () => openVisibility(view));
$('hide-selected').addEventListener('click', () => {
  const all = store.allSelected;
  if (!all.length) return status('Select what to hide first.', true);
  for (const s of all) view.hiddenIds.add(s.id);
  store.select(null);
  view.changed();
  status(`${all.length} element${all.length === 1 ? '' : 's'} hidden in the views. Reveal all brings ${all.length === 1 ? 'it' : 'them'} back.`);
});
$('reveal-all').addEventListener('click', () => {
  const count = view.hiddenIds.size;
  view.hiddenIds.clear();
  view.changed();
  status(count ? `${count} hidden element${count === 1 ? '' : 's'} shown again.` : 'Nothing was hidden.');
});
const phaseSelect = $<HTMLSelectElement>('view-phase');
phaseSelect.addEventListener('change', () => {
  view.phase = phaseSelect.value;
  view.changed();
  status(view.phase ? 'Existing work is greyed, demolition is red, and what is not built yet is hidden.' : 'Showing every phase together.');
});

/** The phase list of the plan window: every phase together, or the model as of one phase. */
function renderPhaseList(): void {
  const wanted: [string, string][] = [['', 'Phases: all'], ...store.project.phases.map((p) => [p.id, `Phase: ${p.name}`] as [string, string])];
  if (wanted.map((w) => w.join('=')).join('|') !== [...phaseSelect.options].map((o) => `${o.value}=${o.text}`).join('|')) {
    phaseSelect.replaceChildren(...wanted.map(([value, text]) => new Option(text, value)));
  }
  // A phase that was deleted stops being the one the views look at.
  if (!wanted.some(([value]) => value === view.phase)) {
    view.phase = '';
    view.changed();
  }
  phaseSelect.value = view.phase;
}
$('open-types').addEventListener('click', () => openAssemblyEditor(store, status));
for (const [id, cls] of [['ui-props', 'hide-props'], ['ui-browser', 'hide-browser'], ['ui-status', 'hide-status']]) {
  $<HTMLInputElement>(id).addEventListener('change', (e) =>
    document.body.classList.toggle(cls, !(e.target as HTMLInputElement).checked),
  );
}

// ---- sheets ---------------------------------------------------------------

/** Paper sizes, landscape, in millimetres. */
const PAPER: Record<string, [number, number]> = { A4: [297, 210], A3: [420, 297], A2: [594, 420], A1: [841, 594] };

/** The sheet the sheet window shows. */
let currentSheetId = '';

/** A project with no sheets gets one for each level's plan, numbered from A-101. */
let makingSheets = false;
function ensureSheets(): void {
  if (store.project.sheets.length) return;
  const levels = [...store.project.levels].sort((a, b) => a.elevation - b.elevation);
  const sheets = levels.map((l, i) => ({ id: `sheet-${l.id}`, number: `A-${101 + i}`, name: `Floor Plan: ${l.name}`, size: 'A3', views: [{ kind: 'plan' as const, target: l.id }] }));
  // Someone who may only look gets the sheets to look at; they are kept with the project only by one who may change it.
  if (!store.readOnly && !makingSheets) {
    makingSheets = true;
    try {
      store.putSheets(sheets);
    } finally {
      makingSheets = false;
    }
  }
  if (!store.project.sheets.length) store.project.sheets = sheets;
}

function showSheet(id: string): void {
  currentSheetId = id;
  openView('sheet');
  renderSheet();
}

/** One view of a sheet, drawn to fit a space of `wMm` by `hMm` millimetres of paper. Returns it and its scale, if it has one. */
function buildSheetView(v: SheetView, wMm: number, hMm: number): { content: HTMLElement; scale: number | null } {
  const p = store.project;
  if (v.kind === 'plan' || v.kind === 'callout') {
    const callout = v.kind === 'callout' ? p.details.find((d) => d.id === v.target) : undefined;
    const levelId = callout ? callout.levelId : v.target;
    const missing = document.createElement('em');
    missing.textContent = 'This view is no longer in the project.';
    if (!p.levels.some((l) => l.id === levelId) || (v.kind === 'callout' && !callout)) return { content: missing, scale: null };
    const xs = callout?.points.map((q) => q.x) ?? [];
    const ys = callout?.points.map((q) => q.y) ?? [];
    const bounds = callout ? { minX: Math.min(...xs), maxX: Math.max(...xs), minY: Math.min(...ys), maxY: Math.max(...ys) } : undefined;
    const { url, scale } = plan.renderSheet(Math.round(wMm * 4), Math.round(hMm * 4), 4, { levelId, bounds });
    const img = document.createElement('img');
    img.src = url;
    img.alt = sheetViewName(p, v);
    return { content: img, scale };
  }
  if (v.kind === 'drafting') {
    // A drafting view: only what was drawn in it, framed by where that is.
    const saved = p.planViews?.find((x) => x.id === v.target);
    const own = (id: string) => (p.data?.[id] as { view?: string } | undefined)?.view === v.target;
    const points = [...p.details.filter((d) => own(d.id)).flatMap((d) => d.points), ...(p.texts ?? []).filter((t) => own(t.id)).map((t) => ({ x: t.x, y: t.y }))];
    const none = document.createElement('em');
    none.textContent = saved ? 'Nothing is drawn in this drafting view yet.' : 'This view is no longer in the project.';
    if (!saved || !points.length) return { content: none, scale: null };
    const pad = 0.5;
    const bounds = { minX: Math.min(...points.map((q) => q.x)) - pad, maxX: Math.max(...points.map((q) => q.x)) + pad, minY: Math.min(...points.map((q) => q.y)) - pad, maxY: Math.max(...points.map((q) => q.y)) + pad };
    const was = view.draftingView;
    view.draftingView = v.target;
    try {
      const { url, scale } = plan.renderSheet(Math.round(wMm * 4), Math.round(hMm * 4), 4, { levelId: saved.levelId, bounds });
      const img = document.createElement('img');
      img.src = url;
      img.alt = sheetViewName(p, v);
      return { content: img, scale };
    } finally {
      view.draftingView = was;
    }
  }
  if (v.kind === 'schedule') {
    const schedule = buildSchedule(p, v.target);
    const table = document.createElement('table');
    // Lengths are in the unit chosen, as in the schedule itself.
    const isLength = schedule.columns.map((name) => name.endsWith('(mm)'));
    const line = (cells: (string | number)[], tag: 'th' | 'td') => {
      const tr = document.createElement('tr');
      for (const [i, raw] of cells.entries()) {
        const cell = document.createElement(tag);
        cell.textContent = String(tag === 'th' && isLength[i] ? String(raw).replace('(mm)', `(${unitLabel() || 'ft-in'})`) : isLength[i] && typeof raw === 'number' ? lengthText(raw / 1000) : raw);
        tr.append(cell);
      }
      return tr;
    };
    table.append(line(schedule.columns, 'th'), ...schedule.rows.map((r) => line(r, 'td')));
    if (schedule.rows.length) table.append(line(schedule.totals, 'td'));
    return { content: table, scale: null };
  }
  if (v.kind === 'view3d') {
    // The model from one of the 3D window's views, as a hidden-line picture.
    const known = ['3d', 'top', 'south', 'north', 'east', 'west'].includes(v.target) || p.sections.some((s) => `section:${s.id}` === v.target);
    if (!known) {
      const missing = document.createElement('em');
      missing.textContent = 'This view is no longer in the project.';
      return { content: missing, scale: null };
    }
    const img = document.createElement('img');
    img.src = view3d.snapshot(v.target as ViewName, Math.round(wMm * 4), Math.round(hMm * 4));
    img.alt = sheetViewName(p, v);
    return { content: img, scale: null };
  }
  if (v.kind === 'keynotes') {
    // A keynote legend: each key the tags on the drawings read, with what the table says it means.
    const block = document.createElement('div');
    block.className = 'legend';
    const title = document.createElement('h4');
    title.textContent = 'Keynotes';
    block.append(title);
    const keyParam = (p.parameters ?? []).find((q) => /keynote/i.test(q.name));
    const used = new Set(keyParam ? Object.values(p.values ?? {}).map((x) => String((x as Record<string, unknown>)[keyParam.id] ?? '')).filter(Boolean) : []);
    const table = Object.entries(p.keynotes ?? {}).filter(([key]) => !used.size || used.has(key));
    for (const [key, text] of table) {
      const row = document.createElement('div');
      row.textContent = `${key}   ${text}`;
      block.append(row);
    }
    if (!table.length) block.append('Load a keynote table from Project parameters.');
    return { content: block, scale: null };
  }
  if (v.kind === 'notes') {
    // A note block: the project's general notes, numbered.
    const block = document.createElement('div');
    block.className = 'legend';
    const title = document.createElement('h4');
    title.textContent = 'General notes';
    block.append(title);
    (p.notes ?? []).forEach((text, i) => {
      const row = document.createElement('div');
      row.textContent = `${i + 1}.  ${text}`;
      block.append(row);
    });
    if (!p.notes?.length) block.append('No general notes yet: add them with Notes above the sheet.');
    return { content: block, scale: null };
  }
  // A legend: what the hatches, colours and lines on the plans mean.
  const legend = document.createElement('div');
  legend.className = 'legend';
  const heading = (text: string) => {
    const h = document.createElement('h4');
    h.textContent = text;
    legend.append(h);
  };
  const entry = (name: string, style: Partial<CSSStyleDeclaration>) => {
    const row = document.createElement('div');
    const swatch = document.createElement('i');
    Object.assign(swatch.style, style);
    row.append(swatch, name);
    legend.append(row);
  };
  heading('Materials');
  for (const m of p.materials) {
    const uses = store.materialUses(m.id);
    if (uses.elements + uses.layers > 0) entry(m.name, { background: `#${m.color.toString(16).padStart(6, '0')}` });
  }
  heading('Lines');
  entry('Wall', { background: '#111' });
  entry('Roof above', { background: 'none', border: 'none', borderTop: '1.5px dashed #111' });
  entry('Room separation', { background: 'none', border: 'none', borderTop: '1.5px dashed #5fae7d' });
  entry('Property line', { background: 'none', border: 'none', borderTop: '1.5px dashed #b0452f' });
  entry('Revision cloud', { background: 'none', borderColor: '#d04a3c', borderRadius: '40%' });
  if (view.colourFill) {
    heading({ name: 'Rooms by name', department: 'Rooms by department', area: 'Rooms by area' }[view.colourFill]);
    const seen = new Map<string, string>();
    for (const l of p.levels) for (const [value, colour] of fillLegend(p, l.id, view.colourFill)) if (!seen.has(value)) seen.set(value, colour);
    for (const [value, colour] of seen) entry(value, { background: colour });
  }
  return { content: legend, scale: null };
}

/** The title block's fields that can be set, with what each is called on the sheet. */
const TITLE_FIELDS: [string, string][] = [['client', 'Client'], ['address', 'Address'], ['job', 'Job no.'], ['drawnBy', 'Drawn'], ['checkedBy', 'Checked']];

/** Build a sheet: its views sharing the drawing area, a revision table if there are revisions, over a title block. */
function buildSheet(): HTMLElement {
  const p = store.project;
  const data = p.sheets.find((s) => s.id === currentSheetId) ?? p.sheets[0];
  const sheet = document.createElement('div');
  sheet.className = 'sheet';
  if (!data) return sheet;
  currentSheetId = data.id;
  const [w, h] = PAPER[data.size] ?? PAPER.A3;
  sheet.style.aspectRatio = `${w} / ${h}`;
  sheet.style.setProperty('--mm', `${100 / w}cqw`);
  const frame = document.createElement('div');
  frame.className = 'frame';
  const body = document.createElement('div');
  body.className = 'body';
  const drawing = document.createElement('div');
  drawing.className = 'drawing';
  // Inside the 10 mm frame, above the 28 mm title block, beside a 62 mm revision table when there is one.
  const areaW = w - 20 - (p.revisions.length ? 62 : 0);
  const areaH = h - 48;
  // Views placed by hand sit where they were put; the rest share the sheet.
  const shared = data.views.filter((v) => !v.frame).length;
  const cols = Math.max(1, Math.ceil(Math.sqrt(shared)));
  const rows = Math.max(1, Math.ceil(shared / cols));
  drawing.style.gridTemplateColumns = `repeat(${cols}, minmax(0, 1fr))`;
  drawing.style.gridTemplateRows = `repeat(${rows}, minmax(0, 1fr))`;
  const scales = new Set<number>();
  data.views.forEach((v, i) => {
    // Each view's space, less its padding and the caption under it.
    const { content, scale } = v.frame ? buildSheetView(v, areaW * v.frame[2] - 3, areaH * v.frame[3] - 10) : buildSheetView(v, areaW / cols - 3, areaH / rows - 10);
    if (scale) scales.add(scale);
    const cell = document.createElement('div');
    cell.className = 'cell';
    const holder = document.createElement('div');
    holder.className = 'content';
    holder.append(content);
    const caption = document.createElement('div');
    caption.className = 'caption';
    const detail = document.createElement('span');
    detail.textContent = scale ? `1:${scale}` : '';
    caption.append(`${i + 1}  ${sheetViewName(p, v)}`, detail);
    cell.append(holder, caption);
    if (v.frame) {
      cell.classList.add('placed');
      Object.assign(cell.style, { left: `${v.frame[0] * 100}%`, top: `${v.frame[1] * 100}%`, width: `${v.frame[2] * 100}%`, height: `${v.frame[3] * 100}%` });
    }
    drawing.append(cell);
  });
  body.append(drawing);
  if (p.revisions.length) {
    const revisions = document.createElement('div');
    revisions.className = 'revisions';
    const title = document.createElement('h4');
    title.textContent = 'Revisions';
    const table = document.createElement('table');
    for (const r of p.revisions) {
      const tr = document.createElement('tr');
      for (const value of [r.number, r.date, r.description]) {
        const td = document.createElement('td');
        td.textContent = value;
        td.style.whiteSpace = 'normal';
        tr.append(td);
      }
      table.append(tr);
    }
    revisions.append(title, table);
    body.append(revisions);
  }
  const block = document.createElement('div');
  block.className = 'titleblock';
  const cells: [string, string, boolean?][] = [
    ['Project', p.name, true],
    ['Drawing', data.name, true],
    ['Scale', scales.size === 1 ? `1:${[...scales][0]} @ ${data.size}` : scales.size ? `As shown @ ${data.size}` : data.size],
    ['Date', p.revisions[p.revisions.length - 1]?.date || new Date().toISOString().slice(0, 10)],
    ['Rev', p.revisions[p.revisions.length - 1]?.number ?? '-'],
    ['Sheet', data.number, true],
  ];
  // What the title block says beyond these: shown when it is set.
  const more = p.titleBlock ?? {};
  for (const [key, label] of TITLE_FIELDS) if (more[key]) cells.splice(cells.length - 1, 0, [label, more[key]]);
  // Its layout: a strip across the foot of the sheet, or a block in the corner.
  if (more.layout === 'corner') block.classList.add('corner');
  block.style.gridTemplateColumns = cells.map(([label]) => (label === 'Project' || label === 'Drawing' ? '2fr' : label === 'Rev' ? '0.6fr' : '1fr')).join(' ');
  for (const [label, value, strong] of cells) {
    const cell = document.createElement('div');
    const small = document.createElement('small');
    small.textContent = label;
    const text = document.createElement(strong ? 'strong' : 'span');
    text.textContent = value;
    cell.append(small, text);
    block.append(cell);
  }
  frame.append(body, block);
  sheet.append(frame);
  $('sheet-note').textContent = `${data.views.length} view${data.views.length === 1 ? '' : 's'} on ${data.size}.`;
  return sheet;
}

/**
 * Let the views on the sheet shown be moved and sized with the pointer: drag a view to move it, drag its
 * bottom right corner to size it. A view moved this way is placed by hand from then on.
 */
function placeByHand(sheetEl: HTMLElement): void {
  const drawing = sheetEl.querySelector<HTMLElement>('.drawing');
  if (!drawing) return;
  [...drawing.querySelectorAll<HTMLElement>('.cell')].forEach((cell, index) => {
    cell.style.cursor = 'move';
    cell.title = 'Drag to move this view; drag its bottom right corner to size it';
    const grip = document.createElement('i');
    grip.className = 'grip';
    cell.append(grip);
    cell.addEventListener('pointerdown', (down) => {
      const sizing = down.target === grip;
      const area = drawing.getBoundingClientRect();
      const box = cell.getBoundingClientRect();
      // Where it is now, as fractions of the drawing area: its start whether it was placed or shared the sheet.
      const start = [(box.left - area.left) / area.width, (box.top - area.top) / area.height, box.width / area.width, box.height / area.height];
      let frame = start;
      try {
        // Keeps the drag when the pointer leaves the view.
        cell.setPointerCapture(down.pointerId);
      } catch {
        // Without capture the drag still works while the pointer stays over the view.
      }
      down.preventDefault();
      const move = (e: PointerEvent) => {
        const [dx, dy] = [(e.clientX - down.clientX) / area.width, (e.clientY - down.clientY) / area.height];
        // To the nearest hundredth, and kept on the sheet.
        const snap = (n: number) => Math.round(n * 100) / 100;
        frame = sizing
          ? [start[0], start[1], snap(Math.min(Math.max(start[2] + dx, 0.1), 1 - start[0])), snap(Math.min(Math.max(start[3] + dy, 0.1), 1 - start[1]))]
          : [snap(Math.min(Math.max(start[0] + dx, 0), 1 - start[2])), snap(Math.min(Math.max(start[1] + dy, 0), 1 - start[3])), start[2], start[3]];
        cell.classList.add('placed');
        Object.assign(cell.style, { left: `${frame[0] * 100}%`, top: `${frame[1] * 100}%`, width: `${frame[2] * 100}%`, height: `${frame[3] * 100}%` });
      };
      const up = () => {
        cell.removeEventListener('pointermove', move);
        cell.removeEventListener('pointerup', up);
        if (frame === start) return;
        const sheets = structuredClone(store.project.sheets);
        const sheet = sheets.find((s) => s.id === currentSheetId);
        if (!sheet?.views[index]) return;
        sheet.views[index].frame = [Math.min(frame[0], 1), Math.min(frame[1], 1), Math.min(frame[2], 1 - frame[0]), Math.min(frame[3], 1 - frame[1])] as [number, number, number, number];
        try {
          store.putSheets(sheets);
          status(`${sheetViewName(store.project, sheet.views[index])} placed by hand. Clear its Place field in Edit sheet to let it share the sheet again.`);
        } catch (err) {
          status((err as Error).message, true);
        }
        renderSheet();
      };
      cell.addEventListener('pointermove', move);
      cell.addEventListener('pointerup', up);
    });
  });
}

function renderSheet(): void {
  try {
    ensureSheets();
  } catch (err) {
    return status((err as Error).message, true);
  }
  const built = buildSheet();
  const pick = $<HTMLSelectElement>('sheet-pick');
  pick.replaceChildren(...store.project.sheets.map((s) => new Option(`${s.number} - ${s.name}`, s.id)));
  pick.value = currentSheetId;
  $('sheet-holder').replaceChildren(built);
  placeByHand(built);
}
$('sheet-pick').addEventListener('change', (e) => {
  currentSheetId = (e.target as HTMLSelectElement).value;
  renderSheet();
});
$('sheet-new').addEventListener('click', () => {
  const sheets = store.project.sheets;
  let n = 101 + sheets.length;
  while (sheets.some((s) => s.number === `A-${n}`)) n++;
  const id = `sheet-${Date.now().toString(36)}`;
  try {
    store.putSheets([...sheets, { id, number: `A-${n}`, name: 'New sheet', size: 'A3', views: [] }]);
  } catch (err) {
    return status((err as Error).message, true);
  }
  currentSheetId = id;
  renderSheet();
  openSheetEditor(store, status, id, renderSheet);
});
$('sheet-edit').addEventListener('click', () => openSheetEditor(store, status, currentSheetId, renderSheet));
$('sheet-list').addEventListener('click', () => openSheetList(store, showSheet));
$('sheet-revisions').addEventListener('click', () => openRevisions(store, status, renderSheet));
$('sheet-notes').addEventListener('click', () => openNotes(store, status, renderSheet));
// The title block's own fields: set once for the project, shown on every sheet.
$('sheet-title').addEventListener('click', () => {
  const box = document.createElement('dialog');
  box.className = 'dialog';
  const title = document.createElement('h2');
  title.textContent = 'Title block';
  const body = document.createElement('div');
  body.className = 'dialog-body stack';
  const note = document.createElement('p');
  note.className = 'note';
  note.textContent = 'These show on every sheet, beside the project name, drawing, scale, date, revision and sheet number. A field left empty is left off the sheet.';
  body.append(note);
  const fields = { ...(store.project.titleBlock ?? {}) };
  {
    const row = document.createElement('label');
    row.className = 'field';
    const layout = document.createElement('select');
    layout.append(new Option('A strip across the foot of the sheet', ''), new Option('A block in the corner', 'corner'));
    layout.value = fields.layout ?? '';
    layout.addEventListener('change', () => {
      fields.layout = layout.value;
      store.putTitleBlock(fields);
      renderSheet();
    });
    row.append('Layout', layout);
    body.append(row);
  }
  for (const [key, label] of TITLE_FIELDS) {
    const row = document.createElement('label');
    row.className = 'field';
    const input = document.createElement('input');
    input.value = fields[key] ?? '';
    input.maxLength = 120;
    input.addEventListener('change', () => {
      fields[key] = input.value;
      try {
        store.putTitleBlock(fields);
        renderSheet();
      } catch (err) {
        status((err as Error).message, true);
      }
    });
    row.append(label, input);
    body.append(row);
  }
  const bar = document.createElement('div');
  bar.className = 'dialog-bar';
  const close = document.createElement('button');
  close.textContent = 'Close';
  close.addEventListener('click', () => box.close());
  bar.append(document.createElement('div'), close);
  box.append(title, body, bar);
  box.addEventListener('close', () => box.remove());
  document.body.append(box);
  box.showModal();
});
$('sheet-print').addEventListener('click', () => {
  const [w, h] = PAPER[store.project.sheets.find((s) => s.id === currentSheetId)?.size ?? 'A3'] ?? PAPER.A3;
  // The page is exactly the sheet, so the drawing prints at its stated scale.
  let page = document.getElementById('page-size');
  if (!page) {
    page = document.createElement('style');
    page.id = 'page-size';
    document.head.append(page);
  }
  page.textContent = `@page { size: ${w}mm ${h}mm; margin: 0; }`;
  let root = document.getElementById('print-root');
  if (!root) {
    root = document.createElement('div');
    root.id = 'print-root';
    document.body.append(root);
  }
  root.replaceChildren(buildSheet());
  window.print();
});

// ---- schedules ------------------------------------------------------------

const scheduleSelect = $<HTMLSelectElement>('schedule-name');
scheduleSelect.replaceChildren(...SCHEDULES.map((name) => new Option(name, name)));

const scheduleFilter = $<HTMLInputElement>('schedule-filter');
/** The column each schedule's rows are gathered by, by the schedule's name. */
const scheduleGroup = new Map<string, string>();
/** The column a schedule is ordered by, if a heading was clicked. */
let scheduleSort: { name: string; column: number; descending: boolean } | null = null;
/** The columns turned off in each schedule, by schedule name. */
const scheduleHidden = new Map<string, Set<number>>();
/** The schedule cells that are an element's own value and can be typed over: its field, and the least a length may be. */
const SCHEDULE_EDITS: Record<string, Record<string, { key: string; text?: boolean; min?: number }>> = {
  Walls: { 'Height (mm)': { key: 'height', min: 0.1 } },
  Doors: { 'Width (mm)': { key: 'width', min: 0.1 }, 'Height (mm)': { key: 'height', min: 0.1 }, 'Sill height (mm)': { key: 'sill', min: 0 } },
  Windows: { 'Width (mm)': { key: 'width', min: 0.1 }, 'Height (mm)': { key: 'height', min: 0.1 }, 'Sill height (mm)': { key: 'sill', min: 0 } },
  Rooms: { Name: { key: 'name', text: true } },
  Columns: { 'Width (mm)': { key: 'width', min: 0.05 }, 'Depth (mm)': { key: 'depth', min: 0.05 }, 'Height (mm)': { key: 'height', min: 0.1 } },
  Stairs: { 'Width (mm)': { key: 'width', min: 0.3 } },
  Components: {
    'Width (mm)': { key: 'width', min: 0.01 }, 'Depth (mm)': { key: 'depth', min: 0.01 }, 'Height (mm)': { key: 'height', min: 0.01 },
    Mark: { key: 'mark', text: true }, Manufacturer: { key: 'manufacturer', text: true }, Model: { key: 'model', text: true },
  },
  'Beams, ducts and pipes': { 'Width (mm)': { key: 'width', min: 0.02 }, 'Depth (mm)': { key: 'depth', min: 0.02 }, 'Offset (mm)': { key: 'offset', min: -100 } },
};

function renderSchedule(): void {
  const schedule = buildSchedule(store.project, scheduleSelect.value);
  {
    // The column chooser: a tick for each column of this schedule.
    const off = scheduleHidden.get(scheduleSelect.value) ?? new Set<number>();
    scheduleHidden.set(scheduleSelect.value, off);
    $('schedule-column-list').replaceChildren(
      ...schedule.columns.map((name, i) => {
        const label = document.createElement('label');
        const box = document.createElement('input');
        box.type = 'checkbox';
        box.checked = !off.has(i);
        // The first column names the row and stays.
        box.disabled = i === 0;
        box.addEventListener('change', () => {
          if (box.checked) off.delete(i);
          else off.add(i);
          renderSchedule();
        });
        label.append(box, name);
        return label;
      }),
    );
  }
  {
    // Columns of your own: a heading and a formula over the other columns, kept in the project.
    const own = store.project.scheduleColumns?.[scheduleSelect.value] ?? [];
    const base = schedule.columns.slice(0, schedule.columns.length - own.length);
    const put = (next: { name: string; formula: string }[]) => {
      try {
        store.putScheduleColumns(scheduleSelect.value, next);
        status(next.length ? 'Own columns updated. They are in the CSV and on sheets too.' : 'Own columns removed.');
      } catch (err) {
        status((err as Error).message, true);
      }
      renderSchedule();
    };
    const names = base.map((c) => c.split('(')[0].trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '_').replace(/^_+|_+$/g, ''));
    const hint = document.createElement('p');
    hint.className = 'note';
    hint.textContent = `A formula works a number out for every row from the other columns, by these names: ${names.filter((_, i) => schedule.rows.some((r) => typeof r[i] === 'number')).join(', ') || 'none yet'}. It can add, take away, multiply, divide and use brackets, min( , ) and max( , ).`;
    const rows = own.map((column, i) => {
      const row = document.createElement('div');
      row.className = 'row';
      const name = document.createElement('input');
      name.value = column.name;
      name.setAttribute('aria-label', 'Column heading');
      name.style.width = '8em';
      name.addEventListener('change', () => put(own.map((c, k) => (k === i ? { ...c, name: name.value } : c))));
      const formula = document.createElement('input');
      formula.value = column.formula;
      formula.setAttribute('aria-label', 'Column formula');
      formula.style.width = '16em';
      formula.addEventListener('change', () => put(own.map((c, k) => (k === i ? { ...c, formula: formula.value } : c))));
      const del = document.createElement('button');
      del.textContent = '✕';
      del.title = 'Remove this column';
      del.addEventListener('click', () => put(own.filter((_, k) => k !== i)));
      row.append(name, formula, del);
      return row;
    });
    const add = document.createElement('button');
    add.textContent = 'Add column';
    add.addEventListener('click', () => {
      let n = own.length + 1;
      while ([...base, ...own.map((c) => c.name)].includes(`Column ${n}`)) n++;
      put([...own, { name: `Column ${n}`, formula: '1' }]);
    });
    $('schedule-own-list').replaceChildren(hint, ...rows, add);
  }
  const holder = $('schedule-table');
  if (!schedule.rows.length) {
    const empty = document.createElement('div');
    empty.className = 'empty';
    empty.textContent = `There are no ${scheduleSelect.value.toLowerCase()} in this project yet.`;
    return holder.replaceChildren(empty);
  }
  // Rows can be narrowed by a word and ordered by a column.
  const wanted = scheduleFilter.value.trim().toLowerCase();
  // Each row keeps the id of its element. A schedule follows the views: what the phase or the design option
  // shown leaves out of them is left out of it too, and demolished work is not counted as there.
  const statuses = view.phase ? store.phaseStatuses(view.phase) : {};
  const idOf = new Map(schedule.rows.map((row, i) => [row, schedule.ids?.[i] ?? '']));
  const inView = schedule.rows.filter((row) => {
    const id = idOf.get(row);
    return !id || (statuses[id] !== 'hidden' && statuses[id] !== 'demolished' && !view.inOtherOption(store.project, id));
  });
  const filteredByView = inView.length !== schedule.rows.length;
  let rows = wanted ? inView.filter((row) => row.some((v) => String(v).toLowerCase().includes(wanted))) : [...inView];
  if (scheduleSort && scheduleSort.name === scheduleSelect.value && scheduleSort.column < schedule.columns.length) {
    const { column, descending } = scheduleSort;
    rows.sort((a, b) => {
      const [x, y] = [a[column], b[column]];
      const order = typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), undefined, { numeric: true });
      return descending ? -order : order;
    });
  }
  // Rows can be gathered by a column: those that share its value sit together under a heading, with subtotals.
  const groupSelect = $<HTMLSelectElement>('schedule-group');
  const groupName = scheduleGroup.get(scheduleSelect.value) ?? '';
  groupSelect.replaceChildren(new Option('Nothing', ''), ...schedule.columns.map((name) => new Option(name.replace(' (mm)', ''), name)));
  groupSelect.value = schedule.columns.includes(groupName) ? groupName : '';
  groupSelect.onchange = () => {
    scheduleGroup.set(scheduleSelect.value, groupSelect.value);
    renderSchedule();
  };
  const groupBy = schedule.columns.indexOf(groupSelect.value);
  if (groupBy >= 0) {
    // Groups in the order of their value; within a group, the order the rows already have.
    const place = new Map(rows.map((row, i) => [row, i]));
    rows.sort((a, b) => {
      const [x, y] = [a[groupBy], b[groupBy]];
      const order = typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), undefined, { numeric: true });
      return order || place.get(a)! - place.get(b)!;
    });
  }
  const table = document.createElement('table');
  // A column of lengths is kept in millimetres and shown in the unit chosen.
  const isLength = schedule.columns.map((name) => name.endsWith('(mm)'));
  const line = (cells: (string | number)[], tag: 'th' | 'td') => {
    const tr = document.createElement('tr');
    for (const [i, raw] of cells.entries()) {
      const cell = document.createElement(tag);
      const value = tag === 'th' && isLength[i] ? String(raw).replace('(mm)', `(${unitLabel() || 'ft-in'})`) : tag === 'td' && isLength[i] && typeof raw === 'number' ? lengthText(raw / 1000) : raw;
      cell.textContent = String(value);
      if (typeof raw === 'string') cell.className = 'text';
      tr.append(cell);
    }
    return tr;
  };
  const head = table.createTHead();
  head.append(
    line(
      schedule.columns.map((name, i) => (scheduleSort?.name === scheduleSelect.value && scheduleSort.column === i ? `${name} ${scheduleSort.descending ? '▼' : '▲'}` : name)),
      'th',
    ),
  );
  [...head.rows[0].cells].forEach((cell, i) => {
    cell.title = 'Sort by this column';
    cell.addEventListener('click', () => {
      const same = scheduleSort?.name === scheduleSelect.value && scheduleSort.column === i;
      scheduleSort = { name: scheduleSelect.value, column: i, descending: same && !scheduleSort!.descending };
      renderSchedule();
    });
  });
  // Headings sit over their column: right for numbers, left for words.
  schedule.rows[0].forEach((value, i) => (head.rows[0].cells[i].className = typeof value === 'string' ? 'text' : ''));
  table.createTBody().append(
    ...rows.map((row) => {
      const tr = line(row, 'td');
      const sel = idOf.get(row) ? store.find(idOf.get(row)!) : null;
      if (sel) {
        // A row is its element: clicking it selects it in the model.
        tr.style.cursor = 'pointer';
        tr.title = 'Select this element in the model';
        tr.addEventListener('click', () => {
          store.select(sel);
          status(`${store.label(sel) ?? 'Element'} selected. Its properties are on the left; switch to a plan or the 3D view to see it.`);
        });
        // Cells that are the element's own values can be typed over.
        const fields = SCHEDULE_EDITS[scheduleSelect.value] ?? {};
        schedule.columns.forEach((column, i) => {
          const field = fields[column];
          const cell = tr.cells[i];
          if (!field || !cell) return;
          cell.classList.add('editable');
          cell.title = 'Click to change this value';
          cell.addEventListener('click', (e) => {
            e.stopPropagation();
            if (cell.querySelector('input')) return;
            const input = document.createElement('input');
            const before = cell.textContent ?? '';
            input.value = before;
            cell.replaceChildren(input);
            input.focus();
            input.select();
            let done = false;
            const finish = (keep: boolean) => {
              if (done) return;
              done = true;
              if (!keep || input.value === before) return void (cell.textContent = before);
              const value = field.text ? input.value.trim() : parseLength(input.value);
              if (value === null || (typeof value === 'number' && value < (field.min ?? 0.01) - 1e-9)) {
                cell.textContent = before;
                return status(`${column.replace(' (mm)', '')}: ${value === null ? 'that is not a length' : `must be at least ${lengthWithUnit(field.min ?? 0.01)}`}.`, true);
              }
              store.change(sel, (item) => ((item as unknown as Record<string, unknown>)[field.key] = value === '' ? undefined : value));
              renderSchedule();
              status(`${store.label(sel) ?? 'Element'}: ${column.replace(' (mm)', '').toLowerCase()} changed.`);
            };
            input.addEventListener('keydown', (k) => {
              if (k.key === 'Enter') finish(true);
              else if (k.key === 'Escape') finish(false);
              k.stopPropagation();
            });
            input.addEventListener('blur', () => finish(true));
          });
        });
      }
      return tr;
    }),
  );
  if (groupBy >= 0) {
    // A heading before each group and its subtotals after it: numbers are added up, but not the grouping
    // column itself nor a column that is not a quantity all the way down.
    const body = table.tBodies[0];
    const made = [...body.rows];
    const summed = schedule.columns.map((name, i) => i !== groupBy && rows.every((r) => typeof r[i] === 'number') && !/^(Level|Mark|Number)$/i.test(name));
    let from = 0;
    while (from < rows.length) {
      let to = from;
      while (to < rows.length && String(rows[to][groupBy]) === String(rows[from][groupBy])) to++;
      const members = rows.slice(from, to);
      const shown = isLength[groupBy] && typeof rows[from][groupBy] === 'number' ? lengthText((rows[from][groupBy] as number) / 1000) : String(rows[from][groupBy]);
      const heading = document.createElement('tr');
      heading.className = 'group';
      const cell = document.createElement('td');
      cell.colSpan = schedule.columns.length;
      cell.className = 'text';
      cell.textContent = `${schedule.columns[groupBy].replace(' (mm)', '')}: ${shown || 'none'} (${members.length})`;
      heading.append(cell);
      body.insertBefore(heading, made[from]);
      const sub = line(schedule.columns.map((_, i) => (i === 0 ? 'Subtotal' : summed[i] ? Math.round(members.reduce((t, r) => t + (r[i] as number), 0) * 100) / 100 : '')), 'td');
      sub.className = 'subtotal';
      made[to - 1].after(sub);
      from = to;
    }
  }
  // The totals are the whole schedule's, so a filtered table says how much of it is shown instead.
  if (wanted || filteredByView) table.createTFoot().append(line([`${rows.length} of ${schedule.rows.length} rows shown${filteredByView ? ' (the phase or design option shown leaves the rest out)' : ''}`, ...schedule.columns.slice(1).map(() => '')], 'td'));
  else table.createTFoot().append(line(schedule.totals, 'td'));
  // Columns turned off are left out of the table (the CSV keeps them all).
  const off = scheduleHidden.get(scheduleSelect.value);
  if (off?.size) for (const row of table.rows) [...row.cells].reverse().forEach((cell, i, all) => off.has(all.length - 1 - i) && cell.remove());
  holder.replaceChildren(table);
}
scheduleSelect.addEventListener('change', renderSchedule);
// What the views leave out, the schedule leaves out: it is redrawn when the phase or the option shown changes.
view.subscribe(() => {
  if (activeView === 'schedule') renderSchedule();
});
scheduleFilter.addEventListener('input', renderSchedule);
$('schedule-csv').addEventListener('click', () => {
  const schedule = buildSchedule(store.project, scheduleSelect.value);
  if (!schedule.rows.length) return status('This schedule is empty, so there is nothing to export.', true);
  // The byte-order mark makes Excel read the file as UTF-8.
  // In millimetres it is the core's own CSV; in another unit the lengths are written in it.
  const inUnit = (): string => {
    const schedule = buildSchedule(store.project, scheduleSelect.value);
    const isLength = schedule.columns.map((name) => name.endsWith('(mm)'));
    const cell = (v: string | number) => (/[",\n]/.test(String(v)) ? `"${String(v).replace(/"/g, '""')}"` : String(v));
    const line = (cells: (string | number)[], head: boolean) =>
      cells.map((v, i) => cell(head && isLength[i] ? String(v).replace('(mm)', `(${unitLabel() || 'ft-in'})`) : isLength[i] && typeof v === 'number' ? lengthText(v / 1000) : v)).join(',');
    return [line(schedule.columns, true), ...schedule.rows.map((r) => line(r, false)), ...(schedule.rows.length ? [line(schedule.totals, false)] : [])].join('\r\n');
  };
  download(`\uFEFF${currentUnit() === 'mm' ? scheduleCsv(store.project, scheduleSelect.value) : inUnit()}`, `${scheduleSelect.value.toLowerCase().replace(/[^a-z]+/g, '-')}.csv`, 'text/csv');
  status(`Exported the ${scheduleSelect.value.toLowerCase()} schedule.`);
});

// ---- 3D view controls -----------------------------------------------------

$<HTMLSelectElement>('view3d-view').addEventListener('change', (e) => {
  const picked = (e.target as HTMLSelectElement).value;
  if (picked.startsWith('camera:')) {
    view3d.setView('3d');
    view3d.applyCamera(cameras[picked.slice(7)]);
    (e.target as HTMLSelectElement).value = picked;
    return;
  }
  const name = picked as ViewName;
  view3d.setView(name);
  if (name === 'walk') {
    $<HTMLCanvasElement>('view3d').focus();
    status('Walkthrough at eye height: arrow keys or W A S D walk, Q and E turn, drag looks around.');
  }
});
$<HTMLCanvasElement>('view3d').tabIndex = 0;
$<HTMLCanvasElement>('view3d').addEventListener('keydown', (e) => {
  if (view3d.viewName !== 'walk') return;
  const step = e.shiftKey ? 1 : 0.4;
  const moves: Record<string, [number, number, number]> = {
    ArrowUp: [step, 0, 0], w: [step, 0, 0], ArrowDown: [-step, 0, 0], s: [-step, 0, 0],
    a: [0, -step, 0], d: [0, step, 0], ArrowLeft: [0, 0, -0.12], q: [0, 0, -0.12], ArrowRight: [0, 0, 0.12], e: [0, 0, 0.12],
  };
  const move = moves[e.key.length === 1 ? e.key.toLowerCase() : e.key];
  if (!move) return;
  // These keys are tool shortcuts elsewhere: here they only walk.
  e.preventDefault();
  e.stopPropagation();
  view3d.walk(...move);
});
$('open-templates').addEventListener('click', () => openViewTemplates(view, status));
$('open-filters').addEventListener('click', () => openFilters(view, () => store.project, status));
// The rules' colours follow the model: worked out again when it changes.
view.applyFilters(store.project);
view.applyTrades(store.project);
store.subscribe(() => {
  const [rules, trades] = [view.applyFilters(store.project), view.applyTrades(store.project)];
  if (rules || trades) view.changed();
});
$('open-view-props').addEventListener('click', () => openViewProperties(store, view));

const imageInput = $<HTMLInputElement>('image-file');
const imageWidth = $<HTMLInputElement>('image-width');
$('open-image').addEventListener('click', () => imageInput.click());
/** Show a page of a PDF under the plan. Resolves with a line about it. */
async function openPdf(bytes: Uint8Array, fileName: string, pageNumber: number): Promise<string> {
  const { picture, pages, page } = await readPdfPage(bytes, pageNumber);
  plan.setImage(picture, Math.max(0.1, ribbonLength('image-width')));
  $<HTMLButtonElement>('clear-rvt').disabled = false;
  return `Page ${page} of ${pages} of ${fileName} is under the plan, ${lengthWithUnit(ribbonLength('image-width'))} wide. Change "Image width" to scale it to a known distance${pages > 1 ? ', or "PDF page" and link it again for another page' : ''}. It is not saved with the project.`;
}

imageInput.addEventListener('change', async () => {
  const file = imageInput.files?.[0];
  imageInput.value = '';
  if (!file) return;
  if (file.type === 'application/pdf' || /\.pdf$/i.test(file.name)) {
    status(`Reading ${file.name}…`);
    try {
      status(await openPdf(new Uint8Array(await file.arrayBuffer()), file.name, Number($<HTMLInputElement>('pdf-page').value)));
    } catch (err) {
      status(`Could not open ${file.name}. ${(err as Error).message}`, true);
    }
    return;
  }
  const picture = new Image();
  picture.onload = () => {
    plan.setImage(picture, Math.max(0.1, ribbonLength('image-width')));
    $<HTMLButtonElement>('clear-rvt').disabled = false;
    status(`${file.name} is under the plan, ${lengthWithUnit(ribbonLength('image-width'))} wide. Change "Image width" to scale it to a known distance. It is not saved with the project.`);
  };
  picture.onerror = () => status(`Could not open ${file.name}: it is not a picture this browser can show.`, true);
  picture.src = URL.createObjectURL(file);
});
imageWidth.addEventListener('change', () => {
  const metres = ribbonLength('image-width');
  if (metres >= 0.1) plan.setImageWidth(metres);
});
$<HTMLSelectElement>('view3d-style').addEventListener('change', (e) =>
  view3d.setStyle((e.target as HTMLSelectElement).value as VisualStyle),
);

// ---- modify tools ---------------------------------------------------------

const modifyButtons = [...document.querySelectorAll<HTMLButtonElement>('[data-modify]')];
for (const b of modifyButtons) {
  b.addEventListener('click', () => {
    const action = b.dataset.modify!;
    if (!store.selection) return status('Select an element first.', true);
    if (action === 'rotate-by') {
      const degrees = Number($<HTMLInputElement>('rotate-angle').value);
      if (!Number.isFinite(degrees) || !degrees) return status('Give an angle to rotate by, in degrees.', true);
      store.rotateBy(degrees);
      return status(`Rotated ${Math.abs(degrees)}° ${degrees > 0 ? 'clockwise' : 'anticlockwise'} about the middle of the selection.`);
    }
    if (action === 'scale') {
      const factor = Number($<HTMLInputElement>('scale-factor').value);
      if (!(factor > 0.01)) return status('The scale factor must be above 0.01.', true);
      store.scaleBy(factor);
      return status(`Scaled by ${factor} about the middle of the selection. Thicknesses and sections kept their size.`);
    }
    if (action === 'match-type') {
      // The first element selected gives its type to the others of its kind.
      const [source, ...others] = store.allSelected;
      const from = findElement(store.project, source) as { type?: string; kind?: string } | undefined;
      const same = others.filter((o) => o.kind === source.kind && (findElement(store.project, o) as { kind?: string } | undefined)?.kind === from?.kind);
      if (!from || !same.length) return status('Select the element to copy the type from, then Shift-click others of the same kind.', true);
      for (const sel of same) {
        store.change(sel, (item) => {
          if (from.type === undefined) return;
          const target = item as { type?: string; thickness?: number; width?: number; height?: number; sill?: number };
          target.type = from.type;
          // A type brings its size with it: a wall's or floor's thickness, a door's or window's opening.
          if (sel.kind === 'wall' || sel.kind === 'slab') target.thickness = typeThickness(assemblyType(store.project, sel.kind === 'wall' ? 'wall' : 'floor', from.type));
          const opening = sel.kind === 'opening' && store.project.openingTypes.find((t) => t.id === from.type);
          if (opening) Object.assign(target, { width: opening.width, height: opening.height, sill: opening.sill });
        });
      }
      store.selectMany([source, ...same]);
      return status(`${same.length} element${same.length === 1 ? ' now has' : 's now have'} the type of ${store.label(source)}.`);
    }
    if (action === 'select-similar') return selectSimilar();
    if (action === 'create-similar') return createSimilar();
    if (action === 'copy') store.duplicateSelection();
    else if (action === 'delete') store.deleteSelection();
    else if (action === 'offset') {
      const distance = ribbonLength('offset-distance');
      if (!Number.isFinite(distance) || Math.abs(distance) < 0.01) return status('Offset distance must be at least 10 mm, either way.', true);
      const made = store.offsetSelection(distance);
      if (made) status(`Offset ${made} ${made === 1 ? 'copy' : 'copies'} by ${lengthWithUnit(distance)}.`);
      else status('Offset works on walls, railings and other lines. Select one first.', true);
    }
    else if (action === 'array') {
      const count = Number($<HTMLInputElement>('array-count').value);
      const spacing = ribbonLength('array-spacing');
      if (!Number.isInteger(count) || count < 1 || count > 50) return status('Copies must be a whole number from 1 to 50.', true);
      if (!(spacing >= 0.01)) return status('Spacing must be at least 10 mm.', true);
      const direction = $<HTMLSelectElement>('array-direction').value;
      const sign = direction.startsWith('-') ? -1 : 1;
      store.arraySelection(count, direction.endsWith('x') ? sign * spacing : 0, direction.endsWith('y') ? sign * spacing : 0);
      status(`Made ${count} ${count === 1 ? 'copy' : 'copies'}.`);
    } else if (store.selection.kind === 'opening' && !store.others.length) {
      status('A door or window cannot be rotated or mirrored on its own: it follows its wall.', true);
    } else store.transformSelection(action as 'rotate' | 'mirror-x' | 'mirror-y');
  });
}
/** What makes two elements "the same" for Select all instances: their kind, and their type where they have one. */
function similarityKey(sel: NonNullable<Selection>): string | null {
  const p = store.project;
  const item = findElement(p, sel) as Record<string, unknown> | undefined;
  if (!item) return null;
  const sub = sel.kind === 'wall' ? (item.curtain ? 'curtain' : (item.type ?? '')) : (item.kind ?? item.role ?? item.family ?? '');
  const type = sel.kind === 'opening' || sel.kind === 'slab' ? (item.type ?? '') : '';
  return `${sel.kind}|${sub}|${type}`;
}

/** Select everything on the active level that matches the selected element's kind and type. */
function selectSimilar(): void {
  const sel = store.selection!;
  const key = similarityKey(sel);
  const p = store.project;
  const levelOf = (kind: SelectionKind, item: { levelId?: string; wallId?: string }) =>
    kind === 'opening' ? p.walls.find((w) => w.id === item.wallId)?.levelId : item.levelId;
  const lists: [SelectionKind, { id: string; levelId?: string; wallId?: string }[]][] = [
    ['wall', p.walls], ['opening', p.openings], ['slab', p.slabs], ['column', p.columns], ['stair', p.stairs], ['room', p.rooms],
    ['grid', p.grids], ['dimension', p.dimensions], ['text', p.texts], ['tag', p.tags], ['railing', p.railings], ['ramp', p.ramps],
    ['component', p.components], ['member', p.members], ['footing', p.footings], ['extrusion', p.extrusions], ['shaft', p.shafts],
  ];
  const found = (lists.find(([kind]) => kind === sel.kind)?.[1] ?? [])
    .filter((item) => sel.kind === 'grid' || levelOf(sel.kind, item) === store.activeLevelId)
    .map((item) => ({ kind: sel.kind, id: item.id }))
    .filter((s) => similarityKey(s) === key);
  if (found.length) store.selectMany(found);
  status(`${found.length} selected: every ${store.label(sel)?.replace(/ \d+$/, '').toLowerCase() ?? sel.kind} like it on ${store.activeLevel.name}.`);
}

/** Start the tool that draws another of the selected element, with its type. */
function createSimilar(): void {
  const sel = store.selection!;
  const item = findElement(store.project, sel) as Record<string, string | undefined> | undefined;
  if (!item) return;
  let tool: Tool;
  switch (sel.kind) {
    case 'wall':
      tool = item.curtain ? 'curtain' : 'wall';
      if (!item.curtain) store.wallTypeId = item.type;
      break;
    case 'opening':
      tool = item.kind as Tool;
      if (tool === 'door') store.doorTypeId = item.type;
      else store.windowTypeId = item.type;
      break;
    case 'slab':
      tool = item.kind as Tool;
      if (tool === 'floor') store.floorTypeId = item.type;
      break;
    case 'member':
      tool = item.role as Tool;
      break;
    case 'component':
      tool = 'component';
      if (item.family) store.family = item.family;
      break;
    default:
      tool = sel.kind as Tool;
  }
  store.select(null);
  // Show the ribbon tab the tool lives on.
  const panel = document.querySelector<HTMLElement>(`.tabpanel [data-tool="${tool}"]`)?.closest<HTMLElement>('.tabpanel')?.dataset.panel;
  if (panel) document.querySelector<HTMLButtonElement>(`.tabs [data-tab="${panel}"]`)?.click();
  plan.setTool(tool);
}

$('tag-all').addEventListener('click', () => {
  const p = store.project;
  const level = store.activeLevelId;
  const tagged = new Set(p.tags.map((t) => t.target.id));
  const wallLevel = (id: string) => p.walls.find((w) => w.id === id)?.levelId;
  const targets: NonNullable<Selection>[] = [
    ...p.openings.filter((o) => wallLevel(o.wallId) === level).map((o) => ({ kind: 'opening' as const, id: o.id })),
    ...p.rooms.filter((r) => r.levelId === level).map((r) => ({ kind: 'room' as const, id: r.id })),
    ...p.columns.filter((c) => c.levelId === level).map((c) => ({ kind: 'column' as const, id: c.id })),
    ...p.components.filter((c) => c.levelId === level).map((c) => ({ kind: 'component' as const, id: c.id })),
  ].filter((t) => !tagged.has(t.id));
  let made = 0;
  for (const target of targets) {
    const at = store.anchor(target);
    if (!at) continue;
    // Above and to the right of the element, so the leader shows.
    store.addTag(target, at.x + 0.6, at.y - 0.6);
    made++;
  }
  status(made ? `Tagged ${made} element${made === 1 ? '' : 's'} on ${store.activeLevel.name}.` : 'Every door, window, room, column and component on this level already has a tag.');
});

$('purge').addEventListener('click', () => {
  const p = store.project;
  const removed: string[] = [];
  const attempt = (name: string, remove: () => void) => {
    try {
      remove();
      removed.push(name);
    } catch {
      // In use after all, or the last of its kind: it stays.
    }
  };
  for (const t of p.openingTypes) {
    const first = p.openingTypes.find((x) => x.kind === t.kind)!.id;
    if (t.id !== first && !p.openings.some((o) => o.kind === t.kind && o.type === t.id)) attempt(t.name, () => store.deleteOpeningType(t.id));
  }
  for (const t of p.types) if (store.typeUses(t.id) === 0 && p.types.filter((x) => x.kind === t.kind)[0].id !== t.id) attempt(t.name, () => store.deleteType(t.id));
  for (const m of p.materials) {
    // Types go first, so a material only they used is free by now.
    const uses = store.materialUses(m.id);
    if (uses.elements + uses.layers === 0 && !['glass'].includes(m.id)) attempt(m.name, () => store.deleteMaterial(m.id));
  }
  status(
    removed.length
      ? `Purged ${removed.length} unused: ${removed.slice(0, 6).join(', ')}${removed.length > 6 ? '…' : ''}. Undo brings them back one at a time.`
      : 'Nothing to purge: every material and type is in use or is the default of its kind.',
  );
});

// ---- section box and sun ----------------------------------------------------

const sectionBoxPanel = $<HTMLFormElement>('section-box');
function applySectionBox(): void {
  const on = $<HTMLInputElement>('section-box-on').checked;
  sectionBoxPanel.hidden = !on;
  const bounds = on ? view3d.modelBounds() : null;
  if (!bounds) return view3d.setSectionBox(null);
  const pct = (edge: string) => Number(sectionBoxPanel.querySelector<HTMLInputElement>(`[data-edge=${edge}]`)!.value) / 100;
  const size = bounds.getSize(new THREE.Vector3());
  // A little outside the model at 0 and 100, so that nothing is shaved off until a slider moves.
  const at = (axis: 'x' | 'y' | 'z', t: number) => bounds.min[axis] - 0.01 + (size[axis] + 0.02) * t;
  const box = new THREE.Box3(
    new THREE.Vector3(at('x', pct('x0')), at('y', pct('y0')), at('z', pct('z0'))),
    new THREE.Vector3(at('x', pct('x1')), at('y', pct('y1')), at('z', pct('z1'))),
  );
  view3d.setSectionBox(box);
}
$('section-box-on').addEventListener('change', () => {
  applySectionBox();
  status($<HTMLInputElement>('section-box-on').checked ? 'Section box on: drag the sliders to cut into the model from each side.' : 'Section box off.');
});
sectionBoxPanel.addEventListener('input', (e) => {
  // Opposite edges cannot pass each other.
  const moved = e.target as HTMLInputElement;
  const axis = moved.dataset.edge![0];
  const low = sectionBoxPanel.querySelector<HTMLInputElement>(`[data-edge=${axis}0]`)!;
  const high = sectionBoxPanel.querySelector<HTMLInputElement>(`[data-edge=${axis}1]`)!;
  if (Number(low.value) > Number(high.value) - 2) {
    if (moved === low) low.value = String(Number(high.value) - 2);
    else high.value = String(Number(low.value) + 2);
  }
  applySectionBox();
});
const sunOn = $<HTMLInputElement>('sun-on');
const sunHour = $<HTMLInputElement>('sun-hour');
const applySun = () => {
  sunHour.disabled = !sunOn.checked;
  $('sun-panel').hidden = !sunOn.checked;
  // The day of the year, from the date.
  const date = new Date(`${$<HTMLInputElement>('sun-date').value || '2026-06-21'}T12:00:00Z`);
  const day = Math.round((date.getTime() - Date.UTC(date.getUTCFullYear(), 0, 0)) / 86400000);
  view3d.setSun(sunOn.checked, Number(sunHour.value), Number($<HTMLInputElement>('sun-latitude').value) || 0, day);
};
sunOn.addEventListener('change', () => {
  applySun();
  const h = Number(sunHour.value);
  status(sunOn.checked ? `Sun and shadows on, at ${Math.floor(h)}:${h % 1 ? '30' : '00'}. The slider beside it sets the hour.` : 'Sun and shadows off.');
});
sunHour.addEventListener('input', applySun);
$('sun-latitude').addEventListener('change', applySun);
$('sun-date').addEventListener('change', applySun);

/** Cameras: saved 3D views, kept in this browser. */
const cameras: Record<string, number[]> = (() => {
  try {
    return JSON.parse(localStorage.getItem('web-bim-editor.cameras') ?? '{}');
  } catch {
    return {};
  }
})();
// A group as a file: the selected elements, to load into other projects.
$('save-group').addEventListener('click', () => {
  if (!store.selection) return status('Select the elements to save as a group first.', true);
  const name = store.groupOf(store.selection.id)?.name ?? 'Group';
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([JSON.stringify({ groupFile: name, elements: JSON.parse(store.exportSelection()) })], { type: 'application/json' }));
  link.download = `${name.replace(/[^\w\- ]+/g, '').trim() || 'group'}.group.json`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  status(`${store.allSelected.length} element${store.allSelected.length === 1 ? '' : 's'} saved as a group file.`);
});
const groupFile = $<HTMLInputElement>('group-file');
$('load-group').addEventListener('click', () => groupFile.click());
groupFile.addEventListener('change', async () => {
  const file = groupFile.files?.[0];
  groupFile.value = '';
  if (!file) return;
  status(loadGroupFile(await file.text(), file.name), false);
});
/** Put a group file's elements on the active level as one group. Returns what to say. */
function loadGroupFile(text: string, fileName: string): string {
  try {
    const data = JSON.parse(text);
    if (!Array.isArray(data.elements)) throw new Error('no elements');
    const count = store.importGroup(JSON.stringify(data.elements), typeof data.groupFile === 'string' ? data.groupFile : 'Group');
    return `${count} element${count === 1 ? '' : 's'} loaded from ${fileName} onto ${store.activeLevel.name}, as one group, in the place they had. Drag one to move them all.`;
  } catch {
    status(`${fileName} is not a group file.`, true);
    return `${fileName} is not a group file.`;
  }
}
// Group and ungroup, on the Modify tab.
$('do-group').addEventListener('click', () => {
  try {
    const count = store.allSelected.length;
    store.group();
    status(`${count} elements grouped: a click on one picks them all, and they move together. Alt-click picks one alone.`);
  } catch (err) {
    status((err as Error).message, true);
  }
});
$('do-ungroup').addEventListener('click', () => {
  const broken = store.ungroup();
  status(broken ? `Group broken up: its elements are picked one by one again.` : 'Nothing selected is in a group.', !broken);
});
let shiftHeld = false;
for (const type of ['keydown', 'keyup'] as const) window.addEventListener(type, (e) => (shiftHeld = e.shiftKey));
// Alt held: a click picks the one element, even inside a group.
for (const type of ['keydown', 'keyup'] as const) window.addEventListener(type, (e) => (store.pickInsideGroups = e.altKey));
$('render-rays').addEventListener('click', () => openRender((aspect) => view3d.rayScene(aspect), status));
$('play-cameras').addEventListener('click', async () => {
  const path = Object.values(cameras);
  if (path.length < 2) return status('Save two or more cameras first (+ Camera): the path goes through them in the order they were saved.', true);
  status(`Walking through ${path.length} cameras…`);
  if (await view3d.playPath(path)) status(`Walked through ${path.length} cameras.`);
});
$('record-cameras').addEventListener('click', async () => {
  const path = Object.values(cameras);
  if (path.length < 2) return status('Save two or more cameras first (+ Camera): the video walks through them in the order they were saved.', true);
  status(`Recording a walk through ${path.length} cameras…`);
  const video = await view3d.record(() => view3d.playPath(path));
  if (!video || !video.size) return status('This browser cannot record the 3D window as a video.', true);
  download(video, video.type.includes('mp4') ? 'mp4' : 'webm', video.type);
  status(`Walkthrough saved as a video: ${path.length} cameras, ${(video.size / 1e6).toFixed(1)} MB.`);
});
$('save-camera').addEventListener('click', () => {
  let n = Object.keys(cameras).length + 1;
  while (cameras[`Camera ${n}`]) n++;
  cameras[`Camera ${n}`] = view3d.cameraState();
  try {
    localStorage.setItem('web-bim-editor.cameras', JSON.stringify(cameras));
  } catch {
    // It still holds for this session.
  }
  renderViewList();
  status(`Saved this view as Camera ${n}. Pick it from the 3D window's view list to come back to it.`);
});

$('mirror-copy').addEventListener('change', (e) => (modifyTool.copy = (e.target as HTMLInputElement).checked));
$('radial-count').addEventListener('change', (e) => (modifyTool.count = Math.min(72, Math.max(2, Math.round(Number((e.target as HTMLInputElement).value) || 2)))));
$('radial-angle').addEventListener('change', (e) => (modifyTool.degrees = Number((e.target as HTMLInputElement).value) || 360));
$('plan-fit').addEventListener('click', () => plan.fit());
$('fit-all').addEventListener('click', () => {
  plan.fit();
  view3d.fit();
});
plan.onZoom = (percent) => ($('plan-zoom').textContent = `${percent}%`);
// A drawing scale on screen: the plan zoomed so that a metre measures what it would on paper at that scale.
$<HTMLSelectElement>('plan-scale').addEventListener('change', (e) => {
  const select = e.target as HTMLSelectElement;
  if (!select.value) return;
  planScale = Number(select.value);
  plan.setPaperScale(planScale);
  status(`The plan is at 1 : ${select.value} on a screen of 96 dots to the inch. Scrolling zooms away from it.`);
  select.value = '';
});
// A new text note is selected: put the caret in its Text field, ready to type over.
plan.onTextPlaced = () => {
  const field = document.querySelector<HTMLInputElement>('#props input');
  field?.focus();
  field?.select();
};

// ---- ribbon tabs ----------------------------------------------------------

const ribbonTabs = [...document.querySelectorAll<HTMLButtonElement>('.tabs [data-tab]')];
for (const tab of ribbonTabs) {
  tab.addEventListener('click', () => {
    for (const t of ribbonTabs) t.setAttribute('aria-selected', String(t === tab));
    for (const panel of document.querySelectorAll<HTMLElement>('.tabpanel')) {
      panel.hidden = panel.dataset.panel !== tab.dataset.tab;
    }
  });
}

// ---- resizable panels -----------------------------------------------------

const LAYOUT_KEY = 'web-bim-editor.layout';
const sizes: { dock?: number; props?: number; plan?: number } = (() => {
  try {
    return JSON.parse(localStorage.getItem(LAYOUT_KEY) ?? '{}') ?? {};
  } catch {
    return {};
  }
})();
const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), Math.max(lo, hi));

function applySizes(): void {
  const main = $('workspace');
  const dock = main.querySelector<HTMLElement>('.dock')!;
  if (sizes.dock) main.style.setProperty('--dock-w', `${sizes.dock}px`);
  if (sizes.props) dock.style.setProperty('--props-h', `${sizes.props}px`);
  if (sizes.plan) {
    $('panes').style.setProperty('--plan-fr', `${sizes.plan}fr`);
    $('panes').style.setProperty('--view3d-fr', `${1 - sizes.plan}fr`);
  }
}

/** Make a splitter draggable, and movable with the arrow keys. `move` gets the pointer position. */
function splitter(id: string, move: (x: number, y: number) => void): void {
  const handle = $(id);
  const done = () => {
    try {
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(sizes));
    } catch {
      // Sizes still apply for this session.
    }
  };
  handle.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    handle.setPointerCapture(e.pointerId);
    handle.classList.add('dragging');
    document.body.classList.add('resizing');
  });
  handle.addEventListener('pointermove', (e) => {
    if (!handle.hasPointerCapture(e.pointerId)) return;
    move(e.clientX, e.clientY);
    applySizes();
  });
  const end = () => {
    handle.classList.remove('dragging');
    document.body.classList.remove('resizing');
    done();
  };
  handle.addEventListener('pointerup', end);
  handle.addEventListener('pointercancel', end);
  handle.addEventListener('keydown', (e) => {
    const step = { ArrowLeft: [-16, 0], ArrowRight: [16, 0], ArrowUp: [0, -16], ArrowDown: [0, 16] }[e.key];
    if (!step) return;
    e.preventDefault();
    const r = handle.getBoundingClientRect();
    move(r.left + r.width / 2 + step[0], r.top + r.height / 2 + step[1]);
    applySizes();
    done();
  });
}

splitter('split-dock', (x) => {
  const r = $('workspace').getBoundingClientRect();
  sizes.dock = clamp(x - r.left - 6, 180, Math.min(600, r.width - 320));
});
splitter('split-panels', (_x, y) => {
  const r = document.querySelector<HTMLElement>('.dock')!.getBoundingClientRect();
  sizes.props = clamp(y - r.top - 2, 70, r.height - 90);
});
splitter('split-views', (x) => {
  const r = $('panes').getBoundingClientRect();
  sizes.plan = clamp((x - r.left) / r.width, 0.15, 0.85);
});
applySizes();

const undo = (): void => {
  if (!store.undo() && together.project) status('There is nothing of yours left to undo: others have worked on it since.');
  render();
};
$('undo').addEventListener('click', undo);
$('redo').addEventListener('click', () => store.redo());
// The browser's own menu has nothing for a drawing. It stays where text is typed or selected, to copy and paste.
document.addEventListener('contextmenu', (e) => {
  const typing = (e.target as Element | null)?.closest?.('input:not([type=checkbox], [type=radio], [type=range], [type=color], [type=file]), textarea, [contenteditable=true]');
  if (!typing && !getSelection()?.toString()) e.preventDefault();
});
$('fit').addEventListener('click', () => view3d.fit());
$('add-level').addEventListener('click', () => store.addLevel());
plan.onCursor = (x, y) => {
  $('coords').textContent = `X ${lengthText(x)}  Y ${lengthWithUnit(-y)}`;
  together.pointer(x, y);
};

// ---- project ------------------------------------------------------------

const nameInput = $<HTMLInputElement>('name');
nameInput.addEventListener('change', () => {
  const name = nameInput.value.trim() || 'Untitled house';
  store.rename(name);
});

$('new').addEventListener('click', () => {
  if (!together.project && store.project.walls.length && !confirm('Start a new project? The current one will be replaced.')) return;
  showFiled(null);
  store.load(emptyProject());
});

function download(data: BlobPart, extension: string, type: string): void {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([data], { type }));
  a.download = `${store.project.name.replace(/[^\w\- ]+/g, '').trim() || 'project'}.${extension}`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

/** A scan to keep in a saved project file: no more than 40,000 of its points, taken evenly, as text. */
function scanForFile(points: Float32Array): { points: number; data: string } {
  const count = Math.floor(points.length / 6);
  const step = Math.max(1, Math.ceil(count / 40_000));
  const kept = new Float32Array(Math.ceil(count / step) * 6);
  for (let i = 0, k = 0; i < count; i += step, k++) kept.set(points.subarray(i * 6, i * 6 + 6), k * 6);
  const bytes = new Uint8Array(kept.buffer);
  let text = '';
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return { points: kept.length / 6, data: btoa(text) };
}

/** The scan kept in a project file, as the points it holds; null if what is there cannot be read. */
function scanFromFile(scan: unknown): Float32Array | null {
  const data = (scan as { data?: unknown } | null)?.data;
  if (typeof data !== 'string') return null;
  try {
    const text = atob(data);
    const bytes = new Uint8Array(text.length - (text.length % 24));
    for (let i = 0; i < bytes.length; i++) bytes[i] = text.charCodeAt(i);
    const points = new Float32Array(bytes.buffer);
    return points.length >= 6 && points.every((v) => Number.isFinite(v)) ? points : null;
  } catch {
    return null;
  }
}

/** Save: on the server when there is one, or else to a file. */
$('save').addEventListener('click', () => {
  void (async () => {
    // Long enough to be seen, however quick the server is.
    const seen = new Promise((r) => setTimeout(r, 500));
    notice('Saving…', 'busy');
    try {
      let said: string;
      if (!server()?.me) {
        await saveFile();
        said = 'Saved as a file in your downloads.';
      } else if (together.project) {
        await together.flush();
        said = `"${store.project.name}" is saved on the server.`;
      } else said = `"${await toServer(store.project)}" is saved on the server. From now on it is saved as you change it.`;
      status(said);
      await seen;
      notice(said, 'done');
    } catch (err) {
      notice(`Not saved. ${(err as Error).message}`, 'error');
      status((err as Error).message, true);
    }
  })();
});
$('save-file').addEventListener('click', () => void saveFile());

/** Save the project to a file on this computer. */
async function saveFile(): Promise<void> {
  // A scan that is on show is kept in the file with the project, thinned; the editor's own state does not hold it.
  const scan = view3d.cloud ? scanForFile(view3d.cloud) : null;
  // So are the shapes of the file it was imported from, for what is still drawn with them.
  const filed = view3d.filedShapes && (await pack(view3d.filedShapes.data));
  download(JSON.stringify({ ...store.project, ...(scan && { scan }), ...(filed && { filed }) }, null, 2), 'bim.json', 'application/json');
  if (scan) status(`Saved, with ${scan.points.toLocaleString()} points of the scan kept in the file.`);
}

// ---- exchange -----------------------------------------------------------

function hasModel(): boolean {
  if (store.project.walls.length || store.project.slabs.length) return true;
  status('There is nothing to export yet: draw a wall, floor or roof first.', true);
  return false;
}

$('export-dxf').addEventListener('click', () => {
  if (!hasModel()) return;
  download(planDxf(store.project, store.activeLevelId), 'dxf', 'application/dxf');
  status(`Exported the plan of ${store.activeLevel.name} as DXF, in millimetres, on a layer for each kind of element.`);
});
$('export-ifc').addEventListener('click', () => {
  if (!hasModel()) return;
  // With a phase shown, the export is the building as it stands at that phase: what is not yet built or
  // already demolished is left out, with the doors and windows of walls left out.
  let project = store.project;
  let note = '';
  if (view.phase) {
    const statuses = store.phaseStatuses(view.phase);
    const gone = (id: string) => statuses[id] === 'hidden' || statuses[id] === 'demolished';
    const copy = structuredClone(store.project) as unknown as Record<string, unknown>;
    let left = 0;
    for (const [key, list] of Object.entries(copy)) {
      if (!Array.isArray(list) || !list.every((x) => x && typeof x === 'object' && typeof (x as { id?: unknown }).id === 'string')) continue;
      if (['levels', 'phases', 'materials', 'types', 'openingTypes', 'families', 'sheets', 'systems', 'options', 'worksets', 'parameters'].includes(key)) continue;
      const kept = (list as { id: string; wallId?: string }[]).filter((x) => !gone(x.id) && !(x.wallId && gone(x.wallId)));
      left += list.length - kept.length;
      copy[key] = kept;
    }
    try {
      if (left) {
        project = parseProject(copy);
        note = ` ${left} element${left === 1 ? '' : 's'} not standing at the phase shown ${left === 1 ? 'was' : 'were'} left out.`;
      }
    } catch {
      note = ' Every phase is in it: the model could not be cut down to the phase shown.';
    }
  }
  const shapes = view3d.filedShapes?.forExport(store.scene(), store.project);
  download(shapes ? toIfcDetailed(project, shapes) : toIfc(project), 'ifc', 'application/x-step');
  status(`Exported IFC4${shapes ? ', with the shapes and colours of the imported file for what still has them' : ''}.${note}`);
});

$('export-glb').addEventListener('click', async () => {
  if (!hasModel()) return;
  try {
    download(await view3d.exportGlb(), 'glb', 'model/gltf-binary');
    status('Exported glTF.');
  } catch (err) {
    status(`Could not export glTF. ${(err as Error).message}`, true);
  }
});

let rvtWorker: Worker | null = null;

/** Decode a Revit file and show it as the reference model. Resolves with a line about it. */
function openRvt(bytes: Uint8Array, fileName: string): Promise<string> {
  rvtWorker?.terminate(); // a newer file replaces one still decoding
  const worker = (rvtWorker = new Worker(new URL('./rvt-worker.ts', import.meta.url), { type: 'module' }));
  status(`Reading ${fileName}…`);
  return new Promise<string>((resolve, reject) => {
    worker.addEventListener('error', (e) => reject(new Error(e.message || 'the Revit reader failed to start')));
    worker.addEventListener('message', async (ev) => {
      const msg = ev.data;
      if (msg.type === 'progress') {
        const pct = msg.total ? ` ${Math.round((100 * msg.done) / msg.total)}%` : '';
        status(`Reading ${fileName}: ${msg.stage}${pct}`);
      } else if (msg.type === 'error') {
        reject(new Error(msg.message));
      } else if (msg.type === 'ready') {
        try {
          const glb = msg.glb as Uint8Array;
          const segments = await view3d.setReference(
            glb.buffer.slice(glb.byteOffset, glb.byteOffset + glb.byteLength) as ArrayBuffer,
            msg.levels,
          );
          if (!segments.length) {
            view3d.clearReference();
            plan.setUnderlay(null);
            return reject(new Error('It opened, but no drawable geometry was recovered from it.'));
          }
          plan.setUnderlay(segments);
          $<HTMLButtonElement>('clear-rvt').disabled = false;
          renderFloorList();
          const release = msg.release ? ` (Revit ${msg.release})` : '';
          resolve(
            `${fileName}${release} is shown as a reference: ${msg.entities} elements read. ` +
              'It is not editable and is not saved with the project.',
          );
        } catch (err) {
          reject(err);
        }
      }
    });
    worker.postMessage({ bytes }, [bytes.buffer]);
  }).finally(() => {
    worker.terminate();
    if (rvtWorker === worker) rvtWorker = null;
  });
}

const ifcInput = $<HTMLInputElement>('ifc-file');
$('open-ifc').addEventListener('click', () => ifcInput.click());
ifcInput.addEventListener('change', async () => {
  const file = ifcInput.files?.[0];
  ifcInput.value = '';
  if (!file) return;
  try {
    status(`Reading ${file.name}…`);
    status(await openIfc(new Uint8Array(await file.arrayBuffer()), file.name));
  } catch (err) {
    status(`Could not open ${file.name}. ${(err as Error).message}`, true);
  }
});

/**
 * Read a Revit file as an editable project in this editor's own format. The open Revit reader decodes the
 * file; its walls, curtain walls, doors, windows, levels, wall types and materials are mapped straight from
 * what it decodes, and the other kinds of element are measured from the shapes it recovers. Resolves with a
 * line about what was made and what was left out.
 */
function importRvtFile(bytes: Uint8Array, fileName: string): Promise<string> {
  rvtWorker?.terminate();
  const worker = (rvtWorker = new Worker(new URL('./rvt-worker.ts', import.meta.url), { type: 'module' }));
  status(`Reading ${fileName}…`);
  return new Promise<string>((resolve, reject) => {
    worker.addEventListener('error', (e) => reject(new Error(e.message || 'the Revit reader failed to start')));
    worker.addEventListener('message', async (ev) => {
      const msg = ev.data;
      if (msg.type === 'progress') {
        const pct = msg.total ? ` ${Math.round((100 * msg.done) / msg.total)}%` : '';
        status(`Reading ${fileName}: ${msg.stage}${pct}`);
      } else if (msg.type === 'error') {
        reject(new Error(msg.message));
      } else if (msg.type === 'model') {
        try {
          const name = fileName.replace(/\.(rvt|rte)$/i, '');
          // What can be measured from the shapes the reader recovers; a file with none starts from an empty project.
          let shaped: Awaited<ReturnType<typeof importIfc>> | null = null;
          try {
            shaped = await importIfc(new TextEncoder().encode(msg.ifc as string), name);
          } catch {
            shaped = null;
          }
          const project = parseProject(shaped?.project ?? { version: 1, name, levels: [{ id: 'level-1', name: 'Level 1', elevation: 0, height: 3 }] });
          const mapped = applyRvtModel(project, msg.model as RvtModel);
          const read = parseProject(project);
          if (!read.walls.length && !read.slabs.length && !read.columns.length && !read.components.length && !read.rooms.length) throw new Error('The reader recovered no walls, floors or columns from it to make elements from. Link it as a reference instead.');
          showFiled(null);
          store.load(read);
          plan.fit();
          view3d.setFloor(null);
          renderFloorList();
          const count = (n: number, one: string, many = `${one}s`) => (n ? `${n} ${n === 1 ? one : many}` : '');
          const direct = [count(mapped.walls, 'wall'), count(mapped.curtainWalls, 'curtain wall'), count(mapped.doors, 'door'), count(mapped.windows, 'window'), count(mapped.wallOpenings, 'wall opening'), count(mapped.floors, 'floor'), count(mapped.rooms, 'room'), count(mapped.components, 'component'), count(mapped.wallTypes, 'wall type'), count(mapped.materials, 'material')].filter(Boolean).join(', ');
          const fitted = [count(read.slabs.length - mapped.floors, 'floor or roof', 'floors and roofs'), count(read.columns.length, 'column'), count(read.stairs.length, 'stair'), count(read.members.length, 'beam')].filter(Boolean).join(', ');
          // What the shapes left out, less what was mapped from the model instead: curtain walls with their panels, and placed families.
          let placed = mapped.components;
          const left = Object.entries(shaped?.left ?? {})
            .filter(([kind]) => !(kind === 'IFCPLATE' && mapped.curtainWalls) && kind !== 'IFCCURTAINWALL' && kind !== 'IFCSPACE')
            .map(([kind, n]): [string, number] => {
              if (kind !== 'IFCFURNITURE' && kind !== 'IFCBUILDINGELEMENTPROXY') return [kind, n];
              const taken = Math.min(n, placed);
              placed -= taken;
              return [kind, n - taken];
            })
            .filter(([, n]) => n > 0);
          const missed = left.reduce((sum, [, n]) => sum + n, 0);
          const release = msg.release ? ` (Revit ${msg.release})` : '';
          resolve(
            `${fileName}${release} imported into this editor's format on ${count(read.levels.length, 'level')}. Mapped from the Revit model: ${direct || 'nothing'}.` +
              (fitted ? ` Measured from its shapes: ${fitted}.` : '') +
              (missed ? ` ${missed} other element${missed === 1 ? ' was' : 's were'} left out (${left.slice(0, 4).map(([kind, n]) => `${n} ${kind.replace(/^IFC/, '').toLowerCase()}`).join(', ')}): link the file as well to see them.` : '') +
              ' How much of a Revit file can be read depends on its release.',
          );
        } catch (err) {
          reject(err);
        }
      }
    });
    worker.postMessage({ bytes, want: 'model' }, [bytes.buffer]);
  }).finally(() => {
    worker.terminate();
    if (rvtWorker === worker) rvtWorker = null;
  });
}

const rvtImportInput = $<HTMLInputElement>('rvt-import-file');
$('import-rvt').addEventListener('click', () => rvtImportInput.click());
rvtImportInput.addEventListener('change', async () => {
  const file = rvtImportInput.files?.[0];
  rvtImportInput.value = '';
  if (!file) return;
  if (store.project.walls.length && !confirm(`Import ${file.name} as a new project? The current one will be replaced.`)) return;
  try {
    status(await importRvtFile(new Uint8Array(await file.arrayBuffer()), file.name));
  } catch (err) {
    status(`Could not import ${file.name}. ${(err as Error).message}`, true);
  }
});

const ifcImportInput = $<HTMLInputElement>('ifc-import-file');
$('import-ifc').addEventListener('click', () => ifcImportInput.click());
ifcImportInput.addEventListener('change', async () => {
  const file = ifcImportInput.files?.[0];
  ifcImportInput.value = '';
  if (!file) return;
  if (store.project.walls.length && !confirm(`Import ${file.name} as a new project? The current one will be replaced.`)) return;
  try {
    status(`Reading ${file.name}…`);
    status(await importIfcFile(new Uint8Array(await file.arrayBuffer()), file.name));
  } catch (err) {
    status(`Could not import ${file.name}. ${(err as Error).message}`, true);
  }
});

/** Draw the open project with the shapes of the file it was imported from, and keep them for the next visit; null for any other project. */
function showFiled(data: FiledData | null, keep = true): void {
  try {
    view3d.setFiled(data && new Filed(data));
  } catch {
    view3d.setFiled(null); // the project shows without them
  }
  if (keep) void keepFiled(data);
}

/** The shapes of the server's project that is open: kept in this browser only if the project comes to be. */
let borrowedShapes = false;
together.onShapes = async (id) => {
  const found = await get<unknown>(`projects/${id}/shapes`).catch(() => null);
  const data = found ? await unpack(found) : null;
  // Another project may have been opened meanwhile.
  if (together.project?.id !== id) return;
  showFiled(data, false);
  borrowedShapes = true;
};
together.onAgent = agentAtWork;
together.onAgentGone = agentGone;

/** Say so when the server has a newer editor than the one on screen: new tools and pieces are there only after a reload. */
const ownScript = document.querySelector<HTMLScriptElement>('script[type="module"][src]')?.getAttribute('src') ?? '';
async function lookForUpdate(): Promise<void> {
  const bar = document.getElementById('updated');
  if (!ownScript || !bar?.hidden) return;
  try {
    const page = await (await fetch(location.pathname, { cache: 'no-store' })).text();
    const now = /<script type="module"[^>]* src="([^"]+)"/.exec(page)?.[1];
    if (now && now !== ownScript) bar.hidden = false;
  } catch {
    // The server is away for a moment. The next look will tell.
  }
}
if (/assets\//.test(ownScript)) {
  // The server was restarted, most likely with something new; or the page has stood open for long.
  together.onBack = () => void lookForUpdate();
  document.addEventListener('visibilitychange', () => document.visibilityState === 'visible' && void lookForUpdate());
  window.setInterval(() => void lookForUpdate(), 5 * 60_000);
}
$('reload-now').addEventListener('click', () => location.reload());
$('reload-later').addEventListener('click', () => $('updated').remove());
plan.onRest = () => together.catchUp();
together.onSaving = () => {
  const el = $('save-state');
  el.hidden = together.saving === null;
  el.dataset.state = together.saving ?? '';
  el.textContent = together.saving === 'saving' ? 'Saving…' : together.saving === 'away' ? 'Not saved yet: no connection' : 'All changes saved';
};
together.onOpened = () => {
  view3d.setFloor(null);
  renderFloorList();
};
store.onKept = () => {
  if (!borrowedShapes) return;
  borrowedShapes = false;
  void keepFiled(view3d.filedShapes?.data ?? null);
};
/** Put the project on screen on the server, with the exact shapes of the file it came from. Returns its name. */
async function toServer(project: Project): Promise<string> {
  const shapes = view3d.filedShapes && (await pack(view3d.filedShapes.data));
  return addProject(project, together, shapes);
}

/** Read an IFC file as an editable project and open it. Resolves with a line about what was made and what was left out. */
async function importIfcFile(bytes: Uint8Array, fileName: string): Promise<string> {
  const [result, parts] = [await importIfc(bytes, fileName.replace(/\.ifc$/i, '')), await readParts(bytes)];
  const made = result.made;
  if (!made.walls && !made.slabs && !made.columns && !made.roofs) throw new Error('It holds no walls, floors or columns to make elements from. Link it as a reference instead.');
  store.load(parseProject(result.project));
  showFiled(parts && { ...parts, project: JSON.stringify(store.project), sources: result.sources });
  plan.fit();
  view3d.fit();
  const count = (n: number, one: string, many = `${one}s`) => (n ? `${n} ${n === 1 ? one : many}` : '');
  const got = [count(made.walls, 'wall'), count(made.slabs, 'floor slab'), count(made.roofs, 'roof'), count(made.doors, 'door'), count(made.windows, 'window'), count(made.columns, 'column'), count(made.stairs, 'stair'), count(made.ramps, 'ramp'), count(made.railings, 'railing'), count(made.footings, 'footing'), count(made.beams, 'beam')].filter(Boolean).join(', ');
  const left = Object.entries(result.left);
  const missed = left.reduce((sum, [, n]) => sum + n, 0);
  const kinds = left.slice(0, 4).map(([kind, n]) => `${n} ${kind.replace(/^IFC/, '').toLowerCase()}`).join(', ');
  return `${fileName} imported as editable elements on ${count(made.levels, 'level')}: ${got}.${missed ? ` ${missed} other element${missed === 1 ? ' was' : 's were'} left out (${kinds}${left.length > 4 ? ', …' : ''}): link the file as well to see them.` : ''}`;
}

/** Read an IFC file and show it as the reference model. Resolves with a line about it. */
async function openIfc(bytes: Uint8Array, fileName: string): Promise<string> {
  const { root, elements, levels } = await readIfc(bytes);
  if (!root.children.length) throw new Error('It opened, but it holds no geometry to show.');
  plan.setUnderlay(view3d.setReferenceObject(root, levels));
  $<HTMLButtonElement>('clear-rvt').disabled = false;
  renderFloorList();
  return `${fileName} is shown as a reference: ${elements} elements with geometry. It is not editable and is not saved with the project.`;
}

const rvtInput = $<HTMLInputElement>('rvt-file');
$('open-rvt').addEventListener('click', () => rvtInput.click());
rvtInput.addEventListener('change', async () => {
  const file = rvtInput.files?.[0];
  rvtInput.value = '';
  if (!file) return;
  try {
    status(await openRvt(new Uint8Array(await file.arrayBuffer()), file.name));
  } catch (err) {
    status(`Could not open ${file.name}. ${(err as Error).message}`, true);
  }
});

$('clear-rvt').addEventListener('click', () => {
  plan.setImage(null);
  view3d.clearReference();
  plan.setUnderlay(null);
  $<HTMLButtonElement>('clear-rvt').disabled = true;
  status('Reference model removed.');
});

const fileInput = $<HTMLInputElement>('file');
$('open').addEventListener('click', () => (server()?.me ? openProjects(store, together, status, emptyProject, toServer) : fileInput.click()));
$('open-file').addEventListener('click', () => fileInput.click());
fileInput.addEventListener('change', async () => {
  const file = fileInput.files?.[0];
  fileInput.value = '';
  if (!file) return;
  try {
    const raw = JSON.parse(await file.text()) as Record<string, unknown>;
    // A scan kept in the file is taken out before the project is read, and shown again as the reference.
    const scan = scanFromFile(raw.scan);
    delete raw.scan;
    const filed = await unpack(raw.filed);
    delete raw.filed;
    const project = parseProject(raw);
    showFiled(null);
    store.load(project);
    if (filed) showFiled(filed);
    if (scan) {
      plan.setUnderlay(view3d.setReferenceCloud(scan));
      $<HTMLButtonElement>('clear-rvt').disabled = false;
    }
    view3d.fit();
    status(scan ? `Opened ${file.name}, with the ${(scan.length / 6).toLocaleString()} points of its scan.` : `Opened ${file.name}.`);
  } catch (err) {
    const reason = err instanceof SyntaxError ? 'It is not valid JSON.' : (err as Error).message;
    status(`Could not open ${file.name}. ${reason}`, true);
  }
});

// ---- keyboard -----------------------------------------------------------

const SHORTCUTS: Record<string, Tool> = {
  v: 'select', w: 'wall', d: 'door', n: 'window', f: 'floor', r: 'roof', c: 'column', s: 'stair', g: 'grid',
};
// The keys someone chose for themselves replace the standard ones.
try {
  const own = JSON.parse(localStorage.getItem('web-bim-editor.shortcuts') ?? 'null');
  if (own && typeof own === 'object') {
    for (const key of Object.keys(SHORTCUTS)) delete SHORTCUTS[key];
    Object.assign(SHORTCUTS, own);
  }
} catch {
  // The standard keys it is.
}
$('open-shortcuts').addEventListener('click', () => {
  // Every tool with a button, by the name on its button.
  const tools = new Map<string, string>();
  for (const b of toolButtons) if (!tools.has(b.dataset.tool!)) tools.set(b.dataset.tool!, b.querySelector('span')?.textContent ?? b.dataset.tool!);
  openShortcuts(SHORTCUTS, [...tools], () => {
    try {
      localStorage.setItem('web-bim-editor.shortcuts', JSON.stringify(SHORTCUTS));
    } catch {
      // They still hold for this session.
    }
  });
});
$('filter-selection').addEventListener('click', () => openSelectionFilter(store, status));
$('open-warnings').addEventListener('click', () => openWarnings(store, status));

const standardsInput = $<HTMLInputElement>('standards-file');
$('transfer-standards').addEventListener('click', () => standardsInput.click());
standardsInput.addEventListener('change', async () => {
  const file = standardsInput.files?.[0];
  standardsInput.value = '';
  if (!file) return;
  let other: Project;
  try {
    other = parseProject(JSON.parse(await file.text()));
  } catch (err) {
    return status(`Could not read ${file.name} as a project. ${(err as Error).message}`, true);
  }
  // Whatever this project does not have yet, by id: materials first, since types and families use them.
  const p = store.project;
  const brought: string[] = [];
  const bring = (what: string, list: { id: string }[], have: { id: string }[], put: (item: never) => void) => {
    let count = 0;
    for (const item of list) {
      if (have.some((x) => x.id === item.id)) continue;
      try {
        put(item as never);
        count++;
      } catch {
        // One that does not fit this project is left behind.
      }
    }
    if (count) brought.push(`${count} ${what}`);
  };
  bring('materials', other.materials, p.materials, (m) => store.putMaterial(m));
  bring('wall and floor types', other.types, p.types, (t) => store.putType(t));
  bring('door and window types', other.openingTypes, p.openingTypes, (t) => store.putOpeningType(t));
  bring('families', other.families ?? [], p.families ?? [], (f) => store.putFamily(f));
  status(brought.length ? `Brought in from ${file.name}: ${brought.join(', ')}.` : `${file.name} has no materials, types or families that this project lacks.`);
});

window.addEventListener('keydown', (e) => {
  if (e.target instanceof HTMLInputElement) return;
  if (plan.key(e)) return e.preventDefault();
  const mod = e.metaKey || e.ctrlKey;
  const key = e.key.toLowerCase();
  if (mod && key === 'z') {
    e.preventDefault();
    if (e.shiftKey) store.redo();
    else undo();
  } else if (mod && key === 'y') {
    e.preventDefault();
    store.redo();
  } else if (mod && key === 'd') {
    e.preventDefault();
    store.duplicateSelection();
  } else if (mod && (key === 'c' || key === 'x')) {
    const count = key === 'c' ? store.copySelection() : store.cutSelection();
    if (count) status(`${key === 'c' ? 'Copied' : 'Cut'} ${count} element${count === 1 ? '' : 's'}. Paste with Ctrl/Cmd+V, on this level or another.`);
    else status('Select something to copy first. Doors, windows and tags are copied with their wall or element.', true);
  } else if (mod && key === 'v') {
    const count = store.paste();
    if (count) status(`Pasted ${count} element${count === 1 ? '' : 's'} on ${store.activeLevel.name}.`);
    else status('The clipboard is empty.', true);
  } else if (e.key === 'Delete' || e.key === 'Backspace') {
    store.deleteSelection();
  } else if (e.key === 'Escape') plan.setTool('select');
  else if (!mod && SHORTCUTS[key]) plan.setTool(SHORTCUTS[key]);
});

// ---- panels -------------------------------------------------------------

/** A labelled number field in a unit of its own, such as degrees. */
function numField(label: string, value: number, min: number, max: number, apply: (value: number) => void): HTMLElement {
  const row = document.createElement('label');
  row.className = 'field';
  const input = document.createElement('input');
  input.type = 'number';
  input.value = String(value);
  input.addEventListener('change', () => {
    const next = Number(input.value);
    if (input.value === '' || !Number.isFinite(next) || next < min || next > max) {
      input.value = String(value);
      return status(`${label} must be between ${min} and ${max}.`, true);
    }
    apply(next);
  });
  row.append(label, input);
  return row;
}

/** A labelled number field in millimetres over a value kept in metres. */
function mmField(label: string, metres: number, min: number, apply: (metres: number) => void): HTMLElement {
  const row = document.createElement('label');
  row.className = 'field';
  const input = document.createElement('input');
  if (currentUnit() === 'ftin') {
    // Feet and inches are typed as text: 5' 6 1/2", 5-6, 66" or 5.5.
    input.value = feetInches(metres);
    input.title = `Feet and inches, such as 5' 6 1/2", 5-6 or 66"`;
    input.addEventListener('change', () => {
      const value = parseFeetInches(input.value);
      if (value === null || value < min / 1000 - 1e-9) {
        input.value = feetInches(metres);
        return status(value === null ? `${label}: type feet and inches, such as 5' 6", 5-6 or 66".` : `${label} must be at least ${feetInches(min / 1000)}.`, true);
      }
      // Leaving a field as it was shown must not nudge the model by the rounding of the display.
      if (feetInches(value) === feetInches(metres)) return void (input.value = feetInches(metres));
      apply(value);
    });
    row.append(label, input);
    return row;
  }
  input.type = 'number';
  // Typed and shown in the unit chosen in the status bar; `min` is in millimetres.
  input.step = unitStep();
  input.value = String(toUnit(metres));
  input.title = `In ${currentUnit()}`;
  input.addEventListener('change', () => {
    const value = Number(input.value);
    if (input.value === '' || !Number.isFinite(value) || fromUnit(value) < min / 1000 - 1e-9) {
      input.value = String(toUnit(metres));
      return status(`${label} must be at least ${toUnit(min / 1000)} ${currentUnit()}.`, true);
    }
    // Leaving a field as it was shown must not nudge the model by the rounding of the display.
    if (value === toUnit(metres)) return;
    apply(fromUnit(value));
  });
  row.append(label, input);
  return row;
}

function listButton(label: string, detail: string, pressed: boolean, onClick: () => void): HTMLButtonElement {
  const b = document.createElement('button');
  b.setAttribute('aria-pressed', String(pressed));
  const small = document.createElement('small');
  small.textContent = detail;
  b.append(label, small);
  b.addEventListener('click', onClick);
  return b;
}

function branch(text: string, sub = false): HTMLElement {
  const el = document.createElement('div');
  el.className = sub ? 'branch sub' : 'branch';
  el.textContent = text;
  return el;
}

/** A box for each trade the project has anything of, to show it or leave it out of the plan and 3D. */
function tradeRows(query: string, rows: HTMLElement[]): void {
  const all = tradesOf(store.project);
  const size = (id: Trade) => all[id].runs.length + all[id].items.length;
  if (!TRADES.some(([id]) => size(id))) return;
  const row = (id: string, name: string, title: string, on: boolean, detail: string, set: (on: boolean) => string) => {
    const label = document.createElement('label');
    label.className = 'trade';
    label.title = title;
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.id = `trade-${id}`;
    box.checked = on;
    box.disabled = !detail;
    box.addEventListener('change', () => {
      const said = set(box.checked);
      view.applyTrades(store.project);
      // What is left out cannot stay selected.
      if (store.selection && view.isHidden(store.selection.id)) store.select(null);
      view.changed();
      renderBrowser();
      document.getElementById(box.id)?.focus();
      status(said);
    });
    const small = document.createElement('small');
    small.textContent = detail || 'none';
    label.append(box, name, small);
    return label;
  };
  const found = TRADES.filter(([, name]) => !query || `${name} services`.toLowerCase().includes(query)).map(([id, name, parts]) =>
    row(id, name, `${name}: ${parts}. Here: ${all[id].runs.length} lines, ${all[id].items.length} fixtures and equipment.`, !view.tradesHidden.has(id), size(id) ? String(size(id)) : '', (on) => {
      if (on) view.tradesHidden.delete(id);
      else view.tradesHidden.add(id);
      return `${name} ${on ? 'is shown' : `${view.linesOnly ? 'lines are' : 'is'} hidden in the plan and in 3D. It is still in the project and in what you export`}.`;
    }),
  );
  if (!found.length) return;
  rows.push(branch('Show services', true), ...found);
  if (!query && view.tradesHidden.size)
    rows.push(
      row('lines', 'Keep fixtures and equipment', 'Leave out only the lines: lights, sockets, toilets, tanks and air conditioners stay', view.linesOnly, ' ', (on) => {
        view.linesOnly = on;
        return on ? 'Only the lines are hidden: fixtures and equipment stay.' : 'Fixtures and equipment are hidden with their lines.';
      }),
    );
}

function renderBrowser(): void {
  const { project, selection } = store;
  const query = $<HTMLInputElement>('browser-search').value.trim().toLowerCase();
  const shown = shownViews();
  const rows: HTMLElement[] = [];
  /** Add a group's rows that match the search, under its headings. */
  const group = (headings: HTMLElement[], items: [label: string, detail: string, pressed: boolean, go: () => void][]) => {
    const matching = items.filter(([label]) => !query || label.toLowerCase().includes(query));
    if (!matching.length && (query || !headings.length)) return;
    rows.push(...headings, ...matching.map((item) => listButton(...item)));
  };

  const levels = [...project.levels].sort((a, b) => b.elevation - a.elevation);
  group(
    [branch('Views (all)'), branch('Floor Plans', true)],
    levels.map((l) => [
      l.name,
      `${l.elevation >= 0 ? '+' : ''}${lengthText(l.elevation)}`,
      shown.plan && l.id === store.activeLevelId,
      () => openView(planView(l.id)),
    ]),
  );
  tradeRows(query, rows);
  // Plan views kept under a name: a click shows one, a Shift-click removes it.
  if (project.planViews?.length) {
    group(
      [],
      project.planViews.map((v) => [
        v.name,
        PLAN_TYPES.find(([id]) => id === v.kind)?.[1] ?? '',
        shown.plan && v.id === currentPlanView && v.levelId === store.activeLevelId,
        () => {
          if (shiftHeld) {
            store.putPlanViews((store.project.planViews ?? []).filter((x) => x.id !== v.id));
            status(`"${v.name}" removed.`);
          } else showPlanView(v.id);
        },
      ]),
    );
  }
  group([branch('3D Views', true)], [['{3D}', '', shown.view3d, () => openView('3d')]]);
  group(
    [branch('Schedules/Quantities', true)],
    [['Element schedules', '', activeView === 'schedule', () => openView('schedule')]],
  );
  group(
    [branch('Sheets', true)],
    project.sheets.length
      ? project.sheets.map((s) => [`${s.number} - ${s.name}`, s.size, activeView === 'sheet' && s.id === currentSheetId, () => showSheet(s.id)])
      : [['Make the sheets', '', false, () => openView('sheet')]],
  );

  const walls = project.walls.filter((w) => w.levelId === store.activeLevelId);
  const wallIds = new Set(walls.map((w) => w.id));
  const openings = project.openings.filter((o) => wallIds.has(o.wallId));
  const slabs = project.slabs.filter((s) => s.levelId === store.activeLevelId);
  rows.push(branch(`Model: ${store.activeLevel.name}`));
  const before = rows.length;
  group(
    [branch('Walls', true)],
    walls.map((w, i) => [`Wall ${i + 1}`, `${lengthText(wallLength(w))}`, selection?.id === w.id, () => store.select({ kind: 'wall', id: w.id })]),
  );
  for (const kind of ['door', 'window'] as const) {
    group(
      [branch(kind === 'door' ? 'Doors' : 'Windows', true)],
      openings
        .filter((o) => o.kind === kind)
        .map((o, i) => [
          `${kind === 'door' ? 'Door' : 'Window'} ${i + 1}`,
          `${lengthText(o.width)} × ${lengthText(o.height)}`,
          selection?.id === o.id,
          () => store.select({ kind: 'opening', id: o.id }),
        ]),
    );
  }
  const onLevel = <T extends { levelId: string }>(all: T[]) => all.filter((x) => x.levelId === store.activeLevelId);
  group(
    [branch('Columns', true)],
    onLevel(project.columns).map((c, i) => [`Column ${i + 1}`, `${lengthText(c.width)} × ${lengthText(c.depth)}`, selection?.id === c.id, () => store.select({ kind: 'column', id: c.id })]),
  );
  group(
    [branch('Stairs', true)],
    onLevel(project.stairs).map((t, i) => [`Stair ${i + 1}`, `${lengthText(Math.hypot(t.bx - t.ax, t.by - t.ay))}`, selection?.id === t.id, () => store.select({ kind: 'stair', id: t.id })]),
  );
  group(
    [branch('Rooms', true)],
    onLevel(project.rooms).map((r) => [r.name, `${polygonArea(r.points).toFixed(1)} m²`, selection?.id === r.id, () => store.select({ kind: 'room', id: r.id })]),
  );
  group(
    [branch('Grids', true)],
    project.grids.map((g) => [`Grid ${g.label}`, '', selection?.id === g.id, () => store.select({ kind: 'grid', id: g.id })]),
  );
  group(
    [branch('Structure and services', true)],
    onLevel(project.members).map((m) => [store.label({ kind: 'member', id: m.id }) ?? m.role, `${lengthText(Math.hypot(m.bx - m.ax, m.by - m.ay))}`, selection?.id === m.id, () => store.select({ kind: 'member', id: m.id })]),
  );
  group(
    [branch('Footings', true)],
    onLevel(project.footings).map((t, i) => [`Footing ${i + 1}`, `${lengthText(t.width)} × ${lengthText(t.depth)}`, selection?.id === t.id, () => store.select({ kind: 'footing', id: t.id })]),
  );
  const DETAIL_NAMES = { subregion: 'Subregion', symbol: 'Symbol', insulation: 'Insulation', north: 'North arrow', model: 'Model line', refplane: 'Reference plane', separator: 'Room separator', line: 'Detail line', region: 'Filled region', mask: 'Masking region', cloud: 'Revision cloud', property: 'Property line', callout: 'Callout' };
  group(
    [branch('Toposurfaces', true)],
    onLevel(project.topos).map((x, i) => [`Toposurface ${i + 1}`, `${x.points.length} points`, selection?.id === x.id, () => store.select({ kind: 'topo', id: x.id })]),
  );
  group(
    [branch('Drafting', true)],
    onLevel(project.details).map((x, i) => [`${DETAIL_NAMES[x.shape]} ${i + 1}`, '', selection?.id === x.id, () => store.select({ kind: 'detail', id: x.id })]),
  );
  group(
    [branch('Shaft openings', true)],
    onLevel(project.shafts).map((x, i) => [`Shaft ${i + 1}`, `${polygonArea(x.points).toFixed(2)} m²`, selection?.id === x.id, () => store.select({ kind: 'shaft', id: x.id })]),
  );
  group(
    [branch('Extrusions', true)],
    onLevel(project.extrusions).map((x, i) => [`Extrusion ${i + 1}${x.void ? ' (void)' : ''}`, `${lengthText(Math.abs(x.end - x.start))}`, selection?.id === x.id, () => store.select({ kind: 'extrusion', id: x.id })]),
  );
  group(
    [branch('Sections', true)],
    project.sections.map((x) => [x.name, '', selection?.id === x.id, () => store.select({ kind: 'section', id: x.id })]),
  );
  const names = new Map(allFamilies(project).map((f) => [f.id, f.name]));
  group(
    [branch('Components', true)],
    onLevel(project.components).map((c) => [names.get(c.family) ?? c.family, store.label({ kind: 'component', id: c.id }) ?? '', selection?.id === c.id, () => store.select({ kind: 'component', id: c.id })]),
  );
  group(
    [branch('Railings', true)],
    onLevel(project.railings).map((r, i) => [`Railing ${i + 1}`, `${lengthText(Math.hypot(r.bx - r.ax, r.by - r.ay))}`, selection?.id === r.id, () => store.select({ kind: 'railing', id: r.id })]),
  );
  group(
    [branch('Ramps', true)],
    onLevel(project.ramps).map((r, i) => [`Ramp ${i + 1}`, `${lengthText(Math.hypot(r.bx - r.ax, r.by - r.ay))}`, selection?.id === r.id, () => store.select({ kind: 'ramp', id: r.id })]),
  );
  group(
    [branch('Dimensions', true)],
    onLevel(project.dimensions).map((d, i) => [`Dimension ${i + 1}`, `${lengthText(Math.hypot(d.bx - d.ax, d.by - d.ay))}`, selection?.id === d.id, () => store.select({ kind: 'dimension', id: d.id })]),
  );
  group(
    [branch('Text', true)],
    onLevel(project.texts).map((t) => [t.text, '', selection?.id === t.id, () => store.select({ kind: 'text', id: t.id })]),
  );
  group(
    [branch('Tags', true)],
    onLevel(project.tags).map((t) => [`Tag: ${store.label(t.target) ?? 'missing'}`, '', selection?.id === t.id, () => store.select({ kind: 'tag', id: t.id })]),
  );
  const SLAB_NAMES = { floor: ['Floors', 'Floor'], roof: ['Roofs', 'Roof'], ceiling: ['Ceilings', 'Ceiling'], pad: ['Building pads', 'Pad'] };
  for (const kind of ['floor', 'roof', 'ceiling', 'pad'] as const) {
    group(
      [branch(SLAB_NAMES[kind][0], true)],
      slabs
        .filter((s) => s.kind === kind)
        .map((s, i) => [
          `${SLAB_NAMES[kind][1]} ${i + 1}`,
          `${polygonArea(s.points).toFixed(1)} m²`,
          selection?.id === s.id,
          () => store.select({ kind: 'slab', id: s.id }),
        ]),
    );
  }
  // Headings of empty categories are left out; say so when nothing is under the level at all.
  const kept = rows.splice(before).filter((el, i, all) => el.tagName === 'BUTTON' || all[i + 1]?.tagName === 'BUTTON');
  rows.push(...kept);
  if (!kept.length) {
    const empty = document.createElement('div');
    empty.className = 'empty';
    empty.textContent = query ? 'No matches.' : 'Nothing on this level yet.';
    rows.push(empty);
  }
  $('browser').replaceChildren(...rows);
  $('browser-title').textContent = `Project Browser - ${project.name}`;
  $('plan-title').textContent = `Floor Plan: ${store.activeLevel.name}`;

}
$('browser-search').addEventListener('input', () => renderBrowser());


function deleteButton(label: string): HTMLButtonElement {
  const b = document.createElement('button');
  b.className = 'danger';
  b.textContent = label;
  b.addEventListener('click', () => store.deleteSelection());
  return b;
}

function note(text: string): HTMLElement {
  const p = document.createElement('p');
  p.className = 'note';
  p.textContent = text;
  return p;
}

/** The rows that edit a wall's top edge: a point for each change of height along it. */
function profileRows(wall: Wall, edit: (change: (w: Wall) => void) => void): HTMLElement[] {
  const length = wallLength(wall);
  const button = (label: string, title: string, onClick: () => void) => {
    const b = linkButton(label, onClick);
    b.title = title;
    return b;
  };
  if (!wall.profile) {
    return [
      button('Edit profile…', 'Shape the top edge of the wall: a gable, a step or a slope', () =>
        // Start from a level top with a point in the middle to pull up or down.
        edit((w) => (w.profile = [{ x: 0, y: w.height }, { x: length / 2, y: w.height }, { x: length, y: w.height }])),
      ),
    ];
  }
  const rows: HTMLElement[] = [];
  wall.profile.forEach((q, i) => {
    rows.push(
      mmField(`Profile ${i + 1}: along`, q.x, 0, (v) => edit((w) => (w.profile![i].x = Math.min(v, length)))),
      mmField(`Profile ${i + 1}: height`, q.y, 0, (v) => edit((w) => (w.profile![i].y = v))),
    );
  });
  rows.push(
    button('Add profile point', 'Another point on the top edge, half way along the longest gap', () =>
      edit((w) => {
        const pts = [...w.profile!].sort((a, b) => a.x - b.x);
        let at = 0;
        for (let i = 1; i < pts.length; i++) if (pts[i].x - pts[i - 1].x > pts[at + 1].x - pts[at].x) at = i - 1;
        pts.splice(at + 1, 0, { x: (pts[at].x + pts[at + 1].x) / 2, y: (pts[at].y + pts[at + 1].y) / 2 });
        w.profile = pts;
      }),
    ),
    button('Reset profile', 'Back to a level top', () => edit((w) => delete w.profile)),
    note('The top edge runs straight between these points. A curved wall keeps a level top.'),
  );
  return rows;
}

function wallProps(wall: Wall): HTMLElement[] {
  const id = wall.id;
  // The core keeps the wall's doors and windows inside it after any change.
  const edit = (change: (w: Wall) => void) => store.change({ kind: 'wall', id }, change);
  const p = store.project;
  if (wall.curtain) {
    const grid = wall.curtain;
    const set = (key: 'u' | 'v' | 'mullion') => (v: number) => edit((w) => (w.curtain = { ...grid, [key]: v }));
    return [
      selectField('Panels', [['glass', 'Glass'], ['solid', 'Solid, in the wall\'s material']], grid.solid ? 'solid' : 'glass', (v) => edit((w) => (w.curtain = { u: grid.u, v: grid.v, mullion: grid.mullion, ...(v === 'solid' ? { solid: true } : {}) }))),
      mmField('Vertical grid spacing', grid.u, 200, set('u')),
      mmField('Horizontal grid spacing', grid.v, 200, set('v')),
      mmField('Mullion width', grid.mullion, 10, set('mullion')),
      textField('Own grid lines (mm from the start, with commas)', ((p.data?.[id] as { gridLines?: number[] } | undefined)?.gridLines ?? []).map((x) => Math.round(x * 1000)).join(', '), (v) => {
        const lines = v.split(/[,;\s]+/).map((n) => Number(n) / 1000).filter((n) => Number.isFinite(n) && n > 0);
        store.setData('gridLines', lines.length ? lines : null);
      }),
      mmField('Mullion depth', wall.thickness, 20, (v) => edit((w) => (w.thickness = v))),
      mmField('Length', wallLength(wall), 10, (v) =>
        edit((w) => {
          const k = v / wallLength(w);
          w.bx = w.ax + (w.bx - w.ax) * k;
          w.by = w.ay + (w.by - w.ay) * k;
        }),
      ),
      mmField('Height', wall.height, 100, (v) => edit((w) => (w.height = v))),
      note('A curtain wall: glass in a grid of mullions, spaced evenly at about these distances. Doors and windows placed in it stand in the grid, framed by mullions.'),
      deleteButton('Delete curtain wall'),
    ];
  }
  const type = wallType(p, wall);
  const flip = document.createElement('button');
  flip.textContent = 'Flip';
  flip.title = 'Turn the wall end for end, swapping its exterior and interior sides';
  flip.addEventListener('click', () => store.flipWall(id));
  const remove = deleteButton('Delete wall');
  const buttons = document.createElement('div');
  buttons.className = 'propbuttons';
  buttons.append(flip, remove);
  return [
    selectField('Type', p.types.filter((t) => t.kind === 'wall').map((t) => [t.id, t.name]), type.id, (v) =>
      edit((w) => {
        // A type brings its own thickness.
        w.type = v;
        w.thickness = typeThickness(assemblyType(store.project, 'wall', v));
      }),
    ),
    linkButton(`Edit type… (${type.layers.length} layer${type.layers.length === 1 ? '' : 's'}, ${type.function.toLowerCase()})`, () => openAssemblyEditor(store, status, type.id)),
    selectField('Location line', LOCATION_LINES.map((name, i) => [String(i), name]), String(wall.location ?? 0), (v) =>
      edit((w) => (w.location = Number(v) as 0 | 1 | 2 | 3 | 4 | 5)),
    ),
    mmField('Length', wallLength(wall), 10, (v) =>
      edit((w) => {
        const k = v / wallLength(w);
        w.bx = w.ax + (w.bx - w.ax) * k;
        w.by = w.ay + (w.by - w.ay) * k;
      }),
    ),
    mmField('Base offset', wall.baseOffset ?? 0, -20000, (v) => edit((w) => (w.baseOffset = v))),
    selectField(
      'Top constraint',
      [['', 'Unconnected'], ...p.levels.filter((l) => l.id !== wall.levelId).map((l) => [l.id, `Up to level: ${l.name}`] as [string, string])],
      wall.topLevel ?? '',
      (v) =>
        edit((w) => {
          // Tied to a level, the core keeps the wall's height up to it.
          if (v) w.topLevel = v;
          else delete w.topLevel;
        }),
    ),
    wall.topLevel
      ? mmField('Top offset', wall.topOffset ?? 0, -20000, (v) => edit((w) => (w.topOffset = v)))
      : mmField('Unconnected height', wall.height, 100, (v) => edit((w) => (w.height = v))),
    selectField('Wall joins', [['', 'Both ends join'], ['a', 'Start does not join'], ['b', 'End does not join'], ['both', 'Neither end joins']], wall.unjoined ?? '', (v) =>
      edit((w) => {
        if (v) w.unjoined = v as Wall['unjoined'];
        else delete w.unjoined;
      }),
    ),
    mmField('Curve: bulge at the middle', wall.bulge ?? 0, -500000, (v) =>
      edit((w) => {
        if (Math.abs(v) >= 0.001) w.bulge = v;
        else delete w.bulge;
      }),
    ),
    mmField('Thickness at the top (taper)', wall.taper ?? wall.thickness, 20, (v) =>
      edit((w) => {
        if (Math.abs(v - w.thickness) >= 0.001) w.taper = v;
        else delete w.taper;
      }),
    ),
    ...profileRows(wall, edit),
    checkField('Attach top to roof or floor above', wall.attach ?? false, (v) =>
      edit((w) => {
        if (v) w.attach = true;
        else delete w.attach;
      }),
    ),
    numField('Slant from vertical (°)', wall.slant ?? 0, -80, 80, (v) =>
      edit((w) => {
        if (v) w.slant = v;
        else delete w.slant;
      }),
    ),
    selectField('Structural usage', STRUCTURAL_USAGES.map((u) => [u, u]), wall.structural ?? STRUCTURAL_USAGES[0], (v) => edit((w) => (w.structural = v))),
    materialRow({ kind: 'wall', id }, wall.materialId, 'By type'),
    note(`${lengthWithUnit(wall.thickness)} thick, from its type. The exterior is on the left of the direction it was drawn; Flip swaps the sides.`),
    buttons,
  ];
}

function openingProps(opening: Opening): HTMLElement[] {
  const id = opening.id;
  // The core keeps it inside its wall.
  const edit = (change: (o: Opening) => void) => store.change({ kind: 'opening', id }, change);
  const types = store.project.openingTypes.filter((t) => t.kind === opening.kind);
  const rows: HTMLElement[] = [
    selectField('Type', types.map((t) => [t.id, t.name]), opening.type ?? types[0].id, (v) =>
      edit((o) => {
        // A type brings its own size and sill.
        const t = types.find((x) => x.id === v)!;
        Object.assign(o, { type: v, width: t.width, height: t.height, sill: t.sill });
      }),
    ),
    mmField('Width', opening.width, 100, (v) => edit((o) => (o.width = v))),
    mmField('Height', opening.height, 100, (v) => edit((o) => (o.height = v))),
    mmField('Sill height', opening.sill, 0, (v) => edit((o) => (o.sill = v))),
    mmField('From wall start', opening.offset, 0, (v) => edit((o) => (o.offset = v))),
  ];
  const buttons = document.createElement('div');
  buttons.className = 'propbuttons';
  if (opening.kind === 'door') {
    rows.push(
      selectField('Hinge side', [['left', 'Left'], ['right', 'Right']], opening.hinge ?? 'left', (v) =>
        edit((o) => (o.hinge = v as 'left' | 'right')),
      ),
    );
    const flip = document.createElement('button');
    flip.textContent = 'Flip swing';
    flip.title = 'Open to the other side of the wall';
    flip.addEventListener('click', () => edit((o) => (o.flipped = !o.flipped)));
    buttons.append(flip);
  }
  buttons.append(deleteButton(`Delete ${opening.kind}`));
  rows.push(buttons);
  return rows;
}

function textField(label: string, value: string, apply: (value: string) => void): HTMLElement {
  const row = document.createElement('label');
  row.className = 'field';
  const input = document.createElement('input');
  input.value = value;
  input.addEventListener('change', () => {
    const next = input.value.trim();
    if (!next) {
      input.value = value;
      return status(`${label} cannot be empty.`, true);
    }
    apply(next);
  });
  row.append(label, input);
  return row;
}

/** An editor for one element: each change it is given becomes one undoable step. */
function editor<K extends SelectionKind>(kind: K, id: string) {
  type Item = NonNullable<ReturnType<typeof store.selected<K>>>;
  return (change: (item: Item) => void) => store.change({ kind, id }, change);
}

function slabProps(slab: Slab): HTMLElement[] {
  const edit = editor('slab', slab.id);
  const rows: HTMLElement[] = [];
  if (slab.kind === 'floor') {
    const floorTypes = store.project.types.filter((t) => t.kind === 'floor');
    rows.push(
      selectField('Type', [['', '<None>'], ...floorTypes.map((t) => [t.id, t.name] as [string, string])], slab.type ?? '', (v) =>
        edit((s) => {
          // A type brings its own thickness; without one the thickness is free.
          if (v) Object.assign(s, { type: v, thickness: typeThickness(assemblyType(store.project, 'floor', v)) });
          else delete s.type;
        }),
      ),
    );
    if (slab.type) rows.push(linkButton('Edit type…', () => openAssemblyEditor(store, status, slab.type)));
  }
  if (slab.type) rows.push(note(`${lengthWithUnit(slab.thickness)} thick, from its type.`));
  else rows.push(mmField('Thickness', slab.thickness, 10, (v) => edit((s) => (s.thickness = v))));
  if (slab.kind === 'roof') {
    rows.push(numField('Pitch (degrees)', slab.pitch, 0, 70, (v) => edit((s) => (s.pitch = v))));
    rows.push(mmField('Overhang', slab.overhang ?? 0, 0, (v) => edit((s) => (s.overhang = v))));
    if (slab.shape === 'profile' && slab.profile) {
      slab.profile.forEach((q, i) => {
        rows.push(
          numField(`Section ${i + 1}: across (%)`, Math.round(q.x * 100), 0, 100, (v) => edit((s) => (s.profile![i].x = v / 100))),
          mmField(`Section ${i + 1}: height`, q.y, -50000, (v) => edit((s) => (s.profile![i].y = v))),
        );
      });
      rows.push(linkButton('Add section point', () => edit((s) => s.profile!.push({ x: 1, y: 0 }))));
      if (slab.profile.length > 2) rows.push(linkButton('Remove last section point', () => edit((s) => s.profile!.pop())));
    }
    rows.push(
      checkField('Fascia along the eaves', slab.fascia ?? false, (v) => edit((s) => (v ? (s.fascia = true) : delete s.fascia))),
      checkField('Gutter', slab.gutter ?? false, (v) => edit((s) => (v ? (s.gutter = true) : delete s.gutter))),
      checkField('Soffit under the overhang', slab.soffit ?? false, (v) => edit((s) => (v ? (s.soffit = true) : delete s.soffit))),
    );
    if (slab.pitch > 0 && !['shed', 'butterfly', 'barrel', 'profile'].includes(slab.shape ?? '')) {
      // Gable ends, edge by edge: the slopes beside a gable run out to it; every other edge has its own slope.
      const gables = new Set(slab.gables ?? []);
      rows.push(
        note('Gable ends: tick the edges that stand upright. Edge 1 runs from the first point of its outline to the second.'),
        ...slab.points.map((_, i) =>
          checkField(`Edge ${i + 1} is a gable end`, gables.has(i), (v) =>
            edit((s) => {
              const next = new Set(s.gables ?? []);
              if (v) next.add(i);
              else next.delete(i);
              if (next.size && next.size < s.points.length) s.gables = [...next].sort((a, b) => a - b);
              else delete s.gables;
            }),
          ),
        ),
      );
    }
    if (slab.pitch > 0) {
      rows.push(
        selectField(
          'Shape',
          [
            ['hip', 'Hip: every edge slopes'], ['gable', 'Gable: two slopes, upright ends'], ['shed', 'Shed: one slope (extruded)'],
            ['butterfly', 'Butterfly: a valley (extruded)'], ['barrel', 'Barrel vault (extruded)'], ['profile', 'Your own section (extruded)'],
          ],
          slab.shape ?? 'hip',
          (v) =>
            edit((s) => {
              if (v === 'hip') delete s.shape;
              else s.shape = v as Slab['shape'];
              // A section to start from: low at one side, a peak a third of the way across.
              if (v === 'profile' && !s.profile) s.profile = [{ x: 0, y: 0 }, { x: 0.33, y: 1.5 }, { x: 1, y: 0.5 }];
            }),
        ),
      );
    }
  }
  if (slab.kind === 'pad') rows.push(mmField('Offset from level', slab.height ?? 0, -50000, (v) => edit((s) => (s.height = v))));
  if (slab.kind === 'ceiling') {
    const height = slab.height ?? store.activeLevel.height - 0.3;
    rows.push(mmField('Height above level', height, 500, (v) => edit((s) => (s.height = v))));
  }
  const where = {
    floor: " Its top is at the level's elevation.",
    roof: " A pitch of 0 is a flat roof; a rectangle gets a ridge (hip or gable) or an extruded section; other shapes a single peak. It sits on top of this level's wall height.",
    ceiling: ' Its underside is at the height above the level.',
    pad: ' Its top is at its offset from the level. It does not cut the toposurface.',
  }[slab.kind];
  rows.push(note(`Area ${polygonArea(slab.points).toFixed(2)} m² in plan.${where}`), deleteButton(`Delete ${slab.kind}`));
  return rows;
}

function columnProps(column: Column): HTMLElement[] {
  const edit = editor('column', column.id);
  return [
    mmField('Width', column.width, 50, (v) => edit((c) => (c.width = v))),
    mmField('Depth', column.depth, 50, (v) => edit((c) => (c.depth = v))),
    mmField('Height', column.height, 100, (v) => edit((c) => (c.height = v))),
    numField('Rotation (°)', column.rotation ?? 0, -360, 360, (v) => edit((c) => (c.rotation = v))),
    checkField('Join into the walls it stands in', !!store.project.data?.[column.id]?.join, (v) => store.setData('join', v ? true : null)),
    deleteButton('Delete column'),
  ];
}

function stairProps(stair: Stair): HTMLElement[] {
  const edit = editor('stair', stair.id);
  const { count, going, riser } = stairSteps(stair, store.activeLevel.height);
  return [
    mmField('Width', stair.width, 300, (v) => edit((t) => (t.width = v))),
    mmField('Run length', going * count, 300, (v) =>
      edit((t) => {
        const k = v / Math.hypot(t.bx - t.ax, t.by - t.ay);
        t.bx = t.ax + (t.bx - t.ax) * k;
        t.by = t.ay + (t.by - t.ay) * k;
      }),
    ),
    selectField('Type', library.stairKinds, stair.kind ?? 'cast', (v) => edit((t) => (t.kind = v))),
    selectField('Shape', [['', 'Straight'], ['landing', 'Straight with a landing'], ['l', 'L: quarter turn round a landing'], ['winder', 'Winder: quarter turn on three treads'], ['u', 'U: half turn'], ['spiral', 'Spiral: once round a post, the line its radius']], stair.shape ?? '', (v) =>
      edit((t) => {
        if (v) t.shape = v as Stair['shape'];
        else delete t.shape;
      }),
    ),
    // Sketched flight by flight: each new flight leaves the end of the last, with a landing at the turn.
    ...(() => {
      const corners = [{ x: stair.ax, y: stair.ay }, { x: stair.bx, y: stair.by }, ...(stair.path ?? [])];
      const [p, q] = [corners[corners.length - 2], corners[corners.length - 1]];
      const d = Math.hypot(q.x - p.x, q.y - p.y) || 1;
      const [ux, uy] = [(q.x - p.x) / d, (q.y - p.y) / d];
      const add = (dx: number, dy: number) => () => edit((t) => (t.path = [...(t.path ?? []), { x: q.x + dx * 2, y: q.y + dy * 2 }]));
      const row = document.createElement('div');
      row.className = 'row';
      row.append(linkButton('Add a flight to the left', add(uy, -ux)), linkButton('to the right', add(-uy, ux)));
      return [
        row,
        ...(stair.path?.length
          ? [
              mmField('Last flight, corner to end', d, 300, (v) => edit((t) => (t.path = [...(t.path ?? []).slice(0, -1), { x: p.x + ux * v, y: p.y + uy * v }]))),
              linkButton('Remove the last flight', () => edit((t) => (t.path!.length > 1 ? (t.path = t.path!.slice(0, -1)) : delete t.path))),
              note(`Sketched in ${corners.length - 1} flights, with a landing at each turn; the Shape above is not used while it has added flights.`),
            ]
          : []),
      ];
    })(),
    ...(stair.shape === 'l' || stair.shape === 'u'
      ? [
          selectField('Turns', [['', 'Right'], ['left', 'Left']], stair.turn ?? '', (v) =>
            edit((t) => {
              if (v) t.turn = 'left';
              else delete t.turn;
            }),
          ),
        ]
      : []),
    selectField('Railings', [['', 'None'], ['left', 'Left side'], ['right', 'Right side'], ['both', 'Both sides']], stair.railings ?? '', (v) =>
      edit((t) => {
        if (v) t.railings = v as Stair['railings'];
        else delete t.railings;
      }),
    ),
    ...(stair.railings ? [selectField('Railing type', library.railingKinds, stair.railingType ?? 'glass', (v) => edit((t) => (t.railingType = v)))] : []),
    ...(stair.railings && stair.railingType === 'guardrail-rect' ? [selectField('Balusters', library.balusters, stair.baluster ?? 'square', (v) => edit((t) => (t.baluster = v)))] : []),
    note(
      stair.shape === 'l' || stair.shape === 'u'
        ? `${count} risers of ${lengthWithUnit(riser)}. The line drawn is the first flight; the landing and the second flight follow from its top. It climbs this level's wall height.`
        : `${count} risers of ${lengthWithUnit(riser)}, goings of about ${lengthWithUnit(going)}. It climbs this level's wall height.`,
    ),
    deleteButton('Delete stair'),
  ];
}

/** A text field that may be left empty. */
function optionalTextField(label: string, value: string, apply: (value: string) => void): HTMLElement {
  const row = document.createElement('label');
  row.className = 'field';
  const input = document.createElement('input');
  input.value = value;
  input.addEventListener('change', () => apply(input.value.trim()));
  row.append(label, input);
  return row;
}

function roomProps(room: Room): HTMLElement[] {
  const edit = editor('room', room.id);
  return [
    textField('Name', room.name, (v) => edit((r) => (r.name = v))),
    optionalTextField('Department', room.department ?? '', (v) =>
      edit((r) => {
        if (v) r.department = v;
        else delete r.department;
      }),
    ),
    checkField('An area with its own boundary, not a room', room.area ?? false, (v) => edit((r) => (v ? (r.area = true) : delete r.area))),
    note(`Area ${polygonArea(room.points).toFixed(2)} m².${room.area ? ' It shows in Area plans only, and is listed in the Areas schedule.' : ''}`),
    deleteButton('Delete room'),
  ];
}

function gridProps(grid: Grid): HTMLElement[] {
  const edit = editor('grid', grid.id);
  return [
    textField('Name', grid.label, (v) => edit((g) => (g.label = v))),
    note(`${lengthWithUnit(Math.hypot(grid.bx - grid.ax, grid.by - grid.ay))} long. Grid lines show on every level.`),
    deleteButton('Delete grid line'),
  ];
}

function levelProps(level: Level): HTMLElement[] {
  const id = level.id;
  const edit = (change: (l: Level) => void) => store.changeLevel(id, change);
  const nameRow = document.createElement('label');
  nameRow.className = 'field';
  const name = document.createElement('input');
  name.value = level.name;
  name.addEventListener('change', () => edit((l) => (l.name = name.value.trim() || l.name)));
  nameRow.append('Name', name);
  return [
    nameRow,
    mmField('Elevation', level.elevation, -100000, (v) => edit((l) => (l.elevation = v))),
    mmField('Wall height', level.height, 100, (v) => edit((l) => (l.height = v))),
    note('New walls on this level take this height. Select an element to edit it.'),
  ];
}

const KIND_ICONS = {
  wall: 'M3 6h18v12H3zM3 12h18M9 6v6M15 12v6',
  door: 'M6 21V3h12v18M4 21h16M14.5 12h.01',
  window: 'M4 4h16v16H4zM12 4v16M4 12h16',
  floor: 'M3 11l9-5 9 5-9 5zM3 11v2l9 5 9-5v-2',
  roof: 'M2 13l10-8 10 8M5 11v8h14v-8',
  ceiling: 'M3 6h18M5 6v3M12 6v3M19 6v3M3 9h18M9 9v9l3 2 3-2V9',
  column: 'M7 3h10v3H7zM9 6v12M15 6v12M7 18h10v3H7z',
  stair: 'M3 20h4v-4h4v-4h4V8h4V4h2',
  room: 'M4 4h16v16H4zM9 15l3-6 3 6M10 13h4',
  grid: 'M8 3v18M16 3v18M3 8h18M3 16h18',
  dimension: 'M4 6v12M20 6v12M4 12h16M7 9l-3 3 3 3M17 9l3 3-3 3',
  text: 'M5 6V4h14v2M12 4v16M9 20h6',
  tag: 'M3 12V4h8l10 10-8 8zM7.5 8.5h.01',
  railing: 'M3 8h18M3 13h18M5 8v11M12 8v11M19 8v11',
  ramp: 'M3 19h18V7zM8 19v-3M13 19v-6M18 19V9',
  component: 'M4 11h16v3H4zM6 14v6M18 14v6M7 11V5h10v6',
  member: 'M3 8h18v2H3zM3 14h18v2H3zM11 10h2v4h-2z',
  footing: 'M10 3h4v10h-4zM4 13h16v6H4z',
  extrusion: 'M4 9l8-4 8 4-8 4zM4 9v7l8 4 8-4V9M12 13v7',
  shaft: 'M4 8l8-4 8 4-8 4zM9 7.5l3-1.5 3 1.5-3 1.5zM4 8v8l8 4 8-4V8',
  detail: 'M4 19l6-9 5 5 5-10',
  north: 'M12 20V3M9 6l3-3 3 3',
  symbol: 'M3 12h6l2-5 2 10 2-5h6',
  insulation: 'M2 12c2-8 4-8 5 0s3 8 5 0 3-8 5 0 3 8 5 0',
  dimdiameter: 'M6.4 17.6L17.6 6.4',
  coord: 'M4 20V5M4 20h15',
  model: 'M4 18L20 6',
  refplane: 'M3 12h18M6 8v8M18 8v8',
  callout: 'M4 6h10v8H4zM14 14l6 5',
  roomauto: 'M4 4h16v16H4zM9 15l3-6 3 6M10 13h4',
  separator: 'M4 4h16v16H4zM12 4v16',
  topo: 'M2 18l6-7 4 4 4-8 6 11zM2 21h20',
  pad: 'M3 13l9-4 9 4-9 4zM3 13v3l9 4 9-4v-3',
  property: 'M4 5h16v14H4z',
  subregion: 'M4 18l5-12h6l5 12z',
  region: 'M4 5h16v14H4zM4 13l8-8M4 19L18 5M10 19l10-10',
  mask: 'M4 5h16v14H4z',
  cloud: 'M7 18a4 4 0 01-.5-8A5 5 0 0116 8.5a4 4 0 012 7.5 3 3 0 01-3 2z',
  section: 'M3 12h18M5 12V6l-2 2M19 12V6l2 2',
  level: 'M3 17l9 4 9-4M3 12l9 4 9-4M12 3l9 4-9 4-9-4z',
};

function dimensionProps(d: Dimension): HTMLElement[] {
  const edit = editor('dimension', d.id);
  if (d.kind === 'angular') {
    return [
      numField('Angle (degrees)', d.sweep ?? 0, -180, 180, (v) => edit((x) => (x.sweep = v))),
      mmField('Arc radius', d.offset, 100, (v) => edit((x) => (x.offset = v))),
      note('An angle from its first arm, which runs from the corner to its other handle. Drag that handle to turn it.'),
      deleteButton('Delete dimension'),
    ];
  }
  if (d.kind === 'spot' || d.kind === 'coord' || d.kind === 'slope') {
    return [
      selectField('Reads', [['spot', 'Elevation'], ['coord', 'Coordinate'], ['slope', 'Slope']], d.kind, (v) => edit((x) => (x.kind = v as Dimension['kind']))),
      note(
        d.kind === 'slope'
          ? 'A spot slope: how steeply the ramp, pitched roof or ground under its point falls. Drag its ends to move the point or the label.'
          : d.kind === 'coord'
            ? 'A spot coordinate: how far east and north of the origin its point is. Drag its ends to move the point or the label.'
            : "A spot elevation: the level's height at its point, plus the ground's where a toposurface is under it. Drag its ends to move the point or the label.",
      ),
      deleteButton('Delete dimension'),
    ];
  }
  if (d.kind === 'radial') {
    return [note(`A radius of ${lengthWithUnit(Math.hypot(d.bx - d.ax, d.by - d.ay))}, from the centre to the point on the circle. Drag either end.`), deleteButton('Delete dimension')];
  }
  const measured = d.kind === 'linear-h' ? Math.abs(d.bx - d.ax) : d.kind === 'linear-v' ? Math.abs(d.by - d.ay) : Math.hypot(d.bx - d.ax, d.by - d.ay);
  return [
    ...(d.kind
      ? [selectField('Measures', [['linear-h', 'Across the plan'], ['linear-v', 'Down the plan']], d.kind, (v) => edit((x) => (x.kind = v as Dimension['kind'])))]
      : []),
    mmField('Offset', d.offset, -20000, (v) => edit((x) => (x.offset = v))),
    ...(d.aRef || d.bRef
      ? [
          // A constraint: the length is held, and typing one moves the walls to it.
          checkField('Lock this length', d.locked !== undefined, (v) => edit((x) => (v ? (x.locked = measured) : delete x.locked))),
          ...(d.locked !== undefined ? [mmField('Held at', d.locked, 10, (v) => edit((x) => (x.locked = v)))] : []),
          note(
            d.locked !== undefined
              ? 'Locked: the wall at its second point is moved to keep this length, whole if the length runs across it. Type a new length to move the walls to it.'
              : `Measures ${lengthWithUnit(measured)} between the ends it is tied to (wall ends, column centres, beam ends or grid lines), and follows them. Lock it to hold that length where it is tied to walls.`,
          ),
        ]
      : [note(`Measures ${lengthWithUnit(measured)} between its two points. It is not tied to walls: draw it from one wall end to another to make it follow them and to lock it. A negative offset puts the line on the other side.`)]),
    deleteButton('Delete dimension'),
  ];
}

function textProps(t: TextNote): HTMLElement[] {
  const edit = editor('text', t.id);
  return [
    (() => {
      // Several lines: Enter starts a new one.
      const row = document.createElement('label');
      row.className = 'field';
      const area = document.createElement('textarea');
      area.rows = Math.min(6, t.text.split('\n').length + 1);
      area.value = t.text;
      area.addEventListener('change', () => (area.value.trim() ? edit((x) => (x.text = area.value.replace(/\s+$/, ''))) : (area.value = t.text)));
      row.append('Text', area);
      return row;
    })(),
    checkField('Bold', t.bold ?? false, (v) => edit((x) => (v ? (x.bold = true) : delete x.bold))),
    checkField('Italic', t.italic ?? false, (v) => edit((x) => (v ? (x.italic = true) : delete x.italic))),
    selectField('Lettering', [['', 'Plain'], ['serif', 'Serif'], ['mono', 'Fixed width']], t.font ?? '', (v) => edit((x) => (v ? (x.font = v) : delete x.font))),
    checkField('Model text: also on the floor in 3D', t.model ?? false, (v) => edit((x) => (v ? (x.model = true) : delete x.model))),
    mmField('Letter height', t.size, 20, (v) => edit((x) => (x.size = v))),
    checkField('Leader', !!t.leader, (v) =>
      edit((x) => {
        // A new leader points down and to the left of the text.
        if (v) x.leader = { x: x.x - 1, y: x.y + 1 };
        else delete x.leader;
      }),
    ),
    ...(t.leader
      ? [
          mmField('Arrow across from text', t.leader.x - t.x, -100000, (v) => edit((x) => (x.leader = { x: x.x + v, y: x.leader?.y ?? x.y }))),
          mmField('Arrow down from text', t.leader.y - t.y, -100000, (v) => edit((x) => (x.leader = { x: x.leader?.x ?? x.x, y: x.y + v }))),
        ]
      : []),
    deleteButton('Delete text'),
  ];
}

function tagProps(t: Tag): HTMLElement[] {
  return [
    optionalTextField('Words before', t.prefix ?? '', (v) => editor('tag', t.id)((x) => (v ? (x.prefix = v) : delete x.prefix))),
    optionalTextField('Words after', t.suffix ?? '', (v) => editor('tag', t.id)((x) => (v ? (x.suffix = v) : delete x.suffix))),
    selectField('Outline', [['', 'Box'], ['round', 'Round ends'], ['hex', 'Pointed ends']], t.shape ?? '', (v) =>
      editor('tag', t.id)((x) => {
        if (v) x.shape = v;
        else delete x.shape;
      }),
    ),
    // A project parameter can be read too: a keynote, a mark, a fire rating.
    selectField('Reads', [['', 'Name'], ['type', 'Type or family'], ['material', 'Material'], ['area', 'Area'], ...(store.project.parameters ?? []).map((q) => [`param:${q.id}`, `Parameter: ${q.name}`] as [string, string])], t.show ?? '', (v) =>
      editor('tag', t.id)((x) => {
        if (v) x.show = v as Tag['show'];
        else delete x.show;
      }),
    ),
    note(`Tags ${store.label(t.target) ?? 'an element that is gone'} and follows it. Where the element has no type, material, area or value for the parameter, it reads its name. For keynotes, add a project parameter called Keynote and have the tag read it. Drag the tag to move it.`),
    deleteButton('Delete tag'),
  ];
}

function railingProps(r: Railing): HTMLElement[] {
  const edit = editor('railing', r.id);
  return [
    selectField('Type', library.railingKinds, r.kind ?? 'guardrail-rect', (v) => edit((x) => (x.kind = v))),
    ...((r.kind ?? 'guardrail-rect') === 'guardrail-rect' ? [selectField('Balusters', library.balusters, r.baluster ?? 'square', (v) => edit((x) => (x.baluster = v)))] : []),
    mmField('Height', r.height, 300, (v) => edit((x) => (x.height = v))),
    mmField('Rise to its end', store.project.data?.[r.id]?.rise ?? 0, -50000, (v) => {
      try {
        store.setData('rise', Math.abs(v) < 0.001 ? null : v);
      } catch (err) {
        status((err as Error).message, true);
      }
    }),
    note(`${lengthWithUnit(Math.hypot(r.bx - r.ax, r.by - r.ay))} long.`),
    deleteButton('Delete railing'),
  ];
}

function rampProps(r: Ramp): HTMLElement[] {
  const edit = editor('ramp', r.id);
  const run = Math.hypot(r.bx - r.ax, r.by - r.ay);
  return [
    mmField('Width', r.width, 300, (v) => edit((x) => (x.width = v))),
    mmField('Rise', r.rise, 10, (v) => edit((x) => (x.rise = v))),
    selectField('Turn at the head', [['', 'None: one straight ramp'], ['right', 'To the right, round a landing'], ['left', 'To the left, round a landing']], r.turn === undefined ? '' : r.turn > 0 ? 'right' : 'left', (v) =>
      edit((x) => {
        if (!v) return void delete x.turn;
        x.turn = Math.abs(x.turn ?? 4) * (v === 'right' ? 1 : -1);
        delete x.landing;
      }),
    ),
    ...(r.turn !== undefined ? [mmField('Second flight length', Math.abs(r.turn), 500, (v) => edit((x) => (x.turn = v * Math.sign(x.turn ?? 1))))] : []),
    checkField('Landing half way up', r.landing !== undefined, (v) => edit((x) => (v ? (x.landing = 1.5) : delete x.landing))),
    ...(r.landing !== undefined ? [mmField('Landing length', r.landing, 300, (v) => edit((x) => (x.landing = Math.min(v, Math.max(0.3, run - 0.5))))), note(`Each slope is 1:${((run - r.landing) / r.rise).toFixed(1)}.`)] : []),
    note(`Run ${lengthWithUnit(run)}, slope 1:${(run / r.rise).toFixed(1)}. Drag its ends in plan to change the run.`),
    deleteButton('Delete ramp'),
  ];
}

/** The pieces of the selected element as its file drew it: frame, panes, handle. One can be lit, or shown alone. */
let shownPieces = '';
function renderPieces(chosen: { index: number; alone: boolean } | null = null): void {
  const id = store.others.length ? undefined : store.selection?.id;
  const pieces = (id && view3d.filedShapes?.kept(store.scene(), store.project).has(id) && view3d.filedShapes.piecesOf(id)) || [];
  const key = `${id}|${pieces.length}|${chosen?.index}|${chosen?.alone}`;
  if (key === shownPieces) return;
  shownPieces = key;
  if (!chosen) view3d.showPiece(null);
  const box = $('pieces');
  box.hidden = pieces.length < 2;
  if (box.hidden) return box.replaceChildren();
  const title = document.createElement('h3');
  title.textContent = `Pieces in the file (${pieces.length})`;
  const list = document.createElement('ul');
  for (const piece of pieces) {
    const [row, button, swatch] = [document.createElement('li'), document.createElement('button'), document.createElement('i')];
    swatch.style.background = piece.color === undefined ? '#ccc' : `#${piece.color.toString(16).padStart(6, '0')}`;
    swatch.style.opacity = String(Math.max(0.25, 1 - piece.clear / 100));
    button.type = 'button';
    button.append(swatch, `${piece.clear >= 20 ? 'Glass, ' : ''}${piece.size.join(' × ')} mm`);
    button.title = 'Show this piece alone. Click again to show everything.';
    button.setAttribute('aria-pressed', String(chosen?.index === piece.index));
    button.addEventListener('pointerenter', () => !chosen?.alone && view3d.showPiece(piece.index));
    button.addEventListener('pointerleave', () => !chosen?.alone && view3d.showPiece(chosen?.index ?? null));
    button.addEventListener('click', () => {
      const alone = !(chosen?.index === piece.index && chosen.alone);
      view3d.showPiece(alone ? piece.index : null, alone);
      renderPieces(alone ? { index: piece.index, alone } : null);
    });
    row.append(button);
    list.append(row);
  }
  box.replaceChildren(title, list);
  if (chosen) list.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest' });
}

/** What a component is called. A page that was open while the library grew does not know the newest pieces. */
const familyName = (c: Component): string => allFamilies(store.project).find((f) => f.id === c.family)?.name ?? `${c.family} (reload to see its name)`;

function renderProps(): void {
  if (store.others.length) {
    // Several elements: say how many of what, and offer what applies to all of them.
    const all = store.allSelected;
    const kinds = new Map<string, number>();
    for (const s of all) kinds.set(s.kind, (kinds.get(s.kind) ?? 0) + 1);
    const walls = all.filter((x) => x.kind === 'wall');
    $('props-icon').replaceChildren(icon(KIND_ICONS.level));
    $('props-kind').textContent = `${all.length} elements`;
    $('props-sub').textContent = store.activeLevel.name;
    $('props').replaceChildren(
      note([...kinds].map(([kind, n]) => `${n} ${kind}${n === 1 ? '' : 's'}`).join(', ') + '.'),
      ...(store.groupOf(all[0].id)?.members.length === all.length && all.every((x) => store.groupOf(all[0].id)!.members.includes(x.id))
        ? [note(`These are ${store.groupOf(all[0].id)!.name}: a group, picked and moved as one. Ungroup on the Modify tab breaks it up; Alt-click picks one element alone.`)]
        : []),
      note('Drag one to move them all. The Modify tab copies, rotates, mirrors, arrays or offsets them together. Shift-click adds or removes an element.'),
      // Two walls: the first picked can be extended or trimmed to the line of the second.
      ...(all.length === 2 && all.every((x) => ['wall', 'member', 'railing', 'grid', 'ramp'].includes(x.kind))
        ? [
            linkButton(`Extend ${store.label(all[0]) ?? 'the first'} to ${store.label(all[1]) ?? 'the second'}`, () => {
              try {
                store.extendLine(all[0], all[1]);
                status(`${store.label(all[0]) ?? 'The wall'} now ends on the line of ${store.label(all[1]) ?? 'the other'}, which was left as it is.`);
              } catch (err) {
                status((err as Error).message, true);
              }
            }),
          ]
        : []),
      // A constraint: three or more walls that run the same way can be kept equally spaced.
      ...(walls.length >= 3 && walls.length === all.length
        ? [
            linkButton(`Keep these ${walls.length} walls equally spaced`, () => {
              try {
                store.setEqualSpacing();
                status('The walls are equally spaced and will stay so: move an outer one and those between follow. Select one of them to release it.');
              } catch (err) {
                status((err as Error).message, true);
              }
            }),
          ]
        : []),
      deleteButton(`Delete ${all.length} elements`),
    );
    return;
  }
  const railing = store.selected('railing');
  const ramp = store.selected('ramp');
  const dimension = store.selected('dimension');
  const text = store.selected('text');
  const tag = store.selected('tag');
  const wall = store.selected('wall');
  const opening = store.selected('opening');
  const slab = store.selected('slab');
  const column = store.selected('column');
  const stair = store.selected('stair');
  const room = store.selected('room');
  const grid = store.selected('grid');
  const component = store.selected('component');
  const member = store.selected('member');
  const footing = store.selected('footing');
  const extrusion = store.selected('extrusion');
  const section = store.selected('section');
  const shaft = store.selected('shaft');
  const detail = store.selected('detail');
  const topo = store.selected('topo');
  const kind = opening?.kind ?? slab?.kind ?? store.selection?.kind ?? 'level';
  const iconKind = kind === 'opening' || kind === 'slab' ? 'level' : kind;
  $('props-icon').replaceChildren(icon(KIND_ICONS[iconKind]));
  $('props-sub').textContent = kind === 'level' ? 'Floor plan' : kind === 'grid' ? 'All levels' : store.activeLevel.name;
  $('props-kind').textContent =
    room?.name ?? section?.name ?? (member ? member.role[0].toUpperCase() + member.role.slice(1) : grid ? `Grid ${grid.label}` : kind[0].toUpperCase() + kind.slice(1));
  // A piece of furniture or equipment goes by its own name.
  const placed = store.selected('component');
  if (placed) $('props-kind').textContent = familyName(placed);
  const tool = store.selection ? null : toolProps();
  if (tool) {
    $('props-icon').replaceChildren(icon(KIND_ICONS[tool.icon]));
    $('props-kind').textContent = tool.title;
    $('props-sub').textContent = 'Tool options';
    return $('props').replaceChildren(...tool.rows);
  }
  const rows = member
    ? memberProps(member)
    : footing
      ? footingProps(footing)
      : topo
        ? topoProps(topo)
      : detail
        ? detailProps(detail)
      : shaft
        ? shaftProps(shaft)
      : extrusion
        ? extrusionProps(extrusion)
        : section
          ? sectionProps(section)
          : component
    ? componentProps(component)
    : wall
      ? wallProps(wall)
      : opening
        ? openingProps(opening)
        : slab
          ? slabProps(slab)
          : column
            ? columnProps(column)
            : stair
              ? stairProps(stair)
              : room
                ? roomProps(room)
                : grid
                  ? gridProps(grid)
                  : dimension
                    ? dimensionProps(dimension)
                    : text
                      ? textProps(text)
                      : tag
                        ? tagProps(tag)
                        : railing
                          ? railingProps(railing)
                          : ramp
                            ? rampProps(ramp)
                            : levelProps(store.activeLevel);
  // The project's own parameters for this kind of element.
  if (store.selection) {
    const kind = store.selection.kind;
    const values = store.project.values?.[store.selection.id] ?? {};
    const fields = (store.project.parameters ?? [])
      .filter((q) => q.category === 'all' || q.category === kind)
      .map((q) => {
        const set = (v: string | number | boolean | null) => {
          try {
            store.setValue(q.id, v);
          } catch (err) {
            status((err as Error).message, true);
            renderProps();
          }
        };
        if (q.kind === 'yesno') return checkField(q.name, values[q.id] === true, (v) => set(v));
        return optionalTextField(q.name, String(values[q.id] ?? ''), (v) => {
          if (v === '') return set(null);
          if (q.kind === 'number') return Number.isFinite(Number(v)) ? set(Number(v)) : (status(`${q.name} takes a number.`, true), renderProps());
          set(v);
        });
      });
    rows.splice(rows.length - 1, 0, ...fields);
    const options = store.project.options ?? [];
    if (options.length) {
      rows.splice(
        rows.length - 1,
        0,
        selectField('Design option', [['', 'Main model (every option)'], ...options.map((o) => [o.id, o.name] as [string, string])], store.project.optionOf?.[store.selection.id] ?? '', (v) => store.setOption(v || null)),
      );
    }
    // Worksharing: the workset it is in, and who has it checked out.
    const worksets = store.project.worksets ?? [];
    if (worksets.length) {
      rows.splice(
        rows.length - 1,
        0,
        selectField('Workset', [['', 'Shared (no workset)'], ...worksets.map((w) => [w.id, w.name] as [string, string])], store.project.worksetOf?.[store.selection.id] ?? '', (v) => store.setWorkset(v || null)),
      );
    }
    // Constraints: three or more walls that run the same way can be kept equally spaced.
    if (store.selection.kind === 'wall') {
      const picked = store.allSelected.filter((s) => s.kind === 'wall').map((s) => s.id);
      const held = (store.project.equalSpacing ?? []).find((set) => picked.some((id) => set.includes(id)));
      const attempt = (run: () => void, done: string) => {
        try {
          run();
          status(done);
        } catch (err) {
          status((err as Error).message, true);
        }
      };
      // Aligned to a grid line: the wall lies along it and follows it.
      if (store.project.grids.length || store.project.details.some((d) => d.shape === 'refplane')) {
        rows.splice(
          rows.length - 1,
          0,
          selectField('Keep on a line', [['', 'None'], ...store.project.grids.map((g) => [g.id, `Grid ${g.label}`] as [string, string]), ...store.project.details.filter((d) => d.shape === 'refplane').map((d) => [d.id, d.name ?? 'Reference plane'] as [string, string])], store.project.alignedTo?.[store.selection.id] ?? '', (v) =>
            attempt(() => store.setAligned(v || null), v ? 'The wall lies along that grid line and will follow it.' : 'The wall is free of its grid line.'),
          ),
        );
      }
      if (held) {
        rows.splice(
          rows.length - 1,
          0,
          note(`Kept equally spaced with ${held.length - 1} other wall${held.length === 2 ? '' : 's'}: the outer two stay where they are put, and those between are spread evenly.`),
          linkButton('Release equal spacing', () => attempt(() => store.clearEqualSpacing(), 'Equal spacing released: the walls stay where they are and move freely.')),
        );
      }
    }
    const inGroup = store.groupOf(store.selection.id);
    if (inGroup) rows.splice(rows.length - 1, 0, note(`In ${inGroup.name}, a group of ${inGroup.members.length}. Alt-click picks one element alone; Ungroup on the Modify tab breaks it up.`));
    const holder = store.heldBy?.(store.selection.id);
    if (holder && together.project) {
      const id = store.selection.id;
      rows.splice(rows.length - 1, 0, note(`${holder} is working on this, so it cannot be changed here for now.`), linkButton('Ask for it', () => void together.askFor(id).then(() => status(`${holder} has been asked for it.`), (err) => status((err as Error).message, true))));
    } else if (holder) rows.splice(rows.length - 1, 0, note(`Checked out by ${holder}: it cannot be changed in this copy until they give it back.`));
  }
  // Engineering data: the system it is on, the load it carries, its reinforcement.
  if (store.selection) {
    const sel = store.selection;
    const data = store.project.data?.[sel.id] ?? {};
    const item = findElement(store.project, sel) as { role?: string; family?: string } | undefined;
    const set = (key: 'system' | 'load' | 'watts' | 'rebar' | 'connectionA' | 'connectionB' | 'baseplate' | 'precast' | 'butt' | 'section' | 'rise' | 'sweep' | 'attachTo' | 'flex' | 'gridLines' | 'supports' | 'pathRebar' | 'params' | 'paintExterior' | 'paintInterior' | 'pathSweep' | 'reveal' | 'copeA' | 'copeB' | 'wrap' | 'join' | 'dormer' | 'comments', value: unknown) => {
      try {
        store.setData(key, value);
      } catch (err) {
        status((err as Error).message, true);
        renderProps();
      }
    };
    const extra: HTMLElement[] = [];
    const services = sel.kind === 'member' && !['beam', 'strip', 'brace'].includes(item?.role ?? '');
    if (services) {
      // Everything joined to this run, end to end, through its fittings.
      extra.push(
        ...(item?.role === 'duct' ? [checkField('Flexible duct (round, ribbed)', !!data.flex, (v) => set('flex', v ? true : null))] : []),
        linkButton('Cut into stock lengths', () => {
          try {
            const pieces = store.splitRun();
            status(`Cut into ${pieces} pieces, end to end, each a run of its own on the same system. Undo joins them again.`);
          } catch (err) {
            status((err as Error).message, true);
          }
        }),
        linkButton('Select connected runs', () => {
          const all = store.project.members.filter((m) => m.levelId === (item as Member).levelId && m.role === item?.role);
          const ends = (m: Member): [number, number][] => [[m.ax, m.ay], [m.bx, m.by]];
          const found = new Set([sel.id]);
          for (let grew = true; grew; ) {
            grew = false;
            for (const m of all) {
              if (found.has(m.id)) continue;
              const touches = all.some((o) => found.has(o.id) && ends(o).some(([x, y]) => ends(m).some(([p, q]) => Math.hypot(x - p, y - q) < 0.02)));
              if (touches) {
                found.add(m.id);
                grew = true;
              }
            }
          }
          store.selectMany([...found].map((id) => ({ kind: 'member' as const, id })));
          status(`${found.size} connected run${found.size === 1 ? '' : 's'} selected. Set System in Properties to put them all on one.`);
        }),
      );
    }
    if ((services || sel.kind === 'component') && store.project.systems?.length) {
      extra.push(selectField('System', [['', 'None'], ...store.project.systems.map((s) => [s.id, s.name] as [string, string])], data.system ?? '', (v) => set('system', v || null)));
    }
    if (sel.kind === 'component' && data.system) extra.push(numField('Electrical load (W)', data.watts ?? 0, 0, 100000, (v) => set('watts', v)));
    const structural = sel.kind === 'column' || (sel.kind === 'member' && ['beam', 'strip'].includes(item?.role ?? ''));
    if (sel.kind === 'slab' && ['floor', 'pad'].includes((item as { kind?: string } | undefined)?.kind ?? '')) {
      // A slab's reinforcement is a mesh: bars both ways at one spacing.
      const mesh = data.rebar;
      extra.push(
        checkField('Structural', (item as { structural?: boolean }).structural ?? false, (v) => store.change(sel, (s) => (v ? ((s as Slab).structural = true) : delete (s as Slab).structural))),
        checkField('Reinforced (mesh)', !!mesh, (v) => set('rebar', v ? { bars: 1, diameter: 10, links: 200 } : null)),
        ...(mesh
          ? [
              numField('Mesh bar diameter (mm)', mesh.diameter, 5, 40, (v) => set('rebar', { ...mesh, diameter: v })),
              numField('Mesh spacing (mm)', mesh.links, 50, 500, (v) => set('rebar', { ...mesh, links: v })),
            ]
          : []),
      );
    }
    // Steel connections, and walls cast in panels: built in 3D and listed in their own schedules.
    if (sel.kind === 'member' && ['beam', 'brace'].includes(item?.role ?? '')) {
      const kinds: [string, string][] = [['', 'None'], ['endplate', 'End plate, bolted'], ['fin', 'Fin plate, bolted'], ['welded', 'End plate, welded all round']];
      extra.push(
        selectField('Connection at start', kinds, data.connectionA ?? '', (v) => set('connectionA', v || null)),
        selectField('Connection at end', kinds, data.connectionB ?? '', (v) => set('connectionB', v || null)),
      );
      // A cope: the top cut away at an end, to pass under the flange of the beam it meets.
      for (const [key, where] of [['copeA', 'start'], ['copeB', 'end']] as const) {
        const cope = data[key];
        extra.push(checkField(`Cope at its ${where}`, !!cope, (v) => set(key, v ? { length: 0.15, depth: 0.05 } : null)));
        if (cope) extra.push(mmField(`Cope at its ${where}: length`, cope.length, 10, (v) => set(key, { ...cope, length: v })), mmField(`Cope at its ${where}: depth`, cope.depth, 5, (v) => set(key, { ...cope, depth: v })));
      }
    }
    if (sel.kind === 'member' && ['beam', 'brace'].includes(item?.role ?? '')) {
      extra.push(selectField('Section', [['', 'Rectangular'], ['i', 'Rolled I section'], ['channel', 'Channel'], ['tube', 'Rectangular tube']], data.section ?? '', (v) => set('section', v || null)));
    }
    if (sel.kind === 'wall' && !(item as { curtain?: unknown }).curtain) {
      // How this wall meets the one at each end: mitred, or running through with the other stopping against it.
      const now = data.butt ?? '';
      const at = (end: 'a' | 'b') => now === 'both' || now === end;
      const next = (end: 'a' | 'b', on: boolean) => {
        const [a, b] = [end === 'a' ? on : at('a'), end === 'b' ? on : at('b')];
        return a && b ? 'both' : a ? 'a' : b ? 'b' : null;
      };
      extra.push(
        selectField('Join at start', [['', 'Mitred'], ['butt', 'Butt: this wall runs through']], at('a') ? 'butt' : '', (v) => set('butt', next('a', v === 'butt'))),
        selectField('Join at end', [['', 'Mitred'], ['butt', 'Butt: this wall runs through']], at('b') ? 'butt' : '', (v) => set('butt', next('b', v === 'butt'))),
      );
    }
    // A note on any element; it is written into an IFC file with the element, where Revit shows it again.
    extra.push(textField('Comments', typeof (data as { comments?: unknown }).comments === 'string' ? String((data as { comments?: unknown }).comments) : '', (v) => set('comments', v.trim() ? v.trim() : null)));
    if (sel.kind === 'wall' && !(item as { curtain?: unknown }).curtain) {
      // A reveal: a groove cut along the exterior face.
      const reveal = data.reveal;
      extra.push(
        checkField('Wrap the exterior finish into its openings', !!data.wrap, (v) => set('wrap', v ? true : null)),
        checkField('Reveal (a groove) along its face', !!reveal, (v) => set('reveal', v ? { height: 1, size: 0.05, depth: 0.02 } : null)),
        ...(reveal
          ? [
              mmField('Reveal: its lower edge above the base', reveal.height, 0, (v) => set('reveal', { ...reveal, height: v })),
              mmField('Reveal: how high it is', reveal.size, 5, (v) => set('reveal', { ...reveal, size: v })),
              mmField('Reveal: how deep it is cut', reveal.depth, 5, (v) => set('reveal', { ...reveal, depth: v })),
            ]
          : []),
      );
      // Paint on one face only, the rest of the wall staying as it is.
      const paints: [string, string][] = [['', 'None'], ...store.project.materials.map((m) => [m.id, m.name] as [string, string])];
      extra.push(
        selectField('Paint on its exterior face', paints, data.paintExterior ?? '', (v) => set('paintExterior', v || null)),
        selectField('Paint on its interior face', paints, data.paintInterior ?? '', (v) => set('paintInterior', v || null)),
      );
      // A sweep: a band along the exterior face, such as a cornice near the top or a skirting at the foot.
      const sweep = data.sweep;
      extra.push(
        checkField('Sweep along its face', !!sweep, (v) => set('sweep', v ? { height: Math.max(0, (item as unknown as Wall).height - 0.3), size: 0.15, depth: 0.08 } : null)),
        ...(sweep
          ? [
              mmField('Sweep height above the base', sweep.height, 0, (v) => set('sweep', { ...sweep, height: v })),
              mmField('Sweep size', sweep.size, 10, (v) => set('sweep', { ...sweep, size: v })),
              mmField('Sweep stands out by', sweep.depth, 10, (v) => set('sweep', { ...sweep, depth: v })),
            ]
          : []),
      );
      if ((item as unknown as Wall).attach) {
        // Which roof or floor its top attaches to: whatever is overhead, or one that is named.
        const over = store.project.slabs.filter((x) => x.kind === 'roof' || x.kind === 'floor');
        extra.push(selectField('Attaches to', [['', 'Whatever is overhead'], ...over.map((x) => [x.id, store.label({ kind: 'slab', id: x.id }) ?? x.kind] as [string, string])], data.attachTo ?? '', (v) => set('attachTo', v || null)));
      }
    }
    if (sel.kind === 'column') extra.push(checkField('Base plate with anchors', !!data.baseplate, (v) => set('baseplate', v ? true : null)));
    if (sel.kind === 'wall') {
      extra.push(
        checkField('Precast, in panels', data.precast !== undefined, (v) => set('precast', v ? 3 : null)),
        ...(data.precast !== undefined ? [mmField('Panel width at most', data.precast, 300, (v) => set('precast', Math.min(v, 12))), linkButton('Shop drawings of its panels', () => openShopDrawings(store, sel.id, lengthWithUnit, status))] : []),
      );
    }
    if (sel.kind === 'member' && item?.role === 'brace') extra.push(mmField('Rise from foot to head', (item as Member).rise, -50000, (v) => store.change(sel, (m) => ((m as Member).rise = v))));
    if (structural) {
      extra.push(numField(sel.kind === 'column' ? 'Axial load (kN)' : 'Line load (kN/m)', data.load ?? 0, 0, 100000, (v) => set('load', v)));
      if (sel.kind === 'member' && item?.role === 'beam') extra.push(selectField('Supports', [['', 'Resting on both ends (pinned)'], ['fixed', 'Built in at both ends (fixed)'], ['cantilever', 'Built in at its start, free at its end']], data.supports ?? '', (v) => set('supports', v || null)));
      const rebar = data.rebar;
      extra.push(
        checkField('Reinforced', !!rebar, (v) => set('rebar', v ? { bars: 4, diameter: 16, links: 150 } : null)),
        ...(rebar
          ? [
              numField('Main bars', rebar.bars, 1, 60, (v) => set('rebar', { ...rebar, bars: Math.round(v) })),
              numField('Bar diameter (mm)', rebar.diameter, 6, 50, (v) => set('rebar', { ...rebar, diameter: v })),
              numField('Link spacing (mm)', rebar.links, 50, 600, (v) => set('rebar', { ...rebar, links: v })),
            ]
          : []),
      );
    }
    rows.splice(rows.length - 1, 0, ...extra);
  }
  // A colour of its own in the views.
  if (store.selection) {
    const ids = store.allSelected.map((s) => s.id);
    const row = document.createElement('label');
    row.className = 'field';
    const colour = document.createElement('input');
    colour.type = 'color';
    colour.value = view.overrides.get(ids[0]) ?? '#888888';
    colour.addEventListener('change', () => {
      for (const id of ids) view.overrides.set(id, colour.value);
      view.changed();
      renderProps();
    });
    const clear = document.createElement('button');
    clear.textContent = 'Clear';
    clear.title = 'Back to its material colour';
    clear.disabled = !ids.some((id) => view.overrides.has(id));
    clear.addEventListener('click', () => {
      for (const id of ids) view.overrides.delete(id);
      view.changed();
      renderProps();
    });
    const holder = document.createElement('span');
    holder.className = 'row';
    holder.append(colour, clear);
    row.append('Colour in views', holder);
    rows.splice(rows.length - 1, 0, row);
  }
  // Anything can be pinned where it is.
  if (store.selection) {
    const pinned = store.allSelected.every((s) => store.project.pinned?.includes(s.id));
    rows.splice(
      rows.length - 1,
      0,
      checkField('Pinned in place', pinned, (v) => {
        store.setPinned(v);
        status(v ? 'Pinned: it cannot be dragged, turned, mirrored or deleted until it is unpinned.' : 'Unpinned.');
      }),
    );
  }
  // Anything that is built says when: the phase it is created in and, if ever, demolished in.
  const sel = store.selection;
  if (sel && !['grid', 'section', 'dimension', 'text', 'tag', 'room'].includes(sel.kind) && store.project.phases.length > 1) {
    const phasing = store.project.phasing?.[sel.id] ?? {};
    const phases = store.project.phases.map((p) => [p.id, p.name] as [string, string]);
    rows.splice(
      rows.length - 1,
      0,
      selectField('Phase created', phases, phasing.created ?? phases[0][0], (v) => store.setPhase('created', v === phases[0][0] ? null : v)),
      selectField('Phase demolished', [['', 'None'], ...phases], phasing.demolished ?? '', (v) => store.setPhase('demolished', v || null)),
    );
  }
  // Anything that can be painted offers its material, above its Delete button.
  if (sel && ['slab', 'column', 'stair', 'ramp', 'railing', 'component', 'member', 'footing', 'extrusion'].includes(sel.kind)) {
    const item = findElement(store.project, sel) as { materialId?: string } | undefined;
    rows.splice(rows.length - 1, 0, materialRow(sel, item?.materialId, 'Default'));
  }
  $('props').replaceChildren(...rows);
}

/** A labelled drop-down. */
function selectField(label: string, options: [value: string, text: string][], value: string, apply: (value: string) => void): HTMLElement {
  const row = document.createElement('label');
  row.className = 'field';
  const select = document.createElement('select');
  select.replaceChildren(...options.map(([v, text]) => new Option(text, v)));
  select.value = value;
  select.addEventListener('change', () => apply(select.value));
  row.append(label, select);
  return row;
}

function linkButton(text: string, onClick: () => void): HTMLButtonElement {
  const b = document.createElement('button');
  b.className = 'linklike';
  b.textContent = text;
  b.addEventListener('click', onClick);
  return b;
}

/** The Material field of a paintable element. Its first choice hands the element back to its type or default. */
function materialRow(sel: NonNullable<Selection>, current: string | undefined, byDefault: string): HTMLElement {
  const options: [string, string][] = [['', `<${byDefault}>`], ...store.project.materials.map((m) => [m.id, m.name] as [string, string])];
  return selectField('Material', options, current ?? '', (value) =>
    store.change(sel, (found) => {
      const item = found as { materialId?: string };
      if (value) item.materialId = value;
      else delete item.materialId;
    }),
  );
}

/** Options of the active tool, shown in Properties while nothing is selected. */
function toolProps(): { title: string; icon: keyof typeof KIND_ICONS; rows: HTMLElement[] } | null {
  const p = store.project;
  if (plan.tool === 'wall' || plan.tool === 'floor') {
    const kind = plan.tool;
    const type = assemblyType(p, kind, kind === 'wall' ? store.wallTypeId : store.floorTypeId);
    return {
      title: kind === 'wall' ? 'New walls' : 'New floors',
      icon: kind,
      rows: [
        selectField('Type', p.types.filter((t) => t.kind === kind).map((t) => [t.id, t.name]), type.id, (v) => {
          if (kind === 'wall') store.wallTypeId = v;
          else store.floorTypeId = v;
          renderProps();
        }),
        note(`${lengthWithUnit(typeThickness(type))} thick, in ${type.layers.length} layer${type.layers.length === 1 ? '' : 's'}.`),
        linkButton('Edit type…', () => openAssemblyEditor(store, status, type.id)),
      ],
    };
  }
  if (plan.tool === 'topo') {
    return {
      title: 'New toposurface',
      icon: 'topo',
      rows: [
        mmField('Height of the next point', topoTool.elevation, -500000, (v) => {
          topoTool.elevation = v;
          renderProps();
        }),
        note('Click points on the ground in the plan. Each takes this height when it is clicked, so change it between clicks. Enter or double-click finishes.'),
      ],
    };
  }
  if (plan.tool === 'truss') {
    return {
      title: 'New truss',
      icon: 'member',
      rows: [
        mmField('Depth between chords', beamSystem.trussDepth, 200, (v) => {
          beamSystem.trussDepth = v;
          renderProps();
        }),
        note('Click the two ends in the plan. The truss is a top chord under the top of the level, a bottom chord, and steel diagonals between them; each is a member you can select.'),
      ],
    };
  }
  if (plan.tool === 'beamsystem') {
    return {
      title: 'New beam system',
      icon: 'member',
      rows: [
        mmField('Beam spacing', beamSystem.spacing, 100, (v) => {
          beamSystem.spacing = v;
          renderProps();
        }),
        note('Sketch a bay in the plan. Beams of 100 × 250 mm fill the box around it, spanning its shorter side.'),
      ],
    };
  }
  if (plan.tool === 'door' || plan.tool === 'window') {
    const kind = plan.tool;
    const types = store.project.openingTypes.filter((t) => t.kind === kind);
    const chosen = types.find((t) => t.id === (kind === 'door' ? store.doorTypeId : store.windowTypeId)) ?? types[0];
    return {
      title: kind === 'door' ? 'New doors' : 'New windows',
      icon: kind,
      rows: [
        selectField('Type', types.map((t) => [t.id, t.name]), chosen.id, (v) => {
          if (kind === 'door') store.doorTypeId = v;
          else store.windowTypeId = v;
          renderProps();
        }),
        linkButton('Load family…', () => openLibrary(store, kind, (tool) => plan.setTool(tool))),
        note(`${lengthText(chosen.width)} × ${lengthWithUnit(chosen.height)}${chosen.sill ? `, sill at ${lengthWithUnit(chosen.sill)}` : ''}.`),
      ],
    };
  }
  if (plan.tool === 'component') {
    const family = allFamilies(store.project).find((f) => f.id === store.family) ?? allFamilies(store.project)[0];
    return {
      title: 'New component',
      icon: 'component',
      rows: [
        selectField('Family', allFamilies(store.project).map((f) => [f.id, `${f.category}: ${f.name}`]), family.id, (v) => {
          store.family = v;
          renderProps();
        }),
        linkButton('Load family…', () => openLibrary(store, 'component', (tool) => plan.setTool(tool))),
        note(`${lengthText(family.width)} × ${lengthText(family.depth)} × ${lengthWithUnit(family.height)}. Change its size once it is placed.`),
      ],
    };
  }
  if (plan.tool === 'paint') {
    if (!p.materials.some((m) => m.id === plan.paintMaterial)) plan.paintMaterial = p.materials[0].id;
    return {
      title: 'Paint',
      icon: 'level',
      rows: [
        selectField('Material', p.materials.map((m) => [m.id, m.name]), plan.paintMaterial, (v) => (plan.paintMaterial = v)),
        linkButton('Material Browser…', () => openMaterialBrowser(store, status, plan.paintMaterial)),
      ],
    };
  }
  return null;
}

function componentProps(c: Component): HTMLElement[] {
  const edit = editor('component', c.id);
  // Its family's parameters, with this component's own values where it has been given any.
  const family = store.project.families?.find((f) => f.id === c.family);
  const own = store.project.data?.[c.id]?.params ?? {};
  const takes = (allFamilies(store.project).find((f) => f.id === c.family)?.takes ?? '').split(',');
  const paramRows = (family?.params ?? []).map((param) =>
    numField(`${param.name} (mm)`, own[param.name] ?? param.value, -100000, 100000, (v) => {
      const next = { ...own, [param.name]: v };
      if (v === param.value) delete next[param.name];
      store.setData('params', Object.keys(next).length ? next : null);
    }),
  );
  const text = (label: string, key: 'mark' | 'manufacturer' | 'model' | 'url') => {
    const row = document.createElement('label');
    row.className = 'field';
    const input = document.createElement('input');
    input.value = c[key] ?? '';
    input.addEventListener('change', () => edit((x) => (x[key] = input.value.trim())));
    row.append(label, input);
    return row;
  };
  return [
    selectField('Family', [...(allFamilies(store.project).some((f) => f.id === c.family) ? [] : [[c.family, familyName(c)] as [string, string]]), ...allFamilies(store.project).map((f) => [f.id, f.name] as [string, string])], c.family, (v) =>
      edit((x) => {
        // A new family brings its own size.
        const f = allFamilies(store.project).find((y) => y.id === v);
        if (!f) return;
        Object.assign(x, { family: v, width: f.width, depth: f.depth, height: f.height });
      }),
    ),
    mmField('Width', c.width, 50, (v) => edit((x) => (x.width = v))),
    mmField('Depth', c.depth, 50, (v) => edit((x) => (x.depth = v))),
    mmField('Height', c.height, 50, (v) => edit((x) => (x.height = v))),
    numField('Rotation (degrees)', c.rotation, 0, 359, (v) => edit((x) => (x.rotation = v))),
    mountRow(c, edit),
    ...(takes.includes('second')
      ? [
          selectField('Worktop and stone', [['', 'As its family'], ...store.project.materials.map((m) => [m.id, m.name] as [string, string])], c.secondMaterialId ?? '', (v) =>
            edit((x) => {
              if (v) x.secondMaterialId = v;
              else delete x.secondMaterialId;
            }),
          ),
        ]
      : []),
    ...(takes.includes('hob') ? [fromLeft(c, 'hobAt', c.family.includes('-wall') ? 'Extractor from left' : 'Hob from left', edit)] : []),
    ...(takes.includes('sink') ? [fromLeft(c, 'sinkAt', 'Sink from left', edit)] : []),
    text('Mark', 'mark'),
    text('Manufacturer', 'manufacturer'),
    text('Model', 'model'),
    text('URL', 'url'),
    ...paramRows,
    deleteButton('Delete component'),
  ];
}

/** Where a fitted kitchen piece has its hob or sink, from its left end as you face it: empty for none. */
function fromLeft(c: Component, key: 'hobAt' | 'sinkAt', name: string, edit: (change: (x: Component) => void) => void): HTMLElement {
  const row = document.createElement('label');
  row.className = 'field';
  const input = document.createElement('input');
  input.type = 'number';
  input.step = '50';
  input.placeholder = 'None';
  input.value = c[key] === undefined ? '' : String(Math.round(c[key]! * 1000));
  input.addEventListener('change', () =>
    edit((x) => {
      const v = Number(input.value);
      if (input.value.trim() === '' || !Number.isFinite(v)) delete x[key];
      else x[key] = v / 1000;
    }),
  );
  row.append(name, input);
  return row;
}

/** How high a component is mounted: empty for where its family stands or hangs by itself. */
function mountRow(c: Component, edit: (change: (x: Component) => void) => void): HTMLElement {
  const row = document.createElement('div');
  row.className = 'field';
  const label = document.createElement('label');
  const input = document.createElement('input');
  input.id = 'component-mount';
  label.htmlFor = input.id;
  label.textContent = 'Mounting height';
  input.type = 'number';
  input.step = '50';
  input.placeholder = 'As its family';
  input.value = c.mountHeight === undefined ? '' : String(Math.round(c.mountHeight * 1000));
  input.addEventListener('change', () =>
    edit((x) => {
      const v = Number(input.value);
      if (input.value.trim() === '' || !Number.isFinite(v)) delete x.mountHeight;
      else x.mountHeight = v / 1000;
    }),
  );
  row.append(label, input);
  return row;
}

function memberProps(m: Member): HTMLElement[] {
  const edit = editor('member', m.id);
  const length = Math.hypot(m.bx - m.ax, m.by - m.ay);
  const rows =
    m.role === 'pipe' || m.role === 'conduit'
      ? [
          mmField('Diameter', m.width, 10, (v) => edit((x) => Object.assign(x, { width: v, depth: v }))),
          mmField('Rise over its run', m.rise, -20000, (v) => edit((x) => (x.rise = v))),
        ]
      : [
          mmField('Width', m.width, 20, (v) => edit((x) => (x.width = v))),
          mmField(m.role === 'beam' ? 'Depth' : 'Height', m.depth, 20, (v) => edit((x) => (x.depth = v))),
        ];
  const slope = m.role === 'pipe' && m.rise ? ` Slope 1:${Math.abs(length / m.rise).toFixed(0)}.` : '';
  return [
    ...rows,
    mmField('Centre above level', m.offset, -20000, (v) => edit((x) => (x.offset = v))),
    note(`${lengthWithUnit(length)} long.${slope} Drag its ends in plan to reroute it.`),
    deleteButton(`Delete ${m.role}`),
  ];
}

function footingProps(t: Footing): HTMLElement[] {
  const edit = editor('footing', t.id);
  return [
    mmField('Width', t.width, 100, (v) => edit((x) => (x.width = v))),
    mmField('Depth', t.depth, 100, (v) => edit((x) => (x.depth = v))),
    mmField('Thickness', t.thickness, 50, (v) => edit((x) => (x.thickness = v))),
    note("Its top is at the level's floor."),
    deleteButton('Delete footing'),
  ];
}

/** A labelled tick box. */
function checkField(label: string, value: boolean, apply: (value: boolean) => void): HTMLElement {
  const row = document.createElement('label');
  row.className = 'field';
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.checked = value;
  box.addEventListener('change', () => apply(box.checked));
  row.append(label, box);
  return row;
}

function topoProps(x: Topo): HTMLElement[] {
  const edit = editor('topo', x.id);
  const low = Math.min(...x.heights);
  const high = Math.max(...x.heights);
  return [
    ...x.points.map((_, i) => mmField(`Point ${i + 1} height`, x.heights[i] ?? 0, -500000, (v) => edit((t) => (t.heights[i] = v)))),
    note(`${x.points.length} points, from ${lengthText(low)} to ${lengthWithUnit(high)} above the level. Drag a point in the plan to move it; its height is set here.`),
    deleteButton('Delete toposurface'),
  ];
}

/** The short axis of an elliptical wall, as last set in Properties. */
let ellipseShort = 4;

/** The height the ground is graded to, as last set in Properties. */
let gradeHeight = 0;

function detailProps(x: Detail): HTMLElement[] {
  const edit = editor('detail', x.id);
  const rows: HTMLElement[] = [];
  if (x.shape === 'refplane') rows.push(textField('Name', x.name ?? 'Reference plane', (v) => edit((d) => (d.name = v))));
  if (x.shape === 'model') {
    // A model line can carry path reinforcement: bars square to it, to its left as drawn.
    const bars = store.project.data?.[x.id]?.pathRebar;
    const swept = store.project.data?.[x.id]?.pathSweep;
    const put = (next: { diameter: number; spacing: number; length: number } | null) => store.setData('pathRebar', next);
    return [
      note('A model line on this level. It shows in plan and in the 3D view. Drag its points to reshape it.'),
      checkField('Path reinforcement along it', !!bars, (v) => put(v ? { diameter: 12, spacing: 200, length: 1500 } : null)),
      ...(bars
        ? [
            numField('Bar diameter (mm)', bars.diameter, 6, 50, (v) => put({ ...bars, diameter: v })),
            numField('Spacing (mm)', bars.spacing, 50, 2000, (v) => put({ ...bars, spacing: v })),
            numField('Bar length (mm)', bars.length, 100, 20000, (v) => put({ ...bars, length: v })),
            note('The bars lie square to the line, to its left as it was drawn, just under the top of the floor. They are counted in the reinforcement schedule.'),
          ]
        : []),
      // Or a solid swept along it: a rectangle carried the length of the line.
      checkField('Sweep a solid along it', !!swept, (v) => store.setData('pathSweep', v ? { width: 200, height: 150, lift: 0 } : null)),
      ...(swept
        ? [
            numField('Width (mm)', swept.width, 10, 5000, (v) => store.setData('pathSweep', { ...swept, width: v })),
            numField('Height (mm)', swept.height, 10, 10000, (v) => store.setData('pathSweep', { ...swept, height: v })),
            numField('Foot above the level (mm)', swept.lift ?? 0, -20000, 50000, (v) => store.setData('pathSweep', { ...swept, lift: v })),
            note('A rectangle of this size follows the line through its corners: a kerb, a plinth, a rail or a ledge. It shows in 3D and in the render.'),
          ]
        : []),
      deleteButton('Delete'),
    ];
  }
  if (x.shape === 'callout') rows.push(textField('View name', x.name ?? 'Callout', (v) => edit((d) => (d.name = v))));
  if (x.shape === 'symbol') {
    rows.push(selectField('Symbol', [['break', 'Break line'], ['centre', 'Centre line'], ['level', 'Level mark'], ['slope', 'Slope arrow'], ['arrow', 'Arrow'], ['steel', 'Detail: steel I section'], ['timber', 'Detail: timber section'], ['block', 'Detail: masonry unit'], ...(store.project.symbols ?? []).map((o) => [`own:${o.id}`, `Yours: ${o.name}`] as [string, string])], x.style ?? 'break', (v) => edit((d) => (d.style = v))));
  }
  if (x.shape === 'line' && x.points.length === 2) {
    // A two-point detail line can be the long axis of an elliptical wall.
    rows.push(mmField('Elliptical wall: its short axis', ellipseShort, 500, (v) => (ellipseShort = v)));
    rows.push(linkButton('Make an elliptical wall on this line', () => {
      const made = store.addEllipseWalls(x.points[0], x.points[1], ellipseShort);
      status(made ? `Made an elliptical wall of ${made} curved walls, with this line as its long axis. One undo takes it back.` : 'The line or the short axis is too short for an ellipse.', !made);
    }));
  }
  if (x.shape === 'line') {
    rows.push(selectField('Line style', [['solid', 'Solid'], ['dashed', 'Dashed'], ['centre', 'Centre line']], x.style ?? 'solid', (v) => edit((d) => (d.style = v))));
  } else if (x.shape === 'region') {
    rows.push(selectField('Fill pattern', [['hatch', 'Diagonal hatch'], ['cross', 'Crosshatch'], ['solid', 'Solid fill']], x.pattern ?? 'hatch', (v) => edit((d) => (d.pattern = v))));
  }
  if (x.shape === 'symbol' && x.style?.startsWith('own:')) {
    const own = store.project.symbols?.find((o) => `own:${o.id}` === x.style);
    if (own) rows.push(linkButton(`Remove "${own.name}" from the project's symbols`, () => {
      store.deleteSymbol(own.id);
      status(`"${own.name}" removed. Symbols placed with it are break lines again.`);
    }));
  }
  if (['line', 'region', 'mask'].includes(x.shape)) {
    // Drawn lines can be kept as a symbol of the project's own, to place again at any size.
    rows.push(linkButton(store.others.length ? `Make a symbol of these ${store.allSelected.length}` : 'Make a symbol of this', () => {
      try {
        store.makeSymbol('');
        const made = store.project.symbols![store.project.symbols!.length - 1];
        status(`Kept as "${made.name}". Place it with the Symbol tool, then choose it in Properties.`);
      } catch (err) {
        status((err as Error).message, true);
      }
    }));
  }
  if (x.shape === 'subregion') {
    // Grading: bring the ground under it to one height.
    rows.push(mmField('Grade the ground to (above the level)', gradeHeight, -50000, (v) => (gradeHeight = v)));
    rows.push(linkButton('Grade the ground here', () => {
      const changed = store.gradeGround(x.points, gradeHeight);
      status(changed ? `The ground inside it is now level at ${lengthWithUnit(gradeHeight)}, sloping out to the ground beyond. One undo takes it back.` : 'There is no toposurface under it on this level.', !changed);
    }));
  }
  const what = { subregion: 'A subregion of the ground: where a toposurface is under it, that part is shown as a road or paving in 3D', symbol: 'A drafting symbol', insulation: 'Batt insulation', north: 'A north arrow', model: 'A model line', refplane: 'A reference plane', separator: 'A room separation line', line: 'A detail line', region: 'A filled region', mask: 'A masking region', cloud: 'A revision cloud', property: 'A property line around a plot', callout: 'A callout' }[x.shape];
  const size = x.shape === 'line' ? '' : ` of ${polygonArea(x.points).toFixed(2)} m²`;
  rows.push(note(`${what}${size}. It is drafting on this level's plan: it is not in the 3D view, the schedules or the IFC export. Drag its corners to reshape it.`), deleteButton('Delete'));
  return rows;
}

function shaftProps(x: Shaft): HTMLElement[] {
  const edit = editor('shaft', x.id);
  return [
    checkField('Through the levels above', x.through, (v) => edit((s) => (s.through = v))),
    // Over an opening in a pitched roof: walls round it, a flat roof on them and a window to the front.
    checkField('A dormer over it, where it cuts a pitched roof', store.project.data?.[x.id]?.dormer !== undefined, (v) => store.setData('dormer', v ? 1.4 : null)),
    ...(store.project.data?.[x.id]?.dormer !== undefined ? [mmField('Dormer: height above the roof at its front', store.project.data[x.id].dormer!, 300, (v) => store.setData('dormer', Math.min(v, 6)))] : []),
    note(`Opening of ${polygonArea(x.points).toFixed(2)} m². It cuts every floor, ceiling and flat roof it lies wholly inside, on this level${x.through ? ' and those above' : ''}. Drag its corners to reshape it.`),
    deleteButton('Delete shaft'),
  ];
}

/** What a mass offers: the floor area it holds, and floors and walls made from it. */
function massRows(x: Extrusion): HTMLElement[] {
  const p = store.project;
  const base = (p.levels.find((l) => l.id === x.levelId)?.elevation ?? 0) + Math.min(x.start, x.end);
  const top = base + Math.abs(x.end - x.start);
  const passed = p.levels.filter((l) => l.elevation >= base - 1e-6 && l.elevation < top - 0.1);
  const floors = passed.length;
  const area = polygonArea(x.points);
  // A mass that narrows or widens: each level's floor is the outline at its height, and the volume a frustum's.
  const k = x.taper ?? 1;
  const sizeAt = (elevation: number) => 1 + ((k - 1) * (elevation - base)) / Math.max(1e-9, top - base);
  const gross = passed.reduce((t, l) => t + area * sizeAt(l.elevation) ** 2, 0);
  const volume = ((top - base) / 3) * area * (1 + k * k + k);
  const make = (what: 'floors' | 'walls' | 'curtain' | 'roof') => () => {
    const made = store.buildFromMass(x.id, what);
    if (what === 'roof') return status(made ? 'Made a flat roof over the top level the mass passes. One undo takes it back.' : 'The mass passes no level: raise its end, or add levels.', !made);
    status(made ? `Made ${made} ${what === 'curtain' ? 'curtain walls' : what} from the mass, on the ${floors} level${floors === 1 ? '' : 's'} it passes. One undo takes them back.` : 'The mass passes no level: raise its end, or add levels.', !made);
  };
  return [
    note(`Mass floors: ${floors} level${floors === 1 ? '' : 's'}, ${gross.toFixed(1)} m² gross floor area, ${volume.toFixed(0)} m³.`),
    linkButton('Floors from mass', make('floors')),
    linkButton('Walls from mass', make('walls')),
    linkButton('Curtain system from mass', make('curtain')),
    linkButton('Roof from mass', make('roof')),
    ...((x.taper ?? 1) !== 1 ? [linkButton('Roof panels on its sloping faces', () => {
      const made = store.buildFromMass(x.id, 'faces');
      status(made ? `Made ${made} roof panels, one lying on each sloping face of the mass. One undo takes them back.` : 'The mass has no sloping faces to roof.', !made);
    })] : []),
  ];
}

function extrusionProps(x: Extrusion): HTMLElement[] {
  const edit = editor('extrusion', x.id);
  const row = document.createElement('label');
  row.className = 'field';
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.checked = x.void;
  box.addEventListener('change', () => edit((e) => (e.void = box.checked)));
  row.append('Void', box);
  return [
    mmField('Extrusion start', x.start, -50000, (v) => edit((e) => (e.start = v))),
    mmField('Extrusion end', x.end, -50000, (v) => edit((e) => (e.end = v))),
    ...(x.void || x.mass ? [] : [numField('Work plane tilt (°), hinged on its first edge', x.tilt ?? 0, -89, 89, (v) => edit((e) => (v === 0 ? delete e.tilt : (e.tilt = v))))]),
    ...(x.void ? [] : [numField('Top size (% of the base; 100 is straight up)', Math.round((x.taper ?? 1) * 100), 2, 500, (v) => edit((e) => (v === 100 ? delete e.taper : (e.taper = v / 100))))]),
    row,
    checkField('Conceptual mass', x.mass ?? false, (v) => edit((e) => (v ? (e.mass = true) : delete e.mass))),
    ...(x.mass ? massRows(x) : []),
    note(`Area ${polygonArea(x.points).toFixed(2)} m² in plan, ${lengthWithUnit(Math.abs(x.end - x.start))} tall. A void is shown in red and left out of the IFC export; it cuts an opening in any floor, ceiling, pad or flat roof it passes through and lies wholly inside. It does not cut walls.`),
    deleteButton('Delete extrusion'),
  ];
}

function sectionProps(x: Section): HTMLElement[] {
  const edit = editor('section', x.id);
  const open = document.createElement('button');
  open.textContent = 'Open section view';
  open.addEventListener('click', () => showSection(x.id));
  const buttons = document.createElement('div');
  buttons.className = 'propbuttons';
  buttons.append(open, deleteButton('Delete section'));
  return [
    textField('Name', x.name, (v) => edit((s) => (s.name = v))),
    note('The view looks to the left of the direction the line was drawn, and cuts the model along it. Drag its ends in plan to move the cut.'),
    buttons,
  ];
}

/** The whole building, or one of its floors, for the 3D window. */
function renderFloorList(): void {
  const select = $<HTMLSelectElement>('view3d-floor');
  const wanted: [string, string][] = [['', 'Whole building'], ...view3d.floors().map((f) => [f.key, f.name] as [string, string])];
  if (wanted.map((w) => w.join('=')).join('|') !== [...select.options].map((o) => `${o.value}=${o.text}`).join('|')) select.replaceChildren(...wanted.map(([value, text]) => new Option(text, value)));
  // A floor that is no longer there gives way to the whole building.
  if (view3d.floor !== null && !wanted.some(([key]) => key === view3d.floor)) view3d.setFloor(null);
  select.value = view3d.floor ?? '';
}
$<HTMLSelectElement>('view3d-floor').addEventListener('change', (e) => {
  const select = e.target as HTMLSelectElement;
  view3d.setFloor(select.value || null);
  // The section box is sized to what is shown.
  applySectionBox();
  status(select.value ? `Showing ${select.selectedOptions[0].text} by itself${store.project.walls.length ? ', without its ceilings or the roof over it' : ''}. Choose Whole building to see everything.` : 'Showing the whole building.');
});

/** The 3D window's list of views: the fixed ones, then a view for each section line. */
function renderViewList(): void {
  renderFloorList();
  const select = $<HTMLSelectElement>('view3d-view');
  const fixed: [string, string][] = [
    ['3d', '3D'], ['walk', 'Walkthrough'], ['top', 'Top'], ['south', 'South elevation'], ['north', 'North elevation'], ['east', 'East elevation'], ['west', 'West elevation'],
  ];
  const sections = store.project.sections.map((s) => [`section:${s.id}`, s.name] as [string, string]);
  const wanted = [...fixed, ...sections, ...Object.keys(cameras).map((name) => [`camera:${name}`, name] as [string, string])];
  if (wanted.map((w) => w.join('=')).join('|') !== [...select.options].map((o) => `${o.value}=${o.text}`).join('|')) {
    select.replaceChildren(...wanted.map(([value, text]) => new Option(text, value)));
  }
  // A section view whose line was deleted goes back to 3D.
  if (!wanted.some(([value]) => value === view3d.viewName)) view3d.setView('3d');
  // A saved camera is the 3D view from somewhere: leave the list on it while it is the one chosen.
  if (!select.value.startsWith('camera:') || view3d.viewName !== '3d') select.value = view3d.viewName;
}

/** Show a section's view in the 3D window. */
function showSection(id: string): void {
  openView('3d');
  view3d.setView(`section:${id}`);
  renderViewList();
}

function renderCounts(): void {
  const p = store.project;
  const doors = p.openings.filter((o) => o.kind === 'door').length;
  const parts: [number, string][] = [
    [p.walls.length, 'walls'],
    [doors, 'doors'],
    [p.openings.length - doors, 'windows'],
    [p.slabs.length, 'slabs'],
    [p.columns.length, 'columns'],
    [p.stairs.length, 'stairs'],
    [p.components.length, 'components'],
    [p.members.filter((m) => m.role === 'beam').length, 'beams'],
    [p.members.filter((m) => m.role === 'strip').length, 'wall foundations'],
    [p.members.filter((m) => m.role !== 'beam' && m.role !== 'strip').length, 'ducts, pipes and cable runs'],
    [p.footings.length, 'footings'],
    [p.extrusions.length, 'extrusions'],
    [p.shafts.length, 'shaft openings'],
    [p.details.length, 'drafting items'],
    [p.topos.length, 'toposurfaces'],
    [p.sections.length, 'sections'],
    [p.railings.length, 'railings'],
    [p.ramps.length, 'ramps'],
    [p.rooms.length, 'rooms'],
    [p.grids.length, 'grids'],
    [p.dimensions.length + p.texts.length + p.tags.length, 'annotations'],
  ];
  $('counts').textContent = parts.filter(([n]) => n).map(([n, name]) => `${n} ${name}`).join(' · ') || 'Empty model';
}

function render(): void {
  if (document.activeElement !== nameInput) nameInput.value = store.project.name;
  $<HTMLButtonElement>('undo').disabled = !store.canUndo;
  $<HTMLButtonElement>('redo').disabled = !store.canRedo;
  renderViews();
  renderBrowser();
  renderProps();
  renderPieces();
  renderCounts();
  renderViewList();
  renderPhaseList();
  for (const b of modifyButtons) b.disabled = !store.selection;
}

$('core-version').textContent = `Rust core ${coreVersion}`;
store.subscribe(render);
render();
view3d.onPiece = (index) => {
  view3d.showPiece(index);
  renderPieces({ index, alone: false });
};
plan.setTool('select');
plan.fit();
view3d.fit();
void keptFiled().then((data) => {
  if (!data) return;
  showFiled(data, false);
  view3d.fit();
});

// For debugging from the browser console in development.
// The AI link: follow the MCP server on this machine while the switch in the status bar is on.
const aiLink = startLive(
  {
    project: () => store.project,
    load: (raw) => store.load(parseProject(raw)),
    subscribe: (fn) => store.subscribe(fn),
    agent: (tool, looks) => agentAtWork(tool, looks),
  },
  $('live-link'),
);

// Light and dark: the plan and what is drawn over it are painted again in the other colours.
const showTheme = (): void => {
  $('theme').title = isDark() ? 'Light mode' : 'Dark mode';
  $('theme').setAttribute('aria-pressed', String(isDark()));
  view.changed();
};
$('theme').addEventListener('click', () => setTheme(isDark() ? 'light' : 'dark'));
onTheme(showTheme);
showTheme();

// The organisation server, when the editor was opened from one: its setup, signing in, and the project the
// address names. Opened any other way, none of this shows.
function showServer(): void {
  const state = server();
  const teams = state?.mode === 'organisation' && !!state.me;
  // With a server, Open and Save are about it; the ones for files are in the File menu.
  $('menu-open-file').hidden = $('menu-save-file').hidden = !state?.me;
  $('open').title = state?.me ? 'Open a project from the server' : 'Open project';
  $('save').title = state?.me ? 'Save on the server (it also saves as you work)' : 'Save project';
  $('share').hidden = $('collaborate').hidden = !(teams && together.project);
  $('live-link').hidden = !!state;
  $('collaborate').textContent = together.live ? 'Collaborating' : 'Collaborate';
  $('collaborate').classList.toggle('on', together.live);
  $('collaborate').classList.toggle('asked', together.requests.length > 0);
  const here = $('people-here');
  // One mark a person, however many windows they have open.
  const people = [...new Map(together.people.map((p) => [p.email, p])).values()];
  here.hidden = people.length < 2;
  here.replaceChildren(...people.slice(0, 5).map((p) => badge(p.name, p.email)), ...(people.length > 5 ? [`+${people.length - 5}`] : []));
}
async function enter(message = ''): Promise<void> {
  const state = server();
  if (state?.mode === 'organisation' && !state.me?.name) await openSignIn(message);
  showServer();
  const wanted = new URLSearchParams(location.search).get('project');
  if (!wanted) return openProjects(store, together, status, emptyProject, toServer);
  try {
    await together.open(wanted);
    status(`Opened "${store.project.name}". Changes are saved as you make them.`);
  } catch (err) {
    status((err as Error).message, true);
    openProjects(store, together, status, emptyProject, toServer);
  }
}
/** The sign-in has ended: ask again, then come back to the same project. */
let asking = false;
async function signedOut(): Promise<void> {
  if (asking) return;
  asking = true;
  const id = together.project?.id;
  together.leave();
  if (id) history.replaceState(null, '', `${location.pathname}?project=${id}`);
  await refreshStatus();
  await enter('Your sign-in has ended. Sign in again to go on.');
  asking = false;
}
async function signOut(everywhere: boolean): Promise<void> {
  await post('logout', { everywhere });
  location.href = location.pathname;
}
together.subscribe(() => {
  showServer();
  renderProps();
});
$('share').addEventListener('click', () => together.project && void openShare(together.project.id, status).catch((err) => status((err as Error).message, true)));
$('collaborate').addEventListener('click', () => openCollaborate(store, together));
$('people-here').addEventListener('click', () => openCollaborate(store, together));
$('open-settings').addEventListener('click', () => openSettings(store, together, signOut));
void refreshStatus().then(async (state) => {
  if (!state) return showServer();
  // The AI link is for an AI client on this computer without a server; here clients come through the server.
  if (aiLink.on) aiLink.set(false);
  if (!state.mode) await openSetup();
  await enter();
});

if ((import.meta as unknown as { env?: { DEV?: boolean } }).env?.DEV) {
  Object.assign(window, { bim: { workshare, checkOuts, store, plan, view3d, view, openRvt, openIfc, importIfcFile, importRvtFile, openCloud, runGraph, readGraph, showPlanView, loadGroupFile, openDxf, openPdf, toIfc, parseProject } });
}
