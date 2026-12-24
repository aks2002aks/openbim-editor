/** The Material Browser and the Edit Assembly dialog. */

import {
  AssemblyType,
  LAYER_FUNCTIONS,
  Material,
  MATERIAL_CATEGORIES,
  PATTERNS,
  typeThickness,
  WALL_FUNCTIONS,
} from './library';
import { newId, OpeningKind, OpeningType, Phase, SelectionKind, Store } from './model';
import { CATEGORIES, CATEGORIES_3D, ViewSettings } from './visibility';

type Say = (message: string, isError?: boolean) => void;

const el = <K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> & { class?: string } = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] => {
  const node = document.createElement(tag);
  const { class: className, ...rest } = props;
  Object.assign(node, rest);
  if (className) node.className = className;
  node.append(...children);
  return node;
};

const hex = (color: number): string => `#${color.toString(16).padStart(6, '0')}`;

/** A modal dialog with a title bar and a Close button, removed from the page when it closes. */
function dialog(title: string, wide: boolean): { box: HTMLDialogElement; body: HTMLElement; foot: HTMLElement } {
  const body = el('div', { class: 'dialog-body' });
  const foot = el('div', { class: 'dialog-foot' });
  const close = el('button', { textContent: 'Close' });
  const box = el('dialog', { class: wide ? 'dialog wide' : 'dialog' }, el('h2', { textContent: title }), body, el('div', { class: 'dialog-bar' }, foot, close));
  close.addEventListener('click', () => box.close());
  box.addEventListener('close', () => box.remove());
  document.body.append(box);
  box.showModal();
  return { box, body, foot };
}

/** A labelled field. `input` is any form control. */
const field = (label: string, input: HTMLElement): HTMLElement => el('label', { class: 'field' }, label, input);

function select(options: readonly (string | [string, string])[], value: string, onChange: (value: string) => void): HTMLSelectElement {
  const node = el('select');
  for (const option of options) {
    const [v, text] = typeof option === 'string' ? [option, option] : option;
    node.append(new Option(text, v));
  }
  node.value = value;
  node.addEventListener('change', () => onChange(node.value));
  return node;
}

