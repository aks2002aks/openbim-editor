/**
 * Reading a point cloud from a scan, to show it as a reference: text files of points (.xyz, .pts, .txt, .csv)
 * and text .ply files. The file is read by the Rust core.
 */
import { readPointCloud } from './core';

/** The most points kept: a larger scan is thinned evenly, so that the view stays quick. */
export const MOST_POINTS = 1_500_000;

/** A cloud: six numbers a point (x, y, z with z up, then its colour or -1s), how many the file held, and what was taken off its places. */
export interface Cloud {
  points: Float32Array;
  inFile: number;
  origin: [number, number, number];
}

export function readCloud(bytes: Uint8Array): Cloud {
  return readPointCloud(new TextDecoder().decode(bytes), MOST_POINTS);
}
