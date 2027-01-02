//! The pins of #9941: the search of a leaning tool said "clear" for a tool in
//! the steel, and "hit" for a tool in the air. The figures are the ones that
//! the issue and the pre-read of #9987 measured, with all digits.
//!
//! Provenance: our own test design.

use super::super::distance::gjk_distance_bounded;
use super::{neg, separated, Boxed, Support, SweptBand, Tri, UP, V};
use crate::fixture_mesh::FixtureMesh;
use crate::geometry::{Point3, Triangle};

#[path = "gjk_judge.rs"]
mod judge;
#[path = "gjk_random_tests.rs"]
mod random;

use judge::{along, inner, length, Judge, Rng};

const MARGIN: f64 = 0.05;

/// The pair of the pre-read: the triangle is 5.8 mm and more in the tool.
fn in_the_steel() -> (SweptBand, [V; 3]) {
    (
        SweptBand {
            p0: [-38.35611960133572, -26.73412935348596, 58.92445561984093],
            p1: [-37.37235362794581, -42.32436013358401, 77.96679537445624],
            a: [-0.6498122309456452, -0.7353268695440337, 0.19245378520573492],
            lo: 0.0,
            hi: 40.0,
            r: 31.5,
        },
        [
            [-26.000327866805286, -32.71233916727068, 110.5929228469636],
            [-22.188721405747494, -50.788781509349164, 54.3962351570573],
            [8.648389734720375, -78.2042217545819, 53.76762779314945],
        ],
    )
}

fn judge_of<'a>(band: &SweptBand, corners: &'a [V]) -> Judge<'a> {
    Judge { p0: band.p0, p1: band.p1, a: band.a, lo: band.lo, hi: band.hi, r: band.r, corners }
}

#[test]
fn a_leaning_tool_in_the_steel_is_never_clear() {
    let (band, tri) = in_the_steel();
    let deep = -judge_of(&band, &tri).near(&mut Rng(1), 4000);
    assert!(deep > 5.8, "the judge finds a point of the triangle {deep} mm in the tool");
    assert!(!separated(&band, &Tri(tri), MARGIN), "a tool in the steel read as clear");
}

#[test]
fn the_clearance_of_a_leaning_tool_in_the_steel_is_none() {
    let (band, tri) = in_the_steel();
    let said = gjk_distance_bounded(&band, &Tri(tri), f64::INFINITY);
    assert!(said <= 1e-9, "{said} mm of air for a tool in the steel");
}

/// A closed solid of the issue: one facet lies in the tool.
#[test]
fn a_closed_solid_that_a_leaning_tool_cuts_is_met() {
    let p = |c: V| Point3::new(c[0], c[1], c[2]);
    let c = [
        [-28.283659955533665, 23.01438673171944, -21.28428427401257],
        [-30.08876362871573, 3.503353018527573, -8.639497596714866],
        [-28.49543826409497, 20.702313000798757, -19.785529903203894],
        [-0.13901355879822574, 83.43240335984429, 196.6051137839908],
    ]
    .map(p);
    let facets = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]].map(|[i, j, k]| Triangle { a: c[i], b: c[j], c: c[k] });
    let mesh = FixtureMesh::build(&facets).expect("a closed solid");
    let tip = p([-23.494184851959186, -16.219986212317252, -18.25603306864696]);
    let axis = [-0.05957014206915923, 0.1826884155094817, -0.9813645301377544];
    assert!(mesh.band_meets_along(tip, tip, axis, 0.0, 40.0, 31.5, MARGIN), "the solid in the tool read as clear");
}

