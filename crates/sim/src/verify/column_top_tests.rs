// Provenance: our own analytic fixtures (cubes and a pyramid) for issue #9327.
use super::*;
use crate::geometry::{Point3, cube};

fn block(a: (f64, f64, f64), b: (f64, f64, f64)) -> Vec<Triangle> {
    cube(Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2)).facets.to_vec()
}

/// A pyramid on Z 0 with its apex at (5, 5, 10), sides 10 mm.
fn pyramid() -> Vec<Triangle> {
    let c = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)].map(|(x, y)| Point3::new(x, y, 0.0));
    let apex = Point3::new(5.0, 5.0, 10.0);
    let mut f: Vec<Triangle> = (0..4).map(|k| Triangle::new(c[k], c[(k + 1) % 4], apex)).collect();
    f.extend([Triangle::new(c[0], c[2], c[1]), Triangle::new(c[0], c[3], c[2])]);
    f
}

/// One closed shell with an overhang: a foot (X 0 to 10, Z 0 to 5), a post (X 0 to 4)
/// and a roof (X 0 to 20, Z 8 to 12), Y 0 to 10. `at` places each corner.
pub(in crate::verify) fn overhang(at: impl Fn(f64, f64, f64) -> Point3) -> Vec<Triangle> {
    let c = [(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (4.0, 5.0), (4.0, 8.0), (20.0, 8.0), (20.0, 12.0), (0.0, 12.0)];
    let p = |k: usize, y: f64| at(c[k].0, y, c[k].1);
    let mut f = Vec::new();
    for [i, j, k] in [[0, 1, 3], [1, 2, 3], [0, 3, 4], [0, 4, 7], [4, 5, 6], [4, 6, 7]] {
        f.push(Triangle::new(p(i, 0.0), p(j, 0.0), p(k, 0.0)));
        f.push(Triangle::new(p(i, 10.0), p(k, 10.0), p(j, 10.0)));
    }
    for k in 0..8 {
        let n = (k + 1) % 8;
        f.push(Triangle::new(p(k, 0.0), p(k, 10.0), p(n, 10.0)));
        f.push(Triangle::new(p(k, 0.0), p(n, 10.0), p(n, 0.0)));
    }
    f
}

fn over(f: &[Triangle], x: f64, y: f64) -> Over {
    ColumnTops::new(f).expect("one closed shell").over(Point2::new(x, y))
}

#[test]
fn a_sloped_side_answers_its_own_height_and_the_open_field_nothing() {
    for (x, y) in [(5.0, 1.0), (1.5, 4.0), (8.0, 6.0), (4.0, 9.5)] {
        let Over::Block { bottom, top } = over(&pyramid(), x, y) else { panic!("one block at {x} {y}") };
        let want = 2.0 * f64::min(x, 10.0 - x).min(y).min(10.0 - y);
        assert!(bottom.abs() < 1e-9 && (top - want).abs() < 1e-9, "{x} {y}: {bottom} {top}, not {want}");
    }
    assert_eq!(over(&pyramid(), 11.0, 5.0), Over::Nothing);
    assert_eq!(over(&pyramid(), -500.0, 5.0), Over::Nothing, "far outside the grid");
}

#[test]
fn an_overhang_is_not_one_block() {
    let f = overhang(Point3::new);
    assert_eq!(over(&f, 7.0, 6.0), Over::Unsure, "the roof over the foot");
    assert_eq!(over(&f, 2.0, 6.5), Over::Block { bottom: 0.0, top: 12.0 });
    assert_eq!(over(&f, 15.0, 7.0), Over::Block { bottom: 8.0, top: 12.0 }, "the roof alone: its under side is named");
}

#[test]
fn a_point_near_an_edge_or_a_mesh_that_is_not_one_shell_is_not_placed() {
    let f = block((0.0, 0.0, 0.0), (10.0, 10.0, 5.0));
    for (x, y) in [(10.0, 4.0), (10.0 + 0.5 * EDGE, 4.0), (10.0 - 0.5 * EDGE, 4.0), (0.0, 0.0), (f64::NAN, 4.0)] {
        assert_eq!(over(&f, x, y), Over::Unsure, "{x} {y}");
    }
    assert_eq!(over(&f, 10.0 + 3.0 * EDGE, 4.0), Over::Nothing);
    let lid: Vec<Triangle> = f.iter().filter(|t| t.normal().z > 0.0).copied().collect();
    assert!(ColumnTops::new(&lid).is_none(), "a top without a bottom");
    let walls: Vec<Triangle> = f.iter().filter(|t| t.normal().z.abs() < 0.5).copied().collect();
    assert!(walls.len() == 8 && ColumnTops::new(&walls).is_none(), "walls without lids");
    let two_sided: Vec<Triangle> = walls.iter().flat_map(|t| [*t, Triangle::new(t.a, t.c, t.b)]).collect();
    assert!(ColumnTops::new(&two_sided).is_none(), "walls with two sides");
    let mut twice = f.clone();
    twice.extend(block((0.0, 0.0, 1.0e-9), (10.0, 10.0, 5.0 + 1.0e-9)));
    assert!(ColumnTops::new(&twice).is_none(), "a second copy, moved by a millionth of a micron");
    for k in 0..f.len() {
        let mut hole = f.clone();
        hole.remove(k);
        assert!(ColumnTops::new(&hole).is_none(), "facet {k} is missing");
        let mut flipped = f.clone();
        flipped[k] = Triangle::new(f[k].a, f[k].c, f[k].b);
        assert!(ColumnTops::new(&flipped).is_none(), "facet {k} is flipped");
    }
    let mut bad = f.clone();
    bad[0].a.x = f64::NAN;
    assert!(ColumnTops::new(&bad).is_none() && ColumnTops::new(&[]).is_none());
}
