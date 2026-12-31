//! Cuts a path at the edges of the screen, so that what draws it never sees how far it goes outside.

use super::{look::Area, picture::Point};

/// The part of a path that is inside. Where two sides cross, it stays empty. Fewer than three points are nothing.
pub fn cut(points: Vec<Point>, [left, top, right, bottom]: Area) -> Vec<Point> {
    let edges = [
        (0, left, true),
        (0, right, false),
        (1, top, true),
        (1, bottom, false),
    ];
    edges
        .into_iter()
        .fold(points, |points, (axis, at, is_first)| {
            // How far a point is inside of this edge.
            let inside = |point: &Point| {
                if is_first {
                    point[axis] - at
                } else {
                    at - point[axis]
                }
            };
            if points.iter().all(|point| inside(point) >= 0.) {
                return points;
            }
            let ends = points.iter().cycle().skip(1);
            let mut kept = Vec::with_capacity(points.len() + 4);
            for (one, other) in points.iter().zip(ends) {
                let (from, to) = (inside(one), inside(other));
                if from >= 0. {
                    kept.push(*one);
                }
                if (from >= 0.) != (to >= 0.) {
                    let part = from / (from - to);
                    let mut edge: Point =
                        std::array::from_fn(|axis| one[axis] + (other[axis] - one[axis]) * part);
                    edge[axis] = at;
                    kept.push(edge);
                }
            }
            kept
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = [0., 0., 100., 100.];

    fn size(points: &[Point]) -> f32 {
        let ends = points.iter().cycle().skip(1);
        let sides = points.iter().zip(ends);
        let twice: f32 = sides
            .map(|(one, other)| one[0] * other[1] - other[0] * one[1])
            .sum();
        (twice / 2.).abs()
    }

    #[test]
    fn what_is_inside_stays_as_it_is() {
        let path = vec![[0., 0.], [100., 0.], [50., 100.]];
        assert_eq!(cut(path.clone(), SCREEN), path);
    }

    #[test]
    fn what_is_outside_goes() {
        for far in [[200., 0.], [-200., 0.], [0., 200.], [0., -200.]] {
            let path = [[10., 10.], [90., 10.], [50., 90.]];
            let path = path.map(|[x, y]| [x + far[0], y + far[1]]).to_vec();
            assert!(cut(path, SCREEN).len() < 3, "{far:?}");
        }
    }

    #[test]
    fn a_path_ends_at_each_edge() {
        let around = vec![[-1e6, -1e6], [1e6, -1e6], [1e6, 1e6], [-1e6, 1e6]];
        let cut_off = cut(around, SCREEN);
        assert!((size(&cut_off) - 10_000.).abs() < 1., "{cut_off:?}");
        // A diamond that reaches over all four edges loses its corners.
        let diamond = vec![[50., -25.], [125., 50.], [50., 125.], [-25., 50.]];
        let cut_off = cut(diamond, SCREEN);
        assert_eq!(cut_off.len(), 8);
        assert!((size(&cut_off) - (11_250. - 4. * 625.)).abs() < 1.);
        for [x, y] in cut_off {
            assert!((0.0..=100.).contains(&x) && (0.0..=100.).contains(&y));
        }
        // Edges that are not at 0.
        let around = vec![[-1e6, -1e6], [1e6, -1e6], [1e6, 1e6], [-1e6, 1e6]];
        let mut corners = cut(around, [10., 20., 70., 90.]);
        corners.sort_by(|one, other| one.partial_cmp(other).unwrap());
        for (one, other) in corners
            .iter()
            .zip([[10., 20.], [10., 90.], [70., 20.], [70., 90.]])
        {
            assert!((one[0] - other[0]).abs() < 0.1 && (one[1] - other[1]).abs() < 0.1);
        }
        assert_eq!(corners.len(), 4);
    }
}
