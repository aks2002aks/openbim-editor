//! Gyms and spas, lobbies, home cinemas and showpieces, of our own design.

use super::home::*;
use super::*;

const RUBBER: Look = Look::Paint(0x2b2d30, 0.0);
const LEATHER: Look = Look::Paint(0x5b3f2f, 0.0);
const FELT: Look = Look::Paint(0x2f6b52, 0.0);
const CRYSTAL: Look = Look::Paint(0xeaf4f8, 45.0);

/// A dumb-bell lying across: two heads and a grip.
fn dumbbell(x: f64, y: f64, z: f64, r: f64, long: f64) -> Parts {
    vec![bar([x, y, z - long / 2.0], [x, y, z - long * 0.18], r, RUBBER), bar([x, y, z + long * 0.18], [x, y, z + long / 2.0], r, RUBBER), bar([x, y, z - long * 0.18], [x, y, z + long * 0.18], r * 0.3, METAL)]
}
/// A stack of weight plates with its guide rods.
fn stack(x: f64, z: f64, y0: f64, y1: f64) -> Parts {
    let n = ((y1 - y0) * 0.45 / 0.035) as usize;
    let mut out: Parts = (0..n).map(|i| y0 + 0.035 * i as f64).map(|y| bx(x - 0.09, x + 0.09, y, y + 0.03, z - 0.06, z + 0.06, RUBBER)).collect();
    out.extend([-0.05, 0.05].map(|g| cyl(x + g, z, y0, y1, 0.008, 0.008, METAL)));
    out
}
/// A disc for a barbell, facing along x.
fn weight(x: f64, y: f64, z: f64, r: f64) -> (Form, Look) {
    bar([x, y, z], [x + 0.035, y, z], r, RUBBER)
}
/// A set of wheels at the corners of something.
fn castors(x: f64, z: f64, r: f64) -> Parts {
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| bar([i * x - 0.012, r, j * z], [i * x + 0.012, r, j * z], r, RUBBER)).into()
}

