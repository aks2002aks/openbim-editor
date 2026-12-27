//! What malls, offices and tech parks, housing estates and their plant rooms need, of our own design.

use super::home::*;
use super::*;

const GALV: Look = Look::Paint(0xa9afb4, 0.0);
const YELLOW: Look = Look::Paint(0xe8b923, 0.0);
const BLUE: Look = Look::Paint(0x2f6fb5, 0.0);
const GREEN: Look = Look::Paint(0x3c9a5f, 0.0);
const ORANGE: Look = Look::Paint(0xe07b2c, 0.0);
const PV: Look = Look::Paint(0x1b2f4f, 0.0);
const SCREEN: Look = Look::Paint(0x23384a, 0.0);
const TYRE: Look = Look::Paint(0x1f2123, 0.0);

/// One of the library's own pieces, turned by quarter turns and put somewhere.
fn piece(id: &str, quarters: usize, x: f64, y: f64, z: f64) -> Parts {
    family(id).map(|f| placed(parts(id, f.width, f.depth, f.height), quarters, x, y, z)).unwrap_or_default()
}
/// A screen on a foot, on a desk; `s` is 1 when it faces the front.
fn monitor(x: f64, y: f64, z: f64, half: f64, s: f64) -> Parts {
    vec![bx(x - half, x + half, y + 0.12, y + 0.12 + half * 1.15, z - 0.012, z + 0.012, INK), bx(x - half + 0.01, x + half - 0.01, y + 0.13, y + 0.11 + half * 1.15, z + s * 0.012, z + s * 0.014, SCREEN), bx(x - 0.02, x + 0.02, y, y + 0.2, z - s * 0.03, z - s * 0.012, METAL), bx(x - 0.1, x + 0.1, y, y + 0.008, z - 0.08, z + 0.08, METAL)]
}
fn wheel(x: f64, z: f64, r: f64, wide: f64) -> Parts {
    vec![bar([x, r, z - wide / 2.0], [x, r, z + wide / 2.0], r, TYRE), bar([x, r, z - wide / 2.0 - 0.004], [x, r, z + wide / 2.0 + 0.004], r * 0.6, METAL)]
}
/// A cabinet of plant: a case on a plinth, with doors and louvres.
fn cabinet_case(x: f64, b: f64, f: f64, h: f64, doors: usize, look: Look) -> Parts {
    let mut out = vec![bx(-x, x, 0.0, 0.1, b + 0.02, f - 0.03, INK), bx(-x, x, 0.1, h, b, f - 0.02, look)];
    for i in 0..doors {
        let (p, q) = (-x + 2.0 * x * i as f64 / doors as f64 + 0.004, -x + 2.0 * x * (i + 1) as f64 / doors as f64 - 0.004);
        out.push(bx(p, q, 0.11, h - 0.01, f - 0.02, f, look));
        out.push(bx(q - 0.06, q - 0.035, h * 0.45, h * 0.55, f, f + 0.03, INK));
        out.extend((0..5).map(|j| 0.18 + 0.04 * j as f64).map(|y| bx(p + (q - p) * 0.2, q - (q - p) * 0.2, y, y + 0.014, f, f + 0.004, INK)));
    }
    out
}
/// A fan set in the top of something: its guard and blades.
fn top_fan(x: f64, z: f64, y: f64, r: f64) -> Parts {
    let mut out = vec![cyl(x, z, y, y + 0.03, r, r, INK)];
    out.extend([1.0, 0.72, 0.44].iter().flat_map(|g| ring(x, z, (r * g, r * g), (r * g - 0.012, r * g - 0.012), y + 0.03, y + 0.042, GALV)));
    out.extend((0..4).map(|i| TAU * i as f64 / 8.0).map(|a| bar([x - r * a.cos(), y + 0.036, z - r * a.sin()], [x + r * a.cos(), y + 0.036, z + r * a.sin()], 0.006, GALV)));
    out
}
fn slats(x0: f64, x1: f64, z: f64, y0: f64, y1: f64, n: usize, look: Look) -> Parts {
    (0..n).map(|i| y0 + (y1 - y0) * (i as f64 + 0.2) / n as f64).map(|y| bx(x0, x1, y, y + (y1 - y0) / n as f64 * 0.5, z, z + 0.008, look)).collect()
}

