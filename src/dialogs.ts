/** The Material Browser and the Edit Assembly dialog. */

import { trace, type RayScene } from './raytrace';
import {
  AssemblyType,
  LAYER_FUNCTIONS,
  Material,
  MATERIAL_CATEGORIES,
  PATTERNS,
  typeThickness,
  WALL_FUNCTIONS,
} from './library';
import { buildSchedule, solidsClash } from './core';
import { FamilyDef, Issue, newId, OpeningKind, OpeningType, Parameter, Phase, Project, Revision, SelectionKind, Sheet, SheetView, Store, System } from './model';
import { CATEGORIES, CATEGORIES_3D, ViewSettings } from './visibility';
import { readLink, writeLink } from './share';

type Say = (message: string, isError?: boolean) => void;

export const el = <K extends keyof HTMLElementTagNameMap>(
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
export function dialog(title: string, wide: boolean): { box: HTMLDialogElement; body: HTMLElement; foot: HTMLElement } {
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

/** Hand a text to the browser to save as a file. */
function saveText(text: string, fileName: string, type: string): void {
  const link = el('a', { href: URL.createObjectURL(new Blob([text], { type })), download: fileName });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
/** Rows as CSV, with a mark at the start so that spreadsheets read it as Unicode. */
const csv = (rows: (string | number)[][]): string => `\uFEFF${rows.map((r) => r.map((v) => (/[",\n]/.test(String(v)) ? `"${String(v).replace(/"/g, '""')}"` : String(v))).join(',')).join('\r\n')}`;

/** A labelled field. `input` is any form control. */
export const field = (label: string, input: HTMLElement): HTMLElement => el('label', { class: 'field' }, label, input);

export function select(options: readonly (string | [string, string])[], value: string, onChange: (value: string) => void): HTMLSelectElement {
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
  const libraryFile = el('input', { type: 'file', accept: '.json,application/json', hidden: true });
  libraryFile.addEventListener('change', async () => {
    const picked = libraryFile.files?.[0];
    libraryFile.value = '';
    if (!picked) return;
    let found: unknown;
    try {
      found = JSON.parse(await picked.text()).materialLibrary;
    } catch {
      found = null;
    }
    if (!Array.isArray(found)) return say(`${picked.name} is not a material library.`, true);
    // One the project has already, by id or by name, is left as it is.
    let added = 0;
    for (const m of found as { id?: string; name?: string }[]) {
      if (typeof m?.id !== 'string' || typeof m?.name !== 'string' || store.project.materials.some((x) => x.id === m.id || x.name === m.name)) continue;
      try {
        store.putMaterial(m as (typeof store.project.materials)[number]);
        added++;
      } catch {
        // One that is not a sound material is skipped; the rest still load.
      }
    }
    say(added ? `${added} material${added === 1 ? '' : 's'} added from ${picked.name}.` : `Every material in ${picked.name} is already in this project.`);
    libraryLoaded();
  });
  let libraryLoaded = (): void => undefined;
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
    // A material library: this project's materials as a file, to load into other projects.
    el('button', {
      textContent: 'Save library',
      title: 'Save every material of this project to a file, for other projects',
      onclick: () => {
        saveText(JSON.stringify({ materialLibrary: store.project.materials }, null, 2), 'materials.library.json', 'application/json');
        say(`${store.project.materials.length} materials saved to materials.library.json.`);
      },
    }),
    el('button', { textContent: 'Load library', title: 'Add the materials of a library file that this project does not have', onclick: () => libraryFile.click() }),
    libraryFile,
  );
  body.append(el('div', { class: 'material-list' }, search, categories, list, buttons), editor);
  // After a library is loaded the list shows what came in.
  libraryLoaded = () => render();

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
    const number = (key: 'cost' | 'transparency' | 'density' | 'conductivity' | 'roughness' | 'metalness', min: number, max: number, step: string) => {
      const input = el('input', { type: 'number', value: String(m[key] ?? (key === 'roughness' ? 0.9 : 0)), step });
      input.addEventListener('change', () => {
        const value = Number(input.value);
        if (input.value === '' || !Number.isFinite(value) || value < min || value > max) {
          input.value = String(m[key] ?? 0);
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
        (() => {
          // A picture of the surface: a small image, laid by the metre on everything of this material in 3D.
          const pick = el('input', { type: 'file', accept: 'image/png,image/jpeg,image/webp', hidden: true });
          const choose = el('button', { textContent: m.texture ? 'Change picture' : 'Choose a picture', title: 'An image of the surface, up to 400 KB; a metre of it covers a metre of surface' });
          choose.addEventListener('click', () => pick.click());
          const clear = el('button', { textContent: 'Remove', disabled: !m.texture });
          clear.addEventListener('click', () => change((x) => delete x.texture));
          pick.addEventListener('change', () => {
            const file = pick.files?.[0];
            if (!file) return;
            if (file.size > 400_000) return say('That picture is over 400 KB: it is kept inside the project file, so use a smaller one.', true);
            const reader = new FileReader();
            reader.onload = () => change((x) => (x.texture = String(reader.result)));
            reader.readAsDataURL(file);
          });
          const row = el('div', { class: 'row' }, choose, clear, pick);
          if (m.texture) row.prepend(el('img', { src: m.texture, alt: 'Surface picture', width: 32, height: 32 }));
          return field('Surface picture', row);
        })(),
        field('Roughness (0 smooth to 1 matt)', number('roughness', 0, 1, '0.05')),
        field('Metal (0 to 1)', number('metalness', 0, 1, '0.05')),
        el('p', { class: 'note', textContent: 'The cut pattern hatches walls in plan. The colour and transparency shade the 3D view; roughness and metal set how it takes the light, best seen in the Realistic style.' }),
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
  const STYLES: [string, string][] = [['swing', 'Swing'], ['sliding', 'Sliding'], ['fixed', 'Fixed'], ['void', 'Empty opening']];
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
  /** Its triangles, a run of corners for each part of it. */
  parts: Float32Array[];
}

/**
 * Interference check: the elements of two groups that run into each other.
 * The boxes round them are compared first; those that overlap are then tested on their real shapes.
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
  // How far two elements must run into each other to count, and the list as a file.
  const tolerance = el('input', { type: 'number', min: '0', max: '500', step: '1', value: '5', title: 'Elements that overlap by no more than this are not reported' });
  tolerance.style.width = '60px';
  tolerance.addEventListener('change', run);
  let found: (string | number)[][] = [];
  const report = el('button', { textContent: 'Save report', title: 'Save this list as a CSV file' });
  report.addEventListener('click', () => {
    saveText(csv([['#', 'First', 'Second', 'At height (mm)'], ...found]), 'interference-report.csv', 'text/csv');
    say(`Interference report saved: ${found.length} row${found.length === 1 ? '' : 's'}.`);
  });
  body.append(
    el('p', { class: 'note', textContent: 'Finds elements of one group that run into elements of another, on their real shapes: one passing through the other, or lying inside it. Elements that only touch are not reported. Click a row to select the pair.' }),
    el('div', { class: 'row' }, first, ' against ', second, ' overlapping by more than ', tolerance, ' mm ', report),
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
      const solid = byId.get(item.id) ?? { kind: item.kind, id: item.id, group, min: [Infinity, Infinity, Infinity], max: [-Infinity, -Infinity, -Infinity], parts: [] };
      // Its own body only: joints, bolts and other fine parts are left out of the test.
      if (item.role !== 'mullion' && item.role !== 'rebar') solid.parts.push(positions.subarray(item.start * 3, (item.start + item.count) * 3));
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
    const overlap = (a: Solid, b: Solid) => [0, 1, 2].every((k) => Math.min(a.max[k], b.max[k]) - Math.max(a.min[k], b.min[k]) > Math.max(0.001, Number(tolerance.value) / 1000 || 0));
    const clear = Math.max(0, Number(tolerance.value) || 0) / 1000;
    const seen = new Set<string>();
    const shapes = new Map<string, Float32Array>();
    // An element's triangles, all its parts together.
    const shape = (s: Solid): Float32Array => {
      let made = shapes.get(s.id);
      if (!made) {
        made = new Float32Array(s.parts.reduce((n, p) => n + p.length, 0));
        let at = 0;
        for (const p of s.parts) {
          made.set(p, at);
          at += p.length;
        }
        shapes.set(s.id, made);
      }
      return made;
    };
    const clashes: [Solid, Solid][] = [];
    for (const a of as) {
      for (const b of bs) {
        const key = [a.id, b.id].sort().join('|');
        if (a.id === b.id || seen.has(key) || !overlap(a, b) || !solidsClash(shape(a), shape(b), clear)) continue;
        seen.add(key);
        clashes.push([a, b]);
      }
    }
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['', 'First', 'Second', 'At height (mm)'].map((h) => el('th', { textContent: h }))));
    const rows = table.createTBody();
    found = [];
    report.disabled = !clashes.length;
    clashes.forEach(([a, b], i) => {
      const name = (s: Solid) => store.label({ kind: s.kind, id: s.id }) ?? s.kind;
      found.push([i + 1, name(a), name(b), Math.round(Math.max(a.min[1], b.min[1]) * 1000)]);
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

/** The schedules a sheet can hold. */
const SHEET_SCHEDULES = ['Walls', 'Doors', 'Windows', 'Rooms', 'Columns', 'Floors, roofs and ceilings', 'Stairs', 'Components', 'Beams, ducts and pipes', 'Materials'];

/** What a view on a sheet is called. */
export function sheetViewName(p: Project, v: SheetView): string {
  if (v.kind === 'plan') return `Floor Plan: ${p.levels.find((l) => l.id === v.target)?.name ?? 'deleted level'}`;
  if (v.kind === 'callout') return p.details.find((d) => d.id === v.target)?.name ?? 'Deleted callout';
  if (v.kind === 'drafting') return p.planViews?.find((x) => x.id === v.target)?.name ?? 'Deleted drafting view';
  if (v.kind === 'schedule') return `${v.target} schedule`;
  if (v.kind === 'notes') return 'General notes';
  if (v.kind === 'keynotes') return 'Keynotes';
  if (v.kind === 'view3d') {
    const names: Record<string, string> = { '3d': '3D view', top: 'Top view', south: 'South elevation', north: 'North elevation', east: 'East elevation', west: 'West elevation' };
    return names[v.target] ?? p.sections.find((s) => `section:${s.id}` === v.target)?.name ?? 'Deleted section';
  }
  return 'Legend';
}

/** Edit one sheet: its number, name, paper and the views on it. */
export function openSheetEditor(store: Store, say: Say, sheetId: string, onClose: () => void): void {
  const { box, body, foot } = dialog('Sheet', false);
  body.classList.add('stack');
  box.addEventListener('close', onClose);
  const change = (edit: (s: Sheet) => void) => {
    const sheets = structuredClone(store.project.sheets);
    const sheet = sheets.find((s) => s.id === sheetId);
    if (!sheet) return;
    edit(sheet);
    try {
      store.putSheets(sheets);
      foot.textContent = '';
    } catch (err) {
      say((err as Error).message, true);
      foot.textContent = (err as Error).message;
    }
    render();
  };
  function render(): void {
    const p = store.project;
    const sheet = p.sheets.find((s) => s.id === sheetId);
    if (!sheet) return box.close();
    const text = (label: string, value: string, apply: (v: string) => void) => {
      const input = el('input', { value });
      input.addEventListener('change', () => apply(input.value.trim()));
      return el('label', { class: 'field' }, label, input);
    };
    const size = el('select');
    size.append(...['A4', 'A3', 'A2', 'A1'].map((s) => new Option(s, s)));
    size.value = sheet.size;
    size.addEventListener('change', () => change((s) => (s.size = size.value)));
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['', 'View', 'Place (%)', ''].map((h) => el('th', { textContent: h }))));
    const rows = table.createTBody();
    sheet.views.forEach((v, i) => {
      const move = (by: number, glyph: string, title: string) => {
        const b = el('button', { textContent: glyph, title, disabled: i + by < 0 || i + by >= sheet.views.length });
        b.addEventListener('click', () => change((s) => ([s.views[i], s.views[i + by]] = [s.views[i + by], s.views[i]])));
        return b;
      };
      const del = el('button', { textContent: '✕', title: 'Take this view off the sheet' });
      del.addEventListener('click', () => change((s) => s.views.splice(i, 1)));
      // Placed by hand: left, top, width and height, as percentages of the drawing area. Empty leaves it to the grid.
      const place = el('input', { value: v.frame ? v.frame.map((n) => Math.round(n * 100)).join(' ') : '', placeholder: 'auto' });
      place.setAttribute('aria-label', `Place ${sheetViewName(p, v)}: left, top, width and height in percent`);
      place.title = 'Left, top, width and height in percent of the sheet, such as 0 0 50 60. Empty lets the views share the sheet evenly.';
      place.style.width = '8em';
      place.addEventListener('change', () => {
        const numbers = place.value.trim().split(/[\s,]+/).filter(Boolean).map((n) => Number(n) / 100);
        if (numbers.length === 0) return change((s) => delete s.views[i].frame);
        if (numbers.length !== 4 || numbers.some((n) => !Number.isFinite(n))) return void (foot.textContent = 'Give four numbers: left, top, width and height, in percent.');
        change((s) => (s.views[i].frame = [numbers[0], numbers[1], Math.min(numbers[2], 1 - numbers[0]), Math.min(numbers[3], 1 - numbers[1])]));
      });
      rows.append(el('tr', {}, el('td', { textContent: String(i + 1) }), el('td', { class: 'text', textContent: sheetViewName(p, v) }), el('td', {}, place), el('td', { class: 'row' }, move(-1, '↑', 'Earlier'), move(1, '↓', 'Later'), del)));
    });
    // What can be added: every plan, every callout, each schedule, a legend.
    const add = el('select');
    add.setAttribute('aria-label', 'View to add');
    const options: [string, SheetView][] = [
      ...p.levels.map((l) => [`Floor Plan: ${l.name}`, { kind: 'plan', target: l.id }] as [string, SheetView]),
      ...p.details.filter((d) => d.shape === 'callout').map((d) => [d.name ?? 'Callout', { kind: 'callout', target: d.id }] as [string, SheetView]),
      ...(p.planViews ?? []).filter((x) => x.kind === 'drafting').map((x) => [x.name, { kind: 'drafting', target: x.id }] as [string, SheetView]),
      ...SHEET_SCHEDULES.map((n) => [`${n} schedule`, { kind: 'schedule', target: n }] as [string, SheetView]),
      ['Legend', { kind: 'legend', target: '' }],
      ['General notes', { kind: 'notes', target: '' }],
      ['Keynote legend', { kind: 'keynotes', target: '' }],
      ...(['3d', 'south', 'north', 'east', 'west', 'top'] as const).map((t) => [sheetViewName(p, { kind: 'view3d', target: t }), { kind: 'view3d', target: t }] as [string, SheetView]),
      ...p.sections.map((s) => [`Section: ${s.name}`, { kind: 'view3d', target: `section:${s.id}` }] as [string, SheetView]),
    ];
    add.append(new Option('Add a view…', ''), ...options.map(([name], i) => new Option(name, String(i))));
    add.addEventListener('change', () => {
      const picked = options[Number(add.value)]?.[1];
      if (add.value !== '' && picked) change((s) => s.views.push(picked));
    });
    const remove = el('button', { textContent: 'Delete sheet', class: 'danger' });
    remove.addEventListener('click', () => {
      try {
        store.putSheets(store.project.sheets.filter((s) => s.id !== sheetId));
        box.close();
      } catch (err) {
        say((err as Error).message, true);
      }
    });
    body.replaceChildren(
      text('Number', sheet.number, (v) => change((s) => (s.number = v))),
      text('Name', sheet.name, (v) => change((s) => (s.name = v))),
      el('label', { class: 'field' }, 'Paper', size),
      el('p', { class: 'note', textContent: 'Views share the sheet evenly, in this order, each at the largest standard scale that fits its space. To place one yourself, give its left, top, width and height in percent.' }),
      el('div', { class: 'table' }, sheet.views.length ? table : el('div', { class: 'empty', textContent: 'No views on this sheet yet.' })),
      el('div', { class: 'row' }, add, remove),
    );
  }
  render();
}

/** The sheet list: every sheet in the set. Clicking one opens it. */
export function openSheetList(store: Store, open: (id: string) => void): void {
  const { box, body, foot } = dialog('Sheet list', true);
  const p = store.project;
  const table = el('table');
  table.createTHead().append(el('tr', {}, ...['Number', 'Name', 'Paper', 'Views', 'Current revision'].map((h) => el('th', { textContent: h, class: 'text' }))));
  const rows = table.createTBody();
  const revision = p.revisions[p.revisions.length - 1];
  for (const sheet of p.sheets) {
    const tr = el(
      'tr',
      {},
      el('td', { class: 'text', textContent: sheet.number }),
      el('td', { class: 'text', textContent: sheet.name }),
      el('td', { class: 'text', textContent: sheet.size }),
      el('td', { class: 'text', textContent: sheet.views.map((v) => sheetViewName(p, v)).join(', ') || '(empty)' }),
      el('td', { class: 'text', textContent: revision ? `${revision.number}, ${revision.date}` : '' }),
    );
    tr.style.cursor = 'pointer';
    tr.title = 'Open this sheet';
    tr.addEventListener('click', () => {
      box.close();
      open(sheet.id);
    });
    rows.append(tr);
  }
  body.append(el('div', { class: 'table' }, p.sheets.length ? table : el('div', { class: 'empty', textContent: 'There are no sheets yet.' })));
  foot.textContent = `${p.sheets.length} sheet${p.sheets.length === 1 ? '' : 's'} in the set.`;
}

/** Revisions: the issues of the drawings, listed on every sheet. */
export function openRevisions(store: Store, say: Say, onClose: () => void): void {
  const { box, body, foot } = dialog('Revisions', true);
  body.classList.add('stack');
  box.addEventListener('close', onClose);
  const put = (revisions: Revision[]) => {
    try {
      store.putRevisions(revisions);
    } catch (err) {
      say((err as Error).message, true);
    }
    render();
  };
  function render(): void {
    const list = store.project.revisions;
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Number', 'Date', 'Description', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    const rows = table.createTBody();
    for (const r of list) {
      const field = (key: 'number' | 'date' | 'description', type = 'text') => {
        const input = el('input', { value: r[key], type });
        input.setAttribute('aria-label', `${key} of revision ${r.number}`);
        input.addEventListener('change', () => put(list.map((x) => (x.id === r.id ? { ...x, [key]: input.value.trim() } : x))));
        return input;
      };
      const del = el('button', { textContent: '✕', title: 'Delete this revision' });
      del.addEventListener('click', () => put(list.filter((x) => x.id !== r.id)));
      rows.append(el('tr', {}, el('td', {}, field('number')), el('td', {}, field('date', 'date')), el('td', {}, field('description')), el('td', {}, del)));
    }
    const add = el('button', { textContent: 'Add revision' });
    add.addEventListener('click', () =>
      put([...list, { id: newId('rev'), number: String.fromCharCode(65 + (list.length % 26)), date: new Date().toISOString().slice(0, 10), description: 'Issued' }]),
    );
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'Every sheet lists these in a revision table, and shows the latest in its title block. Mark what changed on a plan with a revision cloud.' }),
      el('div', { class: 'table' }, list.length ? table : el('div', { class: 'empty', textContent: 'No revisions yet.' })),
      el('div', { class: 'row' }, add),
    );
    foot.textContent = `${list.length} revision${list.length === 1 ? '' : 's'}.`;
  }
  render();
}

