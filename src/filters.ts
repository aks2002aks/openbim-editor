/**
 * View filters: rules that colour elements in the views by what they are, such as every wall thicker than
 * 200 mm, or every component whose mark holds a word. Kept in this browser, like view templates.
 */
import type { Project } from './model';
import type { ViewSettings } from './visibility';

/** One rule: elements of a kind whose field compares so with a value are drawn in a colour. */
export interface Filter {
  /** The project list the rule looks in: 'walls', 'slabs', 'columns' and so on. */
  list: string;
  field: string;
  op: '=' | '≠' | '>' | '<' | 'contains';
  value: string;
  colour: string;
  on: boolean;
  /** Hide what fits instead of colouring it. */
  hide?: boolean;
  /** Draw what fits with dashed or heavy lines in plan. */
  line?: '' | 'dashed' | 'heavy';
}

/** What can be filtered, with the fields worth asking about. Lengths are compared in millimetres. */
export const FILTERABLE: [list: string, name: string, fields: string[]][] = [
  ['walls', 'Walls', ['thickness', 'height', 'length', 'type', 'structural', 'materialId']],
  ['openings', 'Doors and windows', ['kind', 'width', 'height', 'sill', 'type']],
  ['slabs', 'Floors, roofs and ceilings', ['kind', 'thickness', 'pitch', 'type', 'materialId']],
  ['columns', 'Columns', ['width', 'depth', 'height', 'materialId']],
  ['members', 'Beams, ducts and pipes', ['role', 'width', 'depth', 'offset', 'length', 'materialId']],
  ['components', 'Components', ['family', 'mark', 'manufacturer', 'model', 'width', 'depth', 'height']],
  ['rooms', 'Rooms', ['name', 'department']],
  ['stairs', 'Stairs', ['width', 'shape', 'length']],
];
const LENGTHS = new Set(['thickness', 'height', 'length', 'width', 'depth', 'sill', 'offset']);

/** An element's value for a field: lengths in millimetres, a line's length worked out. */
function valueOf(item: Record<string, unknown>, field: string): string | number | undefined {
  if (field === 'length') {
    const [ax, ay, bx, by] = [item.ax, item.ay, item.bx, item.by].map(Number);
    return Number.isFinite(ax + ay + bx + by) ? Math.round(Math.hypot(bx - ax, by - ay) * 1000) : undefined;
  }
  const raw = item[field];
  if (typeof raw === 'number') return LENGTHS.has(field) ? Math.round(raw * 1000) : raw;
  return typeof raw === 'string' ? raw : undefined;
}

/** The colour each element takes from the rules that are on, or 'hide' where a rule hides it; a later rule wins over an earlier one. */
export function filterColours(project: Project, filters: Filter[]): Map<string, string> {
  const out = new Map<string, string>();
  for (const f of filters.filter((f) => f.on && f.value.trim() !== '')) {
    const list = (project as unknown as Record<string, unknown>)[f.list];
    if (!Array.isArray(list)) continue;
    const wanted = f.value.trim();
    for (const item of list as Record<string, unknown>[]) {
      const have = valueOf(item, f.field);
      const [a, b] = [Number(have), Number(wanted)];
      const numbers = typeof have === 'number' && Number.isFinite(b);
      const text = String(have ?? '').toLowerCase();
      const fits =
        f.op === 'contains' ? text.includes(wanted.toLowerCase())
        : f.op === '>' ? numbers && a > b
        : f.op === '<' ? numbers && a < b
        : f.op === '=' ? (numbers ? Math.abs(a - b) < 1e-9 : text === wanted.toLowerCase())
        : numbers ? Math.abs(a - b) >= 1e-9 : text !== wanted.toLowerCase();
      if (fits && typeof item.id === 'string') out.set(item.id, f.hide ? 'hide' : f.colour);
    }
  }
  return out;
}

/** The line style each element takes from the rules that are on and set one. */
export function filterLines(project: Project, filters: Filter[]): Map<string, string> {
  const out = new Map<string, string>();
  for (const f of filters.filter((x) => x.on && x.line)) {
    for (const id of filterColours(project, [{ ...f, hide: false }]).keys()) out.set(id, f.line!);
  }
  return out;
}

const SAVED = 'web-bim-editor.filters';
export function readFilters(): Filter[] {
  try {
    const saved = JSON.parse(localStorage.getItem(SAVED) ?? '[]');
    return Array.isArray(saved) ? saved : [];
  } catch {
    return [];
  }
}

