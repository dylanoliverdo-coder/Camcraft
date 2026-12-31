//! #7409: Rotary Flow's radial stock to leave at the kernel. On the
//! helical groove (flanks whose normals are far off the radial) every
//! ball centre stands `r + s` off the mesh, swept between moves, and
//! the passes ride that offset skin; 0 is `rotary_flow` itself, move
//! for move and note for note.
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::Triangle;
use camcraft_motion::multiaxis::{rotary_flow, rotary_flow_leave, AxisControl};

use crate::fixture::*;

/// The nearest a cut move's swept centre comes to the mesh, per move.
pub fn centre_gaps(path: &Toolpath, facets: &[Triangle], r: f64) -> Vec<f64> {
    let mut prev = None;
    let mut out = Vec::new();
    for m in &path.moves {
        let c = center_of(m, r);
        if let (Some(a), Some(b), true) = (prev, c, m.kind != MoveKind::Rapid) {
            out.push(seg_dist(a, b, facets));
        }
        prev = c.or(prev);
    }
    out
}

fn plan(s: Option<f64>) -> Toolpath {
    let facets = groove(N_CIRC, 1, 0.0);
    let pair = root_pair(N_CIRC, 1, 0.0);
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    match s {
        None => rotary_flow(&pair, &facets, &stated_axis(), &q, &AxisControl::default()),
        Some(s) => rotary_flow_leave(&pair, &facets, &stated_axis(), &q, &AxisControl::default(), s),
    }
    .expect("the root band plans")
}

#[test]
fn zero_is_rotary_flow_itself() {
    assert_eq!(plan(Some(0.0)), plan(None));
}

#[test]
fn the_ball_keeps_the_allowance_on_the_groove_flanks() {
    let (facets, s, r) = (groove(N_CIRC, 1, 0.0), 0.4, 3.0);
    let path = plan(Some(s));
    let gaps = centre_gaps(&path, &facets, r);
    let low = gaps.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(low >= r + s - 1e-6, "the swept ball comes {:.6} mm off the groove, inside the allowance", low - r);
    let on = gaps.iter().filter(|g| **g <= r + s + 0.05).count();
    assert!(on * 2 > gaps.len(), "{on} of {} cut moves ride the offset skin", gaps.len());
    assert!(path.notes.iter().any(|n| n.contains("0.400 mm stock to leave")), "{:?}", path.notes);
}

/// #7409 review: the swept REAL ball on the concave groove with a
/// lateral shift, and with a lead: every centre stands `r + s` off the
/// mesh, swept between moves - the guards proved the grown ball there -
/// or the plan is refused by name with the allowance stated (a 5 degree
/// lead on this groove: the grown ball's swept guard fails closed).
#[test]
fn the_real_ball_holds_the_allowance_on_the_groove_with_a_shift_or_a_lead() {
    let (facets, pair, tool, s, r) = (groove(N_CIRC, 1, 0.0), root_pair(N_CIRC, 1, 0.0), ball(6.0), 0.4, 3.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    let mut shifted = params(&tool, Some(2.0));
    shifted.clearance = 20.0;
    shifted.lateral_shift = 0.5;
    let lead = AxisControl { lead_deg: 5.0, ..AxisControl::default() };
    let mut planned = 0;
    for (name, p, c) in [("shift", &shifted, AxisControl::default()), ("lead", &q, lead)] {
        match rotary_flow_leave(&pair, &facets, &stated_axis(), p, &c, s) {
            Ok(path) => {
                planned += 1;
                let low = centre_gaps(&path, &facets, r).into_iter().fold(f64::INFINITY, f64::min);
                assert!(low >= r + s - 1e-6, "{name}: the swept ball comes {:.6} mm off the groove", low - r);
            }
            Err(e) => assert!(e.to_string().contains("planned the ball grown by the 0.400 mm stock to leave"), "{name}: {e}"),
        }
    }
    assert!(planned >= 1, "the shifted groove plans");
}
