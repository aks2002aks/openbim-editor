//! Plant for a building's services: a standby generator, fire pumps with their controller, and chargers for electric
//! cars. Our own designs, no maker's. Each stands with its back at -z.

use super::*;

const FIRE: Look = Look::Paint(0xb3261e, 0.0);
const INK: Look = Look::Paint(0x24272b, 0.0);
const CAST: Look = Look::Paint(0x4b5157, 0.0);
const GREEN: Look = Look::Paint(0x3fae6a, 0.0);

/// A pipe flange across a pipe that runs from `a` towards `b`, at `a`.
fn flange(a: [f64; 3], axis: usize, r: f64, look: Look) -> (Form, Look) {
    let mut b = a;
    b[axis] += 0.022;
    bar(a, b, r, look)
}
/// An electric motor lying along x: its finned body, its fan cowl, its terminal box and its feet.
fn motor(x0: f64, x1: f64, y: f64, r: f64, look: Look) -> Parts {
    let long = x1 - x0;
    let mut out = vec![bar([x0, y, 0.0], [x1 - long * 0.2, y, 0.0], r * 0.9, look), bar([x1 - long * 0.2, y, 0.0], [x1, y, 0.0], r * 0.97, INK)];
    out.extend((1..7).map(|i| x0 + long * 0.78 * i as f64 / 7.0).map(|x| bar([x, y, 0.0], [x + long * 0.03, y, 0.0], r, look)));
    out.push(bx(x0 + long * 0.3, x0 + long * 0.55, y + r * 0.8, y + r * 1.3, -r * 0.4, r * 0.4, look));
    out.extend([-1.0, 1.0].map(|s| bx(x0 + long * 0.08, x0 + long * 0.7, y - r * 1.12, y - r * 0.7, s * r * 0.55 - r * 0.16, s * r * 0.55 + r * 0.16, look)));
    out
}
/// A centrifugal pump turned from the end of a shaft at `x`, with its inlet along x and its outlet upward.
fn volute(x: f64, y: f64, r: f64, top: f64, look: Look) -> Parts {
    vec![
        bar([x, y, 0.0], [x + r * 0.7, y, 0.0], r, look),
        bar([x - r * 0.45, y, 0.0], [x, y, 0.0], r * 0.42, look),
        cyl(x + r * 0.35, 0.0, y, top, r * 0.42, r * 0.36, look),
        (Form::Bar([x + r * 0.35, top - 0.022, 0.0], [x + r * 0.35, top, 0.0], r * 0.62, r * 0.62), CAST),
        bar([x + r * 0.7, y, 0.0], [x + r * 1.5, y, 0.0], r * 0.46, look),
        flange([x + r * 1.5 - 0.022, y, 0.0], 0, r * 0.7, CAST),
        bx(x + r * 0.1, x + r * 0.6, 0.12_f64.min(y * 0.4), y - r * 0.8, -r * 0.4, r * 0.4, look),
    ]
}
/// A steel frame under a set, on rubber feet.
fn skid(x: f64, b: f64, f: f64, y0: f64, y1: f64, look: Look) -> Parts {
    let mut out = frame([-x, x, b, f], [-x + 0.08, x - 0.08, b + 0.08, f - 0.08], y0, y1, look);
    out.push(bx(-x + 0.08, x - 0.08, y1 - 0.012, y1, b + 0.08, f - 0.08, look));
    out.extend([-0.85, 0.85].iter().flat_map(|i| [b + 0.04, f - 0.04].map(|z| cyl(i * x, z, 0.0, y0, 0.03, 0.03, INK))));
    out
}

