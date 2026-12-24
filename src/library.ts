/**
 * What a new project starts with: materials, layered wall and floor types, and
 * the component families that can be placed. Projects carry their own copies of
 * the materials and types, so editing them never changes this library.
 */

/** How a material's cut or surface is drawn in plan. */
export const PATTERNS = ['solid', 'none', 'diagonal', 'crosshatch', 'horizontal', 'vertical', 'dots'] as const;
export type Pattern = (typeof PATTERNS)[number];

export const MATERIAL_CATEGORIES = [
  'Concrete', 'Masonry', 'Metal', 'Wood', 'Glass', 'Plaster', 'Paint', 'Flooring', 'Ceramic', 'Insulation',
  'Ceiling', 'Fabric', 'Stone', 'Roofing', 'Miscellaneous',
] as const;

export interface Material {
  id: string;
  // Identity
  name: string;
  category: string;
  description: string;
  manufacturer: string;
  model: string;
  /** Per unit, in whatever currency the project is costed in. */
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
}

const material = (
  id: string, name: string, category: string, color: number, cutPattern: Pattern, density: number, conductivity: number,
  transparency = 0,
): Material => ({
  id, name, category, color, cutPattern, density, conductivity, transparency,
  surfacePattern: 'none', description: '', manufacturer: '', model: '', cost: 0, url: '',
});

export const DEFAULT_MATERIALS: Material[] = [
  material('plaster', 'Plaster', 'Plaster', 0xd9d4cb, 'solid', 1300, 0.57),
  material('brick', 'Brick, common', 'Masonry', 0xb5654a, 'diagonal', 1900, 0.77),
  material('block', 'Concrete masonry unit', 'Masonry', 0xbfc3c7, 'crosshatch', 1400, 1.1),
  material('concrete', 'Concrete, cast in place', 'Concrete', 0x9da3a8, 'dots', 2400, 1.7),
  material('screed', 'Cement screed', 'Concrete', 0xb4b8bc, 'dots', 2100, 1.4),
  material('steel', 'Steel', 'Metal', 0x7d8791, 'solid', 7850, 50),
  material('aluminium', 'Aluminium', 'Metal', 0xc3c9cf, 'solid', 2700, 160),
  material('softwood', 'Softwood, lumber', 'Wood', 0xc9a26b, 'vertical', 500, 0.13),
  material('hardwood', 'Hardwood flooring', 'Flooring', 0x9a6b3f, 'horizontal', 700, 0.17),
  material('plywood', 'Plywood, sheathing', 'Wood', 0xd2b383, 'horizontal', 600, 0.13),
  material('gypsum', 'Gypsum wall board', 'Plaster', 0xe9e6df, 'solid', 800, 0.25),
  material('glass', 'Glass, clear', 'Glass', 0x8fc7ea, 'none', 2500, 1, 55),
  material('ceramic', 'Ceramic tile', 'Ceramic', 0xe2ded4, 'crosshatch', 2300, 1.3),
  material('marble', 'Marble', 'Stone', 0xe8e4dc, 'none', 2700, 2.9),
  material('insulation', 'Mineral wool insulation', 'Insulation', 0xe6d58a, 'crosshatch', 40, 0.04),
  material('paint-white', 'Paint, white', 'Paint', 0xf4f3ef, 'none', 1200, 0.5),
  material('paint-blue', 'Paint, blue', 'Paint', 0x4a78c2, 'none', 1200, 0.5),
  material('roof-tile', 'Clay roof tile', 'Roofing', 0xa65a44, 'diagonal', 1900, 0.84),
  material('ceiling-tile', 'Acoustic ceiling tile', 'Ceiling', 0xefece6, 'none', 300, 0.06),
  material('fabric', 'Fabric, linen', 'Fabric', 0xb9ad9a, 'none', 300, 0.06),
];

