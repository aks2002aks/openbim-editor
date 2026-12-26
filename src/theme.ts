/** Light or dark, or as the computer is set. Kept in this browser. Paper is white in either: sheets, prints and exports. */

export type Theme = 'light' | 'dark' | 'auto';
const KEY = 'openbim-editor.theme';
const system = window.matchMedia('(prefers-color-scheme: dark)');
const listeners = new Set<() => void>();

let chosen: Theme = 'light';
try {
  const saved = localStorage.getItem(KEY);
  if (saved === 'dark' || saved === 'auto') chosen = saved;
} catch {
  // Light it is.
}

export const theme = (): Theme => chosen;
export const isDark = (): boolean => chosen === 'dark' || (chosen === 'auto' && system.matches);

function apply(): void {
  document.documentElement.dataset.theme = isDark() ? 'dark' : 'light';
  for (const fn of listeners) fn();
}
export function setTheme(next: Theme): void {
  chosen = next;
  try {
    localStorage.setItem(KEY, next);
  } catch {
    // It still applies for this session.
  }
  apply();
}
/** Called whenever the colours change. */
export function onTheme(fn: () => void): void {
  listeners.add(fn);
}

/** Colours read while this runs are the light ones: for drawing on paper. */
export function onPaper<T>(draw: () => T): T {
  const root = document.documentElement;
  const was = root.dataset.theme;
  root.dataset.theme = 'light';
  try {
    return draw();
  } finally {
    root.dataset.theme = was;
  }
}

system.addEventListener('change', () => chosen === 'auto' && apply());
apply();
