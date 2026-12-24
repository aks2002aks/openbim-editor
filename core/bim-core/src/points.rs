//! Reading a point cloud from a scan, to show it as a reference: text files of
//! points (`.xyz`, `.pts`, `.txt`, `.csv`), text and binary `.ply` files, and
//! `.las` files (uncompressed, versions 1.0 to 1.4).

/// A cloud: six numbers a point, its place (x, y, z as the file has them) and its colour (red, green and
/// blue from 0 to 1, or -1 three times where the file gives none), and how many points the file held.
#[derive(Debug, Default, PartialEq)]
pub struct Cloud {
    pub points: Vec<f32>,
    pub in_file: usize,
}

/// Read a cloud, keeping at most `most` points: a larger file is thinned evenly.
/// Places are moved so that the cloud's lowest corner is at zero, as scans are often far from it; `origin`
/// is what was taken off.
pub fn read_points(text: &str, most: usize) -> Result<(Cloud, [f64; 3]), String> {
    let mut lines = text.lines();
    // A PLY file names its columns in a header; other files are x, y, z, then perhaps an intensity and a colour.
    let mut columns: Option<Vec<String>> = None;
    if text.starts_with("ply") {
        let mut names = vec![];
        let mut in_vertex = false;
        let mut ended = false;
        for line in lines.by_ref() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["format", kind, ..] if *kind != "ascii" => return Err("This PLY file is binary. Save it as text (ASCII) PLY, or as XYZ.".into()),
                ["element", name, ..] => in_vertex = *name == "vertex",
                ["property", _, name] if in_vertex => names.push(name.to_string()),
                ["end_header"] => {
                    ended = true;
                    break;
                }
                _ => {}
            }
        }
        if !ended || names.len() < 3 {
            return Err("This PLY file has no points.".into());
        }
        columns = Some(names);
    }
    let column = |name: &str| columns.as_ref().and_then(|c| c.iter().position(|n| n == name));
    let place = columns.as_ref().map(|_| [column("x"), column("y"), column("z")]);
    let colour = columns.as_ref().map(|_| [column("red"), column("green"), column("blue")]);

    let mut all: Vec<[f64; 6]> = vec![];
    let mut most_colour: f64 = 0.0;
    for line in lines {
        let numbers: Vec<f64> = line.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|w| !w.is_empty()).map_while(|w| w.parse().ok()).collect();
        let point = match (&place, &colour) {
            (Some([Some(x), Some(y), Some(z)]), Some(rgb)) => {
                let (Some(px), Some(py), Some(pz)) = (numbers.get(*x), numbers.get(*y), numbers.get(*z)) else { continue };
                let c = |i: usize| rgb[i].and_then(|k| numbers.get(k)).copied().unwrap_or(-1.0);
                [*px, *py, *pz, c(0), c(1), c(2)]
            }
            (Some(_), _) => continue,
            // Without a header: three numbers are a place; six, a place and a colour; seven, with an intensity between.
            _ => match numbers.len() {
                0..=2 => continue,
                3..=5 => [numbers[0], numbers[1], numbers[2], -1.0, -1.0, -1.0],
                6 => [numbers[0], numbers[1], numbers[2], numbers[3], numbers[4], numbers[5]],
                _ => [numbers[0], numbers[1], numbers[2], numbers[4], numbers[5], numbers[6]],
            },
        };
        if point[..3].iter().all(|v| v.is_finite()) {
            most_colour = most_colour.max(point[3]).max(point[4]).max(point[5]);
            all.push(point);
        }
    }
    if all.is_empty() {
        return Err("It holds no points: each line should be x, y and z.".into());
    }
    // Colours are 0 to 255 in most files, 0 to 1 in some.
    let scale = if most_colour > 1.0 { 255.0 } else { 1.0 };
    let origin = [0, 1, 2].map(|k| all.iter().map(|p| p[k]).fold(f64::MAX, f64::min));
    let step = all.len().div_ceil(most.max(1)).max(1);
    let mut cloud = Cloud { points: Vec::with_capacity(all.len() / step * 6 + 6), in_file: all.len() };
    for p in all.iter().step_by(step) {
        cloud.points.extend([(p[0] - origin[0]) as f32, (p[1] - origin[1]) as f32, (p[2] - origin[2]) as f32]);
        cloud.points.extend([3, 4, 5].map(|k| if p[k] < 0.0 { -1.0 } else { (p[k] / scale).min(1.0) as f32 }));
    }
    Ok((cloud, origin))
}

