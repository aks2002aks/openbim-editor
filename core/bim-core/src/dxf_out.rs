//! Writing a level's plan as a text DXF drawing, for CAD: its walls, doors and
//! windows, floors, rooms, columns, stairs, ramps and grids as lines on a
//! layer for each. Lengths are in millimetres, and y runs up the sheet.

use crate::geometry::{path_at, wall_path};
use crate::model::{Point, Project};

struct Writer {
    out: String,
}

impl Writer {
    fn line(&mut self, layer: &str, a: Point, b: Point) {
        if a.distance(b) < 1e-6 {
            return;
        }
        // The plan's y runs down the screen; a drawing's runs up.
        self.out += &format!(
            "0\nLINE\n8\n{layer}\n10\n{:.1}\n20\n{:.1}\n11\n{:.1}\n21\n{:.1}\n",
            a.x * 1000.0,
            -a.y * 1000.0,
            b.x * 1000.0,
            -b.y * 1000.0
        );
    }

    fn ring(&mut self, layer: &str, points: &[Point]) {
        for i in 0..points.len() {
            self.line(layer, points[i], points[(i + 1) % points.len()]);
        }
    }

    fn text(&mut self, layer: &str, at: Point, height: f64, text: &str) {
        let plain: String = text.chars().filter(|c| !c.is_control()).collect();
        self.out += &format!("0\nTEXT\n8\n{layer}\n10\n{:.1}\n20\n{:.1}\n40\n{:.1}\n1\n{plain}\n", at.x * 1000.0, -at.y * 1000.0, height * 1000.0);
    }
}

/// A level's plan as a DXF drawing.
pub fn plan_dxf(p: &Project, level: &str) -> String {
    crate::quick::with(p, || drawn(p, level))
}

