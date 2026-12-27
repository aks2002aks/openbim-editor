//! One fitted kitchen system, of our own design: flat fronts without handles, dark channels to pull them by, a thin
//! stone worktop, and everything built in. A wider piece gets more doors and drawers, never stretched ones. Fronts
//! are in the piece's own material, and the stone in its second.

use super::home::*;
use super::kitchen::{oven, pull_out_tap};
use super::*;

/// The stone where no second material is given.
const SLAB: Look = Look::Second(0xe8e4dc);
const TOP: f64 = 0.02;
const PLINTH: f64 = 0.1;
/// The channel under a worktop or beside a tall door, where fingers go.
const GRIP: f64 = 0.03;
const FRONT: f64 = 0.02;
/// The gap between two fronts.
const GAP: f64 = 0.003;
/// How wide a hob and a sink unit are.
const UNIT: f64 = 0.6;

#[derive(Clone, Copy, PartialEq)]
enum Holds {
    Drawers,
    Hob,
    Sink,
}

/// A length from the left end as a place in the piece's axes, kept far enough from both ends for something so wide.
fn from_left(at: Option<f64>, w: f64, wide: f64) -> Option<f64> {
    let room = (w - wide).max(0.0) / 2.0;
    at.filter(|v| v.is_finite()).map(|v| (v - w / 2.0).clamp(-room, room))
}

/// A run divided into units: one under the hob, one under the sink, and equal ones in what is left.
fn units(w: f64, hob: Option<f64>, sink: Option<f64>) -> Vec<(f64, f64, Holds)> {
    let x = w / 2.0;
    let mut fixed: Vec<(f64, Holds)> = [(hob, Holds::Hob), (sink, Holds::Sink)].into_iter().filter_map(|(at, what)| Some((at?, what))).collect();
    fixed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut spans: Vec<(f64, f64, Holds)> = fixed.iter().map(|(at, what)| ((at - UNIT / 2.0).max(-x), (at + UNIT / 2.0).min(x), *what)).collect();
    // A hob and a sink closer than their units are wide share what is between them.
    if spans.len() == 2 && spans[0].1 > spans[1].0 {
        let middle = (fixed[0].0 + fixed[1].0) / 2.0;
        (spans[0].1, spans[1].0) = (middle, middle);
    }
    // What is left too narrow for a unit of its own goes to its neighbour.
    let mut out: Vec<(f64, f64, Holds)> = vec![];
    let mut from = -x;
    for i in 0..=spans.len() {
        let to = spans.get(i).map_or(x, |s| s.0);
        let gap = to - from;
        if gap > 0.2 || spans.is_empty() {
            let n = (gap / 0.62).ceil().max(1.0) as usize;
            out.extend((0..n).map(|j| (from + gap * j as f64 / n as f64, from + gap * (j + 1) as f64 / n as f64, Holds::Drawers)));
        } else if gap > 0.0 {
            match spans.get_mut(i) {
                Some(next) => next.0 = from,
                None => out.last_mut().expect("a span came before").1 = to,
            }
        }
        if let Some(s) = spans.get(i) {
            out.push(*s);
            from = s.1;
        }
    }
    out
}

/// A hob lying flush in the stone: dark glass with thin rings, and a slot down its middle where it draws the air down.
fn flush_hob(c: f64, z: f64, w: f64, d: f64, y: f64, downdraft: bool) -> Parts {
    let mut out = vec![soft(c - w / 2.0, c + w / 2.0, y, y + 0.002, z - d / 2.0, z + d / 2.0, 0.008, BLACK_GLASS)];
    let r = (w * 0.15).min(d * 0.18);
    for (i, j) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        out.push(cyl(c + i * w * 0.29, z + j * d * 0.22, y + 0.002, y + 0.0026, r, r, GREY));
        out.push(cyl(c + i * w * 0.29, z + j * d * 0.22, y + 0.002, y + 0.0032, r - 0.003, r - 0.003, BLACK_GLASS));
    }
    if downdraft {
        out.push(bx(c - 0.045, c + 0.045, y + 0.002, y + 0.004, z - d * 0.4, z + d * 0.34, INK));
        out.extend((0..9).map(|i| z - d * 0.38 + d * 0.7 * i as f64 / 8.0).map(|p| bx(c - 0.04, c + 0.04, y + 0.004, y + 0.006, p - 0.004, p + 0.004, METAL)));
    }
    out.push(bx(c - 0.08, c + 0.08, y + 0.002, y + 0.003, z + d * 0.42, z + d * 0.44, FLAME));
    out
}

