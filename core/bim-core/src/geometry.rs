//! Shapes worked out from the model: wall centre lines, stair steps, roof
//! faces, areas, and the boxes components are built from.

use crate::model::{Point, Wall};

/// Area of a boundary in square metres.
pub fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    twice.abs() / 2.0
}

/// Length around a boundary in metres.
pub fn polygon_perimeter(points: &[Point]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            (b.x - a.x).hypot(b.y - a.y)
        })
        .sum()
}

/// A regular polygon: `sides` corners on a circle about `centre` through `corner`.
pub fn regular_polygon(centre: Point, corner: Point, sides: u32) -> Vec<Point> {
    let sides = sides.clamp(3, 128);
    let radius = (corner.x - centre.x).hypot(corner.y - centre.y);
    let first = (corner.y - centre.y).atan2(corner.x - centre.x);
    (0..sides)
        .map(|i| {
            let a = first + std::f64::consts::TAU * f64::from(i) / f64::from(sides);
            Point { x: centre.x + radius * a.cos(), y: centre.y + radius * a.sin() }
        })
        .collect()
}

/// Where a wall's body runs, as (ax, ay, bx, by): its drawn line moved half a
/// thickness when that line is one of its faces. The exterior is to the left
/// of the wall's direction.
pub fn wall_centre(wall: &Wall) -> (f64, f64, f64, f64) {
    let (ax, ay, bx, by) = (wall.ax, wall.ay, wall.bx, wall.by);
    let shift = match wall.location {
        Some(1) => -wall.thickness / 2.0,
        Some(2) => wall.thickness / 2.0,
        _ => return (ax, ay, bx, by),
    };
    let len = match (bx - ax).hypot(by - ay) {
        l if l > 0.0 => l,
        _ => 1.0,
    };
    let nx = (by - ay) / len * shift;
    let ny = -(bx - ax) / len * shift;
    (ax + nx, ay + ny, bx + nx, by + ny)
}

/// The steps of a stair with a run of `length` climbing `rise`: how many, and
/// each one's going and riser.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Steps {
    pub count: u32,
    pub going: f64,
    pub riser: f64,
}

pub fn stair_steps(length: f64, rise: f64) -> Steps {
    let count = ((rise / 0.17).round() as i64).max(2) as u32;
    Steps { count, going: length / f64::from(count), riser: rise / f64::from(count) }
}

/// The sloped surfaces of a pitched roof over a boundary, as triangles: nine
/// numbers each, three corners of (plan x, height above the eaves, plan y).
/// A rectangle gets a hip roof with a ridge along its longer side; any other
/// boundary gets faces rising to a single peak over its centre.
pub fn roof_triangles(boundary: &[Point], pitch_degrees: f64) -> Vec<f64> {
    let slope = pitch_degrees.min(80.0).to_radians().tan();
    let mut tris: Vec<f64> = Vec::new();
    let mut tri = |a: (Point, f64), b: (Point, f64), c: (Point, f64)| {
        for (p, h) in [a, b, c] {
            tris.extend([p.x, h, p.y]);
        }
    };
    let mut pts: Vec<Point> = boundary.to_vec();
    let n = pts.len();
    if n < 3 {
        return tris;
    }
    let edge = |pts: &[Point], i: usize| {
        let (a, b) = (pts[i % n], pts[(i + 1) % n]);
        (b.x - a.x, b.y - a.y, (b.x - a.x).hypot(b.y - a.y))
    };
    let square = |pts: &[Point], i: usize| {
        let (e, f) = (edge(pts, i), edge(pts, i + 1));
        (e.0 * f.0 + e.1 * f.1).abs() < 1e-6 * (e.2 * f.2).max(1.0)
    };
    if n == 4 && (0..4).all(|i| square(&pts, i)) {
        if edge(&pts, 1).2 > edge(&pts, 0).2 {
            pts.rotate_left(1); // long side first
        }
        let (p0, p1, p2, p3) = (pts[0], pts[1], pts[2], pts[3]);
        let long = edge(&pts, 0);
        let half = edge(&pts, 1).2 / 2.0;
        let (ux, uy) = (long.0 / long.2, long.1 / long.2);
        let h = slope * half;
        let r0 = (Point { x: (p0.x + p3.x) / 2.0 + ux * half, y: (p0.y + p3.y) / 2.0 + uy * half }, h);
        let r1 = (Point { x: (p1.x + p2.x) / 2.0 - ux * half, y: (p1.y + p2.y) / 2.0 - uy * half }, h);
        let flat = |p: Point| (p, 0.0);
        tri(flat(p0), flat(p1), r1);
        tri(flat(p0), r1, r0);
        tri(flat(p1), flat(p2), r1);
        tri(flat(p2), flat(p3), r0);
        tri(flat(p2), r0, r1);
        tri(flat(p3), flat(p0), r0);
    } else {
        let cx = pts.iter().map(|p| p.x).sum::<f64>() / n as f64;
        let cy = pts.iter().map(|p| p.y).sum::<f64>() / n as f64;
        let mut reach = f64::INFINITY;
        for i in 0..n {
            let e = edge(&pts, i);
            if e.2 > 0.0 {
                reach = reach.min(((cx - pts[i].x) * e.1 - (cy - pts[i].y) * e.0).abs() / e.2);
            }
        }
        let peak = (Point { x: cx, y: cy }, slope * if reach.is_finite() { reach } else { 0.0 });
        for i in 0..n {
            tri((pts[i], 0.0), (pts[(i + 1) % n], 0.0), peak);
        }
    }
    tris
}

