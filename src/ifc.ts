/**
 * Writes the project as an IFC4 STEP file.
 *
 * IFC is right-handed with Z up. Plan y runs down the screen, so plan (x, y)
 * becomes IFC (x, -y): the building reads the same way round seen from above.
 * Lengths are metres.
 */

import { Project, stairSteps, wallLength } from './model';
import { roofTriangles } from './roof';

const GUID_CHARS = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$';

/** An IFC GlobalId: 22 characters, a 128-bit number in IFC's base 64. */
function guid(): string {
  const random = crypto.getRandomValues(new Uint8Array(22));
  let out = GUID_CHARS[random[0] % 4]; // the first character carries only two bits
  for (let i = 1; i < 22; i++) out += GUID_CHARS[random[i] % 64];
  return out;
}

/** A STEP real: always with a decimal point, never in exponent form. */
function num(value: number): string {
  const text = (Math.round(value * 1e6) / 1e6).toFixed(6).replace(/0+$/, '');
  return text === '-0.' ? '0.' : text;
}

/** A STEP string: quotes doubled, anything outside printable ASCII as \X2\ or \X4\ escapes. */
function str(value: string): string {
  let out = '';
  for (const ch of value) {
    const code = ch.codePointAt(0)!;
    if (ch === "'") out += "''";
    else if (ch === '\\') out += '\\\\';
    else if (code >= 32 && code < 127) out += ch;
    else if (code <= 0xffff) out += `\\X2\\${code.toString(16).toUpperCase().padStart(4, '0')}\\X0\\`;
    else out += `\\X4\\${code.toString(16).toUpperCase().padStart(8, '0')}\\X0\\`;
  }
  return `'${out}'`;
}