/// Base units with their stone on top, between `b` and `f`: the stone may reach further forward, to `edge`.
fn base(w: f64, h: f64, b: f64, f: f64, edge: f64, hob: Option<f64>, sink: Option<f64>, words: &Words) -> Parts {
    let x = w / 2.0;
    let under = h - TOP;
    let head = under - GRIP;
    let mut out = vec![];
    let (sw, sd) = (0.5_f64.min(w * 0.8), 0.4_f64.min((f - b) * 0.66));
    // The bowl sits a little forward, with the tap behind it.
    let sz = (b + f) / 2.0 + 0.035;
    match sink {
        Some(c) => {
            out.extend(top_with_hole([-x, x, b, edge], c, sz, sw, sd, false, under, h, SLAB));
            out.extend(bowl(c, sz, sw + 0.02, sd + 0.02, under, 0.2, false, STEEL));
            out.push(cyl(c, sz, under - 0.19, under - 0.185, 0.045, 0.045, GREY));
            out.extend(pull_out_tap(c, b + 0.05, h));
        }
        None => out.push(bx(-x, x, under, h, b, edge, SLAB)),
    }
    let all = units(w, hob, sink);
    out.push(bx(-x, x, 0.0, PLINTH, b, f - 0.06, INK));
    // The back of the channel, and the sides that close the run.
    out.push(bx(-x + 0.018, x - 0.018, head - 0.03, under, f - 0.05, f - 0.045, INK));
    out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - 0.018), PLINTH, under, b, f - FRONT, OWN)));
    for (i, &(x0, x1, holds)) in all.iter().enumerate() {
        let inner = (x0.max(-x + 0.018), x1.min(x - 0.018));
        // Under a sink the body stops below the bowl.
        let top = if holds == Holds::Sink { under - 0.22 } else { head - 0.03 };
        out.push(bx(inner.0, inner.1, PLINTH, top, b, f - FRONT - 0.002, INK));
        let (p, q) = (x0 + GAP / 2.0, x1 - GAP / 2.0);
        let front = |y0: f64, y1: f64| bx(p, q, y0, y1, f - FRONT, f, OWN);
        let tall = head - PLINTH;
        // An oven goes under the hob, or without a hob in the middle of the run.
        let baked = words.has("oven") && q - p > 0.5 && if hob.is_some() { holds == Holds::Hob } else { holds == Holds::Drawers && i == all.iter().position(|u| u.2 == Holds::Drawers && u.1 >= 0.0).unwrap_or(0) };
        if baked {
            let (c, y1) = ((p + q) / 2.0, head);
            let y0 = (y1 - 0.595).max(PLINTH);
            out.extend(oven(c - 0.297_f64.min((q - p) / 2.0), c + 0.297_f64.min((q - p) / 2.0), y0, y1, f - FRONT));
            if y0 - PLINTH > 0.03 {
                out.push(front(PLINTH, y0 - GAP));
            }
            for (l, r) in [(p, c - 0.3), (c + 0.3, q)] {
                if r - l > 0.004 {
                    out.push(bx(l, r, y0, y1, f - FRONT, f, OWN));
                }
            }
        } else if holds == Holds::Sink {
            // A pair of doors, or one if it is narrow.
            let n = if q - p > 0.5 { 2 } else { 1 };
            out.extend((0..n).map(|j| (p + (q - p + GAP) * j as f64 / n as f64, p + (q - p + GAP) * (j + 1) as f64 / n as f64 - GAP)).map(|(l, r)| bx(l, r, PLINTH, head, f - FRONT, f, OWN)));
        } else {
            // Two deep drawers with a channel between them.
            out.push(front(PLINTH, PLINTH + tall * 0.48));
            out.push(front(PLINTH + tall * 0.48 + GRIP * 0.8, head));
        }
    }
    if let Some(c) = hob {
        out.extend(flush_hob(c, (b + f) / 2.0 + 0.01, 0.58_f64.min(w * 0.9), 0.5_f64.min((f - b) * 0.84), h, words.has("downdraft")));
    }
    out
}

