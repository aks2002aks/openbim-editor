//! Reading a point cloud from a scan, to show it as a reference: text files of
//! points (`.xyz`, `.pts`, `.txt`, `.csv`) and text `.ply` files.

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
}
