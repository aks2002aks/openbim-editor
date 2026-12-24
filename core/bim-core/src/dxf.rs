//! Reading the line work of a DXF drawing, to show it under the plan.
//!
//! Lines, polylines, circles and arcs in model space are read, and so are the
//! blocks placed in it (one deep); text, hatches and splines are not. A DXF file is pairs of lines: a group code,
//! then its value.

/// The lines of a drawing in plan: four numbers a segment (x1, y1, x2, y2), in
/// metres with y down the screen, and how many drawing entities they came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub segments: Vec<f64>,
    pub entities: usize,
    /// The drawing's own words: where each starts (metres, y down), its height, its turn in degrees, and what it says.
    pub texts: Vec<Label>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Label {
    pub x: f64,
    pub y: f64,
    pub height: f64,
    pub angle: f64,
    pub text: String,
}

/// A paragraph text's words without its formatting codes: font and height changes go, a paragraph break is a space.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P' | 'N' | 'X') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                // A code with a value runs to its semicolon; one without is a single letter.
                Some('f' | 'F' | 'H' | 'h' | 'W' | 'w' | 'Q' | 'q' | 'T' | 't' | 'C' | 'c' | 'A' | 'a' | 'p' | 'S' | 's') => {
                    for d in chars.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                _ => {}
            },
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Points along a spline curve, from its control points, knots and degree (its weights are taken as equal).
/// A curve whose numbers do not agree is given as the line through its control points.
fn bspline(control: &[(f64, f64)], knots: &[f64], degree: usize) -> Vec<(f64, f64)> {
    let n = control.len();
    if degree < 1 || n <= degree || knots.len() != n + degree + 1 {
        return control.to_vec();
    }
    let (low, high) = (knots[degree], knots[n]);
    let samples = (n * 8).clamp(8, 2000);
    (0..=samples)
        .map(|s| {
            let t = low + (high - low) * s as f64 / samples as f64;
            // The span the parameter falls in, then the corner-cutting that finds the point.
            let k = (degree..n).rev().find(|k| knots[*k] <= t).unwrap_or(degree);
            let mut d: Vec<(f64, f64)> = control[k - degree..=k].to_vec();
            for r in 1..=degree {
                for j in (r..=degree).rev() {
                    let i = j + k - degree;
                    let span = knots[i + degree - r + 1] - knots[i];
                    let a = if span.abs() < 1e-12 { 0.0 } else { (t - knots[i]) / span };
                    d[j] = (d[j - 1].0 + (d[j].0 - d[j - 1].0) * a, d[j - 1].1 + (d[j].1 - d[j - 1].1) * a);
                }
            }
            d[degree]
        })
        .collect()
}

/// Metres to a drawing unit, by the file's `$INSUNITS` code. A drawing that does not say is taken as millimetres.
fn unit(code: i64) -> f64 {
    match code {
        1 => 0.0254, // inches
        2 => 0.3048, // feet
        5 => 0.01,   // centimetres
        6 => 1.0,    // metres
        14 => 0.1,   // decimetres
        _ => 0.001,
    }
}