pub(super) fn city(k: &Words, w: f64, d: f64, h: f64) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let r = x.min(f);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        // ---- malls ----
        "shopfront" => {
            // Glass to the floor with a double door in the middle, under a band with the shop's sign.
            let band = h * 0.8;
            out.push(bx(-x, x, band, h, b, f, OWN));
            out.push(bx(-x * 0.42, x * 0.42, band + (h - band) * 0.3, band + (h - band) * 0.72, f, f + 0.035, LIGHT));
            out.push(bx(-x, x, band - 0.01, band, f - 0.05, f - 0.03, LIGHT));
            let door = 0.95_f64.min(x * 0.4);
            out.extend([-1.0, 1.0].iter().flat_map(|s| {
                let n = (((x - door) / 1.4).round() as usize).max(1);
                let mut side = vec![bx(s * door, s * x, 0.0, 0.08, b + d * 0.3, f - d * 0.3, METAL)];
                for i in 0..n {
                    let (p, q) = (door + (x - door) * i as f64 / n as f64, door + (x - door) * (i + 1) as f64 / n as f64);
                    side.push(bx(s * (p + 0.02), s * (q - 0.02), 0.08, band, -0.006, 0.006, GLASS));
                    side.push(bx(s * (q - 0.02), s * (q + 0.02).min(x), 0.0, band, -0.03, 0.03, METAL));
                }
                side.push(bx(s * (door - 0.025), s * (door + 0.025), 0.0, band, -0.035, 0.035, METAL));
                side.push(bx(s * 0.006, s * (door - 0.03), 0.01, 2.3_f64.min(band - 0.1), -0.006, 0.006, GLASS));
                side.push(bar([s * 0.07, 0.8, 0.045], [s * 0.07, 1.3, 0.045], 0.014, METAL));
                side
            }).collect::<Vec<_>>());
            out.push(bx(-door, door, 2.3_f64.min(band - 0.1), 2.36_f64.min(band - 0.04), -0.03, 0.03, METAL));
            out.push(bx(-door, door, 2.36_f64.min(band - 0.04), band, -0.006, 0.006, GLASS));
        }
        "kiosk" => {
            // Counters round a middle where one stands, a back wall with shelves, and a lit canopy.
            let (top, t) = (1.05, 0.45_f64.min(d * 0.25));
            out.push(bx(-x, x, 0.1, top - 0.04, f - t, f, OWN));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - t), 0.1, top - 0.04, b + 0.5_f64.min(d * 0.25), f - t, OWN)));
            out.extend(frame([-x - 0.02, x + 0.02, b + 0.5_f64.min(d * 0.25), f + 0.02], [-x + t, x - t, b + 0.4_f64.min(d * 0.2), f - t], top - 0.04, top, STONE));
            out.push(bx(-x * 0.9, x * 0.9, 0.0, 0.1, f - t + 0.05, f - 0.06, INK));
            out.push(bx(-x * 0.86, x * 0.86, top, top + 0.24, f - t * 0.9, f - t * 0.88, GLASS));
            out.push(bx(-x * 0.86, x * 0.3, top, top + 0.26, f - t * 0.86, f - 0.05, Look::Paint(0xcfe3ea, 70.0)));
            out.extend((0..5).map(|i| ball(-x * 0.76 + x * 0.22 * i as f64, top + 0.04, f - t * 0.45, 0.06, 0.035, 0.06, [THROW, FLAME, RED, WOOD, LINEN][i])));
            out.extend(monitor(x * 0.6, top, f - t * 0.5, 0.15, -1.0));
            out.extend([(-1.0, b + 0.06), (1.0, b + 0.06), (-1.0, f - 0.06), (1.0, f - 0.06)].map(|(i, z)| bx(i * (x - 0.02), i * (x - 0.08), if z > 0.0 { top } else { 0.0 }, h - 0.35, z - 0.03, z + 0.03, METAL)));
            out.push(bx(-x, x, h - 0.35, h, b, f, OWN));
            out.push(bx(-x * 0.5, x * 0.5, h - 0.27, h - 0.08, f, f + 0.03, LIGHT));
            out.extend((0..4).map(|i| -x * 0.7 + x * 0.47 * i as f64).map(|c| cyl(c, f - t, h - 0.55, h - 0.35, 0.09, 0.03, INK)));
        }
        "foodtable" => {
            // A table fixed to the floor with its seats on arms.
            let y = h.min(0.76);
            let n = k.n("seats", 4);
            out.push(cyl(0.0, 0.0, 0.0, 0.02, 0.24, 0.22, METAL));
            out.push(cyl(0.0, 0.0, 0.02, y - 0.03, 0.045, 0.045, METAL));
            let t = r * 0.52;
            if n > 2 { out.push(soft(-t, t, y - 0.03, y, -t, t, 0.08, OWN)) } else { out.push(cyl(0.0, 0.0, y - 0.03, y, t, t, OWN)) }
            for i in 0..n {
                let a = TAU * (i as f64 + if n > 2 { 0.5 } else { 0.0 }) / n as f64;
                let q = r - 0.17;
                let (p, z) = (q * a.cos() * if n > 2 { 1.15 } else { 1.0 }, q * a.sin() * if n > 2 { 1.15 } else { 1.0 });
                out.push(bar([0.0, 0.12, 0.0], [p, 0.12, z], 0.022, METAL));
                out.push(cyl(p, z, 0.12, 0.43, 0.022, 0.022, METAL));
                out.push(cyl(p, z, 0.43, 0.46, 0.17, 0.17, WOOD));
            }
        }
        "foodcounter" => {
            // A stall of a food court: a counter with a glass guard, a menu over it and a hood behind.
            out.push(bx(-x, x, 0.1, 0.9, f - 0.7, f, OWN));
            out.push(bx(-x + 0.05, x - 0.05, 0.0, 0.1, f - 0.65, f - 0.06, INK));
            out.push(bx(-x, x, 0.9, 0.94, f - 0.75, f + 0.03, STONE));
            out.push(bx(-x * 0.96, x * 0.4, 0.94, 1.3, f - 0.14, f - 0.13, GLASS));
            out.push(bx(-x * 0.96, x * 0.4, 1.3, 1.31, f - 0.45, f - 0.12, GLASS));
            out.extend((0..5).map(|i| -x * 0.88 + x * 0.27 * i as f64).flat_map(|c| [bx(c, c + x * 0.22, 0.94, 0.98, f - 0.6, f - 0.22, STEEL), bx(c + 0.02, c + x * 0.22 - 0.02, 0.98, 0.985, f - 0.58, f - 0.24, [ORANGE, GREEN, WOOD, RED, YELLOW][((c + x) * 7.0) as usize % 5])]).collect::<Vec<_>>());
            out.extend(monitor(x * 0.68, 0.94, f - 0.4, 0.16, -1.0));
            out.push(bx(-x, x, h - 0.75, h, f - 0.9, f - 0.8, OWN));
            let n = ((w / 0.9) as usize).max(2);
            out.extend((0..n).map(|i| (-x + w * i as f64 / n as f64 + 0.05, -x + w * (i + 1) as f64 / n as f64 - 0.05)).map(|(p, q)| bx(p, q, h - 0.68, h - 0.12, f - 0.8, f - 0.77, SCREEN)));
            out.push(bx(-x, x, 0.0, 0.9, b, b + 0.7, STEEL));
            out.push((Form::Side(vec![(-x * 0.9, h - 1.05), (x * 0.9, h - 1.05), (x * 0.7, h - 0.6), (-x * 0.7, h - 0.6)], b, b + 0.8), STEEL));
        }
        "mannequin" => {
            out.push(cyl(0.0, 0.0, 0.0, 0.02, x * 0.8, x * 0.8, METAL));
            let s = h / 1.85;
            for g in [-1.0, 1.0] {
                out.push((Form::Bar([g * 0.09 * s, 0.06, 0.0], [g * 0.09 * s, 0.5 * s, 0.0], 0.035 * s, 0.055 * s), OWN));
                out.push((Form::Bar([g * 0.09 * s, 0.5 * s, 0.0], [g * 0.08 * s, 0.95 * s, 0.0], 0.055 * s, 0.085 * s), INK));
                out.push(ball(g * 0.09 * s, 0.05, 0.05, 0.04 * s, 0.03, 0.1 * s, OWN));
                out.extend([(Form::Bar([g * 0.19 * s, 1.42 * s, 0.0], [g * 0.25 * s, 1.12 * s, 0.02], 0.045 * s, 0.035 * s), THROW), (Form::Bar([g * 0.25 * s, 1.12 * s, 0.02], [g * 0.2 * s, 0.88 * s, 0.09], 0.032 * s, 0.022 * s), OWN)]);
            }
            out.push(ball(0.0, 0.98 * s, 0.0, 0.165 * s, 0.11 * s, 0.11 * s, INK));
            out.push((Form::Bar([0.0, 1.0 * s, 0.0], [0.0, 1.22 * s, 0.0], 0.13 * s, 0.12 * s), THROW));
            out.push((Form::Bar([0.0, 1.22 * s, 0.0], [0.0, 1.45 * s, 0.0], 0.13 * s, 0.17 * s), THROW));
            out.push(ball(0.0, 1.45 * s, 0.0, 0.2 * s, 0.05 * s, 0.1 * s, THROW));
            out.push(cyl(0.0, 0.0, 1.47 * s, 1.58 * s, 0.045 * s, 0.045 * s, OWN));
            out.push(ball(0.0, 1.7 * s, 0.01, 0.08 * s, 0.13 * s, 0.1 * s, OWN));
        }
        "clothes" => {
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(s * (x - 0.02), s * (x - 0.05), 0.0, 0.03, b, f, OWN), cyl(s * (x - 0.035), 0.0, 0.03, h, 0.014, 0.014, OWN)]).collect::<Vec<_>>());
            out.push(bar([-x + 0.035, h - 0.014, 0.0], [x - 0.035, h - 0.014, 0.0], 0.014, OWN));
            out.push(bx(-x + 0.04, x - 0.04, 0.2, 0.215, b + 0.08, f - 0.08, OWN));
            let n = ((w - 0.2) / 0.055) as usize;
            let looks = [Look::Paint(0x39424e, 0.0), LINEN, THROW, Look::Paint(0x6e7f73, 0.0), Look::Paint(0x8c3f3a, 0.0), GREY];
            for i in 0..n {
                let c = -x + 0.1 + (w - 0.2) * (i as f64 + 0.5) / n as f64;
                out.push(soft(c - 0.017, c + 0.017, h - 0.12 - [0.75, 0.68, 0.82][i / 4 % 3], h - 0.1, b * 0.9, f * 0.9, 0.015, looks[i / 4 % 6]));
                out.push(cyl(c, 0.0, h - 0.1, h + 0.012, 0.003, 0.003, METAL));
            }
        }
        "fitting" => {
            // Changing rooms side by side: partitions, a bench and a mirror in each, and a curtain.
            let n = k.n("rooms", 3).max(1);
            for i in 0..=n {
                let p = (-x + (w - 0.05) * i as f64 / n as f64).min(x - 0.05);
                out.push(bx(p, p + 0.05, 0.0, h, b, f, OWN));
            }
            out.push(bx(-x, x, 0.0, h, b, b + 0.03, OWN));
            out.push(bar([-x, h - 0.12, f - 0.06], [x, h - 0.12, f - 0.06], 0.015, METAL));
            for i in 0..n {
                let (p, q) = (-x + (w - 0.05) * i as f64 / n as f64 + 0.05, -x + (w - 0.05) * (i + 1) as f64 / n as f64);
                out.push(bx(p, q, 0.42, 0.47, b + 0.03, b + 0.38, WOOD));
                out.push(bx(p + 0.15, q - 0.15, 0.6, h - 0.25, b + 0.03, b + 0.04, MIRROR));
                let part = (q - p) * [0.95, 0.35, 0.95][i % 3];
                let m = ((part / 0.09) as usize).max(3);
                out.extend((0..m).map(|j| cyl(p + 0.03 + (part - 0.06) * j as f64 / (m - 1) as f64, f - 0.06, 0.12, h - 0.135, 0.032, 0.026, THROW)));
            }
        }
        "jewels" => {
            out.push(bx(-x, x, 0.08, h * 0.76, b, f, OWN));
            out.push(bx(-x + 0.04, x - 0.04, 0.0, 0.08, b + 0.05, f - 0.05, INK));
            out.push(bx(-x + 0.01, x - 0.01, h * 0.76, h * 0.77, b + 0.01, f - 0.01, Look::Paint(0x2c3140, 0.0)));
            out.push(bx(-x, x, h * 0.77, h, b, f, Look::Paint(0xd6e8ee, 78.0)));
            out.push(bx(-x + 0.02, x - 0.02, h - 0.02, h - 0.012, f - 0.04, f - 0.02, LIGHT));
            let n = ((w / 0.2) as usize).max(3);
            for i in 0..n {
                let c = -x + w * (i as f64 + 0.5) / n as f64;
                if i % 2 == 0 {
                    out.push((Form::Bar([c, h * 0.77, 0.0], [c, h * 0.77 + 0.13, -0.02], 0.055, 0.03), LINEN));
                    out.extend(ring(c, 0.02, (0.052, 0.045), (0.046, 0.039), h * 0.77 + 0.05, h * 0.77 + 0.056, YELLOW));
                } else {
                    out.extend((0..3).map(|j| -0.12 + 0.12 * j as f64).flat_map(|z| [bx(c - 0.045, c + 0.045, h * 0.77, h * 0.77 + 0.025, z - 0.03, z + 0.03, LINEN), ball(c, h * 0.77 + 0.034, z, 0.012, 0.01, 0.012, WATER)]).collect::<Vec<_>>());
                }
            }
        }
        "atm" => {
            out.push(bx(-x, x, 0.0, h * 0.5, b, f - 0.06, OWN));
            out.push(bx(-x, x, h * 0.5, h, b, f - 0.22_f64.min(d * 0.35), OWN));
            let z = f - 0.22_f64.min(d * 0.35);
            out.push((Form::Plan(vec![(-x, z), (x, z), (x, f), (-x, f)], h * 0.5, h * 0.54), GREY));
            out.push(bx(-x * 0.7, x * 0.7, h * 0.6, h * 0.8, z, z + 0.012, SCREEN));
            out.push(bx(-x * 0.9, x * 0.9, h * 0.87, h * 0.97, z, z + 0.03, BLUE));
            out.extend((0..12).map(|i| bx(-0.06 + 0.04 * (i % 3) as f64 - 0.014, -0.06 + 0.04 * (i % 3) as f64 + 0.014, h * 0.54, h * 0.54 + 0.008, f - 0.17 + 0.035 * (i / 3) as f64, f - 0.145 + 0.035 * (i / 3) as f64, METAL)));
            out.push(bx(-x * 0.6, x * 0.6, h * 0.41, h * 0.45, f - 0.06, f - 0.04, INK));
            out.push(bx(x * 0.5, x * 0.8, h * 0.565, h * 0.58, z, z + 0.02, GREEN));
        }
        "selfcheckout" => {
            out.push(bx(-x, x, 0.0, h * 0.52, b, f, OWN));
            out.push(bx(-x * 0.1, x, h * 0.52, h * 0.545, b, f, STEEL));
            out.push(bx(x * 0.05, x * 0.75, h * 0.545, h * 0.548, -0.1, 0.12, BLACK_GLASS));
            out.push(bx(-x * 0.62, -x * 0.5, h * 0.52, h * 0.86, b + 0.1, b + 0.16, METAL));
            out.push(bx(-x * 0.98, -x * 0.14, h * 0.62, h * 0.92, b + 0.16, b + 0.19, INK));
            out.push(bx(-x * 0.95, -x * 0.17, h * 0.635, h * 0.905, b + 0.19, b + 0.193, SCREEN));
            out.push(cyl(-x * 0.56, b + 0.13, h * 0.92, h * 0.985, 0.012, 0.012, METAL));
            out.push(cyl(-x * 0.56, b + 0.13, h * 0.985, h, 0.035, 0.035, GREEN));
            out.push(bx(-x * 0.85, -x * 0.45, h * 0.52, h * 0.56, 0.0, 0.15, INK));
            out.extend([-1.0, 1.0].map(|s| bx(x * 0.45 + s * 0.13 - 0.006, x * 0.45 + s * 0.13 + 0.006, h * 0.545, h * 0.78, b + 0.05, b + 0.07, METAL)));
        }
        "totem" => {
            out.push(soft(-x, x, 0.0, 0.03, b, f, 0.04, METAL));
            out.push(bx(-x * 0.94, x * 0.94, 0.03, h, b * 0.4, f * 0.4, OWN));
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(-x * 0.86, x * 0.86, h * 0.3, h * 0.96, s * f * 0.4, s * (f * 0.4 + 0.004), SCREEN), bx(-x * 0.7, x * 0.7, h * 0.78, h * 0.86, s * (f * 0.4 + 0.004), s * (f * 0.4 + 0.006), LIGHT), bx(-x * 0.7, x * 0.2, h * 0.7, h * 0.72, s * (f * 0.4 + 0.004), s * (f * 0.4 + 0.006), LINEN), bx(-x * 0.7, x * 0.45, h * 0.65, h * 0.67, s * (f * 0.4 + 0.004), s * (f * 0.4 + 0.006), LINEN)]).collect::<Vec<_>>());
        }
        "queue" => {
            // Posts with a belt between them, there and back.
            let n = ((w / 1.6).round() as usize).max(1);
            let rows = k.n("rows", 2).max(1);
            for j in 0..rows {
                let z = if rows == 1 { 0.0 } else { b + 0.18 + (d - 0.36) * j as f64 / (rows - 1) as f64 };
                for i in 0..=n {
                    let p = -x + 0.18 + (w - 0.36) * i as f64 / n as f64;
                    out.extend([cyl(p, z, 0.0, 0.025, 0.17, 0.16, INK), cyl(p, z, 0.025, h - 0.02, 0.026, 0.026, METAL), cyl(p, z, h - 0.1, h, 0.034, 0.034, INK)]);
                }
                out.push(bx(-x + 0.18, x - 0.18, h - 0.085, h - 0.035, z - 0.002, z + 0.002, OWN));
            }
        }
        "atrium" => {
            // A round bench about a planted middle.
            out.extend(ring(0.0, 0.0, (r, r), (r * 0.66, r * 0.66), 0.38, 0.45, WOOD));
            out.extend(ring(0.0, 0.0, (r * 0.94, r * 0.94), (r * 0.68, r * 0.68), 0.0, 0.38, OWN));
            out.extend(ring(0.0, 0.0, (r * 0.99, r * 0.99), (r * 0.95, r * 0.95), 0.05, 0.07, LIGHT));
            out.extend(ring(0.0, 0.0, (r * 0.66, r * 0.66), (r * 0.6, r * 0.6), 0.38, 0.62, OWN));
            out.push(cyl(0.0, 0.0, 0.0, 0.58, r * 0.6, r * 0.6, Look::Paint(0x3a2f27, 0.0)));
            out.extend((0..14).map(|i| (i, TAU * i as f64 * 0.382, r * 0.5 * (i as f64 / 14.0).sqrt())).map(|(i, a, q)| ball(q * a.cos(), 0.68, q * a.sin(), 0.2, 0.18, 0.2, [LEAF, Look::Paint(0x3f6b3f, 0.0)][i % 2])));
            out.push(cyl(0.0, 0.0, 0.58, h * 0.72, 0.06, 0.045, WOOD));
            out.extend((0..16).map(|i| { let v: f64 = 1.0 - 2.0 * (i as f64 + 0.5) / 16.0; let (a, q) = (TAU * i as f64 * 0.618, (1.0 - v * v).sqrt()); let s = r * 0.27; ball(r * 0.4 * q * a.cos(), h * 0.82 + h * 0.11 * v, r * 0.4 * q * a.sin(), s, s * 0.9, s, [LEAF, Look::Paint(0x3f6b3f, 0.0)][i % 2]) }));
        }
        "walkway" => {
            // A moving walkway: a belt between glass sides with rails that move too.
            out.push(bx(-x, x, 0.0, h * 0.02, b, f, GALV));
            out.push(bx(-x + 0.3, x - 0.3, h * 0.02, h * 0.035, b + 0.18, f - 0.18, INK));
            out.extend((0..((w - 0.6) / 0.4) as usize).map(|i| -x + 0.3 + 0.4 * i as f64).map(|p| bx(p, p + 0.012, h * 0.035, h * 0.04, b + 0.18, f - 0.18, YELLOW)));
            for s in [-1.0, 1.0] {
                out.push(bx(-x + 0.1, x - 0.1, 0.0, h * 0.14, s * f, s * (f - 0.16), STEEL));
                out.push(bx(-x + 0.3, x - 0.3, h * 0.14, h * 0.94, s * (f - 0.075), s * (f - 0.085), GLASS));
                let mut line = vec![];
                line.extend((0..=8).map(|i| TAU / 2.0 * i as f64 / 8.0).map(|t| [-x + 0.3 - 0.28 * t.sin(), h * 0.56 - h * 0.42 * t.cos(), s * (f - 0.08)]));
                line.extend((0..=8).map(|i| TAU / 2.0 * i as f64 / 8.0).map(|t| [x - 0.3 + 0.28 * t.sin(), h * 0.56 + h * 0.42 * t.cos(), s * (f - 0.08)]));
                out.extend(run(&line, 0.035, INK));
            }
        }
        "glasslift" => {
            // A lift car of glass with its rails, for an atrium.
            let car = 2.4_f64.min(h * 0.5);
            out.extend([-0.5, 0.5].map(|g| bx(g * w - g.signum() * 0.12, g * w - g.signum() * 0.02, 0.0, h, b, b + 0.12, OWN)));
            out.extend((1..((h / 1.5) as usize)).map(|i| bx(-x + 0.05, x - 0.05, 1.5 * i as f64, 1.5 * i as f64 + 0.08, b + 0.02, b + 0.1, OWN)));
            for y in [0.05, car] {
                out.push(bx(-x + 0.05, x - 0.05, y, y + 0.12, b + 0.16, f, OWN));
            }
            out.push(bx(-x + 0.07, x - 0.07, car - 0.012, car, b + 0.2, f - 0.04, LIGHT));
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(s * (x - 0.05), s * (x - 0.06), 0.17, car, b + 0.18, f, GLASS), bx(s * 0.004, s * (x - 0.1), 0.17, car, f - 0.03, f - 0.02, GLASS), bx(s * (x - 0.05), s * (x - 0.1), 0.17, car, f - 0.05, f, METAL)]).collect::<Vec<_>>());
            out.push(bx(-x + 0.06, x - 0.06, 0.17, car, b + 0.17, b + 0.18, GLASS));
            out.push(bar([-x + 0.12, 1.05, b + 0.22], [x - 0.12, 1.05, b + 0.22], 0.018, METAL));
            out.extend([-0.2, 0.2].map(|g| cyl(g, b + 0.22, car + 0.12, h, 0.008, 0.008, INK)));
        }
        "trolley" => {
            let (y0, y1) = (h * 0.45, h * 0.86);
            let n = 9;
            for (z, s) in [(b, 0.8), (f - 0.12, 1.0)] {
                out.extend((0..=n).map(|i| x * s * (2.0 * i as f64 / n as f64 - 1.0)).map(|p| cyl(p, z, y0 + if z < 0.0 { 0.06 } else { 0.0 }, y1, 0.004, 0.004, METAL)));
            }
            for y in [y0 + 0.06, (y0 + y1) / 2.0, y1] {
                out.extend(run(&[[-x, y, f - 0.12], [-x * 0.8, y, b], [x * 0.8, y, b], [x, y, f - 0.12], [-x, y, f - 0.12]], 0.006, METAL));
            }
            out.extend((0..8).map(|i| b + (d - 0.12) * i as f64 / 8.0).map(|z| bar([-x * 0.85, y0 + 0.04, z], [x * 0.85, y0 + 0.04, z], 0.004, METAL)));
            out.push(bar([-x, h, f], [x, h, f], 0.016, OWN));
            out.extend([-1.0, 1.0].iter().flat_map(|s| run(&[[s * x, h, f], [s * x * 0.95, y0, f - 0.14], [s * x * 0.9, 0.14, f - 0.1], [s * x * 0.7, 0.14, b + 0.06], [s * x * 0.7, y0, b + 0.1]], 0.011, METAL)).collect::<Vec<_>>());
            out.extend([(-0.9, f - 0.1), (0.9, f - 0.1), (-0.7, b + 0.06), (0.7, b + 0.06)].map(|(g, z)| bar([g * x - 0.012, 0.06, z], [g * x + 0.012, 0.06, z], 0.06, TYRE)));
        }
        "playground" => {
            // A tower with a roof, a slide to one side, a ladder and a climbing net.
            let deck = h * 0.42;
            let t = (d * 0.42).min(0.75);
            let c = -x * 0.1;
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| cyl(c + i * t, j * t, 0.0, h * 0.8, 0.05, 0.05, BLUE)));
            out.push(bx(c - t, c + t, deck - 0.06, deck, -t, t, OWN));
            out.push((Form::Side(vec![(c - t - 0.15, h * 0.78), (c + t + 0.15, h * 0.78), (c, h)], -t - 0.15, t + 0.15), RED));
            out.extend([-1.0, 1.0].map(|j| bx(c - t, c + t, deck + 0.1, deck + 0.62, j * t, j * (t - 0.03), YELLOW)));
            // The slide, on the right.
            let end = x - 0.35;
            let line: Vec<(f64, f64)> = vec![(c + t, deck), (c + t + 0.2, deck - 0.03), (end - 0.3, 0.24), (end, 0.2)];
            for p in line.windows(2) {
                out.push((Form::Side(vec![p[0], p[1], (p[1].0, p[1].1 - 0.04), (p[0].0, p[0].1 - 0.04)], -0.26, 0.26), YELLOW));
                out.extend([-0.28, 0.25].map(|z| (Form::Side(vec![(p[0].0, p[0].1 + 0.16), (p[1].0, p[1].1 + 0.16), (p[1].0, p[1].1 - 0.04), (p[0].0, p[0].1 - 0.04)], z, z + 0.03), ORANGE)));
            }
            out.push(cyl(end - 0.12, 0.0, 0.0, 0.17, 0.03, 0.03, METAL));
            // The ladder on the left, and a net beside it.
            out.extend([-0.22, 0.22].map(|z| bar([-x + 0.1, 0.0, z], [c - t, deck + 0.5, z], 0.025, GREEN)));
            let steps = 5;
            out.extend((1..=steps).map(|i| i as f64 / (steps + 1) as f64).map(|g| bar([-x + 0.1 + (c - t + x - 0.1) * g, (deck + 0.5) * g, -0.22], [-x + 0.1 + (c - t + x - 0.1) * g, (deck + 0.5) * g, 0.22], 0.02, GREEN)));
            out.extend((0..5).map(|i| c - t + 2.0 * t * i as f64 / 4.0).map(|p| bar([p, 0.02, t + 0.45], [p, deck, t], 0.012, ORANGE)));
            out.extend((1..5).map(|i| i as f64 / 5.0).map(|g| bar([c - t, deck * g, t + 0.45 * (1.0 - g)], [c + t, deck * g, t + 0.45 * (1.0 - g)], 0.012, ORANGE)));
        }
        "swings" => {
            for s in [-1.0, 1.0] {
                out.extend([b, f].map(|z| bar([s * x, 0.0, z], [s * (x - 0.15), h, 0.0], 0.035, OWN)));
                out.push(bar([s * (x - 0.07), h * 0.42, b * 0.58], [s * (x - 0.07), h * 0.42, f * 0.58], 0.022, OWN));
            }
            out.push(bar([-x + 0.12, h, 0.0], [x - 0.12, h, 0.0], 0.04, OWN));
            let n = ((w / 1.4) as usize).max(1);
            for i in 0..n {
                let c = -x + 0.3 + (w - 0.6) * (i as f64 + 0.5) / n as f64;
                out.extend([-0.2, 0.2].map(|g| bar([c + g, h, 0.0], [c + g, 0.45, 0.05], 0.007, METAL)));
                out.push(soft(c - 0.23, c + 0.23, 0.42, 0.46, -0.04, 0.14, 0.03, [RED, BLUE, YELLOW][i % 3]));
            }
        }
        "seesaw" => {
            let y = h * 0.55;
            out.push((Form::Side(vec![(-0.28, 0.0), (0.28, 0.0), (0.06, y), (-0.06, y)], -0.12, 0.12), OWN));
            let tip = h * 0.22;
            out.push((Form::Side(vec![(-x, y - tip), (x, y + tip), (x, y + tip + 0.05), (-x, y - tip + 0.05)], -0.12, 0.12), YELLOW));
            for s in [-1.0, 1.0] {
                let p = s * (x - 0.42);
                let q = y + tip * s * (1.0 - 0.42 / x) + 0.05;
                out.extend([cyl(p, 0.0, q, q + 0.24, 0.016, 0.016, METAL), bar([p, q + 0.24, -0.15], [p, q + 0.24, 0.15], 0.016, METAL), soft(s * (x - 0.16) - 0.13, s * (x - 0.16) + 0.13, y + tip * s * (1.0 - 0.16 / x) + 0.05, y + tip * s * (1.0 - 0.16 / x) + 0.09, -0.14, 0.14, 0.04, RED)]);
            }
        }
        // ---- offices ----
        "benchdesk" => {
            // Desks face to face with a screen between, each with a monitor and a chair.
            let n = k.n("each", 2).max(1);
            let y = 0.73;
            let t = (d * 0.29).min(0.8);
            for s in [-1.0, 1.0] {
                for i in 0..n {
                    let (p, q) = (-x + w * i as f64 / n as f64, -x + w * (i + 1) as f64 / n as f64);
                    out.push(bx(p + 0.004, q - 0.004, y - 0.025, y, s * 0.02, s * t, OWN));
                    out.extend(monitor((p + q) / 2.0, y, s * 0.2, 0.29, s));
                    out.push(bx((p + q) / 2.0 - 0.22, (p + q) / 2.0 + 0.22, y, y + 0.014, s * (t - 0.26), s * (t - 0.12), INK));
                    out.push(bx(q - 0.48, q - 0.08, 0.05, 0.6, s * 0.12, s * (t - 0.12), WHITE));
                    out.extend(piece("f-chair-task", if s > 0.0 { 2 } else { 0 }, (p + q) / 2.0, 0.0, s * (t + 0.2)));
                }
            }
            for i in 0..=n {
                let p = -x + 0.05 + (w - 0.1) * i as f64 / n as f64;
                out.push(bx(p - 0.025, p + 0.025, 0.03, y - 0.025, -t + 0.06, -t + 0.11, METAL));
                out.push(bx(p - 0.025, p + 0.025, 0.03, y - 0.025, t - 0.11, t - 0.06, METAL));
                out.push(bx(p - 0.025, p + 0.025, 0.0, 0.03, -t + 0.02, t - 0.02, METAL));
            }
            out.push(bx(-x + 0.02, x - 0.02, y, h.max(1.1), -0.018, 0.018, THROW));
        }
        "standdesk" => {
            out.push(bx(-x, x, h - 0.028, h, b, f, OWN));
            for s in [-1.0, 1.0] {
                let c = s * (x - 0.22);
                out.extend([bx(c - 0.035, c + 0.035, 0.0, 0.03, b + 0.05, f - 0.05, METAL), bx(c - 0.045, c + 0.045, 0.03, h * 0.6, -0.035, 0.035, METAL), bx(c - 0.035, c + 0.035, h * 0.6, h - 0.028, -0.025, 0.025, STEEL)]);
            }
            out.push(bx(-x + 0.2, x - 0.2, h - 0.07, h - 0.028, -0.03, 0.03, METAL));
            out.extend(monitor(-0.3, h, b + 0.2, 0.29, 1.0));
            out.extend(monitor(0.3, h, b + 0.2, 0.29, 1.0));
            out.push(bx(-0.22, 0.22, h, h + 0.014, 0.06, 0.2, INK));
            out.push(bx(x - 0.16, x - 0.06, h - 0.045, h - 0.028, f - 0.03, f + 0.005, BLACK_GLASS));
        }
        "booth" => {
            // A cabin to phone or meet in: padded walls, a glass front, a table and seats.
            let t = 0.07;
            let big = k.has("meeting");
            out.push(bx(-x, x, 0.0, 0.08, b, f, INK));
            out.push(soft(-x, x, h - 0.1, h, b, f, 0.06, OWN));
            out.push(bx(-x, x, 0.08, h - 0.1, b, b + t, OWN));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - t), 0.08, h - 0.1, b + t, f, OWN)));
            out.extend([-1.0, 1.0].map(|s| bx(s * (x - t), s * (x - t - 0.02), 0.08, h - 0.1, b + t, f - 0.05, THROW)));
            out.push(bx(-x + t, x - t, 0.08, h - 0.1, b + t, b + t + 0.02, THROW));
            out.push(bx(-x + t, x - t, 0.08, h - 0.1, f - 0.03, f - 0.02, GLASS));
            let door = if big { 0.45 } else { x - t };
            out.extend(upright([-door, door, 0.08, h - 0.1], 0.04, f - 0.035, f, INK));
            out.push(bar([door - 0.08, 0.95, f + 0.03], [door - 0.08, 1.25, f + 0.03], 0.011, METAL));
            out.push(bx(-x * 0.5, x * 0.5, h - 0.108, h - 0.1, -d * 0.2, d * 0.2, LIGHT));
            if big {
                for s in [-1.0, 1.0] {
                    out.push(soft((s * (x - t - 0.02)).min(s * (x - t - 0.62)), (s * (x - t - 0.02)).max(s * (x - t - 0.62)), 0.08, 0.45, b + t + 0.03, f - 0.12, 0.05, OWN));
                    out.push(soft((s * (x - t - 0.02)).min(s * (x - t - 0.2)), (s * (x - t - 0.02)).max(s * (x - t - 0.2)), 0.45, 1.0, b + t + 0.03, f - 0.12, 0.05, OWN));
                }
                out.push(soft(-0.32, 0.32, 0.7, 0.73, b + t + 0.02, d * 0.22, 0.05, WOOD));
                out.push(cyl(0.0, -d * 0.1, 0.08, 0.7, 0.04, 0.04, METAL));
                out.push(bx(-0.4, 0.4, 1.1, 1.56, b + t + 0.02, b + t + 0.05, SCREEN));
            } else {
                out.push(bx(-x + t + 0.02, x - t - 0.02, 1.0, 1.03, b + t + 0.02, b + t + 0.36, WOOD));
                out.push(cyl(0.0, 0.08, 0.66, 0.72, 0.17, 0.17, THROW));
                out.push(cyl(0.0, 0.08, 0.08, 0.66, 0.025, 0.025, METAL));
                out.push(cyl(0.0, 0.08, 0.08, 0.1, 0.19, 0.19, METAL));
            }
        }
        "boardroom" => {
            // A long table with chairs round it and a slot for cables.
            let (tx, tz, y) = (x - 0.62, f - 0.62, h.min(0.75));
            let edge: Vec<(f64, f64)> = vec![(-tx, -tz * 0.78), (0.0, -tz), (tx, -tz * 0.78), (tx, tz * 0.78), (0.0, tz), (-tx, tz * 0.78)];
            out.push((Form::Plan(edge, y - 0.045, y), OWN));
            out.push(bx(-tx * 0.7, tx * 0.7, y, y + 0.003, -0.06, 0.06, INK));
            out.extend([-0.55, 0.55].map(|g| bx(g * tx - 0.35_f64.min(tx * 0.2), g * tx + 0.35_f64.min(tx * 0.2), 0.0, y - 0.045, -tz * 0.32, tz * 0.32, OWN)));
            let n = ((2.0 * tx / 0.8) as usize).max(2);
            for i in 0..n {
                let c = -tx + 2.0 * tx * (i as f64 + 0.5) / n as f64;
                out.extend(piece("f-chair-executive", 2, c, 0.0, tz + 0.2));
                out.extend(piece("f-chair-executive", 0, c, 0.0, -tz - 0.2));
            }
            out.extend(piece("f-chair-executive", 1, tx + 0.22, 0.0, 0.0));
            out.extend(piece("f-chair-executive", 3, -tx - 0.22, 0.0, 0.0));
        }
        "highback" => {
            // Two sofas with tall quiet backs, face to face, with a table and a screen.
            let t = 0.08;
            for s in [-1.0, 1.0] {
                out.push(bx(s * x, s * (x - t), 0.05, h, b, f, OWN));
                out.push(bx((s * (x - t)).min(s * (x - 0.75)), (s * (x - t)).max(s * (x - 0.75)), 0.1, 0.44, b + 0.08, f - 0.02, THROW));
                out.push(soft((s * (x - t)).min(s * (x - 0.28)), (s * (x - t)).max(s * (x - 0.28)), 0.44, 0.86, b + 0.08, f - 0.02, 0.05, THROW));
            }
            out.push(bx(-x + t, x - t, 0.05, h, b, b + t, OWN));
            out.push(soft(-0.36, 0.36, 0.7, 0.73, b + 0.1, f - 0.15, 0.05, WOOD));
            out.push(bx(-0.04, 0.04, 0.0, 0.7, -0.04, 0.04, METAL));
            out.push(bx(-0.3, 0.3, 0.0, 0.02, -0.25, 0.25, METAL));
            out.push(bx(-0.46, 0.46, h * 0.62, h * 0.94, b + t, b + t + 0.03, SCREEN));
        }
        "whiteboard" => {
            out.push(bx(-x, x, h * 0.34, h, -0.012, 0.012, WHITE));
            out.extend(upright([-x, x, h * 0.34, h], 0.025, -0.016, 0.016, OWN));
            out.push(bx(-x * 0.8, x * 0.8, h * 0.31, h * 0.32, 0.0, 0.08, OWN));
            out.extend([(-0.3, RED), (-0.15, BLUE), (0.0, GREEN)].map(|(g, look)| bar([g * x, h * 0.32 + 0.01, 0.05], [g * x + 0.12, h * 0.32 + 0.01, 0.05], 0.009, look)));
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(s * (x - 0.02), s * (x - 0.05), 0.07, h * 0.34, -0.015, 0.015, OWN), bx(s * (x - 0.02), s * (x - 0.05), 0.05, 0.08, b, f, OWN), bar([s * (x - 0.05), 0.025, b + 0.03], [s * (x - 0.02), 0.025, b + 0.03], 0.025, TYRE), bar([s * (x - 0.05), 0.025, f - 0.03], [s * (x - 0.02), 0.025, f - 0.03], 0.025, TYRE)]).collect::<Vec<_>>());
            out.extend(run(&[[-x * 0.7, h * 0.55, 0.0125], [-x * 0.45, h * 0.75, 0.0125], [-x * 0.2, h * 0.65, 0.0125], [x * 0.05, h * 0.86, 0.0125]], 0.004, BLUE));
        }
        "coffee" => {
            out.push(bx(-x, x, 0.08, 0.88, b, f - 0.02, OWN));
            out.push(bx(-x + 0.03, x - 0.03, 0.0, 0.08, b + 0.03, f - 0.08, INK));
            out.push(bx(-x, x, 0.88, 0.92, b, f, STONE));
            let n = ((w / 0.6).round() as usize).max(2);
            out.extend((0..n).flat_map(|i| { let (p, q) = (-x + w * i as f64 / n as f64 + 0.003, -x + w * (i + 1) as f64 / n as f64 - 0.003); [bx(p, q, 0.09, 0.87, f - 0.02, f, OWN), bar([q - 0.05, 0.6, f + 0.02], [q - 0.05, 0.78, f + 0.02], 0.006, METAL)] }).collect::<Vec<_>>());
            let c = -x * 0.55;
            out.push(soft(c - 0.2, c + 0.2, 0.92, 1.42, b + 0.06, b + 0.5, 0.03, INK));
            out.push(bx(c - 0.12, c + 0.12, 1.25, 1.38, b + 0.5, b + 0.504, SCREEN));
            out.push(bx(c - 0.12, c + 0.12, 0.96, 1.18, b + 0.46, b + 0.502, GREY));
            out.push(cyl(c, b + 0.52, 0.94, 1.02, 0.036, 0.04, WHITE));
            out.extend((0..3).flat_map(|i| (0..4).map(move |j| (i, j))).map(|(i, j)| cyl(-x * 0.1 + 0.1 * i as f64, b + 0.18, 0.92 + 0.07 * j as f64, 0.98 + 0.07 * j as f64, 0.032, 0.038, WHITE)));
            out.push(bx(x * 0.35, x * 0.85, 0.92, 1.2, b + 0.08, b + 0.46, BLACK_GLASS));
            out.push(bx(-x, x, h - 0.7, h, b, b + 0.34, OWN));
            out.extend((0..n).map(|i| -x + w * i as f64 / n as f64).map(|p| bx(p, p + 0.004, h - 0.7, h, b + 0.34, b + 0.342, INK)));
        }
        "server" => {
            let n = k.n("racks", 1).max(1);
            for i in 0..n {
                let (p, q) = (-x + w * i as f64 / n as f64 + 0.003, -x + w * (i + 1) as f64 / n as f64 - 0.003);
                out.push(bx(p, q, 0.03, h, b, f - 0.05, OWN));
                out.extend(upright([p, q, 0.03, h], 0.03, f - 0.05, f, OWN));
                let units = ((h - 0.2) / 0.09) as usize;
                for j in 0..units {
                    let y = 0.09 + 0.09 * j as f64;
                    out.push(bx(p + 0.035, q - 0.035, y, y + 0.08, f - 0.05, f - 0.03, if (i + j) % 6 == 5 { GREY } else { INK }));
                    out.extend((0..3).map(|g| bx(p + 0.06 + 0.03 * g as f64, p + 0.072 + 0.03 * g as f64, y + 0.05, y + 0.058, f - 0.03, f - 0.028, [GREEN, GREEN, ORANGE][(g + j) % 3])));
                }
                out.push(bx(p + 0.03, q - 0.03, 0.06, h - 0.03, f - 0.012, f - 0.008, Look::Paint(0x6f8088, 82.0)));
                out.push(bx(q - 0.028, q - 0.012, h * 0.45, h * 0.56, f, f + 0.02, METAL));
            }
        }
        "speedgate" => {
            // Lanes between cabinets, each with two glass wings.
            let lanes = k.n("lanes", 2).max(1);
            let t = 0.2_f64.min(w * 0.1);
            let gap = (w - t * (lanes + 1) as f64) / lanes as f64;
            for i in 0..=lanes {
                let p = -x + (t + gap) * i as f64;
                out.push(soft(p, p + t, 0.0, h * 0.94, b, f, 0.06, OWN));
                out.push(soft(p - 0.005, p + t + 0.005, h * 0.94, h * 0.97, b - 0.005, f + 0.005, 0.06, BLACK_GLASS));
                out.push(bx(p + t * 0.3, p + t * 0.7, h * 0.97, h * 0.974, f - 0.3, f - 0.18, GREEN));
                out.push(bx(p + t * 0.25, p + t * 0.75, h * 0.55, h * 0.7, f, f + 0.003, SCREEN));
            }
            for i in 0..lanes {
                let p = -x + (t + gap) * i as f64 + t;
                out.push(bx(p, p + gap * 0.48, h * 0.18, h * 1.2, -0.006, 0.006, GLASS));
                out.push(bx(p + gap * 0.52, p + gap, h * 0.18, h * 1.2, -0.006, 0.006, GLASS));
            }
        }
        "detector" => {
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(s * x, s * (x - 0.07), 0.0, h, b, f, OWN), bx(s * (x + 0.05), s * (x - 0.12), 0.0, 0.03, b - 0.03, f + 0.03, INK), bx(s * (x - 0.02), s * (x - 0.05), 0.3, h - 0.3, f, f + 0.004, GREEN)]).collect::<Vec<_>>());
            out.push(bx(-x, x, h - 0.22, h, b + 0.08, f - 0.08, OWN));
            out.push(bx(-x * 0.5, x * 0.5, h - 0.16, h - 0.06, f - 0.08, f - 0.076, SCREEN));
        }
        "xray" => {
            let (c0, c1, y) = (-x * 0.42, x * 0.42, 0.62);
            out.push(soft(c0, c1, 0.12, h, b, f, 0.05, OWN));
            out.push(bx(-x, x, y, y + 0.06, b + 0.14, f - 0.14, INK));
            out.extend((0..((w * 0.29 / 0.1) as usize)).flat_map(|i| [-1.0, 1.0].map(|s| s * (x - 0.05 - 0.1 * i as f64))).map(|p| bar([p, y + 0.06, b + 0.16], [p, y + 0.06, f - 0.16], 0.022, METAL)));
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(s * (x - 0.05), s * (x - 0.09), 0.0, y, b + 0.16, b + 0.2, METAL), bx(s * (x - 0.05), s * (x - 0.09), 0.0, y, f - 0.2, f - 0.16, METAL)]).collect::<Vec<_>>());
            for s in [c0, c1] {
                let g = s.signum();
                out.extend((0..7).map(|i| b + 0.18 + (d - 0.36) * i as f64 / 7.0).map(|z| bx(s + g * 0.002, s + g * 0.01, y + 0.08, y + 0.55, z, z + (d - 0.36) / 7.0 - 0.006, INK)));
            }
            out.extend([-0.3, 0.3].iter().flat_map(|g| monitor(g * x * 0.6, h, 0.0, 0.2, 1.0)).collect::<Vec<_>>());
            out.push(soft(-x * 0.86, -x * 0.6, y + 0.082, y + 0.32, -0.12, 0.12, 0.03, BLUE));
        }
        "videowall" => {
            let (nx, ny) = (k.n("cols", 3).max(1), k.n("rows", 3).max(1));
            out.push(bx(-x, x, 0.0, h, b, b + d * 0.5, INK));
            for i in 0..nx {
                for j in 0..ny {
                    out.push(bx(-x + w * i as f64 / nx as f64 + 0.003, -x + w * (i + 1) as f64 / nx as f64 - 0.003, h * j as f64 / ny as f64 + 0.003, h * (j + 1) as f64 / ny as f64 - 0.003, b + d * 0.5, f, SCREEN));
                }
            }
            out.extend((0..5).map(|i| -x * 0.6 + w * 0.15 * i as f64).enumerate().map(|(i, p)| bx(p, p + w * 0.08, h * 0.2, h * (0.35 + 0.1 * ((i * 3) % 5) as f64), f, f + 0.003, [BLUE, GREEN, BLUE, ORANGE, GREEN][i])));
        }
        "cassette" => {
            // A ceiling unit that blows four ways: only its face is seen.
            out.push(bx(-x * 0.86, x * 0.86, 0.04, h, b * 0.86, f * 0.86, GALV));
            out.push(soft(-x, x, 0.0, 0.04, b, f, 0.04, OWN));
            out.extend(frame([-x * 0.84, x * 0.84, b * 0.84, f * 0.84], [-x * 0.76, x * 0.76, b * 0.76, f * 0.76], -0.004, 0.0, INK));
            out.extend((0..8).map(|i| -f * 0.56 + d * 0.56 * i as f64 / 8.0).map(|z| bx(-x * 0.6, x * 0.6, -0.004, 0.0, z, z + 0.012, GREY)));
        }
        // ---- plant ----
        "vrf" => {
            let n = k.n("fans", 2).max(1);
            out.push(bx(-x, x, 0.0, 0.08, b + 0.03, f - 0.03, INK));
            out.push(bx(-x, x, 0.08, h - 0.05, b, f, OWN));
            out.extend(slats(-x + 0.05, x - 0.05, f, 0.5, h - 0.15, 24, GREY));
            out.extend([-1.0, 1.0].iter().flat_map(|s| (0..20).map(move |i| 0.5 + (h - 0.65) * i as f64 / 20.0).map(move |y| bx(s * x, s * (x + 0.006), y, y + 0.012, b + 0.05, f - 0.05, GREY))).collect::<Vec<_>>());
            out.extend((0..n).flat_map(|i| top_fan(-x + w * (i as f64 + 0.5) / n as f64, 0.0, h - 0.05, (w / n as f64 * 0.42).min(d * 0.42))).collect::<Vec<_>>());
        }
        "chiller" => {
            // Coils in a V under rows of fans, with the compressors and the pipes at one end.
            out.push(bx(-x, x, 0.1, 0.25, b, f, INK));
            out.extend([-0.85, 0.0, 0.85].map(|g| bx(g * x - 0.1, g * x + 0.1, 0.0, 0.1, b, f, GALV)));
            let n = ((w / 1.15) as usize).max(2);
            for i in 0..n {
                let (p, q) = (-x + w * i as f64 / n as f64, -x + w * (i + 1) as f64 / n as f64);
                let c = (p + q) / 2.0;
                out.extend([(Form::Side(vec![(p + 0.02, h - 0.12), (p + 0.12, h - 0.12), (c, h * 0.42), (c - 0.08, h * 0.42)], b + 0.04, f - 0.04), GREY), (Form::Side(vec![(q - 0.12, h - 0.12), (q - 0.02, h - 0.12), (c + 0.08, h * 0.42), (c, h * 0.42)], b + 0.04, f - 0.04), GREY)]);
                out.extend([-0.25, 0.25].iter().flat_map(|g| top_fan(c, g * d, h - 0.06, (w / n as f64 * 0.42).min(d * 0.22))).collect::<Vec<_>>());
            }
            out.push(bx(-x, x, h - 0.12, h - 0.06, b, f, OWN));
            out.extend([-1.0, 1.0].iter().flat_map(|s| [b, f - 0.06].map(|z| bx(s * x, s * (x - 0.06), 0.25, h - 0.12, z, z + 0.06, OWN))).collect::<Vec<_>>());
            out.extend([-0.5, 0.0].map(|g| bar([g * x, h * 0.26, -d * 0.18], [g * x + x * 0.36, h * 0.26, -d * 0.18], (h * 0.1).min(0.2), CAST_BLUE)));
            out.push(bar([-x * 0.7, h * 0.27, d * 0.2], [x * 0.6, h * 0.27, d * 0.2], (h * 0.11).min(0.24), OWN));
            out.push(bx(x - 0.5, x, 0.25, h - 0.12, b + 0.1, f - 0.1, OWN));
            out.push(bx(x, x + 0.004, h * 0.5, h * 0.68, -0.18, 0.18, SCREEN));
            out.extend([-0.28, 0.28].map(|g| bar([-x - 0.12, h * 0.3, g * d], [-x + 0.3, h * 0.3, g * d], 0.09, BLUE)));
        }
        "coolingtower" => {
            let n = k.n("cells", 1).max(1);
            out.push(bx(-x, x, 0.25, 0.6, b, f, OWN));
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| bx(i * x, i * (x - 0.15), 0.0, 0.25, j * f, j * (f - 0.15), GALV)));
            out.push(bx(-x + 0.03, x - 0.03, 0.6, h * 0.78, b + 0.03, f - 0.03, OWN));
            for z in [b, f - 0.03] {
                out.extend(slats(-x + 0.05, x - 0.05, z, 0.65, h * 0.72, 14, GALV));
            }
            for i in 0..n {
                let c = -x + w * (i as f64 + 0.5) / n as f64;
                let q = (w / n as f64 * 0.42).min(d * 0.42);
                out.extend(ring(c, 0.0, (q, q), (q - 0.04, q - 0.04), h * 0.78, h - 0.04, OWN));
                out.extend(top_fan(c, 0.0, h - 0.08, q - 0.04));
            }
            out.extend([-0.2, 0.2].map(|g| bar([x + 0.012, 0.0, g], [x + 0.03, h * 0.86, g], 0.014, GALV)));
            out.extend((1..((h * 0.85 / 0.3) as usize)).map(|i| 0.3 * i as f64).map(|y| bar([x + 0.02, y, -0.2], [x + 0.02, y, 0.2], 0.011, GALV)));
        }
        "transformer" => {
            // A tank with cooling fins both sides, bushings on top and an oil conservator.
            let (tx, tz) = (x * 0.62, f * 0.5);
            out.extend([-0.5, 0.5].map(|g| bx(-x * 0.8, x * 0.8, 0.0, 0.12, g * d * 0.6 - 0.05, g * d * 0.6 + 0.05, INK)));
            out.push(bx(-tx, tx, 0.12, h * 0.66, -tz, tz, OWN));
            out.push(bx(-tx - 0.03, tx + 0.03, h * 0.66, h * 0.69, -tz - 0.03, tz + 0.03, OWN));
            let n = ((2.0 * tx / 0.09) as usize).max(4);
            out.extend((0..n).map(|i| -tx + 2.0 * tx * (i as f64 + 0.5) / n as f64).flat_map(|p| [-1.0, 1.0].map(|s| bx(p - 0.012, p + 0.012, 0.22, h * 0.6, s * tz, s * f, OWN))).collect::<Vec<_>>());
            for i in 0..3 {
                let p = -tx * 0.6 + tx * 0.6 * i as f64;
                out.extend((0..5).map(|j| cyl(p, -tz * 0.45, h * 0.69 + 0.055 * j as f64, h * 0.69 + 0.055 * j as f64 + 0.04, 0.06 - 0.004 * j as f64, 0.05 - 0.004 * j as f64, Look::Paint(0x7a4434, 0.0))));
                out.push(cyl(p, -tz * 0.45, h * 0.69, h * 0.69 + 0.33, 0.014, 0.014, METAL));
                out.push(cyl(p, tz * 0.45, h * 0.69, h * 0.69 + 0.14, 0.04, 0.03, Look::Paint(0x7a4434, 0.0)));
            }
            let q = (h * 0.09).min(0.17);
            out.push(bar([tx * 0.95, h - q, -f * 0.7], [tx * 0.95, h - q, f * 0.7], q, OWN));
            out.push(bx(tx * 0.9, tx * 0.99, h * 0.69, h - q * 1.8, -0.04, 0.04, OWN));
            out.push(bx(-tx - 0.18, -tx, h * 0.3, h * 0.55, -0.2, 0.2, GREY));
        }
        "panelboard" => {
            let n = ((w / 0.8).round() as usize).max(1);
            out.extend(cabinet_case(x, b, f, h, n, OWN));
            for i in 0..n {
                let c = -x + w * (i as f64 + 0.5) / n as f64;
                out.push(bx(c - 0.16, c + 0.16, h * 0.8, h * 0.88, f, f + 0.004, BLACK_GLASS));
                out.extend([(-0.09, RED), (0.0, YELLOW), (0.09, BLUE)].map(|(g, look)| bar([c + g, h * 0.75, f], [c + g, h * 0.75, f + 0.012], 0.014, look)));
                out.push(bx(c - 0.05, c + 0.05, h * 0.6, h * 0.68, f, f + 0.03, INK));
            }
        }
        "ups" => {
            out.extend(cabinet_case(x, b, f, h, 2, OWN));
            out.push(bx(-x * 0.7, -x * 0.1, h * 0.72, h * 0.86, f, f + 0.004, SCREEN));
            out.extend(slats(x * 0.1, x * 0.85, f, h * 0.55, h * 0.9, 10, INK));
        }
        "tank" => {
            // A water tank made of pressed panels on a steel base.
            out.extend((0..((w / 1.0) as usize + 1)).map(|i| (-x + i as f64).min(x - 0.1)).map(|p| bx(p, p + 0.1, 0.0, 0.2, b, f, GALV)));
            out.push(bx(-x, x, 0.2, h, b, f, OWN));
            let (nx, nz, ny) = ((w.round() as usize).max(1), (d.round() as usize).max(1), ((h - 0.2).round() as usize).max(1));
            let press = |u0: f64, u1: f64, y0: f64, y1: f64| (u0 + 0.12, u1 - 0.12, y0 + 0.12, y1 - 0.12);
            for j in 0..ny {
                let (y0, y1) = (0.2 + (h - 0.2) * j as f64 / ny as f64, 0.2 + (h - 0.2) * (j + 1) as f64 / ny as f64);
                for i in 0..nx {
                    let (p, q, s, t) = press(-x + w * i as f64 / nx as f64, -x + w * (i + 1) as f64 / nx as f64, y0, y1);
                    out.extend([bx(p, q, s, t, f, f + 0.03, OWN), bx(p, q, s, t, b - 0.03, b, OWN)]);
                }
                for i in 0..nz {
                    let (p, q, s, t) = press(b + d * i as f64 / nz as f64, b + d * (i + 1) as f64 / nz as f64, y0, y1);
                    out.extend([bx(x, x + 0.03, s, t, p, q, OWN), bx(-x - 0.03, -x, s, t, p, q, OWN)]);
                }
            }
            out.push(cyl(x * 0.55, b * 0.4, h, h + 0.08, 0.3, 0.3, GALV));
            out.extend([-0.18, 0.18].map(|g| cyl(-x * 0.6 + g, f + 0.08, 0.0, h + 0.3, 0.016, 0.016, GALV)));
            out.extend((1..(((h + 0.2) / 0.3) as usize)).map(|i| 0.3 * i as f64).map(|y| bar([-x * 0.6 - 0.18, y, f + 0.08], [-x * 0.6 + 0.18, y, f + 0.08], 0.012, GALV)));
        }
        "solar" => {
            // Panels in rows on a frame, tilted to the front.
            let (nx, ny) = (((w / 1.05).round() as usize).max(1), k.n("rows", 2).max(1));
            let low = h * 0.2;
            let steps = 6 * ny;
            let at = |g: f64| (f - d * g, low + (h - low) * g);
            for i in 0..nx {
                let (p, q) = (-x + w * i as f64 / nx as f64 + 0.012, -x + w * (i + 1) as f64 / nx as f64 - 0.012);
                for s in 0..steps {
                    let ((z1, y0), (z0, y1)) = (at(s as f64 / steps as f64), at((s + 1) as f64 / steps as f64));
                    let edge = if s % 6 == 5 { 0.015 } else { 0.004 };
                    out.push(bx(p, q, y0, y1 + 0.012, z0 + edge, z1, PV));
                }
            }
            out.extend([-0.8, 0.0, 0.8].iter().flat_map(|g| { let p = g * x; let ((z0, y0), (z1, y1)) = (at(0.08), at(0.92)); vec![bar([p, y0 - 0.03, z0], [p, y1 - 0.03, z1], 0.022, GALV), cyl(p, z0, 0.0, y0 - 0.03, 0.022, 0.022, GALV), cyl(p, z1, 0.0, y1 - 0.03, 0.022, 0.022, GALV), bx(p - 0.12, p + 0.12, 0.0, 0.08, z0 - 0.12, z0 + 0.12, CONCRETE), bx(p - 0.12, p + 0.12, 0.0, 0.08, z1 - 0.12, z1 + 0.12, CONCRETE)] }).collect::<Vec<_>>());
        }
        "camera" => {
            if k.has("dome") {
                out.push(cyl(0.0, 0.0, h * 0.55, h, r, r, OWN));
                out.push(ball(0.0, h * 0.55, 0.0, r * 0.8, h * 0.52, r * 0.8, BLACK_GLASS));
            } else {
                out.push(bx(-0.045, 0.045, h * 0.3, h * 0.95, b, b + 0.015, OWN));
                out.push(bar([0.0, h * 0.65, b + 0.015], [0.0, h * 0.7, b + d * 0.35], 0.014, OWN));
                out.push(bar([0.0, h * 0.75, b + d * 0.25], [0.0, h * 0.55, f - 0.03], x * 0.62, OWN));
                out.push(bar([0.0, h * 0.55, f - 0.03], [0.0, h * 0.545, f - 0.012], x * 0.52, INK));
            }
        }
        "doorphone" => {
            out.push(soft(-x, x, 0.0, h, b, f, 0.005, OWN));
            out.push(bar([0.0, h * 0.84, f], [0.0, h * 0.84, f + 0.004], x * 0.3, BLACK_GLASS));
            out.push(bx(-x * 0.76, x * 0.76, h * 0.42, h * 0.72, f, f + 0.003, SCREEN));
            out.extend((0..12).map(|i| bar([(-0.5 + 0.5 * (i % 3) as f64) * x, h * (0.34 - 0.075 * (i / 3) as f64), f], [(-0.5 + 0.5 * (i % 3) as f64) * x, h * (0.34 - 0.075 * (i / 3) as f64), f + 0.004], x * 0.16, METAL)));
        }
        // ---- estates and streets ----
        "guardhouse" => {
            out.push(bx(-x - 0.1, x + 0.1, 0.0, 0.12, b - 0.1, f + 0.1, CONCRETE));
            for (p0, p1, z0, z1) in [(-x, x, b, b + 0.08), (-x, x, f - 0.08, f)] {
                out.push(bx(p0, p1, 0.12, h * 0.38, z0, z1, OWN));
                out.push(bx(p0 + 0.08, p1 - 0.08, h * 0.38, h * 0.82, (z0 + z1) / 2.0 - 0.005, (z0 + z1) / 2.0 + 0.005, GLASS));
                out.push(bx(p0, p1, h * 0.82, h * 0.88, z0, z1, OWN));
            }
            out.push(bx(-x, -x + 0.08, 0.12, h * 0.38, b + 0.08, f - 0.08, OWN));
            out.push(bx(-x + 0.035, -x + 0.045, h * 0.38, h * 0.82, b + 0.08, f - 0.08, GLASS));
            out.push(bx(x - 0.06, x - 0.02, 0.12, h * 0.82, -0.42_f64.max(b + 0.1), 0.42_f64.min(f - 0.1), WOOD));
            out.push(bx(x - 0.02, x + 0.03, h * 0.4, h * 0.42, 0.26_f64.min(f - 0.2), 0.36_f64.min(f - 0.12), METAL));
            out.extend([(-1.0, b), (1.0, b), (-1.0, f - 0.08), (1.0, f - 0.08)].map(|(i, z)| bx(i * x, i * (x - 0.08), 0.12, h * 0.88, z, z + 0.08, OWN)));
            out.push(bx(-x - 0.25, x + 0.25, h * 0.88, h, b - 0.25, f + 0.25, INK));
            out.push(bx(-x * 0.8, x * 0.8, h * 0.38, h * 0.4, f - 0.5, f - 0.1, WOOD));
        }
        "barrier" => {
            let c = -x + 0.17;
            out.push(soft(c - 0.17, c + 0.17, 0.0, h, b, f, 0.04, OWN));
            out.push(bx(c - 0.1, c + 0.1, h, h + 0.05, -0.05, 0.05, ORANGE));
            let n = ((w - 0.34) / 0.4) as usize;
            out.extend((0..n).map(|i| (c + 0.17 + (w - 0.34) * i as f64 / n as f64, c + 0.17 + (w - 0.34) * (i + 1) as f64 / n as f64, i)).map(|(p, q, i)| bx(p, q, h * 0.84, h * 0.92, f, f + 0.045, if i % 2 == 0 { WHITE } else { RED })));
            out.push(bx(c - 0.17, c + 0.2, h * 0.82, h * 0.94, f, f + 0.05, INK));
            out.push(bx(x - 0.09, x - 0.03, 0.0, h * 0.84, f - 0.01, f + 0.055, METAL));
        }
        "gate" => {
            // A sliding gate of bars between pillars, with a small gate for people.
            let t = 0.35;
            out.extend([-x, x - t].map(|p| bx(p, p + t, 0.0, h, b, f, CONCRETE)));
            out.extend([-x, x - t].map(|p| bx(p - 0.04, p + t + 0.04, h, h + 0.07, b - 0.04, f + 0.04, CONCRETE)));
            out.extend([-x, x - t].map(|p| ball(p + t / 2.0, h + 0.17, 0.0, 0.11, 0.11, 0.11, LIGHT)));
            let small = 1.1_f64.min(w * 0.2);
            let split = x - t - small;
            out.push(bx(split - 0.06, split + 0.06, 0.0, h * 0.92, -0.06, 0.06, OWN));
            for (p, q) in [(-x + t + 0.02, split - 0.07), (split + 0.07, x - t - 0.02)] {
                out.extend(upright([p, q, 0.08, h * 0.9], 0.06, -0.03, 0.03, OWN));
                let n = (((q - p) / 0.12) as usize).max(3);
                out.extend((1..n).map(|i| p + (q - p) * i as f64 / n as f64).map(|c| bx(c - 0.012, c + 0.012, 0.14, h * 0.9 - 0.06, -0.012, 0.012, OWN)));
                out.push(bx(p + 0.06, q - 0.06, h * 0.42, h * 0.48, -0.02, 0.02, OWN));
            }
            out.push(bx(-x + t, x - t, 0.0, 0.02, -0.03, 0.03, METAL));
        }
        "gazebo" => {
            const N: usize = 8;
            let at = |i: usize, q: f64| { let a = TAU * (i as f64 + 0.5) / N as f64; (q * a.cos(), q * a.sin()) };
            out.push((Form::Plan((0..N).map(|i| at(i, r)).collect(), 0.0, 0.15), CONCRETE));
            let eave = h * 0.68;
            for i in 0..N {
                let (p, q) = (at(i, r * 0.9), at(i + 1, r * 0.9));
                out.push(cyl(p.0, p.1, 0.15, eave, 0.05, 0.05, OWN));
                out.push(bar([p.0, eave - 0.04, p.1], [q.0, eave - 0.04, q.1], 0.045, OWN));
                if i != 1 {
                    out.extend([0.3, 0.95].map(|y| bar([p.0, y, p.1], [q.0, y, q.1], 0.025, OWN)));
                    out.extend((1..6).map(|j| j as f64 / 6.0).map(|g| cyl(p.0 + (q.0 - p.0) * g, p.1 + (q.1 - p.1) * g, 0.3, 0.95, 0.012, 0.012, OWN)));
                }
            }
            for j in 0..6 {
                let g = |j: usize| 1.0 - j as f64 / 6.0;
                out.push((Form::Plan((0..N).map(|i| at(i, r * 1.06 * g(j) + 0.02)).collect(), eave + (h - eave) * j as f64 / 6.0, eave + (h - eave) * (j + 1) as f64 / 6.0), Look::Paint(0x8a4b3a, 0.0)));
            }
            out.push(cyl(0.0, 0.0, h, h + 0.25, 0.03, 0.005, METAL));
        }
        "pergola" => {
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| bx(i * (x - 0.15), i * (x - 0.3), 0.0, h - 0.2, j * (f - 0.15), j * (f - 0.3), OWN)));
            out.extend([-1.0, 1.0].map(|j| bx(-x, x, h - 0.2, h - 0.06, j * (f - 0.17), j * (f - 0.26), OWN)));
            let n = ((w / 0.3) as usize).max(4);
            out.extend((0..=n).map(|i| -x + 0.04 + (w - 0.08) * i as f64 / n as f64).map(|p| bx(p - 0.025, p + 0.025, h - 0.1, h, b, f, OWN)));
        }
        "fountain" => {
            let water = Look::Paint(0x7cc0d8, 0.0);
            out.extend(ring(0.0, 0.0, (r, r), (r * 0.88, r * 0.88), 0.0, h * 0.2, OWN));
            out.extend(ring(0.0, 0.0, (r * 1.02, r * 1.02), (r * 0.86, r * 0.86), h * 0.2, h * 0.225, OWN));
            out.push(cyl(0.0, 0.0, 0.0, h * 0.15, r * 0.88, r * 0.88, water));
            out.extend(turned(0.0, 0.0, &[(h * 0.15, r * 0.16), (h * 0.2, r * 0.09), (h * 0.42, r * 0.07), (h * 0.5, r * 0.48), (h * 0.52, r * 0.48)], OWN));
            out.push(cyl(0.0, 0.0, h * 0.52, h * 0.522, r * 0.44, r * 0.44, water));
            out.extend(turned(0.0, 0.0, &[(h * 0.52, r * 0.08), (h * 0.7, r * 0.05), (h * 0.76, r * 0.24), (h * 0.775, r * 0.24)], OWN));
            out.push(cyl(0.0, 0.0, h * 0.775, h, 0.03, 0.008, Look::Paint(0xd3ecf4, 30.0)));
            for i in 0..10 {
                let a = TAU * i as f64 / 10.0;
                let line: Vec<[f64; 3]> = (0..=5).map(|j| j as f64 / 5.0).map(|g| [(r * (0.46 + 0.2 * g)) * a.cos(), h * (0.52 + 0.06 * (TAU / 2.0 * g).sin() - 0.37 * g * g), (r * (0.46 + 0.2 * g)) * a.sin()]).collect();
                out.extend(run(&line, 0.011, Look::Paint(0xd3ecf4, 30.0)));
            }
        }
        "bins" => {
            let looks = [GREEN, BLUE, GREY, RED];
            let n = k.n("bins", 3).clamp(1, 4);
            for i in 0..n {
                let (p, q) = (-x + w * i as f64 / n as f64 + 0.02, -x + w * (i + 1) as f64 / n as f64 - 0.02);
                out.push(soft(p + 0.02, q - 0.02, 0.05, h * 0.8, b + 0.04, f - 0.03, 0.05, looks[i]));
                out.push(soft(p, q, h * 0.8, h * 0.9, b, f, 0.05, looks[i]));
                out.push(soft(p + 0.04, q - 0.04, h * 0.9, h, b + 0.04, f - 0.06, 0.05, INK));
                out.push(bx(p + 0.1, q - 0.1, h * 0.42, h * 0.62, f - 0.03, f - 0.026, WHITE));
                out.extend([p + 0.08, q - 0.08].map(|c| bar([c - 0.02, 0.08, b + 0.08], [c + 0.02, 0.08, b + 0.08], 0.08, TYRE)));
            }
        }
        "busstop" => {
            out.extend([-0.92, 0.0, 0.92].map(|g| bx(g * x - 0.04, g * x + 0.04, 0.0, h - 0.1, b + 0.04, b + 0.12, OWN)));
            out.push((Form::Side(vec![(-x, h - 0.1), (x, h - 0.1), (x, h), (-x, h)], b, f), OWN));
            out.push(bx(-x * 0.9, x * 0.9, 0.25, h - 0.25, b + 0.075, b + 0.085, GLASS));
            out.push(bx(x * 0.9, x * 0.92, 0.25, h - 0.25, b + 0.12, f - 0.4, GLASS));
            out.push(bx(-x * 0.98, -x * 0.86, 0.2, h - 0.2, b + 0.2, f - 0.2, INK));
            out.extend([-1.0, 1.0].map(|s| bx(-x * 0.92 + s * x * 0.06, -x * 0.92 + s * (x * 0.06 + 0.006), 0.3, h - 0.3, b + 0.26, f - 0.26, LIGHT)));
            out.push(bx(-x * 0.6, x * 0.7, 0.43, 0.47, b + 0.2, b + 0.55, WOOD));
            out.extend([-0.5, 0.6].map(|g| bx(g * x - 0.03, g * x + 0.03, 0.0, 0.43, b + 0.25, b + 0.5, METAL)));
        }
        "solarlight" => {
            out.push(cyl(0.0, 0.0, 0.0, 0.04, 0.17, 0.17, CONCRETE));
            out.push(cyl(0.0, 0.0, 0.04, h - 0.25, 0.07, 0.045, OWN));
            out.extend(run(&[[0.0, h - 0.6, 0.0], [0.0, h - 0.4, f * 0.4], [0.0, h - 0.36, f * 0.7]], 0.026, OWN));
            out.push(soft(-0.12, 0.12, h - 0.4, h - 0.33, f * 0.55, f, 0.04, INK));
            out.push(bx(-0.09, 0.09, h - 0.406, h - 0.4, f * 0.6, f * 0.96, LIGHT));
            out.push((Form::Bar([0.0, h - 0.25, 0.0], [0.0, h - 0.12, 0.0], 0.03, 0.03), OWN));
            out.extend((0..6).map(|i| (b * 0.9 + d * 0.13 * i as f64, h - 0.02 - 0.03 * i as f64)).map(|(z, y)| bx(-x, x, y - 0.03, y, z, z + d * 0.13, PV)));
        }
        "hoop" => {
            out.push(bx(-0.3, 0.3, 0.0, 0.3, b, b + 0.7, OWN));
            out.extend(run(&[[0.0, 0.3, b + 0.35], [0.0, h * 0.72, b + 0.35], [0.0, h * 0.86, f - 0.75]], 0.075, OWN));
            out.push(bx(-x, x, h * 0.73, h, f - 0.72, f - 0.68, Look::Paint(0xe9f0f3, 20.0)));
            out.extend(upright([-x, x, h * 0.73, h], 0.05, f - 0.68, f - 0.675, WHITE));
            out.extend(upright([-0.3, 0.3, h * 0.77, h * 0.88], 0.04, f - 0.68, f - 0.674, RED));
            out.extend(ring(0.0, f - 0.3, (0.24, 0.24), (0.225, 0.225), h * 0.77, h * 0.777, ORANGE));
            out.push(bx(-0.05, 0.05, h * 0.765, h * 0.78, f - 0.68, f - 0.53, ORANGE));
            out.extend((0..12).map(|i| TAU * i as f64 / 12.0).map(|a| bar([0.23 * a.cos(), h * 0.77, f - 0.3 + 0.23 * a.sin()], [0.14 * (a + 0.5).cos(), h * 0.65, f - 0.3 + 0.14 * (a + 0.5).sin()], 0.004, WHITE)));
        }
        "court" => {
            // A badminton court with its lines, posts and net.
            out.push(bx(-x, x, 0.0, 0.01, b, f, OWN));
            let line = |x0: f64, x1: f64, z0: f64, z1: f64| bx(x0, x1, 0.01, 0.013, z0, z1, WHITE);
            let (lx, lz) = (w * 0.44, d * 0.42);
            let t = 0.04;
            for z in [-lz, lz, -lz * 0.85, lz * 0.85] { out.push(line(-lx, lx, z - t / 2.0, z + t / 2.0)); }
            for p in [-lx, lx, -lx * 0.886, lx * 0.886, -lx * 0.295, lx * 0.295] { out.push(line(p - t / 2.0, p + t / 2.0, -lz, lz)); }
            for s in [-1.0, 1.0] { out.push(line((s * lx).min(s * lx * 0.295), (s * lx).max(s * lx * 0.295), -t / 2.0, t / 2.0)); }
            out.extend([-1.0, 1.0].map(|s| cyl(0.0, s * lz, 0.01, h, 0.025, 0.025, METAL)));
            out.push(bx(-0.004, 0.004, h * 0.5, h - 0.03, -lz, lz, Look::Paint(0xe6e6e0, 55.0)));
            out.push(bx(-0.008, 0.008, h - 0.06, h, -lz, lz, WHITE));
        }
        "carlift" => {
            // Two cars over each other: a platform on four posts.
            out.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(i, j)| bx(i * x, i * (x - 0.14), 0.0, h, j * f, j * (f - 0.14), OWN)));
            let y = h * 0.62;
            out.extend([-1.0, 1.0].map(|s| bx(s * (x - 0.14), s * (x * 0.3), y, y + 0.08, b + 0.05, f - 0.05, GALV)));
            out.extend([-1.0, 1.0].map(|j| bx(-x, x, y - 0.12, y + 0.02, j * f, j * (f - 0.14), OWN)));
            out.push(bx(x - 0.02, x + 0.08, 1.1, 1.45, f - 0.12, f - 0.02, YELLOW));
        }
        // ---- on wheels ----
        "sportscar" => {
            // Along x, its nose to the right.
            let (tz, y0) = (f * 0.96, h * 0.14);
            let side = |g: f64| vec![(-x, h * 0.42), (-x + w * 0.015, h * 0.62), (-x + w * 0.12, h * 0.68), (-x + w * 0.24, h * 0.72), (x - w * 0.36, h * 0.66), (x - w * 0.14, h * 0.55), (x - w * 0.02, h * 0.42), (x, h * 0.3), (x - w * 0.01, y0), (-x + w * 0.01, y0)].into_iter().map(move |(p, q)| (p, q * g)).collect::<Vec<_>>();
            out.push((Form::Side(side(1.0), -tz * 0.86, tz * 0.86), OWN));
            out.extend([-1.0, 1.0].map(|s| (Form::Side(side(0.97), (s * tz * 0.86).min(s * tz), (s * tz * 0.86).max(s * tz)), OWN)));
            let cabin = vec![(-x + w * 0.2, h * 0.7), (-x + w * 0.36, h * 0.97), (-x + w * 0.5, h), (x - w * 0.4, h * 0.95), (x - w * 0.27, h * 0.64)];
            out.push((Form::Side(cabin, -tz * 0.72, tz * 0.72), BLACK_GLASS));
            out.push((Form::Side(vec![(-x + w * 0.33, h * 0.97), (-x + w * 0.5, h * 1.005), (x - w * 0.42, h * 0.965), (x - w * 0.42, h * 0.935), (-x + w * 0.34, h * 0.93)], -tz * 0.7, tz * 0.7), OWN));
            for p in [-x + w * 0.19, x - w * 0.2] {
                out.extend([-1.0, 1.0].iter().flat_map(|s| wheel(p, s * (tz - 0.09), h * 0.27, 0.24)).collect::<Vec<_>>());
            }
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(x - w * 0.055, x - w * 0.012, h * 0.4, h * 0.45, s * tz * 0.52, s * tz * 0.84, LIGHT), bx(-x - 0.004, -x + 0.01, h * 0.52, h * 0.56, s * tz * 0.2, s * tz * 0.84, RED), bx(-x + w * 0.6, -x + w * 0.63, h * 0.64, h * 0.72, s * tz, s * (tz + 0.1), OWN), bx(-x + w * 0.42, -x + w * 0.47, h * 0.55, h * 0.57, s * tz, s * (tz + 0.012), METAL)]).collect::<Vec<_>>());
            out.push(bx(-x + 0.02, -x + w * 0.06, h * 0.74, h * 0.77, -tz * 0.8, tz * 0.8, INK));
            out.extend([-0.7, 0.7].map(|g| bx(-x + 0.05, -x + 0.12, h * 0.66, h * 0.75, g * tz - 0.02, g * tz + 0.02, INK)));
            out.push(bx(x - w * 0.012, x + 0.004, h * 0.18, h * 0.3, -tz * 0.5, tz * 0.5, INK));
        }
        "bicycle" => {
            let q = h * 0.33;
            let (a, c) = (-x + q, x - q);
            for p in [a, c] {
                out.extend((0..20).map(|i| (TAU * i as f64 / 20.0, TAU * (i + 1) as f64 / 20.0)).map(|(s, t)| bar([p + q * 0.95 * s.cos(), q + q * 0.95 * s.sin(), 0.0], [p + q * 0.95 * t.cos(), q + q * 0.95 * t.sin(), 0.0], 0.016, TYRE)));
                out.extend((0..8).map(|i| TAU * i as f64 / 16.0).map(|s| bar([p - q * 0.93 * s.cos(), q - q * 0.93 * s.sin(), 0.0], [p + q * 0.93 * s.cos(), q + q * 0.93 * s.sin(), 0.0], 0.0018, METAL)));
            }
            let (seat, crank, head) = ([a + w * 0.2, h * 0.8, 0.0], [a + w * 0.27, q * 0.95, 0.0], [c - w * 0.09, h * 0.8, 0.0]);
            out.extend(run(&[[a, q, 0.0], crank, [head[0], h * 0.7, 0.0], [seat[0] + 0.01, h * 0.72, 0.0], [a, q, 0.0]], 0.014, OWN));
            out.push(bar(crank, [seat[0], h * 0.88, 0.0], 0.014, OWN));
            out.extend(run(&[[c, q, 0.0], [head[0], h * 0.7, 0.0], [head[0] - 0.02, h * 0.93, 0.0]], 0.014, OWN));
            out.push(bar([head[0] + 0.02, h * 0.94, -x.min(0.27)], [head[0] + 0.02, h * 0.94, x.min(0.27)], 0.011, INK));
            out.push(ball(seat[0], h * 0.9, 0.0, 0.13, 0.03, 0.065, INK));
            out.push(bar([crank[0], crank[1], -0.02], [crank[0], crank[1], 0.02], 0.09, METAL));
            out.extend([-1.0, 1.0].map(|s| bar([crank[0] + s * 0.02, crank[1], s * 0.05], [crank[0] + s * 0.14, crank[1] - s * 0.08, s * 0.05], 0.009, METAL)));
        }
        "scooter" => {
            let q = h * 0.2;
            for p in [-x + q, x - q] { out.extend(wheel(p, 0.0, q, 0.1)); }
            out.push((Form::Side(vec![(-x + w * 0.03, h * 0.42), (-x + w * 0.12, h * 0.62), (-x + w * 0.48, h * 0.6), (-x + w * 0.5, h * 0.24), (-x + w * 0.24, h * 0.24)], -0.14, 0.14), OWN));
            out.push(bx(-x + w * 0.48, x - w * 0.26, h * 0.2, h * 0.27, -0.16, 0.16, INK));
            out.push((Form::Side(vec![(x - w * 0.28, h * 0.22), (x - w * 0.22, h * 0.24), (x - w * 0.27, h * 0.78), (x - w * 0.33, h * 0.78)], -0.17, 0.17), OWN));
            out.push(soft(-x + w * 0.08, -x + w * 0.5, h * 0.62, h * 0.7, -0.13, 0.13, 0.06, INK));
            out.push(bar([x - q, q, 0.0], [x - w * 0.29, h * 0.84, 0.0], 0.03, METAL));
            out.push(bar([x - w * 0.3, h * 0.88, -f], [x - w * 0.3, h * 0.88, f], 0.014, INK));
            out.push(ball(x - w * 0.27, h * 0.86, 0.0, 0.08, 0.07, 0.1, OWN));
            out.push(bar([x - w * 0.24, h * 0.86, 0.0], [x - w * 0.235, h * 0.86, 0.0], 0.05, LIGHT));
            out.extend([-1.0, 1.0].map(|s| bar([x - w * 0.31, h * 0.88, s * f * 0.7], [x - w * 0.34, h * 0.99, s * f * 0.85], 0.006, METAL)));
            out.push(ball(x - q, q * 1.5, 0.0, q * 1.1, q * 0.75, 0.08, OWN));
        }
        "bus" => {
            let tz = f - 0.02;
            out.push(soft(-x, x, h * 0.13, h * 0.95, -tz, tz, 0.18, OWN));
            out.push(soft(-x + 0.1, x - 0.1, h * 0.95, h, -tz + 0.12, tz - 0.12, 0.2, WHITE));
            let n = ((w / 1.5) as usize).max(3);
            for s in [-1.0, 1.0] {
                out.extend((0..n).map(|i| (-x + 0.35 + (w - 0.7) * i as f64 / n as f64 + 0.04, -x + 0.35 + (w - 0.7) * (i + 1) as f64 / n as f64 - 0.04)).map(|(p, q)| bx(p, q, h * 0.46, h * 0.82, s * tz, s * (tz + 0.008), BLACK_GLASS)));
            }
            out.extend([0.12, 0.62].map(|g| bx(-x + w * g, -x + w * g + 1.1_f64.min(w * 0.12), h * 0.15, h * 0.82, tz, tz + 0.012, BLACK_GLASS)));
            out.push(bx(x - 0.02, x + 0.008, h * 0.4, h * 0.84, -tz + 0.2, tz - 0.2, BLACK_GLASS));
            out.push(bx(x - 0.02, x + 0.01, h * 0.85, h * 0.93, -tz * 0.6, tz * 0.6, ORANGE));
            out.extend([-1.0, 1.0].iter().flat_map(|s| vec![bx(x - 0.02, x + 0.008, h * 0.22, h * 0.28, s * tz * 0.6, s * tz * 0.86, LIGHT), bx(-x - 0.008, -x + 0.02, h * 0.25, h * 0.33, s * tz * 0.7, s * tz * 0.86, RED)]).collect::<Vec<_>>());
            for p in [-x + w * 0.24, x - w * 0.2] {
                out.extend([-1.0, 1.0].iter().flat_map(|s| wheel(p, s * (tz - 0.12), h * 0.16, 0.28)).collect::<Vec<_>>());
            }
        }
        _ => {}
    }
    out
}
const CAST_BLUE: Look = Look::Paint(0x3b5872, 0.0);
