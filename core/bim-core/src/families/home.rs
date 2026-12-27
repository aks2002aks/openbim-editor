//! Finer pieces for homes: bathrooms, living and dining rooms, and bedrooms. Our own designs, not taken from any
//! maker or from Autodesk's library. Each is drawn from the floor up with its back at -z; what hangs on a wall or
//! from a ceiling is lifted to its height ("at") by `parts`.

use super::*;

pub(super) const TOWEL: Look = Look::Paint(0xe8e2d6, 0.0);
pub(super) const STONE: Look = Look::Paint(0xdcd8d0, 0.0);
pub(super) const MIRROR: Look = Look::Paint(0xc4d2d8, 0.0);
pub(super) const INK: Look = Look::Paint(0x24272b, 0.0);
pub(super) const LINEN: Look = Look::Paint(0xf4f1ea, 0.0);
pub(super) const THROW: Look = Look::Paint(0xa98f74, 0.0);
pub(super) const FLAME: Look = Look::Paint(0xf0913a, 0.0);
pub(super) const GREY: Look = Look::Paint(0x8b8f94, 0.0);

/// A block with rounded corners as seen from above: upholstery, stone, folded cloth.
pub(super) fn soft(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, r: f64, look: Look) -> (Form, Look) {
    let r = r.min((x1 - x0) / 2.001).min((z1 - z0) / 2.001);
    let corner = |x: f64, z: f64, from: f64| (0..=4).map(move |i| from + TAU / 4.0 * i as f64 / 4.0).map(move |t| (x + r * t.cos(), z + r * t.sin()));
    let outline = corner(x1 - r, z1 - r, 0.0).chain(corner(x0 + r, z1 - r, TAU / 4.0)).chain(corner(x0 + r, z0 + r, TAU / 2.0)).chain(corner(x1 - r, z0 + r, TAU * 0.75)).collect();
    (Form::Plan(outline, y0, y1), look)
}
/// Towels or blankets folded and laid on each other.
pub(super) fn folded(x: f64, z: f64, y: f64, w: f64, d: f64, n: usize, look: Look) -> Parts {
    (0..n).map(|i| soft(x - w / 2.0, x + w / 2.0, y + i as f64 * 0.05, y + i as f64 * 0.05 + 0.044, z - d / 2.0, z + d / 2.0, 0.03, look)).collect()
}
pub(super) fn bottle(x: f64, z: f64, y: f64, h: f64, r: f64, look: Look) -> Parts {
    vec![cyl(x, z, y, y + h * 0.72, r, r, look), cyl(x, z, y + h * 0.72, y + h, r * 0.4, r * 0.35, INK)]
}
/// A disc standing upright and facing front.
pub(super) fn disc(x: f64, y: f64, z0: f64, z1: f64, r: f64, look: Look) -> (Form, Look) {
    (Form::Bar([x, y, z0], [x, y, z1], r, r), look)
}
/// Part of a ring as seen from above, from one angle to another (0 to the right, a quarter to the front).
pub(super) fn sector(x: f64, z: f64, inner: f64, outer: f64, from: f64, to: f64, y0: f64, y1: f64, look: Look) -> (Form, Look) {
    const N: usize = 14;
    let at = |i: usize, r: f64| {
        let t = from + (to - from) * i as f64 / N as f64;
        (x + r * t.cos(), z + r * t.sin())
    };
    (Form::Plan((0..=N).map(|i| at(i, outer)).chain((0..=N).rev().map(|i| at(i, inner))).collect(), y0, y1), look)
}
/// A round thing turned on a lathe: heights and radii from the bottom up.
pub(super) fn turned(x: f64, z: f64, profile: &[(f64, f64)], look: Look) -> Parts {
    profile.windows(2).filter(|p| p[1].0 > p[0].0).map(|p| cyl(x, z, p[0].0, p[1].0, p[0].1, p[1].1, look)).collect()
}
/// A bent bar through points.
pub(super) fn run(points: &[[f64; 3]], r: f64, look: Look) -> Parts {
    points.windows(2).map(|p| bar(p[0], p[1], r, look)).collect()
}
/// A pillow or cushion standing on its edge, facing front: full in the middle, with pulled-in sides and pointed corners.
pub(super) fn pillow(x: f64, y: f64, z: f64, half: f64, tall: f64, thick: f64, look: Look) -> Parts {
    [(1.0, 0.28), (0.9, 0.62), (0.74, 0.86), (0.52, 1.0)]
        .into_iter()
        .map(|(g, t)| {
            let (a, c) = (half * g, tall * g);
            let edge = [(1.0, 1.0), (0.45, 0.94), (-0.45, 0.94), (-1.0, 1.0), (-0.94, 0.45), (-0.94, -0.45), (-1.0, -1.0), (-0.45, -0.94), (0.45, -0.94), (1.0, -1.0), (0.94, -0.45), (0.94, 0.45)];
            (Form::Side(edge.iter().map(|(p, q)| (x + a * p, y + c * q)).collect(), z - thick * t, z + thick * t), look)
        })
        .collect()
}
pub(super) fn plate(x: f64, z: f64, y: f64, r: f64) -> Parts {
    vec![cyl(x, z, y, y + 0.006, r * 0.6, r * 0.7, WHITE), cyl(x, z, y + 0.006, y + 0.016, r * 0.7, r, WHITE)]
}