pub(super) fn machine(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        "generator" => {
            // A canopy over the set, on a base that is its day tank, with the exhaust through the roof.
            let (base, top) = (h * 0.16, h * 0.88);
            out.push(bx(-x, x, 0.04, base, b + 0.03, f - 0.03, INK));
            out.extend([-0.8, 0.8].map(|s| bx(s * x - 0.12, s * x + 0.12, 0.0, 0.04, b + 0.03, f - 0.03, CAST)));
            out.push((Form::Side(vec![(-x + 0.02, base), (x - 0.02, base), (x - 0.02, top - 0.1), (x - 0.14, top), (-x + 0.14, top), (-x + 0.02, top - 0.1)], b + 0.02, f - 0.02), OWN));
            // Doors on both long sides, each with a handle and hinges; louvres at the end where the air goes in.
            let doors = ((w / 0.95) as usize).max(2);
            for i in 0..doors {
                let (p, q) = (-x + 0.2 + (w - 0.4) * i as f64 / doors as f64 + 0.015, -x + 0.2 + (w - 0.4) * (i + 1) as f64 / doors as f64 - 0.015);
                for s in [-1.0, 1.0] {
                    let z = s * (f - 0.02);
                    out.push(bx(p, q, base + 0.06, top - 0.16, z, z + s * 0.012, OWN));
                    out.push(bx(q - 0.1, q - 0.05, h * 0.5, h * 0.56, z + s * 0.012, z + s * 0.035, INK));
                    if i == 0 {
                        out.extend((0..8).map(|j| base + 0.14 + j as f64 * (top - base - 0.4) / 8.0).map(|y| bx(p + 0.08, q - 0.16, y, y + 0.03, z + s * 0.012, z + s * 0.024, INK)));
                    }
                }
            }
            for s in [-1.0, 1.0] {
                let n = ((top - base - 0.3) / 0.09) as usize;
                out.extend((0..n).map(|j| base + 0.12 + j as f64 * 0.09).map(|y| bx(s * (x - 0.02), s * (x - 0.004), y, y + 0.045, b + 0.12, f - 0.12, INK)));
            }
            // The control panel behind its window, the stop button, and the lifting eyes.
            let c = x - 0.42;
            out.push(bx(c - 0.17, c + 0.17, h * 0.58, h * 0.74, f - 0.008, f + 0.004, BLACK_GLASS));
            out.push(bx(c - 0.1, c + 0.02, h * 0.62, h * 0.7, f + 0.004, f + 0.007, GREEN));
            out.push(bar([c, h * 0.5, f - 0.008], [c, h * 0.5, f + 0.03], 0.03, FIRE));
            out.extend([-0.6, 0.6].map(|s| bar([s * x, top, 0.0], [s * x, top + 0.07, 0.0], 0.03, CAST)));
            out.push(cyl(-x * 0.55, 0.0, top, h, 0.075, 0.075, METAL));
            out.push(cyl(-x * 0.55, 0.0, h - 0.02, h, 0.1, 0.1, METAL));
        }
        "firepump" => {
            let (r, y) = ((h * 0.17).min(d * 0.27), h * 0.42);
            out.extend(skid(x, b, f, 0.03, 0.14, OWN));
            let from = -x * 0.05;
            if k.has("diesel") {
                // An engine: block, heads, sump, radiator with its fan, air filter and exhaust.
                let (e0, e1) = (from + 0.12, x - 0.2);
                out.push(bx(e0, e1, y - h * 0.14, y + h * 0.16, -d * 0.2, d * 0.2, CAST));
                out.push(bx(e0 + 0.04, e1 - 0.04, 0.16, y - h * 0.14, -d * 0.14, d * 0.14, INK));
                let n = 4;
                out.extend((0..n).map(|i| e0 + 0.03 + (e1 - e0 - 0.06) * i as f64 / n as f64).map(|p| bx(p, p + (e1 - e0) * 0.2, y + h * 0.16, y + h * 0.22, -d * 0.15, d * 0.15, FIRE)));
                out.push(bar([e0, y + h * 0.1, d * 0.24], [e1, y + h * 0.1, d * 0.24], 0.04, INK));
                out.push(bx(e1, e1 + 0.03, 0.16, y + h * 0.28, -d * 0.36, d * 0.36, INK));
                out.extend(ring_x(e1 + 0.03, y + h * 0.02, d * 0.3, d * 0.26, 0.012, METAL));
                out.push(bar([e0 + 0.2, y + h * 0.3, -d * 0.1], [e0 + 0.55, y + h * 0.3, -d * 0.1], h * 0.07, INK));
                out.push(cyl(e0 + 0.12, d * 0.1, y + h * 0.22, h, 0.045, 0.045, METAL));
                // Two batteries to start it.
                out.extend([0.0, 0.26].map(|p| bx(-x + 0.12 + p, -x + 0.34 + p, 0.14, 0.34, b + 0.06, b + 0.24, INK)));
            } else {
                out.extend(motor(from + 0.14, x - 0.06, y, r, FIRE));
                out.extend([-1.0, 1.0].map(|s| bx(from + 0.18, x - 0.22, 0.14, y - r * 1.1, s * r * 0.35, s * r * 0.8, OWN)));
            }
            // The coupling under its guard, and the pump at the other end with its pipes.
            out.push(bar([from - 0.02, y, 0.0], [from + 0.14, y, 0.0], r * 0.4, Look::Paint(0xe0b02c, 0.0)));
            let turned: Parts = volute(0.0, y, r * 1.05, (h * 0.86).min(y + r * 3.0), FIRE);
            out.extend(mirrored(turned, from - 0.02));
            out.push(cyl(-x * 0.25, d * 0.18, y + r * 0.6, y + r * 1.5, 0.01, 0.01, METAL));
            out.push(bar([-x * 0.25, y + r * 1.62, d * 0.18 - 0.02], [-x * 0.25, y + r * 1.62, d * 0.18 + 0.025], 0.05, WHITE));
        }
        "jockey" => {
            // An upright pump of many stages with its motor on top.
            let r = (w * 0.24).min(d * 0.28);
            out.push(bx(-r * 1.5, r * 1.5, 0.0, 0.03, -r * 1.5, r * 1.5, CAST));
            out.push(cyl(0.0, 0.0, 0.03, h * 0.17, r * 1.15, r, FIRE));
            for s in [-1.0, 1.0] {
                out.push(bar([s * r * 0.8, h * 0.1, 0.0], [s * (x - 0.022), h * 0.1, 0.0], r * 0.34, FIRE));
                out.push(flange([if s < 0.0 { -x } else { x - 0.022 }, h * 0.1, 0.0], 0, r * 0.66, CAST));
            }
            out.push(cyl(0.0, 0.0, h * 0.17, h * 0.55, r * 0.78, r * 0.78, OWN));
            out.extend((0..4).map(|i| TAU * (i as f64 + 0.5) / 4.0).map(|a| cyl(r * 0.92 * a.cos(), r * 0.92 * a.sin(), h * 0.15, h * 0.57, 0.007, 0.007, METAL)));
            out.push(cyl(0.0, 0.0, h * 0.55, h * 0.64, r, r * 0.9, FIRE));
            out.push(cyl(0.0, 0.0, h * 0.64, h * 0.92, r * 0.88, r * 0.88, FIRE));
            out.extend((0..6).map(|i| h * (0.66 + 0.042 * i as f64)).map(|y| cyl(0.0, 0.0, y, y + h * 0.014, r * 0.98, r * 0.98, FIRE)));
            out.push(cyl(0.0, 0.0, h * 0.92, h, r * 0.95, r * 0.85, INK));
            out.push(bx(-r * 0.4, r * 0.4, h * 0.72, h * 0.84, r * 0.8, r * 1.35, FIRE));
        }
        "controller" => {
            out.push(bx(-x, x, 0.0, 0.1, b + 0.02, f - 0.03, OWN));
            out.push(bx(-x, x, 0.1, h, b, f - 0.02, FIRE));
            out.push(bx(-x + 0.02, x - 0.02, 0.12, h - 0.02, f - 0.02, f, FIRE));
            out.push(bx(-x * 0.6, x * 0.6, h * 0.72, h * 0.88, f, f + 0.004, BLACK_GLASS));
            out.extend([(-0.45, GREEN), (-0.15, GREEN), (0.15, Look::Paint(0xe0b02c, 0.0)), (0.45, WHITE)].map(|(g, look)| bar([x * g, h * 0.65, f], [x * g, h * 0.65, f + 0.012], 0.015, look)));
            out.push(bar([0.0, h * 0.52, f], [0.0, h * 0.52, f + 0.02], 0.045, INK));
            out.push(bx(-0.012, 0.012, h * 0.52 - 0.05, h * 0.52 + 0.05, f + 0.02, f + 0.045, INK));
            out.push(bx(x - 0.07, x - 0.045, h * 0.42, h * 0.52, f, f + 0.03, METAL));
            out.extend((0..5).map(|i| h * 0.16 + i as f64 * 0.035).map(|y| bx(-x * 0.6, x * 0.6, y, y + 0.012, f, f + 0.004, INK)));
        }
        "charger" => {
            // One or two outlets, on a wall or on a post. The cable hangs in a loop from the plug to the box.
            let post = k.has("post");
            let (low, z) = if post { (h * 0.64, 0.02) } else { (h * 0.28, b) };
            let deep = if post { d * 0.32 } else { d * 0.62 };
            if post {
                out.push(bx(-x * 0.7, x * 0.7, 0.0, 0.02, b * 0.8, f * 0.8, CAST));
                out.push(bx(-x * 0.42, x * 0.42, 0.02, h * 0.98, -deep * 0.5, deep * 0.5, INK));
            }
            for s in if post { vec![-1.0, 1.0] } else { vec![1.0] } {
                let (z0, z1) = if post { (s * deep * 0.5, s * (deep * 0.5 + d * 0.12)) } else { (z, z + deep) };
                let face = |g: f64| z1 + s * g;
                let half = if post { x * 0.72 } else { x };
                out.push(bx(-half, half, low, h, z0, z1, OWN));
                out.push(bx(-half * 0.86, half * 0.86, low + (h - low) * 0.1, h - (h - low) * 0.06, z1, face(0.006), BLACK_GLASS));
                out.push(bx(-half * 0.5, half * 0.5, h - (h - low) * 0.18, h - (h - low) * 0.15, face(0.006), face(0.009), GREEN));
                // The plug in its holster, and the cable.
                let (px, py) = (half * 0.3, low + (h - low) * 0.42);
                out.push(bar([px, py, face(0.006)], [px, py, face(0.045)], 0.034, INK));
                out.push(bar([px, py, face(0.045)], [px, py - 0.07, face(0.075)], 0.02, INK));
                let floor = if post { h * 0.2 } else { 0.0 };
                let dip = floor + 0.012;
                let loop_: Vec<[f64; 3]> = vec![[px, py - 0.07, face(0.075)], [px + half * 0.35, low - (low - dip) * 0.45, face(0.07)], [px + half * 0.1, dip + (low - dip) * 0.12, face(0.05)], [-half * 0.2, dip, face(0.04)], [-half * 0.62, dip + (low - dip) * 0.25, face(0.03)], [-half * 0.5, low, z1 - s * 0.02]];
                out.extend(loop_.windows(2).map(|p| bar(p[0], p[1], 0.011, INK)));
                out.extend(loop_[1..loop_.len() - 1].iter().map(|p| ball(p[0], p[1], p[2], 0.011, 0.011, 0.011, INK)));
            }
        }
        _ => {}
    }
    out
}

