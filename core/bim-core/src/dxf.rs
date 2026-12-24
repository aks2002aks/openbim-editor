//! Reading the line work of a DXF drawing, to show it under the plan.
//!
//! Lines, polylines, circles and arcs in model space are read; blocks, text,
//! hatches and splines are not. A DXF file is pairs of lines: a group code,
//! then its value.

/// The lines of a drawing in plan: four numbers a segment (x1, y1, x2, y2), in
/// metres with y down the screen, and how many drawing entities they came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub segments: Vec<f64>,
    pub entities: usize,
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

    let mut out = Drawing { segments: vec![], entities: 0 };
    // The drawing's y runs up; the plan's runs down.
    let mut segment = |a: (f64, f64), b: (f64, f64)| out.segments.extend([a.0 * scale, -a.1 * scale, b.0 * scale, -b.1 * scale]);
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

    let start = pairs.iter().enumerate().position(|(i, &(code, value))| code == 2 && value == "ENTITIES" && i > 0 && pairs[i - 1].1 == "SECTION");
    let mut i = start.map_or(pairs.len(), |s| s + 1);
    // A polyline being gathered from the VERTEX entities that follow it.
    let mut open: Option<(Vec<(f64, f64)>, bool)> = None;
    let mut entities = 0;
    while i < pairs.len() {
        let (code, kind) = pairs[i];
        if code != 0 {
            i += 1;
            continue;
        }
        if kind == "ENDSEC" {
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
            "ARC" => {
                path(&arc(get(10), get(20), get(40), get(50), get(51)), false, &mut segment);
                entities += 1;
            }
            _ => {}
        }
        i = end;
    }
    out.entities = entities;
    // A number that is not finite would poison the whole underlay: such a drawing has nothing usable.
    if out.segments.iter().any(|n| !n.is_finite()) {
        out.segments.clear();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!((empty.entities, empty.segments.len()), (0, 0));
    }
}