/** The filters dialog: a row a rule, each with what it looks at, the test and the colour. */
export function openFilters(view: ViewSettings, getProject: () => Project, say: (message: string, isError?: boolean) => void): void {
  let filters = readFilters();
  const box = document.createElement('dialog');
  box.className = 'dialog wide';
  const title = document.createElement('h2');
  title.textContent = 'View filters';
  const body = document.createElement('div');
  body.className = 'dialog-body stack';
  const bar = document.createElement('div');
  bar.className = 'dialog-bar';
  const foot = document.createElement('div');
  foot.className = 'dialog-foot';
  const close = document.createElement('button');
  close.textContent = 'Close';
  close.addEventListener('click', () => box.close());
  bar.append(foot, close);
  box.append(title, body, bar);
  box.addEventListener('close', () => box.remove());
  document.body.append(box);

  const apply = () => {
    try {
      localStorage.setItem(SAVED, JSON.stringify(filters));
    } catch {
      // They still hold for this session.
    }
    view.filters = filters;
    view.applyFilters(getProject());
    view.changed();
    const [coloured, hidden] = [view.filterColours.size, view.filterHidden.size];
    foot.textContent = `${coloured} element${coloured === 1 ? '' : 's'} coloured and ${hidden} hidden by the rules that are on.`;
  };
  const pick = (options: [string, string][], value: string, onChange: (v: string) => void) => {
    const s = document.createElement('select');
    s.append(...options.map(([v, text]) => new Option(text, v)));
    s.value = value;
    s.addEventListener('change', () => onChange(s.value));
    return s;
  };
  function draw(): void {
    const note = document.createElement('p');
    note.className = 'note';
    note.textContent = 'Each rule colours the elements it fits, or hides them, in the plan and in 3D. Lengths are in millimetres. A later rule wins over an earlier one, and a colour given to a single element in Properties wins over both.';
    const rows = filters.map((f, i) => {
      const row = document.createElement('div');
      row.className = 'row';
      const on = document.createElement('input');
      on.type = 'checkbox';
      on.checked = f.on;
      on.title = 'Use this rule';
      on.addEventListener('change', () => {
        f.on = on.checked;
        apply();
      });
      const fields = FILTERABLE.find(([list]) => list === f.list)?.[2] ?? [];
      const value = document.createElement('input');
      value.value = f.value;
      value.placeholder = 'value';
      value.addEventListener('change', () => {
        f.value = value.value;
        apply();
      });
      const colour = document.createElement('input');
      colour.type = 'color';
      colour.value = f.colour;
      colour.addEventListener('change', () => {
        f.colour = colour.value;
        apply();
      });
      const hide = document.createElement('label');
      const hideBox = document.createElement('input');
      hideBox.type = 'checkbox';
      hideBox.checked = !!f.hide;
      hideBox.addEventListener('change', () => {
        f.hide = hideBox.checked;
        colour.disabled = hideBox.checked;
        apply();
      });
      hide.append(hideBox, ' hide');
      hide.title = 'Leave what fits out of the views instead of colouring it';
      colour.disabled = !!f.hide;
      const remove = document.createElement('button');
      remove.textContent = 'Remove';
      remove.addEventListener('click', () => {
        filters.splice(i, 1);
        apply();
        draw();
      });
      row.append(
        on,
        pick(FILTERABLE.map(([list, name]) => [list, name]), f.list, (v) => {
          f.list = v;
          f.field = FILTERABLE.find(([list]) => list === v)![2][0];
          apply();
          draw();
        }),
        pick(fields.map((x) => [x, x]), f.field, (v) => {
          f.field = v;
          apply();
        }),
        pick((['=', '≠', '>', '<', 'contains'] as const).map((o) => [o, o]), f.op, (v) => {
          f.op = v as Filter['op'];
          apply();
        }),
        value,
        colour,
        pick([['', 'lines as drawn'], ['dashed', 'dashed lines'], ['heavy', 'heavy lines']], f.line ?? '', (v) => {
          f.line = v as Filter['line'];
          apply();
        }),
        hide,
        remove,
      );
      return row;
    });
    const add = document.createElement('button');
    add.textContent = 'Add a rule';
    add.addEventListener('click', () => {
      filters.push({ list: 'walls', field: 'thickness', op: '>', value: '200', colour: '#e4572e', on: true });
      apply();
      draw();
      say('Rule added: walls thicker than 200 mm are coloured. Change what it looks at, the test and the colour in its row.');
    });
    body.replaceChildren(note, ...rows, add);
  }
  box.showModal();
  draw();
  apply();
}
