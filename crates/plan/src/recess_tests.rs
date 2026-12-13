//! Synthetic side opening fixtures. Provenance: work association regression.
use super::*;
fn pad(face: usize, z: f64, up: bool, x: f64) -> Plane {
    Plane {
        face,
        z,
        up,
        triangles: vec![
            [[x, 0.], [x + 4., 0.], [x, 4.]],
            [[x + 4., 0.], [x, 4.], [x + 4., 4.]],
        ],
    }
}
fn case() -> Query {
    Query {
        planes: vec![pad(1, 1., true, 0.), pad(2, 5., false, 0.)],
        discs: vec![],
    }
}
#[test]
fn gap_requires_both_opposing_faces() {
    let mut q = case();
    assert_eq!(q.pairs().unwrap()[0].overlap_mm2, 16.);
    q.planes[1].up = true;
    assert!(q.pairs().unwrap().is_empty());
    q.planes[1] = pad(2, 5., false, 6.);
    assert!(q.pairs().unwrap().is_empty());
    q.planes[1] = pad(2, 0., false, 0.);
    assert!(q.pairs().unwrap().is_empty());
}
#[test]
fn cannot_span_intervening_material() {
    let mut q = case();
    q.planes.push(pad(3, 3., false, 0.));
    let gaps = q.pairs().unwrap();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].faces, [1, 3]);
}
#[test]
fn disc_feed_inside_gap_requires_height_and_overlap() {
    let mut q = case();
    for (x, z, thickness) in [(5., 1., 3.), (7., 1., 3.), (5., 0., 3.), (5., 2., 4.)] {
        q.discs.push(Disc {
            radius: 2.,
            thickness,
            feeds: vec![[[x, 0., z], [x, 4., z]]],
        });
    }
    assert_eq!(q.pairs().unwrap()[0].feed_indices, vec![0]);
    q.discs[0].radius = f64::NAN;
    assert!(q.pairs().is_err());
}