pub(super) fn home(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        // ---- bathroom ----
        "towelrail" => {
            out.extend([-1.0, 1.0].map(|s| cyl(s * (x - 0.02), b + 0.06, 0.0, h, 0.014, 0.014, OWN)));
            out.extend([0.08, 0.92].iter().flat_map(|g| [-1.0, 1.0].map(|s| bar([s * (x - 0.02), h * g, b], [s * (x - 0.02), h * g, b + 0.06], 0.009, OWN))));
            let n = ((h / 0.11) as usize).max(3);
            out.extend((0..n).map(|i| h * (i as f64 + 0.5) / n as f64).map(|y| bar([-x + 0.02, y, b + 0.06], [x - 0.02, y, b + 0.06], 0.009, OWN)));
            // Two towels over the rails, each hanging in front and behind.
            for (cx, wide, top, long) in [(-x * 0.42, w * 0.36, h * 0.93, h * 0.42), (x * 0.4, w * 0.42, h * 0.62, h * 0.36)] {
                out.push(soft(cx - wide / 2.0, cx + wide / 2.0, top - long, top, b + 0.072, b + 0.092, 0.008, TOWEL));
                out.push(bx(cx - wide / 2.0, cx + wide / 2.0, top, top + 0.012, b + 0.03, b + 0.092, TOWEL));
                out.push(bx(cx - wide / 2.0, cx + wide / 2.0, top - long + 0.05, top - long + 0.075, b + 0.092, b + 0.095, OWN));
            }
        }
        "towelshelf" => {
            out.extend([-1.0, 1.0].map(|s| bx(s * x - s * 0.012, s * x, 0.0, h * 0.5, b, f, OWN)));
            out.extend((0..5).map(|i| b + 0.03 + (d - 0.06) * i as f64 / 4.0).map(|z| bar([-x, h * 0.3, z], [x, h * 0.3, z], 0.007, OWN)));
            out.push(bar([-x, 0.02, f - 0.03], [x, 0.02, f - 0.03], 0.008, OWN));
            let n = (((h * 0.7 - 0.01) / 0.05) as usize).clamp(1, 6);
            out.extend(folded(-w * 0.23, 0.0, h * 0.3 + 0.008, w * 0.4, d * 0.8, n, TOWEL));
            out.extend(folded(w * 0.23, 0.0, h * 0.3 + 0.008, w * 0.4, d * 0.8, n.max(2) - 1, LINEN));
        }
        "rainshower" => {
            let (z, top) = (b + 0.05, h - 0.03);
            out.push(cyl(0.0, z, h * 0.42, top, 0.012, 0.012, OWN));
            out.extend([0.45, 0.93].map(|g| bar([0.0, h * g, b], [0.0, h * g, z], 0.012, OWN)));
            out.push(bar([0.0, top, z], [0.0, top, f - w / 2.0], 0.012, OWN));
            out.push(cyl(0.0, f - w / 2.0, top - 0.05, top, 0.02, 0.012, OWN));
            out.push(cyl(0.0, f - w / 2.0, top - 0.062, top - 0.05, x, x, OWN));
            out.push(cyl(0.0, f - w / 2.0, top - 0.066, top - 0.062, x * 0.9, x * 0.9, GREY));
            // The mixer, a small shelf, and the hand shower on its slider with a hanging hose.
            out.push(bar([-0.14, h * 0.42, z], [0.14, h * 0.42, z], 0.022, OWN));
            out.extend([-1.0, 1.0].map(|s| bar([s * 0.14, h * 0.42, z], [s * 0.175, h * 0.42, z], 0.027, OWN)));
            out.push(bx(-0.13, 0.13, h * 0.42 + 0.024, h * 0.42 + 0.03, b + 0.01, b + 0.12, GLASS));
            out.push(bx(-0.018, 0.018, h * 0.68, h * 0.7, z - 0.015, z + 0.05, OWN));
            out.push(bar([0.0, h * 0.64, z + 0.045], [0.0, h * 0.73, z + 0.075], 0.011, OWN));
            out.push(bar([0.0, h * 0.725, z + 0.07], [0.0, h * 0.715, z + 0.095], 0.05, OWN));
            out.extend(run(&[[0.0, h * 0.64, z + 0.045], [0.05, h * 0.5, z + 0.06], [0.09, h * 0.34, z + 0.05], [0.05, h * 0.31, z + 0.03], [0.02, h * 0.41, z]], 0.007, METAL));
        }
        "showerscreen" => {
            out.push(bx(-x, x, 0.012, h, -0.005, 0.005, GLASS));
            out.push(bx(-x, x, 0.0, 0.012, -0.012, 0.012, OWN));
            out.push(bx(-x, -x + 0.015, 0.0, h, -0.014, 0.014, OWN));
            out.push(bar([x - 0.05, h - 0.02, 0.0], [x - 0.05, h - 0.02, b.min(-0.03)], 0.009, OWN));
            out.push(cyl(x - 0.05, 0.0, h - 0.045, h + 0.005, 0.016, 0.016, OWN));
        }
        "wcwall" => {
            let (top, half) = (0.41_f64.min(h * 0.5), x * 0.96);
            for i in 0..4 {
                let g = |i: usize| 0.62 + 0.38 * i as f64 / 4.0;
                let y = |i: usize| top * 0.3 + (top * 0.62) * i as f64 / 4.0;
                out.push(oval(0.0, f - d * 0.42 * g(i + 1), half * g(i + 1), d * 0.42 * g(i + 1), y(i), y(i + 1), OWN));
            }
            out.push(bx(-half * 0.86, half * 0.86, top * 0.45, top * 0.92, b, f - d * 0.42, OWN));
            out.push(oval(0.0, f - d * 0.42, half, d * 0.42, top * 0.92, top * 0.96, WHITE));
            out.push(oval(0.0, f - d * 0.42, half * 0.99, d * 0.415, top * 0.96, top, WHITE));
            out.push(bx(-half * 0.8, half * 0.8, top * 0.92, top, b + 0.04, f - d * 0.5, WHITE));
            out.push(bx(-0.125, 0.125, h - 0.16, h, b, b + 0.012, METAL));
            out.extend([(-0.06, 0.045), (0.065, 0.03)].map(|(cx, r)| disc(cx, h - 0.08, b + 0.012, b + 0.018, r, STEEL)));
        }
        "healthfaucet" => {
            out.push(disc(0.0, h * 0.86, b, b + 0.012, 0.028, OWN));
            out.push(bar([0.0, h * 0.86, b], [0.0, h * 0.86, b + 0.045], 0.012, OWN));
            out.push(bar([0.0, h * 0.72, b + 0.05], [0.0, h * 0.94, b + 0.05], 0.011, OWN));
            out.push(bar([0.0, h * 0.94, b + 0.05], [0.0, h, b + 0.085], 0.017, OWN));
            out.extend(run(&[[0.0, h * 0.72, b + 0.05], [x * 0.5, h * 0.25, b + 0.055], [x * 0.25, h * 0.04, b + 0.05], [-x * 0.35, h * 0.12, b + 0.035], [-x * 0.5, h * 0.4, b + 0.02]], 0.006, METAL));
            out.push(disc(-x * 0.5, h * 0.42, b, b + 0.03, 0.018, OWN));
        }
        "mixer" => {
            let r = x.min(0.024);
            out.push(cyl(0.0, b + 0.03, 0.0, 0.008, r * 1.25, r * 1.25, OWN));
            out.push(cyl(0.0, b + 0.03, 0.008, h * 0.88, r, r, OWN));
            out.push(bar([0.0, h * 0.8, b + 0.03], [0.0, h * 0.74, f], r * 0.55, OWN));
            out.push(cyl(0.0, b + 0.03, h * 0.88, h * 0.93, r * 1.05, r * 1.05, OWN));
            out.push(bar([0.0, h * 0.93, b + 0.03], [0.0, h, b + 0.1], r * 0.35, OWN));
        }
        "vessel" => {
            const N: usize = 5;
            let g = |i: usize| 0.55 + 0.45 * (TAU / 4.0 * i as f64 / N as f64).sin();
            let y = |i: usize| h * i as f64 / N as f64;
            out.push(oval(0.0, 0.0, x * g(0) + 0.004, f * g(0) + 0.004, 0.0, h * 0.12, OWN));
            for i in 0..N {
                let e = g(i + 1);
                out.extend(ring(0.0, 0.0, (x * e, f * e), (x * g(i) - 0.012, f * g(i) - 0.012), y(i), y(i + 1), OWN));
            }
            out.push(cyl(0.0, 0.0, h * 0.12, h * 0.12 + 0.004, 0.022, 0.022, METAL));
        }
        "vanity" => {
            let (n, low, top) = (k.n("bowls", 2).max(1), 0.28_f64.min(h * 0.4), h - 0.03);
            out.push(bx(-x + 0.01, x - 0.01, low, top - 0.13, b, f - 0.03, OWN));
            // Its sides and back go on up to the top, round the bowls.
            out.extend([-1.0, 1.0].map(|s| bx(s * (x - 0.01), s * (x - 0.03), top - 0.13, top, b, f - 0.03, OWN)));
            out.push(bx(-x + 0.03, x - 0.03, top - 0.13, top, b, b + 0.015, OWN));
            let cols = n * 2;
            for c in 0..cols {
                let (p, q) = (-x + 0.01 + (w - 0.02) * c as f64 / cols as f64 + 0.002, -x + 0.01 + (w - 0.02) * (c + 1) as f64 / cols as f64 - 0.002);
                for (r0, r1) in [(0.0, 0.485), (0.515, 1.0)] {
                    let (y0, y1) = (low + (top - low) * r0, low + (top - low) * r1);
                    out.push(bx(p, q, y0, y1, f - 0.03, f - 0.012, OWN));
                }
                out.push(bx(p + 0.02, q - 0.02, low + (top - low) * 0.49, low + (top - low) * 0.51, f - 0.03, f - 0.02, INK));
            }
            for i in 0..n {
                let (p, q) = (-x + w * i as f64 / n as f64, -x + w * (i + 1) as f64 / n as f64);
                let (c, bw, bd) = ((p + q) / 2.0, ((q - p) * 0.64).min(0.55), d * 0.56);
                out.extend(top_with_hole([p, q, b, f], c, 0.03, bw, bd, true, top, h, STONE));
                out.extend(bowl(c, 0.03, bw, bd, h - 0.002, 0.12, true, WHITE));
                out.extend(tap(c, b + 0.05, h, d * 0.3));
            }
            // A shelf below, with towels.
            out.push(bx(-x + 0.03, x - 0.03, low * 0.35, low * 0.35 + 0.02, b, f - 0.06, OWN));
            out.extend([-1.0, 1.0].map(|s| bx(s * (x - 0.05), s * (x - 0.03), low * 0.35, low, b, f - 0.06, OWN)));
            out.extend(folded(-x * 0.5, 0.0, low * 0.35 + 0.02, 0.3_f64.min(w * 0.3), d * 0.55, 2, TOWEL));
        }
        "roundmirror" => {
            let r = x.min(h / 2.0);
            out.push(disc(0.0, h / 2.0, b, b + d * 0.45, r * 0.94, LIGHT));
            out.push(disc(0.0, h / 2.0, b + d * 0.45, b + d * 0.8, r, OWN));
            out.push(disc(0.0, h / 2.0, b + d * 0.8, b + d * 0.8 + 0.003, r - 0.012, MIRROR));
        }
        "mirror" => {
            out.push(bx(-x + 0.02, x - 0.02, 0.02, h - 0.02, b, b + d * 0.45, LIGHT));
            out.push(bx(-x, x, 0.0, h, b + d * 0.45, b + d * 0.8, OWN));
            out.push(bx(-x + 0.01, x - 0.01, 0.01, h - 0.01, b + d * 0.8, b + d * 0.8 + 0.003, MIRROR));
        }
        "niche" => {
            out.extend(upright([-x, x, 0.0, h], 0.015, b, f, OWN));
            out.push(bx(-x + 0.015, x - 0.015, 0.015, h - 0.015, b, b + 0.008, STONE));
            out.push(bx(-x + 0.015, x - 0.015, h - 0.022, h - 0.015, b + 0.008, b + 0.03, LIGHT));
            let n = ((w / 0.11) as usize).clamp(2, 8);
            for i in 0..n {
                let look = [WHITE, Look::Paint(0x6f7f6a, 0.0), Look::Paint(0xb48a5a, 0.0), TOWEL][i % 4];
                out.extend(bottle(-x + w * (i as f64 + 0.6) / (n as f64 + 0.2), 0.0, 0.015, (h - 0.05) * [0.8, 0.62, 0.72, 0.5][i % 4], (d * 0.26).min(0.032), look));
            }
        }
        "hook" => {
            out.push(bx(-x, x, h * 0.35, h * 0.75, b, b + 0.008, OWN));
            for s in [-0.6, 0.6] {
                out.extend(run(&[[s * x, h * 0.6, b + 0.008], [s * x, h * 0.35, f - 0.015], [s * x, h * 0.7, f - 0.008]], 0.006, OWN));
                out.push(ball(s * x, h * 0.74, f - 0.008, 0.009, 0.009, 0.009, OWN));
            }
        }
        "paper" => {
            out.push(bx(-x, x, h * 0.88, h, b, f, OWN));
            out.push(bar([-x + 0.012, h * 0.88, 0.0], [-x + 0.012, h * 0.5, 0.0], 0.006, OWN));
            out.push(bar([-x + 0.012, h * 0.5, 0.0], [x, h * 0.5, 0.0], 0.006, OWN));
            out.push(bar([-x + 0.03, h * 0.45, 0.0], [x - 0.012, h * 0.45, 0.0], (h * 0.42).min(f), WHITE));
        }
        "soap" => {
            out.extend(turned(0.0, 0.0, &[(0.0, x * 0.85), (h * 0.62, x * 0.85), (h * 0.7, x * 0.35)], OWN));
            out.push(cyl(0.0, 0.0, h * 0.7, h * 0.95, 0.007, 0.007, METAL));
            out.push(bar([0.0, h * 0.95, -0.01], [0.0, h * 0.93, f], 0.006, METAL));
        }
        "bathtray" => {
            let n = ((d / 0.045) as usize).max(3);
            out.extend((0..n).map(|i| b + d * (i as f64 + 0.5) / n as f64).map(|z| bx(-x, x, 0.0, 0.016, z - 0.016, z + 0.016, OWN)));
            out.extend([-0.8, 0.8].map(|s| bx(s * x - 0.015, s * x + 0.015, -0.014, 0.0, b, f, OWN)));
            out.extend(turned(-x * 0.55, 0.0, &[(0.016, 0.03), (0.02, 0.004), (0.09, 0.004), (0.1, 0.028), (0.16, 0.034)], GLASS));
            out.push(cyl(-x * 0.2, 0.02, 0.016, 0.086, 0.035, 0.035, LINEN));
            out.push(cyl(-x * 0.2, 0.02, 0.086, 0.1, 0.004, 0.001, FLAME));
            out.push(soft(x * 0.1, x * 0.5, 0.016, 0.04, b + 0.03, f - 0.03, 0.004, Look::Paint(0x47586b, 0.0)));
            out.extend(folded(x * 0.72, 0.0, 0.016, w * 0.14, d * 0.7, 1, TOWEL));
        }
        "basket" => {
            let r = x.min(f);
            let n = ((h * 0.86 / 0.05) as usize).max(4);
            for i in 0..n {
                let (y, q) = (h * 0.86 * i as f64 / n as f64, 0.84 + 0.14 * i as f64 / n as f64);
                let swell = if i % 2 == 0 { 0.0 } else { 0.006 };
                out.push(cyl(0.0, 0.0, y, h * 0.86 * (i + 1) as f64 / n as f64, r * q + swell, r * q + swell, OWN));
            }
            out.push(cyl(0.0, 0.0, h * 0.86, h * 0.9, r, r, OWN));
            out.push(ball(0.0, h * 0.9, 0.0, r * 0.95, h * 0.08, r * 0.95, LINEN));
            out.extend([-1.0, 1.0].map(|s| bar([s * (r - 0.004), h * 0.7, -0.06], [s * (r - 0.004), h * 0.7, 0.06], 0.012, THROW)));
        }
        "steam" => {
            out.push(soft(-x, x, 0.0, h, b, f, 0.02, OWN));
            out.push(bx(-x * 0.6, x * 0.6, h * 0.66, h * 0.84, f, f + 0.004, BLACK_GLASS));
            out.extend((0..5).map(|i| h * (0.14 + 0.07 * i as f64)).map(|y| bx(-x * 0.7, x * 0.7, y, y + 0.008, f, f + 0.003, INK)));
            out.push(cyl(x * 0.6, 0.0, h, h + 0.12, 0.014, 0.014, Look::Paint(0xb87333, 0.0)));
            out.push(cyl(-x * 0.6, 0.0, -0.1, 0.0, 0.011, 0.011, METAL));
        }
        // ---- living and dining ----
        "curvedsofa" => {
            // Part of a circle whose ends come forward: the chord is the width, the sagitta what the depth allows.
            let deep = (d * 0.66).min(0.95);
            let rise = (d - deep).max(0.05);
            let outer = (x * x + rise * rise) / (2.0 * rise);
            let (cz, half) = (b + outer, (x / outer).min(0.999).asin());
            let mid = TAU * 0.75;
            let (seat, back) = (h * 0.54, deep * 0.27);
            out.push(sector(0.0, cz, outer - deep + 0.06, outer - 0.04, mid - half * 0.97, mid + half * 0.97, 0.0, 0.05, INK));
            out.push(sector(0.0, cz, outer - deep, outer, mid - half, mid + half, 0.05, seat - 0.16, OWN));
            out.push(sector(0.0, cz, outer - back, outer, mid - half, mid + half, seat - 0.16, h, OWN));
            let n = ((w / 0.95).round() as usize).max(2);
            for i in 0..n {
                let (p, q) = (mid - half + 2.0 * half * i as f64 / n as f64 + 0.004 / outer, mid - half + 2.0 * half * (i + 1) as f64 / n as f64 - 0.004 / outer);
                out.push(sector(0.0, cz, outer - deep - 0.01, outer - back, p, q, seat - 0.16, seat, OWN));
            }
            for (t, look) in [(-0.62, THROW), (0.0, LINEN), (0.6, THROW)] {
                let a = mid + half * t;
                let r = outer - back - 0.12;
                out.extend(pillow(r * a.cos(), seat + 0.2, cz + r * a.sin(), 0.22, 0.2, 0.08, look));
            }
        }
        "lsofa" => {
            let (deep, back, arm, seat) = ((d * 0.55).min(1.0), 0.24, 0.22_f64.min(w * 0.1), h * 0.54);
            let side = (w * 0.36).min(1.1);
            // The long part along the back, and the chaise coming forward on the right.
            out.push(bx(-x + 0.05, x - 0.05, 0.0, 0.06, b + 0.05, b + deep - 0.05, INK));
            out.push(bx(x - side + 0.05, x - 0.05, 0.0, 0.06, b + deep - 0.05, f - 0.05, INK));
            out.push(soft(-x, x - side, 0.06, seat - 0.17, b, b + deep, 0.04, OWN));
            out.push(soft(x - side, x, 0.06, seat - 0.17, b, f, 0.04, OWN));
            out.push(soft(-x, x, seat - 0.17, h * 0.86, b, b + back * 0.8, 0.05, OWN));
            out.push(soft(-x, -x + arm, seat - 0.17, seat + 0.14, b + back * 0.8, b + deep, 0.05, OWN));
            out.push(soft(x - arm, x, seat - 0.17, seat + 0.14, b + back * 0.8, b + deep, 0.05, OWN));
            let run_ = (x - side) - (-x + arm);
            let n = ((run_ / 0.9).round() as usize).max(1);
            for i in 0..n {
                let (p, q) = (-x + arm + run_ * i as f64 / n as f64 + 0.004, -x + arm + run_ * (i + 1) as f64 / n as f64 - 0.004);
                out.push(soft(p, q, seat - 0.17, seat, b + back * 0.8, b + deep, 0.03, OWN));
                out.push(soft(p + 0.01, q - 0.01, seat, h, b + back * 0.75, b + back + 0.12, 0.05, OWN));
            }
            out.push(soft(x - side + 0.004, x - arm - 0.004, seat - 0.17, seat, b + back * 0.8, f, 0.05, OWN));
            out.push(soft(x - side + 0.02, x - arm - 0.01, seat, h, b + back * 0.75, b + back + 0.12, 0.05, OWN));
            out.extend(pillow(-x + arm + 0.24, seat + 0.21, b + back + 0.2, 0.23, 0.21, 0.08, THROW));
            out.extend(pillow(-x + arm + 0.5, seat + 0.17, b + back + 0.3, 0.19, 0.17, 0.07, LINEN));
            out.extend(pillow(x - side + 0.27, seat + 0.2, b + back + 0.2, 0.22, 0.2, 0.08, LINEN));
            out.push(soft(x - side * 0.78, x - side * 0.36, seat, seat + 0.014, f - 0.55_f64.min(d * 0.3), f + 0.006, 0.01, THROW));
        }
        "chaise" => {
            // It lies along its depth, with the head at the back.
            let seat = h * 0.5;
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| cyl(i * (x - 0.09), j * (f - 0.12), 0.0, seat - 0.2, 0.014, 0.02, METAL)));
            out.push(soft(-x, x, seat - 0.2, seat - 0.08, b, f, 0.12, OWN));
            out.push(soft(-x + 0.01, x - 0.01, seat - 0.08, seat, b + 0.06, f - 0.01, 0.12, OWN));
            for i in 0..5 {
                // The back rises in a slope of cushions.
                let (z, y) = (b + 0.05 + d * 0.055 * i as f64, h - (h - seat) * i as f64 / 5.0);
                out.push(soft(-x + 0.02, x - 0.02, seat, y, z, z + d * 0.055 + 0.002, 0.02, OWN));
            }
            out.push(bar([-x * 0.72, h * 0.86, b + d * 0.17], [x * 0.72, h * 0.86, b + d * 0.17], 0.085, LINEN));
        }
        "ottoman" => {
            let r = if k.has("round") { x } else { 0.1 };
            out.push(soft(-x + 0.05, x - 0.05, 0.0, 0.05, b + 0.05, f - 0.05, r, INK));
            out.push(soft(-x, x, 0.05, h * 0.68, b, f, r, OWN));
            out.push(soft(-x + 0.012, x - 0.012, h * 0.68, h * 0.7, b + 0.012, f - 0.012, r, THROW));
            out.push(soft(-x, x, h * 0.7, h, b, f, r, OWN));
        }
        "cushions" => {
            for (i, look) in [OWN, LINEN, THROW, OWN].into_iter().enumerate() {
                let c = -x + w * (i as f64 + 0.5) / 4.0;
                let r = (w / 8.0 * 1.15).min(h / 2.0);
                out.extend(pillow(c, r, b + 0.1 + (i % 2) as f64 * 0.09, r, r, 0.08_f64.min(d * 0.25), look));
            }
            out.push(soft(x * 0.1, x * 0.8, 0.0, 0.016, 0.0, f, 0.01, THROW));
        }
        "nesting" => {
            let table = |cx: f64, cz: f64, r: f64, top: f64, look: Look| -> Parts {
                let mut t = vec![cyl(cx, cz, top - 0.028, top, r, r, look)];
                t.extend(ring(cx, cz, (r * 0.86, r * 0.86), (r * 0.86 - 0.012, r * 0.86 - 0.012), 0.0, 0.012, METAL));
                t.extend((0..4).map(|i| TAU * (i as f64 + 0.5) / 4.0).map(|a| cyl(cx + r * 0.853 * a.cos(), cz + r * 0.853 * a.sin(), 0.0, top - 0.028, 0.007, 0.007, METAL)));
                t
            };
            let r = (w * 0.33).min(d * 0.48);
            out.extend(table(-x + r, b + r, r, h, OWN));
            out.extend(table(x - r * 0.74, f - r * 0.74, r * 0.74, h * 0.74, OWN));
            out.extend(folded(-x + r * 0.8, b + r, h, 0.26_f64.min(r), 0.19_f64.min(r), 1, Look::Paint(0x47586b, 0.0)));
            out.extend(turned(-x + r * 1.4, b + r * 1.15, &[(h, 0.035), (h + 0.06, 0.06), (h + 0.13, 0.03), (h + 0.16, 0.036)], STONE));
        }
        "console" => {
            out.push(bx(-x, x, h - 0.035, h, b, f, OWN));
            for s in [-1.0, 1.0] {
                let (p, q) = (s * (x - 0.1), s * (x - 0.07));
                out.extend(frame([p.min(q), p.max(q), b + 0.02, f - 0.02], [p.min(q), p.max(q), b + 0.05, f - 0.05], 0.0, h - 0.035, METAL));
                out.push(bx(p, q, 0.0, 0.03, b + 0.02, f - 0.02, METAL));
            }
            out.push(bx(-x + 0.1, x - 0.1, h * 0.2, h * 0.2 + 0.02, b + 0.03, f - 0.03, OWN));
            out.extend(folded(-x * 0.35, 0.0, h * 0.2 + 0.02, w * 0.2, d * 0.6, 2, THROW));
        }
        "marbletable" => {
            let r = (f * 0.98).min(0.6);
            out.push(soft(-x, x, h - 0.035, h, b, f, r, OWN));
            out.push(soft(-x + 0.03, x - 0.03, h - 0.06, h - 0.035, b + 0.03, f - 0.03, r, INK));
            // Two fluted drums carry it.
            let q = (d * 0.24).min(w * 0.13);
            for s in [-1.0, 1.0] {
                let c = s * w * 0.27;
                out.push(cyl(c, 0.0, 0.0, 0.03, q * 1.12, q * 1.12, METAL));
                out.push(cyl(c, 0.0, 0.03, h - 0.06, q * 0.93, q * 0.93, OWN));
                out.extend((0..16).map(|i| TAU * i as f64 / 16.0).map(|a| cyl(c + q * 0.92 * a.cos(), q * 0.92 * a.sin(), 0.03, h - 0.06, q * 0.13, q * 0.13, OWN)));
            }
        }
        "diningchair" => {
            let seat = 0.47_f64.min(h * 0.6);
            for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                out.push((Form::Bar([i * (x - 0.05), 0.0, j * (f - 0.05)], [i * (x - 0.1), seat - 0.1, j * (f - 0.12)], 0.009, 0.014), WOOD));
            }
            out.push(soft(-x + 0.02, x - 0.02, seat - 0.1, seat, b + 0.06, f, 0.12, OWN));
            // A shell that comes round from the back to the arms.
            let r = x;
            let c = b + r;
            out.push(sector(0.0, c, r - 0.055, r, TAU * 0.5, TAU, seat - 0.06, h * 0.86, OWN));
            out.push(sector(0.0, c, r - 0.05, r - 0.005, TAU * 0.56, TAU * 0.94, h * 0.86, h, OWN));
        }
        "setting" => {
            out.extend(plate(0.0, 0.0, 0.0, (x * 0.62).min(f * 0.8)));
            out.extend(plate(0.0, 0.0, 0.016, (x * 0.44).min(f * 0.56)));
            out.push(soft(-0.03, 0.03, 0.032, 0.044, -0.07, 0.07, 0.01, THROW));
            for (c, long) in [(-x * 0.78, 0.18), (-x * 0.9, 0.17), (x * 0.74, 0.2), (x * 0.84, 0.18)] {
                out.push(bx(c - 0.006, c + 0.006, 0.0, 0.004, -long / 2.0, long / 2.0, OWN));
            }
            out.extend(turned(x * 0.7, b + 0.05, &[(0.0, 0.034), (0.004, 0.004), (h * 0.45, 0.004), (h * 0.62, 0.036), (h, 0.03)], GLASS));
        }
        "fireplace" => {
            let (open, low, high) = (x * 0.62, h * 0.16, h * 0.62);
            out.push(bx(-x, -open, 0.0, h - 0.06, b, f - 0.04, OWN));
            out.push(bx(open, x, 0.0, h - 0.06, b, f - 0.04, OWN));
            out.push(bx(-open, open, 0.0, low, b, f - 0.04, OWN));
            out.push(bx(-open, open, high, h - 0.06, b, f - 0.04, OWN));
            out.push(bx(-x - 0.03, x + 0.03, h - 0.06, h, b, f, OWN));
            out.push(bx(-open, open, low, high, b, b + 0.02, INK));
            out.extend(upright([-open, open, low, high], 0.02, f - 0.05, f - 0.03, METAL));
            out.push(bx(-open + 0.02, open - 0.02, low + 0.005, high - 0.005, f - 0.046, f - 0.042, GLASS));
            out.push(bx(-open * 0.85, open * 0.85, low, low + 0.03, b + 0.06, f - 0.09, GREY));
            let n = ((open * 2.0 / 0.11) as usize).max(4);
            for i in 0..n {
                let c = -open * 0.78 + open * 1.56 * i as f64 / (n - 1) as f64;
                out.push(cyl(c, 0.0, low + 0.03, low + 0.03 + (high - low) * [0.42, 0.62, 0.5, 0.7][i % 4], 0.03, 0.002, FLAME));
            }
        }
        "tvwall" => {
            // Upright slats either side of a stone panel with the screen, and a low cabinet that floats under it.
            let stone = x * 0.6;
            out.push(bx(-stone, stone, 0.0, h, b, b + 0.03, STONE));
            out.extend([-1.0, 1.0].map(|s| bx(s * stone, s * x, 0.0, h, b, b + 0.012, INK)));
            let n = (((x - stone) / 0.05) as usize).max(3);
            for i in 0..n {
                let c = stone + (x - stone) * (i as f64 + 0.5) / n as f64;
                out.extend([-1.0, 1.0].map(|s| bx(s * c - 0.014, s * c + 0.014, 0.0, h, b + 0.012, b + 0.05, OWN)));
            }
            out.extend([-1.0, 1.0].map(|s| bx(s * stone - 0.006, s * stone + 0.006, 0.0, h, b + 0.03, b + 0.045, LIGHT)));
            let tall = (stone * 1.76 * 9.0 / 16.0).min(h * 0.42);
            let wide = tall * 16.0 / 18.0;
            out.push(bx(-wide, wide, h * 0.4, h * 0.4 + tall, b + 0.045, b + 0.075, BLACK_GLASS));
            out.push(bx(-stone * 0.98, stone * 0.98, h * 0.12, h * 0.22, b + 0.03, f.max(b + 0.2), OWN));
            out.push(bx(-stone * 0.98, stone * 0.98, h * 0.22, h * 0.22 + 0.02, b + 0.03, f.max(b + 0.2) + 0.01, STONE));
        }
        "tiered" => {
            let tiers = k.n("tiers", 3).max(1);
            out.push(cyl(0.0, 0.0, h - 0.03, h, x * 0.16, x * 0.16, OWN));
            out.push(cyl(0.0, 0.0, h * 0.62, h - 0.03, 0.006, 0.006, OWN));
            for t in 0..tiers {
                let r = x * (1.0 - 0.27 * t as f64 * 3.0 / tiers.max(3) as f64);
                let y = h * (0.52 - 0.17 * t as f64 * 3.0 / tiers.max(3) as f64);
                out.extend(ring(0.0, 0.0, (r, r), (r - 0.018, r - 0.018), y + h * 0.09, y + h * 0.105, OWN));
                out.extend(ring(0.0, 0.0, (r - 0.003, r - 0.003), (r - 0.015, r - 0.015), y + h * 0.084, y + h * 0.09, LIGHT));
                let n = ((TAU * r / 0.075) as usize).clamp(8, 48);
                out.extend((0..n).map(|i| TAU * i as f64 / n as f64).map(|a| cyl((r - 0.009) * a.cos(), (r - 0.009) * a.sin(), y - h * 0.045, y + h * 0.084, 0.007, 0.011, Look::Paint(0xeaf2f5, 45.0))));
                out.extend((0..3).map(|i| TAU * i as f64 / 3.0).map(|a| bar([(r - 0.009) * a.cos(), y + h * 0.105, (r - 0.009) * a.sin()], [0.0, h * 0.64, 0.0], 0.0025, OWN)));
            }
        }
        "rings" => {
            out.push(cyl(0.0, 0.0, h - 0.03, h, x * 0.2, x * 0.2, OWN));
            for (r, y, cx, cz) in [(x, h * 0.34, 0.0, 0.0), (x * 0.72, h * 0.16, x * 0.12, 0.0), (x * 0.46, 0.0, -x * 0.08, x * 0.1)] {
                out.extend(ring(cx, cz, (r, r), (r - 0.022, r - 0.022), y + 0.012, y + 0.05, OWN));
                out.extend(ring(cx, cz, (r - 0.002, r - 0.002), (r - 0.02, r - 0.02), y, y + 0.012, LIGHT));
                out.extend((0..3).map(|i| TAU * (i as f64 + 0.25) / 3.0).map(|a| bar([cx + (r - 0.011) * a.cos(), y + 0.05, cz + (r - 0.011) * a.sin()], [x * 0.1 * a.cos(), h - 0.03, x * 0.1 * a.sin()], 0.002, INK)));
            }
        }
        "arclamp" => {
            let r = (d * 0.5).min(0.18);
            let foot = -x + r;
            out.push(cyl(foot, 0.0, 0.0, 0.06, r, r, STONE));
            let (reach, up) = (w - r - 0.2_f64.min(w * 0.15), h * 0.42);
            let mut line = vec![[foot, 0.06, 0.0], [foot, h - up, 0.0]];
            line.extend((1..=10).map(|i| TAU / 4.0 * 1.25 * i as f64 / 10.0).map(|t| [foot + reach * (1.0 - t.cos()) / 1.383, h - up + up * t.sin(), 0.0]));
            let end = line[line.len() - 1];
            out.extend(run(&line, 0.011, OWN));
            let q = (d * 0.5).min(0.18);
            for i in 0..4 {
                let (g, u) = (|i: usize| (TAU / 4.0 * i as f64 / 4.0).cos(), |i: usize| end[1] - 0.15 + 0.14 * (TAU / 4.0 * i as f64 / 4.0).sin());
                out.push((Form::Bar([end[0], u(i), 0.0], [end[0], u(i + 1), 0.0], q * g(i), (q * g(i + 1)).max(0.012)), OWN));
            }
            out.push(cyl(end[0], 0.0, end[1] - 0.156, end[1] - 0.15, q * 0.9, q * 0.9, LIGHT));
        }
        "art" => {
            out.extend(upright([-x, x, 0.0, h], 0.018, b, f, OWN));
            out.push(bx(-x + 0.018, x - 0.018, 0.018, h - 0.018, b, b + d * 0.5, LINEN));
            let z = b + d * 0.5;
            // An abstract picture: a sun, two hills and a few strokes.
            out.push(disc(x * 0.28, h * 0.66, z, z + 0.002, (h * 0.14).min(x * 0.3), Look::Paint(0xc9793f, 0.0)));
            out.push((Form::Side(vec![(-x * 0.88, h * 0.1), (x * 0.4, h * 0.1), (x * 0.05, h * 0.3), (-x * 0.35, h * 0.52), (-x * 0.7, h * 0.36)], z, z + 0.003), Look::Paint(0x3f5561, 0.0)));
            out.push((Form::Side(vec![(-x * 0.3, h * 0.1), (x * 0.88, h * 0.1), (x * 0.8, h * 0.34), (x * 0.45, h * 0.42), (x * 0.1, h * 0.24)], z, z + 0.004), Look::Paint(0x9db0a5, 0.0)));
            out.push(bx(-x * 0.7, -x * 0.1, h * 0.78, h * 0.79, z, z + 0.002, INK));
            out.push(bx(-x * 0.6, -x * 0.25, h * 0.82, h * 0.826, z, z + 0.002, INK));
        }
        "sculpture" => {
            out.push(bx(-x * 0.8, x * 0.8, 0.0, h * 0.3, -f * 0.8, f * 0.8, STONE));
            // A ribbon that turns on itself as it rises.
            let at = |i: usize| {
                let (g, t) = (i as f64 / 22.0, TAU * 1.1 * i as f64 / 22.0);
                let r = x * 0.62 * (TAU / 2.0 * g).sin();
                [r * t.cos(), h * (0.32 + 0.64 * g), r * t.sin()]
            };
            for i in 0..22 {
                let thick = |i: usize| 0.02 + x * 0.34 * (TAU / 2.0 * i as f64 / 22.0).sin();
                out.push((Form::Bar(at(i), at(i + 1), thick(i), thick(i + 1)), OWN));
                out.push(ball(at(i)[0], at(i)[1], at(i)[2], thick(i), thick(i), thick(i), OWN));
            }
        }
        "vase" => {
            let q = x.min(f);
            let v = h * 0.45;
            out.extend(turned(0.0, 0.0, &[(0.0, q * 0.4), (v * 0.25, q * 0.68), (v * 0.5, q * 0.72), (v * 0.78, q * 0.4), (v * 0.92, q * 0.26), (v, q * 0.34)], OWN));
            for i in 0..9 {
                let a = TAU * i as f64 * 0.382;
                let tip = [q * 0.8 * a.cos() * (0.5 + 0.06 * i as f64), h * (0.72 + 0.03 * i as f64), q * 0.8 * a.sin() * (0.5 + 0.06 * i as f64)];
                out.push(bar([0.0, v * 0.9, 0.0], tip, 0.0025, LEAF));
                out.push(ball(tip[0], tip[1], tip[2], q * 0.16, q * 0.16, q * 0.16, [LINEN, Look::Paint(0xe3c3b4, 0.0), LEAF][i % 3]));
            }
        }
        "books" => {
            let n = ((h * 0.65 / 0.03) as usize).clamp(2, 8);
            let each = h * 0.65 / n as f64;
            for i in 0..n {
                let g = 1.0 - 0.07 * i as f64;
                let cover = [OWN, LINEN, Look::Paint(0x47586b, 0.0), THROW][i % 4];
                let (y, s) = (each * i as f64, if i % 2 == 0 { 0.006 } else { -0.008 });
                out.push(bx(-x * g + s, x * g + s, y, y + 0.003, b * g, f * g, cover));
                out.push(bx(-x * g + s + 0.004, x * g + s - 0.004, y + 0.003, y + each - 0.003, b * g + 0.002, f * g - 0.004, LINEN));
                out.push(bx(-x * g + s, x * g + s, y + each - 0.003, y + each, b * g, f * g, cover));
            }
            out.extend(ring(0.0, 0.0, (x * 0.4, x * 0.4), (x * 0.3, x * 0.3), h * 0.65, h * 0.72, METAL));
            out.push(ball(0.0, h * 0.86, 0.0, h * 0.14, h * 0.14, h * 0.14, METAL));
        }
        // ---- bedroom ----
        "kingbed" => {
            let (sit, thick) = (0.3_f64.min(h * 0.3), 0.12);
            let foot = f;
            out.push(bx(-x + 0.08, x - 0.08, 0.0, 0.07, b + thick, foot - 0.08, INK));
            out.push(soft(-x, x, 0.07, sit, b + 0.02, foot, 0.06, OWN));
            // The headboard: upright padded channels, a little wider than the bed.
            let head = x + 0.08;
            out.push(bx(-head, head, 0.0, h, b, b + 0.04, OWN));
            let n = ((head * 2.0 / 0.17).round() as usize).max(6);
            for i in 0..n {
                let (p, q) = (-head + 2.0 * head * i as f64 / n as f64 + 0.002, -head + 2.0 * head * (i + 1) as f64 / n as f64 - 0.002);
                out.push(soft(p, q, sit * 0.6, h, b + 0.04, b + thick, 0.05, OWN));
            }
            out.push(soft(-x + 0.03, x - 0.03, sit, sit + 0.24, b + thick, foot - 0.03, 0.06, WHITE));
            // The cover hangs over the sides, folded back below the pillows.
            let fold = b + thick + d * 0.3;
            out.push(soft(-x - 0.01, x + 0.01, sit * 0.75, sit + 0.275, fold, foot + 0.01, 0.06, LINEN));
            out.push(soft(-x - 0.014, x + 0.014, sit + 0.1, sit + 0.3, fold, fold + 0.24, 0.05, WHITE));
            out.push(soft(-x - 0.018, x + 0.018, sit * 0.75, sit + 0.29, foot - d * 0.27, foot - d * 0.07, 0.02, THROW));
            for s in [-1.0, 1.0] {
                out.extend(pillow(s * x * 0.5, sit + 0.24 + 0.26, b + thick + 0.1, x * 0.44, 0.26, 0.09, WHITE));
                out.extend(pillow(s * x * 0.5, sit + 0.24 + 0.21, b + thick + 0.27, x * 0.4, 0.21, 0.08, LINEN));
            }
            out.extend(pillow(0.0, sit + 0.24 + 0.16, b + thick + 0.42, 0.3, 0.16, 0.07, THROW));
        }
        "bedbench" => {
            out.push(soft(-x, x, h - 0.15, h, b, f, 0.08, OWN));
            out.push(bx(-x + 0.05, x - 0.05, h - 0.17, h - 0.15, b + 0.05, f - 0.05, METAL));
            for s in [-1.0, 1.0] {
                let c = s * (x - 0.16);
                out.extend(run(&[[c, h - 0.17, b + 0.06], [c, 0.012, b + 0.03], [c, 0.012, f - 0.03], [c, h - 0.17, f - 0.06]], 0.011, METAL));
            }
            out.push(soft(-x * 0.75, -x * 0.2, h, h + 0.016, b + 0.02, f + 0.004, 0.01, THROW));
        }
        "wardrobe" => {
            let (t, base) = (0.022, 0.08);
            let bays = ((w / 0.85).round() as usize).max(1);
            out.push(bx(-x, x, 0.0, h, b, b + 0.012, OWN));
            out.push(bx(-x + 0.02, x - 0.02, 0.0, base, b + 0.012, f - 0.05, INK));
            out.extend([base, h - t].map(|y| bx(-x, x, y, y + t, b + 0.012, f, OWN)));
            out.extend((0..=bays).map(|i| -x + (w - t) * i as f64 / bays as f64).map(|p| bx(p, p + t, base + t, h - t, b + 0.012, f, OWN)));
            for i in 0..bays {
                let (p, q) = (-x + (w - t) * i as f64 / bays as f64 + t, -x + (w - t) * (i + 1) as f64 / bays as f64);
                let c = (p + q) / 2.0;
                out.push(bx(p, q, h * 0.86, h * 0.86 + t, b + 0.012, f - 0.02, OWN));
                out.push(bx(p + 0.02, q - 0.02, h * 0.86 - 0.008, h * 0.86, f - 0.06, f - 0.045, LIGHT));
                out.push(soft(p + 0.06, q - 0.06, h * 0.86 + t, h * 0.95, b + 0.06, f - 0.08, 0.04, THROW));
                if i % 3 == 1 {
                    // Shelves of folded clothes and shoes.
                    for s in 0..5 {
                        let y = base + t + (h * 0.86 - base - t) * s as f64 / 5.0;
                        if s > 0 {
                            out.push(bx(p, q, y, y + t, b + 0.012, f - 0.02, OWN));
                        }
                        let looks = [LINEN, Look::Paint(0x5d6b78, 0.0), THROW];
                        for j in 0..2 {
                            out.extend(folded(p + (q - p) * (0.28 + 0.44 * j as f64), 0.0, y + t, (q - p) * 0.38, d * 0.6, 2 + (s + j) % 2, looks[(s + j) % 3]));
                        }
                    }
                    continue;
                }
                // Drawers below, a rail with clothes above.
                let top = h * 0.3;
                for r in 0..3 {
                    let (y0, y1) = (base + t + (top - base - t) * r as f64 / 3.0 + 0.003, base + t + (top - base - t) * (r + 1) as f64 / 3.0);
                    out.push(bx(p + 0.002, q - 0.002, y0, y1, b + 0.03, f - 0.015, OWN));
                    out.push(bar([c - 0.07, y1 - 0.03, f], [c + 0.07, y1 - 0.03, f], 0.005, METAL));
                }
                out.push(bx(p, q, top, top + t, b + 0.012, f - 0.02, OWN));
                let rail = h * 0.82;
                out.push(bar([p, rail, 0.0], [q, rail, 0.0], 0.012, METAL));
                let n = (((q - p) / 0.075) as usize).max(3);
                for j in 0..n {
                    let g = p + (q - p) * (j as f64 + 0.5) / n as f64;
                    let long = (rail - top - t) * [0.72, 0.6, 0.84, 0.66][(i + j) % 4];
                    let look = [Look::Paint(0x39424e, 0.0), LINEN, Look::Paint(0x8a5f4d, 0.0), Look::Paint(0x8b9a8c, 0.0), GREY][(i * 2 + j) % 5];
                    out.push(cyl(g, 0.0, rail - 0.05, rail + 0.02, 0.003, 0.003, METAL));
                    out.push(soft(g - 0.022, g + 0.022, rail - 0.05 - long, rail - 0.05, -d * 0.32, d * 0.32, 0.02, look));
                }
            }
        }
        "dresser" => {
            let (deep, top) = ((d * 0.5).min(0.5), 0.76_f64.min(h * 0.55));
            let front = b + deep;
            out.push(soft(-x, x, top - 0.03, top, b, front, 0.03, OWN));
            out.push(bx(-x + 0.03, x - 0.03, top - 0.15, top - 0.03, b + 0.01, front - 0.02, OWN));
            out.extend([-1.0, 1.0].map(|s| bar([s * x * 0.45 - 0.05, top - 0.09, front], [s * x * 0.45 + 0.05, top - 0.09, front], 0.005, METAL)));
            out.push(bx(-0.002, 0.002, top - 0.15, top - 0.03, front - 0.021, front - 0.017, INK));
            for (i, z) in [(-1.0, b + 0.05), (1.0, b + 0.05), (-1.0, front - 0.06), (1.0, front - 0.06)] {
                out.push(cyl(i * (x - 0.07), z, 0.0, top - 0.15, 0.011, 0.017, METAL));
            }
            let r = ((h - top) * 0.46).min(x * 0.7);
            out.push(cyl(0.0, b + 0.05, top, h - 2.0 * r + 0.01, 0.012, 0.012, METAL));
            out.push(disc(0.0, h - r, b + 0.03, b + 0.045, r, METAL));
            out.push(disc(0.0, h - r, b + 0.045, b + 0.048, r - 0.012, MIRROR));
            out.extend(bottle(x * 0.6, b + 0.12, top, 0.13, 0.022, Look::Paint(0xd9b48a, 0.0)));
            out.extend(bottle(x * 0.72, b + 0.18, top, 0.1, 0.018, WHITE));
            // Its stool, drawn half out.
            let q = (d * 0.2).min(0.2);
            out.push(cyl(0.0, f - q, 0.02, 0.38, q * 0.94, q * 0.94, THROW));
            out.push(cyl(0.0, f - q, 0.0, 0.02, q * 0.84, q * 0.84, METAL));
            out.push(cyl(0.0, f - q, 0.38, 0.46, q, q, THROW));
        }
        "curtain" => {
            // Two layers on a rail: a sheer over the whole width, and heavier cloth drawn to both sides.
            let wave = |x0: f64, x1: f64, z: f64, deep: f64, pitch: f64, y0: f64, look: Look| {
                let n = (((x1 - x0) / pitch).round() as usize).max(2) * 6;
                let at = |i: usize, off: f64| (x0 + (x1 - x0) * i as f64 / n as f64, z + deep * (TAU * i as f64 / 6.0).sin() + off);
                (Form::Plan((0..=n).map(|i| at(i, 0.004)).chain((0..=n).rev().map(|i| at(i, -0.004))).collect(), y0, h - 0.04), look)
            };
            let deep = (d * 0.17).min(0.045);
            out.extend([-0.24, 0.24].map(|g| bx(-x, x, h - 0.04, h, d * g - 0.012, d * g + 0.012, METAL)));
            out.push(wave(-x, x, -d * 0.24, deep, 0.13, 0.01, Look::Paint(0xf7f5f0, 35.0)));
            let part = w * if k.has("closed") { 0.498 } else { 0.2 };
            out.push(wave(-x, -x + part, d * 0.24, deep, 0.1, 0.01, OWN));
            out.push(wave(x - part, x, d * 0.24, deep, 0.1, 0.01, OWN));
        }
        "blind" => {
            out.push(bx(-x, x, h - 0.05, h, b, f, OWN));
            let n = ((h - 0.08) / 0.045) as usize;
            for i in 0..n.max(4) {
                let y = 0.03 + (h - 0.09) * i as f64 / n.max(4) as f64;
                // Slats tilted to let light in.
                out.push((Form::Side(vec![(-x + 0.005, y), (x - 0.005, y), (x - 0.005, y + 0.004), (-x + 0.005, y + 0.004)], b + 0.006, f - 0.006), OWN));
            }
            out.push(bx(-x + 0.003, x - 0.003, 0.0, 0.018, b + 0.004, f - 0.004, OWN));
            out.extend([-0.6, 0.6].map(|s| bar([s * x, 0.01, 0.0], [s * x, h - 0.04, 0.0], 0.0015, LINEN)));
        }
        _ => {}
    }
    out
}
