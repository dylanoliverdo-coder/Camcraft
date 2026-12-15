//! #6168: the Rotary Offset refusal reads a facet as axially flat by a
//! tolerance of the part's own size, never by an exact zero (#6381
//! review). A bore step that a rotation spreads by rounding, or one with
//! a bevel too small to put a cover ray beside, sits under the plain
//! outer wall: it is not stock beside the model. An outer groove under
//! the same rotations and bevels is still refused by name.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (rotary offset
//! refusal on the unwrapped stock radius, flatness tolerance of the
//! cover rays).
//! Lane shape (M4.4): all tests here run in seconds.
//! Provenance: the fixtures are this crate's own revolves, turned by
//! plain rotation matrices; no vendor material.

use super::rotary_uncut::{
    control, narrow_groove_tube, params, refused, revolve, square_groove_tube, stepped_bore_tube,
    stock_at,
};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining3d::Pocket3DParams;
use camcraft_motion::multiaxis::rotary_offset_in;

type Turn = fn(Point3) -> Point3;

fn about_x(p: Point3, deg: f64) -> Point3 {
    let (s, c) = deg.to_radians().sin_cos();
    Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

/// The bar laid flat (its axis off world Z into XY), then turned `deg`
/// about world Z.
fn laid(p: Point3, deg: f64) -> Point3 {
    let (s, c) = deg.to_radians().sin_cos();
    let (x, y) = (p.z, p.y);
    Point3::new(x * c - y * s, x * s + y * c, -p.x)
}

fn still(p: Point3) -> Point3 {
    p
}

/// Each placement: tilted about X, laid flat in XY, and both off the
/// round angles.
const TURNS: [(&str, Turn); 4] = [
    ("30 deg about X", |p| about_x(p, 30.0)),
    ("47.3 deg about X", |p| about_x(p, 47.3)),
    ("laid at 20 deg in XY", |p| laid(p, 20.0)),
    ("laid at 73.1 deg in XY", |p| laid(p, 73.1)),
];

/// The standing bar, one tilt and one laid placement.
const SOME: [(&str, Turn); 3] = [("standing", still), TURNS[0], TURNS[2]];

fn turned(f: &[Triangle], m: Turn) -> Vec<Triangle> {
    f.iter()
        .map(|t| Triangle::new(m(t.a), m(t.b), m(t.c)))
        .collect()
}

/// The window is wider than the work, so the work's own stations rule.
fn open_window() -> Pocket3DParams {
    let mut p = params(8.0);
    p.top_z = 1000.0;
    p.bottom_z = -1000.0;
    p.clearance_z = 2000.0;
    p
}

/// The bore step of a turned tube is a radial face whose stations differ
/// by rounding only. It sits under the plain r5 outer wall (review probe
/// P1a: refused before, with no cover ray cast).
#[test]
fn a_turned_stepped_bore_tube_is_not_stock_beside_the_model() {
    for (name, m) in TURNS {
        let part = turned(&stepped_bore_tube(), m);
        let stock = turned(&stock_at(8.0), m);
        let path = rotary_offset_in(&part, Some(&stock), &open_window(), &control())
            .unwrap_or_else(|e| panic!("{name}: the bore step is inside the outer wall: {e}"));
        assert!(!path.moves.is_empty(), "{name}");
    }
}

/// The stepped-bore tube, its step face leaning `bevel` mm along the axis.
fn bevelled_bore_tube(bevel: f64) -> Vec<Triangle> {
    revolve(
        16,
        &[
            (3.0, 0.0),
            (5.0, 0.0),
            (5.0, 24.0),
            (3.5, 24.0),
            (3.5, 10.0 + bevel),
            (3.0, 10.0),
            (3.0, 0.0),
        ],
    )
}

/// A bevel on the bore step, from under the rounding of the stations up
/// to a visible one, never makes the bore stock beside the model (review
/// probe P1c at 1e-11). Each size between is read too, so that no band
/// of bevels falls between "flat" and "wide enough for a cover ray".
/// Not read: 1e-6 to 3e-6 on a tilted bar, where the wrap's own vertex
/// weld (`rotary_seam`, not this refusal) names the mesh open.
#[test]
fn a_bevelled_bore_step_is_not_stock_beside_the_model() {
    for bevel in [
        1e-14, 1e-13, 1e-12, 1e-11, 3e-11, 5e-11, 1e-10, 3e-10, 1e-9, 1e-8, 1e-7, 1e-5, 1e-3, 0.2,
    ] {
        let part = bevelled_bore_tube(bevel);
        for (name, m) in SOME {
            let path = rotary_offset_in(
                &turned(&part, m),
                Some(&turned(&stock_at(8.0), m)),
                &open_window(),
                &control(),
            )
            .unwrap_or_else(|e| panic!("bevel {bevel:e}, {name}: the bore is covered: {e}"));
            assert!(!path.moves.is_empty(), "bevel {bevel:e}, {name}");
        }
    }
}

/// A square groove cut from the bore out to r4.97, under a thin plain r5
/// wall. Its radial walls reach the refusal floor (r4.95), so they can
/// cover: turned, their stations differ by rounding, and only the
/// flatness tolerance keeps them from closing the cover ray of their own
/// bore vertices. The outside is a plain cylinder in each placement.
///
/// The second groove has sloping walls that stop 1e-11 mm UNDER the
/// floor, so they cannot cover. Their slope must not bound the cover ray
/// of their top vertices to nothing: only a facet that can cover does.
#[test]
fn a_bore_groove_up_to_the_floor_is_not_stock_beside_the_model() {
    let under = 4.95 - 1e-11;
    for (kind, groove) in [
        ("square, past the floor", [(4.97, 12.0), (4.97, 10.0)]),
        ("sloped, under the floor", [(under, 11.5), (under, 10.5)]),
    ] {
        let mut meridian = vec![(3.0, 0.0), (5.0, 0.0), (5.0, 24.0), (3.0, 24.0), (3.0, 12.0)];
        meridian.extend(groove);
        meridian.extend([(3.0, 10.0), (3.0, 0.0)]);
        let part = revolve(16, &meridian);
        for (name, m) in [("standing", still as Turn)].into_iter().chain(TURNS) {
            let stock = turned(&stock_at(8.0), m);
            let path =
                rotary_offset_in(&turned(&part, m), Some(&stock), &open_window(), &control())
                    .unwrap_or_else(|e| panic!("{kind}, {name}: under the outer wall: {e}"));
            assert!(!path.moves.is_empty(), "{kind}, {name}");
        }
    }
}

/// Control: the flatness tolerance does not hide a real groove. The
/// narrow V-walled and the square-walled outer grooves on a tube are
/// refused by name under each turn.
#[test]
fn a_turned_outer_groove_on_a_tube_is_still_refused() {
    for (name, m) in TURNS {
        for (kind, part) in [
            ("V-walled", narrow_groove_tube()),
            ("square", square_groove_tube()),
        ] {
            let err = rotary_offset_in(
                &turned(&part, m),
                Some(&turned(&stock_at(8.0), m)),
                &open_window(),
                &control(),
            )
            .expect_err("the stock stands in the outer groove");
            assert!(refused(&err), "{name}, {kind} groove: {err}");
            assert!(err.ghost().is_some(), "{name}, {kind} groove: {err}");
        }
    }
}

/// Control: an outer groove whose walls lean `bevel` mm along the axis
/// is refused for each bevel, the ones under the flatness tolerance too.
#[test]
fn an_outer_groove_with_bevelled_walls_is_still_refused() {
    for bevel in [0.0, 1e-13, 1e-11, 5e-11, 1e-10, 1e-9, 1e-7, 1e-5, 1e-3] {
        let part = revolve(
            16,
            &[
                (0.0, 0.0),
                (5.0, 0.0),
                (5.0, 10.0),
                (3.0, 10.0 + bevel),
                (3.0, 10.3 - bevel),
                (5.0, 10.3),
                (5.0, 24.0),
                (0.0, 24.0),
            ],
        );
        for (name, m) in SOME {
            let stock = turned(&stock_at(8.0), m);
            match rotary_offset_in(&turned(&part, m), Some(&stock), &open_window(), &control()) {
                Ok(_) => panic!("bevel {bevel:e}, {name}: the stock stands in the groove"),
                Err(err) => assert!(refused(&err), "bevel {bevel:e}, {name}: {err}"),
            }
        }
    }
}