pub(super) fn leisure(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let r = x.min(f);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        // ---- gym and spa ----
        "cable" => {
            for s in [-1.0, 1.0] {
                out.push(bx(s * x, s * (x - 0.12), 0.0, 0.06, b, f, OWN));
                out.extend([-0.3, 0.3].map(|z| bx(s * (x - 0.02), s * (x - 0.1), 0.06, h, z * d - 0.03, z * d + 0.03, OWN)));
                out.push(bx(s * (x - 0.01), s * (x - 0.11), h * 0.1, h * 0.62, -d * 0.24, d * 0.24, Look::Paint(0x3a3f45, 40.0)));
                out.extend(stack(s * (x - 0.06), 0.0, 0.08, h * 0.95));
                out.push(cyl(s * (x - 0.2), 0.0, 0.05, h, 0.025, 0.025, METAL));
                let y = if s < 0.0 { h * 0.86 } else { h * 0.45 };
                out.push(bx(s * (x - 0.16), s * (x - 0.25), y - 0.06, y + 0.06, -0.05, 0.05, RUBBER));
                out.push(bar([s * (x - 0.25), y, 0.0], [s * (x - 0.34), y - 0.22, 0.03], 0.004, INK));
                out.push(bar([s * (x - 0.34) - 0.06, y - 0.24, 0.03], [s * (x - 0.34) + 0.06, y - 0.24, 0.03], 0.014, RUBBER));
            }
            out.push(bx(-x, x, h - 0.09, h, -0.05, 0.05, OWN));
            out.extend([-0.35, 0.35].map(|g| bar([g * x - 0.16, h - 0.16, 0.12], [g * x + 0.16, h - 0.16, 0.12], 0.016, RUBBER)));
            out.extend([-0.35, 0.35].iter().flat_map(|g| [-0.15, 0.15].map(|q| bar([g * x + q, h - 0.05, 0.05], [g * x + q, h - 0.16, 0.12], 0.012, METAL))).collect::<Vec<_>>());
        }
        "dumbbells" => {
            let rows = 3;
            out.extend([-1.0, 1.0].map(|s| (Form::Bar([s * (x - 0.05), 0.0, f - 0.05], [s * (x - 0.05), h, b + 0.06], 0.03, 0.03), OWN)));
            out.extend([-1.0, 1.0].map(|s| bx(s * (x - 0.02), s * (x - 0.08), 0.0, 0.04, b, f, OWN)));
            for j in 0..rows {
                let (y, z) = (h * (0.16 + 0.36 * j as f64), f - 0.17 - (d - 0.36) * j as f64 / (rows - 1) as f64);
                out.extend([-0.09, 0.09].map(|g| bx(-x + 0.05, x - 0.05, y - 0.02, y, z + g - 0.03, z + g + 0.03, OWN)));
                let size = 0.075 - 0.014 * j as f64;
                let n = ((w - 0.2) / (size * 2.0 + 0.035)) as usize;
                for i in 0..n {
                    out.extend(dumbbell(-x + 0.1 + (w - 0.2) * (i as f64 + 0.5) / n as f64, y + size, z, size, 0.3));
                }
            }
        }
        "rower" => {
            // It lies along its depth, the flywheel at the back.
            out.push(bx(-0.03, 0.03, 0.26, 0.32, b + 0.4, f - 0.05, OWN));
            out.push(bx(-x * 0.8, x * 0.8, 0.0, 0.05, f - 0.14, f - 0.06, RUBBER));
            out.push(bx(-0.025, 0.025, 0.05, 0.27, f - 0.12, f - 0.07, OWN));
            out.push(bar([-0.07, 0.42, b + 0.33], [0.07, 0.42, b + 0.33], 0.27, RUBBER));
            out.push(bar([-0.075, 0.42, b + 0.33], [0.075, 0.42, b + 0.33], 0.19, GREY));
            out.push(bx(-x, x, 0.0, 0.05, b + 0.12, b + 0.2, RUBBER));
            out.push(bx(-0.03, 0.03, 0.05, 0.3, b + 0.14, b + 0.19, OWN));
            out.extend([-1.0, 1.0].map(|s| (Form::Bar([s * 0.13, 0.16, b + 0.78], [s * 0.13, 0.36, b + 0.68], 0.05, 0.05), RUBBER)));
            out.push(soft(-0.15, 0.15, 0.34, 0.39, 0.05, 0.3, 0.06, RUBBER));
            out.push(bar([-0.23, 0.5, b + 0.66], [0.23, 0.5, b + 0.66], 0.014, RUBBER));
            out.push(bar([0.0, 0.62, b + 0.36], [0.0, h - 0.08, b + 0.45], 0.014, OWN));
            out.push(bx(-0.1, 0.1, h - 0.14, h, b + 0.44, b + 0.47, BLACK_GLASS));
        }
        "rack" => {
            for (i, z) in [(-1.0, b + 0.06), (1.0, b + 0.06), (-1.0, f - 0.06), (1.0, f - 0.06)] {
                out.push(bx(i * (x * 0.62) - 0.035, i * (x * 0.62) + 0.035, 0.0, h, z - 0.035, z + 0.035, OWN));
            }
            for y in [0.0, h - 0.07] {
                out.extend(frame([-x * 0.62 - 0.035, x * 0.62 + 0.035, b + 0.025, f - 0.025], [-x * 0.62 + 0.035, x * 0.62 - 0.035, b + 0.095, f - 0.095], y, y + 0.07, OWN));
            }
            let y = h * 0.6;
            out.extend([-1.0, 1.0].map(|s| bx(s * x * 0.62 - 0.03, s * x * 0.62 + 0.03, y - 0.06, y - 0.03, f - 0.03, f + 0.09, METAL)));
            out.push(bar([-x, y, f + 0.05], [x, y, f + 0.05], 0.014, METAL));
            for s in [-1.0, 1.0] {
                out.extend([0.0, 0.05, 0.1].iter().enumerate().map(|(i, g)| weight(s * (x * 0.8 + g) - 0.0175, y, f + 0.05, 0.225 - 0.04 * i as f64)));
                out.extend((0..3).map(|i| weight(s * (x * 0.7) - 0.0175 + s * 0.045 * i as f64, 0.35, b + 0.06, 0.225 - 0.03 * i as f64)));
            }
            // A bench inside it.
            out.push(soft(-0.14, 0.14, 0.4, 0.47, b + 0.2, f + 0.12, 0.05, RUBBER));
            out.extend([b + 0.3, f - 0.05].map(|z| bx(-0.05, 0.05, 0.0, 0.4, z - 0.03, z + 0.03, OWN)));
        }
        "elliptical" => {
            out.extend([b + 0.1, f - 0.1].map(|z| bx(-x, x, 0.0, 0.05, z - 0.04, z + 0.04, RUBBER)));
            out.push(bx(-0.04, 0.04, 0.05, 0.12, b + 0.08, f - 0.08, OWN));
            out.push(bar([-0.08, 0.42, b + 0.4], [0.08, 0.42, b + 0.4], 0.32, OWN));
            out.push((Form::Bar([0.0, 0.4, b + 0.45], [0.0, h - 0.2, b + 0.75], 0.045, 0.035), OWN));
            for s in [-1.0, 1.0] {
                let g = s * 0.12;
                out.push(bar([s * 0.17, 0.3 + g, b + 0.4], [s * 0.17, 0.26 - g * 0.4, f - 0.35], 0.022, METAL));
                out.push(soft(s * 0.17 - 0.08, s * 0.17 + 0.08, 0.3, 0.34, f - 0.72, f - 0.34, 0.04, RUBBER));
                out.extend(run(&[[s * 0.2, 0.75, b + 0.62], [s * 0.24, h * 0.72, b + 0.72 + g], [s * 0.24, h * 0.93, b + 0.86 + g]], 0.018, METAL));
            }
            out.push(bx(-0.17, 0.17, h - 0.28, h, b + 0.72, b + 0.76, BLACK_GLASS));
        }
        "spinbike" => {
            out.extend([b + 0.1, f - 0.1].map(|z| bx(-x, x, 0.0, 0.05, z - 0.035, z + 0.035, RUBBER)));
            out.push(bar([-0.02, 0.32, f - 0.35], [0.02, 0.32, f - 0.35], 0.24, METAL));
            out.extend(run(&[[0.0, 0.05, b + 0.1], [0.0, 0.42, 0.0], [0.0, 0.62, f - 0.32]], 0.035, OWN));
            // The fork that holds the wheel and stands on the front foot.
            out.extend([-0.05, 0.05].iter().flat_map(|g| vec![bar([*g, 0.62, f - 0.32], [*g, 0.32, f - 0.35], 0.018, OWN), bar([*g, 0.32, f - 0.35], [*g, 0.03, f - 0.1], 0.018, OWN)]).collect::<Vec<_>>());
            out.push(bar([0.0, 0.42, 0.0], [0.0, h * 0.8, b + 0.28], 0.025, OWN));
            out.push((Form::Plan(vec![(-0.09, b + 0.17), (0.09, b + 0.17), (0.025, b + 0.45), (-0.025, b + 0.45)], h * 0.8, h * 0.85), RUBBER));
            out.push(bar([0.0, 0.62, f - 0.32], [0.0, h * 0.88, f - 0.28], 0.025, OWN));
            out.extend([-1.0, 1.0].map(|s| bar([s * 0.2, h * 0.9, f - 0.28], [s * 0.18, h * 0.96, f - 0.08], 0.014, RUBBER)));
            out.push(bar([-0.2, h * 0.9, f - 0.28], [0.2, h * 0.9, f - 0.28], 0.014, RUBBER));
            out.push(bx(-0.14, 0.14, h * 0.9, h, f - 0.24, f - 0.21, BLACK_GLASS));
            out.push(bar([-0.13, 0.34, 0.02], [0.13, 0.34, 0.02], 0.012, METAL));
            out.extend([(-0.13, 0.17), (0.13, -0.17)].map(|(p, y)| bx(p - 0.05, p + 0.05, 0.34 - y * 0.9, 0.36 - y * 0.9, -0.03, 0.07, RUBBER)));
        }
        "yoga" => {
            // Mats side by side, with a block on each and a ball.
            let n = ((w / 0.85) as usize).max(1);
            let mats = [OWN, Look::Paint(0x8aa5a0, 0.0), Look::Paint(0xb79a8d, 0.0)];
            for i in 0..n {
                let c = -x + w * (i as f64 + 0.5) / n as f64;
                out.push(soft(c - 0.31, c + 0.31, 0.0, 0.008, b, f.min(b + 1.85), 0.02, mats[i % 3]));
                out.push(bx(c + 0.06, c + 0.28, 0.008, 0.1, b + 0.1, b + 0.25, THROW));
            }
            let q = (h * 0.5).min(0.33);
            out.push(ball(-x + 0.4, q, b + 0.45, q, q, q, Look::Paint(0x9aa7b4, 0.0)));
        }
        "wallmirror" => {
            let n = ((w / 1.0).round() as usize).max(1);
            for i in 0..n {
                let (p, q) = (-x + w * i as f64 / n as f64 + 0.002, -x + w * (i + 1) as f64 / n as f64 - 0.002);
                out.push(bx(p, q, 0.0, h, b, b + d * 0.6, MIRROR));
            }
            out.extend([0.0, h - 0.015].map(|y| bx(-x, x, y, y + 0.015, b, f, OWN)));
            if k.has("barre") {
                out.push(bar([-x + 0.05, h * 0.5, f + 0.16], [x - 0.05, h * 0.5, f + 0.16], 0.02, WOOD));
                out.extend((0..=n).map(|i| -x + 0.1 + (w - 0.2) * i as f64 / n as f64).map(|p| bar([p, h * 0.5, b], [p, h * 0.5, f + 0.16], 0.01, METAL)));
            }
        }
        "massage" => {
            out.push(soft(-x, x, h - 0.1, h, b + 0.25, f, 0.08, OWN));
            out.extend(ring(0.0, b + 0.13, (0.15, 0.13), (0.075, 0.065), h - 0.08, h, OWN));
            out.push(bx(-x + 0.05, x - 0.05, h - 0.14, h - 0.1, b + 0.3, f - 0.05, WOOD));
            out.extend([(-1.0, b + 0.4), (1.0, b + 0.4), (-1.0, f - 0.15), (1.0, f - 0.15)].map(|(i, z)| bx(i * (x - 0.06) - 0.03, i * (x - 0.06) + 0.03, 0.0, h - 0.14, z - 0.03, z + 0.03, WOOD)));
            out.push(bx(-x + 0.06, x - 0.06, 0.18, 0.2, b + 0.4, f - 0.15, WOOD));
            out.extend(folded(0.0, 0.0, 0.2, w * 0.55, 0.32, 3, TOWEL));
            out.push(soft(-x - 0.005, x + 0.005, h, h + 0.012, f - d * 0.42, f - 0.05, 0.02, LINEN));
            out.push(bar([-0.22, h + 0.06, f - d * 0.42], [0.22, h + 0.06, f - d * 0.42], 0.06, TOWEL));
        }
        "sauna" => {
            // A cabin of boards with a glass front, two benches and a stove.
            let t = 0.05;
            out.push(bx(-x, x, 0.0, 0.08, b, f, OWN));
            out.push(bx(-x, x, h - 0.08, h, b, f, OWN));
            out.push(bx(-x, x, 0.08, h - 0.08, b, b + t, OWN));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - t), 0.08, h - 0.08, b + t, f, OWN)));
            out.extend((1..((h / 0.12) as usize)).flat_map(|i| [-1.0, 1.0].map(|s| bx(s * x, s * (x + 0.003), i as f64 * 0.12, i as f64 * 0.12 + 0.006, b, f, INK))).collect::<Vec<_>>());
            for (y, deep) in [(0.45, 0.95), (0.9, 0.5)] {
                let z1 = b + t + (d * 0.55 * deep).min(deep);
                let n = (((z1 - b - t) / 0.1) as usize).max(2);
                out.extend((0..n).map(|i| b + t + (z1 - b - t) * i as f64 / n as f64).map(|z| bx(-x + t, x - t, y, y + 0.03, z, z + 0.08, WOOD)));
                out.push(bx(-x + t, x - t, y - 0.12, y - 0.04, z1 - 0.05, z1 - 0.02, WOOD));
            }
            out.push(bx(-x + t, -x * 0.12, 0.08, h - 0.08, f - 0.02, f - 0.01, GLASS));
            out.push(bx(-x * 0.1, x * 0.55, 0.09, h - 0.1, f - 0.02, f - 0.01, GLASS));
            out.push(bx(x * 0.57, x - t, 0.08, h - 0.08, f - 0.05, f, OWN));
            out.push(bar([-x * 0.03, h * 0.42, f + 0.03], [-x * 0.03, h * 0.58, f + 0.03], 0.014, WOOD));
            out.push(bx(x * 0.55, x * 0.86, 0.1, 0.62, f - 0.5, f - 0.14, INK));
            out.extend((0..9).map(|i| ball(x * (0.6 + 0.1 * (i % 3) as f64), 0.65, f - 0.44 + 0.11 * (i / 3) as f64, 0.055, 0.05, 0.055, GREY)));
            out.push(bx(-x + t, x - t, 0.4, 0.41, b + t, b + t + 0.02, LIGHT));
        }
        // ---- lobby ----
        "desk" => {
            // A block of stone with a lit groove and a wooden counter, open behind.
            let front = f - 0.02;
            let low = h * 0.68;
            out.push(soft(-x, x, 0.08, h - 0.05, f - 0.22, front, 0.02, OWN));
            out.push(bx(-x + 0.04, x - 0.04, 0.0, 0.08, f - 0.24, front - 0.05, INK));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - 0.06), 0.0, h - 0.05, b + 0.1, f - 0.2, OWN)));
            out.push(bx(-x - 0.02, x + 0.02, h - 0.05, h, f - 0.34, f, WOOD));
            out.push(bx(-x + 0.06, x - 0.06, low - 0.035, low, b + 0.1, f - 0.22, WOOD));
            out.push(bx(-x + 0.02, x - 0.02, h * 0.34, h * 0.355, front, front + 0.006, LIGHT));
            out.extend((1..((w / 0.6) as usize)).map(|i| -x + 0.6 * i as f64).map(|p| bx(p, p + 0.006, 0.08, h - 0.05, front, front + 0.002, GREY)));
            out.extend([-0.45, 0.45].iter().flat_map(|g| vec![bx(g * x - 0.27, g * x + 0.27, low + 0.1, low + 0.42, f - 0.5, f - 0.48, BLACK_GLASS), cyl(g * x, f - 0.52, low, low + 0.2, 0.02, 0.02, METAL), cyl(g * x, f - 0.52, low, low + 0.01, 0.1, 0.1, METAL)]).collect::<Vec<_>>());
            out.extend(turned(x * 0.84, f - 0.16, &[(h, 0.05), (h + 0.1, 0.075), (h + 0.2, 0.035), (h + 0.24, 0.045)], WHITE));
        }
        "luggage" => {
            out.push(soft(-x, x, 0.18, 0.24, b, f, 0.05, LEATHER));
            out.push(soft(-x - 0.01, x + 0.01, 0.15, 0.18, b - 0.01, f + 0.01, 0.05, OWN));
            out.extend(castors(x - 0.1, f - 0.08, 0.08));
            // Two hoops that meet over it, and a rail for coats.
            for s in [-1.0, 1.0] {
                let mut line = vec![[s * (x - 0.05), 0.24, b + 0.05], [s * (x - 0.05), h * 0.72, b + 0.05]];
                line.extend((1..=8).map(|i| TAU / 2.0 * i as f64 / 8.0).map(|t| [s * (x - 0.05), h * 0.72 + (h * 0.28 - 0.03) * t.sin(), -(f - 0.05) * t.cos()]));
                line.push([s * (x - 0.05), 0.24, f - 0.05]);
                out.extend(run(&line, 0.018, OWN));
            }
            out.push(bar([-x + 0.05, h - 0.03, 0.0], [x - 0.05, h - 0.03, 0.0], 0.018, OWN));
            out.push(ball(0.0, h, 0.0, 0.035, 0.035, 0.035, OWN));
            for (c, ww, hh, look) in [(-x * 0.4, 0.42, 0.62, Look::Paint(0x39424e, 0.0)), (x * 0.42, 0.36, 0.48, LEATHER)] {
                out.push(soft(c - ww / 2.0, c + ww / 2.0, 0.24, 0.24 + hh, -0.14, 0.14, 0.04, look));
                out.push(bar([c - 0.08, 0.27 + hh, 0.0], [c + 0.08, 0.27 + hh, 0.0], 0.012, INK));
            }
        }
        "mailboxes" => {
            let (nx, ny) = (((w / 0.32).round() as usize).max(2), ((h - 0.1) / 0.14).round().max(2.0) as usize);
            out.push(bx(-x, x, 0.0, h, b, f - 0.02, OWN));
            for i in 0..nx {
                for j in 0..ny {
                    let (p, q) = (-x + 0.03 + (w - 0.06) * i as f64 / nx as f64 + 0.004, -x + 0.03 + (w - 0.06) * (i + 1) as f64 / nx as f64 - 0.004);
                    let (y0, y1) = (0.06 + (h - 0.09) * j as f64 / ny as f64 + 0.004, 0.06 + (h - 0.09) * (j + 1) as f64 / ny as f64 - 0.004);
                    out.push(bx(p, q, y0, y1, f - 0.02, f, OWN));
                    out.push(bx(p + 0.04, q - 0.04, y1 - 0.035, y1 - 0.023, f, f + 0.002, INK));
                    out.push(bar([q - 0.03, y0 + 0.03, f], [q - 0.03, y0 + 0.03, f + 0.006], 0.009, METAL));
                }
            }
        }
        "waterwall" => {
            // Water runs down a dark slab into a basin of pebbles.
            out.extend(frame([-x, x, b, f], [-x + 0.05, x - 0.05, b + 0.05, f - 0.05], 0.0, 0.3, OWN));
            out.push(bx(-x + 0.05, x - 0.05, 0.0, 0.2, b + 0.05, f - 0.05, OWN));
            out.push(bx(-x + 0.05, x - 0.05, 0.2, 0.24, b + 0.05, f - 0.05, Look::Paint(0x7fb4c6, 0.0)));
            out.push(bx(-x + 0.1, x - 0.1, 0.24, h, b + 0.06, b + 0.14, INK));
            let n = ((w - 0.2) / 0.05) as usize;
            out.extend((0..n).map(|i| -x + 0.11 + 0.05 * i as f64).map(|p| bx(p, p + 0.03, 0.24, h - 0.03, b + 0.14, b + 0.146, Look::Paint(0xbfe0ea, 35.0))));
            out.push(bx(-x + 0.08, x - 0.08, h - 0.05, h, b + 0.04, b + 0.19, OWN));
            out.push(bx(-x + 0.12, x - 0.12, h - 0.056, h - 0.05, b + 0.15, b + 0.17, LIGHT));
            out.extend((0..((w / 0.09) as usize)).map(|i| ball(-x + 0.1 + 0.09 * i as f64, 0.245, f - 0.13 - 0.05 * (i % 3) as f64, 0.045, 0.03, 0.04, [GREY, STONE, INK][i % 3])));
        }
        // ---- cinema ----
        "recliners" => {
            let n = k.n("seats", 3).max(1);
            let arm = 0.16;
            let each = (w - arm) / n as f64;
            out.push(bx(-x, x, 0.0, 0.06, b + 0.15, f - 0.3, INK));
            for i in 0..=n {
                let p = -x + each * i as f64;
                out.push(soft(p, p + arm, 0.06, h * 0.56, b + 0.15, f - 0.22, 0.05, OWN));
                out.extend(ring(p + arm / 2.0, f - 0.36, (0.05, 0.05), (0.038, 0.038), h * 0.56, h * 0.56 + 0.012, METAL));
                out.push(bx(p + 0.02, p + arm - 0.02, 0.09, 0.1, f - 0.22, f - 0.215, LIGHT));
            }
            for i in 0..n {
                let (p, q) = (-x + each * i as f64 + arm + 0.004, -x + each * (i + 1) as f64 - 0.004);
                out.push(soft(p, q, 0.12, h * 0.42, b + 0.35, f - 0.24, 0.05, OWN));
                // The back leans, in slices; the head rest is fuller. The foot rest is out.
                for j in 0..6 {
                    let g = j as f64 / 6.0;
                    let z = b + 0.3 - 0.26 * g;
                    out.push(soft(p, q, h * (0.36 + 0.62 * g), h * (0.36 + 0.62 * (g + 0.17)), z, z + 0.2 + if j == 5 { 0.05 } else { 0.0 }, 0.05, OWN));
                }
                out.push(soft(p + 0.02, q - 0.02, h * 0.3, h * 0.38, f - 0.22, f, 0.05, OWN));
            }
        }
        "projector" => {
            out.push(cyl(0.0, 0.0, h - 0.015, h, 0.07, 0.07, OWN));
            out.push(cyl(0.0, 0.0, h * 0.42, h - 0.015, 0.018, 0.018, OWN));
            out.push(soft(-x, x, 0.0, h * 0.4, b, f - 0.03, 0.05, OWN));
            out.push(bar([-x * 0.35, h * 0.2, f - 0.04], [-x * 0.35, h * 0.2, f], (h * 0.15).min(0.06), INK));
            out.push(bar([-x * 0.35, h * 0.2, f], [-x * 0.35, h * 0.2, f + 0.004], (h * 0.11).min(0.045), Look::Paint(0x8ab6d8, 0.0)));
            out.extend((0..5).map(|i| h * (0.1 + 0.05 * i as f64)).map(|y| bx(x * 0.1, x * 0.8, y, y + 0.006, f - 0.03, f - 0.026, INK)));
        }
        "screen" => {
            out.extend(upright([-x, x, 0.0, h], 0.08, b, f, INK));
            out.push(bx(-x + 0.08, x - 0.08, 0.08, h - 0.08, b, b + d * 0.4, WHITE));
            out.push(bx(-x + 0.04, x - 0.04, 0.0, h, b - 0.004, b, LIGHT));
        }
        "acoustic" => {
            // Padded panels of two tones in a pattern.
            let (nx, ny) = (((w / 0.6).round() as usize).max(2), ((h / 0.6).round() as usize).max(2));
            for i in 0..nx {
                for j in 0..ny {
                    let (p, q) = (-x + w * i as f64 / nx as f64 + 0.006, -x + w * (i + 1) as f64 / nx as f64 - 0.006);
                    let (y0, y1) = (h * j as f64 / ny as f64 + 0.006, h * (j + 1) as f64 / ny as f64 - 0.006);
                    let look = if (i * 2 + j) % 3 == 0 { THROW } else { OWN };
                    out.push(bx(p, q, y0, y1, b, b + d * 0.5, look));
                    out.push(bx(p + 0.03, q - 0.03, y0 + 0.03, y1 - 0.03, b + d * 0.5, f - 0.012 * ((i + j) % 2) as f64, look));
                }
            }
            out.push(bx(-x, x, 0.0, h, b - 0.002, b, INK));
        }
        "stars" => {
            out.push(bx(-x, x, 0.0, h, b, f, Look::Paint(0x161b2b, 0.0)));
            out.extend(frame([-x, x, b, f], [-x + 0.05, x - 0.05, b + 0.05, f - 0.05], -0.02, 0.0, OWN));
            let n = ((w * d * 26.0) as usize).clamp(30, 260);
            for i in 0..n {
                let (p, q) = ((i as f64 * 0.7548777).fract(), (i as f64 * 0.5698403).fract());
                let s = 0.004 + 0.004 * ((i * 7) % 5) as f64 / 4.0;
                out.push(cyl(-x + 0.08 + (w - 0.16) * p, b + 0.08 + (d - 0.16) * q, -0.004, 0.0, s, s, LIGHT));
            }
        }
        "popcorn" => {
            let y = h * 0.52;
            out.push(bx(-x * 0.86, x * 0.86, h * 0.2, y, b, f, OWN));
            out.push(bx(-x * 0.9, x * 0.9, y, y + 0.03, b, f, METAL));
            out.extend(upright([-x * 0.8, x * 0.8, y + 0.03, h * 0.88], 0.02, f - 0.05, f - 0.03, METAL));
            out.extend([bx(-x * 0.78, x * 0.78, y + 0.05, h * 0.86, f - 0.042, f - 0.038, GLASS), bx(-x * 0.78, x * 0.78, y + 0.05, h * 0.86, b + 0.03, b + 0.034, GLASS)]);
            out.extend([-1.0, 1.0].map(|s| bx(s * x * 0.78, s * (x * 0.78 - 0.004), y + 0.05, h * 0.86, b + 0.03, f - 0.04, GLASS)));
            out.push(bx(-x * 0.86, x * 0.86, h * 0.88, h, b, f, OWN));
            out.push(cyl(0.0, 0.0, h * 0.72, h * 0.84, 0.1, 0.11, STEEL));
            out.extend((0..30).map(|i| (x * 0.68 * (2.0 * (i as f64 * 0.7548777).fract() - 1.0), (d * 0.36) * (2.0 * (i as f64 * 0.5698403).fract() - 1.0), i)).map(|(p, q, i)| ball(p, y + 0.055 + 0.018 * (i % 3) as f64, q, 0.032, 0.026, 0.032, Look::Paint(0xf3e4b4, 0.0))));
            out.extend([-1.0, 1.0].map(|s| bar([s * x * 0.9, h * 0.17, b + d * 0.3], [s * x, h * 0.17, b + d * 0.3], h * 0.17, METAL)));
            out.push(bx(-0.03, 0.03, 0.0, h * 0.2, f - 0.08, f - 0.03, METAL));
        }
        // ---- showpieces ----
        "piano" => {
            // A grand: the keys are at the front, the body curves away behind them.
            let own = if k.has("black") { INK } else { OWN };
            let rim = h * 0.62;
            let body: Vec<(f64, f64)> = {
                let mut o = vec![(-x, f - 0.18), (-x, b + 0.35)];
                o.extend((0..=6).map(|i| TAU / 4.0 * i as f64 / 6.0).map(|t| (-x + 0.45 - 0.45 * t.cos(), b + 0.35 - 0.35 * t.sin())));
                o.extend([(-x + 0.75, b + 0.02), (-x + 0.98, b + 0.2), (-x + 1.08, b + d * 0.32), (-x + 1.2, b + d * 0.48), (x - 0.08, b + d * 0.6), (x, b + d * 0.7), (x, f - 0.18)]);
                let s = w / 1.5;
                o.into_iter().map(|(p, q)| if p > -x + 0.5 && p < x - 0.1 { (-x + (p + x) * s, q) } else { (p, q) }).map(|(p, q)| (p.min(x), q)).collect()
            };
            out.push((Form::Plan(body.clone(), rim - 0.3, rim), own));
            out.push(bx(-x, x, rim - 0.3, rim - 0.12, f - 0.18, f, own));
            out.push(bx(-x + 0.08, x - 0.08, rim - 0.12, rim - 0.1, f - 0.17, f - 0.02, WHITE));
            let n = 26;
            out.extend((0..n).filter(|i| ![2, 6].contains(&(i % 7))).map(|i| -x + 0.08 + (w - 0.16) * (i as f64 + 1.0) / n as f64).map(|p| bx(p - 0.008, p + 0.008, rim - 0.1, rim - 0.088, f - 0.17, f - 0.08, INK)));
            // The lid is up on its prop, along the straight side.
            let up = (h - rim) * 0.95;
            out.push((Form::Side(vec![(-x, rim), (-x + 0.02, rim), (x * 0.55, rim + up), (x * 0.55 - 0.02, rim + up + 0.02)], b + 0.3, f - 0.45), own));
            out.push(bar([x * 0.42, rim, f - 0.6], [x * 0.36, rim + up * 0.86, f - 0.6], 0.01, own));
            out.push(bx(-x + 0.3, x - 0.3, rim, rim + 0.22, f - 0.3, f - 0.285, own));
            out.extend([(-x + 0.14, f - 0.2), (x - 0.14, f - 0.2), (-x + 0.42, b + 0.32)].iter().flat_map(|(p, q)| turned(*p, *q, &[(0.0, 0.035), (0.06, 0.04), (rim - 0.32, 0.075), (rim - 0.3, 0.075)], own)).collect::<Vec<_>>());
            out.push(bx(-0.12, 0.12, 0.08, 0.13, f - 0.42, f - 0.3, own));
            out.extend([-0.07, 0.0, 0.07].map(|p| bx(p - 0.015, p + 0.015, 0.06, 0.07, f - 0.3, f - 0.2, METAL)));
            out.extend([-0.09, 0.09].map(|p| cyl(p, f - 0.36, 0.13, rim - 0.3, 0.012, 0.012, own)));
            out.push(soft(-0.38, 0.38, 0.42, 0.5, f + 0.12, f + 0.46, 0.03, LEATHER));
            out.extend([(-0.32, 0.17), (0.32, 0.17), (-0.32, 0.41), (0.32, 0.41)].map(|(p, q)| bx(p - 0.025, p + 0.025, 0.0, 0.42, f + q - 0.025, f + q + 0.025, own)));
        }
        "billiard" => {
            let y = h;
            out.push(bx(-x + 0.13, x - 0.13, y - 0.05, y - 0.03, b + 0.13, f - 0.13, FELT));
            out.extend(frame([-x, x, b, f], [-x + 0.13, x - 0.13, b + 0.13, f - 0.13], y - 0.07, y, OWN));
            out.extend(frame([-x + 0.13, x - 0.13, b + 0.13, f - 0.13], [-x + 0.18, x - 0.18, b + 0.18, f - 0.18], y - 0.035, y - 0.004, FELT));
            out.push(bx(-x + 0.08, x - 0.08, y - 0.24, y - 0.07, b + 0.08, f - 0.08, OWN));
            out.extend([-1.0, 0.0, 1.0].iter().flat_map(|i| [-1.0, 1.0].map(|j| cyl(i * (x - 0.13), j * (f - 0.13), y - 0.002, y + 0.002, 0.06, 0.06, INK))).collect::<Vec<_>>());
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().flat_map(|(i, j)| turned(i * x * 0.72, j * f * 0.62, &[(0.0, 0.07), (0.05, 0.08), (0.3 * y, 0.05), (y - 0.24, 0.09)], OWN)).collect::<Vec<_>>());
            let looks = [Look::Paint(0xe3b52e, 0.0), Look::Paint(0x2c4f9e, 0.0), RED, Look::Paint(0x5b2f7a, 0.0), Look::Paint(0xd9702a, 0.0), Look::Paint(0x1f6b45, 0.0), LEATHER, INK];
            let mut n = 0;
            for i in 0..5 {
                for j in 0..=i {
                    out.push(ball(x * 0.38 + i as f64 * 0.05, y - 0.002, (j as f64 - i as f64 / 2.0) * 0.058, 0.0286, 0.0286, 0.0286, looks[n % 8]));
                    n += 1;
                }
            }
            out.push(ball(-x * 0.4, y - 0.002, 0.0, 0.0286, 0.0286, 0.0286, WHITE));
            out.push((Form::Bar([-x * 0.95, y + 0.03, f * 0.5], [-x * 0.95 + 1.4_f64.min(w * 0.6), y + 0.01, f * 0.12], 0.014, 0.006), WOOD));
        }
        "tabletennis" => {
            let y = h - 0.15;
            out.push(bx(-x, x, y - 0.03, y, b, f, Look::Paint(0x2f5f8f, 0.0)));
            out.extend([bx(-x, x, y, y + 0.001, -0.002, 0.002, WHITE)]);
            out.extend(frame([-x, x, b, f], [-x + 0.02, x - 0.02, b + 0.02, f - 0.02], y, y + 0.001, WHITE));
            out.push(bx(-0.004, 0.004, y + 0.01, h, b - 0.12, f + 0.12, Look::Paint(0xf0f0ee, 30.0)));
            out.push(bx(-0.006, 0.006, h - 0.015, h, b - 0.12, f + 0.12, WHITE));
            for s in [-1.0, 1.0] {
                out.extend([-0.75, 0.75].map(|g| bx(s * x * 0.6 - 0.025, s * x * 0.6 + 0.025, 0.06, y - 0.03, g * f - 0.025, g * f + 0.025, OWN)));
                out.push(bx(s * x * 0.6 - 0.025, s * x * 0.6 + 0.025, 0.05, 0.1, -f * 0.75, f * 0.75, OWN));
                out.push(bx(s * x * 0.18 - 0.02, s * x * 0.18 + 0.02, 0.05, y - 0.03, -f * 0.6, -f * 0.6 + 0.05, OWN));
                out.push(bx(s * x * 0.18 - 0.02, s * x * 0.18 + 0.02, 0.05, y - 0.03, f * 0.6 - 0.05, f * 0.6, OWN));
            }
        }
        "foosball" => {
            let y = h;
            out.extend(frame([-x, x, b, f], [-x + 0.04, x - 0.04, b + 0.04, f - 0.04], y - 0.28, y, OWN));
            out.push(bx(-x + 0.04, x - 0.04, y - 0.26, y - 0.13, b + 0.04, f - 0.04, FELT));
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| bx(i * x, i * (x - 0.1), 0.0, y - 0.28, j * f, j * (f - 0.1), OWN)));
            for i in 0..8 {
                let p = -x + w * (i as f64 + 0.5) / 8.0;
                out.push(bar([p, y - 0.05, b - 0.16], [p, y - 0.05, f + 0.16], 0.008, METAL));
                let s = if i % 2 == 0 { -1.0 } else { 1.0 };
                out.push(bar([p, y - 0.05, s * (f + 0.16)], [p, y - 0.05, s * (f + 0.27)], 0.016, INK));
                let n = [1, 2, 3, 5, 5, 3, 2, 1][i];
                out.extend((0..n).map(|j| b + 0.04 + (d - 0.08) * (j as f64 + 0.5) / n as f64).flat_map(|z| { let look = if s < 0.0 { RED } else { Look::Paint(0x2c4f9e, 0.0) }; vec![bx(p - 0.014, p + 0.014, y - 0.12, y - 0.03, z - 0.018, z + 0.018, look), ball(p, y - 0.012, z, 0.016, 0.018, 0.016, look)] }).collect::<Vec<_>>());
            }
        }
        "winewall" => {
            // Bottles on pegs behind glass doors, lit from the sides.
            out.push(bx(-x, x, 0.0, 0.1, b, f, INK));
            out.push(bx(-x, x, h - 0.06, h, b, f, OWN));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - 0.05), 0.1, h - 0.06, b, f, OWN)));
            out.push(bx(-x + 0.05, x - 0.05, 0.1, h - 0.06, b, b + 0.03, Look::Paint(0x3c3731, 0.0)));
            out.extend([-1.0, 1.0].map(|s| bx(s * (x - 0.05), s * (x - 0.06), 0.12, h - 0.08, b + 0.05, b + 0.07, LIGHT)));
            let (nx, ny) = ((((w - 0.2) / 0.36) as usize).max(1), (((h - 0.3) / 0.105) as usize).max(3));
            let glass = [Look::Paint(0x24352b, 0.0), Look::Paint(0x3a1f24, 0.0), Look::Paint(0x24352b, 0.0), Look::Paint(0x7d8850, 0.0)];
            for i in 0..nx {
                let c = -x + 0.1 + (w - 0.2) * (i as f64 + 0.5) / nx as f64;
                for j in 0..ny {
                    let y = 0.18 + (h - 0.32) * j as f64 / ny as f64;
                    out.push(bar([c - 0.15, y, b + 0.11], [c + 0.05, y, b + 0.11], 0.038, glass[(i + j * 3) % 4]));
                    out.push(bar([c + 0.05, y, b + 0.11], [c + 0.15, y, b + 0.11], 0.014, glass[(i + j * 3) % 4]));
                }
                out.extend([-0.11, 0.02].map(|g| bx(c + g - 0.004, c + g + 0.004, 0.12, h - 0.08, b + 0.03, b + 0.07, METAL)));
            }
            let doors = ((w / 0.9).round() as usize).max(1);
            for i in 0..doors {
                let (p, q) = (-x + 0.05 + (w - 0.1) * i as f64 / doors as f64 + 0.003, -x + 0.05 + (w - 0.1) * (i + 1) as f64 / doors as f64 - 0.003);
                out.push(bx(p, q, 0.11, h - 0.07, f - 0.014, f - 0.004, GLASS));
                out.push(bar([q - 0.05, h * 0.38, f + 0.03], [q - 0.05, h * 0.58, f + 0.03], 0.01, METAL));
            }
        }
        "bar" => {
            // A back wall of lit shelves with bottles, and a counter in front of it.
            let top = 1.08_f64.min(h * 0.5);
            out.push(bx(-x, x, 0.0, h, b, b + 0.03, OWN));
            out.push(bx(-x, x, 0.0, 0.88, b + 0.03, b + 0.4, OWN));
            out.push(bx(-x, x, 0.88, 0.92, b + 0.03, b + 0.43, STONE));
            let looks = [Look::Paint(0xb5702c, 0.0), Look::Paint(0x24352b, 0.0), Look::Paint(0xdfe8ea, 0.0), Look::Paint(0x7a2f28, 0.0), Look::Paint(0x3d5f7a, 0.0)];
            for j in 0..3 {
                let y = 1.3 + (h - 1.45) * j as f64 / 3.0;
                if y > h - 0.2 { continue; }
                out.push(bx(-x + 0.08, x - 0.08, y, y + 0.03, b + 0.03, b + 0.25, WOOD));
                out.push(bx(-x + 0.08, x - 0.08, y - 0.006, y, b + 0.04, b + 0.06, LIGHT));
                let n = ((w - 0.3) / 0.13) as usize;
                for i in 0..n {
                    let c = -x + 0.15 + (w - 0.3) * (i as f64 + 0.5) / n as f64;
                    out.extend(bottle(c, b + 0.14, y + 0.03, 0.2 + 0.03 * ((i * 3 + j) % 4) as f64, 0.033 + 0.004 * ((i + j) % 3) as f64, looks[(i * 2 + j) % 5]));
                }
            }
            let z0 = f - 0.55;
            out.push(bx(-x, x, 0.06, top - 0.04, z0 + 0.1, f - 0.14, OWN));
            out.push(bx(-x + 0.05, x - 0.05, 0.0, 0.06, z0 + 0.14, f - 0.18, INK));
            out.push(soft(-x - 0.02, x + 0.02, top - 0.04, top, z0, f, 0.03, STONE));
            let n = ((w / 0.07) as usize).max(6);
            out.extend((0..n).map(|i| -x + w * (i as f64 + 0.5) / n as f64).map(|p| cyl(p, f - 0.14, 0.06, top - 0.04, 0.02, 0.02, OWN)));
            out.push(bar([-x + 0.05, 0.18, f - 0.02], [x - 0.05, 0.18, f - 0.02], 0.02, METAL));
            out.extend((0..4).map(|i| -x * 0.6 + x * 0.4 * i as f64).flat_map(|c| turned(c, z0 + 0.2, &[(top, 0.03), (top + 0.004, 0.004), (top + 0.08, 0.004), (top + 0.14, 0.045)], GLASS)).collect::<Vec<_>>());
        }
        "aquarium" => {
            let low = h * 0.45;
            out.push(bx(-x, x, 0.0, low, b, f, OWN));
            out.push(bx(-x - 0.01, x + 0.01, h - 0.06, h, b - 0.01, f + 0.01, OWN));
            out.push(bx(-x + 0.01, x - 0.01, low, low + 0.05, b + 0.01, f - 0.01, Look::Paint(0xd9c9a3, 0.0)));
            out.push(bx(-x, x, low + 0.05, h - 0.06, b, f, Look::Paint(0x66b7d6, 72.0)));
            out.push(bx(-x + 0.05, x - 0.05, h - 0.07, h - 0.06, -0.03, 0.03, LIGHT));
            let y = low + 0.05;
            let water = h - 0.12 - y;
            for i in 0..((w / 0.16) as usize).max(3) {
                let c = -x + 0.1 + (w - 0.2) * (i as f64 * 0.618).fract();
                let z = d * 0.3 * (2.0 * (i as f64 * 0.7548).fract() - 1.0);
                match i % 3 {
                    0 => out.extend((0..4).map(|j| (Form::Bar([c, y, z], [c + 0.05 * (j as f64 - 1.5), y + water * (0.4 + 0.12 * j as f64), z + 0.02], 0.009, 0.002), LEAF))),
                    1 => out.push(ball(c, y + 0.03, z, 0.07, 0.07, 0.06, GREY)),
                    _ => out.extend((0..5).map(|j| (Form::Bar([c, y, z], [c + 0.06 * (j as f64 * 1.3).cos(), y + 0.13, z + 0.05 * (j as f64 * 1.3).sin()], 0.012, 0.008), Look::Paint(0xd8776a, 0.0)))),
                }
                let (p, q) = (-x + 0.12 + (w - 0.24) * (i as f64 * 0.7548 + 0.3).fract(), y + water * (0.35 + 0.5 * (i as f64 * 0.5698).fract()));
                let fish = [Look::Paint(0xf08a24, 0.0), Look::Paint(0xf2d33c, 0.0), Look::Paint(0x2e6fd0, 0.0)][i % 3];
                out.push(ball(p, q, -z, 0.035, 0.018, 0.008, fish));
                out.push((Form::Side(vec![(p - 0.03, q), (p - 0.06, q + 0.018), (p - 0.06, q - 0.018)], -z - 0.003, -z + 0.003), fish));
            }
            let n = ((w / 0.6).round() as usize).max(2);
            out.extend((0..n).map(|i| (-x + w * i as f64 / n as f64 + 0.004, -x + w * (i + 1) as f64 / n as f64 - 0.004)).map(|(p, q)| bx(p, q, 0.06, low - 0.02, f, f + 0.016, OWN)));
        }
        "crystal" => {
            // A cascade of glass drops in a spiral under a mirror plate.
            out.push(cyl(0.0, 0.0, h - 0.04, h, r, r, OWN));
            out.push(cyl(0.0, 0.0, h - 0.044, h - 0.04, r * 0.94, r * 0.94, MIRROR));
            let n = 90;
            for i in 0..n {
                let g = i as f64 / n as f64;
                let (a, q) = (TAU * 3.2 * g, r * (0.92 - 0.55 * g));
                let y = h - 0.1 - (h - 0.18) * g;
                let (p, z) = (q * a.cos(), q * a.sin());
                out.push(cyl(p, z, y, h - 0.04, 0.0015, 0.0015, METAL));
                out.push(ball(p, y - 0.02, z, 0.026, 0.045, 0.026, if i % 5 == 0 { LIGHT } else { CRYSTAL }));
            }
        }
        "stonetub" => {
            const N: usize = 7;
            let g = |i: usize| 0.72 + 0.28 * (TAU / 4.0 * i as f64 / N as f64).sin();
            let y = |i: usize| h * i as f64 / N as f64;
            out.push(oval(0.0, 0.0, x * 0.73, f * 0.73, 0.0, h * 0.2, OWN));
            for i in 0..N {
                let e = g(i + 1);
                out.extend(ring(0.0, 0.0, (x * e, f * e), (x * g(i) - 0.045, f * g(i) - 0.045), y(i), y(i + 1), OWN));
            }
            out.push(oval(0.0, 0.0, x - 0.05, f - 0.05, h * 0.74, h * 0.76, Look::Paint(0xbfdfe8, 0.0)));
            // A tap that stands on the floor beside it.
            let z = b - 0.09;
            out.extend(run(&[[0.0, 0.0, z], [0.0, h + 0.32, z], [0.0, h + 0.36, z + 0.05], [0.0, h + 0.36, z + 0.24], [0.0, h + 0.3, z + 0.27]], 0.017, METAL));
            out.push(cyl(0.0, z, 0.0, 0.015, 0.06, 0.06, METAL));
            out.push(bar([-0.08, h + 0.1, z], [0.08, h + 0.1, z], 0.014, METAL));
        }
        "eggchair" => {
            // An open egg of rope hung from an arched stand.
            out.push(cyl(0.0, 0.0, 0.0, 0.03, r * 0.86, r * 0.86, OWN));
            let mut line = vec![[0.0, 0.03, b + 0.06]];
            line.extend((0..=8).map(|i| TAU / 4.0 * i as f64 / 8.0).map(|t| [0.0, h * 0.62 + h * 0.36 * t.sin(), b + 0.06 + (f - 0.06) * (1.0 - t.cos())]));
            out.extend(run(&line, 0.026, OWN));
            let (cy, q) = (h * 0.5, r * 0.72);
            out.push(cyl(0.0, 0.0, cy + h * 0.28, h * 0.97, 0.008, 0.008, METAL));
            let tall = h * 0.3;
            for i in 0..15 {
                let a = TAU * (0.5 + 0.53 * i as f64 / 14.0 - 0.015);
                let at = |v: f64| [q * v.cos() * a.cos(), cy + tall * v.sin(), q * v.cos() * a.sin() + 0.02];
                out.extend((0..8).map(|j| (-1.35 + 2.75 * j as f64 / 8.0, -1.35 + 2.75 * (j + 1) as f64 / 8.0)).map(|(u, v)| bar(at(u), at(v), 0.007, OWN)));
            }
            out.push(cyl(0.0, 0.03, cy - tall * 0.86, cy - tall * 0.5, q * 0.6, q * 0.82, LINEN));
            out.extend(pillow(0.0, cy - tall * 0.02, -q * 0.42, q * 0.5, tall * 0.42, 0.07, THROW));
        }
        _ => {}
    }
    out
}