/** Design options: alternatives for part of the design, and which one the views show. */
export function openDesignOptions(store: Store, view: ViewSettings, say: Say): void {
  const { body, foot } = dialog('Design options', false);
  body.classList.add('stack');
  const put = (options: Phase[]) => {
    try {
      store.putOptions(options);
    } catch (err) {
      say((err as Error).message, true);
    }
    render();
  };
  function render(): void {
    const options = store.project.options ?? [];
    // One option of each set shows. Options in no set are one set of their own.
    const isShown = (o: Phase) => view.shownOption(store.project, o.set ?? '') === o.id;
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Shown', 'Name', 'Set', 'Elements', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    const rows = table.createTBody();
    for (const option of options) {
      const radio = el('input', { type: 'radio', name: `shown-option-${option.set ?? ''}`, checked: isShown(option) });
      radio.setAttribute('aria-label', `Show ${option.name} in the views`);
      radio.addEventListener('change', () => {
        if (option.set) view.optionBySet.set(option.set, option.id);
        else view.option = option.id;
        view.changed();
        render();
      });
      const name = el('input', { value: option.name });
      name.setAttribute('aria-label', 'Name');
      name.addEventListener('change', () => put(options.map((o) => (o.id === option.id ? { ...o, name: name.value.trim() } : o))));
      const count = Object.values(store.project.optionOf ?? {}).filter((id) => id === option.id).length;
      const del = el('button', { textContent: '✕', title: 'Delete this option; its elements go back into every option' });
      del.addEventListener('click', () => put(options.filter((o) => o.id !== option.id)));
      const set = el('input', { value: option.set ?? '', placeholder: 'none', title: 'Options with the same set name are alternatives to each other; one of each set shows' });
      set.setAttribute('aria-label', `Set of ${option.name}`);
      set.style.width = '110px';
      set.addEventListener('change', () => put(options.map((o) => (o.id === option.id ? { id: o.id, name: o.name, ...(set.value.trim() ? { set: set.value.trim() } : {}) } : o))));
      rows.append(el('tr', {}, el('td', {}, radio), el('td', {}, name), el('td', {}, set), el('td', { textContent: String(count) }), el('td', {}, del)));
    }
    // Accept the option shown: its elements join the main model, the other options' elements go, and the options end.
    const accept = el('button', { textContent: 'Accept what is shown', disabled: !options.length, title: 'Make the option shown the design: delete the other options\' elements and end the options' });
    accept.addEventListener('click', () => {
      const kept = options.filter(isShown).map((o) => o.name).join(' and ');
      const others = Object.entries(store.project.optionOf ?? {}).filter(([, id]) => !options.some((o) => o.id === id && isShown(o))).map(([element]) => store.find(element)).filter((s): s is NonNullable<typeof s> => !!s);
      if (others.length) {
        store.selectMany(others);
        store.deleteSelection();
      }
      put([]);
      say(`${kept} is now the design: ${others.length} element${others.length === 1 ? '' : 's'} of the other options deleted. Undo twice brings them back.`);
    });
    const add = el('button', { textContent: 'Add option' });
    add.addEventListener('click', () => put([...options, { id: newId('option'), name: `Option ${options.length + 1}` }]));
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'Put elements in an option from Properties. The views show everything that is in no option, plus the elements of the option marked Shown in each set. Give options a set name to offer alternatives for different parts of the design at once. Schedules and exports include every option.' }),
      el('div', { class: 'table' }, options.length ? table : el('div', { class: 'empty', textContent: 'No design options yet: there is one design.' })),
      el('div', { class: 'row' }, add, accept),
    );
    foot.textContent = options.length ? `Showing ${options.filter(isShown).map((o) => o.name).join(' and ')}.` : '';
  }
  render();
}

/** The kinds of element a project parameter can apply to. */
const PARAMETER_CATEGORIES: [string, string][] = [
  ['all', 'Everything'], ['wall', 'Walls'], ['opening', 'Doors and windows'], ['slab', 'Floors, roofs and ceilings'], ['room', 'Rooms'],
  ['column', 'Columns'], ['stair', 'Stairs'], ['component', 'Components'], ['member', 'Beams, ducts and pipes'], ['footing', 'Footings'],
];

/** Project parameters: the project's own fields on its elements. */
export function openParameters(store: Store, say: Say, save?: (text: string, fileName: string) => void): void {
  const { body, foot } = dialog('Project parameters', true);
  body.classList.add('stack');
  const file = el('input', { type: 'file', accept: '.json,application/json', hidden: true });
  file.addEventListener('change', async () => {
    const picked = file.files?.[0];
    file.value = '';
    if (!picked) return;
    foot.textContent = loadShared(await picked.text(), picked.name);
  });
  const keyFile = el('input', { type: 'file', accept: '.csv,.txt,text/csv,text/plain', hidden: true });
  keyFile.addEventListener('change', async () => {
    const picked = keyFile.files?.[0];
    keyFile.value = '';
    if (!picked) return;
    const table: Record<string, string> = {};
    for (const line of (await picked.text()).split(/\r?\n/)) {
      // A key, then a comma, a tab or a semicolon, then its text; quotation marks round either are dropped.
      const m = /^\s*"?([^",;\t]+)"?\s*[,;\t]\s*"?(.*?)"?\s*$/.exec(line);
      if (m && m[2]) table[m[1].trim()] = m[2].trim();
    }
    if (!Object.keys(table).length) return void (foot.textContent = `${picked.name} holds no keynotes: each line should be a key, a comma, and its text.`);
    store.putKeynotes({ ...(store.project.keynotes ?? {}), ...table });
    foot.textContent = `${Object.keys(table).length} keynotes loaded from ${picked.name}.`;
    render();
  });
  /** Add a parameter file's parameters that this project does not have. Returns what to say. */
  function loadShared(text: string, fileName: string): string {
    let found: unknown;
    try {
      found = JSON.parse(text).sharedParameters;
    } catch {
      found = null;
    }
    if (!Array.isArray(found)) return `${fileName} is not a parameter file.`;
    const list = store.project.parameters ?? [];
    const fresh = (found as Partial<Parameter>[]).filter(
      (p): p is Parameter => typeof p.name === 'string' && !!p.name.trim() && typeof p.category === 'string' && ['text', 'number', 'yesno'].includes(p.kind ?? '') && !list.some((x) => (p.guid && x.guid === p.guid) || (x.name === p.name && x.category === p.category)),
    );
    if (!fresh.length) return `Every parameter in ${fileName} is already in this project.`;
    put([...list, ...fresh.map((p) => ({ id: newId('param'), name: p.name.trim(), category: p.category, kind: p.kind, ...(typeof p.guid === 'string' ? { guid: p.guid } : {}) }))]);
    return `${fresh.length} parameter${fresh.length === 1 ? '' : 's'} added from ${fileName}.`;
  }
  const put = (parameters: Parameter[]) => {
    try {
      store.putParameters(parameters);
      foot.textContent = '';
    } catch (err) {
      say((err as Error).message, true);
      foot.textContent = (err as Error).message;
    }
    render();
  };
  function render(): void {
    const list = store.project.parameters ?? [];
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Name', 'Applies to', 'Holds', 'Values set', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    const rows = table.createTBody();
    for (const param of list) {
      const change = (edit: Partial<Parameter>) => put(list.map((x) => (x.id === param.id ? { ...x, ...edit } : x)));
      const name = el('input', { value: param.name });
      name.setAttribute('aria-label', 'Name');
      name.addEventListener('change', () => change({ name: name.value.trim() }));
      const select = (label: string, options: [string, string][], value: string, apply: (v: string) => void) => {
        const s = el('select');
        s.setAttribute('aria-label', `${label} of ${param.name}`);
        s.append(...options.map(([v, t]) => new Option(t, v)));
        s.value = value;
        s.addEventListener('change', () => apply(s.value));
        return s;
      };
      const used = Object.values(store.project.values ?? {}).filter((v) => param.id in v).length;
      const del = el('button', { textContent: '✕', title: 'Delete this parameter and its values' });
      del.addEventListener('click', () => put(list.filter((x) => x.id !== param.id)));
      rows.append(
        el(
          'tr',
          {},
          el('td', {}, name),
          el('td', {}, select('Applies to', PARAMETER_CATEGORIES, param.category, (v) => change({ category: v }))),
          el('td', {}, select('Holds', [['text', 'Text'], ['number', 'Number'], ['yesno', 'Yes or no']], param.kind, (v) => change({ kind: v as Parameter['kind'] }))),
          el('td', { textContent: String(used) }),
          el('td', {}, del),
        ),
      );
    }
    const add = el('button', { textContent: 'Add parameter' });
    add.addEventListener('click', () => put([...list, { id: newId('param'), name: `Parameter ${list.length + 1}`, category: 'all', kind: 'text' }]));
    // A parameter file carries the parameters themselves, not their values, to use in other projects.
    const saveFile = el('button', { textContent: 'Save to a file', title: 'Save these parameters, without their values, for other projects' });
    saveFile.disabled = !list.length || !save;
    saveFile.addEventListener('click', () => {
      // Each carries an id of its own, given the first time it is shared, so that it is the same parameter in every project.
      const shared = list.map((x) => ({ ...x, guid: x.guid ?? crypto.randomUUID() }));
      if (shared.some((x, i) => x.guid !== list[i].guid)) put(shared);
      save?.(JSON.stringify({ sharedParameters: shared.map(({ name, category, kind, guid }) => ({ name, category, kind, guid })) }, null, 2), 'shared-parameters.json');
      foot.textContent = `${list.length} parameter${list.length === 1 ? '' : 's'} saved to shared-parameters.json.`;
    });
    const loadKeys = el('button', { textContent: 'Load keynote table', title: 'A CSV file: a key, a comma or tab, and what the key says, a line each' });
    loadKeys.addEventListener('click', () => keyFile.click());
    const loadFile = el('button', { textContent: 'Load from a file', title: 'Add the parameters of a parameter file that this project does not have yet' });
    loadFile.addEventListener('click', () => file.click());
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'A parameter adds a field to Properties for the elements it applies to. The Project parameters schedule lists every value.' }),
      el('div', { class: 'table' }, list.length ? table : el('div', { class: 'empty', textContent: 'No project parameters yet.' })),
      el('div', { class: 'row' }, add, saveFile, loadFile, file, loadKeys, keyFile),
      el('p', { class: 'note', textContent: `Keynote table: ${Object.keys(store.project.keynotes ?? {}).length} keys. Load one as a CSV file of key and text; add a parameter called Keynote, give elements their key, and have tags read it. A Keynote legend on a sheet lists the keys used.` }),
    );
  }
  render();
}

/** Issues: things to sort out, noted against elements of the model. */
export function openIssues(store: Store, say: Say): void {
  const { box, body, foot } = dialog('Issues', true);
  body.classList.add('stack');
  const put = (issues: Issue[]) => {
    try {
      store.putIssues(issues);
    } catch (err) {
      say((err as Error).message, true);
    }
    render();
  };
  function render(): void {
    const list = store.project.issues ?? [];
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Title', 'Status', 'Note', 'Elements', 'Raised', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    const rows = table.createTBody();
    for (const issue of list) {
      const change = (edit: Partial<Issue>) => put(list.map((x) => (x.id === issue.id ? { ...x, ...edit } : x)));
      const text = (key: 'title' | 'note') => {
        const input = el('input', { value: issue[key] ?? '' });
        input.setAttribute('aria-label', key);
        input.addEventListener('change', () => change({ [key]: input.value.trim() }));
        return input;
      };
      const state = el('select');
      state.setAttribute('aria-label', `Status of ${issue.title}`);
      state.append(...['open', 'in progress', 'closed'].map((s) => new Option(s[0].toUpperCase() + s.slice(1), s)));
      state.value = issue.status;
      state.addEventListener('change', () => change({ status: state.value }));
      // The elements it is about that are still in the model.
      const there = (issue.elements ?? []).map((id) => store.find(id)).filter((s): s is NonNullable<typeof s> => !!s);
      const show = el('button', { textContent: `${there.length} · Show`, title: 'Select these elements in the model', disabled: !there.length });
      show.addEventListener('click', () => {
        store.selectMany(there);
        box.close();
        say(`Selected the ${there.length} element${there.length === 1 ? '' : 's'} of "${issue.title}".`);
      });
      const attach = el('button', { textContent: 'Set', title: 'Make this issue about what is selected now', disabled: !store.allSelected.length });
      attach.addEventListener('click', () => change({ elements: store.allSelected.map((s) => s.id) }));
      const del = el('button', { textContent: '✕', title: 'Delete this issue' });
      del.addEventListener('click', () => put(list.filter((x) => x.id !== issue.id)));
      rows.append(el('tr', {}, el('td', {}, text('title')), el('td', {}, state), el('td', {}, text('note')), el('td', { class: 'row' }, show, attach), el('td', { class: 'text', textContent: issue.created ?? '' }), el('td', {}, del)));
    }
    // The issues as a list for others: what each is about, by name.
    const exportIssues = el('button', { textContent: 'Save as CSV', title: 'Save the issues as a CSV file, with the elements each is about', disabled: !list.length });
    exportIssues.addEventListener('click', () => {
      const about = (issue: Issue) => (issue.elements ?? []).map((id) => store.find(id)).filter((s): s is NonNullable<typeof s> => !!s).map((s) => store.label(s) ?? s.kind).join('; ');
      saveText(csv([['Title', 'Status', 'Note', 'Raised', 'About'], ...list.map((i) => [i.title, i.status, i.note ?? '', i.created ?? '', about(i)])]), 'issues.csv', 'text/csv');
      say(`${list.length} issue${list.length === 1 ? '' : 's'} saved to issues.csv.`);
    });
    const add = el('button', { textContent: store.allSelected.length ? 'New issue about the selection' : 'New issue' });
    add.addEventListener('click', () =>
      put([...list, { id: newId('issue'), title: `Issue ${list.length + 1}`, status: 'open', note: '', elements: store.allSelected.map((s) => s.id), created: new Date().toISOString().slice(0, 10) }]),
    );
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'Issues are saved in the project file. Select elements before opening this to raise an issue about them.' }),
      el('div', { class: 'table' }, list.length ? table : el('div', { class: 'empty', textContent: 'No issues.' })),
      el('div', { class: 'row' }, add, exportIssues),
    );
    const open = list.filter((i) => i.status !== 'closed').length;
    foot.textContent = `${open} open of ${list.length}.`;
  }
  render();
}

/** A saved set of view settings. */
interface ViewTemplate {
  name: string;
  planHidden: string[];
  view3dHidden: string[];
  colourFill: string;
  overrides: [string, string][];
}
const TEMPLATES_KEY = 'web-bim-editor.view-templates';
const readTemplates = (): ViewTemplate[] => {
  try {
    return JSON.parse(localStorage.getItem(TEMPLATES_KEY) ?? '[]');
  } catch {
    return [];
  }
};

/** View templates: save what the views show under a name, and apply it again later. */
export function openViewTemplates(view: ViewSettings, say: Say): void {
  const { body, foot } = dialog('View templates', false);
  body.classList.add('stack');
  const write = (list: ViewTemplate[]) => {
    try {
      localStorage.setItem(TEMPLATES_KEY, JSON.stringify(list));
    } catch {
      say('The template could not be saved in this browser.', true);
    }
    render();
  };
  function render(): void {
    const list = readTemplates();
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Name', 'Turns off', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    const rows = table.createTBody();
    list.forEach((t, i) => {
      const apply = el('button', { textContent: 'Apply' });
      apply.addEventListener('click', () => {
        view.planHidden = new Set(t.planHidden);
        view.view3dHidden = new Set(t.view3dHidden);
        view.colourFill = t.colourFill as ViewSettings['colourFill'];
        view.overrides = new Map(t.overrides);
        view.changed();
        foot.textContent = `Applied ${t.name}.`;
        say(`View template ${t.name} applied to the plan and the 3D view.`);
      });
      const del = el('button', { textContent: '✕', title: 'Delete this template' });
      del.addEventListener('click', () => write(list.filter((_, k) => k !== i)));
      const off = t.planHidden.length + t.view3dHidden.length;
      rows.append(
        el('tr', {}, el('td', { class: 'text', textContent: t.name }), el('td', { class: 'text', textContent: `${off} categor${off === 1 ? 'y' : 'ies'}${t.colourFill ? ', colour fill' : ''}${t.overrides.length ? `, ${t.overrides.length} overrides` : ''}` }), el('td', { class: 'row' }, apply, del)),
      );
    });
    const name = el('input', { placeholder: 'Name for the current settings' });
    name.setAttribute('aria-label', 'Template name');
    const save = el('button', { textContent: 'Save current as template' });
    save.addEventListener('click', () => {
      const wanted = name.value.trim();
      if (!wanted) return void (foot.textContent = 'Give the template a name first.');
      const template: ViewTemplate = { name: wanted, planHidden: [...view.planHidden], view3dHidden: [...view.view3dHidden], colourFill: view.colourFill, overrides: [...view.overrides] };
      write([...list.filter((t) => t.name !== wanted), template]);
    });
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'A template remembers which categories are on, the colour fill and the colour overrides. Templates are kept in this browser, not in the project file.' }),
      el('div', { class: 'table' }, list.length ? table : el('div', { class: 'empty', textContent: 'No templates saved yet.' })),
      el('div', { class: 'row' }, name, save),
    );
  }
  render();
}