fn drawn(p: &Project, level: &str) -> String {
    let mut w = Writer { out: String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n") };
    let on = |id: &str| id == level;
    for slab in p.slabs.iter().filter(|s| on(&s.level_id)) {
        w.ring(if slab.kind == "roof" { "ROOFS" } else if slab.kind == "ceiling" { "CEILINGS" } else { "FLOORS" }, &slab.points);
    }
    for room in p.rooms.iter().filter(|r| on(&r.level_id)) {
        w.ring("ROOMS", &room.points);
        let n = room.points.len().max(1) as f64;
        let middle = Point::new(room.points.iter().map(|q| q.x).sum::<f64>() / n, room.points.iter().map(|q| q.y).sum::<f64>() / n);
        w.text("ROOMS", middle, 0.2, &room.name);
    }
    for wall in p.walls.iter().filter(|x| on(&x.level_id)) {
        let half = wall.thickness / 2.0;
        // Where the wall is left open for its doors and windows, along its length.
        let mut gaps: Vec<(f64, f64)> = crate::quick::openings_of(p, &wall.id).into_iter().map(|o| (o.offset - o.width / 2.0, o.offset + o.width / 2.0)).collect();
        gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(arc) = crate::geometry::wall_arc(wall) {
            // A curved wall: both faces, piece by piece round the arc.
            for side in [-1.0, 1.0] {
                let face: Vec<Point> = (0..arc.len())
                    .map(|i| {
                        let (a, b) = (arc[i.saturating_sub(1)], arc[(i + 1).min(arc.len() - 1)]);
                        let len = a.distance(b).max(1e-9);
                        Point::new(arc[i].x - side * (b.y - a.y) / len * half, arc[i].y + side * (b.x - a.x) / len * half)
                    })
                    .collect();
                for s in face.windows(2) {
                    w.line("WALLS", s[0], s[1]);
                }
            }
            continue;
        }
        let (ax, ay, bx, by) = crate::geometry::wall_centre(wall);
        let length = wall.length().max(1e-9);
        let (ux, uy) = ((bx - ax) / length, (by - ay) / length);
        let at = |x: f64, across: f64| Point::new(ax + ux * x - uy * across * half, ay + uy * x + ux * across * half);
        let corners = p.wall_corners(wall);
        // Each face from its own end to its own end, broken at the openings; then the two ends.
        for across in [-1.0, 1.0] {
            let (from, to) = if across < 0.0 { (corners[0].0, corners[1].0) } else { (corners[3].0, corners[2].0) };
            let mut x = from;
            for (g0, g1) in &gaps {
                if *g0 > x {
                    w.line("WALLS", at(x, across), at(g0.min(to), across));
                }
                x = x.max(*g1);
            }
            if to > x {
                w.line("WALLS", at(x, across), at(to, across));
            }
        }
        w.line("WALLS", at(corners[0].0, -1.0), at(corners[3].0, 1.0));
        w.line("WALLS", at(corners[1].0, -1.0), at(corners[2].0, 1.0));
        for (g0, g1) in &gaps {
            for x in [g0, g1] {
                w.line("WALLS", at(*x, -1.0), at(*x, 1.0));
            }
        }
    }
    for o in &p.openings {
        let Some(wall) = p.walls.iter().find(|x| x.id == o.wall_id && on(&x.level_id)) else { continue };
        // The leaf or the glass: a line across the opening on the wall's centre.
        let path = wall_path(wall);
        let (a, _) = path_at(&path, o.offset - o.width / 2.0);
        let (b, _) = path_at(&path, o.offset + o.width / 2.0);
        w.line(if o.kind == "door" { "DOORS" } else { "WINDOWS" }, a, b);
    }
    for c in p.columns.iter().filter(|c| on(&c.level_id)) {
        let (sin, cos) = c.rotation.to_radians().sin_cos();
        let corner = |x: f64, y: f64| Point::new(c.x + x * cos - y * sin, c.y + x * sin + y * cos);
        let (hw, hd) = (c.width / 2.0, c.depth / 2.0);
        w.ring("COLUMNS", &[corner(-hw, -hd), corner(hw, -hd), corner(hw, hd), corner(-hw, hd)]);
    }
    for s in p.stairs.iter().filter(|s| on(&s.level_id)) {
        let rise = p.level(level).map_or(3.0, |l| l.height);
        for block in crate::geometry::stair_shape(s, rise).0 {
            let (sin, cos) = block.angle.sin_cos();
            let corner = |x: f64, z: f64| Point::new(block.origin.x + x * cos - z * sin, block.origin.y + x * sin + z * cos);
            w.ring("STAIRS", &[corner(block.x0, block.z0), corner(block.x1, block.z0), corner(block.x1, block.z1), corner(block.x0, block.z1)]);
        }
    }
    for r in p.ramps.iter().filter(|r| on(&r.level_id)) {
        let (a, b) = (Point::new(r.ax, r.ay), Point::new(r.bx, r.by));
        let len = a.distance(b).max(1e-9);
        let (nx, ny) = (-(b.y - a.y) / len * r.width / 2.0, (b.x - a.x) / len * r.width / 2.0);
        w.ring("RAMPS", &[Point::new(a.x + nx, a.y + ny), Point::new(b.x + nx, b.y + ny), Point::new(b.x - nx, b.y - ny), Point::new(a.x - nx, a.y - ny)]);
        w.line("RAMPS", a, b);
    }
    for m in p.members.iter().filter(|m| on(&m.level_id)) {
        w.line(if matches!(m.role.as_str(), "beam" | "strip" | "brace") { "STRUCTURE" } else { "SERVICES" }, Point::new(m.ax, m.ay), Point::new(m.bx, m.by));
    }
    // Grid lines are on every level.
    for g in &p.grids {
        w.line("GRIDS", Point::new(g.ax, g.ay), Point::new(g.bx, g.by));
        w.text("GRIDS", Point::new(g.bx, g.by), 0.3, &g.label);
    }
    for t in p.texts.iter().filter(|t| on(&t.level_id)) {
        w.text("TEXT", Point::new(t.x, t.y), t.size, &t.text.replace('\n', " "));
    }
    w.out += "0\nENDSEC\n0\nEOF\n";
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_is_written_as_lines_that_read_back() {
        let p = crate::parse::parse_project(
            r#"{"version":1,"name":"t","levels":[{"id":"l","name":"G","elevation":0,"height":3},{"id":"u","name":"F","elevation":3,"height":3}],
            "walls":[{"id":"a","levelId":"l","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3},{"id":"b","levelId":"l","ax":6,"ay":0,"bx":6,"by":4,"thickness":0.2,"height":3},
            {"id":"up","levelId":"u","ax":0,"ay":0,"bx":6,"by":0,"thickness":0.2,"height":3}],
            "openings":[{"id":"d","wallId":"a","kind":"door","offset":3,"width":1,"height":2.1,"sill":0}],
            "columns":[{"id":"c","levelId":"l","x":2,"y":2,"width":0.4,"depth":0.4,"height":3}]}"#,
        )
        .unwrap();
        let dxf = plan_dxf(&p, "l");
        let read = crate::dxf::read_dxf(&dxf).unwrap();
        // Wall a: two faces each in two pieces round the door, two ends, two jambs. Wall b: two faces, two ends.
        // The door's leaf, and the column's four sides. The wall upstairs is not in it.
        assert_eq!(read.entities, 8 + 4 + 1 + 4);
        // In metres again, y down: from the first wall's free end to the second's.
        let xs: Vec<f64> = read.segments.chunks_exact(2).map(|q| q[0]).collect();
        let ys: Vec<f64> = read.segments.chunks_exact(2).map(|q| q[1]).collect();
        let span = |v: &[f64]| (v.iter().cloned().fold(f64::MAX, f64::min), v.iter().cloned().fold(f64::MIN, f64::max));
        let near = |got: (f64, f64), want: (f64, f64)| (got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6;
        assert!(near(span(&xs), (-0.1, 6.1)) && near(span(&ys), (-0.1, 4.1)), "{:?} {:?}", span(&xs), span(&ys));
        assert!(dxf.contains("\n8\nDOORS\n") && dxf.contains("\n8\nCOLUMNS\n"));
    }
}
