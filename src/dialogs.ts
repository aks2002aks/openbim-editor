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
import { newId, Project, Store, syncTypeThickness } from './model';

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

/** How many elements and type layers use a material. */
function uses(p: Project, id: string): { elements: number; layers: number } {
  const lists = [p.walls, p.slabs, p.columns, p.stairs, p.ramps, p.railings, p.components] as { materialId?: string }[][];
  return {
    elements: lists.reduce((sum, list) => sum + list.filter((x) => x.materialId === id).length, 0),
    layers: p.types.reduce((sum, t) => sum + t.layers.filter((l) => l.materialId === id).length, 0),
  };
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
    store.edit((p) => {
      const m = p.materials.find((x) => x.id === current);
      if (m) apply(m);
    });
    render();
  };

  const add = (from?: Material) => {
    const id = newId('material');
    const base: Material = from
      ? { ...from, id, name: `${from.name} copy` }
      : { id, name: 'New material', category: 'Miscellaneous', description: '', manufacturer: '', model: '', cost: 0, url: '', color: 0xcccccc, transparency: 0, surfacePattern: 'none', cutPattern: 'solid', density: 1000, conductivity: 1 };
    store.edit((p) => p.materials.push(base));
    current = id;
    render();
  };

  const remove = () => {
    const p = store.project;
    const m = p.materials.find((x) => x.id === current);
    if (!m) return;
    const used = uses(p, current);
    if (used.layers) return say(`${m.name} is a layer of ${used.layers === 1 ? 'a wall or floor type' : `${used.layers} type layers`}. Change those layers before deleting it.`, true);
    if (p.materials.length === 1) return say('A project needs at least one material.', true);
    store.edit((q) => {
      q.materials = q.materials.filter((x) => x.id !== current);
      // Elements painted with it go back to their type's material.
      for (const listed of [q.walls, q.slabs, q.columns, q.stairs, q.ramps, q.railings, q.components] as { materialId?: string }[][]) {
        for (const item of listed) if (item.materialId === current) delete item.materialId;
      }
    });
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
    const used = uses(store.project, m.id);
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

  const change = (apply: (t: AssemblyType, p: Project) => void) => {
    store.edit((p) => {
      const t = p.types.find((x) => x.id === current);
      if (!t) return;
      apply(t, p);
      syncTypeThickness(p, t.id);
    });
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
    const inUse =
      type.kind === 'wall'
        ? p.walls.filter((w) => (w.type ?? p.types.find((t) => t.kind === 'wall')?.id) === type.id).length
        : p.slabs.filter((s) => s.type === type.id).length;
    const duplicate = el('button', { textContent: 'Duplicate' });
    duplicate.addEventListener('click', () => {
      const id = newId('type');
      store.edit((q) => q.types.push({ ...structuredClone(type), id, name: `${type.name} 2` }));
      current = id;
      render();
    });
    const remove = el('button', { textContent: 'Delete', class: 'danger-text' });
    remove.addEventListener('click', () => {
      if (inUse) return say(`${type.name} is used by ${inUse} element${inUse === 1 ? '' : 's'}. Change their type first.`, true);
      if (p.types.filter((t) => t.kind === type.kind).length === 1) return say(`A project needs at least one ${type.kind} type.`, true);
      store.edit((q) => (q.types = q.types.filter((t) => t.id !== type.id)));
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
      change((t, q) => t.layers.push({ function: 'Finish 2', materialId: q.materials[0].id, thickness: 0.0125, core: false })),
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