export function openMaterialBrowser(store: Store, say: Say, startAt?: string): void {
  const { body, foot } = dialog('Material Browser', true);
  let current = startAt ?? store.project.materials[0]?.id ?? '';
  let tab: 'Identity' | 'Graphics' | 'Physical' | 'Thermal' = 'Identity';
  let query = '';
  let category = 'All';

  const search = el('input', { type: 'search', placeholder: 'Search materials' });
  search.setAttribute('aria-label', 'Search materials');
  search.addEventListener('input', () => {
    query = search.value.trim().toLowerCase();
    renderList();
  });
  const categories = select(['All', ...MATERIAL_CATEGORIES], category, (v) => {
    category = v;
    renderList();
  });
  categories.setAttribute('aria-label', 'Material category');
  const list = el('div', { class: 'swatches' });
  const editor = el('div', { class: 'material-editor' });

  const change = (apply: (m: Material) => void) => {
    const m = store.project.materials.find((x) => x.id === current);
    if (!m) return;
    const next = structuredClone(m);
    apply(next);
    store.putMaterial(next);
    render();
  };

  const add = (from?: Material) => {
    const id = newId('material');
    const base: Material = from
      ? { ...from, id, name: `${from.name} copy` }
      : { id, name: 'New material', category: 'Miscellaneous', description: '', manufacturer: '', model: '', cost: 0, url: '', color: 0xcccccc, transparency: 0, surfacePattern: 'none', cutPattern: 'solid', density: 1000, conductivity: 1 };
    store.putMaterial(base);
    current = id;
    render();
  };

  const remove = () => {
    const m = store.project.materials.find((x) => x.id === current);
    if (!m) return;
    try {
      // The core refuses while a type is made of it, or if it is the last one.
      store.deleteMaterial(current);
    } catch (err) {
      return say((err as Error).message, true);
    }
    current = store.project.materials[0].id;
    say(`Deleted ${m.name}.`);
    render();
  };

  const buttons = el(
    'div',
    { class: 'row' },
    el('button', { textContent: 'New', onclick: () => add() }),
    el('button', { textContent: 'Duplicate', onclick: () => add(store.project.materials.find((x) => x.id === current)) }),
    el('button', { textContent: 'Delete', class: 'danger-text', onclick: remove }),
  );
  body.append(el('div', { class: 'material-list' }, search, categories, list, buttons), editor);

  function renderList(): void {
    const shown = store.project.materials.filter(
      (m) => (category === 'All' || m.category === category) && (!query || m.name.toLowerCase().includes(query)),
    );
    list.replaceChildren(
      ...shown.map((m) => {
        const swatch = el('span', { class: 'swatch-dot' });
        swatch.style.background = hex(m.color);
        swatch.style.opacity = String(1 - Math.min(m.transparency, 80) / 100);
        const button = el('button', {}, swatch, el('span', { textContent: m.name }), el('small', { textContent: m.category }));
        button.setAttribute('aria-pressed', String(m.id === current));
        button.addEventListener('click', () => {
          current = m.id;
          render();
        });
        return button;
      }),
    );
    if (!shown.length) list.append(el('div', { class: 'empty', textContent: 'No materials match.' }));
  }

  function renderEditor(): void {
    const m = store.project.materials.find((x) => x.id === current);
    if (!m) return editor.replaceChildren(el('div', { class: 'empty', textContent: 'Choose a material.' }));
    const text = (key: 'name' | 'description' | 'manufacturer' | 'model' | 'url', required = false) => {
      const input = el('input', { value: m[key] });
      input.addEventListener('change', () => {
        const value = input.value.trim();
        if (required && !value) {
          input.value = m[key];
          return say('A material needs a name.', true);
        }
        change((x) => (x[key] = value));
      });
      return input;
    };
    const number = (key: 'cost' | 'transparency' | 'density' | 'conductivity', min: number, max: number, step: string) => {
      const input = el('input', { type: 'number', value: String(m[key]), step });
      input.addEventListener('change', () => {
        const value = Number(input.value);
        if (input.value === '' || !Number.isFinite(value) || value < min || value > max) {
          input.value = String(m[key]);
          return say(`Enter a number from ${min} to ${max}.`, true);
        }
        change((x) => (x[key] = value));
      });
      return input;
    };
    const tabs = el('div', { class: 'tabs small' });
    for (const name of ['Identity', 'Graphics', 'Physical', 'Thermal'] as const) {
      const b = el('button', { textContent: name });
      b.setAttribute('aria-selected', String(name === tab));
      b.addEventListener('click', () => {
        tab = name;
        renderEditor();
      });
      tabs.append(b);
    }
    const fields: HTMLElement[] = [];
    if (tab === 'Identity') {
      fields.push(
        field('Name', text('name', true)),
        field('Category', select(MATERIAL_CATEGORIES, m.category, (v) => change((x) => (x.category = v)))),
        field('Description', text('description')),
        field('Manufacturer', text('manufacturer')),
        field('Model', text('model')),
        field('Cost per m³', number('cost', 0, 1e9, '1')),
        field('URL', text('url')),
      );
    } else if (tab === 'Graphics') {
      const colour = el('input', { type: 'color', value: hex(m.color) });
      colour.addEventListener('change', () => change((x) => (x.color = parseInt(colour.value.slice(1), 16))));
      fields.push(
        field('Shading colour', colour),
        field('Transparency (%)', number('transparency', 0, 100, '5')),
        field('Surface pattern', select(PATTERNS, m.surfacePattern, (v) => change((x) => (x.surfacePattern = v as Material['surfacePattern'])))),
        field('Cut pattern', select(PATTERNS, m.cutPattern, (v) => change((x) => (x.cutPattern = v as Material['cutPattern'])))),
        el('p', { class: 'note', textContent: 'The cut pattern hatches walls in plan. The colour and transparency shade the 3D view.' }),
      );
    } else if (tab === 'Physical') {
      fields.push(
        field('Density (kg/m³)', number('density', 0, 30000, '10')),
        el('p', { class: 'note', textContent: 'Density gives the mass column of the Materials schedule.' }),
      );
    } else {
      fields.push(
        field('Thermal conductivity (W/m·K)', number('conductivity', 0.001, 500, '0.01')),
        el('p', { class: 'note', textContent: `A 100 mm layer has a thermal resistance of ${(0.1 / m.conductivity).toFixed(2)} m²·K/W.` }),
      );
    }
    editor.replaceChildren(tabs, ...fields);
    const used = store.materialUses(m.id);
    foot.textContent = `Used by ${used.elements} painted element${used.elements === 1 ? '' : 's'} and ${used.layers} type layer${used.layers === 1 ? '' : 's'}.`;
  }

  function render(): void {
    renderList();
    renderEditor();
  }
  render();
}