/// A box of a component, in its own frame: x across its width, y up, z across
/// its depth, measured from its centre on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub sx: f64,
    pub sy: f64,
    pub sz: f64,
}

/// The boxes a component is built from, for its family and size.
pub fn component_parts(family: &str, w: f64, d: f64, h: f64) -> Vec<Part> {
    let b = |x, y, z, sx, sy, sz| Part { x, y, z, sx, sy, sz };
    let leg = 0.05;
    let legs = |top: f64| -> Vec<Part> {
        let mut out = Vec::new();
        for i in [-1.0, 1.0] {
            for j in [-1.0, 1.0] {
                out.push(b(i * (w / 2.0 - leg), top / 2.0, j * (d / 2.0 - leg), leg, top, leg));
            }
        }
        out
    };
    match family {
        "table" | "desk" => {
            let mut parts = vec![b(0.0, h - 0.02, 0.0, w, 0.04, d)];
            parts.extend(legs(h - 0.04));
            parts
        }
        "chair" => {
            let seat = (h * 0.5).min(0.45);
            let mut parts = vec![b(0.0, seat - 0.02, 0.0, w, 0.04, d)];
            parts.extend(legs(seat - 0.04));
            parts.push(b(0.0, (seat + h) / 2.0, -d / 2.0 + 0.02, w, h - seat, 0.04));
            parts
        }
        "bed" => vec![
            b(0.0, h * 0.3, 0.0, w, h * 0.6, d),
            b(0.0, h * 0.8, 0.05, w - 0.06, h * 0.4, d - 0.1),
            b(0.0, h, -d / 2.0 + 0.03, w, h * 2.0, 0.06),
        ],
        "sofa" => {
            let arm = 0.18;
            vec![
                b(0.0, h * 0.25, 0.05, w - arm * 2.0, h * 0.5, d - 0.1),
                b(0.0, h / 2.0, -d / 2.0 + 0.1, w, h, 0.2),
                b(-w / 2.0 + arm / 2.0, h * 0.375, 0.0, arm, h * 0.75, d),
                b(w / 2.0 - arm / 2.0, h * 0.375, 0.0, arm, h * 0.75, d),
            ]
        }
        "wc" => vec![
            b(0.0, h * 0.25, d * 0.15, w, h * 0.5, d * 0.7),
            b(0.0, h / 2.0, -d / 2.0 + d * 0.1, w, h, d * 0.2),
        ],
        "basin" => vec![
            b(0.0, h - 0.08, 0.0, w, 0.16, d),
            b(0.0, (h - 0.16) / 2.0, -d / 4.0, w * 0.3, h - 0.16, d * 0.3),
        ],
        _ => vec![b(0.0, h / 2.0, 0.0, w, h, d)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(w: f64, h: f64) -> Vec<Point> {
        vec![Point { x: 0.0, y: 0.0 }, Point { x: w, y: 0.0 }, Point { x: w, y: h }, Point { x: 0.0, y: h }]
    }

    #[test]
    fn area_and_perimeter_of_a_rectangle() {
        assert!((polygon_area(&rect(4.0, 3.0)) - 12.0).abs() < 1e-9);
        assert!((polygon_perimeter(&rect(4.0, 3.0)) - 14.0).abs() < 1e-9);
    }

    #[test]
    fn a_regular_polygon_starts_at_the_corner_given() {
        let hex = regular_polygon(Point { x: 1.0, y: 1.0 }, Point { x: 3.0, y: 1.0 }, 6);
        assert_eq!(hex.len(), 6);
        assert!((hex[0].x - 3.0).abs() < 1e-9 && (hex[3].x + 1.0).abs() < 1e-9);
        // Six triangles of side 2: 6 × √3.
        assert!((polygon_area(&hex) - 6.0 * 3f64.sqrt()).abs() < 1e-9);
        assert_eq!(regular_polygon(Point { x: 0.0, y: 0.0 }, Point { x: 1.0, y: 0.0 }, 1).len(), 3);
    }

    #[test]
    fn stair_steps_divide_the_rise_evenly() {
        let s = stair_steps(2.0, 3.0);
        assert_eq!(s.count, 18);
        assert!((s.riser * 18.0 - 3.0).abs() < 1e-9);
        assert!((s.going * 18.0 - 2.0).abs() < 1e-9);
        assert_eq!(stair_steps(1.0, 0.1).count, 2, "never fewer than two steps");
    }

    #[test]
    fn a_rectangle_gets_a_hip_roof_with_a_ridge() {
        let tris = roof_triangles(&rect(4.0, 3.0), 30.0);
        assert_eq!(tris.len(), 6 * 9);
        let top = tris.chunks(3).map(|v| v[1]).fold(0.0, f64::max);
        // The ridge is half the short side in, at the pitch.
        assert!((top - 1.5 * 30f64.to_radians().tan()).abs() < 1e-9);
    }

    #[test]
    fn other_boundaries_rise_to_one_peak() {
        let triangle = vec![Point { x: 0.0, y: 0.0 }, Point { x: 4.0, y: 0.0 }, Point { x: 0.0, y: 4.0 }];
        assert_eq!(roof_triangles(&triangle, 20.0).len(), 3 * 9);
        assert!(roof_triangles(&triangle[..2], 20.0).is_empty());
    }

    #[test]
    fn a_face_located_wall_runs_half_a_thickness_from_its_line() {
        let mut wall = Wall {
            id: "w".into(), level_id: "l".into(), ax: 0.0, ay: 0.0, bx: 4.0, by: 0.0, thickness: 0.2, height: 3.0,
            type_id: None, material_id: None, location: None, base_offset: None, structural: None, top_level: None, top_offset: None, slant: None, curtain: None,
        };
        assert_eq!(wall_centre(&wall), (0.0, 0.0, 4.0, 0.0));
        wall.location = Some(1); // the line is the exterior face, which is on the left (up the screen)
        assert_eq!(wall_centre(&wall), (0.0, 0.1, 4.0, 0.1));
        wall.location = Some(2);
        assert_eq!(wall_centre(&wall), (0.0, -0.1, 4.0, -0.1));
    }

    #[test]
    fn a_table_is_a_top_and_four_legs() {
        assert_eq!(component_parts("table", 1.6, 0.9, 0.75).len(), 5);
        assert_eq!(component_parts("unknown", 1.0, 1.0, 1.0).len(), 1);
    }
}