/// Thin a list of points (place, then colour or -1s) to at most `most`, and move them to start at zero.
fn finish(all: Vec<[f64; 6]>, colour_scale: f64, most: usize) -> Result<(Cloud, [f64; 3]), String> {
    if all.is_empty() {
        return Err("It holds no points.".into());
    }
    let origin = [0, 1, 2].map(|k| all.iter().map(|p| p[k]).fold(f64::MAX, f64::min));
    let step = all.len().div_ceil(most.max(1)).max(1);
    let mut cloud = Cloud { points: Vec::with_capacity(all.len() / step * 6 + 6), in_file: all.len() };
    for p in all.iter().step_by(step) {
        cloud.points.extend([(p[0] - origin[0]) as f32, (p[1] - origin[1]) as f32, (p[2] - origin[2]) as f32]);
        cloud.points.extend([3, 4, 5].map(|k| if p[k] < 0.0 { -1.0 } else { (p[k] / colour_scale).min(1.0) as f32 }));
    }
    Ok((cloud, origin))
}

/// Read a cloud from a file's bytes, whatever kind it is: a LAS file, a binary or text PLY, or a text file of points.
pub fn read_cloud(bytes: &[u8], most: usize) -> Result<(Cloud, [f64; 3]), String> {
    if bytes.starts_with(b"LASF") {
        return read_las(bytes, most);
    }
    if bytes.starts_with(b"ply") {
        let head_end = bytes.windows(10).position(|w| w == b"end_header").map(|i| i + 10);
        let head = std::str::from_utf8(&bytes[..head_end.unwrap_or(bytes.len().min(4096))]).unwrap_or("");
        if head.contains("format binary_little_endian") {
            return read_binary_ply(bytes, head, head_end.unwrap_or(0), most);
        }
        if head.contains("format binary_big_endian") {
            return Err("This PLY file is big-endian binary. Save it as little-endian or text PLY.".into());
        }
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => read_points(text, most),
        Err(_) => Err("It is not a scan this editor reads: text points, PLY or uncompressed LAS. A .laz, .e57 or .rcp file must be converted first.".into()),
    }
}

/// A LAS file: a fixed header, then one fixed-size record a point, its place as whole numbers to be scaled.
fn read_las(b: &[u8], most: usize) -> Result<(Cloud, [f64; 3]), String> {
    let short = || "This LAS file is cut short.".to_string();
    let u16_at = |i: usize| b.get(i..i + 2).map(|v| u16::from_le_bytes([v[0], v[1]])).ok_or_else(short);
    let u32_at = |i: usize| b.get(i..i + 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]])).ok_or_else(short);
    let f64_at = |i: usize| b.get(i..i + 8).map(|v| f64::from_le_bytes(v.try_into().unwrap())).ok_or_else(short);
    let data = u32_at(96)? as usize;
    let format = *b.get(104).ok_or_else(short)? & 0x3f;
    if *b.get(104).ok_or_else(short)? & 0x80 != 0 {
        return Err("This is a compressed LAS file (.laz). Save it as plain .las.".into());
    }
    let record = u16_at(105)? as usize;
    // Version 1.4 counts its points in a wider number further on; the older count is zero there.
    let mut count = u32_at(107)? as usize;
    if count == 0 && *b.get(25).unwrap_or(&0) >= 4 {
        count = b.get(247..255).map(|v| u64::from_le_bytes(v.try_into().unwrap()) as usize).unwrap_or(0);
    }
    let scale = [f64_at(131)?, f64_at(139)?, f64_at(147)?];
    let offset = [f64_at(155)?, f64_at(163)?, f64_at(171)?];
    // Where a record keeps its colour, by its format; none in the formats without one.
    let colour_at = match format {
        2 => Some(20),
        3 | 5 => Some(28),
        7 | 8 | 10 => Some(30),
        _ => None,
    };
    if record < 12 {
        return Err("This LAS file's points are not as the format says.".into());
    }
    let count = count.min(b.len().saturating_sub(data) / record);
    // Thinned as it is read, so that a very large scan does not have to be held whole.
    let step = count.div_ceil(most.max(1)).max(1);
    let mut all: Vec<[f64; 6]> = Vec::with_capacity(count / step + 1);
    let mut brightest = 0u16;
    for i in (0..count).step_by(step) {
        let r = &b[data + i * record..data + (i + 1) * record];
        let whole = |k: usize| f64::from(i32::from_le_bytes([r[k], r[k + 1], r[k + 2], r[k + 3]]));
        let mut p = [whole(0) * scale[0] + offset[0], whole(4) * scale[1] + offset[1], whole(8) * scale[2] + offset[2], -1.0, -1.0, -1.0];
        if let Some(at) = colour_at.filter(|at| at + 6 <= record) {
            for k in 0..3 {
                let v = u16::from_le_bytes([r[at + k * 2], r[at + k * 2 + 1]]);
                brightest = brightest.max(v);
                p[3 + k] = f64::from(v);
            }
        }
        all.push(p);
    }
    // Colours are sixteen-bit by the standard, but many files keep eight-bit ones.
    let (cloud, origin) = finish(all, if brightest > 255 { 65535.0 } else { 255.0 }, usize::MAX)?;
    Ok((Cloud { in_file: count, ..cloud }, origin))
}

