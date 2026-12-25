// The parts of the window that sit around the tools: the title, the File menu, the options bar, the view
// picker and the Project Browser's folding. Each only reads what the rest of the interface already shows, or
// presses a control that is already there, so nothing here knows about the model.

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T | null;
const watch = (node: Node | null, run: () => void, options: MutationObserverInit) => {
  if (!node) return;
  new MutationObserver(run).observe(node, options);
  run();
};

// The title says which view is in front, after the program and the project.
watch(
  $('viewtabs'),
  () => {
    const tab = $('viewtabs')?.querySelector('[aria-selected="true"]');
    const name = (tab?.textContent ?? '').replace(/[×✕]\s*$/, '').trim();
    const out = $('title-view');
    if (out) out.textContent = name ? `- ${name}` : '';
  },
  { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-selected'], characterData: true },
);

// File: a menu of the tools that bring a project in or send it out. An item presses the tool it names.
const fileTab = $('file-tab');
const fileMenu = $('file-menu');
const showMenu = (open: boolean) => {
  if (!fileTab || !fileMenu) return;
  fileMenu.hidden = !open;
  fileTab.setAttribute('aria-expanded', String(open));
  if (open) fileMenu.querySelector('button')?.focus();
};
fileTab?.addEventListener('click', () => showMenu(!!fileMenu?.hidden));
document.addEventListener('click', (e) => {
  const target = e.target as HTMLElement;
  const press = target.closest<HTMLElement>('[data-press]');
  if (press) {
    showMenu(false);
    $(press.dataset.press ?? '')?.click();
  } else if (!target.closest('#file-menu, #file-tab')) {
    showMenu(false);
  }
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && fileMenu && !fileMenu.hidden) {
    showMenu(false);
    fileTab?.focus();
  }
});

// The options bar names the tool in hand, and repeats what it is waiting for.
const tools = () => [...document.querySelectorAll<HTMLElement>('.tool[data-tool]')];
const context = () => {
  const pressed = tools().find((b) => b.getAttribute('aria-pressed') === 'true');
  const tool = pressed?.dataset.tool ?? 'select';
  const label = pressed?.querySelector('span')?.textContent?.trim() ?? '';
  const out = $('options-context');
  if (out) out.textContent = tool === 'select' || !label ? 'Modify' : `Modify | Place ${label}`;
  const hint = $('options-hint');
  if (hint) hint.textContent = tool === 'select' ? 'Click to select; drag to move' : 'Esc to finish and return to Modify';
};
watch(document.querySelector('.ribbon'), context, { subtree: true, attributes: true, attributeFilter: ['aria-pressed'] });

// The view picker sets the 3D view's direction, through the list under the view.
const direction = $<HTMLSelectElement>('view3d-view');
const picks = [...document.querySelectorAll<HTMLElement>('#viewpick button')];
const showPick = () => {
  for (const b of picks) b.setAttribute('aria-pressed', String(b.dataset.view === direction?.value));
};
for (const b of picks) {
  b.addEventListener('click', () => {
    if (!direction) return;
    direction.value = b.dataset.view ?? '3d';
    direction.dispatchEvent(new Event('change', { bubbles: true }));
    showPick();
  });
}
direction?.addEventListener('change', showPick);
showPick();

// The Project Browser folds: a heading hides what is under it until the next heading of its rank.
const folded = new Set<string>();
const tree = $('browser');
const fold = () => {
  if (!tree) return;
  let top = false;
  let sub = false;
  for (const row of [...tree.children] as HTMLElement[]) {
    if (row.classList.contains('branch')) {
      const key = (row.classList.contains('sub') ? 'sub:' : 'top:') + (row.textContent ?? '').trim();
      const shut = folded.has(key);
      row.toggleAttribute('data-collapsed', shut);
      row.dataset.key = key;
      if (row.classList.contains('sub')) {
        sub = shut;
        row.hidden = top;
      } else {
        top = shut;
        sub = false;
        row.hidden = false;
      }
    } else {
      row.hidden = top || sub;
    }
  }
};
tree?.addEventListener('click', (e) => {
  const row = (e.target as HTMLElement).closest<HTMLElement>('.branch');
  const key = row?.dataset.key;
  if (!key) return;
  if (folded.has(key)) folded.delete(key);
  else folded.add(key);
  fold();
});
watch(tree, fold, { childList: true });