export function openAssemblyEditor(store: Store, say: Say, startAt?: string): void {
  const { body, foot } = dialog('Edit Assembly', true);
  body.classList.add('stack');
  let current = startAt ?? store.project.types[0]?.id ?? '';

  const change = (apply: (t: AssemblyType) => void) => {
    const t = store.project.types.find((x) => x.id === current);
    if (!t) return;
    const next = structuredClone(t);
    apply(next);
    // Walls and floors of the type take its new thickness in the core.
    store.putType(next);
    render();
  };

  function render(): void {
    const p = store.project;
    const type = p.types.find((x) => x.id === current) ?? p.types[0];
    if (!type) return;
    current = type.id;
    const typeSelect = select(
      p.types.map((t) => [t.id, `${t.kind === 'wall' ? 'Wall' : 'Floor'}: ${t.name}`] as [string, string]),
      type.id,
      (v) => {
        current = v;
        render();
      },
    );
    const name = el('input', { value: type.name });
    name.addEventListener('change', () => {
      const value = name.value.trim();
      if (!value) {
        name.value = type.name;
        return say('A type needs a name.', true);
      }
      change((t) => (t.name = value));
    });
    const inUse = store.typeUses(type.id);
    const duplicate = el('button', { textContent: 'Duplicate' });
    duplicate.addEventListener('click', () => {
      const id = newId('type');
      store.putType({ ...structuredClone(type), id, name: `${type.name} 2` });
      current = id;
      render();
    });
    const remove = el('button', { textContent: 'Delete', class: 'danger-text' });
    remove.addEventListener('click', () => {
      try {
        // The core refuses while elements use it, or if it is the last of its kind.
        store.deleteType(type.id);
      } catch (err) {
        return say((err as Error).message, true);
      }
      current = store.project.types[0].id;
      render();
    });
    const head = el('div', { class: 'grid-2' }, field('Type', typeSelect), field('Name', name));
    if (type.kind === 'wall') {
      head.append(field('Function', select(WALL_FUNCTIONS, type.function, (v) => change((t) => (t.function = v as AssemblyType['function'])))));
    }
    head.append(el('div', { class: 'row' }, duplicate, remove));

    const table = el('table');
    table.createTHead().append(
      el('tr', {}, ...['', 'Function', 'Material', 'Thickness (mm)', 'Core', ''].map((h) => el('th', { textContent: h }))),
    );
    const rows = table.createTBody();
    type.layers.forEach((layer, i) => {
      const thickness = el('input', { type: 'number', value: String(Math.round(layer.thickness * 10000) / 10), step: '1' });
      thickness.addEventListener('change', () => {
        const mm = Number(thickness.value);
        if (!(mm >= 0.5 && mm <= 3000)) {
          thickness.value = String(Math.round(layer.thickness * 10000) / 10);
          return say('A layer is from 0.5 mm to 3000 mm thick.', true);
        }
        change((t) => (t.layers[i].thickness = mm / 1000));
      });
      const core = el('input', { type: 'checkbox', checked: layer.core });
      core.setAttribute('aria-label', `Layer ${i + 1} is in the core`);
      core.addEventListener('change', () => change((t) => (t.layers[i].core = core.checked)));
      const move = (by: number, label: string, glyph: string) => {
        const b = el('button', { textContent: glyph, title: label, disabled: i + by < 0 || i + by >= type.layers.length });
        b.addEventListener('click', () =>
          change((t) => {
            [t.layers[i], t.layers[i + by]] = [t.layers[i + by], t.layers[i]];
          }),
        );
        return b;
      };
      const del = el('button', { textContent: '✕', title: 'Delete this layer', disabled: type.layers.length === 1 });
      del.addEventListener('click', () => change((t) => t.layers.splice(i, 1)));
      rows.append(
        el(
          'tr',
          { class: layer.core ? 'core' : '' },
          el('td', { textContent: String(i + 1) }),
          el('td', {}, select(LAYER_FUNCTIONS, layer.function, (v) => change((t) => (t.layers[i].function = v as (typeof LAYER_FUNCTIONS)[number])))),
          el('td', {}, select(p.materials.map((m) => [m.id, m.name] as [string, string]), layer.materialId, (v) => change((t) => (t.layers[i].materialId = v)))),
          el('td', {}, thickness),
          el('td', {}, core),
          el('td', { class: 'row' }, move(-1, 'Move this layer up', '↑'), move(1, 'Move this layer down', '↓'), del),
        ),
      );
    });
    const insert = el('button', { textContent: 'Insert layer' });
    insert.addEventListener('click', () =>
      change((t) => t.layers.push({ function: 'Finish 2', materialId: p.materials[0].id, thickness: 0.0125, core: false })),
    );
    body.replaceChildren(
      head,
      el('p', {
        class: 'note',
        textContent:
          type.kind === 'wall'
            ? 'Layers are listed from the exterior side inward. Core layers are the structural part of the wall.'
            : 'Layers are listed from the top of the floor downward. Core layers are the structural part of the floor.',
      }),
      el('div', { class: 'table' }, table),
      el('div', { class: 'row' }, insert),
    );
    foot.textContent = `Total thickness ${Math.round(typeThickness(type) * 10000) / 10} mm. Used by ${inUse} ${type.kind}${inUse === 1 ? '' : 's'}, which take this thickness.`;
  }
  render();
}

