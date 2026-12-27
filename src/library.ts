/**
 * The library's lists, as the interface offers them. The lists themselves,
 * and the starter materials and types of a new project, live in the Rust core
 * (core/bim-core/src/library.rs); this module gives them TypeScript shapes.
 */

import { library } from './core';

/** How a material's cut or surface is drawn in plan: one of PATTERNS. */
export type Pattern = string;

export interface Material {
  id: string;
  // Identity
  name: string;
  category: string;
  description: string;
  manufacturer: string;
  model: string;
  /** Per cubic metre, in whatever currency the project is costed in. */
  cost: number;
  url: string;
  // Graphics
  /** Shading colour, as 0xRRGGBB. */
  color: number;
  /** 0 is opaque, 100 is invisible. */
  transparency: number;
  surfacePattern: Pattern;
  cutPattern: Pattern;
  // Physical and thermal
  /** kg/m³ */
  density: number;
  /** W/(m·K) */
  conductivity: number;
  /** Appearance in the realistic style: 0 smooth to 1 matt, and 0 to 1 metallic. */
  roughness?: number;
  metalness?: number;
  /** A picture of its surface for the 3D view, as a data URL: a metre of picture to a metre of surface. */
  texture?: string;
}

/** One layer of a compound wall or floor, listed from the exterior (or top) inward. */
export interface Layer {
  /** One of LAYER_FUNCTIONS. */
  function: string;
  materialId: string;
  thickness: number;
  /** Inside the core boundary: the structural part of the assembly. */
  core: boolean;
}

/** A wall or floor type: a named stack of layers. */
export interface AssemblyType {
  id: string;
  kind: 'wall' | 'floor';
  name: string;
  /** Walls only: one of WALL_FUNCTIONS. */
  function: string;
  layers: Layer[];
}

/** A family of placeable components: its category and the size a new one starts at. */
export interface Family {
  id: string;
  name: string;
  category: string;
  width: number;
  depth: number;
  height: number;
  materialId: string;
  /** What else can be set on it: 'hob', 'sink' and 'second' (a second material), with commas. */
  takes?: string;
}

export const PATTERNS: string[] = library.patterns;
export const MATERIAL_CATEGORIES: string[] = library.materialCategories;
/** What a layer of a wall or floor is for. */
export const LAYER_FUNCTIONS: string[] = library.layerFunctions;
export const WALL_FUNCTIONS: string[] = library.wallFunctions;
export const STRUCTURAL_USAGES: string[] = library.structuralUsages;
export const LOCATION_LINES: string[] = library.locationLines;
export const FAMILIES: Family[] = library.families;

export const typeThickness = (type: AssemblyType): number =>
  type.layers.reduce((sum, l) => sum + l.thickness, 0);