/// A direction along the axis, or off it by rounding only, has no radial part.
/// The support point stays on the tool, and no point of the tool is farther.
#[test]
fn a_support_point_is_a_point_of_the_tool_and_the_farthest_one() {
    let mut rng = Rng(0x9941);
    for i in 0..40_000 {
        let size = [1.0, 1e-3, 1e6][i % 3];
        let a = rng.direction();
        let p0 = rng.point(50.0 * size);
        let p1 = if i % 2 == 0 { p0 } else { along(p0, rng.direction(), rng.within(0.0, 20.0) * size) };
        let band = SweptBand { p0, p1, a, lo: -3.0 * size, hi: 40.0 * size, r: 31.5 * size };
        let off = [0.0, 1e-17, 1e-16, 1e-15, 1e-13, 1e-12, 1e-11, 1e-8, 1e-3, 1.0][i % 10];
        let long = 10f64.powf(rng.within(-9.0, 9.0));
        let d = along(a, rng.direction(), off).map(|c| c * long);
        for d in [d, neg(d)] {
            let w = band.support(d);
            let u = d.map(|c| c / length(d));
            // The farthest that the tool goes along `u`, in closed form.
            let far = -judge_of(&band, &[[0.0; 3]]).gap_along(neg(u));
            assert!((inner(u, w) - far).abs() <= 1e-10 * size, "off {off}: {} for {far}", inner(u, w));
            let up = [p0, p1].map(|p| inner(along(w, p, -1.0), a));
            assert!(up.iter().any(|h| (band.lo - 1e-10 * size..=band.hi + 1e-10 * size).contains(h)), "off {off}: {up:?} along the axis");
        }
    }
}

/// What is not a proof is "not clear".
#[test]
fn nothing_that_cannot_be_read_is_clear() {
    let far = Tri([[500.0, 0.0, 0.0], [510.0, 0.0, 0.0], [500.0, 10.0, 0.0]]);
    let lean = judge::normal([0.6, 0.0, 0.8], [0.0, 1.0, 0.0]);
    let good = SweptBand { p0: [0.0; 3], p1: [0.0; 3], a: lean, lo: 0.0, hi: 40.0, r: 8.0 };
    assert!(separated(&good, &far, MARGIN), "the pair is clear before its numbers go bad");
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e200] {
        let bands = [
            SweptBand { p0: [bad, 0.0, 0.0], ..good },
            SweptBand { p1: [0.0, bad, 0.0], ..good },
            SweptBand { a: [bad, 0.0, 0.0], ..good },
            SweptBand { hi: bad, ..good },
            SweptBand { r: bad, ..good },
        ];
        for band in bands {
            assert!(!separated(&band, &far, MARGIN), "{band:?} read as clear");
        }
        assert!(!separated(&good, &Tri([[bad, 0.0, 0.0], far.0[1], far.0[2]]), MARGIN));
        assert!(!separated(&good, &Boxed { lo: [bad, 0.0, 0.0], hi: [bad, 10.0, 10.0] }, MARGIN));
        assert!(!separated(&good, &far, bad), "a margin of {bad}");
    }
}

/// The two sides of the margin, for an upright tool and a leaning one.
#[test]
fn contact_and_the_margin_itself_are_not_clear() {
    let lean = Rng(3).direction();
    for a in [UP, lean] {
        let e = judge::normal(a, [1.0, 0.0, 0.0]);
        let e = e.map(|c| c / length(e));
        let f = judge::normal(a, e);
        for (gap, clear) in [(-5.0, false), (0.0, false), (0.04, false), (0.05, false), (0.050_001, true), (3.0, true)] {
            let at = a.map(|c| -c * gap);
            let tri = Tri([along(at, e, 20.0), along(at, f, 20.0), along(along(at, e, -20.0), f, -20.0)]);
            let band = SweptBand { p0: [0.0; 3], p1: along([0.0; 3], e, 5.0), a, lo: 0.0, hi: 40.0, r: 8.0 };
            assert_eq!(separated(&band, &tri, MARGIN), clear, "axis {a:?}, gap {gap}");
            let said = gjk_distance_bounded(&band, &tri, f64::INFINITY);
            assert!((said - gap.max(0.0)).abs() <= 1e-8, "axis {a:?}: {said} mm of air for {gap}");
        }
    }
}
