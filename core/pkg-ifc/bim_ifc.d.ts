/* tslint:disable */
/* eslint-disable */

/**
 * A file as it draws itself: `positions` holds the corners of every part in turn, in the editor's axes
 * (metres, y up), and `items` says in JSON what each part is: `[{"id", "kind", "color"?, "clear"?, "start", "count"}]`.
 */
export class Parts {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    readonly items: string;
    readonly positions: Float32Array;
}

export function importIfc(text: string, name: string): string;

/**
 * The same for the browser: the number of elements with a shape, then the corners.
 */
export function readIfc(text: string): Float32Array;

export function readParts(text: string): Parts;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_parts_free: (a: number, b: number) => void;
    readonly importIfc: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly parts_items: (a: number, b: number) => void;
    readonly parts_positions: (a: number, b: number) => void;
    readonly readIfc: (a: number, b: number, c: number) => void;
    readonly readParts: (a: number, b: number, c: number) => void;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export: (a: number, b: number) => number;
    readonly __wbindgen_export2: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number) => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
