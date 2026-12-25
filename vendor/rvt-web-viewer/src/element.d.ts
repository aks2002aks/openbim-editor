import type { RvtInput, RvtLimits, RvtMode, SceneNode } from './index.js';

export interface RvtSelectDetail {
  entityIndex: number | null;
  ifcType: string | null;
  info: Record<string, unknown> | null;
}

export class RvtViewerElement extends HTMLElement {
  metadata: Record<string, unknown> | null;
  summary: Record<string, unknown> | null;
  sceneGraph: SceneNode | null;
  ifcTypes: string[];
  diagnostics: Record<string, unknown> | null;
  glb: Uint8Array | null;
  load(input: RvtInput, options?: { mode?: RvtMode; limits?: RvtLimits | null }): Promise<void>;
  elementInfo(entityIndex: number): Promise<Record<string, unknown> | null>;
  exportIfc(): Promise<string>;
  exportGlb(): Uint8Array | null;
  exportScheduleCsv(kind?: 'elements' | 'rooms', options?: { metric?: boolean; excel?: boolean }): Promise<string>;
  exportPlanSvg(options?: Record<string, unknown> | null): Promise<string>;
  setTypeVisible(ifcType: string, visible: boolean): void;
  select(entityIndex: number | null, options?: { zoom?: boolean }): void;
  fit(): void;
  dispose(): void;
}

declare global {
  interface HTMLElementTagNameMap {
    'rvt-viewer': RvtViewerElement;
  }
  interface HTMLElementEventMap {
    'rvt-info': CustomEvent<{ metadata: unknown; summary: unknown }>;
    'rvt-progress': CustomEvent<{ stage: string; done: number; total: number | null }>;
    'rvt-load': CustomEvent<Record<string, unknown>>;
    'rvt-error': CustomEvent<{ message: string }>;
    'rvt-select': CustomEvent<RvtSelectDetail>;
  }
}
