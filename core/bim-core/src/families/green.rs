//! Terraces, gardens and indoor plants, of our own design.

use super::home::*;
use super::*;

const POT: Look = Look::Paint(0x57534e, 0.0);
const SOIL: Look = Look::Paint(0x3a2f27, 0.0);
const TRUNK: Look = Look::Paint(0x7c6247, 0.0);
const DEEP: Look = Look::Paint(0x3f6b3f, 0.0);
const FRESH: Look = Look::Paint(0x7ba05a, 0.0);
const OLIVE: Look = Look::Paint(0x8a9a72, 0.0);
const CUSHION: Look = Look::Paint(0xece7dc, 0.0);

/// A pot with soil in it, narrower at the foot.
fn pot(x: f64, z: f64, r: f64, h: f64, look: Look) -> Parts {
    let mut out = turned(x, z, &[(0.0, r * 0.72), (h * 0.9, r * 0.97), (h, r)], look);
    out.push(cyl(x, z, h, h + 0.004, r * 0.9, r * 0.9, SOIL));
    out
}
/// A leaf lying nearly flat, from its stem outward: pointed, or notched like a monstera's.
fn leaf(x: f64, y: f64, z: f64, turn: f64, long: f64, wide: f64, notched: bool, look: Look) -> (Form, Look) {
    let side: &[(f64, f64)] = if notched { &[(0.0, 0.05), (-0.08, 0.42), (0.12, 0.92), (0.3, 1.0), (0.32, 0.5), (0.45, 0.96), (0.58, 0.82), (0.58, 0.4), (0.74, 0.6), (0.86, 0.32)] } else { &[(0.0, 0.08), (0.2, 0.7), (0.45, 1.0), (0.7, 0.8), (0.9, 0.35)] };
    let (s, c) = turn.sin_cos();
    let at = |(u, v): (f64, f64)| (x + long * u * c - wide / 2.0 * v * s, z + long * u * s + wide / 2.0 * v * c);
    let outline = side.iter().map(|p| at(*p)).chain([at((1.0, 0.0))]).chain(side.iter().rev().map(|(u, v)| at((*u, -v)))).collect();
    (Form::Plan(outline, y, y + 0.006), look)
}
/// A frond that arches out and down, with leaflets along it.
fn frond(from: [f64; 3], turn: f64, long: f64, rise: f64, drop: f64, look: Look) -> Parts {
    const N: usize = 9;
    let (s, c) = turn.sin_cos();
    let at = |g: f64| [from[0] + long * g * c, from[1] + rise * (TAU / 2.0 * (g * 0.8)).sin() - drop * g * g, from[2] + long * g * s];
    let mut out = vec![];
    for i in 0..N {
        let (p, q) = (at(i as f64 / N as f64), at((i + 1) as f64 / N as f64));
        out.push((Form::Bar(p, q, 0.012 * (1.0 - i as f64 / N as f64) + 0.003, 0.012 * (1.0 - (i + 1) as f64 / N as f64) + 0.003), look));
        if i > 0 {
            let l = long * 0.3 * (TAU / 2.0 * (0.15 + 0.8 * i as f64 / N as f64)).sin();
            for g in [-1.0, 1.0] {
                let (ox, oz) = (c * 0.55 - g * s, s * 0.55 + g * c);
                out.push((Form::Bar(p, [p[0] + l * ox, p[1] - l * 0.35, p[2] + l * oz], 0.013, 0.002), look));
            }
        }
    }
    out
}
/// A rounded crown of leaves made of many small balls.
fn crown(x: f64, y: f64, z: f64, r: f64, tall: f64, n: usize, looks: [Look; 2]) -> Parts {
    (0..n)
        .map(|i| {
            // Spread evenly over a ball.
            let v = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let (a, q) = (TAU * i as f64 * 0.618, (1.0 - v * v).sqrt());
            let s = r * 0.36;
            ball(x + r * 0.7 * q * a.cos(), y + tall * 0.7 * v, z + r * 0.7 * q * a.sin(), s, s * 0.85, s, looks[i % 2])
        })
        .collect()
}
/// A cushion lying flat.
fn pad(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> Parts {
    vec![soft(x0, x1, y0, y1, z0, z1, 0.05, CUSHION), soft(x0 + 0.02, x1 - 0.02, y1, y1 + 0.012, z0 + 0.02, z1 - 0.02, 0.05, CUSHION)]
}

pub(super) fn green(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let r = x.min(f);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        // ---- terraces ----
        "lounger" => {
            // Its head is at the back, raised.
            let y = (h * 0.4).min(0.34);
            out.extend(frame([-x, x, b, f], [-x + 0.05, x - 0.05, b + 0.05, f - 0.05], y - 0.05, y, OWN));
            out.extend(legs(w, d * 0.9, y - 0.05, 0.05, OWN));
            let hinge = b + d * 0.36;
            out.extend((0..9).map(|i| hinge + (f - hinge - 0.05) * i as f64 / 9.0).map(|z| bx(-x + 0.05, x - 0.05, y - 0.03, y - 0.005, z, z + 0.05, OWN)));
            out.extend(pad(-x + 0.03, x - 0.03, y, y + 0.08, hinge, f - 0.03));
            let n = 7;
            for i in 0..n {
                let z = |i: usize| hinge - (hinge - b - 0.06) * i as f64 / n as f64;
                let top = |i: usize| y + (h - y) * i as f64 / n as f64;
                out.push(bx(-x + 0.03, x - 0.03, top(i) * 0.98, top(i + 1) + 0.05, z(i + 1), z(i), CUSHION));
            }
            out.push(bar([-x * 0.6, h + 0.02, b + 0.17], [x * 0.6, h + 0.02, b + 0.17], 0.055, OWN));
            out.extend(folded(0.0, f - 0.22, y + 0.092, w * 0.55, 0.26, 2, Look::Paint(0x9fb9b4, 0.0)));
        }
        "parasol" => {
            let y = h * 0.82;
            out.push(soft(-0.28_f64.max(-x * 0.4), 0.28_f64.min(x * 0.4), 0.0, 0.07, -0.28_f64.min(f * 0.4), 0.28_f64.min(f * 0.4), 0.04, STONE));
            out.push(cyl(0.0, 0.0, 0.07, h, 0.024, 0.02, WOOD));
            for i in 0..4 {
                let g = |i: usize| 1.0 - i as f64 / 4.0;
                out.push((Form::Bar([0.0, y + (h - y) * i as f64 / 4.0, 0.0], [0.0, y + (h - y) * (i + 1) as f64 / 4.0, 0.0], (r * g(i)).max(0.02), (r * g(i + 1)).max(0.02)), OWN));
            }
            out.extend(ring(0.0, 0.0, (r, r), (r - 0.01, r - 0.01), y - 0.12, y, OWN));
            out.extend((0..8).map(|i| TAU * i as f64 / 8.0).map(|a| bar([0.0, y - 0.32, 0.0], [r * 0.6 * a.cos(), y - 0.005, r * 0.6 * a.sin()], 0.008, WOOD)));
            out.push(ball(0.0, h + 0.03, 0.0, 0.035, 0.035, 0.035, WOOD));
        }
        "outsofa" => {
            // A sofa at the back, two armchairs in front and a low table between.
            let seat = |x0: f64, x1: f64, z0: f64, z1: f64, back: i32, out: &mut Parts| {
                let (y, t) = (0.3, h);
                out.extend(frame([x0, x1, z0, z1], [x0 + 0.05, x1 - 0.05, z0 + 0.05, z1 - 0.05], y - 0.06, y, OWN));
                out.extend([(x0, z0), (x1 - 0.05, z0), (x0, z1 - 0.05), (x1 - 0.05, z1 - 0.05)].map(|(p, q)| bx(p, p + 0.05, 0.0, t * 0.82, q, q + 0.05, OWN)));
                let n = (((x1 - x0) / 0.8).round() as usize).max(1);
                let (bz0, bz1, sz0, sz1) = if back < 0 { (z0 + 0.04, z0 + 0.2, z0 + 0.18, z1) } else { (z1 - 0.2, z1 - 0.04, z0, z1 - 0.18) };
                for i in 0..n {
                    let (p, q) = (x0 + 0.06 + (x1 - x0 - 0.12) * i as f64 / n as f64 + 0.004, x0 + 0.06 + (x1 - x0 - 0.12) * (i + 1) as f64 / n as f64 - 0.004);
                    out.extend(pad(p, q, y, y + 0.13, sz0, sz1));
                    out.push(soft(p, q, y + 0.13, t, bz0, bz1, 0.05, CUSHION));
                }
                out.extend([x0, x1 - 0.05].map(|p| bx(p, p + 0.05, t * 0.78, t * 0.82, z0, z1, OWN)));
                let (g0, g1) = if back < 0 { (z0, z0 + 0.03) } else { (z1 - 0.03, z1) };
                out.extend((0..5).map(|i| y + 0.04 + i as f64 * (t * 0.8 - y - 0.04) / 5.0).map(|yy| bx(x0, x1, yy, yy + 0.05, g0, g1, OWN)));
            };
            let deep = (d * 0.33).min(0.85);
            seat(-x * 0.86, x * 0.86, b, b + deep, -1, &mut out);
            seat(-x * 0.86, -x * 0.86 + w * 0.32, f - deep, f, 1, &mut out);
            seat(x * 0.86 - w * 0.32, x * 0.86, f - deep, f, 1, &mut out);
            let (tx, tz) = (w * 0.24, (d - 2.0 * deep) * 0.32);
            out.push(bx(-tx, tx, 0.3, 0.33, -tz, tz, STONE));
            out.push(bx(-tx * 0.8, tx * 0.8, 0.0, 0.3, -tz * 0.7, tz * 0.7, OWN));
            out.extend(pillow(-x * 0.6, 0.62, b + 0.28, 0.2, 0.18, 0.07, THROW));
            out.extend(pillow(x * 0.62, 0.62, b + 0.28, 0.2, 0.18, 0.07, OLIVE));
        }
        "outdining" => {
            let (tx, tz) = (x * 0.8, (d * 0.27).min(0.55));
            out.extend((0..7).map(|i| -tz + 2.0 * tz * i as f64 / 7.0).map(|z| bx(-tx, tx, h * 0.88 - 0.03, h * 0.88, z + 0.004, z + 2.0 * tz / 7.0 - 0.004, OWN)));
            for s in [-1.0, 1.0] {
                out.extend([-0.7, 0.7].map(|g| (Form::Bar([s * tx * 0.86, 0.0, g * tz], [s * tx * 0.72, h * 0.88 - 0.03, g * tz * 0.6], 0.02, 0.03), OWN)));
            }
            out.push(bx(-tx * 0.7, tx * 0.7, h * 0.88 - 0.09, h * 0.88 - 0.03, -0.03, 0.03, OWN));
            let n = ((2.0 * tx / 0.62) as usize).max(2);
            for i in 0..n {
                let c = -tx + 2.0 * tx * (i as f64 + 0.5) / n as f64;
                for s in [-1.0, 1.0] {
                    let z = s * (tz + 0.16);
                    out.extend([(-0.2, -0.18), (0.2, -0.18), (-0.2, 0.2), (0.2, 0.2)].map(|(p, q)| cyl(c + p, z + s * q, 0.0, 0.43, 0.011, 0.011, INK)));
                    out.push(soft(c - 0.23, c + 0.23, 0.43, 0.48, z - 0.23, z + 0.23, 0.06, CUSHION));
                    // The back of woven rope.
                    out.extend((0..7).map(|j| c - 0.21 + 0.07 * j as f64).map(|p| cyl(p, z + s * 0.22, 0.45, h, 0.01, 0.01, GREY)));
                    out.push(bar([c - 0.22, h, z + s * 0.22], [c + 0.22, h, z + s * 0.22], 0.014, INK));
                }
            }
        }
        "firepit" => {
            let top = h * 0.72;
            if k.has("long") {
                out.push(soft(-x * 0.94, x * 0.94, 0.0, top - 0.05, b * 0.9, f * 0.9, 0.05, OWN));
                out.extend(top_with_hole([-x, x, b, f], 0.0, 0.0, w * 0.68, d * 0.3, false, top - 0.05, top, OWN));
                out.push(bx(-w * 0.34, w * 0.34, top - 0.05, top - 0.02, -d * 0.15, d * 0.15, GREY));
                out.extend((0..11).map(|i| (i, -w * 0.29 + w * 0.058 * i as f64)).map(|(i, c)| cyl(c, 0.02 * (i % 2) as f64, top - 0.02, top + (h - top) * [0.7, 1.0, 0.8][i % 3], 0.03, 0.002, FLAME)));
            } else {
                out.push(cyl(0.0, 0.0, 0.0, top - 0.05, r * 0.72, r * 0.95, OWN));
                out.extend(ring(0.0, 0.0, (r, r), (r * 0.55, r * 0.55), top - 0.05, top, OWN));
                out.push(cyl(0.0, 0.0, top - 0.05, top - 0.02, r * 0.56, r * 0.56, GREY));
                out.extend((0..9).map(|i| (i, TAU * i as f64 / 9.0)).map(|(i, a)| cyl(r * 0.3 * a.cos(), r * 0.3 * a.sin(), top - 0.02, top + (h - top) * [0.6, 0.85, 0.7][i % 3], 0.035, 0.002, FLAME)));
                out.push(cyl(0.0, 0.0, top - 0.02, h, 0.05, 0.002, FLAME));
            }
        }
        "barbecue" => {
            // A stone counter with a hooded grill, a side burner, a sink and doors under it.
            let top = h * 0.74;
            out.push(bx(-x, x, top - 0.05, top, b, f, STONE));
            out.push(bx(-x + 0.03, x - 0.03, 0.08, top - 0.05, b + 0.03, f - 0.04, OWN));
            out.push(bx(-x + 0.06, x - 0.06, 0.0, 0.08, b + 0.08, f - 0.09, INK));
            let g = (w * 0.24).min(0.48);
            let c = -x * 0.3;
            out.push(bx(c - g, c + g, top - 0.17, top + 0.02, b + 0.06, f + 0.01, STEEL));
            let roof: Vec<(f64, f64)> = (0..=8).map(|i| TAU / 2.0 * i as f64 / 8.0).map(|t| (c - g * t.cos(), top + 0.02 + (h - top - 0.02) * t.sin().powf(0.45))).collect();
            out.push((Form::Side(roof, b + 0.08, f - 0.08), STEEL));
            out.push(bar([c - g * 0.8, top + 0.1, f - 0.02], [c + g * 0.8, top + 0.1, f - 0.02], 0.012, METAL));
            out.extend((0..4).map(|i| c - g * 0.72 + g * 0.48 * i as f64).map(|p| bar([p, top - 0.08, f + 0.01], [p, top - 0.08, f + 0.04], 0.024, INK)));
            out.extend(top_with_hole([x * 0.42, x * 0.86, b + 0.14, f - 0.14], x * 0.64, 0.0, x * 0.34, d * 0.4, false, top, top + 0.004, STEEL));
            out.push(bx(x * 0.47, x * 0.81, top, top + 0.002, -d * 0.2, d * 0.2, INK));
            out.extend(tap(x * 0.64, b + 0.1, top, d * 0.24));
            let n = ((w / 0.55) as usize).max(3);
            for i in 0..n {
                let (p, q) = (-x + 0.05 + (w - 0.1) * i as f64 / n as f64 + 0.01, -x + 0.05 + (w - 0.1) * (i + 1) as f64 / n as f64 - 0.01);
                out.push(bx(p, q, 0.12, top - 0.2, f - 0.04, f - 0.025, STEEL));
                out.push(bar([p + 0.05, top - 0.25, f], [q - 0.05, top - 0.25, f], 0.008, METAL));
            }
        }
        "daybed" => {
            // Four posts and a roof with cloth at the corners.
            let y = 0.34;
            out.push(bx(-x, x, y - 0.12, y, b, f, OWN));
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| bx(i * x, i * (x - 0.07), 0.0, h, j * f, j * (f - 0.07), OWN)));
            out.extend(frame([-x, x, b, f], [-x + 0.07, x - 0.07, b + 0.07, f - 0.07], h - 0.09, h, OWN));
            out.extend((1..9).map(|i| b + d * i as f64 / 9.0).map(|z| bx(-x + 0.07, x - 0.07, h - 0.07, h - 0.02, z - 0.02, z + 0.02, OWN)));
            out.extend(pad(-x + 0.03, x - 0.03, y, y + 0.2, b + 0.03, f - 0.03));
            for (i, look) in [CUSHION, THROW, CUSHION, OLIVE].into_iter().enumerate() {
                out.extend(pillow(-x + w * (i as f64 + 0.5) / 4.0, y + 0.42, b + 0.18 + 0.05 * (i % 2) as f64, (w / 9.0).min(0.27), 0.21, 0.08, look));
            }
            for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                out.extend((0..5).map(|n| cyl(i * (x - 0.11 - 0.045 * n as f64), j * (f - 0.035), 0.05, h - 0.09, 0.026, 0.02, LINEN)));
            }
        }
        "hottub" => {
            out.push(soft(-x, x, 0.0, h - 0.06, b, f, 0.2, OWN));
            let n = ((2.0 * (w + d) / 0.14) as usize).max(12);
            let _ = n;
            out.extend((0..((w / 0.13) as usize)).flat_map(|i| [b, f].map(|z| (i, z))).map(|(i, z)| bx(-x + 0.2 + i as f64 * 0.13, (-x + 0.205 + i as f64 * 0.13).min(x - 0.2), 0.03, h - 0.08, z - 0.004, z + 0.004, INK)));
            out.extend(top_with_hole([-x, x, b, f], 0.0, 0.0, w - 0.34, d - 0.34, true, h - 0.06, h, WHITE));
            out.push(oval(0.0, 0.0, x - 0.17, f - 0.17, h - 0.06, h - 0.045, Look::Paint(0x67b5cf, 0.0)));
            out.extend((0..10).map(|i| TAU * i as f64 / 10.0).map(|a| ball((x - 0.45) * a.cos(), h - 0.045, (f - 0.45) * a.sin(), 0.1, 0.018, 0.1, WHITE)));
            out.push(bx(x * 0.5, x * 0.8, h, h + 0.012, b + 0.03, b + 0.13, BLACK_GLASS));
            out.extend([0.0, 1.0].map(|i| bx(-0.35, 0.35, i * 0.2, i * 0.2 + 0.2, f + 0.02, f + 0.3 - i * 0.14, WOOD)));
        }
        "outshower" => {
            out.push(bx(-x, x, 0.0, 0.04, b, f, WOOD));
            out.extend((1..((d / 0.1) as usize)).map(|i| b + i as f64 * 0.1).map(|z| bx(-x, x, 0.04, 0.042, z - 0.004, z + 0.004, INK)));
            out.push(bx(-0.11, 0.11, 0.04, h, b, b + 0.09, OWN));
            out.push(bx(-0.05, 0.05, h - 0.05, h - 0.02, b, b + d * 0.55, OWN));
            out.push(cyl(0.0, b + d * 0.5, h - 0.07, h - 0.05, 0.13, 0.13, METAL));
            out.push(bar([-0.05, h * 0.5, b + 0.1], [0.05, h * 0.5, b + 0.1], 0.02, METAL));
        }
        "wallgarden" => {
            // Plants of several kinds in a frame on a wall.
            out.push(bx(-x, x, 0.0, h, b, b + 0.05, INK));
            out.extend(upright([-x, x, 0.0, h], 0.04, b, b + d * 0.6, OWN));
            let (nx, ny) = (((w / 0.17) as usize).max(3), ((h / 0.17) as usize).max(3));
            for i in 0..nx {
                for j in 0..ny {
                    let (cx, cy) = (-x + 0.05 + (w - 0.1) * (i as f64 + 0.5) / nx as f64, 0.05 + (h - 0.1) * (j as f64 + 0.5) / ny as f64);
                    let kind = ((cx * 3.1).sin() + (cy * 2.7).cos() + (cx * cy * 2.0).sin()) * 1.3;
                    let (look, s) = if kind > 1.0 { (FRESH, 0.1) } else if kind > -0.4 { (DEEP, 0.115) } else if kind > -1.6 { (LEAF, 0.105) } else { (Look::Paint(0x7a4b5a, 0.0), 0.09) };
                    out.push(ball(cx, cy, b + 0.05 + s * 0.45, s, s, (s * 0.9).min(d * 0.45), look));
                }
            }
        }
        "planterbox" => {
            out.push(bx(-x, x, 0.0, h * 0.42, b, f, OWN));
            out.push(bx(-x + 0.02, x - 0.02, h * 0.42, h * 0.42 + 0.005, b + 0.02, f - 0.02, SOIL));
            let n = ((w / 0.09) as usize).max(4);
            for i in 0..n {
                let c = -x + 0.05 + (w - 0.1) * (i as f64 + 0.5) / n as f64;
                if k.has("grass") {
                    for j in 0..6 {
                        let a = TAU * (j as f64 / 6.0 + i as f64 * 0.13);
                        out.push((Form::Bar([c, h * 0.42, 0.0], [c + 0.09 * a.cos(), h * (0.86 + 0.05 * (j % 3) as f64), d * 0.3 * a.sin()], 0.006, 0.001), [FRESH, OLIVE][j % 2]));
                    }
                } else {
                    out.push(ball(c, h * 0.68, 0.03 * ((i % 3) as f64 - 1.0), 0.1, h * 0.3, (d * 0.46).min(0.2), [DEEP, LEAF][i % 2]));
                }
            }
        }
        // ---- trees and indoor plants ----
        "palm" => {
            let p = (h * 0.2).min(r * 0.9);
            out.extend(pot(0.0, 0.0, (r * 0.32).min(0.32), p, OWN));
            let top = h * 0.66;
            for (dx, dz, g) in [(0.0, 0.0, 1.0), (0.08, 0.05, 0.8), (-0.07, 0.06, 0.65)] {
                let t = p + (top - p) * g;
                let n = 7;
                out.extend((0..n).map(|i| (p + (t - p) * i as f64 / n as f64, p + (t - p) * (i + 1) as f64 / n as f64)).map(|(a, c)| cyl(dx, dz, a, c, 0.032 * g + 0.006, 0.026 * g + 0.004, TRUNK)));
                let m = if g > 0.9 { 9 } else { 6 };
                for i in 0..m {
                    out.extend(frond([dx, t, dz], TAU * i as f64 / m as f64 + g * 2.0, r * (0.72 + 0.12 * (i % 3) as f64) * (0.6 + 0.4 * g), (h - top) * (0.7 + 0.3 * (i % 2) as f64), h * 0.14, [DEEP, LEAF][i % 2]));
                }
            }
        }
        "olive" => {
            let p = h * 0.2;
            out.extend(pot(0.0, 0.0, (r * 0.5).min(0.38), p, OWN));
            let y = h * 0.52;
            out.extend(run(&[[0.0, p, 0.0], [0.03, p + (y - p) * 0.4, 0.02], [-0.02, p + (y - p) * 0.75, 0.01], [0.0, y, 0.0]], 0.045, TRUNK));
            for i in 0..5 {
                let a = TAU * i as f64 / 5.0;
                let q = [r * 0.48 * a.cos(), h * (0.68 + 0.05 * (i % 2) as f64), r * 0.48 * a.sin()];
                out.push((Form::Bar([0.0, y - 0.05, 0.0], q, 0.028, 0.012), TRUNK));
                out.extend(crown(q[0], q[1] + h * 0.06, q[2], r * 0.42, h * 0.11, 14, [OLIVE, Look::Paint(0x74865f, 0.0)]));
            }
            out.extend(crown(0.0, h * 0.86, 0.0, r * 0.5, h * 0.12, 18, [OLIVE, Look::Paint(0x74865f, 0.0)]));
        }
        "fig" => {
            // A fiddle-leaf fig: a bare stem, then big leaves all round it.
            let p = h * 0.2;
            out.extend(pot(0.0, 0.0, (r * 0.52).min(0.26), p, OWN));
            out.push((Form::Bar([0.0, p, 0.0], [0.0, h * 0.96, 0.0], 0.018, 0.007), TRUNK));
            for i in 0..26 {
                let g = i as f64 / 25.0;
                let (y, a) = (h * (0.42 + 0.55 * g), TAU * i as f64 * 0.382);
                let long = r * (0.95 - 0.4 * g);
                out.push(leaf(0.02 * a.cos(), y, 0.02 * a.sin(), a, long, long * 0.62, false, [DEEP, LEAF, DEEP][i % 3]));
            }
        }
        "monstera" => {
            let p = h * 0.3;
            out.extend(pot(0.0, 0.0, (r * 0.5).min(0.24), p, OWN));
            for i in 0..14 {
                let (a, g) = (TAU * i as f64 * 0.382, 0.35 + 0.65 * ((i * 5) % 14) as f64 / 13.0);
                let long = r * 0.62;
                let (reach, y) = (r * 0.5 * (1.1 - g * 0.7), p + (h - p) * g);
                out.push((Form::Bar([0.0, p, 0.0], [reach * a.cos(), y, reach * a.sin()], 0.009, 0.006), FRESH));
                out.push(leaf(reach * a.cos(), y - 0.006, reach * a.sin(), a, long, long * 0.95, true, [DEEP, LEAF][i % 2]));
            }
        }
        "snake" => {
            let p = h * 0.32;
            out.extend(pot(0.0, 0.0, r * 0.92, p, OWN));
            for i in 0..15 {
                let (a, q) = (TAU * i as f64 * 0.382, r * 0.62 * (i as f64 / 15.0).sqrt());
                let t = p + (h - p) * (0.62 + 0.38 * ((i * 7) % 15) as f64 / 14.0);
                let at = [q * a.cos(), p, q * a.sin()];
                let mid = [at[0] * 1.15, (p + t) / 2.0, at[2] * 1.15];
                out.push((Form::Bar(at, mid, 0.018, 0.024), [DEEP, LEAF][i % 2]));
                out.push((Form::Bar(mid, [at[0] * 1.35, t, at[2] * 1.35], 0.024, 0.002), [DEEP, LEAF][i % 2]));
            }
        }
        "orchid" => {
            let p = h * 0.24;
            out.extend(pot(0.0, 0.0, r * 0.55, p, OWN));
            out.extend((0..5).map(|i| TAU * i as f64 / 5.0).map(|a| leaf(0.0, p + 0.01, 0.0, a, r * 0.95, r * 0.42, false, DEEP)));
            for s in [-1.0, 1.0] {
                let at = |g: f64| [s * r * (0.12 + 0.75 * g * g), p + (h - p) * (1.0 - (1.0 - g) * (1.0 - g)), 0.02 * s];
                out.extend((0..7).map(|i| bar(at(i as f64 / 7.0), at((i + 1) as f64 / 7.0), 0.003, FRESH)));
                for i in 0..5 {
                    let c = at(0.55 + 0.11 * i as f64);
                    let q = r * 0.17;
                    out.extend((0..5).map(|j| TAU * (j as f64 + 0.25) / 5.0).map(|t| ball(c[0] + q * 0.7 * t.cos(), c[1] + q * 0.7 * t.sin(), c[2] + 0.012, q * 0.55, q * 0.55, 0.006, LINEN)));
                    out.push(ball(c[0], c[1], c[2] + 0.02, q * 0.24, q * 0.24, 0.012, Look::Paint(0xb8478a, 0.0)));
                }
            }
        }
        "hanging" => {
            // A bowl on three cords, with plants that trail over its rim.
            let (y0, y1) = (h * 0.36, h * 0.54);
            out.extend(turned(0.0, 0.0, &[(y0, r * 0.3), (y0 + (y1 - y0) * 0.5, r * 0.62), (y1, r * 0.7)], OWN));
            out.push(cyl(0.0, 0.0, y1, y1 + 0.004, r * 0.64, r * 0.64, SOIL));
            out.extend((0..3).map(|i| TAU * i as f64 / 3.0).map(|a| bar([r * 0.68 * a.cos(), y1, r * 0.68 * a.sin()], [0.0, h, 0.0], 0.004, THROW)));
            out.extend(crown(0.0, y1 + 0.05, 0.0, r * 0.7, 0.1, 16, [LEAF, FRESH]));
            for i in 0..11 {
                let (a, low) = (TAU * i as f64 / 11.0, y1 * (0.05 + 0.55 * ((i * 4) % 11) as f64 / 10.0));
                let q = r * 0.78;
                out.push(bar([q * a.cos(), y1 + 0.02, q * a.sin()], [q * a.cos(), low, q * a.sin()], 0.003, LEAF));
                let n = (((y1 - low) / 0.07) as usize).max(1);
                out.extend((0..n).map(|j| ball((q + 0.02 * (j % 2) as f64) * a.cos(), low + (y1 - low) * j as f64 / n as f64, (q + 0.02 * (j % 2) as f64) * a.sin(), 0.026, 0.03, 0.026, [LEAF, FRESH][j % 2])));
            }
        }
        "pampas" => {
            let v = h * 0.42;
            out.extend(turned(0.0, 0.0, &[(0.0, r * 0.5), (v * 0.3, r * 0.72), (v * 0.62, r * 0.6), (v * 0.88, r * 0.28), (v, r * 0.33)], OWN));
            for i in 0..12 {
                let (a, g) = (TAU * i as f64 * 0.382, 0.25 + 0.75 * i as f64 / 12.0);
                let tip = [r * 0.85 * g * a.cos(), h * (0.9 + 0.1 * ((i * 5) % 12) as f64 / 11.0), r * 0.85 * g * a.sin()];
                let mid = [tip[0] * 0.55, v + (tip[1] - v) * 0.5, tip[2] * 0.55];
                out.push(bar([0.0, v * 0.95, 0.0], mid, 0.003, THROW));
                out.push((Form::Bar(mid, [tip[0] * 0.8, v + (tip[1] - v) * 0.8, tip[2] * 0.8], 0.012, 0.032), Look::Paint(0xe6d8bd, 0.0)));
                out.push((Form::Bar([tip[0] * 0.8, v + (tip[1] - v) * 0.8, tip[2] * 0.8], tip, 0.032, 0.004), Look::Paint(0xe6d8bd, 0.0)));
            }
        }
        "bonsai" => {
            let p = h * 0.16;
            out.push(soft(-x * 0.72, x * 0.72, 0.02, p, b * 0.72, f * 0.72, 0.03, OWN));
            out.extend([-0.5, 0.5].map(|s| bx(s * x - 0.02, s * x + 0.02, 0.0, 0.02, b * 0.5, f * 0.5, OWN)));
            out.push(soft(-x * 0.66, x * 0.66, p, p + 0.012, b * 0.64, f * 0.64, 0.03, DEEP));
            let stem = [[0.05 * x, p, 0.0], [-0.12 * x, h * 0.34, 0.0], [0.14 * x, h * 0.52, 0.02], [0.0, h * 0.74, 0.0]];
            out.extend(stem.windows(2).enumerate().map(|(i, s)| (Form::Bar(s[0], s[1], 0.026 - 0.006 * i as f64, 0.02 - 0.006 * i as f64), TRUNK)));
            for (cx, cy, s) in [(-0.62, 0.48, 0.42), (0.6, 0.62, 0.42), (-0.28, 0.76, 0.42), (0.08, 0.9, 0.46)] {
                out.push((Form::Bar([0.0, h * (cy - 0.08), 0.0], [cx * x, h * cy, 0.0], 0.01, 0.005), TRUNK));
                out.extend((0..7).map(|i| TAU * i as f64 / 7.0).map(|a| ball(cx * x + s * x * 0.5 * a.cos(), h * cy + 0.02, s * f * 0.5 * a.sin(), s * x * 0.42, h * 0.05, s * f * 0.42, [DEEP, LEAF][(a * 10.0) as usize % 2])));
                out.push(ball(cx * x, h * (cy + 0.035), 0.0, s * x * 0.55, h * 0.055, s * f * 0.55, LEAF));
            }
        }
        _ => {}
    }
    let _ = POT;
    out
}
