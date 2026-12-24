//! Whether two solids run into each other: a test on their real shapes, for the
//! interference check, after the boxes round them have been found to overlap.

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn triangles(positions: &[f32]) -> Vec<[V; 3]> {
    positions
        .chunks_exact(9)
        .map(|t| [[t[0].into(), t[1].into(), t[2].into()], [t[3].into(), t[4].into(), t[5].into()], [t[6].into(), t[7].into(), t[8].into()]])
        .collect()
}

/// Whether the line from `p` to `q` passes through the triangle, with each end more than `clear` from its
/// plane: a line that only touches the triangle, or lies in its plane, does not pass through it.
fn passes_through(p: V, q: V, t: &[V; 3], clear: f64) -> bool {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let size = dot(n, n).sqrt();
    if size < 1e-12 {
        return false;
    }
    let (dp, dq) = (dot(sub(p, t[0]), n) / size, dot(sub(q, t[0]), n) / size);
    if dp * dq >= 0.0 || dp.abs() <= clear || dq.abs() <= clear {
        return false;
    }
    let s = dp / (dp - dq);
    let x = [p[0] + (q[0] - p[0]) * s, p[1] + (q[1] - p[1]) * s, p[2] + (q[2] - p[2]) * s];
    // Inside the triangle, and not on its edge.
    (0..3).all(|k| dot(cross(sub(t[(k + 1) % 3], t[k]), sub(x, t[k])), n) > 1e-9 * size)
}

/// Whether a point is inside a closed solid: a line from it straight up crosses the surface an odd number of times.
fn inside(p: V, solid: &[[V; 3]]) -> bool {
    // Up, and a little aside, so that the line does not run along an upright face or through an edge.
    let q = [p[0] + 0.0137, p[1] + 1.0e4, p[2] + 0.0071];
    solid.iter().filter(|t| passes_through(p, q, t, 0.0)).count() % 2 == 1
}

/// Whether two solids, each given as its triangles' corners (nine numbers a triangle), run into each other by
/// more than `clear`: an edge of one passes through a face of the other, or one lies inside the other. Solids
/// that only touch, face to face or edge to face, do not.
pub fn solids_clash(a: &[f32], b: &[f32], clear: f64) -> bool {
    let (ta, tb) = (triangles(a), triangles(b));
    if ta.is_empty() || tb.is_empty() {
        return false;
    }
    let edges_through = |from: &[[V; 3]], into: &[[V; 3]]| from.iter().any(|t| (0..3).any(|k| into.iter().any(|face| passes_through(t[k], t[(k + 1) % 3], face, clear))));
    if edges_through(&ta, &tb) || edges_through(&tb, &ta) {
        return true;
    }
    // Neither surface crosses the other: one may still be wholly inside the other.
    let middle = |t: &[[V; 3]]| {
        let n = (t.len() * 3) as f64;
        [0, 1, 2].map(|k| t.iter().flatten().map(|p| p[k]).sum::<f64>() / n)
    };
    inside(middle(&ta), &tb) || inside(middle(&tb), &ta)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box as twelve triangles.
    fn boxed(lo: V, hi: V) -> Vec<f32> {
        let c = |i: usize| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }];
        let quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).flatten().flat_map(|i| c(i).map(|v| v as f32)).collect()
    }

    /// A box turned 45 degrees about the upright axis through the origin.
    fn turned(lo: V, hi: V) -> Vec<f32> {
        let k = std::f32::consts::FRAC_1_SQRT_2;
        boxed(lo, hi).chunks_exact(3).flat_map(|p| [k * (p[0] - p[2]), p[1], k * (p[0] + p[2])]).collect()
    }

    #[test]
    fn solids_that_cross_clash_and_those_that_only_touch_do_not() {
        let wall = boxed([0.0, 0.0, -0.1], [4.0, 3.0, 0.1]);
        // A pipe through the wall; one stopping at its face; one beside it.
        assert!(solids_clash(&wall, &boxed([1.0, 1.0, -1.0], [1.1, 1.1, 1.0]), 0.005));
        assert!(!solids_clash(&wall, &boxed([1.0, 1.0, 0.1], [1.1, 1.1, 1.0]), 0.005));
        assert!(!solids_clash(&wall, &boxed([1.0, 1.0, 0.5], [1.1, 1.1, 1.0]), 0.005));
        // A conduit buried wholly in the wall.
        assert!(solids_clash(&wall, &boxed([1.0, 1.0, -0.02], [2.0, 1.04, 0.02]), 0.005));
        assert!(solids_clash(&boxed([1.0, 1.0, -0.02], [2.0, 1.04, 0.02]), &wall, 0.005));
    }

    #[test]
    fn a_run_at_an_angle_is_judged_by_its_shape_not_the_box_round_it() {
        // A long thin duct on the diagonal: the box round it covers a square 7 m across.
        let duct = turned([0.0, 2.0, -0.2], [10.0, 2.4, 0.2]);
        // A column in that square, well off the diagonal: the boxes overlap, the solids do not.
        let aside = boxed([5.0, 0.0, 1.0], [5.3, 3.0, 1.3]);
        assert!(!solids_clash(&duct, &aside, 0.005));
        // A column on the diagonal is run through.
        let on = boxed([3.4, 0.0, 3.4], [3.7, 3.0, 3.7]);
        assert!(solids_clash(&duct, &on, 0.005));
    }
}