/** A year of weather for a place: for each of its hours the air's temperature and the sun's strength, direct and from the sky (W/m²). */
export interface Weather {
  place: string;
  latitude: number;
  temperature: number[];
  direct: number[];
  diffuse: number[];
}

/** Read an EnergyPlus weather file. Throws with the reason if it is not one. */
export function readEpw(text: string): Weather {
  const lines = text.split(/\r?\n/);
  const head = (lines[0] ?? '').split(',');
  if (head[0] !== 'LOCATION' || head.length < 9) throw new Error('It does not start as a weather file does.');
  const rows = lines.slice(8).map((l) => l.split(',')).filter((c) => c.length > 15);
  if (rows.length < 8760) throw new Error(`It holds ${rows.length} hours, not a whole year.`);
  const column = (i: number) => rows.slice(0, 8760).map((c) => Number(c[i]) || 0);
  return { place: [head[1], head[3]].filter(Boolean).join(', '), latitude: Number(head[6]) || 0, temperature: column(6), direct: column(14), diffuse: column(15) };
}

/**
 * A year, an hour at a time, for a building taken as one zone held between 20 and 24 °C: what it loses for
 * each kelvin (W/K), the heat its weight stores (J/K), the gains from people by day (W), how much of the sun
 * its glass lets through, and its windows (glass area, and the way each faces on the plan: east +x, south +y).
 * Returns the heating and cooling for the year and for each month in kWh, and their peaks in W.
 */
export function yearRun(
  b: { loss: number; capacity: number; people: number; glazing: number; windows: { area: number; nx: number; ny: number }[] },
  w: Weather,
): { heating: number; cooling: number; peakHeating: number; peakCooling: number; months: { outside: number; heating: number; cooling: number }[] } {
  const days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  const months = days.map(() => ({ outside: 0, heating: 0, cooling: 0 }));
  const monthOf: number[] = days.flatMap((n, m) => Array(n * 24).fill(m));
  const lat = (w.latitude * Math.PI) / 180;
  const k = b.capacity > 0 ? 3600 / b.capacity : 0;
  let [inside, heating, cooling, peakHeating, peakCooling] = [20, 0, 0, 0, 0];
  for (let h = 0; h < 8760; h++) {
    const [day, hour] = [Math.floor(h / 24), (h % 24) + 0.5];
    // Where the sun is: how far it stands north or south of the equator today, and how far round from noon.
    const tilt = ((23.45 * Math.PI) / 180) * Math.sin((2 * Math.PI * (284 + day + 1)) / 365);
    const turn = ((hour - 12) * 15 * Math.PI) / 180;
    const up = Math.sin(lat) * Math.sin(tilt) + Math.cos(lat) * Math.cos(tilt) * Math.cos(turn);
    const east = -Math.cos(tilt) * Math.sin(turn);
    const north = Math.sin(tilt) * Math.cos(lat) - Math.cos(tilt) * Math.sin(lat) * Math.cos(turn);
    // Through each window: the sun's own light by how squarely it meets the glass, and half the sky's.
    const sun = up > 0 ? b.windows.reduce((t, win) => t + win.area * b.glazing * (w.direct[h] * Math.max(0, win.nx * east - win.ny * north) + w.diffuse[h] * 0.5), 0) : b.windows.reduce((t, win) => t + win.area * b.glazing * w.diffuse[h] * 0.5, 0);
    const gains = sun + b.people * (h % 24 >= 8 && h % 24 < 18 ? 1 : 0.2);
    const out = w.temperature[h];
    // Left alone for the hour; then heated or cooled just enough to stay within 20 to 24.
    const free = k > 0 ? (inside + k * (b.loss * out + gains)) / (1 + k * b.loss) : out + (b.loss > 0 ? gains / b.loss : 0);
    const held = Math.min(24, Math.max(20, free));
    const power = held === free ? 0 : k > 0 ? (held * (1 + k * b.loss) - inside) / k - b.loss * out - gains : b.loss * (held - out) - gains;
    inside = held;
    const m = months[monthOf[h]];
    m.outside += out / (days[monthOf[h]] * 24);
    if (power > 0) {
      heating += power / 1000;
      m.heating += power / 1000;
      peakHeating = Math.max(peakHeating, power);
    } else if (power < 0) {
      cooling -= power / 1000;
      m.cooling -= power / 1000;
      peakCooling = Math.max(peakCooling, -power);
    }
  }
  return { heating, cooling, peakHeating, peakCooling, months };
}

/**
 * One hot day, an hour at a time, for a building taken as one zone. `loss` is what it loses for each kelvin
 * (W/K), `capacity` the heat its weight stores (J/K), `people` the gains inside by day (W), `sun` what a
 * square metre of glass facing the sun lets in (W/m²), and each window its glass area and the way its outside
 * faces on the plan (east +x, south +y). Returns for each hour the outside temperature, the sun through the
 * glass, the cooling needed to hold 24 °C, and the temperature inside if it is left alone. Exported for the checks.
 */
export function summerDay(b: { loss: number; capacity: number; peakOutside: number; people: number; sun: number; windows: { area: number; nx: number; ny: number }[] }): { outside: number[]; sun: number[]; load: number[]; free: number[] } {
  const hours = [...Array(24).keys()];
  // The air: 10 K between its coolest at 03:00 and its peak at 15:00.
  const outside = hours.map((h) => b.peakOutside - 5 + 5 * Math.cos(((h - 15) * Math.PI) / 12));
  // The sun: up from 06:00 to 18:00, from the east through the south to the west, strongest at noon; a little
  // comes from the sky to every window whichever way it faces.
  const sun = hours.map((h) => {
    if (h <= 6 || h >= 18) return 0;
    const turn = ((h - 6) * Math.PI) / 12;
    const [sx, sy, high] = [Math.cos(turn), Math.sin(turn), Math.sin(turn)];
    return b.windows.reduce((t, w) => t + w.area * b.sun * (Math.max(0, w.nx * sx + w.ny * sy) * (0.4 + 0.6 * high) + 0.15 * high), 0) / 1.15;
  });
  const gains = hours.map((h) => sun[h] + b.people * (h >= 8 && h < 18 ? 1 : 0.2));
  const load = hours.map((h) => Math.max(0, b.loss * (outside[h] - 24) + gains[h]));
  // Left alone: its weight warms and cools by what comes in less what leaves. Days are repeated until they agree.
  let inside = outside.reduce((a, c) => a + c, 0) / 24;
  const free: number[] = Array(24).fill(inside);
  const k = b.capacity > 0 ? 3600 / b.capacity : 0;
  for (let d = 0; d < 60; d++) {
    const before = inside;
    for (const h of hours) {
      // Stable at any step: the hour's loss is taken at the temperature it ends at.
      inside = b.capacity > 0 ? (inside + k * (b.loss * outside[h] + gains[h])) / (1 + k * b.loss) : outside[h] + (b.loss > 0 ? gains[h] / b.loss : 0);
      free[h] = inside;
    }
    if (Math.abs(inside - before) < 0.001) break;
  }
  return { outside, sun, load, free };
}

/**
 * Energy: a steady-state estimate of the heat that passes through the
 * building's fabric, from the areas in the model and the conductivity of
 * its materials, with ventilation; and for summer, a peak cooling load with
 * sun through the windows and internal gains, and a daylight factor a room.
 */