/// A little-endian binary PLY: its header names each point's columns and their kinds; the points follow, packed.
fn read_binary_ply(b: &[u8], head: &str, head_end: usize, most: usize) -> Result<(Cloud, [f64; 3]), String> {
    let mut count = 0usize;
    let mut columns: Vec<(String, &str)> = vec![];
    let mut in_vertex = false;
    for line in head.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["element", "vertex", n] => {
                in_vertex = true;
                count = n.parse().unwrap_or(0);
            }
            ["element", ..] => in_vertex = false,
            ["property", "list", ..] if in_vertex => return Err("This PLY file's points hold lists, which is not a point cloud.".into()),
            ["property", kind, name] if in_vertex => columns.push((name.to_string(), kind)),
            _ => {}
        }
    }
    let size = |kind: &str| match kind {
        "char" | "uchar" | "int8" | "uint8" => 1,
        "short" | "ushort" | "int16" | "uint16" => 2,
        "int" | "uint" | "float" | "int32" | "uint32" | "float32" => 4,
        "double" | "float64" => 8,
        _ => 0,
    };
    if columns.iter().any(|(_, kind)| size(kind) == 0) {
        return Err("This PLY file has a kind of number this editor does not read.".into());
    }
    let record: usize = columns.iter().map(|(_, kind)| size(kind)).sum();
    // The points start on the line after the header.
    let start = b[head_end..].iter().position(|c| *c == b'\n').map(|i| head_end + i + 1).ok_or("This PLY file has no points.")?;
    let column = |name: &str| {
        let i = columns.iter().position(|(n, _)| n == name)?;
        Some((columns[..i].iter().map(|(_, kind)| size(kind)).sum::<usize>(), columns[i].1))
    };
    let (Some(x), Some(y), Some(z)) = (column("x"), column("y"), column("z")) else { return Err("This PLY file's points have no x, y and z.".into()) };
    let rgb = [column("red"), column("green"), column("blue")];
    let number = |r: &[u8], (at, kind): (usize, &str)| -> f64 {
        match kind {
            "float" | "float32" => f64::from(f32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]])),
            "double" | "float64" => f64::from_le_bytes(r[at..at + 8].try_into().unwrap()),
            "uchar" | "uint8" => f64::from(r[at]),
            "char" | "int8" => f64::from(r[at] as i8),
            "ushort" | "uint16" => f64::from(u16::from_le_bytes([r[at], r[at + 1]])),
            "short" | "int16" => f64::from(i16::from_le_bytes([r[at], r[at + 1]])),
            "uint" | "uint32" => f64::from(u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]])),
            _ => f64::from(i32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]])),
        }
    };
    let count = count.min(b.len().saturating_sub(start) / record.max(1));
    let step = count.div_ceil(most.max(1)).max(1);
    let mut all = Vec::with_capacity(count / step + 1);
    let mut brightest: f64 = 0.0;
    for i in (0..count).step_by(step) {
        let r = &b[start + i * record..start + (i + 1) * record];
        let c = |k: usize| rgb[k].map_or(-1.0, |col| number(r, col));
        brightest = brightest.max(c(0)).max(c(1)).max(c(2));
        all.push([number(r, x), number(r, y), number(r, z), c(0), c(1), c(2)]);
    }
    let (cloud, origin) = finish(all.into_iter().filter(|p| p[..3].iter().all(|v| v.is_finite())).collect(), if brightest > 1.0 { 255.0 } else { 1.0 }, usize::MAX)?;
    Ok((Cloud { in_file: count, ..cloud }, origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_files_of_points_are_read_with_or_without_colour() {
        // Places only; a far-off survey origin is taken off.
        let (cloud, origin) = read_points("500000.0 4000000.0 10.0\n500001.5,4000002.0,12.5\n\n# a note\n500000.5 4000001 11", 100).unwrap();
        assert_eq!((cloud.in_file, origin), (3, [500000.0, 4000000.0, 10.0]));
        assert_eq!(cloud.points[6..12], [1.5, 2.0, 2.5, -1.0, -1.0, -1.0]);
        // A place, an intensity and a colour out of 255.
        let (cloud, _) = read_points("0 0 0 0.5 255 0 51\n1 1 1 0.5 0 255 0", 100).unwrap();
        assert_eq!(cloud.points[3..6], [1.0, 0.0, 0.2]);
        // Thinned evenly when there are more than are wanted.
        let many: String = (0..1000).map(|i| format!("{i} 0 0\n")).collect();
        let (cloud, _) = read_points(&many, 100).unwrap();
        assert_eq!((cloud.in_file, cloud.points.len() / 6), (1000, 100));
        assert_eq!(cloud.points[6], 10.0);
        assert!(read_points("nothing here", 100).is_err());
    }

    #[test]
    fn a_text_ply_is_read_by_its_columns() {
        let ply = "ply\nformat ascii 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nproperty float nx\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face 0\nproperty list uchar int vertex_indices\nend_header\n0 0 0 0.1 255 255 255\n2 3 4 0.1 0 0 255\n";
        let (cloud, _) = read_points(ply, 100).unwrap();
        assert_eq!(cloud.in_file, 2);
        assert_eq!(cloud.points[6..12], [2.0, 3.0, 4.0, 0.0, 0.0, 1.0]);
        assert!(read_points("ply\nformat binary_little_endian 1.0\nend_header\n", 10).unwrap_err().contains("binary"));
    }

    /// A LAS file of the given format with these points, as whole millimetres from an offset.
    fn las(format: u8, record: usize, points: &[([i32; 3], [u16; 3])]) -> Vec<u8> {
        let mut b = vec![0u8; 227];
        b[..4].copy_from_slice(b"LASF");
        b[24] = 1;
        b[25] = 2;
        b[96..100].copy_from_slice(&227u32.to_le_bytes());
        b[104] = format;
        b[105..107].copy_from_slice(&(record as u16).to_le_bytes());
        b[107..111].copy_from_slice(&(points.len() as u32).to_le_bytes());
        for (k, at) in [131, 139, 147].into_iter().enumerate() {
            b[at..at + 8].copy_from_slice(&0.001f64.to_le_bytes());
            b[at + 24..at + 32].copy_from_slice(&[500000.0f64, 4000000.0, 100.0][k].to_le_bytes());
        }
        for (place, colour) in points {
            let mut r = vec![0u8; record];
            for k in 0..3 {
                r[k * 4..k * 4 + 4].copy_from_slice(&place[k].to_le_bytes());
            }
            if format == 2 {
                for k in 0..3 {
                    r[20 + k * 2..22 + k * 2].copy_from_slice(&colour[k].to_le_bytes());
                }
            }
            b.extend(r);
        }
        b
    }

    #[test]
    fn a_las_file_is_read_with_its_scale_offset_and_colour() {
        let file = las(2, 26, &[([0, 0, 0], [65535, 0, 0]), ([1500, 2000, 2500], [0, 65535, 32768]), ([3000, 0, 500], [0, 0, 0])]);
        let (cloud, origin) = read_cloud(&file, 100).unwrap();
        assert_eq!((cloud.in_file, origin), (3, [500000.0, 4000000.0, 100.0]));
        assert_eq!(cloud.points[0..6], [0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(cloud.points[6..9], [1.5, 2.0, 2.5]);
        assert!((cloud.points[11] - 0.5).abs() < 1e-3);
        // Without colour, and thinned: a thousand points read as a hundred.
        let many: Vec<([i32; 3], [u16; 3])> = (0..1000).map(|i| ([i * 10, 0, 0], [0, 0, 0])).collect();
        let (cloud, _) = read_cloud(&las(0, 20, &many), 100).unwrap();
        assert_eq!((cloud.in_file, cloud.points.len() / 6, cloud.points[3]), (1000, 100, -1.0));
        assert_eq!(cloud.points[6], 0.1);
        assert!(read_cloud(&las(0, 20, &[])[..100], 10).is_err(), "a file cut short is refused");
    }

    #[test]
    fn a_binary_ply_is_read_by_its_columns() {
        let mut file = b"ply\nformat binary_little_endian 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n".to_vec();
        for (place, colour) in [([1.0f32, 2.0, 3.0], [255u8, 0, 0]), ([2.5, 2.0, 7.0], [0, 0, 255])] {
            file.extend(place.iter().flat_map(|v| v.to_le_bytes()));
            file.extend(colour);
        }
        let (cloud, origin) = read_cloud(&file, 100).unwrap();
        assert_eq!((cloud.in_file, origin), (2, [1.0, 2.0, 3.0]));
        assert_eq!(cloud.points[6..12], [1.5, 0.0, 4.0, 0.0, 0.0, 1.0]);
        // A text file of points still goes the way it did; something else is refused with a reason.
        assert_eq!(read_cloud(b"0 0 0\n1 1 1\n", 10).unwrap().0.in_file, 2);
        assert!(read_cloud(&[0xff, 0xfe, 0x00, 0x80], 10).is_err());
    }
}
