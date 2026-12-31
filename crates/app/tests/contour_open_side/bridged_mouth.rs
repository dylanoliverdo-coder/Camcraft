//! #2494: a Contour riding an open boundary whose chain dips through a
//! keyhole notch - a 6 mm mouth opening into a 16 x 14 mm room - with a
//! 10 mm tool. The offset cannot pass the mouth: it bridges it, the room's
//! walls stay uncut, and the path's notes say so.
//!
//! Gate map (#2494): covers app::operation (contour_open) and
//! motion::machining2d (contour_run_offset).

use super::*;

/// The keyhole part, its top face at z = 5, centred in the stock.
fn keyhole_world() -> World {
    use camcraft_app::geometry::{Mesh, Triangle};
    let poly = [
        (-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (3.0, 15.0), (3.0, 7.0), (8.0, 7.0),
        (8.0, -7.0), (-8.0, -7.0), (-8.0, 7.0), (-3.0, 7.0), (-3.0, 15.0), (-20.0, 15.0),
    ];
    // A hand triangulation over the polygon's own vertices, all CCW.
    let top = [
        (0, 1, 6), (0, 6, 7), (1, 2, 6), (2, 5, 6), (2, 3, 4), (2, 4, 5),
        (0, 7, 11), (11, 7, 8), (11, 8, 9), (11, 9, 10),
    ];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for (a, b, c) in top {
        f.push(Triangle::new(p(poly[a], 5.0), p(poly[b], 5.0), p(poly[c], 5.0)));
        f.push(Triangle::new(p(poly[a], 0.0), p(poly[c], 0.0), p(poly[b], 0.0)));
    }
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 5.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 5.0), p(a, 5.0)));
    }
    world_with(Some(ImportModel::from_mesh("part", Mesh::from_facets(f))), 0.0, 5.0)
}

#[test]
fn an_open_boundary_whose_offset_bridges_a_mouth_says_the_walls_past_it_stay_uncut() {
    let world = keyhole_world();
    let chain = [
        (-20.0, 15.0), (-3.0, 15.0), (-3.0, 7.0), (-8.0, 7.0), (-8.0, -7.0),
        (8.0, -7.0), (8.0, 7.0), (3.0, 7.0), (3.0, 15.0), (20.0, 15.0),
    ];
    let at = |q: [f64; 3], (x, y): (f64, f64)| (q[2] - 5.0).abs() < 1e-6 && (q[0] - x).hypot(q[1] - y) < 1e-6;
    let picks: Vec<GeoSel> = chain
        .windows(2)
        .map(|w| GeoSel { entity: "part".into(), feature: edge_matching(&world, |a, b| at(a, w[0]) && at(b, w[1])) })
        .collect();
    let top = top_face(&world, "part", 5.0);
    let a = AreaControls { open: Some(OpenBoundary { picks, side: ChainSide::Outside }), ..Default::default() };
    let (t, warns) = run(&world, &op(sel("part", top), contour(5.0, 0.0, Side::Auto), a)).expect("the mouth is bridged");
    assert_eq!(warns, 0, "{t:?}");
    let cut: Vec<Point3> = feeds(&t).into_iter().filter(|q| q.z < 5.0 - EPS).collect();
    assert!(!cut.is_empty());
    assert!(cut.iter().all(|q| q.y >= 19.0 - 0.01), "the pass stays above the mouth: {cut:?}");
    assert!(
        t.notes.iter().any(|n| n
            == "contour: the offset bridges a mouth narrower than twice the offset (10.000 mm) - the walls past \
                the mouth are left uncut; use a smaller tool to cut them"),
        "{:?}",
        t.notes
    );
}
