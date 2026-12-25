export type RvtInput = File | Blob | ArrayBuffer | ArrayBufferView | Response | URL | string;
export type RvtMode = 'scaffold' | 'typed-no-geometry' | 'geometry' | 'strict';

export interface RvtLimits {
  largeModel?: boolean;
  maxStreamBytes?: number;
  maxInflateBytes?: number;
  /** Draw boxed elements from Revit's saved meshes. Default true. */
  savedMeshes?: boolean;
  /** Project phase to export, by name or ElementId. Default: the last. */
  phase?: string | number;
}

export interface OpenRvtOptions {
  mode?: RvtMode;
  limits?: RvtLimits | null;
  onProgress?: (stage: string, done: number, total: number | null) => void;
}

export interface SceneNode {
  name?: string;
  ifc_type?: string;
  entity_index: number | null;
  children: SceneNode[];
  [key: string]: unknown;
}

export interface RvtInfo {
  /** Release, build, title, GUID, worksharing, last save. Null if unreadable. */
  metadata: Record<string, unknown> | null;
  /** Release, build and the stream inventory. */
  summary: Record<string, unknown>;
}

export function initRvt(
  source?: string | URL | Request | Response | BufferSource | WebAssembly.Module,
): Promise<unknown>;
export function toBytes(input: RvtInput): Promise<Uint8Array>;
export function plain<T = unknown>(value: unknown): T;
export function readRvtInfo(input: RvtInput): Promise<RvtInfo>;
export function openRvt(input: RvtInput, options?: OpenRvtOptions): Promise<RvtDocument>;

export class RvtDocument {
  readonly bytes: Uint8Array;
  /** rvt-rs's IfcModel. */
  readonly model: unknown;
  /** What the export approximated or left out. */
  readonly diagnostics: Record<string, unknown>;
  readonly phases: Array<{ id: number; name?: string }>;
  readonly scene: SceneNode;
  readonly ifcTypes: string[];
  /** glTF 2.0 binary, metres, +Y up; node extras carry entityIndex and ifcType. */
  toGlb(): Uint8Array;
  toIfc(): string;
  toPlanSvg(options?: Record<string, unknown> | null): string;
  schedule(): Record<string, unknown>;
  scheduleCsv(kind?: 'elements' | 'rooms', options?: { metric?: boolean; excel?: boolean }): string;
  elementInfo(entityIndex: number): Record<string, unknown> | null;
  savedParameters(elementIds: Iterable<number>, limits?: RvtLimits | null): Record<string, unknown>;
}

export const bindings: Record<string, (...args: any[]) => any>;