/** Visibility/Graphics: which categories the plan and the 3D view show. */
export function openVisibility(view: ViewSettings): void {
  const { body, foot } = dialog('Visibility/Graphics', false);
  body.classList.add('stack');
  const table = el('table');
  table.createTHead().append(el('tr', {}, ...['Category', 'Plan', '3D'].map((h) => el('th', { textContent: h }))));
  const rows = table.createTBody();
  const box = (hidden: Set<string>, id: string, label: string) => {
    const input = el('input', { type: 'checkbox', checked: !hidden.has(id) });
    input.setAttribute('aria-label', label);
    input.addEventListener('change', () => {
      if (input.checked) hidden.delete(id);
      else hidden.add(id);
      view.changed();
      count();
    });
    return input;
  };
  for (const [id, name] of CATEGORIES) {
    rows.append(
      el(
        'tr',
        {},
        el('td', { textContent: name }),
        el('td', {}, box(view.planHidden, id, `${name} in plan`)),
        el('td', {}, CATEGORIES_3D.has(id) ? box(view.view3dHidden, id, `${name} in 3D`) : ''),
      ),
    );
  }
  const all = el('button', { textContent: 'Show all' });
  all.addEventListener('click', () => {
    view.planHidden.clear();
    view.view3dHidden.clear();
    view.changed();
    for (const input of table.querySelectorAll('input')) input.checked = true;
    count();
  });
  body.append(
    el('p', { class: 'note', textContent: 'Unticked categories are not drawn and cannot be picked in that view. They stay in the model, the schedules and the exports.' }),
    el('div', { class: 'table' }, table),
    el('div', { class: 'row' }, all),
  );
  function count(): void {
    const off = view.planHidden.size + view.view3dHidden.size;
    foot.textContent = off ? `${off} categor${off === 1 ? 'y is' : 'ies are'} turned off.` : 'Everything is shown.';
  }
  count();
}