/// A strip of light in a thin metal rail, shining down.
fn strip(x0: f64, x1: f64, y: f64, z: f64) -> Parts {
    vec![bx(x0, x1, y, y + 0.008, z - 0.009, z + 0.009, METAL), bx(x0 + 0.005, x1 - 0.005, y - 0.003, y, z - 0.006, z + 0.006, LIGHT)]
}

pub(super) fn fitted(k: &Words, w: f64, d: f64, h: f64, hob: Option<f64>, sink: Option<f64>) -> Parts {
    let (x, b, f) = (w / 2.0, -d / 2.0, d / 2.0);
    let across = |n: usize, i: usize| (-x + w * i as f64 / n as f64 + GAP / 2.0, -x + w * (i + 1) as f64 / n as f64 - GAP / 2.0);
    let mut out = vec![];
    match k.get("is").unwrap_or("") {
        "base" => out.extend(base(w, h, b, f - 0.005, f, from_left(hob, w, UNIT), from_left(sink, w, UNIT), k)),
        "island" => {
            // Stone over the top and down both ends; drawers behind, and knees under the stone in front.
            let t = 0.03;
            let over = (d * 0.3).clamp(0.2, 0.35);
            let inside = w - 2.0 * t;
            let shift = |at: Option<f64>| from_left(at.map(|v| v - t), inside, UNIT);
            // The drawers face the cook, at the back: built facing front, then turned round.
            let made = base(inside, h, -(d - over) / 2.0, (d - over) / 2.0, (d - over) / 2.0, shift(hob).map(|v| -v), shift(sink).map(|v| -v), k);
            out.extend(placed(made, 2, 0.0, 0.0, -over / 2.0));
            let front = f - over;
            out.push(bx(-x + t, x - t, h - TOP, h, front, f, SLAB));
            out.extend([-1.0, 1.0].map(|s| bx(s * x, s * (x - t), 0.0, h, b, f, SLAB)));
            out.push(bx(-x + t, x - t, h - 0.05, h - TOP, f - 0.02, f, SLAB));
            // A flat back in the fronts' material, with light on it and on the floor.
            out.push(bx(-x + t, x - t, PLINTH, h - TOP, front, front + 0.018, OWN));
            out.extend(strip(-x + t, x - t, h - TOP - 0.008, front + 0.035));
            out.push(bx(-x + t, x - t, PLINTH - 0.012, PLINTH - 0.006, front - 0.05, front - 0.04, LIGHT));
        }
        "bar" => {
            // Joined to a worktop at its left end, standing on its own stone at its right.
            out.push(bx(-x, x, h - 0.04, h, b, f, OWN));
            out.push(bx(x - 0.04, x, 0.0, h - 0.04, b, f, OWN));
            out.push(bx(-x, -x + 0.006, h - 0.24, h - 0.04, b + 0.08, f - 0.08, METAL));
            out.push(bx(-x, -x + 0.25, h - 0.046, h - 0.04, b + 0.08, f - 0.08, METAL));
            out.extend(strip(-x + 0.26, x - 0.05, h - 0.048, 0.0));
        }
        "splash" => {
            out.push(bx(-x, x, 0.0, h, b, f, OWN));
            out.extend(strip(-x, x, h - 0.008, f + 0.009));
        }
        "wall" => {
            let n = (w / 0.62).ceil().max(1.0) as usize;
            let under = 0.02;
            if k.has("glass") {
                // Smoked glass in thin black frames, with lit shelves behind.
                out.extend([bx(-x, -x + 0.018, 0.0, h, b, f - FRONT, OWN), bx(x - 0.018, x, 0.0, h, b, f - FRONT, OWN), bx(-x + 0.018, x - 0.018, h - 0.018, h, b, f - FRONT, OWN), bx(-x + 0.018, x - 0.018, 0.0, 0.018, b, f - FRONT, OWN), bx(-x + 0.018, x - 0.018, 0.018, h - 0.018, b, b + 0.01, OWN)]);
                let shelves = ((h / 0.32).round() as usize).max(2);
                for i in 0..shelves {
                    let y = 0.018 + (h - 0.036) * i as f64 / shelves as f64;
                    if i > 0 {
                        out.push(bx(-x + 0.018, x - 0.018, y - 0.006, y, b + 0.01, f - FRONT - 0.03, GLASS));
                    }
                    out.push(bx(-x + 0.02, x - 0.02, y + (h - 0.036) / shelves as f64 - 0.016, y + (h - 0.036) / shelves as f64 - 0.008, b + 0.012, b + 0.022, LIGHT));
                    let m = ((w / 0.16) as usize).max(2);
                    for j in 0..m {
                        let c = -x + 0.04 + (w - 0.08) * (j as f64 + 0.5) / m as f64;
                        if (i + j / 2) % 2 == 0 {
                            out.extend(turned(c, 0.0, &[(y, 0.026), (y + 0.004, 0.004), (y + 0.07, 0.004), (y + 0.09, 0.03), (y + 0.15, 0.026)], GLASS));
                        } else {
                            out.extend((0..4).map(|s| y + s as f64 * 0.013).map(|p| cyl(c, 0.0, p, p + 0.01, 0.045, 0.065, WHITE)));
                        }
                    }
                }
                for i in 0..n {
                    let (p, q) = across(n, i);
                    out.extend(upright([p, q, 0.0, h], 0.018, f - FRONT, f, INK));
                    out.push(bx(p + 0.018, q - 0.018, 0.018, h - 0.018, f - 0.012, f - 0.008, GLASS));
                }
            } else {
                out.push(bx(-x, x, 0.0, h, b, f - FRONT - 0.002, OWN));
                // The doors reach a little below the body: that is what opens them.
                out.extend((0..n).map(|i| across(n, i)).map(|(p, q)| bx(p, q, -under, h, f - FRONT, f, OWN)));
            }
            let z = b + 0.06;
            match from_left(hob, w, 0.56) {
                Some(c) => {
                    // The extractor: a flush steel plate with two filters and lights, seen only from below.
                    out.push(bx(c - 0.27, c + 0.27, -0.008, 0.0, b + 0.05, f - FRONT - 0.03, STEEL));
                    out.extend([-0.12, 0.12].map(|g| bx(c + g - 0.1, c + g + 0.1, -0.011, -0.008, b + 0.09, f - FRONT - 0.07, GREY)));
                    for (p, q) in [(-x + 0.01, c - 0.28), (c + 0.28, x - 0.01)] {
                        if q - p > 0.05 {
                            out.extend(strip(p, q, -0.008, z));
                        }
                    }
                    out.push(bx(c - 0.24, c + 0.24, -0.011, -0.008, b + 0.06, b + 0.075, LIGHT));
                }
                None => out.extend(strip(-x + 0.01, x - 0.01, -0.008, z)),
            }
        }
        "tall" => {
            let kind = k.get("for").unwrap_or("pantry");
            out.push(bx(-x, x, PLINTH, h, b, f - FRONT - 0.002, OWN));
            out.push(bx(-x, x, 0.0, PLINTH, b, f - 0.06, INK));
            let front = |x0: f64, x1: f64, y0: f64, y1: f64| bx(x0, x1, y0, y1, f - FRONT, f, OWN);
            let dark = |x0: f64, x1: f64, y0: f64, y1: f64| bx(x0, x1, y0, y1, f - FRONT - 0.002, f - FRONT, INK);
            match kind {
                "fridge" => {
                    // A freezer below and the fridge above, behind two pairs of panels where it is wide.
                    let split = PLINTH + (h - PLINTH) * 0.34;
                    let n = if w > 0.75 { 2 } else { 1 };
                    out.push(dark(-x, x, split - 0.02, split + 0.02));
                    if n == 2 {
                        out.push(dark(-0.02, 0.02, PLINTH, h));
                    }
                    for (y0, y1) in [(PLINTH, split - GRIP / 2.0), (split + GRIP / 2.0, h)] {
                        out.extend((0..n).map(|i| across(n, i)).map(|(p, q)| {
                            // Where two doors meet there is a channel to pull them by.
                            let (p, q) = if n == 2 { (if p > -0.01 { p + 0.011 } else { p }, if q < 0.01 { q - 0.011 } else { q }) } else { (p, q) };
                            front(p, q, y0, y1)
                        }));
                    }
                    out.extend((0..((w - 0.12) / 0.03) as usize).map(|i| -x + 0.06 + 0.03 * i as f64).map(|c| bx(c, c + 0.016, 0.03, 0.07, f - 0.06, f - 0.057, GREY)));
                }
                "oven" => {
                    let half = 0.297_f64.min(x - 0.002);
                    let (o0, o1) = (0.72, 0.72 + 0.595);
                    let up = if k.has("coffee") { 0.455 } else { 0.38 };
                    let m1 = o1 + GAP + up;
                    out.push(dark(-x, x, PLINTH, h));
                    out.push(front(-x + GAP / 2.0, x - GAP / 2.0, PLINTH, PLINTH + 0.29));
                    out.push(front(-x + GAP / 2.0, x - GAP / 2.0, PLINTH + 0.29 + GRIP * 0.8, o0 - GRIP * 0.8));
                    out.extend(oven(-half, half, o0, o1, f - FRONT));
                    let (y0, z) = (o1 + GAP, f - FRONT);
                    out.push(bx(-half, half, y0, m1, z, z + 0.018, STEEL));
                    if k.has("coffee") {
                        out.push(bx(-half + 0.03, half - 0.03, m1 - 0.13, m1 - 0.03, z + 0.018, z + 0.021, BLACK_GLASS));
                        out.push(bx(-half * 0.6, half * 0.6, y0 + 0.04, m1 - 0.15, z + 0.018, z + 0.02, INK));
                        out.push(bx(-0.045, 0.045, m1 - 0.22, m1 - 0.15, z + 0.02, z + 0.06, METAL));
                        out.push(bx(-0.1, 0.1, y0 + 0.028, y0 + 0.04, z + 0.018, z + 0.09, METAL));
                        out.extend(turned(0.0, z + 0.055, &[(y0 + 0.04, 0.02), (y0 + 0.06, 0.03), (y0 + 0.1, 0.033)], WHITE));
                    } else {
                        out.push(bx(-half + 0.02, half - 0.13, y0 + 0.03, m1 - 0.03, z + 0.018, z + 0.022, BLACK_GLASS));
                        out.push(bx(half - 0.11, half - 0.02, y0 + 0.03, m1 - 0.03, z + 0.018, z + 0.021, INK));
                        out.push(bar([half - 0.12, y0 + 0.05, z + 0.045], [half - 0.12, m1 - 0.05, z + 0.045], 0.007, METAL));
                        out.push(bx(half - 0.095, half - 0.035, m1 - 0.09, m1 - 0.06, z + 0.021, z + 0.022, LIGHT));
                    }
                    if h - m1 > 0.06 {
                        out.push(front(-x + GAP / 2.0, x - GAP / 2.0, m1 + GAP, h));
                    }
                    // Strips beside the oven where the unit is wider than it.
                    if x - half > 0.006 {
                        out.extend([-1.0, 1.0].map(|s| front((s * (half + 0.002)).min(s * (x - GAP / 2.0)), (s * (half + 0.002)).max(s * (x - GAP / 2.0)), o0, m1)));
                    }
                }
                "laundry" => {
                    // Louvres above and below let the machine breathe; full-height doors hide it.
                    let n = if w > 0.75 { 2 } else { 1 };
                    out.push(dark(-x, x, PLINTH, h));
                    for i in 0..n {
                        let (p, q) = across(n, i);
                        out.push(front(p, q, PLINTH, h - 0.12));
                        out.extend((0..4).map(|j| h - 0.11 + 0.028 * j as f64).map(|y| front(p, q, y, y + 0.02)));
                    }
                    out.push(bx(x - 0.024, x - GAP / 2.0, 0.85, 1.25, f, f + 0.0015, INK));
                }
                _ => {
                    // One tall front that pulls out, with a channel down its side.
                    out.push(dark(-x, x, PLINTH, h));
                    out.push(front(-x + GAP / 2.0, x - 0.026, PLINTH, h));
                }
            }
        }
        "filler" => out.push(bx(-x, x, 0.0, h, b, f, OWN)),
        "pendant" => {
            // A slim line of light on two thin wires; its height is from the light to the ceiling.
            out.push(bx(-x, x, 0.003, 0.03, b, f, OWN));
            out.push(bx(-x + 0.01, x - 0.01, 0.0, 0.003, b + 0.004, f - 0.004, LIGHT));
            out.extend([-1.0, 1.0].map(|s| bar([s * x * 0.8, 0.03, 0.0], [s * x * 0.8, h - 0.02, 0.0], 0.0015, INK)));
            out.push(bx(-x * 0.86, x * 0.86, h - 0.02, h, -0.02, 0.02, OWN));
        }
        "stool" => {
            // A low-backed shell on a slim metal frame of four legs, with a rest for the feet.
            let seat = (h * 0.76).min(0.68);
            let (foot, top) = ((x * 0.92, f * 0.92), (x * 0.62, f * 0.62));
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            out.extend(corners.map(|(i, j)| bar([i * foot.0, 0.0, j * foot.1], [i * top.0, seat - 0.05, j * top.1], 0.009, INK)));
            let g = 0.32;
            let at = |(i, j): (f64, f64)| [i * (foot.0 + (top.0 - foot.0) * g), (seat - 0.05) * g, j * (foot.1 + (top.1 - foot.1) * g)];
            out.extend((0..4).map(|n| bar(at(corners[n]), at(corners[(n + 1) % 4]), 0.007, INK)));
            out.push(soft(-x * 0.92, x * 0.92, seat - 0.05, seat, b * 0.9, f * 0.92, 0.09, OWN));
            let r = x * 0.95;
            out.push(sector(0.0, 0.0, r - 0.04, r, TAU * 0.55, TAU * 0.95, seat - 0.02, h, OWN));
        }
        "tap" => out.extend(pull_out_tap(0.0, b + 0.03, 0.0).into_iter().map(|(form, look)| (form, if look == METAL { OWN } else { look }))),
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_filled_with_units_and_none_is_stretched() {
        for mm in (400..4200).step_by(50) {
            let w = mm as f64 / 1000.0;
            for (hob, sink) in [(None, None), (Some(0.5), None), (None, Some(w)), (Some(0.4), Some(1.2)), (Some(1.0), Some(1.1)), (Some(-3.0), Some(f64::NAN))] {
                let all = units(w, from_left(hob, w, UNIT), from_left(sink, w, UNIT));
                assert!((all[0].0 + w / 2.0).abs() < 1e-9 && (all.last().unwrap().1 - w / 2.0).abs() < 1e-9, "{w} {all:?}", all = all.len());
                assert!(all.windows(2).all(|p| (p[0].1 - p[1].0).abs() < 1e-9), "{w}: no gaps between units");
                assert!(all.iter().all(|u| u.1 > u.0 && u.1 - u.0 < 1.01), "{w}: {:?}", all.iter().map(|u| u.1 - u.0).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn a_hob_and_a_sink_come_only_when_asked_for_and_where() {
        let glass = |hob, sink| fitted_parts("k-fit-base", 2.4, 0.62, 0.92, hob, sink).iter().filter(|(form, look)| *look == BLACK_GLASS && matches!(form, Form::Plan(..))).count();
        assert_eq!((glass(None, None), glass(Some(0.5), None), glass(None, Some(0.5))), (0, 1, 0));
        let steel = |sink| fitted_parts("k-fit-base", 2.4, 0.62, 0.92, None, sink).into_iter().filter(|(_, look)| *look == STEEL).map(|(form, _)| form).collect::<Vec<_>>();
        assert!(steel(None).is_empty());
        // 1.8 m from the left end of a run of 2.4 m is 0.6 m right of its middle.
        let xs: Vec<f64> = steel(Some(1.8)).iter().filter_map(|form| if let Form::Box(b) = form { Some([b[0], b[1]]) } else { None }).flatten().collect();
        let (lo, hi) = xs.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(((lo + hi) / 2.0 - 0.6).abs() < 1e-9);
    }
}
