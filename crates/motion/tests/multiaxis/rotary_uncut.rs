//! #6168: a Rotary Offset whose every level beside the model is skipped
//! while the stock cylinder stands outside the part is refused by name.
//! Where the stock does not stand outside, the ladder's note stays and
//! the run reads ok. A groove wide enough to cut beside the model stays ok.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (rotary offset
//! refusal on the unwrapped stock radius).
//! Lane shape (M4.4): all tests here run in seconds.
//! Provenance: the groove fixture is this crate's own revolve; the
//! refusal words are the app arm's. No vendor material.

use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{Entry3D, NO_LEVEL_ON_MODEL, Pocket3DParams};
use camcraft_motion::multiaxis::{AxisControl, rotary_offset_developed, rotary_offset_in};

const TAU: f64 = std::f64::consts::TAU;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

pub(super) fn params(tool: f64) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: tool,
        stepover: 0.4 * tool,
        stock_to_leave: 0.0,
        clearance_z: 100.0,
        top_z: 24.0,
        bottom_z: 0.0,
        stepdown: 1.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
    }
}

pub(super) fn control() -> AxisControl {
    AxisControl {
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: None,
    }
}

pub(super) fn revolve(n_circ: usize, meridian: &[(f64, f64)]) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / n_circ as f64;
        p3(r * th.cos(), r * th.sin(), z)
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..n_circ {
            let (a1, a2, b1, b2) = (
                v(j, ra, za),
                v(j + 1, ra, za),
                v(j, rb, zb),
                v(j + 1, rb, zb),
            );
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

/// Skin r5, a 0.3 mm groove at v 10. The 8 mm tool cannot enter it.
fn narrow() -> Vec<Triangle> {
    revolve(
        16,
        &[
            (0.0, 0.0),
            (5.0, 0.0),
            (5.0, 10.0),
            (3.0, 10.15),
            (3.0, 10.45),
            (5.0, 10.6),
            (5.0, 24.0),
            (0.0, 24.0),
        ],
    )
}

/// The same groove, plus a flange at v -8..-6, outside the station
/// window. The flange sets the part's own radius above the skin, so
/// the levels above the groove cut with no separate stock.
fn narrow_with_flange() -> Vec<Triangle> {
    revolve(
        16,
        &[
            (0.0, -8.0),
            (12.0, -8.0),
            (12.0, -6.0),
            (5.0, -6.0),
            (5.0, 0.0),
            (5.0, 10.0),
            (3.0, 10.15),
            (3.0, 10.45),
            (5.0, 10.6),
            (5.0, 24.0),
            (0.0, 24.0),
        ],
    )
}

/// Skin r5, an 8 mm groove the 3 mm tool can enter.
fn wide() -> Vec<Triangle> {
    revolve(
        16,
        &[
            (0.0, 0.0),
            (5.0, 0.0),
            (5.0, 8.0),
            (3.0, 8.2),
            (3.0, 16.0),
            (5.0, 16.2),
            (5.0, 24.0),
            (0.0, 24.0),
        ],
    )
}

/// Vertices at radius `rho` about Z. The wrap reads only that radius.
pub(super) fn stock_at(rho: f64) -> Vec<Triangle> {
    let p = |th: f64, z: f64| p3(rho * th.cos(), rho * th.sin(), z);
    (0..8)
        .map(|j| {
            let a = TAU * j as f64 / 8.0;
            let b = TAU * (j + 1) as f64 / 8.0;
            Triangle::new(p(a, 0.0), p(b, 0.0), p(a, 24.0))
        })
        .collect()
}

/// The refusal names Rotary Offset (#4967), then the ladder's words.
pub(super) fn refused(err: &GenError) -> bool {
    let msg = err.to_string();
    let tail = NO_LEVEL_ON_MODEL
        .strip_prefix("3D Pocket")
        .unwrap_or(NO_LEVEL_ON_MODEL);
    msg.contains(&format!("Rotary Offset{tail}"))
        && !msg.contains("3D Pocket")
        && msg.contains("stock beside the model stays standing")
}

#[test]
fn stock_outside_a_narrow_groove_is_refused_by_name() {
    let part = narrow();
    let stock = stock_at(8.0);
    let p = params(8.0);
    let err = rotary_offset_in(&part, Some(&stock), &p, &control())
        .expect_err("the stock stands outside the part");
    assert!(refused(&err), "{err}");
    assert!(err.ghost().is_some(), "the moves ride the refusal: {err}");
    let dev = rotary_offset_developed(&part, Some(&stock), &p)
        .expect_err("the developed entry refuses too");
    assert!(refused(&dev), "{dev}");
}

#[test]
fn a_flange_outside_the_window_keeps_the_note_and_reads_ok() {
    let path = rotary_offset_in(&narrow_with_flange(), None, &params(8.0), &control())
        .unwrap_or_else(|e| panic!("no stock stands outside the part: {e}"));
    let note = path
        .notes
        .iter()
        .find(|n| n.starts_with(NO_LEVEL_ON_MODEL))
        .unwrap_or_else(|| panic!("the note stays: {:?}", path.notes));
    assert!(note.contains("too narrow for the 8 mm tool"), "{note}");
}

/// A tube: outside r5 plain, the bore steps r3 to r3.5 at v 10. The
/// step is inside the outer wall, so no stock stands beside the model.
pub(super) fn stepped_bore_tube() -> Vec<Triangle> {
    revolve(
        16,
        &[
            (3.0, 0.0),
            (5.0, 0.0),
            (5.0, 24.0),
            (3.5, 24.0),
            (3.5, 10.0),
            (3.0, 10.0),
            (3.0, 0.0),
        ],
    )
}

/// The narrow groove of [`narrow`] on a tube with the same stepped bore.
pub(super) fn narrow_groove_tube() -> Vec<Triangle> {
    revolve(
        16,
        &[
            (2.0, 0.0),
            (5.0, 0.0),
            (5.0, 10.0),
            (3.0, 10.15),
            (3.0, 10.45),
            (5.0, 10.6),
            (5.0, 24.0),
            (2.5, 24.0),
            (2.5, 12.0),
            (2.0, 12.0),
            (2.0, 0.0),
        ],
    )
}

/// A tube whose stepped bore is a V: its floor vertex at r3 sits under
/// the plain r5 outside, so it is covered and no recess.
fn v_bore_tube() -> Vec<Triangle> {
    revolve(
        16,
        &[
            (3.0, 0.0),
            (5.0, 0.0),
            (5.0, 24.0),
            (3.0, 24.0),
            (3.0, 10.3),
            (4.0, 10.15),
            (3.0, 10.0),
            (3.0, 0.0),
        ],
    )
}

#[test]
fn a_v_shaped_bore_under_a_plain_outside_is_not_stock_beside_the_model() {
    let path = rotary_offset_in(
        &v_bore_tube(),
        Some(&stock_at(8.0)),
        &params(8.0),
        &control(),
    )
    .unwrap_or_else(|e| panic!("the bore V is inside the outer wall: {e}"));
    assert!(!path.moves.is_empty());
}

#[test]
fn a_stepped_bore_under_a_plain_outside_is_not_stock_beside_the_model() {
    let path = rotary_offset_in(
        &stepped_bore_tube(),
        Some(&stock_at(8.0)),
        &params(8.0),
        &control(),
    )
    .unwrap_or_else(|e| panic!("the bore step is inside the outer wall: {e}"));
    assert!(!path.moves.is_empty());
}

#[test]
fn a_narrow_outer_groove_on_a_tube_is_still_refused() {
    let err = rotary_offset_in(
        &narrow_groove_tube(),
        Some(&stock_at(8.0)),
        &params(8.0),
        &control(),
    )
    .expect_err("the outer groove stands uncut whatever the bore is");
    assert!(refused(&err), "{err}");
}

/// Skin r5, a 0.3 mm groove at v 10 with square (radial) walls: every
/// floor vertex sits on a rim station, where the outer wall's top edge
/// runs along its radial ray (#6381 review).
fn square_groove(n_circ: usize) -> Vec<Triangle> {
    revolve(
        n_circ,
        &[
            (0.0, 0.0),
            (5.0, 0.0),
            (5.0, 10.0),
            (3.0, 10.0),
            (3.0, 10.3),
            (5.0, 10.3),
            (5.0, 24.0),
            (0.0, 24.0),
        ],
    )
}

/// The square groove of [`square_groove`] on the stepped-bore tube.
pub(super) fn square_groove_tube() -> Vec<Triangle> {
    revolve(
        16,
        &[
            (2.0, 0.0),
            (5.0, 0.0),
            (5.0, 10.0),
            (3.0, 10.0),
            (3.0, 10.3),
            (5.0, 10.3),
            (5.0, 24.0),
            (2.5, 24.0),
            (2.5, 12.0),
            (2.0, 12.0),
            (2.0, 0.0),
        ],
    )
}

#[test]
fn a_square_walled_narrow_groove_is_refused() {
    for n in [16, 64] {
        let err = rotary_offset_in(
            &square_groove(n),
            Some(&stock_at(8.0)),
            &params(8.0),
            &control(),
        )
        .expect_err("the stock beside the square groove stands");
        assert!(refused(&err), "{n} segments: {err}");
    }
}

#[test]
fn a_square_walled_narrow_groove_on_a_tube_is_refused() {
    let err = rotary_offset_in(
        &square_groove_tube(),
        Some(&stock_at(8.0)),
        &params(8.0),
        &control(),
    )
    .expect_err("the outer square groove stands uncut whatever the bore is");
    assert!(refused(&err), "{err}");
}

#[test]
fn a_wide_groove_that_cuts_beside_the_model_stays_ok() {
    let path = rotary_offset_in(&wide(), Some(&stock_at(8.0)), &params(3.0), &control())
        .unwrap_or_else(|e| panic!("a level beside the model cuts: {e}"));
    assert!(
        !path.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)),
        "{:?}",
        path.notes
    );
}