/** Phases: the stages of the project's life, in order. */
export function openPhases(store: Store, say: Say): void {
  const { body, foot } = dialog('Phases', false);
  body.classList.add('stack');
  const put = (phases: Phase[]) => {
    try {
      store.putPhases(phases);
    } catch (err) {
      say((err as Error).message, true);
    }
    render();
  };
  function render(): void {
    const phases = store.project.phases;
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['', 'Name', ''].map((h) => el('th', { textContent: h }))));
    const rows = table.createTBody();
    phases.forEach((phase, i) => {
      const name = el('input', { value: phase.name });
      name.setAttribute('aria-label', `Name of phase ${i + 1}`);
      name.addEventListener('change', () => put(phases.map((p) => (p.id === phase.id ? { ...p, name: name.value.trim() } : p))));
      const move = (by: number, title: string, glyph: string) => {
        const b = el('button', { textContent: glyph, title, disabled: i + by < 0 || i + by >= phases.length });
        b.addEventListener('click', () => {
          const next = [...phases];
          [next[i], next[i + by]] = [next[i + by], next[i]];
          put(next);
        });
        return b;
      };
      const del = el('button', { textContent: '✕', title: 'Delete this phase', disabled: phases.length === 1 });
      del.addEventListener('click', () => put(phases.filter((p) => p.id !== phase.id)));
      rows.append(
        el('tr', {}, el('td', { textContent: String(i + 1) }), el('td', {}, name), el('td', { class: 'row' }, move(-1, 'Earlier', '↑'), move(1, 'Later', '↓'), del)),
      );
    });
    const add = el('button', { textContent: 'Add phase' });
    add.addEventListener('click', () => put([...phases, { id: newId('phase'), name: `Phase ${phases.length + 1}` }]));
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'Phases run from the earliest to the latest. Each element is created in a phase and may be demolished in a later one; set that in Properties, and pick the phase a view looks at from the plan window.' }),
      el('div', { class: 'table' }, table),
      el('div', { class: 'row' }, add),
    );
    const phased = Object.keys(store.project.phasing ?? {}).length;
    foot.textContent = `${phased} element${phased === 1 ? ' has' : 's have'} phasing other than "created in the first phase".`;
  }
  render();
}

