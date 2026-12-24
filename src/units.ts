/** The unit lengths are typed and shown in. The model itself is always in metres. */

export type Unit = 'mm' | 'cm' | 'm' | 'in' | 'ft';
const PER_METRE: Record<Unit, number> = { mm: 1000, cm: 100, m: 1, in: 1 / 0.0254, ft: 1 / 0.3048 };
const DECIMALS: Record<Unit, number> = { mm: 0, cm: 1, m: 3, in: 2, ft: 3 };
export const UNIT_NAMES: [Unit, string][] = [['mm', 'Millimetres'], ['cm', 'Centimetres'], ['m', 'Metres'], ['in', 'Inches'], ['ft', 'Feet']];

const STORAGE_KEY = 'web-bim-editor.units';
let unit: Unit = 'mm';
try {
  const saved = localStorage.getItem(STORAGE_KEY) as Unit | null;
  if (saved && saved in PER_METRE) unit = saved;
} catch {
  // Millimetres it is.
}

export const currentUnit = (): Unit => unit;
export function setUnit(next: Unit): void {
  unit = next;
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // It still applies for this session.
  }
}
/** A length in metres as a number in the current unit, rounded for display. */
export const toUnit = (metres: number): number => Number((metres * PER_METRE[unit]).toFixed(DECIMALS[unit]));
/** A number typed in the current unit, in metres. */
export const fromUnit = (value: number): number => value / PER_METRE[unit];
/** A sensible step for a number field in the current unit. */
export const unitStep = (): string => ({ mm: '10', cm: '1', m: '0.01', in: '0.5', ft: '0.05' })[unit];