/** What a layer of a wall or floor is for. */
export const LAYER_FUNCTIONS = ['Structure', 'Substrate', 'Thermal/Air', 'Finish 1', 'Finish 2', 'Membrane'] as const;
export const WALL_FUNCTIONS = ['Exterior', 'Interior', 'Foundation', 'Retaining', 'Soffit', 'Core-shaft'] as const;
export const STRUCTURAL_USAGES = ['Non-bearing', 'Bearing', 'Shear', 'Structural combined'] as const;
export const LOCATION_LINES = ['Wall centerline', 'Finish face: exterior', 'Finish face: interior'] as const;

/** One layer of a compound wall or floor, listed from the exterior (or top) inward. */
export interface Layer {
  function: (typeof LAYER_FUNCTIONS)[number];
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
  /** Walls only. */
  function: (typeof WALL_FUNCTIONS)[number];
  layers: Layer[];
}

const layer = (fn: Layer['function'], materialId: string, thickness: number, core = false): Layer => ({
  function: fn, materialId, thickness, core,
});

export const DEFAULT_TYPES: AssemblyType[] = [
  { id: 'generic230', kind: 'wall', name: 'Generic 230', function: 'Exterior', layers: [layer('Structure', 'plaster', 0.23, true)] },
  {
    id: 'brick230', kind: 'wall', name: 'Brick 230, plastered', function: 'Exterior',
    layers: [layer('Finish 1', 'plaster', 0.015), layer('Structure', 'brick', 0.2, true), layer('Finish 2', 'plaster', 0.015)],
  },
  {
    id: 'brick115', kind: 'wall', name: 'Brick partition 115', function: 'Interior',
    layers: [layer('Finish 1', 'plaster', 0.0125), layer('Structure', 'brick', 0.09, true), layer('Finish 2', 'plaster', 0.0125)],
  },
  { id: 'concrete200', kind: 'wall', name: 'Concrete 200', function: 'Exterior', layers: [layer('Structure', 'concrete', 0.2, true)] },
  { id: 'block150', kind: 'wall', name: 'Concrete block 150', function: 'Interior', layers: [layer('Structure', 'block', 0.15, true)] },
  {
    id: 'timber100', kind: 'wall', name: 'Timber stud 100', function: 'Interior',
    layers: [layer('Finish 1', 'gypsum', 0.0125), layer('Structure', 'softwood', 0.075, true), layer('Finish 2', 'gypsum', 0.0125)],
  },
  {
    id: 'cavity300', kind: 'wall', name: 'Insulated cavity wall 300', function: 'Exterior',
    layers: [
      layer('Finish 1', 'brick', 0.1), layer('Thermal/Air', 'insulation', 0.075), layer('Structure', 'block', 0.11, true),
      layer('Finish 2', 'plaster', 0.015),
    ],
  },
  { id: 'slab150', kind: 'floor', name: 'Concrete slab 150', function: 'Interior', layers: [layer('Structure', 'concrete', 0.15, true)] },
  {
    id: 'slab-tiled200', kind: 'floor', name: 'Tiled concrete floor 200', function: 'Interior',
    layers: [layer('Finish 1', 'ceramic', 0.01), layer('Substrate', 'screed', 0.04), layer('Structure', 'concrete', 0.15, true)],
  },
  {
    id: 'timber-floor', kind: 'floor', name: 'Timber floor 120', function: 'Interior',
    layers: [layer('Finish 1', 'hardwood', 0.02), layer('Structure', 'softwood', 0.1, true)],
  },
];

export const typeThickness = (type: AssemblyType): number =>
  type.layers.reduce((sum, l) => sum + l.thickness, 0);

/** A family of placeable components: its category and the size a new one starts at. */
export interface Family {
  id: string;
  name: string;
  category: 'Furniture' | 'Casework' | 'Plumbing fixtures' | 'Specialty equipment';
  width: number;
  depth: number;
  height: number;
  materialId: string;
}