/** Door and window types: the sizes and ways of opening the project offers. */
export function openOpeningTypes(store: Store, say: Say, kind: OpeningKind = 'door'): void {
  const { body, foot } = dialog('Door and window types', true);
  body.classList.add('stack');
  let showing: OpeningKind = kind;
  const attempt = (change: () => void) => {
    try {
      change();
    } catch (err) {
      say((err as Error).message, true);
      foot.textContent = (err as Error).message;
    }
    render();
  };
  const STYLES: [string, string][] = [['swing', 'Swing'], ['sliding', 'Sliding'], ['fixed', 'Fixed']];
  function render(): void {
    const types = store.project.openingTypes.filter((t) => t.kind === showing);
    const uses = (id: string) => store.project.openings.filter((o) => o.kind === showing && (o.type ?? types[0]?.id) === id).length;
    const tabs = el('div', { class: 'row' });
    for (const [value, text] of [['door', 'Doors'], ['window', 'Windows']] as [OpeningKind, string][]) {
      const b = el('button', { textContent: text, class: value === showing ? 'on' : '' });
      b.setAttribute('aria-pressed', String(value === showing));
      b.addEventListener('click', () => {
        showing = value;
        render();
      });
      tabs.append(b);
    }
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Name', 'Width', 'Height', 'Sill', 'Leaves', 'Opens', 'Used', ''].map((h) => el('th', { textContent: h }))));
    const rows = table.createTBody();
    for (const type of types) {
      const put = (change: Partial<OpeningType>) => attempt(() => store.putOpeningType({ ...type, ...change }));
      const name = el('input', { value: type.name });
      name.setAttribute('aria-label', 'Name');
      name.addEventListener('change', () => put({ name: name.value.trim() }));
      const size = (label: string, key: 'width' | 'height' | 'sill') => {
        const input = el('input', { type: 'number', value: String(Math.round(type[key] * 1000)), step: '50', min: '0' });
        input.setAttribute('aria-label', `${label} of ${type.name} in millimetres`);
        input.style.width = '5.5em';
        input.addEventListener('change', () => put({ [key]: Number(input.value) / 1000 }));
        return input;
      };
      const select = (label: string, options: [string, string][], value: string, apply: (v: string) => void) => {
        const s = el('select');
        s.setAttribute('aria-label', `${label} of ${type.name}`);
        s.append(...options.map(([v, t]) => new Option(t, v)));
        s.value = value;
        s.addEventListener('change', () => apply(s.value));
        return s;
      };
      const used = uses(type.id);
      const del = el('button', { textContent: '✕', title: used ? 'In use: change those first' : 'Delete this type', disabled: used > 0 || types.length === 1 });
      del.addEventListener('click', () => attempt(() => store.deleteOpeningType(type.id)));
      const copy = el('button', { textContent: 'Duplicate', title: 'Make a copy to change' });
      copy.addEventListener('click', () => attempt(() => store.putOpeningType({ ...type, id: newId(showing), name: `${type.name} copy` })));
      rows.append(
        el(
          'tr',
          {},
          el('td', {}, name),
          el('td', {}, size('Width', 'width')),
          el('td', {}, size('Height', 'height')),
          el('td', {}, size('Sill', 'sill')),
          el('td', {}, select('Leaves', [['1', 'One'], ['2', 'Two']], String(type.leaves), (v) => put({ leaves: Number(v) }))),
          el('td', {}, select('How it opens', STYLES, type.style, (v) => put({ style: v as OpeningType['style'] }))),
          el('td', { textContent: String(used) }),
          el('td', { class: 'row' }, copy, del),
        ),
      );
    }
    const add = el('button', { textContent: showing === 'door' ? 'New door type' : 'New window type' });
    add.addEventListener('click', () =>
      attempt(() =>
        store.putOpeningType(
          showing === 'door'
            ? { id: newId('door'), kind: 'door', name: 'New door', width: 0.9, height: 2.1, sill: 0, leaves: 1, style: 'swing' }
            : { id: newId('window'), kind: 'window', name: 'New window', width: 1.2, height: 1.2, sill: 0.9, leaves: 1, style: 'fixed' },
        ),
      ),
    );
    body.replaceChildren(
      tabs,
      el('p', { class: 'note', textContent: 'Sizes are in millimetres. Changing a type resizes every door or window of that type. The first type in the list is what the tool places unless another is chosen.' }),
      el('div', { class: 'table' }, table),
      el('div', { class: 'row' }, add),
    );
    if (!foot.textContent) foot.textContent = `${types.length} ${showing} types in this project.`;
  }
  render();
  foot.textContent = '';
  render();
}

/** One element's box in the 3D scene. */
interface Solid {
  kind: SelectionKind;
  id: string;
  group: 'services' | 'structure' | 'walls' | 'floors' | 'other';
  min: [number, number, number];
  max: [number, number, number];
}

/**
 * Interference check: the elements of two groups whose boxes overlap.
 * Boxes are square to the axes, so an element that runs at an angle is tested by the box around it.
 */