/// Read a text DXF file's line work.
pub fn read_dxf(text: &str) -> Result<Drawing, String> {
    let mut lines = text.lines();
    let mut pairs: Vec<(i64, &str)> = vec![];
    while let (Some(code), Some(value)) = (lines.next(), lines.next()) {
        // A code that is not a number is not part of a DXF: it is skipped, as a damaged pair would be.
        pairs.push((code.trim().parse().unwrap_or(-1), value.trim()));
    }
    if !pairs.iter().any(|&(code, value)| code == 0 && value == "SECTION") {
        return Err("It is not a text DXF file.".into());
    }
    let scale = pairs
        .iter()
        .position(|&(code, value)| code == 9 && value == "$INSUNITS")
        .and_then(|i| pairs.get(i + 1))
        .map_or(0.001, |&(_, value)| unit(value.parse().unwrap_or(0)));

    let mut out = Drawing { segments: vec![], entities: 0, texts: vec![] };
    let path = |points: &[(f64, f64)], closed: bool, segment: &mut dyn FnMut((f64, f64), (f64, f64))| {
        for w in points.windows(2) {
            segment(w[0], w[1]);
        }
        if closed && points.len() > 2 {
            segment(points[points.len() - 1], points[0]);
        }
    };
    // An arc as short chords, a sixteenth of a half turn each; a circle is an arc all the way round.
    let arc = |cx: f64, cy: f64, r: f64, from: f64, to: f64| -> Vec<(f64, f64)> {
        let sweep = match (to - from).rem_euclid(360.0) {
            s if s == 0.0 => 360.0,
            s => s,
        }
        .to_radians();
        let steps = ((sweep / (std::f64::consts::PI / 16.0)).ceil() as usize).max(4);
        (0..=steps)
            .map(|i| {
                let a = from.to_radians() + sweep * i as f64 / steps as f64;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    };

    // Read a run of entities from `from` to the end of its section or block, as lines in the drawing's own
    // units, with how many entities they came from.
    type Lines = Vec<[f64; 4]>;
    let read = |from: usize, blocks: &std::collections::HashMap<&str, ((f64, f64), Lines)>| -> (Lines, usize) {
        let mut found: Lines = vec![];
        let mut segment = |a: (f64, f64), b: (f64, f64)| found.push([a.0, a.1, b.0, b.1]);
            let mut i = from;
        // A polyline being gathered from the VERTEX entities that follow it.
        let mut open: Option<(Vec<(f64, f64)>, bool)> = None;
        let mut entities = 0;
        while i < pairs.len() {
            let (code, kind) = pairs[i];
            if code != 0 {
                i += 1;
                continue;
            }
            if kind == "ENDSEC" || kind == "ENDBLK" {
                break;
            }
            // An entity's values run to the next code 0.
            let end = pairs[i + 1..].iter().position(|&(c, _)| c == 0).map_or(pairs.len(), |n| i + 1 + n);
            let values = &pairs[i + 1..end];
            let get = |wanted: i64| values.iter().find(|&&(c, _)| c == wanted).and_then(|&(_, v)| v.parse::<f64>().ok()).unwrap_or(0.0);
            let all = |wanted: i64| values.iter().filter(move |&&(c, _)| c == wanted).filter_map(|&(_, v)| v.parse::<f64>().ok());
            let closed = (get(70) as i64) & 1 == 1;
            match kind {
                "LINE" => {
                    segment((get(10), get(20)), (get(11), get(21)));
                    entities += 1;
                }
                "LWPOLYLINE" => {
                    let points: Vec<(f64, f64)> = all(10).zip(all(20)).collect();
                    path(&points, closed, &mut segment);
                    entities += 1;
                }
                "POLYLINE" => open = Some((vec![], closed)),
                "VERTEX" => {
                    if let Some((points, _)) = open.as_mut() {
                        points.push((get(10), get(20)));
                    }
                }
                "SEQEND" => {
                    if let Some((points, closed)) = open.take() {
                        path(&points, closed, &mut segment);
                        entities += 1;
                    }
                }
                "CIRCLE" => {
                    path(&arc(get(10), get(20), get(40), 0.0, 360.0), false, &mut segment);
                    entities += 1;
                }
                "INSERT" => {
                    // A block placed in the drawing: its lines, scaled, turned and moved to where it is put.
                    let name = values.iter().find(|&&(c, _)| c == 2).map_or("", |&(_, v)| v);
                    if let Some((base, lines)) = blocks.get(name) {
                        let has = |wanted: i64| values.iter().any(|&(c, _)| c == wanted);
                        let (sx, sy) = (if has(41) { get(41) } else { 1.0 }, if has(42) { get(42) } else if has(41) { get(41) } else { 1.0 });
                        let (sin, cos) = get(50).to_radians().sin_cos();
                        let put = |p: (f64, f64)| {
                            let (x, y) = ((p.0 - base.0) * sx, (p.1 - base.1) * sy);
                            (get(10) + x * cos - y * sin, get(20) + x * sin + y * cos)
                        };
                        for l in lines {
                            segment(put((l[0], l[1])), put((l[2], l[3])));
                        }
                        entities += 1;
                    }
                }
                "ARC" => {
                    path(&arc(get(10), get(20), get(40), get(50), get(51)), false, &mut segment);
                    entities += 1;
                }
                "HATCH" => {
                    // A hatch is drawn by its boundaries: each a closed polyline, or a run of lines and arcs.
                    // They follow one another after the hatch's own header and end where its style begins.
                    let mut mode = 0; // 0 before the first boundary, 1 in a polyline boundary, 2 in one made of edges
                    let (mut points, mut edge, mut x, mut held): (Vec<(f64, f64)>, i64, f64, [f64; 5]) = (vec![], 0, 0.0, [0.0; 5]);
                    let mut drawn = false;
                    for &(code, text) in values {
                        let n = text.trim().parse::<f64>().unwrap_or(0.0);
                        if code == 92 || code == 75 {
                            if mode == 1 && points.len() > 2 {
                                path(&points, true, &mut segment);
                                drawn = true;
                            }
                            points.clear();
                            if code == 75 {
                                break;
                            }
                            mode = if (n as i64) & 2 != 0 { 1 } else { 2 };
                            continue;
                        }
                        match (mode, code) {
                            (1, 10) => x = n,
                            (1, 20) => points.push((x, n)),
                            (2, 72) => edge = n as i64,
                            (2, 10) => held[0] = n,
                            (2, 20) => held[1] = n,
                            (2, 11) => held[2] = n,
                            (2, 21) if edge == 1 => {
                                segment((held[0], held[1]), (held[2], n));
                                drawn = true;
                            }
                            (2, 40) => held[2] = n,
                            (2, 50) => held[3] = n,
                            (2, 51) if edge == 2 => {
                                path(&arc(held[0], held[1], held[2], held[3], n), false, &mut segment);
                                drawn = true;
                            }
                            _ => {}
                        }
                    }
                    if drawn {
                        entities += 1;
                    }
                }
                "ELLIPSE" => {
                    // Its centre, the end of its long axis from there, how short the other axis is, and the stretch drawn.
                    let (cx, cy, mx, my, ratio) = (get(10), get(20), get(11), get(21), get(40));
                    let has = |wanted: i64| values.iter().any(|&(c, _)| c == wanted);
                    let (from, to) = (get(41), if has(42) { get(42) } else { std::f64::consts::TAU });
                    let sweep = if to > from { to - from } else { to - from + std::f64::consts::TAU };
                    let steps = ((sweep / (std::f64::consts::PI / 16.0)).ceil() as usize).max(4);
                    let points: Vec<(f64, f64)> = (0..=steps)
                        .map(|i| {
                            let (sin, cos) = (from + sweep * i as f64 / steps as f64).sin_cos();
                            (cx + mx * cos - my * ratio * sin, cy + my * cos + mx * ratio * sin)
                        })
                        .collect();
                    path(&points, false, &mut segment);
                    entities += 1;
                }
                "SPLINE" => {
                    // Through its fit points where it has them; else along the curve its control points make.
                    let fit: Vec<(f64, f64)> = all(11).zip(all(21)).collect();
                    let points = if fit.len() >= 2 {
                        fit
                    } else {
                        let control: Vec<(f64, f64)> = all(10).zip(all(20)).collect();
                        let knots: Vec<f64> = all(40).collect();
                        bspline(&control, &knots, get(71) as usize)
                    };
                    path(&points, closed && points.len() > 2, &mut segment);
                    entities += 1;
                }
                _ => {}
            }
            i = end;
        }
        (found, entities)
    };
    // The blocks the drawing defines, each with its base point and its lines.
    let mut blocks: std::collections::HashMap<&str, ((f64, f64), Lines)> = Default::default();
    let none = Default::default();
    for (at, _) in pairs.iter().enumerate().filter(|(_, &(code, value))| code == 0 && value == "BLOCK") {
        let end = pairs[at + 1..].iter().position(|&(c, _)| c == 0).map_or(pairs.len(), |n| at + 1 + n);
        let head = &pairs[at + 1..end];
        let number = |wanted: i64| head.iter().find(|&&(c, _)| c == wanted).and_then(|&(_, v)| v.parse::<f64>().ok()).unwrap_or(0.0);
        let Some(&(_, name)) = head.iter().find(|&&(c, _)| c == 2) else { continue };
        blocks.insert(name, ((number(10), number(20)), read(end, &none).0));
    }
    let start = pairs.iter().enumerate().position(|(i, &(code, value))| code == 2 && value == "ENTITIES" && i > 0 && pairs[i - 1].1 == "SECTION");
    let (found, entities) = read(start.map_or(pairs.len(), |s| s + 1), &blocks);
    // The drawing's y runs up; the plan's runs down.
    for l in found {
        out.segments.extend([l[0] * scale, -l[1] * scale, l[2] * scale, -l[3] * scale]);
    }
    out.entities = entities;
    // The words written in the drawing itself (not those inside blocks).
    let mut i = start.map_or(pairs.len(), |s| s + 1);
    while i < pairs.len() {
        let (code, kind) = pairs[i];
        if code != 0 {
            i += 1;
            continue;
        }
        if kind == "ENDSEC" {
            break;
        }
        let end = pairs[i + 1..].iter().position(|&(c, _)| c == 0).map_or(pairs.len(), |n| i + 1 + n);
        if kind == "TEXT" || kind == "MTEXT" {
            let values = &pairs[i + 1..end];
            let get = |wanted: i64| values.iter().find(|&&(c, _)| c == wanted).and_then(|&(_, v)| v.parse::<f64>().ok()).unwrap_or(0.0);
            // A long paragraph is given in pieces: those under code 3 first, then the last under code 1.
            let words: String = values.iter().filter(|&&(c, _)| c == 3).chain(values.iter().filter(|&&(c, _)| c == 1)).map(|&(_, v)| v).collect();
            let text = if kind == "MTEXT" { plain(&words) } else { words.trim().to_string() };
            let label = Label { x: get(10) * scale, y: -get(20) * scale, height: get(40) * scale, angle: get(50), text };
            if !label.text.is_empty() && out.texts.len() < 20_000 && [label.x, label.y, label.height, label.angle].iter().all(|n| n.is_finite()) {
                out.texts.push(label);
                out.entities += 1;
            }
        }
        i = end;
    }
    // A number that is not finite would poison the whole underlay: such a drawing has nothing usable.
    if out.segments.iter().any(|n| !n.is_finite()) {
        out.segments.clear();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hatch_is_read_as_its_boundaries() {
        // A square boundary given as a polyline, then one of two line edges; the seed point after the style is not a corner.
        let drawing = read_dxf(&dxf(Some(6), &["0 HATCH 10 0 20 0 30 0 2 ANSI31 91 2 92 2 72 0 73 1 93 4 10 0 20 0 10 2 20 0 10 2 20 2 10 0 20 2 97 0 92 0 93 2 72 1 10 5 20 0 11 6 21 0 72 1 10 6 20 0 11 6 21 1 97 0 75 0 76 1 98 1 10 9 20 9"])).unwrap();
        assert_eq!(drawing.entities, 1);
        let lines: Vec<[f64; 4]> = drawing.segments.chunks_exact(4).map(|s| [s[0], -s[1], s[2], -s[3]]).collect();
        // Four sides of the square, and the two edges.
        assert_eq!(lines.len(), 6, "{lines:?}");
        assert!(lines.contains(&[0.0, 2.0, 0.0, 0.0]) && lines.contains(&[6.0, 0.0, 6.0, 1.0]));
        assert!(lines.iter().flatten().all(|v| *v < 8.0), "the seed point is left out");
    }

    #[test]
    fn ellipses_and_splines_are_read_as_short_lines() {
        // An ellipse 4 by 2 about the origin; a spline of degree 2 on three control points (a parabola arch).
        let drawing = read_dxf(&dxf(Some(6), &["0 ELLIPSE 10 0 20 0 11 2 21 0 40 0.5 41 0 42 6.283185307179586", "0 SPLINE 71 2 40 0 40 0 40 0 40 1 40 1 40 1 10 10 20 0 10 11 20 2 10 12 20 0"])).unwrap();
        assert_eq!(drawing.entities, 2);
        let points: Vec<(f64, f64)> = drawing.segments.chunks_exact(4).map(|s| (s[0], -s[1])).collect();
        let (oval, curve): (Vec<_>, Vec<_>) = points.iter().partition(|p| p.0 < 5.0);
        // Every point of the ellipse is on it; it reaches 2 along and 1 up.
        assert!(oval.iter().all(|(x, y)| ((x / 2.0).powi(2) + y.powi(2) - 1.0).abs() < 1e-9));
        assert!(oval.iter().any(|(x, _)| (x + 2.0).abs() < 1e-9) && oval.iter().any(|(_, y)| (y - 1.0).abs() < 1e-9));
        // The spline starts at its first control point and tops out half way, at half the middle one's height.
        assert_eq!(curve[0], (10.0, 0.0));
        let top = curve.iter().map(|p| p.1).fold(0.0, f64::max);
        assert!((top - 1.0).abs() < 1e-9, "{top}");
        assert!(curve.iter().all(|(x, y)| (y - (1.0 - (x - 11.0).powi(2))).abs() < 1e-9), "it is the parabola through them");
    }

    #[test]
    fn the_words_in_a_drawing_are_read_where_they_stand() {
        let text = dxf(Some(6), &["0\nTEXT\n10\n2\n20\n3\n40\n0.25\n50\n90\n1\nKitchen", "0\nMTEXT\n10\n5\n20\n1\n40\n0.2\n3\n{\\fArial|b1;Living\n1\nroom}\\P24m2", "0\nLINE\n10\n0\n20\n0\n11\n1\n21\n0"]);
        let drawing = read_dxf(&text).unwrap();
        assert_eq!(drawing.texts.len(), 2);
        assert_eq!(drawing.texts[0], Label { x: 2.0, y: -3.0, height: 0.25, angle: 90.0, text: "Kitchen".into() });
        // The helper splits on spaces, so the pieces here have none: the two pieces join, and the paragraph break is a space.
        assert_eq!(drawing.texts[1].text, "Livingroom 24m2");
        assert_eq!((drawing.segments.len(), drawing.entities), (4, 3));
    }

    fn dxf(units: Option<i64>, entities: &[&str]) -> String {
        let mut lines: Vec<String> = vec![];
        if let Some(code) = units {
            lines.extend(["0", "SECTION", "2", "HEADER", "9", "$INSUNITS", "70"].map(String::from));
            lines.extend([code.to_string(), "0".into(), "ENDSEC".into()]);
        }
        lines.extend(["0", "SECTION", "2", "ENTITIES"].map(String::from));
        lines.extend(entities.iter().flat_map(|e| e.split(' ')).map(String::from));
        lines.extend(["0", "ENDSEC", "0", "EOF"].map(String::from));
        lines.join("\n")
    }

    #[test]
    fn lines_come_out_in_metres_with_y_down() {
        // In metres: a line 10 long, then a closed triangle.
        let d = read_dxf(&dxf(Some(6), &["0 LINE 8 0 10 0 20 0 11 10 21 5", "0 LWPOLYLINE 90 3 70 1 10 0 20 0 10 4 20 0 10 4 20 -3"])).unwrap();
        assert_eq!(d.entities, 2);
        assert_eq!(&d.segments[..4], [0.0, -0.0, 10.0, -5.0]);
        assert_eq!(d.segments.len(), 4 * (1 + 3), "the triangle closes with a third side");
        assert_eq!(&d.segments[12..], [4.0, 3.0, 0.0, -0.0]);
        // With no units given, the drawing is in millimetres; in inches, an inch is 25.4 mm.
        let mm = read_dxf(&dxf(None, &["0 LINE 10 0 20 0 11 2500 21 0"])).unwrap();
        assert!((mm.segments[2] - 2.5).abs() < 1e-12);
        let inches = read_dxf(&dxf(Some(1), &["0 LINE 10 0 20 0 11 100 21 0"])).unwrap();
        assert!((inches.segments[2] - 2.54).abs() < 1e-12);
    }

    #[test]
    fn circles_arcs_and_old_style_polylines_become_segments() {
        let d = read_dxf(&dxf(Some(6), &[
            "0 CIRCLE 10 2 20 1 40 1",
            "0 ARC 10 0 20 0 40 2 50 0 51 90",
            "0 POLYLINE 70 0", "0 VERTEX 10 0 20 0", "0 VERTEX 10 1 20 0", "0 VERTEX 10 1 20 1", "0 SEQEND",
        ]))
        .unwrap();
        assert_eq!(d.entities, 3);
        // A circle is 32 chords, a quarter arc 8, and the open polyline 2.
        assert_eq!(d.segments.len() / 4, 32 + 8 + 2);
        // Every point of the circle is a radius from its centre (2, 1), which is (2, -1) with y down.
        assert!(d.segments[..32 * 4].chunks(2).all(|p| ((p[0] - 2.0).hypot(p[1] + 1.0) - 1.0).abs() < 1e-9));
        // The arc runs from (2, 0) to (0, 2), which is (0, -2) with y down.
        let arc = &d.segments[32 * 4..40 * 4];
        assert!((arc[0] - 2.0).abs() < 1e-9 && arc[arc.len() - 2].abs() < 1e-9 && (arc[arc.len() - 1] + 2.0).abs() < 1e-9);
    }

    #[test]
    fn what_is_not_a_dxf_is_refused_and_an_empty_one_has_no_lines() {
        assert!(read_dxf("hello").is_err());
        assert!(read_dxf("").is_err());
        let empty = read_dxf(&dxf(None, &["0 TEXT 1 Hello"])).unwrap();
        // Its one piece of text is read, and it has no lines.
        assert_eq!((empty.entities, empty.segments.len(), empty.texts.len()), (1, 0, 1));
    }

    #[test]
    fn a_block_is_drawn_wherever_it_is_placed() {
        // A block of one line a metre long from its base point, placed twice: as it is, and doubled and turned a quarter.
        let text = [
            "0", "SECTION", "2", "BLOCKS", "0", "BLOCK", "2", "MARK", "10", "100", "20", "100", "0", "LINE", "10", "100", "20", "100", "11", "1100", "21", "100", "0", "ENDBLK", "0", "ENDSEC",
            "0", "SECTION", "2", "ENTITIES", "0", "INSERT", "2", "MARK", "10", "5000", "20", "0", "0", "INSERT", "2", "MARK", "10", "0", "20", "0", "41", "2", "50", "90", "0", "INSERT", "2", "NOSUCH", "10", "0", "20", "0",
            "0", "ENDSEC", "0", "EOF",
        ]
        .join("\n");
        let d = read_dxf(&text).unwrap();
        assert_eq!(d.entities, 2, "a block that is not defined is nothing");
        let near = |a: &[f64], b: [f64; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
        assert!(near(&d.segments[0..4], [5.0, 0.0, 6.0, 0.0]), "{:?}", &d.segments[0..4]);
        // Turned a quarter, a line along x runs up the drawing, which is up the screen: minus y.
        assert!(near(&d.segments[4..8], [0.0, 0.0, 0.0, -2.0]), "{:?}", &d.segments[4..8]);
    }
}
