/**
 * Reading the line work of a DXF drawing, to show it under the plan.
 * The reading is done by the Rust core; this only hands the text over.
 * Lines, polylines, circles, arcs, ellipses, splines, placed blocks and text
 * in model space are read; hatches are not.
 */

import { readDxfLines, type DxfLabel } from './core';

/** A DXF's lines in plan, four numbers a segment (x1, y1, x2, y2) in metres, y down the screen. */
export function readDxf(text: string): { segments: Float32Array; entities: number; texts: DxfLabel[] } {
  return readDxfLines(text);
}