export function openClashCheck(store: Store, say: Say): void {
  const { body, foot } = dialog('Interference check', true);
  body.classList.add('stack');
  const GROUPS: [Solid['group'], string][] = [['services', 'Ducts and pipes'], ['structure', 'Beams, columns and footings'], ['walls', 'Walls'], ['floors', 'Floors, roofs and ceilings'], ['other', 'Stairs, ramps, components']];
  const pick = (label: string, value: Solid['group']) => {
    const s = el('select');
    s.setAttribute('aria-label', label);
    s.append(...GROUPS.map(([v, t]) => new Option(t, v)));
    s.value = value;
    s.addEventListener('change', run);
    return s;
  };
  const first = pick('First group', 'services');
  const second = pick('Second group', 'structure');
  const results = el('div', { class: 'table' });
  body.append(
    el('p', { class: 'note', textContent: 'Finds elements of one group that run into elements of another, by the boxes around them: an element at an angle can be reported when it only passes close. Click a row to select the pair.' }),
    el('div', { class: 'row' }, first, ' against ', second),
    results,
  );

  function solids(): Solid[] {
    const { positions, items } = store.scene();
    const byId = new Map<string, Solid>();
    for (const item of items) {
      if (item.kind === 'opening' || item.role === 'void') continue;
      const group: Solid['group'] =
        item.kind === 'member' ? (item.role === 'service' ? 'services' : 'structure')
        : item.kind === 'column' || item.kind === 'footing' ? 'structure'
        : item.kind === 'wall' ? 'walls'
        : item.kind === 'slab' ? 'floors'
        : 'other';
      const solid = byId.get(item.id) ?? { kind: item.kind, id: item.id, group, min: [Infinity, Infinity, Infinity], max: [-Infinity, -Infinity, -Infinity] };
      for (let v = item.start; v < item.start + item.count; v++) {
        for (let a = 0; a < 3; a++) {
          solid.min[a] = Math.min(solid.min[a], positions[v * 3 + a]);
          solid.max[a] = Math.max(solid.max[a], positions[v * 3 + a]);
        }
      }
      byId.set(item.id, solid);
    }
    return [...byId.values()];
  }

  function run(): void {
    const all = solids();
    const [as, bs] = [all.filter((s) => s.group === first.value), all.filter((s) => s.group === second.value)];
    // Touching does not count: they must overlap by more than a centimetre every way.
    const overlap = (a: Solid, b: Solid) => [0, 1, 2].every((k) => Math.min(a.max[k], b.max[k]) - Math.max(a.min[k], b.min[k]) > 0.01);
    const seen = new Set<string>();
    const clashes: [Solid, Solid][] = [];
    for (const a of as) {
      for (const b of bs) {
        const key = [a.id, b.id].sort().join('|');
        if (a.id === b.id || seen.has(key) || !overlap(a, b)) continue;
        seen.add(key);
        clashes.push([a, b]);
      }
    }
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['', 'First', 'Second', 'At height (mm)'].map((h) => el('th', { textContent: h }))));
    const rows = table.createTBody();
    clashes.forEach(([a, b], i) => {
      const name = (s: Solid) => store.label({ kind: s.kind, id: s.id }) ?? s.kind;
      const tr = el('tr', {}, el('td', { textContent: String(i + 1) }), el('td', { class: 'text', textContent: name(a) }), el('td', { class: 'text', textContent: name(b) }), el('td', { textContent: String(Math.round(Math.max(a.min[1], b.min[1]) * 1000)) }));
      tr.style.cursor = 'pointer';
      tr.title = 'Select these two elements';
      tr.addEventListener('click', () => {
        store.selectMany([{ kind: a.kind, id: a.id }, { kind: b.kind, id: b.id }]);
        say(`Selected ${name(a)} and ${name(b)}.`);
      });
      rows.append(tr);
    });
    results.replaceChildren(clashes.length ? table : el('div', { class: 'empty', textContent: 'No interferences between these two groups.' }));
    foot.textContent = `${clashes.length} interference${clashes.length === 1 ? '' : 's'} among ${as.length} and ${bs.length} elements.`;
  }
  run();
}