export const FAMILIES: Family[] = [
  { id: 'table', name: 'Dining table', category: 'Furniture', width: 1.6, depth: 0.9, height: 0.75, materialId: 'hardwood' },
  { id: 'chair', name: 'Chair', category: 'Furniture', width: 0.45, depth: 0.45, height: 0.9, materialId: 'softwood' },
  { id: 'desk', name: 'Desk', category: 'Furniture', width: 1.4, depth: 0.7, height: 0.75, materialId: 'plywood' },
  { id: 'bed', name: 'Bed, double', category: 'Furniture', width: 1.5, depth: 2.0, height: 0.55, materialId: 'fabric' },
  { id: 'sofa', name: 'Sofa, three seat', category: 'Furniture', width: 2.1, depth: 0.9, height: 0.8, materialId: 'fabric' },
  { id: 'wardrobe', name: 'Wardrobe', category: 'Casework', width: 1.2, depth: 0.6, height: 2.1, materialId: 'plywood' },
  { id: 'counter', name: 'Kitchen counter', category: 'Casework', width: 2.0, depth: 0.6, height: 0.9, materialId: 'marble' },
  { id: 'wc', name: 'Water closet', category: 'Plumbing fixtures', width: 0.4, depth: 0.7, height: 0.8, materialId: 'ceramic' },
  { id: 'basin', name: 'Wash basin', category: 'Plumbing fixtures', width: 0.55, depth: 0.45, height: 0.85, materialId: 'ceramic' },
  { id: 'fridge', name: 'Refrigerator', category: 'Specialty equipment', width: 0.7, depth: 0.7, height: 1.8, materialId: 'steel' },
];

/** A box of a component, in its own frame: x across its width, y up, z across its depth, all from its centre on the floor. */
export interface Part {
  x: number;
  y: number;
  z: number;
  sx: number;
  sy: number;
  sz: number;
}

/** The boxes a component is built from, for its family and size. */
export function componentParts(family: string, w: number, d: number, h: number): Part[] {
  const box = (x: number, y: number, z: number, sx: number, sy: number, sz: number): Part => ({ x, y, z, sx, sy, sz });
  const leg = 0.05;
  const legs = (top: number) =>
    [-1, 1].flatMap((i) => [-1, 1].map((j) => box(i * (w / 2 - leg), top / 2, j * (d / 2 - leg), leg, top, leg)));
  switch (family) {
    case 'table':
    case 'desk':
      return [box(0, h - 0.02, 0, w, 0.04, d), ...legs(h - 0.04)];
    case 'chair': {
      const seat = Math.min(0.45, h * 0.5);
      return [box(0, seat - 0.02, 0, w, 0.04, d), ...legs(seat - 0.04), box(0, (seat + h) / 2, -d / 2 + 0.02, w, h - seat, 0.04)];
    }
    case 'bed':
      return [box(0, h * 0.3, 0, w, h * 0.6, d), box(0, h * 0.8, 0.05, w - 0.06, h * 0.4, d - 0.1), box(0, h, -d / 2 + 0.03, w, h * 2, 0.06)];
    case 'sofa': {
      const arm = 0.18;
      return [
        box(0, h * 0.25, 0.05, w - arm * 2, h * 0.5, d - 0.1),
        box(0, h / 2, -d / 2 + 0.1, w, h, 0.2),
        box(-w / 2 + arm / 2, h * 0.375, 0, arm, h * 0.75, d),
        box(w / 2 - arm / 2, h * 0.375, 0, arm, h * 0.75, d),
      ];
    }
    case 'wc':
      return [box(0, h * 0.25, d * 0.15, w, h * 0.5, d * 0.7), box(0, h / 2, -d / 2 + d * 0.1, w, h, d * 0.2)];
    case 'basin':
      return [box(0, h - 0.08, 0, w, 0.16, d), box(0, (h - 0.16) / 2, -d / 4, w * 0.3, h - 0.16, d * 0.3)];
    default:
      return [box(0, h / 2, 0, w, h, d)];
  }
}
