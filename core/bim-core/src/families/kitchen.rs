//! Finer kitchens, of our own design: islands, tall units, appliances and what stands on the worktop.

use super::home::*;
use super::*;

/// A cup, a bowl or a glass, turned.
fn cup(x: f64, z: f64, y: f64, r: f64, h: f64, look: Look) -> Parts {
    turned(x, z, &[(y, r * 0.6), (y + h * 0.3, r * 0.9), (y + h, r)], look)
}
/// An oven's front: a frame, dark glass, a handle and a row of knobs.
pub(super) fn oven(x0: f64, x1: f64, y0: f64, y1: f64, z: f64) -> Parts {
    let c = (x0 + x1) / 2.0;
    vec![
        bx(x0, x1, y0, y1, z, z + 0.018, STEEL),
        bx(x0 + 0.03, x1 - 0.03, y0 + 0.04, y1 - 0.12, z + 0.018, z + 0.022, BLACK_GLASS),
        bar([x0 + 0.06, y1 - 0.1, z + 0.055], [x1 - 0.06, y1 - 0.1, z + 0.055], 0.009, METAL),
        bx(c - 0.09, c + 0.09, y1 - 0.065, y1 - 0.025, z + 0.018, z + 0.021, BLACK_GLASS),
    ]
}

pub(super) fn kitchen(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        "island" => {
            // Stone runs over the top and down both ends. Drawers at the back, a place for stools in front.
            let t = 0.04;
            out.push(bx(-x, x, h - t, h, b, f, OWN));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - t), 0.0, h - t, b, f, OWN)));
            let front = f - (d * 0.32).min(0.35);
            out.push(bx(-x + t, x - t, 0.08, h - t, b + 0.02, front, WOOD));
            out.push(bx(-x + t, x - t, 0.0, 0.08, b + 0.07, front - 0.05, INK));
            let n = ((w / 0.75).round() as usize).max(2);
            for i in 0..n {
                let (p, q) = (-x + t + (w - 2.0 * t) * i as f64 / n as f64 + 0.002, -x + t + (w - 2.0 * t) * (i + 1) as f64 / n as f64 - 0.002);
                for (g0, g1) in [(0.0, 0.36), (0.38, 0.72), (0.74, 1.0)] {
                    out.push(bx(p, q, 0.08 + (h - t - 0.1) * g0, 0.08 + (h - t - 0.1) * g1, b, b + 0.02, WOOD));
                }
            }
            // Upright slats behind the stools, lit from above.
            let m = ((w - 2.0 * t) / 0.055) as usize;
            out.extend((0..m).map(|i| -x + t + (w - 2.0 * t) * (i as f64 + 0.5) / m as f64).map(|c| bx(c - 0.016, c + 0.016, 0.08, h - t - 0.02, front, front + 0.016, WOOD)));
            out.push(bx(-x + t, x - t, h - t - 0.012, h - t, front + 0.02, front + 0.035, LIGHT));
            if k.has("sink") {
                let c = -x * 0.42;
                out.push(bx(c - 0.3, c + 0.3, h, h + 0.003, b + 0.1, b + 0.5, INK));
                out.extend(pull_out_tap(c, b + 0.07, h));
            }
        }
        "tall" => {
            // A tall unit: an oven, a coffee machine over it, a warming drawer, and doors above and below.
            out.push(bx(-x, x, 0.1, h, b, f - 0.02, OWN));
            out.push(bx(-x, x, 0.0, 0.1, b, f - 0.07, INK));
            let (o0, o1) = (h * 0.31, h * 0.31 + 0.6_f64.min(h * 0.27));
            let c1 = o1 + 0.46_f64.min(h * 0.2);
            for (y0, y1) in [(0.1, o0 - 0.15), (c1 + 0.004, h)] {
                out.push(bx(-x + 0.002, x - 0.002, y0, y1, f - 0.02, f, OWN));
            }
            out.push(bx(-x + 0.002, x - 0.002, o0 - 0.146, o0 - 0.004, f - 0.02, f, STEEL));
            out.extend(oven(-x + 0.004, x - 0.004, o0, o1, f - 0.02));
            out.push(bx(-x + 0.004, x - 0.004, o1 + 0.004, c1, f - 0.02, f, STEEL));
            out.push(bx(-x * 0.62, x * 0.62, o1 + 0.05, c1 - 0.13, f - 0.004, f + 0.002, INK));
            out.push(bx(-x * 0.7, x * 0.7, c1 - 0.1, c1 - 0.04, f, f + 0.004, BLACK_GLASS));
            out.push(bx(-0.045, 0.045, c1 - 0.2, c1 - 0.13, f, f + 0.05, METAL));
            out.extend(cup(0.0, f + 0.035, o1 + 0.052, 0.032, 0.06, WHITE));
            out.push(bx(-0.09, 0.09, o1 + 0.04, o1 + 0.052, f, f + 0.08, METAL));
        }
        "fridge" => {
            // Two tall doors over two drawers.
            out.push(bx(-x, x, 0.04, h, b, f - 0.05, CASE));
            let mid = h * 0.4;
            for s in [-1.0, 1.0] {
                out.push(bx(s * 0.002, s * x, mid + 0.004, h, f - 0.05, f, OWN));
                out.push(bar([s * 0.045, mid + 0.12, f + 0.04], [s * 0.045, h - 0.2, f + 0.04], 0.011, METAL));
                out.extend([mid + 0.16, h - 0.24].map(|y| bar([s * 0.045, y, f], [s * 0.045, y, f + 0.04], 0.008, METAL)));
            }
            for (y0, y1) in [(0.05, mid * 0.52), (mid * 0.52 + 0.004, mid)] {
                out.push(bx(-x, x, y0, y1, f - 0.05, f, OWN));
                out.push(bar([-x * 0.75, y1 - 0.06, f + 0.04], [x * 0.75, y1 - 0.06, f + 0.04], 0.011, METAL));
            }
            out.push(bx(-x * 0.72, -x * 0.3, h * 0.6, h * 0.76, f, f + 0.003, BLACK_GLASS));
        }
        "cooler" => {
            // Bottles lying on wooden shelves behind glass.
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - 0.025), 0.0, h, b, f - 0.03, OWN)));
            out.extend([(0.0, 0.08), (h - 0.05, h)].map(|(p, q)| bx(-x, x, p, q, b, f - 0.03, OWN)));
            out.push(bx(-x, x, 0.0, h, b, b + 0.02, INK));
            let rows = ((h - 0.2) / 0.16).round().max(3.0) as usize;
            let cols = (((w - 0.06) / 0.1) as usize).max(3);
            for r in 0..rows {
                let y = 0.1 + (h - 0.2) * r as f64 / rows as f64;
                out.push(bx(-x + 0.025, x - 0.025, y, y + 0.014, b + 0.03, f - 0.05, WOOD));
                for c in 0..cols {
                    let p = -x + 0.03 + (w - 0.06) * (c as f64 + 0.5) / cols as f64;
                    let look = [Look::Paint(0x24352b, 0.0), Look::Paint(0x3a1f24, 0.0), Look::Paint(0x6f7a45, 0.0)][(r * 2 + c) % 3];
                    out.push(bar([p, y + 0.054, b + 0.06], [p, y + 0.054, f - 0.17], 0.037, look));
                    out.push(bar([p, y + 0.054, f - 0.17], [p, y + 0.054, f - 0.07], 0.014, look));
                }
            }
            out.extend(upright([-x, x, 0.02, h], 0.035, f - 0.03, f, OWN));
            out.push(bx(-x + 0.035, x - 0.035, 0.055, h - 0.035, f - 0.02, f - 0.014, GLASS));
            out.push(bar([x - 0.02, h * 0.3, f + 0.035], [x - 0.02, h * 0.7, f + 0.035], 0.009, METAL));
            out.push(bx(-x + 0.03, x - 0.03, h - 0.056, h - 0.05, b + 0.05, f - 0.06, LIGHT));
        }
        "hob" => {
            out.push(soft(-x, x, 0.0, h, b, f, 0.012, BLACK_GLASS));
            let spots = if w > 0.75 { vec![(-0.62, -0.3, 0.1), (-0.62, 0.45, 0.075), (0.0, 0.0, 0.13), (0.62, -0.3, 0.075), (0.62, 0.45, 0.1)] } else { vec![(-0.5, -0.4, 0.1), (-0.5, 0.42, 0.075), (0.5, -0.4, 0.075), (0.5, 0.42, 0.1)] };
            for (cx, cz, r) in spots {
                let r = f64::min(r, d * 0.24);
                out.extend(ring(cx * x, cz * f, (r, r), (r - 0.004, r - 0.004), h, h + 0.0012, GREY));
            }
            out.push(bx(-x * 0.3, x * 0.3, h, h + 0.0012, f - 0.05, f - 0.03, FLAME));
            out.push(bx(-x, x, 0.0, h + 0.001, f, f + 0.004, OWN));
        }
        "hood" => {
            // A slim canopy with a chimney.
            out.push((Form::Side(vec![(-x, 0.0), (x, 0.0), (x, 0.05), (x * 0.34, h * 0.28), (-x * 0.34, h * 0.28), (-x, 0.05)], b, f), OWN));
            out.push(bx(-x * 0.34, x * 0.34, h * 0.28, h, b, b + d * 0.6, OWN));
            out.extend([-0.5, 0.5].map(|g| bx(g * x - x * 0.42, g * x + x * 0.42, -0.004, 0.0, b + 0.06, f - 0.12, GREY)));
            out.extend([-0.7, 0.7].map(|g| cyl(g * x, f - 0.06, -0.006, 0.0, 0.025, 0.025, LIGHT)));
        }
        "sink" => {
            let (bw, bd) = (w * 0.94, d * 0.74);
            out.extend(top_with_hole([-x, x, b, f], 0.0, 0.05, bw, bd - 0.02, false, h - 0.008, h, OWN));
            out.extend(bowl(-w * 0.18, 0.05, w * 0.55, bd - 0.02, h - 0.001, h - 0.01, false, OWN));
            out.extend(bowl(w * 0.285, 0.05, w * 0.36, bd - 0.02, h - 0.001, h - 0.01, false, OWN));
            out.push(bx(w * 0.12, w * 0.45, h, h + 0.018, 0.05 - bd * 0.46, 0.05 + bd * 0.46, WOOD));
            out.extend(pull_out_tap(-w * 0.1, b + 0.05, h));
        }
        "shelves" => {
            // Thick shelves lit from below, with crockery, glasses and a plant.
            let n = k.n("rows", 3).max(1);
            for r in 0..n {
                let y = h * r as f64 / n as f64;
                out.push(bx(-x, x, y, y + 0.035, b, f, OWN));
                out.push(bx(-x + 0.03, x - 0.03, y - 0.004, y, b + 0.02, b + 0.035, LIGHT));
                let m = ((w / 0.2) as usize).max(3);
                for i in 0..m {
                    let c = -x + w * (i as f64 + 0.5) / m as f64;
                    let top = y + 0.035;
                    match (r * 3 + i) % 6 {
                        0 | 3 => (0..5).for_each(|j| out.push(cyl(c, 0.0, top + j as f64 * 0.012, top + j as f64 * 0.012 + 0.01, 0.07, 0.085, WHITE))),
                        1 => out.extend(cup(c, 0.0, top, 0.07, 0.07, STONE)),
                        2 => [-0.045, 0.045].iter().for_each(|g| out.extend(turned(c + g, 0.0, &[(top, 0.026), (top + 0.004, 0.004), (top + 0.08, 0.004), (top + 0.1, 0.03), (top + 0.16, 0.026)], GLASS))),
                        4 => out.extend(turned(c, 0.0, &[(top, 0.035), (top + 0.08, 0.055), (top + 0.14, 0.022), (top + 0.18, 0.028)], THROW)),
                        _ => {
                            out.push(cyl(c, 0.0, top, top + 0.07, 0.035, 0.045, WHITE));
                            out.extend((0..7).map(|j| TAU * j as f64 / 7.0).map(|a| ball(c + 0.035 * a.cos(), top + 0.1, 0.035 * a.sin(), 0.03, 0.03, 0.03, LEAF)));
                        }
                    }
                }
            }
        }
        "fruit" => {
            let r = x.min(f);
            for i in 0..4 {
                let g = |i: usize| 0.4 + 0.6 * (TAU / 4.0 * i as f64 / 4.0).sin();
                out.extend(ring(0.0, 0.0, (r * g(i + 1), r * g(i + 1)), (r * g(i) - 0.008, r * g(i) - 0.008), h * 0.5 * i as f64 / 4.0, h * 0.5 * (i + 1) as f64 / 4.0, OWN));
            }
            out.push(cyl(0.0, 0.0, 0.0, 0.01, r * 0.42, r * 0.42, OWN));
            let q = r * 0.27;
            let fruit = [Look::Paint(0xc7432f, 0.0), Look::Paint(0xe79a2e, 0.0), Look::Paint(0x8fae3f, 0.0), Look::Paint(0xe3c23a, 0.0)];
            for i in 0..6 {
                let a = TAU * i as f64 / 6.0;
                out.push(ball(r * 0.52 * a.cos(), h * 0.5, r * 0.52 * a.sin(), q, q, q, fruit[i % 4]));
            }
            out.push(ball(0.0, h * 0.5, 0.0, q, q, q, fruit[2]));
            out.push(ball(0.02, h - q, 0.02, q, q, q, fruit[0]));
        }
        "worktop" => {
            // A kettle, a stand mixer, a toaster and a knife block, in a row.
            let u = w / 4.0;
            let c = |i: usize| -x + u * (i as f64 + 0.5);
            out.extend(turned(c(0), 0.0, &[(0.0, 0.085), (0.02, 0.08), (h * 0.55, 0.06), (h * 0.6, 0.02), (h * 0.66, 0.014)], OWN));
            out.extend(run(&[[c(0) - 0.06, h * 0.5, 0.0], [c(0) - 0.13, h * 0.45, 0.0], [c(0) - 0.12, h * 0.15, 0.0], [c(0) - 0.08, h * 0.12, 0.0]], 0.011, INK));
            out.push(bar([c(0) + 0.05, h * 0.38, 0.0], [c(0) + 0.12, h * 0.55, 0.0], 0.013, OWN));
            let m = c(1);
            out.push(soft(m - 0.1, m + 0.1, 0.0, 0.035, b * 0.85, f * 0.85, 0.05, OWN));
            out.push(soft(m - 0.045, m + 0.045, 0.035, h * 0.68, b * 0.85, b * 0.85 + 0.09, 0.03, OWN));
            out.push(bar([m, h * 0.8, b * 0.85 + 0.02], [m, h * 0.8, f * 0.62], (h * 0.17).min(0.07), OWN));
            out.push(cyl(m, f * 0.35, h * 0.45, h * 0.68, 0.012, 0.012, METAL));
            out.extend(cup(m, f * 0.35, 0.035, 0.085, h * 0.36, STEEL));
            let t = c(2);
            out.push(soft(t - 0.14, t + 0.14, 0.012, h * 0.5, -0.085, 0.085, 0.03, OWN));
            out.extend([-0.03, 0.03].map(|z| bx(t - 0.1, t + 0.1, h * 0.5, h * 0.5 + 0.002, z - 0.012, z + 0.012, INK)));
            out.push(bx(t + 0.14, t + 0.155, h * 0.33, h * 0.38, -0.02, 0.02, INK));
            let n = c(3);
            out.push(bx(n - 0.05, n + 0.05, 0.0, h * 0.56, -0.08, 0.06, WOOD));
            out.extend((0..5).map(|i| n - 0.036 + 0.018 * i as f64).map(|p| bx(p - 0.005, p + 0.005, h * 0.56, h * (0.72 + 0.04 * ((p * 1000.0) as i64 % 2).abs() as f64), -0.02, 0.0, INK)));
        }
        "stool" => {
            let seat = (h * 0.72).min(0.76);
            out.push(cyl(0.0, 0.0, 0.0, 0.012, x * 0.86, x * 0.86, METAL));
            out.push(cyl(0.0, 0.0, 0.012, seat - 0.1, 0.022, 0.022, METAL));
            out.extend(ring(0.0, 0.0, (x * 0.6, x * 0.6), (x * 0.6 - 0.018, x * 0.6 - 0.018), seat * 0.38, seat * 0.38 + 0.018, METAL));
            out.extend([0.0, TAU / 2.0].map(|a| bar([0.0, seat * 0.38 + 0.009, 0.0], [x * 0.59 * a.cos(), seat * 0.38 + 0.009, 0.0], 0.007, METAL)));
            out.push(cyl(0.0, 0.0, seat - 0.1, seat, x * 0.86, x * 0.95, OWN));
            let r = x * 0.98;
            out.push(sector(0.0, 0.0, r - 0.045, r, TAU * 0.53, TAU * 0.97, seat - 0.05, h, OWN));
        }
        _ => {}
    }
    out
}
const CASE: Look = Look::Paint(0x6b7178, 0.0);

/// A tall tap whose spout comes out on a hose, on a spring.
pub(super) fn pull_out_tap(x: f64, z: f64, y: f64) -> Parts {
    let mut line = vec![[x, y + 0.02, z], [x, y + 0.3, z]];
    line.extend((1..=8).map(|i| TAU / 2.0 * i as f64 / 8.0).map(|t| [x, y + 0.3 + 0.1 * t.sin(), z + 0.1 - 0.1 * t.cos()]));
    let mut out = run(&line, 0.011, METAL);
    out.push(cyl(x, z, y, y + 0.02, 0.028, 0.026, METAL));
    out.push(cyl(x, z + 0.2, y + 0.17, y + 0.3, 0.02, 0.014, METAL));
    out.extend((0..7).map(|i| y + 0.09 + 0.028 * i as f64).map(|h| cyl(x, z, h, h + 0.008, 0.017, 0.017, METAL)));
    out.push(bar([x, y + 0.06, z], [x + 0.075, y + 0.085, z], 0.007, METAL));
    out
}