export function openEnergy(store: Store): void {
  const { body, foot } = dialog('Energy analysis', true);
  body.classList.add('stack');
  const inputs = { difference: 15, degreeDays: 1000, window: 2.8, door: 2.0, airChanges: 0.5, summer: 8, sun: 500, glazing: 0.6, people: 10 };
  const results = el('div', { class: 'table' });
  const summerResults = el('div', { class: 'table' });
  const dayResults = el('div', { class: 'table' });
  const yearResults = el('div', { class: 'table' });
  let weather: Weather | null = null;
  const epw = el('input', { type: 'file', accept: '.epw' });
  epw.addEventListener('change', async () => {
    const file = epw.files?.[0];
    if (!file) return;
    try {
      weather = readEpw(await file.text());
    } catch (err) {
      weather = null;
      yearResults.replaceChildren(el('div', { class: 'empty', textContent: `Could not read ${file.name}. ${(err as Error).message}` }));
      return;
    }
    run();
  });
  const number = (label: string, key: keyof typeof inputs, step: string) => {
    const input = el('input', { type: 'number', value: String(inputs[key]), step, min: '0' });
    input.style.width = '6em';
    input.addEventListener('change', () => {
      inputs[key] = Math.max(0, Number(input.value) || 0);
      run();
    });
    return el('label', { class: 'field' }, label, input);
  };
  body.append(
    el('p', { class: 'note', textContent: 'A fabric heat-loss estimate: area × U-value for the exterior walls, the windows and doors in them, the roofs, and the lowest floors. U-values come from each type\'s layers and the materials\' thermal conductivity. Ventilation is added from the rooms\' volume and the air changes an hour. Embodied carbon uses a typical figure for each kind of material. Solar gain and equipment are not counted.' }),
    el('div', { class: 'row' }, number('Inside to outside (K)', 'difference', '1'), number('Degree days a year', 'degreeDays', '100'), number('Window U (W/m²K)', 'window', '0.1'), number('Door U (W/m²K)', 'door', '0.1'), number('Air changes an hour', 'airChanges', '0.1')),
    results,
    el('h4', { textContent: 'Summer: cooling load and daylight' }),
    el('p', { class: 'note', textContent: 'A peak cooling estimate: heat through the fabric at the summer difference, sun through each window by the way its wall faces (most to the south and west in the northern half of the world; north is up the plan), and heat from people and equipment by floor area. Daylight is an average daylight factor for each room from the glass in the walls round it; 2% or more reads as daylit.' }),
    el('div', { class: 'row' }, number('Summer outside to inside (K)', 'summer', '1'), number('Sun on a south window (W/m²)', 'sun', '50'), number('Glass lets through (0 to 1)', 'glazing', '0.05'), number('People and equipment (W/m²)', 'people', '1')),
    summerResults,
    el('h4', { textContent: 'A summer day, hour by hour' }),
    el('p', { class: 'note', textContent: 'The same building through one hot day, an hour at a time: the outside air swinging 10 K below its peak, the sun moving from east through south to west across each window, people in by day, and the weight of the walls and floors taking up heat and giving it back. It is one zone for the whole building, on a repeating day: a study of when it gets hot and how much the mass helps, not a weather-file simulation.' }),
    dayResults,
    el('h4', { textContent: 'A whole year, from a weather file' }),
    el('p', { class: 'note', textContent: 'Load an EnergyPlus weather file (.epw) for the place: every hour of its year is run through the same one-zone building, with the sun worked out for the place and the hour and its measured strength on each window, and the heating and cooling needed to stay between 20 and 24 °C are added up. It is one zone for the whole building, with no blinds, no plant and no schedules beyond people in by day.' }),
    el('label', { class: 'field' }, 'Weather file (.epw)', epw),
    yearResults,
  );

  function run(): void {
    const p = store.project;
    const k = (id: string | undefined) => p.materials.find((m) => m.id === id)?.conductivity || 1;
    // Surface resistances inside and out, then each layer's thickness over its conductivity.
    const uOf = (layers: { materialId: string; thickness: number }[]) => 1 / (0.17 + layers.reduce((r, l) => r + l.thickness / k(l.materialId), 0));
    const area = (pts: { x: number; y: number }[]) => Math.abs(pts.reduce((s, q, i) => s + q.x * pts[(i + 1) % pts.length].y - pts[(i + 1) % pts.length].x * q.y, 0)) / 2;
    const groups = new Map<string, { area: number; ua: number }>();
    const add = (name: string, a: number, u: number) => {
      const g = groups.get(name) ?? { area: 0, ua: 0 };
      g.area += a;
      g.ua += a * u;
      groups.set(name, g);
    };
    for (const wall of p.walls) {
      const type = p.types.find((t) => t.kind === 'wall' && t.id === wall.type) ?? p.types.find((t) => t.kind === 'wall');
      // An interior wall has the same air on both sides.
      if (!wall.curtain && type && /interior|partition/i.test(type.function)) continue;
      const length = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay);
      const openings = p.openings.filter((o) => o.wallId === wall.id);
      for (const o of openings) add(o.kind === 'door' ? 'Doors' : 'Windows', o.width * o.height, o.kind === 'door' ? inputs.door : inputs.window);
      const net = Math.max(0, length * wall.height - openings.reduce((s, o) => s + o.width * o.height, 0));
      if (wall.curtain) add('Curtain walls', net, inputs.window);
      else add(`Walls: ${type?.name ?? 'untyped'}`, net, type ? uOf(type.layers) : 1 / (0.17 + wall.thickness / 0.8));
    }
    const lowest = Math.min(...p.levels.map((l) => l.elevation));
    for (const slab of p.slabs) {
      const level = p.levels.find((l) => l.id === slab.levelId);
      const type = p.types.find((t) => t.kind === 'floor' && t.id === slab.type);
      const u = type ? uOf(type.layers) : 1 / (0.17 + slab.thickness / k(slab.materialId ?? 'concrete'));
      if (slab.kind === 'roof') add('Roofs', area(slab.points) / Math.cos(((slab.pitch || 0) * Math.PI) / 180), u);
      else if (slab.kind === 'floor' && level?.elevation === lowest) add('Lowest floors', area(slab.points), u);
    }
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Part of the fabric', 'Area (m²)', 'U (W/m²K)', 'Loss (W/K)', 'Share'].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
    const rows = table.createTBody();
    const total = [...groups.values()].reduce((s, g) => s + g.ua, 0);
    for (const [name, g] of [...groups].sort((a, b) => b[1].ua - a[1].ua)) {
      rows.append(
        el('tr', {}, el('td', { class: 'text', textContent: name }), el('td', { textContent: g.area.toFixed(1) }), el('td', { textContent: g.area ? (g.ua / g.area).toFixed(2) : '' }), el('td', { textContent: g.ua.toFixed(1) }), el('td', { textContent: total ? `${Math.round((100 * g.ua) / total)}%` : '' })),
      );
    }
    table.createTFoot().append(el('tr', {}, el('td', { class: 'text', textContent: 'Whole fabric' }), el('td', {}), el('td', {}), el('td', { textContent: total.toFixed(1) }), el('td', { textContent: '100%' })));
    results.replaceChildren(groups.size ? table : el('div', { class: 'empty', textContent: 'There are no walls, roofs or floors to analyse yet.' }));
    // Ventilation: the air in the rooms, changed so many times an hour. A cubic metre of air takes a third of a watt-hour to warm one kelvin.
    const volume = p.rooms.reduce((s, r) => s + area(r.points) * (p.levels.find((l) => l.id === r.levelId)?.height ?? 3), 0);
    const ventilation = 0.33 * inputs.airChanges * volume;
    // Embodied carbon: the volume of each material in the walls and slabs, by a typical figure for its kind (kgCO2e a cubic metre).
    const factor = (m: { category: string; density: number }) =>
      /concrete|screed/i.test(m.category) ? 320 : /masonry|brick|block/i.test(m.category) ? 240 : /metal|steel/i.test(m.category) ? 12000 : /wood|timber/i.test(m.category) ? 110 : /glass/i.test(m.category) ? 3600 : /insul/i.test(m.category) ? 60 : m.density * 0.12;
    let carbon = 0;
    // The weight of the fabric, for the heat it stores.
    let heavy = 0;
    const embodied = (materialId: string | undefined, cubicMetres: number) => {
      const m = p.materials.find((x) => x.id === materialId);
      if (m) heavy += (m.density || 0) * cubicMetres;
      if (m) carbon += factor(m) * cubicMetres;
    };
    for (const wall of p.walls.filter((w) => !w.curtain)) {
      const type = p.types.find((t) => t.kind === 'wall' && t.id === wall.type) ?? p.types.find((t) => t.kind === 'wall');
      const face = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay) * wall.height;
      for (const layer of type?.layers ?? []) embodied(layer.materialId, face * layer.thickness);
    }
    for (const slab of p.slabs) {
      const type = p.types.find((t) => t.kind === 'floor' && t.id === slab.type);
      if (type) for (const layer of type.layers) embodied(layer.materialId, area(slab.points) * layer.thickness);
      else embodied(slab.materialId ?? 'concrete', area(slab.points) * slab.thickness);
    }
    if (groups.size && volume > 0) {
      table.tFoot!.before(el('tbody', {}, el('tr', {}, el('td', { class: 'text', textContent: `Ventilation: ${volume.toFixed(0)} m³ of rooms at ${inputs.airChanges} air changes an hour` }), el('td', {}), el('td', {}), el('td', { textContent: ventilation.toFixed(1) }), el('td', {}))));
    }
    // Summer. Sun through each window by which way its wall's outside faces: its left as drawn, with north up the plan.
    const facing = (wall: { ax: number; ay: number; bx: number; by: number }) => {
      const len = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay) || 1;
      // The left of the drawing direction, in plan; plan y runs down, so north is minus y.
      const [nx, ny] = [(wall.by - wall.ay) / len, -(wall.bx - wall.ax) / len];
      const south = ny; // +1 facing south, -1 facing north
      const west = -nx;
      // Share of the south figure: south 1, west 0.85, east 0.7, north 0.2.
      return Math.max(0.2, Math.max(0, south) + 0.85 * Math.max(0, west) + 0.7 * Math.max(0, -west));
    };
    let solar = 0;
    let glass = 0;
    for (const wall of p.walls) {
      const windows = wall.curtain ? [{ width: Math.hypot(wall.bx - wall.ax, wall.by - wall.ay), height: wall.height }] : p.openings.filter((o) => o.wallId === wall.id && o.kind === 'window');
      for (const o of windows) {
        solar += o.width * o.height * inputs.sun * inputs.glazing * Math.min(1, facing(wall));
        glass += o.width * o.height;
      }
    }
    const floorArea = p.rooms.reduce((s, r) => s + area(r.points), 0) || p.slabs.filter((x) => x.kind === 'floor').reduce((s, x) => s + area(x.points), 0);
    const internal = floorArea * inputs.people;
    const fabricGain = (total + ventilation) * inputs.summer;
    const cooling = fabricGain + solar + internal;
    // The day, hour by hour. Inside is held at 24 degrees for the load; left alone for the free-running temperature.
    const zone = {
      loss: total + ventilation,
      // Half the fabric's weight takes part, at 900 J/kgK; the air and furniture add a little for each square metre.
      capacity: heavy * 0.5 * 900 + floorArea * 50_000,
      peakOutside: 24 + inputs.summer,
      people: internal,
      windows: p.walls.flatMap((wall) => {
        const len = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay) || 1;
        const glassOf = wall.curtain ? len * wall.height : p.openings.filter((o) => o.wallId === wall.id && o.kind === 'window').reduce((t, o) => t + o.width * o.height, 0);
        // Its outside is to the left as drawn; east is +x and south is +y on the plan.
        return glassOf > 0 ? [{ area: glassOf, nx: (wall.by - wall.ay) / len, ny: -(wall.bx - wall.ax) / len }] : [];
      }),
      sun: inputs.sun * inputs.glazing,
    };
    const day = summerDay(zone);
    // A whole year from a weather file, if one has been loaded.
    if (weather && groups.size && floorArea > 0) {
      const year = yearRun({ loss: zone.loss, capacity: zone.capacity, people: zone.people, glazing: inputs.glazing, windows: zone.windows }, weather);
      const t = el('table');
      t.createTHead().append(el('tr', {}, ...['Month', 'Outside, mean (°C)', 'Heating (kWh)', 'Cooling (kWh)'].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
      const tb = t.createTBody();
      year.months.forEach((m, i) => tb.append(el('tr', {}, el('td', { class: 'text', textContent: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'][i] }), el('td', { textContent: m.outside.toFixed(1) }), el('td', { textContent: m.heating.toFixed(0) }), el('td', { textContent: m.cooling.toFixed(0) }))));
      t.createTFoot().append(el('tr', {}, el('td', { class: 'text', textContent: 'The year' }), el('td', {}), el('td', { textContent: year.heating.toFixed(0) }), el('td', { textContent: year.cooling.toFixed(0) })));
      yearResults.replaceChildren(
        t,
        el('p', { class: 'note', textContent: `${weather.place}: held between 20 and 24 °C all year it takes ${year.heating.toFixed(0)} kWh of heating (${(year.heating / floorArea).toFixed(0)} kWh/m²) and ${year.cooling.toFixed(0)} kWh of cooling (${(year.cooling / floorArea).toFixed(0)} kWh/m²); the heating peaks at ${(year.peakHeating / 1000).toFixed(1)} kW and the cooling at ${(year.peakCooling / 1000).toFixed(1)} kW.` }),
      );
    } else yearResults.replaceChildren(el('div', { class: 'empty', textContent: weather ? 'Needs walls or roofs, and rooms or floors, to run.' : 'No weather file loaded yet.' }));
    if (groups.size && floorArea > 0) {
      const t = el('table');
      t.createTHead().append(el('tr', {}, ...['Hour', 'Outside (°C)', 'Sun through the glass (W)', 'Cooling to hold 24 °C (W)', 'Inside, left alone (°C)'].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
      const tb = t.createTBody();
      for (let h = 0; h < 24; h += 3) {
        tb.append(el('tr', {}, el('td', { class: 'text', textContent: `${String(h).padStart(2, '0')}:00` }), el('td', { textContent: day.outside[h].toFixed(1) }), el('td', { textContent: day.sun[h].toFixed(0) }), el('td', { textContent: day.load[h].toFixed(0) }), el('td', { textContent: day.free[h].toFixed(1) })));
      }
      const peakLoad = Math.max(...day.load);
      const peakFree = Math.max(...day.free);
      const at = (list: number[], v: number) => `${String(list.indexOf(v)).padStart(2, '0')}:00`;
      dayResults.replaceChildren(
        t,
        el('p', { class: 'note', textContent: `Cooling peaks at ${peakLoad.toFixed(0)} W at ${at(day.load, peakLoad)} and takes ${(day.load.reduce((a, b) => a + b, 0) / 1000).toFixed(1)} kWh over the day. Left alone, the inside swings between ${Math.min(...day.free).toFixed(1)} and ${peakFree.toFixed(1)} °C, hottest at ${at(day.free, peakFree)}; the outside peaks at ${(24 + inputs.summer).toFixed(0)} °C at 15:00.` }),
      );
    } else dayResults.replaceChildren(el('div', { class: 'empty', textContent: 'Needs walls or roofs, and rooms or floors, to run.' }));
    // Daylight: for each room, the glass in the walls along its edge, against all its surfaces.
    const onEdge = (pts: { x: number; y: number }[], x: number, y: number) =>
      pts.some((a, i) => {
        const b2 = pts[(i + 1) % pts.length];
        const [dx, dy] = [b2.x - a.x, b2.y - a.y];
        const t = Math.max(0, Math.min(1, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy || 1)));
        return Math.hypot(x - a.x - dx * t, y - a.y - dy * t) < 0.45;
      });
    const daylight = p.rooms.map((room) => {
      const height = p.levels.find((l) => l.id === room.levelId)?.height ?? 3;
      const floor = area(room.points);
      const perimeter = room.points.reduce((s, a, i) => s + Math.hypot(room.points[(i + 1) % room.points.length].x - a.x, room.points[(i + 1) % room.points.length].y - a.y), 0);
      let glazing = 0;
      for (const o of p.openings.filter((x) => x.kind === 'window')) {
        const wall = p.walls.find((w) => w.id === o.wallId && w.levelId === room.levelId);
        if (!wall) continue;
        const len = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay) || 1;
        if (onEdge(room.points, wall.ax + ((wall.bx - wall.ax) * o.offset) / len, wall.ay + ((wall.by - wall.ay) * o.offset) / len)) glazing += o.width * o.height;
      }
      // Average daylight factor: glass area, its transmittance and 65 degrees of sky seen, over all the room's surfaces at a reflectance of a half.
      const factor = floor ? (glazing * 0.7 * 65) / ((2 * floor + perimeter * height) * (1 - 0.5 * 0.5)) : 0;
      return { name: room.name, floor, glazing, factor };
    });
    const summer = el('table');
    summer.createTHead().append(el('tr', {}, ...['Cooling load at the peak', 'W', 'Share'].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
    const parts: [string, number][] = [[`Through the fabric and by ventilation at ${inputs.summer} K`, fabricGain], [`Sun through ${glass.toFixed(1)} m² of glass`, solar], [`People and equipment over ${floorArea.toFixed(0)} m²`, internal]];
    summer.createTBody().append(...parts.map(([name, w]) => el('tr', {}, el('td', { class: 'text', textContent: name }), el('td', { textContent: w.toFixed(0) }), el('td', { textContent: cooling ? `${Math.round((w / cooling) * 100)}%` : '' }))));
    summer.createTFoot().append(el('tr', {}, el('td', { class: 'text', textContent: 'Cooling load' }), el('td', { textContent: cooling.toFixed(0) }), el('td', { textContent: `${(cooling / 1000).toFixed(2)} kW` })));
    const light = el('table');
    light.createTHead().append(el('tr', {}, ...['Room', 'Floor (m²)', 'Glass (m²)', 'Daylight factor', ''].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
    light.createTBody().append(
      ...daylight.map((r) =>
        el('tr', {}, el('td', { class: 'text', textContent: r.name }), el('td', { textContent: r.floor.toFixed(1) }), el('td', { textContent: r.glazing.toFixed(1) }), el('td', { textContent: `${r.factor.toFixed(1)}%` }), el('td', { class: 'text', textContent: r.factor >= 5 ? 'Well daylit' : r.factor >= 2 ? 'Daylit' : 'Needs electric light by day' })),
      ),
    );
    summerResults.replaceChildren(...(groups.size ? [summer, ...(daylight.length ? [light] : [el('div', { class: 'empty', textContent: 'Place rooms to see a daylight factor for each.' })])] : []));
    const all = total + ventilation;
    foot.textContent = groups.size
      ? `Peak loss ${((all * inputs.difference) / 1000).toFixed(2)} kW at ${inputs.difference} K (fabric ${total.toFixed(0)} W/K, ventilation ${ventilation.toFixed(0)} W/K); about ${Math.round((all * inputs.degreeDays * 24) / 1000).toLocaleString()} kWh a year. Embodied carbon of the walls and slabs: about ${(carbon / 1000).toFixed(1)} tCO2e.`
      : '';
  }
  run();
}

/** Scripts to start from. */
const SCRIPT_EXAMPLES: [string, string][] = [
  ['Count the elements', "for (const [name, list] of Object.entries(bim.project)) {\n  if (Array.isArray(list) && list.length) bim.log(name, list.length);\n}"],
  ['A row of columns', "// Six columns, 3 m apart, on the active level.\nfor (let i = 0; i < 6; i++) bim.store.addColumn(i * 3, 0);\nbim.log('Added 6 columns.');"],
  ['A rectangular room of walls', "const w = 6, d = 4;\nconst corners = [[0, 0], [w, 0], [w, d], [0, d]];\ncorners.forEach(([x, y], i) => {\n  const [nx, ny] = corners[(i + 1) % 4];\n  bim.store.addWall(x, y, nx, ny);\n});\nbim.store.addRoomAt(w / 2, d / 2);\nbim.log('Walls and a room added.');"],
  ['Total wall length', "const total = bim.project.walls.reduce((s, w) => s + Math.hypot(w.bx - w.ax, w.by - w.ay), 0);\nbim.log('Walls:', total.toFixed(2), 'm');"],
];

/** A console for scripts that read and change the model through the editor's own commands. */
export function openScriptConsole(store: Store, say: Say, onSaved: () => void = () => undefined): void {
  const { body, foot } = dialog('Script', true);
  body.classList.add('stack');
  const code = el('textarea', { value: SCRIPT_EXAMPLES[0][1], rows: 12, spellcheck: false });
  code.setAttribute('aria-label', 'Script');
  code.style.cssText = 'width:100%;font:12px ui-monospace,Menlo,monospace;';
  const output = el('pre');
  output.style.cssText = 'margin:0;max-height:160px;overflow:auto;font:12px ui-monospace,Menlo,monospace;white-space:pre-wrap;';
  // Scripts kept under a name, in this browser: tools of your own.
  const SAVED = 'web-bim-editor.scripts';
  const saved = (): Record<string, string> => {
    try {
      return JSON.parse(localStorage.getItem(SAVED) ?? '{}');
    } catch {
      return {};
    }
  };
  const own = el('select');
  own.setAttribute('aria-label', 'Saved scripts');
  const listOwn = () => {
    own.replaceChildren(new Option('Saved scripts…', ''), ...Object.keys(saved()).map((n) => new Option(n, n)));
    // Each saved script is a button of its own on the Manage tab.
    onSaved();
  };
  listOwn();
  own.addEventListener('change', () => {
    if (own.value) code.value = saved()[own.value];
  });
  const name = el('input', { placeholder: 'Name to save as' });
  name.setAttribute('aria-label', 'Name to save the script as');
  const keep = el('button', { textContent: 'Save' });
  keep.addEventListener('click', () => {
    const wanted = name.value.trim();
    if (!wanted) return void (foot.textContent = 'Give the script a name to save it under.');
    try {
      localStorage.setItem(SAVED, JSON.stringify({ ...saved(), [wanted]: code.value }));
      foot.textContent = `Saved as ${wanted}.`;
    } catch {
      foot.textContent = 'The script could not be saved in this browser.';
    }
    listOwn();
    own.value = wanted;
  });
  // A pack: every saved script as one file, to pass to others as a set of tools.
  const packSave = el('button', { textContent: 'Save pack', title: 'Save every saved script as one file, to pass to others' });
  packSave.addEventListener('click', () => {
    const all = saved();
    if (!Object.keys(all).length) return void (foot.textContent = 'Save a script under a name first: a pack holds the saved scripts.');
    saveText(JSON.stringify({ scriptPack: all }, null, 2), 'scripts.pack.json', 'application/json');
    foot.textContent = `${Object.keys(all).length} script${Object.keys(all).length === 1 ? '' : 's'} saved to scripts.pack.json.`;
  });
  const packFile = el('input', { type: 'file', accept: '.json,application/json', hidden: true });
  const packLoad = el('button', { textContent: 'Load pack', title: 'Add the scripts of a pack file to the saved scripts. They are not run until you run them.' });
  packLoad.addEventListener('click', () => packFile.click());
  packFile.addEventListener('change', async () => {
    const picked = packFile.files?.[0];
    packFile.value = '';
    if (!picked) return;
    let pack: unknown;
    try {
      pack = JSON.parse(await picked.text()).scriptPack;
    } catch {
      pack = null;
    }
    if (!pack || typeof pack !== 'object' || Array.isArray(pack)) return void (foot.textContent = `${picked.name} is not a script pack.`);
    const scripts = Object.entries(pack as Record<string, unknown>).filter((e): e is [string, string] => typeof e[1] === 'string');
    try {
      localStorage.setItem(SAVED, JSON.stringify({ ...saved(), ...Object.fromEntries(scripts) }));
    } catch {
      return void (foot.textContent = 'The scripts could not be saved in this browser.');
    }
    listOwn();
    foot.textContent = `${scripts.length} script${scripts.length === 1 ? '' : 's'} added from ${picked.name}. Read a script before you run it: it can change the model.`;
  });
  const drop = el('button', { textContent: 'Delete', title: 'Delete the saved script chosen' });
  drop.addEventListener('click', () => {
    if (!own.value) return;
    const rest = saved();
    delete rest[own.value];
    localStorage.setItem(SAVED, JSON.stringify(rest));
    listOwn();
  });
  const examples = el('select');
  examples.setAttribute('aria-label', 'Example scripts');
  examples.append(...SCRIPT_EXAMPLES.map(([name], i) => new Option(name, String(i))));
  examples.addEventListener('change', () => (code.value = SCRIPT_EXAMPLES[Number(examples.value)][1]));
  const run = el('button', { textContent: 'Run' });
  run.addEventListener('click', () => {
    const lines: string[] = [];
    const api = {
      store,
      get project() {
        return store.project;
      },
      log: (...parts: unknown[]) => lines.push(parts.map((x) => (typeof x === 'string' ? x : JSON.stringify(x))).join(' ')),
    };
    try {
      // The script is the user's own, typed here: it runs in this page with the editor's commands in reach.
      // The whole run is one undo step.
      let result: unknown;
      store.batch(() => (result = new Function('bim', `"use strict";\n${code.value}`)(api)));
      if (result !== undefined) lines.push(String(result));
      foot.textContent = 'Ran. Undo takes the whole run back in one step.';
      say('Script ran.');
    } catch (err) {
      lines.push(`Error: ${(err as Error).message}`);
      foot.textContent = 'The script stopped with an error.';
    }
    output.textContent = lines.join('\n') || '(no output)';
  });
  body.append(
    el('p', { class: 'note', textContent: 'JavaScript, with bim.project (the model, read-only), bim.store (the editor\'s commands: addWall, addColumn, addRoomAt, select, change, deleteSelection and the rest) and bim.log(). Lengths are in metres; y runs down the plan.' }),
    el('div', { class: 'row' }, examples, run),
    el('div', { class: 'row' }, own, name, keep, drop, packSave, packLoad, packFile),
    code,
    output,
  );
}

/** Worksharing: link this copy to a central project on the server, and synchronise with it. */
export function openWorksharing(
  actions: { create: () => Promise<string>; open: () => Promise<string>; sync: () => Promise<string> },
  say: Say,
  store: Store,
  checkOuts: { locks: () => Record<string, string>; me: () => string; refresh: () => Promise<unknown>; change: (take: string[], give: string[]) => Promise<string> },
): void {
  const { body, foot } = dialog('Worksharing', false);
  body.classList.add('stack');
  const link = readLink();
  const text = (label: string, key: 'server' | 'name' | 'user' | 'password', placeholder: string) => {
    const input = el('input', { value: link[key] ?? '', placeholder, type: key === 'password' ? 'password' : 'text' });
    input.addEventListener('change', () => {
      const next = readLink();
      next[key] = input.value.trim();
      // A different server or project is a different central copy: what was known of the old one no longer applies.
      if (key === 'server' || key === 'name') Object.assign(next, { revision: 0, base: null });
      writeLink(next);
      state();
    });
    return el('label', { class: 'field' }, label, input);
  };
  const button = (label: string, title: string, action: () => Promise<string>) => {
    const b = el('button', { textContent: label, title });
    b.addEventListener('click', async () => {
      b.disabled = true;
      foot.textContent = 'Working…';
      try {
        const message = await action();
        foot.textContent = message;
        say(message);
      } catch (err) {
        foot.textContent = (err as Error).message;
        say((err as Error).message, true);
      }
      b.disabled = false;
      state();
    });
    return b;
  };
  const where = el('p', { class: 'note' });
  const sets = el('div', { class: 'stack' });
  let state = (): void => {
    const now = readLink();
    where.textContent = now.base ? `This copy is linked to "${now.name}" at revision ${now.revision}.` : 'This copy is not linked to a central project yet.';
  };
  body.append(
    el('p', { class: 'note', textContent: 'The central project lives on the worksharing server (start it on this machine with "npm run share"). Everyone opens the central project, works in their own copy, and synchronises: that takes in what others sent, element by element, then sends your changes. If two people changed the same element, the one who synchronised first keeps it.' }),
    text('Server', 'server', 'http://localhost:5185'),
    text('Project name', 'name', 'letters, digits and dashes'),
    text('Your name', 'user', 'shown to the others'),
    text('Server password', 'password', 'only if the server asks for one'),
    where,
    el(
      'div',
      { class: 'row' },
      button('Synchronise with central', 'Take in what others sent, then send your changes', actions.sync),
      button('Open central', 'Replace this copy with the central project', actions.open),
      button('Create central from this project', 'Publish this project as a new central project', actions.create),
    ),
    el('h4', { textContent: 'Worksets and check-outs' }),
    el('p', { class: 'note', textContent: 'A workset is a named part of the model; put elements in one from Properties. Checking out a workset, or the elements selected, keeps others from changing them until you give them back. Others see who holds what, and a change they make to it is put back.' }),
    sets,
    el(
      'div',
      { class: 'row' },
      button('Add workset', 'A new workset to put elements in', async () => {
        const list = store.project.worksets ?? [];
        const id = `ws-${Date.now().toString(36)}`;
        store.putWorksets([...list, { id, name: `Workset ${list.length + 1}` }]);
        return 'Workset added. Rename it in the list, and put elements in it from Properties.';
      }),
      button('Check out selection', 'Keep others from changing the elements selected', () => {
        const ids = store.selectedIds();
        if (!ids.length) return Promise.reject(new Error('Select the elements to check out first.'));
        return checkOuts.change(ids.map((id) => `element:${id}`), []);
      }),
      button('Give back all', 'Give back everything you have checked out', () => {
        const mine = Object.entries(checkOuts.locks()).filter(([, who]) => who === checkOuts.me()).map(([k]) => k);
        if (!mine.length) return Promise.reject(new Error('You have nothing checked out.'));
        return checkOuts.change([], mine);
      }),
    ),
  );
  function listSets(): void {
    const held = checkOuts.locks();
    const me = checkOuts.me();
    const worksets = store.project.worksets ?? [];
    const rows = worksets.map((w) => {
      const who = held[`workset:${w.id}`];
      const count = Object.values(store.project.worksetOf ?? {}).filter((id) => id === w.id).length;
      const name = el('input', { value: w.name, title: 'Rename this workset' });
      name.addEventListener('change', () => {
        try {
          store.putWorksets((store.project.worksets ?? []).map((x) => (x.id === w.id ? { ...x, name: name.value.trim() || x.name } : x)));
        } catch (err) {
          say((err as Error).message, true);
        }
        listSets();
      });
      const row = el('div', { class: 'row' }, name, el('span', { class: 'note', textContent: `${count} element${count === 1 ? '' : 's'} · ${who ? (who === me ? 'checked out by you' : `checked out by ${who}`) : 'free'}` }));
      if (!who || who === me) row.append(button(who ? 'Give back' : 'Check out', who ? 'Let others change this workset again' : 'Keep others from changing this workset', () => checkOuts.change(who ? [] : [`workset:${w.id}`], who ? [`workset:${w.id}`] : [])));
      if (!who) {
        row.append(
          button('Delete', 'Remove this workset; its elements go back to the shared part', async () => {
            store.putWorksets((store.project.worksets ?? []).filter((x) => x.id !== w.id));
            return `Workset "${w.name}" removed.`;
          }),
        );
      }
      return row;
    });
    const singles = Object.entries(held).filter(([k]) => k.startsWith('element:'));
    const mine = singles.filter(([, who]) => who === me).length;
    const summary = el('p', { class: 'note', textContent: singles.length ? `${singles.length} element${singles.length === 1 ? '' : 's'} checked out one by one: ${mine} by you, ${singles.length - mine} by others.` : 'No elements are checked out one by one.' });
    sets.replaceChildren(...(rows.length ? rows : [el('p', { class: 'note', textContent: 'There are no worksets yet.' })]), summary);
  }
  const plainState = state;
  state = () => {
    plainState();
    listSets();
  };
  void checkOuts.refresh().then(listSets, () => listSets());
  state();
}

/** Families: the project's own components, each built from boxes. They can be saved to and loaded from family files. */
export function openFamilies(store: Store, say: Say, save: (text: string, fileName: string) => void): void {
  const { body, foot } = dialog('Families', true);
  body.classList.add('stack');
  let current = store.project.families?.[0]?.id ?? '';
  const attempt = (change: () => void) => {
    try {
      change();
      foot.textContent = '';
    } catch (err) {
      say((err as Error).message, true);
      foot.textContent = (err as Error).message;
    }
    render();
  };
  const file = el('input', { type: 'file', accept: '.json,application/json', hidden: true });
  file.addEventListener('change', async () => {
    const picked = file.files?.[0];
    file.value = '';
    if (!picked) return;
    let loaded: FamilyDef[];
    try {
      const data = JSON.parse(await picked.text());
      loaded = Array.isArray(data) ? data : [data];
    } catch {
      return void (foot.textContent = `${picked.name} is not a family file.`);
    }
    let count = 0;
    attempt(() => {
      for (const family of loaded) {
        // A material this project does not have is replaced by a plain one, so that the family still loads.
        const materialId = store.project.materials.some((m) => m.id === family.materialId) ? family.materialId : store.project.materials[0].id;
        store.putFamily({ ...family, materialId });
        current = family.id;
        count++;
      }
    });
    if (count) say(`Loaded ${count} famil${count === 1 ? 'y' : 'ies'} from ${picked.name}.`);
  });
  function render(): void {
    const list = store.project.families ?? [];
    const family = list.find((f) => f.id === current) ?? list[0];
    current = family?.id ?? '';
    const pick = el('select');
    pick.setAttribute('aria-label', 'Family');
    pick.append(...list.map((f) => new Option(`${f.category}: ${f.name}`, f.id)));
    pick.value = current;
    pick.addEventListener('change', () => {
      current = pick.value;
      render();
    });
    const fresh = el('button', { textContent: 'New family' });
    fresh.addEventListener('click', () =>
      attempt(() => {
        const id = newId('family');
        // A block to start from.
        store.putFamily({ id, name: `Family ${list.length + 1}`, category: 'Generic models', width: 1, depth: 1, height: 1, materialId: store.project.materials[0].id, parts: [{ x: 0, y: 0.5, z: 0, sx: 1, sy: 1, sz: 1 }] });
        current = id;
      }),
    );
    const load = el('button', { textContent: 'Load family file…', title: 'Add the families in a .family.json file to this project' });
    load.addEventListener('click', () => file.click());
    const head = el('div', { class: 'row' }, ...(list.length ? [pick] : []), fresh, load, file);
    if (!family) {
      return body.replaceChildren(
        el('p', { class: 'note', textContent: 'A family is a component you define: a name, a category, a size, and the boxes it is built from. The built-in families stay as they are.' }),
        head,
        el('div', { class: 'empty', textContent: 'This project has no families of its own yet.' }),
      );
    }
    const put = (edit: Partial<FamilyDef>) => attempt(() => store.putFamily({ ...family, ...edit }));
    const text = (label: string, key: 'name' | 'category') => {
      const input = el('input', { value: family[key] });
      input.addEventListener('change', () => put({ [key]: input.value.trim() }));
      return el('label', { class: 'field' }, label, input);
    };
    const size = (label: string, key: 'width' | 'depth' | 'height') => {
      const input = el('input', { type: 'number', value: String(Math.round(family[key] * 1000)), step: '50', min: '10' });
      input.style.width = '6em';
      input.addEventListener('change', () => put({ [key]: Number(input.value) / 1000 }));
      return el('label', { class: 'field' }, label, input);
    };
    const material = el('select');
    material.append(...store.project.materials.map((m) => new Option(m.name, m.id)));
    material.value = family.materialId;
    material.addEventListener('change', () => put({ materialId: material.value }));
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Box', 'Across', 'Up to its middle', 'Back', 'Wide', 'High', 'Deep', ''].map((h) => el('th', { textContent: h }))));
    const rows = table.createTBody();
    family.parts.forEach((part, i) => {
      const cell = (key: keyof typeof part) => {
        const input = el('input', { type: 'number', value: String(Math.round(part[key] * 1000)), step: '10' });
        input.setAttribute('aria-label', `${key} of box ${i + 1} in millimetres`);
        input.style.width = '5.5em';
        input.addEventListener('change', () => put({ parts: family.parts.map((q, k) => (k === i ? { ...q, [key]: Number(input.value) / 1000 } : q)) }));
        return el('td', {}, input);
      };
      const del = el('button', { textContent: '✕', title: 'Remove this box', disabled: family.parts.length === 1 });
      del.addEventListener('click', () => put({ parts: family.parts.filter((_, k) => k !== i) }));
      rows.append(el('tr', {}, el('td', { textContent: String(i + 1) }), cell('x'), cell('y'), cell('z'), cell('sx'), cell('sy'), cell('sz'), el('td', {}, del)));
    });
    // Parameters: named lengths; and formulas that set a box's place or size from them.
    const params = family.params ?? [];
    const rules = family.rules ?? [];
    const paramTable = el('table');
    paramTable.createTHead().append(el('tr', {}, ...['Parameter', 'Starts at (mm)', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    params.forEach((param, i) => {
      const name = el('input', { value: param.name });
      name.setAttribute('aria-label', 'Parameter name');
      // Renaming a parameter renames it in the formulas too.
      name.addEventListener('change', () => {
        const next = name.value.trim();
        const word = new RegExp(`\\b${param.name}\\b`, 'g');
        put({ params: params.map((q, k) => (k === i ? { ...q, name: next } : q)), rules: rules.map((r) => ({ ...r, formula: r.formula.replace(word, next) })) });
      });
      const value = el('input', { type: 'number', value: String(param.value), step: '10' });
      value.setAttribute('aria-label', `Value of ${param.name}`);
      value.style.width = '6em';
      value.addEventListener('change', () => put({ params: params.map((q, k) => (k === i ? { ...q, value: Number(value.value) || 0 } : q)) }));
      const del = el('button', { textContent: '✕', title: 'Remove this parameter' });
      del.addEventListener('click', () => put({ params: params.filter((_, k) => k !== i) }));
      paramTable.createTBody().append(el('tr', {}, el('td', {}, name), el('td', {}, value), el('td', {}, del)));
    });
    const addParam = el('button', { textContent: 'Add parameter' });
    addParam.addEventListener('click', () => {
      let n = params.length + 1;
      while (params.some((q) => q.name === `p${n}`)) n++;
      put({ params: [...params, { name: `p${n}`, value: 100 }] });
    });
    const FIELDS: [string, string][] = [['x', 'Across'], ['y', 'Up to its middle'], ['z', 'Back'], ['sx', 'Wide'], ['sy', 'High'], ['sz', 'Deep']];
    const ruleTable = el('table');
    ruleTable.createTHead().append(el('tr', {}, ...['Box', 'Its', 'Formula (mm)', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    rules.forEach((rule, i) => {
      const change = (edit: Partial<(typeof rules)[number]>) => put({ rules: rules.map((r, k) => (k === i ? { ...r, ...edit } : r)) });
      const box = el('select');
      box.setAttribute('aria-label', 'Box');
      box.append(...family.parts.map((_, k) => new Option(String(k + 1), String(k))));
      box.value = String(rule.part);
      box.addEventListener('change', () => change({ part: Number(box.value) }));
      const field = el('select');
      field.setAttribute('aria-label', 'Which of its numbers');
      field.append(...FIELDS.map(([id, text]) => new Option(text, id)));
      field.value = rule.field;
      field.addEventListener('change', () => change({ field: field.value as (typeof rules)[number]['field'] }));
      const formula = el('input', { value: rule.formula });
      formula.setAttribute('aria-label', 'Formula');
      formula.style.width = '16em';
      formula.addEventListener('change', () => change({ formula: formula.value.trim() }));
      const del = el('button', { textContent: '✕', title: 'Remove this formula' });
      del.addEventListener('click', () => put({ rules: rules.filter((_, k) => k !== i) }));
      ruleTable.createTBody().append(el('tr', {}, el('td', {}, box), el('td', {}, field), el('td', {}, formula), el('td', {}, del)));
    });
    const addRule = el('button', { textContent: 'Add formula' });
    addRule.addEventListener('click', () => put({ rules: [...rules, { part: 0, field: 'sx', formula: 'width' }] }));
    const add = el('button', { textContent: 'Add box' });
    add.addEventListener('click', () => put({ parts: [...family.parts, { x: 0, y: family.height / 2, z: 0, sx: 0.2, sy: family.height, sz: 0.2 }] }));
    const saveOne = el('button', { textContent: 'Save family file', title: 'Save this family to a file that other projects can load' });
    saveOne.addEventListener('click', () => {
      save(JSON.stringify(family, null, 2), `${family.name.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'family'}.family.json`);
      say(`Saved ${family.name} as a family file.`);
    });
    const used = store.project.components.filter((c) => c.family === family.id).length;
    const remove = el('button', { textContent: 'Delete family', disabled: used > 0, title: used ? 'In use: delete its components first' : 'Remove this family from the project' });
    remove.addEventListener('click', () => attempt(() => store.deleteFamily(family.id)));
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'Sizes are in millimetres. Boxes are placed from the middle of the family on the floor: across is left and right, back is front to back, and "up to its middle" is the height of the box\'s centre. A placed component stretches the boxes to its own size.' }),
      head,
      text('Name', 'name'),
      text('Category', 'category'),
      el('div', { class: 'row' }, size('Width', 'width'), size('Depth', 'depth'), size('Height', 'height')),
      el('label', { class: 'field' }, 'Material', material),
      el('div', { class: 'table' }, table),
      el('h4', { textContent: 'Parameters and formulas' }),
      el('p', { class: 'note', textContent: 'A formula sets one number of a box, in millimetres, from the parameters and the component\'s own width, depth and height: for a leg that stays 100 in from the edge, its Across is "width / 2 - inset". It can add, take away, multiply, divide, use brackets and min( , ) and max( , ). A number with a formula no longer stretches with the component. Each placed component can be given its own values for the parameters in Properties.' }),
      ...(params.length ? [el('div', { class: 'table' }, paramTable)] : []),
      ...(rules.length ? [el('div', { class: 'table' }, ruleTable)] : []),
      el('div', { class: 'row' }, addParam, addRule),
      el('div', { class: 'row' }, add, saveOne, remove),
    );
    if (!foot.textContent) foot.textContent = `${family.parts.length} box${family.parts.length === 1 ? '' : 'es'}; placed ${used} time${used === 1 ? '' : 's'}. Place it with the Component tool.`;
  }
  render();
}

/** The kinds of system, and what each is sized for; 'other' is not sized here: refrigerant pipes go by their maker's tables, and data by its length. */
const SYSTEM_KINDS: [id: string, name: string, medium: 'air' | 'water' | 'power' | 'other'][] = [
  ['supply air', 'Supply air', 'air'], ['return air', 'Return air', 'air'], ['exhaust air', 'Exhaust air', 'air'],
  ['cold water', 'Domestic cold water', 'water'], ['hot water', 'Domestic hot water', 'water'], ['sanitary', 'Sanitary', 'water'],
  ['rainwater', 'Rainwater', 'water'], ['fire', 'Fire protection', 'water'], ['refrigerant', 'Refrigerant (AC)', 'other'],
  ['power', 'Power circuit', 'power'], ['lighting', 'Lighting circuit', 'power'], ['data', 'TV and data', 'other'],
];
/** What a component draws when no load is entered for it, in watts, by family. */
const FAMILY_WATTS: Record<string, number> = { light: 40, socket: 180, switch: 0, ahu: 2200, fridge: 150, panel: 0 };
const BREAKERS = [6, 10, 16, 20, 25, 32, 40, 50, 63, 80, 100];
/** The copper cable, in mm², commonly run from each size of breaker. */
const CABLE: Record<number, number> = { 6: 1, 10: 1.5, 16: 2.5, 20: 2.5, 25: 4, 32: 6, 40: 10, 50: 10, 63: 16, 80: 25, 100: 35 };

/** Whether a component is where a system's flow comes from, not where it goes: plant, not a terminal. */
const isSource = (c: { family: string }): boolean => ['ahu', 'panel'].includes(c.family);

/**
 * What each run of a system carries, in m³/s, when its runs join end to end into a network: the design
 * flow is shared equally among the terminals, and a run carries the terminals on the far side of it from
 * the source. Empty when there are no terminals to share it among.
 */
function networkFlows(
  members: { id: string; ax: number; ay: number; bx: number; by: number }[],
  components: { family: string; x: number; y: number }[],
  design: number,
): Map<string, number> {
  const terminals = components.filter((c) => !isSource(c));
  if (!members.length || !terminals.length) return new Map();
  // The places runs end, joined where they meet.
  const nodes: { x: number; y: number; load: number }[] = [];
  const node = (x: number, y: number) => {
    const at = nodes.findIndex((n) => Math.hypot(n.x - x, n.y - y) < 0.02);
    return at >= 0 ? at : nodes.push({ x, y, load: 0 }) - 1;
  };
  const edges = members.map((m) => ({ id: m.id, a: node(m.ax, m.ay), b: node(m.bx, m.by) }));
  const nearest = (x: number, y: number) => nodes.reduce((best, n, i) => (Math.hypot(n.x - x, n.y - y) < Math.hypot(nodes[best].x - x, nodes[best].y - y) ? i : best), 0);
  for (const t of terminals) nodes[nearest(t.x, t.y)].load += design / terminals.length;
  // The flow starts at the equipment; without any, at the run end farthest from the terminals.
  const source = components.find(isSource);
  const middle = { x: terminals.reduce((s, t) => s + t.x, 0) / terminals.length, y: terminals.reduce((s, t) => s + t.y, 0) / terminals.length };
  const root = source ? nearest(source.x, source.y) : nodes.reduce((best, n, i) => (Math.hypot(n.x - middle.x, n.y - middle.y) > Math.hypot(nodes[best].x - middle.x, nodes[best].y - middle.y) ? i : best), 0);
  const flows = new Map<string, number>();
  const seen = new Set<number>([root]);
  const feed = (at: number): number => {
    let total = nodes[at].load;
    for (const e of edges) {
      const far = e.a === at ? e.b : e.b === at ? e.a : -1;
      if (far < 0 || seen.has(far)) continue;
      seen.add(far);
      const through = feed(far);
      flows.set(e.id, through);
      total += through;
    }
    return total;
  };
  feed(root);
  return flows;
}

/**
 * The way from the source to each terminal of a network of runs: for each terminal, the runs passed in order.
 * Empty when the runs make no network, as `networkFlows` has it. Exported for the checks.
 */
export function networkRuns(
  members: { id: string; ax: number; ay: number; bx: number; by: number }[],
  components: { family: string; x: number; y: number }[],
): string[][] {
  const terminals = components.filter((c) => !isSource(c));
  if (!members.length || !terminals.length) return [];
  const nodes: { x: number; y: number }[] = [];
  const node = (x: number, y: number) => {
    const at = nodes.findIndex((n) => Math.hypot(n.x - x, n.y - y) < 0.02);
    return at >= 0 ? at : nodes.push({ x, y }) - 1;
  };
  const edges = members.map((m) => ({ id: m.id, a: node(m.ax, m.ay), b: node(m.bx, m.by) }));
  const nearest = (x: number, y: number) => nodes.reduce((best, n, i) => (Math.hypot(n.x - x, n.y - y) < Math.hypot(nodes[best].x - x, nodes[best].y - y) ? i : best), 0);
  const source = components.find(isSource);
  const middle = { x: terminals.reduce((t, c) => t + c.x, 0) / terminals.length, y: terminals.reduce((t, c) => t + c.y, 0) / terminals.length };
  const root = source ? nearest(source.x, source.y) : nodes.reduce((best, n, i) => (Math.hypot(n.x - middle.x, n.y - middle.y) > Math.hypot(nodes[best].x - middle.x, nodes[best].y - middle.y) ? i : best), 0);
  // The way to every node, walking out from the root.
  const way = new Map<number, string[]>([[root, []]]);
  const walk = (at: number): void => {
    for (const e of edges) {
      const far = e.a === at ? e.b : e.b === at ? e.a : -1;
      if (far < 0 || way.has(far)) continue;
      way.set(far, [...(way.get(at) ?? []), e.id]);
      walk(far);
    }
  };
  walk(root);
  return terminals.map((t) => way.get(nearest(t.x, t.y)) ?? []);
}

/** Systems: the services systems, what is on each, and whether its ducts, pipes or cable are big enough. */
export function openSystems(store: Store, say: Say): void {
  const { body, foot } = dialog('Systems', true);
  body.classList.add('stack');
  const put = (systems: System[]) => {
    try {
      store.putSystems(systems);
    } catch (err) {
      say((err as Error).message, true);
    }
    render();
  };
  function render(): void {
    const p = store.project;
    const systems = p.systems ?? [];
    const on = (id: string) => Object.entries(p.data ?? {}).filter(([, v]) => v.system === id).map(([element]) => element);
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Name', 'Kind', 'Design', 'On it', 'Sizing', ''].map((h) => el('th', { textContent: h, class: 'text' }))));
    const rows = table.createTBody();
    let warnings = 0;
    for (const system of systems) {
      const change = (edit: Partial<System>) => put(systems.map((s) => (s.id === system.id ? { ...s, ...edit } : s)));
      const medium = SYSTEM_KINDS.find(([id]) => id === system.kind)?.[2] ?? 'air';
      const name = el('input', { value: system.name });
      name.setAttribute('aria-label', 'Name');
      name.addEventListener('change', () => change({ name: name.value.trim() }));
      const kind = el('select');
      kind.setAttribute('aria-label', `Kind of ${system.name}`);
      kind.append(...SYSTEM_KINDS.map(([id, text]) => new Option(text, id)));
      kind.value = system.kind;
      kind.addEventListener('change', () => change({ kind: kind.value, design: SYSTEM_KINDS.find(([id]) => id === kind.value)?.[2] === 'power' ? 230 : 0 }));
      const design = el('input', { type: 'number', value: String(system.design), min: '0', step: medium === 'power' ? '10' : '5' });
      design.setAttribute('aria-label', medium === 'power' ? 'Voltage' : 'Design flow in litres a second');
      design.style.width = '5.5em';
      design.addEventListener('change', () => change({ design: Math.max(0, Number(design.value) || 0) }));
      const ids = on(system.id);
      const members = p.members.filter((m) => ids.includes(m.id));
      const components = p.components.filter((c) => ids.includes(c.id));
      const length = members.reduce((s, m) => s + Math.hypot(m.bx - m.ax, m.by - m.ay), 0);
      // Whether what carries it is big enough for what it is designed to carry.
      const lines: string[] = [];
      if (medium === 'other') lines.push(members.length || components.length ? 'Not sized here' : 'Nothing on it yet');
      else if (medium === 'power') {
        const watts = components.reduce((s, c) => s + Number(p.data?.[c.id]?.watts ?? FAMILY_WATTS[c.family] ?? 0), 0);
        const amps = system.design > 0 ? watts / system.design : 0;
        const breaker = BREAKERS.find((b) => b >= amps * 1.25);
        lines.push(`${watts} W, ${amps.toFixed(1)} A`);
        lines.push(breaker ? `${breaker} A breaker, ${CABLE[breaker]} mm² cable` : 'More than one 100 A circuit: split it');
        if (!breaker) warnings++;
      } else {
        // Water runs fast in fire mains, and only while they are in use.
        const limit = medium === 'air' || system.kind === 'fire' ? 6 : 2;
        // What each run carries: the terminals it feeds, if the runs make a network from a source; else the whole design flow.
        const carried = networkFlows(members, components, system.design / 1000);
        // Friction along the runs: air or water at room temperature, in sheet steel duct or steel pipe.
        const [density, viscosity, roughness] = medium === 'air' ? [1.2, 1.5e-5, 0.00015] : [1000, 1.0e-6, 0.000045];
        let friction = 0;
        // What each run loses, along it and at its fitting, to find the index run.
        const lost = new Map<string, number>();
        for (const m of members) {
          const flow = carried.get(m.id) ?? system.design / 1000;
          const round = m.role === 'pipe' || m.role === 'conduit';
          const area = round ? (Math.PI * m.width * m.width) / 4 : m.width * m.depth;
          const speed = area > 0 ? flow / area : 0;
          // Pressure lost along it: the friction factor for its size and speed, by its length over its hydraulic diameter.
          const across = round ? m.width : (2 * m.width * m.depth) / (m.width + m.depth || 1);
          const reynolds = (speed * across) / viscosity;
          if (reynolds > 1 && across > 0) {
            const factor = reynolds < 2300 ? 64 / reynolds : 0.25 / Math.log10(roughness / (3.7 * across) + 5.74 / reynolds ** 0.9) ** 2;
            const drop = ((factor * Math.hypot(m.bx - m.ax, m.by - m.ay, m.rise ?? 0)) / across) * ((density * speed * speed) / 2);
            friction += drop;
            lost.set(m.id, drop);
          }
          if (speed > limit) {
            warnings++;
            // The size that would bring it down to the limit.
            const need = flow / limit;
            const fix = round ? `needs ${Math.ceil((Math.sqrt((4 * need) / Math.PI) * 1000) / 5) * 5} mm` : `needs ${Math.ceil(((need / m.depth) * 1000) / 50) * 50} × ${Math.round(m.depth * 1000)} mm`;
            lines.push(`${store.label({ kind: 'member', id: m.id })}: ${speed.toFixed(1)} m/s, ${fix}`);
          }
        }
        if (carried.size) lines.unshift(`Flow shared among ${components.filter((c) => !isSource(c)).length} terminals`);
        // And at its fittings: a share of the velocity head at each, by the kind of fitting.
        const fittings = buildSchedule(store.project, 'Fittings');
        let atFittings = 0;
        fittings.rows.forEach((row, i) => {
          const m = members.find((x) => x.id === fittings.ids[i]);
          if (!m) return;
          const round = m.role === 'pipe' || m.role === 'conduit';
          const area = round ? (Math.PI * m.width * m.width) / 4 : m.width * m.depth;
          const speed = area > 0 ? (carried.get(m.id) ?? system.design / 1000) / area : 0;
          const k = ({ Elbow: 0.3, Tee: 1.0, Cross: 1.5, Coupling: 0.05 } as Record<string, number>)[String(row[0])] ?? 0.5;
          atFittings += (k * density * speed * speed) / 2;
          lost.set(m.id, (lost.get(m.id) ?? 0) + (k * density * speed * speed) / 2);
        });
        const pa = (v: number) => (v < 1000 ? `${v.toFixed(0)} Pa` : `${(v / 1000).toFixed(1)} kPa`);
        if (friction > 0) lines.push(`Pressure lost: ${pa(friction)} along its runs${atFittings > 0 ? ` and ${pa(atFittings)} at its fittings` : ''}, all added together`);
        // The index run: the way from the source to a terminal that loses the most. The fan or pump must give that
        // much; every other branch has pressure to spare, which its damper or valve takes up to balance the system.
        const ways = carried.size ? networkRuns(members, components).map((ids) => ids.reduce((t, id) => t + (lost.get(id) ?? 0), 0)) : [];
        if (ways.length > 1 && friction > 0) {
          const index = Math.max(...ways);
          const spare = ways.map((w) => index - w).filter((d) => d > 0.5);
          lines.push(`Index run: ${pa(index)}, which the ${medium === 'air' ? 'fan' : 'pump'} must give`);
          lines.push(spare.length ? `Balancing: ${spare.length} other branch${spare.length === 1 ? '' : 'es'} to throttle by ${pa(Math.min(...spare))}${spare.length > 1 ? ` to ${pa(Math.max(...spare))}` : ''}` : 'Balanced: every branch loses the same');
        }
        const notes = (carried.size ? 1 : 0) + (friction > 0 ? 1 : 0) + (carried.size && friction > 0 && components.filter((c) => !isSource(c)).length > 1 ? 2 : 0);
        if (lines.length === notes) lines.push(members.length && system.design ? `All within ${limit} m/s` : members.length ? 'Give a design flow to size it' : 'Nothing on it yet');
      }
      const show = el('button', { textContent: 'Show', title: 'Select what is on this system', disabled: !ids.length });
      show.addEventListener('click', () => {
        store.selectMany(ids.map((id) => store.find(id)).filter((s): s is NonNullable<typeof s> => !!s));
        say(`Selected the ${ids.length} elements of ${system.name}.`);
      });
      const del = el('button', { textContent: '✕', title: 'Delete this system; its elements stay' });
      del.addEventListener('click', () => put(systems.filter((s) => s.id !== system.id)));
      rows.append(
        el(
          'tr',
          {},
          el('td', {}, name),
          el('td', {}, kind),
          medium === 'other' ? el('td', { textContent: '–' }) : el('td', {}, design, medium === 'power' ? ' V' : ' L/s'),
          el('td', { class: 'text', textContent: `${members.length} runs (${length.toFixed(1)} m), ${components.length} items` }),
          el('td', { class: 'text', textContent: lines.join('; ') }),
          el('td', { class: 'row' }, show, del),
        ),
      );
    }
    const add = el('button', { textContent: 'Add system' });
    add.addEventListener('click', () => put([...systems, { id: newId('system'), name: `System ${systems.length + 1}`, kind: 'supply air', design: 0 }]));
    body.replaceChildren(
      el('p', { class: 'note', textContent: 'Put ducts, pipes, cable runs and equipment on a system from Properties. Air and fire mains are checked against 6 m/s and other water against 2 m/s at the design flow; a circuit\'s load gives its current, breaker and cable. Where the runs join into a network with terminals on it (diffusers, fixtures) the design flow is shared equally among the terminals and each run carries what it feeds, from the equipment outward; otherwise every run is taken to carry the whole design flow.' }),
      el('div', { class: 'table' }, systems.length ? table : el('div', { class: 'empty', textContent: 'No systems yet.' })),
      el('div', { class: 'row' }, add),
    );
    foot.textContent = systems.length ? (warnings ? `${warnings} run${warnings === 1 ? ' is' : 's are'} too small for the design flow.` : 'Nothing is undersized.') : '';
  }
  render();
}

/** The sideways load put on every frame at each of its floors, in kN, as last set in the Structural analysis. */
let sidewaysLoad = 0;

/** Structural analysis: each beam as a span resting on, built in at, or cantilevering from its supports, each column under its load, and the reinforcement schedule. */
export function openStructure(store: Store): void {
  const { body, foot } = dialog('Structural analysis', true);
  body.classList.add('stack');
  const p = store.project;
  const material = (id: string | undefined, fallback: string) => p.materials.find((m) => m.id === (id ?? fallback)) ?? p.materials.find((m) => m.id === fallback);
  // Stiffness by what the material is: steel, timber, or concrete and masonry.
  const modulus = (density: number) => (density > 7000 ? 200e9 : density < 1000 ? 11e9 : 30e9);
  const beams = el('table');
  beams.createTHead().append(el('tr', {}, ...['Beam', 'Span (m)', 'Load (kN/m)', 'Moment (kNm)', 'Shear (kN)', 'Deflection (mm)', 'Limit (mm)', 'Supports', ''].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
  let failing = 0;
  for (const m of p.members.filter((x) => x.role === 'beam')) {
    const span = Math.hypot(m.bx - m.ax, m.by - m.ay);
    const mat = material(m.materialId, 'concrete');
    const density = mat?.density ?? 2400;
    const self = (density * m.width * m.depth * 9.81) / 1000; // kN/m
    const w = self + Number(p.data?.[m.id]?.load ?? 0);
    const inertia = (m.width * m.depth ** 3) / 12;
    // How it is held decides the worst moment, shear and sag: resting on both ends wL²/8 and 5wL⁴/384EI; built in
    // at both wL²/12 and wL⁴/384EI; a cantilever wL²/2, wL and wL⁴/8EI, and it may sag to a 180th of its length.
    const held = String(p.data?.[m.id]?.supports ?? '');
    const [kM, kV, kD, over, heldAs] = held === 'fixed' ? [1 / 12, 0.5, 1 / 384, 250, 'Fixed'] : held === 'cantilever' ? [0.5, 1, 1 / 8, 180, 'Cantilever'] : [1 / 8, 0.5, 5 / 384, 250, 'Pinned'];
    const deflection = ((kD * w * 1000 * span ** 4) / (modulus(density) * inertia)) * 1000;
    const limit = (span * 1000) / over;
    if (deflection > limit) failing++;
    beams.createTBody().append(
      el('tr', {}, el('td', { class: 'text', textContent: store.label({ kind: 'member', id: m.id }) ?? 'Beam' }), el('td', { textContent: span.toFixed(2) }), el('td', { textContent: w.toFixed(2) }), el('td', { textContent: (kM * w * span * span).toFixed(1) }), el('td', { textContent: (kV * w * span).toFixed(1) }), el('td', { textContent: deflection.toFixed(1) }), el('td', { textContent: `${limit.toFixed(1)} (L/${over})` }), el('td', { class: 'text', textContent: heldAs }), el('td', { class: 'text', textContent: deflection > limit ? 'Too flexible' : 'OK' })),
    );
  }
  const columns = el('table');
  columns.createTHead().append(el('tr', {}, ...['Column', 'Section (mm)', 'Load (kN)', 'Stress (MPa)'].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
  for (const c of p.columns) {
    const load = Number(p.data?.[c.id]?.load ?? 0);
    const self = ((material(c.materialId, 'concrete')?.density ?? 2400) * c.width * c.depth * c.height * 9.81) / 1000;
    columns.createTBody().append(
      el('tr', {}, el('td', { class: 'text', textContent: store.label({ kind: 'column', id: c.id }) ?? 'Column' }), el('td', { textContent: `${Math.round(c.width * 1000)} × ${Math.round(c.depth * 1000)}` }), el('td', { textContent: (load + self).toFixed(1) }), el('td', { textContent: (((load + self) * 1000) / (c.width * c.depth) / 1e6).toFixed(2) })),
    );
  }
  // A sideways load, such as wind, on every frame at each of its floors.
  const push = el('input', { type: 'number', value: String(sidewaysLoad), step: '1', min: '0' });
  push.style.width = '6em';
  push.addEventListener('change', () => {
    sidewaysLoad = Math.max(0, Number(push.value) || 0);
    (body.closest('dialog') as HTMLDialogElement | null)?.close();
    openStructure(store);
  });
  const sideways = el('label', { class: 'field' }, 'Sideways load on each frame at every floor, such as wind (kN)', push);
  // Frames: the beams that lie in one line on plan, with the columns under that line, as a frame in that upright plane.
  const frames = el('table');
  frames.createTHead().append(el('tr', {}, ...['Member', 'Length (m)', 'Moment at its start (kNm)', 'Greatest in the span (kNm)', 'Moment at its end (kNm)', 'Axial (kN)', 'Shear (kN)'].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
  {
    const beamsOf = p.members.filter((x) => x.role === 'beam' && Math.hypot(x.bx - x.ax, x.by - x.ay) > 0.1);
    const taken = new Set<string>();
    let number = 0;
    for (const first of beamsOf) {
      if (taken.has(first.id)) continue;
      const len = Math.hypot(first.bx - first.ax, first.by - first.ay);
      const [ux, uy] = [(first.bx - first.ax) / len, (first.by - first.ay) / len];
      const along = (x: number, y: number) => (x - first.ax) * ux + (y - first.ay) * uy;
      const off = (x: number, y: number) => Math.abs(-(x - first.ax) * uy + (y - first.ay) * ux);
      const inLine = beamsOf.filter((m) => !taken.has(m.id) && off(m.ax, m.ay) < 0.05 && off(m.bx, m.by) < 0.05);
      inLine.forEach((m) => taken.add(m.id));
      const posts = p.columns.filter((c) => off(c.x, c.y) < 0.3);
      if (!posts.length) continue;
      const elevation = (levelId: string) => p.levels.find((l) => l.id === levelId)?.elevation ?? 0;
      // Nodes in the frame's plane: how far along the line, and how high.
      const nodes: { s: number; z: number; fix: [boolean, boolean, boolean] }[] = [];
      const node = (at: number, z: number, reachS = 0.3, reachZ = 0.6) => {
        const found = nodes.findIndex((n) => Math.abs(n.s - at) < reachS && Math.abs(n.z - z) < reachZ);
        return found >= 0 ? found : nodes.push({ s: at, z, fix: [false, false, false] }) - 1;
      };
      const parts: FrameMember[] = [];
      const names: string[] = [];
      for (const c of posts) {
        const [base, at] = [elevation(c.levelId), along(c.x, c.y)];
        const [a, b] = [node(at, base, 0.3, 0.05), node(at, base + c.height, 0.3, 0.05)];
        parts.push({ a, b, e: modulus(material(c.materialId, 'concrete')?.density ?? 2400), area: c.width * c.depth, inertia: (c.width * c.depth ** 3) / 12, load: 0 });
        names.push(store.label({ kind: 'column', id: c.id }) ?? 'Column');
      }
      // A column's foot is built in, unless another column stands under it.
      parts.forEach((m) => {
        if (!parts.some((o) => o.b === m.a)) nodes[m.a].fix = [true, true, true];
      });
      const tops = nodes.map((n, i) => ({ ...n, i }));
      for (const m of inLine) {
        const z = elevation(m.levelId) + (m.offset ?? 0);
        const [s0, s1] = [along(m.ax, m.ay), along(m.bx, m.by)].sort((x, y) => x - y);
        // It is cut where it passes over a column, so that the column holds it there.
        const stops = [s0, ...tops.filter((n) => n.s > s0 + 0.3 && n.s < s1 - 0.3 && Math.abs(n.z - z) < 0.6).map((n) => n.s).sort((x, y) => x - y), s1];
        const mat = material(m.materialId, 'concrete');
        const density = mat?.density ?? 2400;
        const load = ((density * m.width * m.depth * 9.81) / 1000 + Number(p.data?.[m.id]?.load ?? 0)) * 1000;
        for (let i = 0; i + 1 < stops.length; i++) {
          const [a, b] = [node(stops[i], z), node(stops[i + 1], z)];
          if (a === b) continue;
          parts.push({ a, b, e: modulus(density), area: m.width * m.depth, inertia: (m.width * m.depth ** 3) / 12, load });
          names.push(`${store.label({ kind: 'member', id: m.id }) ?? 'Beam'}${stops.length > 2 ? `, span ${i + 1}` : ''}`);
        }
      }
      // A beam end that no column holds rests on something else: held in place, free to turn.
      nodes.forEach((n, i) => {
        if (parts.filter((m) => m.a === i || m.b === i).length === 1 && !n.fix[2]) n.fix = [true, true, false];
      });
      // A sideways load at each floor: on the first joint of every height that beams sit at.
      const floors = [...new Set(parts.filter((m) => m.load).map((m) => nodes[m.a].z))];
      const pushes = sidewaysLoad ? floors.map((z) => ({ node: nodes.findIndex((n) => n.z === z), along: sidewaysLoad * 1000, up: 0 })) : [];
      const solved = solveFrame(nodes.map((n) => ({ x: n.s, y: n.z, fix: n.fix })), parts, pushes);
      if (!solved) continue;
      number++;
      const body2 = frames.createTBody();
      body2.append(el('tr', { class: 'group' }, el('td', { class: 'text', textContent: `Frame ${number}: ${inLine.length} beam${inLine.length === 1 ? '' : 's'} and ${posts.length} column${posts.length === 1 ? '' : 's'}; its joints move ${(solved.sway * 1000).toFixed(1)} mm sideways and ${(solved.sag * 1000).toFixed(1)} mm down at most` })));
      (body2.rows[0].cells[0] as HTMLTableCellElement).colSpan = 7;
      solved.members.forEach((r, i) => {
        const kn = (v: number) => (v / 1000).toFixed(1);
        body2.append(el('tr', {}, el('td', { class: 'text', textContent: names[i] }), el('td', { textContent: r.length.toFixed(2) }), el('td', { textContent: kn(r.start) }), el('td', { textContent: parts[i].load ? kn(r.span) : '' }), el('td', { textContent: kn(r.end) }), el('td', { textContent: kn(r.axial) }), el('td', { textContent: kn(r.shear) })));
      });
    }
  }
  // Reinforcement: main bars along the element, links around it.
  const bars = el('table');
  bars.createTHead().append(el('tr', {}, ...['Element', 'Main bars', 'Bar length (m)', 'Links', 'Steel (kg)'].map((h, i) => el('th', { textContent: h, class: i ? '' : 'text' }))));
  let steel = 0;
  // Slabs carry a mesh: bars both ways at a spacing.
  for (const s of p.slabs) {
    const r = p.data?.[s.id]?.rebar;
    if (!r) continue;
    const area = Math.abs(s.points.reduce((sum, q, i) => sum + q.x * s.points[(i + 1) % s.points.length].y - s.points[(i + 1) % s.points.length].x * q.y, 0)) / 2;
    // Each square metre holds a metre of bar for every spacing, each way.
    const kg = ((area * 2 * 1000) / r.links) * ((r.diameter * r.diameter) / 162);
    steel += kg;
    bars.createTBody().append(
      el('tr', {}, el('td', { class: 'text', textContent: store.label({ kind: 'slab', id: s.id }) ?? 'Slab' }), el('td', { textContent: `${r.diameter} mm mesh at ${r.links} both ways` }), el('td', { textContent: `${area.toFixed(1)} m²` }), el('td', { textContent: '' }), el('td', { textContent: kg.toFixed(1) })),
    );
  }
  // Path reinforcement: bars square to a model line, one at each spacing along it.
  for (const d of p.details.filter((x) => x.shape === 'model')) {
    const r = p.data?.[d.id]?.pathRebar;
    if (!r) continue;
    const count = d.points.slice(1).reduce((n, q, i) => n + Math.floor((Math.hypot(q.x - d.points[i].x, q.y - d.points[i].y) * 1000) / Math.max(r.spacing, 50)) + 1, 0);
    const kg = ((count * r.length) / 1000) * ((r.diameter * r.diameter) / 162);
    steel += kg;
    bars.createTBody().append(
      el('tr', {}, el('td', { class: 'text', textContent: 'Path reinforcement' }), el('td', { textContent: `${count} × ${r.diameter} mm at ${r.spacing}` }), el('td', { textContent: (r.length / 1000).toFixed(2) }), el('td', { textContent: '-' }), el('td', { textContent: kg.toFixed(0) })),
    );
  }
  const reinforced: [string, string, number, number, number][] = [
    ...p.columns.map((c) => [c.id, store.label({ kind: 'column', id: c.id }) ?? 'Column', c.height, c.width, c.depth] as [string, string, number, number, number]),
    ...p.members.filter((m) => m.role === 'beam' || m.role === 'strip').map((m) => [m.id, store.label({ kind: 'member', id: m.id }) ?? 'Beam', Math.hypot(m.bx - m.ax, m.by - m.ay), m.width, m.depth] as [string, string, number, number, number]),
  ];
  for (const [id, name, length, width, depth] of reinforced) {
    const r = p.data?.[id]?.rebar as { bars: number; diameter: number; links: number } | undefined;
    if (!r) continue;
    // A bar weighs its diameter squared over 162, in kilograms a metre. Links are 8 mm, 40 mm inside the face.
    const main = r.bars * length * (r.diameter * r.diameter) / 162;
    const count = Math.floor((length * 1000) / r.links) + 1;
    const around = 2 * (width - 0.08 + depth - 0.08) + 0.2;
    const links = count * around * (8 * 8) / 162;
    steel += main + links;
    bars.createTBody().append(
      el('tr', {}, el('td', { class: 'text', textContent: name }), el('td', { textContent: `${r.bars} × ${r.diameter} mm` }), el('td', { textContent: length.toFixed(2) }), el('td', { textContent: `${count} × 8 mm at ${r.links}` }), el('td', { textContent: (main + links).toFixed(1) })),
    );
  }
  const section = (title: string, table: HTMLTableElement, empty: string) => [el('h4', { textContent: title }), el('div', { class: 'table' }, table.tBodies[0]?.rows.length ? table : el('div', { class: 'empty', textContent: empty }))];
  body.append(
    el('p', { class: 'note', textContent: 'A first check, not a design. Under Frames, beams that lie in one line with columns under them are solved together as a frame in that upright plane (stiffness method, feet built in, under gravity and the sideways load given; moments are positive where the member sags). Under Beams, each beam is taken as simply supported between its ends under its own weight and the line load set in Properties; each column carries its own weight and its axial load. Set loads and reinforcement in Properties.' }),
    ...section('Beams', beams, 'No beams in the model.'),
    ...section('Columns', columns, 'No columns in the model.'),
    sideways,
    ...section('Frames: beams and columns in one line, working together', frames, 'No beam meets a column in its own line, so there is no frame to analyse.'),
    ...section('Reinforcement', bars, 'No reinforcement set. Select a column, beam or wall foundation and give it bars in Properties.'),
  );
  foot.textContent = `${failing ? `${failing} beam${failing === 1 ? ' deflects' : 's deflect'} more than span/250. ` : ''}${steel ? `${steel.toFixed(0)} kg of reinforcement.` : ''}`;
}

/** View properties of the plan: where it is cut, how much detail it shows, and what it is cropped to. */
export function openViewProperties(store: Store, view: ViewSettings): void {
  const { body, foot } = dialog('Plan view properties', false);
  body.classList.add('stack');
  const cut = el('input', { type: 'number', value: String(Math.round(view.cutHeight * 1000)), step: '100', min: '0' });
  cut.addEventListener('change', () => {
    view.cutHeight = Math.max(0, Number(cut.value) / 1000 || 0);
    view.changed();
    state();
  });
  const pick = (options: [string, string][], value: string, apply: (v: string) => void) => {
    const s = el('select');
    s.append(...options.map(([v, t]) => new Option(t, v)));
    s.value = value;
    s.addEventListener('change', () => {
      apply(s.value);
      view.changed();
      state();
    });
    return s;
  };
  const detail = pick([['coarse', 'Coarse: walls solid, doors without swings'], ['medium', 'Medium'], ['fine', 'Fine: wall layers shown']], view.detail, (v) => (view.detail = v as ViewSettings['detail']));
  const existing = pick([['grey', 'Greyed'], ['normal', 'As new work'], ['hide', 'Hidden']], view.phaseShow.existing, (v) => (view.phaseShow.existing = v as typeof view.phaseShow.existing));
  const demolished = pick([['red', 'In red'], ['hide', 'Hidden']], view.phaseShow.demolished, (v) => (view.phaseShow.demolished = v as typeof view.phaseShow.demolished));
  const depth = pick([['below', 'Down to the level below, shown faintly'], ['level', 'This level only']], view.showBelow ? 'below' : 'level', (v) => (view.showBelow = v === 'below'));
  const callouts = store.project.details.filter((d) => d.shape === 'callout');
  const crop = pick([['', 'Not cropped'], ['extent', 'The model on this level'], ...callouts.map((d) => [d.id, `Callout: ${d.name ?? 'unnamed'}`] as [string, string])], view.crop, (v) => (view.crop = v));
  function state(): void {
    foot.textContent = `Cut at ${Math.round(view.cutHeight * 1000)} mm above the level: doors and windows whose sill is at or above it are not cut and do not show.`;
  }
  body.append(
    el('p', { class: 'note', textContent: 'These apply to the plan window. A crop shows only what is inside its frame; draw a callout on the plan to crop to a region of your choosing.' }),
    el('label', { class: 'field' }, 'Cut plane height (mm)', cut),
    el('label', { class: 'field' }, 'Detail level', detail),
    el('label', { class: 'field' }, 'Crop region', crop),
    el('label', { class: 'field' }, 'View depth', depth),
    el('p', { class: 'note', textContent: 'Phase filter: how the views show other phases\' work when a phase is chosen to view by.' }),
    el('label', { class: 'field' }, 'Existing work', existing),
    el('label', { class: 'field' }, 'Demolished work', demolished),
  );
  state();
}

/** General notes: the numbered notes a note block on a sheet shows. */
export function openNotes(store: Store, say: Say, onClose: () => void): void {
  const { box, body, foot } = dialog('General notes', false);
  body.classList.add('stack');
  box.addEventListener('close', onClose);
  const text = el('textarea', { value: (store.project.notes ?? []).join('\n'), rows: 12 });
  text.setAttribute('aria-label', 'General notes, one a line');
  text.style.width = '100%';
  text.addEventListener('change', () => {
    try {
      store.putNotes(text.value.split('\n'));
      foot.textContent = `${store.project.notes?.length ?? 0} notes. Add "General notes" to a sheet from Edit sheet.`;
    } catch (err) {
      say((err as Error).message, true);
    }
  });
  body.append(el('p', { class: 'note', textContent: 'One note a line. They are numbered in this order in the note block.' }), text);
  foot.textContent = `${store.project.notes?.length ?? 0} notes.`;
}

/** Filter the selection: keep only the kinds of element ticked. */
export function openSelectionFilter(store: Store, say: Say): void {
  const { box, body, foot } = dialog('Filter selection', false);
  body.classList.add('stack');
  const all = store.allSelected;
  const kinds = new Map<string, number>();
  const kindOf = (sel: { kind: SelectionKind; id: string }) => {
    const item = (store.project as unknown as Record<string, { id: string; kind?: string; role?: string; shape?: string }[]>)[`${sel.kind}s`]?.find((x) => x.id === sel.id);
    return item?.kind && sel.kind !== 'dimension' ? item.kind : (item?.role ?? item?.shape ?? sel.kind);
  };
  for (const sel of all) kinds.set(kindOf(sel), (kinds.get(kindOf(sel)) ?? 0) + 1);
  const boxes = [...kinds].map(([kind, count]) => {
    const input = el('input', { type: 'checkbox', checked: true });
    return { kind, input, row: el('label', { class: 'field' }, `${kind[0].toUpperCase()}${kind.slice(1)} (${count})`, input) };
  });
  const apply = el('button', { textContent: 'Keep the ticked kinds' });
  apply.addEventListener('click', () => {
    const keep = new Set(boxes.filter((b) => b.input.checked).map((b) => b.kind));
    const kept = all.filter((sel) => keep.has(kindOf(sel)));
    if (kept.length) store.selectMany(kept);
    else store.select(null);
    say(`${kept.length} of ${all.length} elements kept in the selection.`);
    box.close();
  });
  body.append(...(all.length ? [...boxes.map((b) => b.row), el('div', { class: 'row' }, apply)] : [el('div', { class: 'empty', textContent: 'Nothing is selected. Drag a box round elements in the plan first.' })]));
  foot.textContent = `${all.length} selected, of ${kinds.size} kind${kinds.size === 1 ? '' : 's'}.`;
}

/** Warnings: things in the model that are probably mistakes. Clicking one selects what it is about. */
export function openWarnings(store: Store, say: Say): void {
  const { box, body, foot } = dialog('Review warnings', true);
  const p = store.project;
  const found: [string, { kind: SelectionKind; id: string }[]][] = [];
  const name = (sel: { kind: SelectionKind; id: string }) => store.label(sel) ?? sel.kind;
  const near = (a: number, b: number) => Math.abs(a - b) < 0.005;
  p.walls.forEach((w, i) => {
    const sel = { kind: 'wall' as const, id: w.id };
    const length = Math.hypot(w.bx - w.ax, w.by - w.ay);
    if (length < 0.05) found.push([`${name(sel)} is shorter than 50 mm.`, [sel]]);
    for (const o of p.walls.slice(i + 1)) {
      if (o.levelId !== w.levelId) continue;
      const same = (near(w.ax, o.ax) && near(w.ay, o.ay) && near(w.bx, o.bx) && near(w.by, o.by)) || (near(w.ax, o.bx) && near(w.ay, o.by) && near(w.bx, o.ax) && near(w.by, o.ay));
      if (same) found.push([`${name(sel)} and ${name({ kind: 'wall', id: o.id })} are in the same place.`, [sel, { kind: 'wall', id: o.id }]]);
    }
    // Doors and windows that run into each other, or past the end of their wall.
    const openings = p.openings.filter((o) => o.wallId === w.id).sort((a, b) => a.offset - b.offset);
    openings.forEach((o, k) => {
      const here = { kind: 'opening' as const, id: o.id };
      if (o.offset - o.width / 2 < -0.001 || o.offset + o.width / 2 > length + 0.001) found.push([`${name(here)} runs past the end of ${name(sel)}.`, [here, sel]]);
      const next = openings[k + 1];
      if (next && o.offset + o.width / 2 > next.offset - next.width / 2 + 0.001) found.push([`${name(here)} overlaps ${name({ kind: 'opening', id: next.id })}.`, [here, { kind: 'opening', id: next.id }]]);
      if (o.sill + o.height > w.height + 0.001) found.push([`${name(here)} is taller than ${name(sel)}.`, [here, sel]]);
    });
  });
  for (const r of p.rooms) {
    const area = Math.abs(r.points.reduce((s, q, i) => s + q.x * r.points[(i + 1) % r.points.length].y - r.points[(i + 1) % r.points.length].x * q.y, 0)) / 2;
    if (area < 1) found.push([`Room "${r.name}" is under 1 m².`, [{ kind: 'room', id: r.id }]]);
  }
  for (const t of p.tags) if (!store.find(t.target.id)) found.push(['A tag points at an element that is gone.', [{ kind: 'tag', id: t.id }]]);
  for (const c of p.columns.filter((c, i) => p.columns.findIndex((o) => o.levelId === c.levelId && near(o.x, c.x) && near(o.y, c.y)) !== i)) {
    found.push([`${name({ kind: 'column', id: c.id })} stands where another column already is.`, [{ kind: 'column', id: c.id }]]);
  }
  const table = el('table');
  const rows = table.createTBody();
  found.forEach(([text, sels], i) => {
    const tr = el('tr', {}, el('td', { textContent: String(i + 1) }), el('td', { class: 'text', textContent: text }));
    tr.style.cursor = 'pointer';
    tr.title = 'Select what this is about';
    tr.addEventListener('click', () => {
      store.selectMany(sels);
      say(text);
      box.close();
    });
    rows.append(tr);
  });
  body.append(el('div', { class: 'table' }, found.length ? table : el('div', { class: 'empty', textContent: 'No warnings: nothing looks wrong.' })));
  foot.textContent = `${found.length} warning${found.length === 1 ? '' : 's'}. Checked: short and doubled walls, doors and windows that overlap or do not fit, tiny rooms, orphan tags, doubled columns.`;
}

/** Keyboard shortcuts: the key that starts each tool. */
export function openShortcuts(shortcuts: Record<string, string>, tools: [string, string][], save: () => void): void {
  const { body, foot } = dialog('Keyboard shortcuts', false);
  body.classList.add('stack');
  function render(): void {
    const table = el('table');
    table.createTHead().append(el('tr', {}, ...['Tool', 'Key'].map((h) => el('th', { textContent: h, class: 'text' }))));
    const rows = table.createTBody();
    for (const [tool, label] of tools) {
      const current = Object.entries(shortcuts).find(([, t]) => t === tool)?.[0] ?? '';
      const input = el('input', { value: current.toUpperCase(), maxLength: 1 });
      input.setAttribute('aria-label', `Key for ${label}`);
      input.style.width = '3em';
      input.addEventListener('change', () => {
        const key = input.value.trim().toLowerCase();
        if (key && !/^[a-z0-9]$/.test(key)) return void (foot.textContent = 'A shortcut is one letter or digit.');
        // A key starts one tool: taking it for this one frees it from the other.
        for (const [k, t] of Object.entries(shortcuts)) if (t === tool || k === key) delete shortcuts[k];
        if (key) shortcuts[key] = tool;
        save();
        foot.textContent = key ? `${key.toUpperCase()} now starts ${label}.` : `${label} has no shortcut.`;
        render();
      });
      rows.append(el('tr', {}, el('td', { class: 'text', textContent: label }), el('td', {}, input)));
    }
    body.replaceChildren(el('p', { class: 'note', textContent: 'Type a letter or digit beside a tool, or clear it. Undo, redo, copy, paste and delete keep their usual keys. Kept in this browser.' }), el('div', { class: 'table' }, table));
  }
  render();
}

/**
 * A precast wall's panels as shop drawings: each panel seen from its face, with its size, the openings cast
 * into it, its two lifting inserts and its weight. Exported for the checks.
 */
export function precastPanels(p: Project, wallId: string): { mark: string; from: number; width: number; height: number; thickness: number; weight: number; openings: { x: number; y: number; width: number; height: number }[]; inserts: number[] }[] {
  const wall = p.walls.find((w) => w.id === wallId);
  const most = Number(p.data?.[wallId]?.precast ?? 0);
  if (!wall || most < 0.3) return [];
  const length = Math.hypot(wall.bx - wall.ax, wall.by - wall.ay);
  const count = Math.max(1, Math.ceil(length / most - 1e-9));
  const number = p.walls.filter((w) => p.data?.[w.id]?.precast !== undefined).findIndex((w) => w.id === wallId) + 1;
  return [...Array(count).keys()].map((i) => {
    const [from, to] = [(length * i) / count, (length * (i + 1)) / count];
    // The part of each door and window that falls in this panel.
    const openings = p.openings
      .filter((o) => o.wallId === wallId)
      .map((o) => ({ x0: Math.max(from, o.offset - o.width / 2), x1: Math.min(to, o.offset + o.width / 2), y: o.sill, height: Math.min(o.height, wall.height - o.sill) }))
      .filter((o) => o.x1 - o.x0 > 0.01 && o.height > 0.01)
      .map((o) => ({ x: o.x0 - from, y: o.y, width: o.x1 - o.x0, height: o.height }));
    const holes = openings.reduce((t, o) => t + o.width * o.height, 0);
    const width = to - from;
    return { mark: `P${number}.${i + 1}`, from, width, height: wall.height, thickness: wall.thickness, weight: Math.round(Math.max(0, width * wall.height - holes) * wall.thickness * 2400), openings, inserts: [width * 0.2, width * 0.8] };
  });
}

/** One panel's shop drawing as an SVG picture, drawn at a fixed number of pixels to the metre. */
function panelSvg(panel: ReturnType<typeof precastPanels>[number], text: (metres: number) => string): string {
  const k = 60;
  const [pad, w, h] = [70, panel.width * k, panel.height * k];
  const y = (up: number) => pad + h - up * k;
  const dim = (x1: number, y1: number, x2: number, y2: number, label: string, upright: boolean) =>
    `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="#444" stroke-width="1"/>` +
    `<text x="${(x1 + x2) / 2}" y="${(y1 + y2) / 2}" font-size="12" text-anchor="middle" ${upright ? `transform="rotate(-90 ${(x1 + x2) / 2 - 6} ${(y1 + y2) / 2})" dx="-6"` : 'dy="-5"'} fill="#222">${label}</text>`;
  const parts = [
    `<rect x="${pad}" y="${pad}" width="${w}" height="${h}" fill="#eef0f4" stroke="#111" stroke-width="2"/>`,
    ...panel.openings.map((o) => `<rect x="${pad + o.x * k}" y="${y(o.y + o.height)}" width="${o.width * k}" height="${o.height * k}" fill="#fff" stroke="#111" stroke-width="1.5"/><text x="${pad + (o.x + o.width / 2) * k}" y="${y(o.y + o.height / 2)}" font-size="11" text-anchor="middle" fill="#444">${text(o.width)} × ${text(o.height)}</text>`),
    ...panel.inserts.map((x) => `<path d="M${pad + x * k - 6} ${pad} v-10 h12 v10" fill="none" stroke="#b0452f" stroke-width="2"/><text x="${pad + x * k}" y="${pad - 16}" font-size="10" text-anchor="middle" fill="#b0452f">${text(x)}</text>`),
    dim(pad, pad + h + 28, pad + w, pad + h + 28, text(panel.width), false),
    dim(pad - 28, pad, pad - 28, pad + h, text(panel.height), true),
    `<text x="${pad}" y="${pad + h + 54}" font-size="12" fill="#222">${panel.mark}: ${text(panel.thickness)} thick, ${panel.weight} kg, 2 lifting inserts</text>`,
  ];
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${Math.max(w + pad * 2, 460)} ${h + pad * 2}" width="${Math.max(w + pad * 2, 460)}" height="${h + pad * 2}" style="width:${Math.max(w + pad * 2, 460)}px;height:${h + pad * 2}px;flex:none;fill:none;stroke:none" font-family="system-ui, sans-serif">${parts.join('')}</svg>`;
}

/** Shop drawings for a precast wall: every panel drawn with its sizes, to look over and to save as SVG files. */
export function openShopDrawings(store: Store, wallId: string, text: (metres: number) => string, say: Say): void {
  const { body, foot } = dialog('Precast shop drawings', true);
  body.classList.add('stack');
  const panels = precastPanels(store.project, wallId);
  if (!panels.length) return void body.append(el('div', { class: 'empty', textContent: 'This wall is not cast in panels: tick "Precast, in panels" in its Properties.' }));
  body.append(el('p', { class: 'note', textContent: `${panels.length} panel${panels.length === 1 ? '' : 's'}, each seen from its face: its size, the openings cast into it, where its two lifting inserts sit from its left edge, and its weight as concrete at 2400 kg/m³. Reinforcement and cast-in fixings are not drawn.` }));
  const drawings = panels.map((panel) => panelSvg(panel, text));
  for (const svg of drawings) {
    const holder = el('div');
    holder.style.overflow = 'auto';
    holder.style.flex = 'none';
    holder.innerHTML = svg;
    body.append(holder);
  }
  const save = el('button', { textContent: 'Save as SVG files' });
  save.addEventListener('click', () => {
    panels.forEach((panel, i) => {
      const a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([drawings[i]], { type: 'image/svg+xml' }));
      a.download = `${panel.mark}.svg`;
      a.click();
      URL.revokeObjectURL(a.href);
    });
    say(`Saved ${panels.length} shop drawing${panels.length === 1 ? '' : 's'} as SVG.`);
  });
  foot.prepend(save);
}

/** A member of a plane frame: its two nodes, its stiffness, and a load spread along it, downward, in N/m. */
export interface FrameMember {
  a: number;
  b: number;
  e: number;
  area: number;
  inertia: number;
  load: number;
}

/**
 * Solve a plane frame by the stiffness method. Each node has a place (x along, y up) and which of its
 * movements are held (along, up, turning). Loads act downward along members; `forces` are loads on the
 * joints themselves, along and up, in newtons. Returns for each member its
 * length, the bending moment at its start and end and the greatest in its span (positive where it sags,
 * in Nm), its axial force (positive in compression) and its greatest shear, with the frame's greatest
 * sideways and downward movement; or null if the frame is not held well enough to stand.
 */
export function solveFrame(
  nodes: { x: number; y: number; fix: [boolean, boolean, boolean] }[],
  members: FrameMember[],
  forces: { node: number; along: number; up: number }[] = [],
): { members: { length: number; start: number; span: number; end: number; axial: number; shear: number }[]; sway: number; sag: number } | null {
  const n = nodes.length * 3;
  const K = Array.from({ length: n }, () => new Float64Array(n));
  const F = new Float64Array(n);
  const local = members.map((m) => {
    const [dx, dy] = [nodes[m.b].x - nodes[m.a].x, nodes[m.b].y - nodes[m.a].y];
    const L = Math.hypot(dx, dy);
    const [c, s] = [dx / L, dy / L];
    const [ea, ei] = [(m.e * m.area) / L, m.e * m.inertia];
    const k = [
      [ea, 0, 0, -ea, 0, 0],
      [0, (12 * ei) / L ** 3, (6 * ei) / L ** 2, 0, (-12 * ei) / L ** 3, (6 * ei) / L ** 2],
      [0, (6 * ei) / L ** 2, (4 * ei) / L, 0, (-6 * ei) / L ** 2, (2 * ei) / L],
      [-ea, 0, 0, ea, 0, 0],
      [0, (-12 * ei) / L ** 3, (-6 * ei) / L ** 2, 0, (12 * ei) / L ** 3, (-6 * ei) / L ** 2],
      [0, (6 * ei) / L ** 2, (2 * ei) / L, 0, (-6 * ei) / L ** 2, (4 * ei) / L],
    ];
    // From the frame's axes to the member's own: along it, and square to it.
    const T = [
      [c, s, 0, 0, 0, 0],
      [-s, c, 0, 0, 0, 0],
      [0, 0, 1, 0, 0, 0],
      [0, 0, 0, c, s, 0],
      [0, 0, 0, -s, c, 0],
      [0, 0, 0, 0, 0, 1],
    ];
    // The load is downward: its part square to the member bends it, its part along it presses it.
    const [across, down] = [-m.load * c, -m.load * s];
    const held = [(-down * L) / 2, (-across * L) / 2, (-across * L * L) / 12, (-down * L) / 2, (-across * L) / 2, (across * L * L) / 12];
    const dof = [m.a * 3, m.a * 3 + 1, m.a * 3 + 2, m.b * 3, m.b * 3 + 1, m.b * 3 + 2];
    for (let i = 0; i < 6; i++) {
      for (let j = 0; j < 6; j++) {
        let v = 0;
        for (let a = 0; a < 6; a++) for (let b = 0; b < 6; b++) v += T[a][i] * k[a][b] * T[b][j];
        K[dof[i]][dof[j]] += v;
      }
      let f = 0;
      for (let a = 0; a < 6; a++) f += T[a][i] * held[a];
      F[dof[i]] -= f;
    }
    return { L, k, T, held, dof, across };
  });
  // Loads put on the joints themselves, such as wind at a floor.
  for (const f of forces) {
    F[f.node * 3] += f.along;
    F[f.node * 3 + 1] += f.up;
  }
  // Movements that are held are taken out; the rest are solved for.
  const free = [...Array(n).keys()].filter((i) => !nodes[Math.floor(i / 3)].fix[i % 3]);
  const A = free.map((i) => [...free.map((j) => K[i][j]), F[i]]);
  for (let col = 0; col < free.length; col++) {
    let pivot = col;
    for (let r = col + 1; r < free.length; r++) if (Math.abs(A[r][col]) > Math.abs(A[pivot][col])) pivot = r;
    if (Math.abs(A[pivot][col]) < 1e-6) return null;
    [A[col], A[pivot]] = [A[pivot], A[col]];
    for (let r = col + 1; r < free.length; r++) {
      const f = A[r][col] / A[col][col];
      if (f) for (let j = col; j <= free.length; j++) A[r][j] -= f * A[col][j];
    }
  }
  const d = new Float64Array(n);
  for (let r = free.length - 1; r >= 0; r--) {
    let v = A[r][free.length];
    for (let j = r + 1; j < free.length; j++) v -= A[r][j] * d[free[j]];
    d[free[r]] = v / A[r][r];
  }
  const out = local.map((m) => {
    const own = m.T.map((row) => row.reduce((t, v, j) => t + v * d[m.dof[j]], 0));
    const f = m.k.map((row, i) => row.reduce((t, v, j) => t + v * own[j], 0) + m.held[i]);
    // Sagging moment along it: from its start, with the shear there and the load square to it.
    const at = (x: number) => -f[2] + f[1] * x + (m.across * x * x) / 2;
    const peak = m.across ? Math.min(m.L, Math.max(0, -f[1] / m.across)) : 0;
    return { length: m.L, start: at(0), span: at(peak), end: at(m.L), axial: f[0], shear: Math.max(Math.abs(f[1]), Math.abs(f[4])) };
  });
  const moved = (k: number) => Math.max(0, ...nodes.map((_, i) => Math.abs(d[i * 3 + k])));
  return { members: out, sway: moved(0), sag: moved(1) };
}

/**
 * A ray-traced picture of the 3D view as it stands: drawn a pass at a time, shown as it sharpens, and saved
 * as a PNG. `scene` gives the view's triangles and eye for a picture of a shape.
 */
export function openRender(scene: (aspect: number) => RayScene, say: Say): void {
  const { body, foot } = dialog('Ray-traced render', true);
  body.classList.add('stack');
  const sizes: [string, number, number][] = [['Draft, 480 × 300', 480, 300], ['Screen, 960 × 600', 960, 600], ['Print, 1600 × 1000', 1600, 1000]];
  const size = el('select');
  size.setAttribute('aria-label', 'Picture size');
  size.append(...sizes.map(([text], i) => new Option(text, String(i))));
  const quality = el('select');
  quality.setAttribute('aria-label', 'Quality');
  quality.append(new Option('Quick: 2 passes', '2'), new Option('Good: 6 passes', '6'), new Option('Fine: 16 passes', '16'));
  quality.value = '6';
  const canvas = el('canvas');
  canvas.style.maxWidth = '100%';
  canvas.style.background = '#dfe3ea';
  const progress = el('span', { textContent: 'Rays are followed from the eye to the model: sunlight where nothing shades it, light from the sky and thrown back from nearby surfaces, and through glass. Turn the sun on in the 3D view for sunlight and shadows.' });
  progress.className = 'note';
  let running = 0;
  const start = el('button', { textContent: 'Render' });
  const save = el('button', { textContent: 'Save PNG', disabled: true });
  start.addEventListener('click', async () => {
    if (running) return void (running = 0);
    const mine = (running = Date.now());
    const [, w, h] = sizes[Number(size.value)];
    [canvas.width, canvas.height] = [w, h];
    const ctx = canvas.getContext('2d')!;
    start.textContent = 'Stop';
    save.disabled = true;
    const began = performance.now();
    const made = scene(w / h);
    const pixels = await trace(made, w, h, Number(quality.value), (done) => {
      progress.textContent = `${Math.round(done * 100)}% of ${made.triangles.length / 9} triangles' picture…`;
      return running === mine;
    });
    ctx.putImageData(new ImageData(pixels as unknown as Uint8ClampedArray<ArrayBuffer>, w, h), 0, 0);
    progress.textContent = `${running === mine ? 'Done' : 'Stopped'} in ${((performance.now() - began) / 1000).toFixed(1)} s: ${w} × ${h}, ${made.triangles.length / 9} triangles${made.sun ? ', in sunlight' : ', under an overcast sky (the sun is off)'}.`;
    if (running === mine) running = 0;
    start.textContent = 'Render';
    save.disabled = false;
  });
  save.addEventListener('click', () => {
    const a = document.createElement('a');
    a.href = canvas.toDataURL('image/png');
    a.download = 'render.png';
    a.click();
    say('Saved the render as render.png.');
  });
  body.append(el('div', { class: 'row' }, size, quality, start, save), progress, canvas);
  foot.addEventListener('click', () => (running = 0));
}