export function toIfc(project: Project): string {
  const lines: string[] = [];
  /** Append an entity and return its reference. */
  const add = (body: string): string => {
    lines.push(`#${lines.length + 1}=${body};`);
    return `#${lines.length}`;
  };
  const list = (refs: string[]): string => `(${refs.join(',')})`;

  const point = (...c: number[]) => add(`IFCCARTESIANPOINT((${c.map(num).join(',')}))`);
  const direction = (...c: number[]) => add(`IFCDIRECTION((${c.map(num).join(',')}))`);
  const up = direction(0, 0, 1);
  /** A 3D frame at a point, its x axis along (rx, ry). */
  const axis = (x: number, y: number, z: number, rx = 1, ry = 0) =>
    add(`IFCAXIS2PLACEMENT3D(${point(x, y, z)},${up},${direction(rx, ry, 0)})`);
  const placement = (relativeTo: string | null, frame: string) =>
    add(`IFCLOCALPLACEMENT(${relativeTo ?? '$'},${frame})`);

  const world = axis(0, 0, 0);
  const context = add(`IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,${world},$)`);
  const body = add(
    `IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,${context},$,.MODEL_VIEW.,$)`,
  );
  const units = add(
    `IFCUNITASSIGNMENT(${list([
      add('IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)'),
      add('IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)'),
      add('IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)'),
      add('IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)'),
    ])})`,
  );

  /** One body item as a product's shape. */
  const shape = (item: string, kind: 'SweptSolid' | 'SurfaceModel') =>
    add(
      `IFCPRODUCTDEFINITIONSHAPE($,$,(${add(
        `IFCSHAPEREPRESENTATION(${body},'Body','${kind}',(${item}))`,
      )}))`,
    );
  const extrude = (profile: string, depth: number) =>
    add(`IFCEXTRUDEDAREASOLID(${profile},${world},${up},${num(depth)})`);
  /** A rectangle in the profile plane, centred at (cx, cy). */
  const rectangle = (cx: number, cy: number, xDim: number, yDim: number) =>
    add(
      `IFCRECTANGLEPROFILEDEF(.AREA.,$,${add(
        `IFCAXIS2PLACEMENT2D(${point(cx, cy)},$)`,
      )},${num(xDim)},${num(yDim)})`,
    );
  const box = (width: number, depth: number, height: number) =>
    shape(extrude(rectangle(width / 2, 0, width, depth), height), 'SweptSolid');

  const projectRef = add(
    `IFCPROJECT('${guid()}',$,${str(project.name)},$,$,$,$,(${context}),${units})`,
  );
  const sitePlacement = placement(null, world);
  const site = add(`IFCSITE('${guid()}',$,'Site',$,$,${sitePlacement},$,$,.ELEMENT.,$,$,$,$,$)`);
  const buildingPlacement = placement(sitePlacement, world);
  const building = add(
    `IFCBUILDING('${guid()}',$,${str(project.name)},$,$,${buildingPlacement},$,$,.ELEMENT.,$,$,$)`,
  );
  const aggregate = (whole: string, parts: string[]) =>
    add(`IFCRELAGGREGATES('${guid()}',$,$,$,${whole},${list(parts)})`);
  aggregate(projectRef, [site]);
  aggregate(site, [building]);

  const storeys: string[] = [];
  const levels = [...project.levels].sort((a, b) => a.elevation - b.elevation);
  for (const level of levels) {
    const storeyPlacement = placement(buildingPlacement, axis(0, 0, level.elevation));
    const storey = add(
      `IFCBUILDINGSTOREY('${guid()}',$,${str(level.name)},$,$,${storeyPlacement},$,$,.ELEMENT.,${num(level.elevation)})`,
    );
    storeys.push(storey);
    const contained: string[] = [];

    const walls = project.walls.filter((w) => w.levelId === level.id && wallLength(w) >= 0.001);
    walls.forEach((wall, wallIndex) => {
      const length = wallLength(wall);
      const t = wall.thickness;
      // The wall's frame: x along it from its start, y to its left, z up.
      const wallPlacement = placement(
        storeyPlacement,
        axis(wall.ax, -wall.ay, 0, (wall.bx - wall.ax) / length, -(wall.by - wall.ay) / length),
      );
      // Half a thickness longer at each end, so that walls meeting at a corner close it.
      const wallShape = shape(extrude(rectangle(length / 2, 0, length + t, t), wall.height), 'SweptSolid');
      const wallRef = add(
        `IFCWALL('${guid()}',$,${str(`Wall ${wallIndex + 1}`)},$,$,${wallPlacement},${wallShape},$,.NOTDEFINED.)`,
      );
      contained.push(wallRef);

      const openings = project.openings.filter((o) => o.wallId === wall.id);
      openings.forEach((o, i) => {
        const x0 = Math.max(0, o.offset - o.width / 2);
        const width = Math.min(length, o.offset + o.width / 2) - x0;
        const height = Math.min(wall.height, o.sill + o.height) - o.sill;
        if (width < 0.001 || height < 0.001) return;
        const frame = () => placement(wallPlacement, axis(x0, 0, o.sill));
        const void_ = add(
          `IFCOPENINGELEMENT('${guid()}',$,'Opening',$,$,${frame()},${box(width, t + 0.1, height)},$,.OPENING.)`,
        );
        add(`IFCRELVOIDSELEMENT('${guid()}',$,$,$,${wallRef},${void_})`);
        const isDoor = o.kind === 'door';
        const name = str(`${isDoor ? 'Door' : 'Window'} ${wallIndex + 1}.${i + 1}`);
        const filling = add(
          `${isDoor ? 'IFCDOOR' : 'IFCWINDOW'}('${guid()}',$,${name},$,$,${frame()},` +
            `${box(width, isDoor ? 0.045 : 0.02, height)},$,${num(height)},${num(width)},` +
            `${isDoor ? '.DOOR.' : '.WINDOW.'},.NOTDEFINED.,$)`,
        );
        add(`IFCRELFILLSELEMENT('${guid()}',$,$,$,${void_},${filling})`);
        contained.push(filling);
      });
    });

    const slabs = project.slabs.filter((s) => s.levelId === level.id);
    slabs.forEach((slab, i) => {
      const isFloor = slab.kind === 'floor';
      const isCeiling = slab.kind === 'ceiling';
      const name = str(`${isFloor ? 'Floor' : isCeiling ? 'Ceiling' : 'Roof'} ${i + 1}`);
      if (slab.kind === 'roof' && slab.pitch > 0) {
        // Sloped faces, eaves on top of the level's walls.
        const tris = roofTriangles(slab.points, slab.pitch);
        const faces: string[] = [];
        for (let k = 0; k < tris.length; k += 9) {
          const corners = [0, 3, 6].map((c) => point(tris[k + c], -tris[k + c + 2], tris[k + c + 1]));
          faces.push(
            add(`IFCFACE((${add(`IFCFACEOUTERBOUND(${add(`IFCPOLYLOOP(${list(corners)})`)},.T.)`)}))`),
          );
        }
        const surface = add(`IFCSHELLBASEDSURFACEMODEL((${add(`IFCOPENSHELL(${list(faces)})`)}))`);
        const roofPlacement = placement(storeyPlacement, axis(0, 0, level.height));
        contained.push(
          add(
            `IFCROOF('${guid()}',$,${name},$,$,${roofPlacement},${shape(surface, 'SurfaceModel')},$,.HIP_ROOF.)`,
          ),
        );
        return;
      }
      const corners = slab.points.map((p) => point(p.x, -p.y));
      const outline = add(`IFCPOLYLINE(${list([...corners, corners[0]])})`);
      const profile = add(`IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,${outline})`);
      // A floor's top is at the level; a flat roof sits on the level's walls; a ceiling hangs below them.
      const bottom = isFloor ? -slab.thickness : isCeiling ? (slab.height ?? level.height - 0.3) : level.height;
      const slabPlacement = placement(storeyPlacement, axis(0, 0, bottom));
      contained.push(
        add(
          `${isCeiling ? 'IFCCOVERING' : 'IFCSLAB'}('${guid()}',$,${name},$,$,${slabPlacement},` +
            `${shape(extrude(profile, slab.thickness), 'SweptSolid')},$,` +
            `${isFloor ? '.FLOOR.' : isCeiling ? '.CEILING.' : '.ROOF.'})`,
        ),
      );
    });

    project.columns
      .filter((c) => c.levelId === level.id)
      .forEach((column, i) => {
        const columnPlacement = placement(storeyPlacement, axis(column.x, -column.y, 0));
        const solid = extrude(rectangle(0, 0, column.width, column.depth), column.height);
        contained.push(
          add(
            `IFCCOLUMN('${guid()}',$,${str(`Column ${i + 1}`)},$,$,${columnPlacement},` +
              `${shape(solid, 'SweptSolid')},$,.COLUMN.)`,
          ),
        );
      });

    project.stairs
      .filter((t) => t.levelId === level.id)
      .forEach((stair, i) => {
        const { count, going, riser } = stairSteps(stair, level.height);
        const length = going * count;
        // The flight's frame: x up the flight from its foot. Each step is a block up to its tread.
        const stairPlacement = placement(
          storeyPlacement,
          axis(stair.ax, -stair.ay, 0, (stair.bx - stair.ax) / length, -(stair.by - stair.ay) / length),
        );
        const steps: string[] = [];
        for (let k = 0; k < count; k++) {
          steps.push(extrude(rectangle((k + 0.5) * going, 0, going, stair.width), (k + 1) * riser));
        }
        contained.push(
          add(
            `IFCSTAIR('${guid()}',$,${str(`Stair ${i + 1}`)},$,$,${stairPlacement},` +
              `${shape(steps.join(','), 'SweptSolid')},$,.STRAIGHT_RUN_STAIR.)`,
          ),
        );
      });

    // Rooms are spaces: parts of the storey, not things contained in it.
    const spaces = project.rooms
      .filter((r) => r.levelId === level.id)
      .map((room) => {
        const corners = room.points.map((p) => point(p.x, -p.y));
        const outline = add(`IFCPOLYLINE(${list([...corners, corners[0]])})`);
        const profile = add(`IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,${outline})`);
        const roomPlacement = placement(storeyPlacement, world);
        return add(
          `IFCSPACE('${guid()}',$,${str(room.name)},$,$,${roomPlacement},` +
            `${shape(extrude(profile, level.height), 'SweptSolid')},${str(room.name)},.ELEMENT.,.SPACE.,$)`,
        );
      });
    if (spaces.length) aggregate(storey, spaces);

    if (contained.length) {
      add(`IFCRELCONTAINEDINSPATIALSTRUCTURE('${guid()}',$,$,$,${list(contained)},${storey})`);
    }
  }
  aggregate(building, storeys);

  const stamp = new Date().toISOString().slice(0, 19);
  return [
    'ISO-10303-21;',
    'HEADER;',
    "FILE_DESCRIPTION(('ViewDefinition [ReferenceView_V1.2]'),'2;1');",
    `FILE_NAME(${str(`${project.name}.ifc`)},'${stamp}',(''),(''),'web-bim-editor','web-bim-editor','');`,
    "FILE_SCHEMA(('IFC4'));",
    'ENDSEC;',
    'DATA;',
    ...lines,
    'ENDSEC;',
    'END-ISO-10303-21;',
    '',
  ].join('\n');
}
