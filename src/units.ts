/** The unit lengths are typed and shown in. The model itself is always in metres. */

export type Unit = 'mm' | 'cm' | 'm' | 'in' | 'ft' | 'ftin';
const PER_METRE: Record<Unit, number> = { mm: 1000, cm: 100, m: 1, in: 1 / 0.0254, ft: 1 / 0.3048, ftin: 1 / 0.3048 };
const DECIMALS: Record<Unit, number> = { mm: 0, cm: 1, m: 3, in: 2, ft: 3, ftin: 3 };
export const UNIT_NAMES: [Unit, string][] = [['mm', 'Millimetres'], ['cm', 'Centimetres'], ['m', 'Metres'], ['in', 'Inches'], ['ft', 'Feet'], ['ftin', 'Feet and inches']];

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
export const unitStep = (): string => ({ mm: '10', cm: '1', m: '0.01', in: '0.5', ft: '0.05', ftin: '0.05' })[unit];

/** A length as feet and inches to the nearest sixteenth, such as 5' 6 1/2". */
export function feetInches(metres: number): string {
  const sixteenths = Math.round((Math.abs(metres) / 0.0254) * 16);
  const feet = Math.floor(sixteenths / (12 * 16));
  const rest = sixteenths - feet * 12 * 16;
  const inches = Math.floor(rest / 16);
  let [top, bottom] = [rest - inches * 16, 16];
  while (top && top % 2 === 0) [top, bottom] = [top / 2, bottom / 2];
  return `${metres < 0 ? '-' : ''}${feet}' ${inches}${top ? ` ${top}/${bottom}` : ''}"`;
}

/**
 * Feet and inches as typed, in metres: 5' 6", 5'6 1/2", 5-6, 5 6, 66", or 5.5 (feet). Null if it cannot be read.
 */
export function parseFeetInches(text: string): number | null {
  const t = text.trim().replace(/[\u2032\u2019]/g, "'").replace(/[\u2033\u201d]/g, '"');
  if (!t) return null;
  const sign = t.startsWith('-') ? -1 : 1;
  const body = t.replace(/^-/, '').trim();
  const number = (s: string): number | null => {
    // A whole number, a decimal, a fraction, or a whole number and a fraction.
    const m = /^(\d+(?:\.\d+)?)?(?:\s*(\d+)\s*\/\s*(\d+))?$/.exec(s.trim());
    if (!m || (m[1] === undefined && m[2] === undefined) || Number(m[3]) === 0) return null;
    return Number(m[1] ?? 0) + (m[2] ? Number(m[2]) / Number(m[3]) : 0);
  };
  let feet: number | null = 0;
  let inches: number | null = 0;
  if (body.includes("'")) {
    const [f, rest] = body.split("'");
    feet = number(f);
    inches = rest.replace('"', '').trim() ? number(rest.replace('"', '')) : 0;
  } else if (body.endsWith('"')) {
    inches = number(body.slice(0, -1));
  } else if (/^\d+(\.\d+)?\s*[- ]\s*\d/.test(body)) {
    const [f, ...rest] = body.split(/\s*[- ]\s*/);
    feet = number(f);
    inches = number(rest.join(' '));
  } else {
    feet = number(body);
  }
  if (feet === null || inches === null) return null;
  return sign * (feet * 0.3048 + inches * 0.0254);
}

/** A length as it is written in the current unit, without the unit's name: 3000, 3.0 or 9' 10". */
export const lengthText = (metres: number): string => (unit === 'ftin' ? feetInches(metres) : String(toUnit(metres)));
/** The current unit as it is written after a number; feet and inches carry their own marks. */
export const unitLabel = (): string => ({ mm: 'mm', cm: 'cm', m: 'm', in: 'in', ft: 'ft', ftin: '' })[unit];
/** A length with its unit: 3000 mm, 9' 10". */
export const lengthWithUnit = (metres: number): string => `${lengthText(metres)} ${unitLabel()}`.trim();
/** A length typed in the current unit, in metres; null if it cannot be read. */
export function parseLength(text: string): number | null {
  if (unit === 'ftin') return parseFeetInches(text);
  const value = Number(text);
  return text.trim() === '' || !Number.isFinite(value) ? null : fromUnit(value);
}