/// A ring standing upright and facing along x: a fan's guard.
fn ring_x(x: f64, y: f64, outer: f64, inner: f64, thick: f64, look: Look) -> Parts {
    let r = (outer - inner) / 2.0;
    let at = |i: usize| {
        let t = TAU * i as f64 / 20.0;
        [x + thick / 2.0, y + (inner + r) * t.sin(), (inner + r) * t.cos()]
    };
    let mut out: Parts = (0..20).map(|i| bar(at(i), at(i + 1), r * 0.5, look)).collect();
    out.extend((0..5).map(|i| TAU * i as f64 / 5.0).map(|t| bar([x + thick, y, 0.0], [x + thick, y + inner * 0.9 * t.sin(), inner * 0.9 * t.cos()], r * 0.5, look)));
    out
}
/// Turned to the other hand along x, and moved to `at`.
fn mirrored(parts: Parts, at: f64) -> Parts {
    parts
        .into_iter()
        .map(|(form, look)| {
            let form = match form {
                Form::Box([x0, x1, y0, y1, z0, z1]) => Form::Box([at - x1, at - x0, y0, y1, z0, z1]),
                Form::Bar(a, b, r, s) => Form::Bar([at - a[0], a[1], a[2]], [at - b[0], b[1], b[2]], r, s),
                other => other,
            };
            (form, look)
        })
        .collect()
}
