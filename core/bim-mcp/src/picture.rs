//! A picture of the model for an AI client, so that it can look at what it drew without opening the editor.
//!
//! Triangles from the core's own 3D scene, drawn from far off without perspective, with a depth for each dot.

use bim_core::mesh::Scene;

/// Where the model is looked at from.
#[derive(Clone, Copy, PartialEq)]
pub enum From {
    /// From above, one side in front: degrees round the building (0 from the south, 90 from the east).
    Corner(f64),
    /// Level with the building, seen from that side.
    Side(f64),
    /// Straight down: a plan, with x to the right and y down the page.
    Top,
}

pub struct Shot {
    pub width: usize,
    pub height: usize,
    /// How many metres one dot of the picture covers.
    pub metres: f64,
    /// The plan position in the middle of the picture, for a plan.
    pub centre: [f64; 2],
    pub png: Vec<u8>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The colour of an element that has no material of its own.
fn tone(role: &str) -> u32 {
    match role {
        "wall" => 0xe6e2da,
        "door" => 0x9a6a3f,
        "glass" => 0x7fb4d8,
        "floor" => 0xcfcabb,
        "roof" => 0xa9604a,
        "ceiling" => 0xf2efe8,
        _ => 0xb4b9bc,
    }
}

/// Draw the scene's elements for which `show` holds. None when there is nothing to see.
pub fn draw(scene: &Scene, from: From, width: usize, height: usize, show: impl Fn(&bim_core::mesh::Item) -> bool) -> Option<Shot> {
    // Three directions: to the right of the picture, up it, and towards the eye.
    let (right, up, eye) = match from {
        From::Top => ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        From::Corner(turn) | From::Side(turn) => {
            let (s, c) = turn.to_radians().sin_cos();
            let (ls, lc) = if matches!(from, From::Side(_)) { (0.0, 1.0) } else { 32f64.to_radians().sin_cos() };
            ([c, 0.0, -s], [-s * ls, lc, -c * ls], [s * lc, ls, c * lc])
        }
    };
    let items: Vec<_> = scene.items.iter().filter(|i| show(i)).collect();
    let vertex = |i: usize| [f64::from(scene.positions[i * 3]), f64::from(scene.positions[i * 3 + 1]), f64::from(scene.positions[i * 3 + 2])];
    let flat = |p: [f64; 3]| [dot(p, right), dot(p, up), dot(p, eye)];
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for item in &items {
        for i in item.start..item.start + item.count {
            let q = flat(vertex(i));
            for k in 0..2 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    // Drawn twice as large and then halved, which smooths the edges.
    let (w, h) = (width * 2, height * 2);
    let metres = ((hi[0] - lo[0]) / (w as f64 * 0.94)).max((hi[1] - lo[1]) / (h as f64 * 0.94)).max(1e-4);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let place = |q: [f64; 3]| [(q[0] - mid[0]) / metres + w as f64 / 2.0, h as f64 / 2.0 - (q[1] - mid[1]) / metres, q[2]];
    let mut depth = vec![f64::MIN; w * h];
    let mut owner = vec![u32::MAX; w * h];
    let mut colours = vec![[246f64, 247.0, 249.0]; w * h];
    let light = {
        let l = [right[0] * -0.35 + up[0] * 0.6 + eye[0] * 0.72, right[1] * -0.35 + up[1] * 0.6 + eye[1] * 0.72, right[2] * -0.35 + up[2] * 0.6 + eye[2] * 0.72];
        let n = dot(l, l).sqrt();
        l.map(|v| v / n)
    };
    // Solid things first, then what can be seen through.
    let clear = |i: &bim_core::mesh::Item| i.transparency.unwrap_or(if i.role == "glass" { 50.0 } else { 0.0 }).clamp(0.0, 95.0) / 100.0;
    for through in [false, true] {
        for (number, item) in items.iter().enumerate().filter(|(_, i)| (clear(i) > 0.05) == through) {
            let colour = item.color.unwrap_or_else(|| tone(item.role));
            let base = [f64::from(colour >> 16 & 255), f64::from(colour >> 8 & 255), f64::from(colour & 255)];
            let see = clear(item);
            for t in (item.start..item.start + item.count).step_by(3) {
                let [a, b, c] = [vertex(t), vertex(t + 1), vertex(t + 2)];
                let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
                let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                let long = dot(n, n).sqrt();
                if long < 1e-12 {
                    continue;
                }
                let bright = 0.52 + 0.48 * (dot(n, light) / long).abs();
                let [p, q, r] = [place(flat(a)), place(flat(b)), place(flat(c))];
                let area = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
                if area.abs() < 1e-9 {
                    continue;
                }
                let span = |k: usize, most: usize| {
                    let (lo, hi) = (p[k].min(q[k]).min(r[k]), p[k].max(q[k]).max(r[k]));
                    (lo.floor().max(0.0) as usize, (hi.ceil().max(0.0) as usize).min(most))
                };
                let ((x0, x1), (y0, y1)) = (span(0, w), span(1, h));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                        let one = ((q[0] - px) * (r[1] - py) - (q[1] - py) * (r[0] - px)) / area;
                        let two = ((r[0] - px) * (p[1] - py) - (r[1] - py) * (p[0] - px)) / area;
                        let three = 1.0 - one - two;
                        if one < 0.0 || two < 0.0 || three < 0.0 {
                            continue;
                        }
                        let (at, z) = (y * w + x, one * p[2] + two * q[2] + three * r[2]);
                        if z <= depth[at] {
                            continue;
                        }
                        for k in 0..3 {
                            colours[at][k] = colours[at][k] * see + base[k] * bright * (1.0 - see);
                        }
                        // What is seen through does not hide what stands behind it, but glass is drawn once an element.
                        if !through {
                            depth[at] = z;
                            owner[at] = number as u32;
                        }
                    }
                }
            }
        }
    }
    // A dark line where one element ends and another begins.
    let mut lined = colours.clone();
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let at = y * w + x;
            if owner[at] != owner[at + 1] || owner[at] != owner[at + w] {
                lined[at] = colours[at].map(|v| v * 0.42);
            }
        }
    }
    let mut dots = Vec::with_capacity((width * 3 + 1) * height);
    for y in 0..height {
        dots.push(0);
        for x in 0..width {
            for k in 0..3 {
                let sum: f64 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(i, j)| lined[(y * 2 + j) * w + x * 2 + i][k]).sum();
                dots.push((sum / 4.0).round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    Some(Shot { width, height, metres: metres * 2.0, centre: [mid[0], -mid[1]], png: png(width, height, &dots) })
}

/// The dots as a PNG file. Each row begins with a zero: its filter.
fn png(width: usize, height: usize, rows: &[u8]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8; 4], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let from = out.len();
        out.extend(name);
        out.extend(data);
        let sum = crc(&out[from..]);
        out.extend(sum.to_be_bytes());
    };
    let mut head = vec![];
    head.extend((width as u32).to_be_bytes());
    head.extend((height as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(rows, 6));
    chunk(b"IEND", &[]);
    out
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |mut sum, b| {
        sum ^= u32::from(*b);
        for _ in 0..8 {
            sum = if sum & 1 == 1 { sum >> 1 ^ 0xEDB8_8320 } else { sum >> 1 };
        }
        sum
    })
}
