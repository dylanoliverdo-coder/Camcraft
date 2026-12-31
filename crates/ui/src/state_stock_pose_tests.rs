//! #6884: `CommandKind::SetStock` - the Stock page's shape at a yaw -
//! reaches its quaternion through the app's finite-angle law. It used to
//! call `quat_from_yaw`, which returns the identity for a non-finite angle:
//! the probe that found this ended with status "stock set", an unrotated
//! stock and no diagnostic. This is the punch that proves the guard: the
//! law's own words, no stock landed, a clean history - and, for the finite
//! case beside it, that a real yaw still turns the stock.
//! Provenance: our own tests over our own stock command.
//! Gate map: covers ui::state::state_stock_pose.

use super::*;
use crate::state::CommandKind;

/// The three non-finite angles a stale or pasted field can carry.
const NOT_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// The verb the arm prefixes, and the law's own words.
const VERB: &str = "stock not set:";
const LAW: &str = "rotation angles must be finite";

fn box_shape() -> StockShape {
    StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }
}

fn set_stock(state: &mut State, yaw_deg: f64) {
    state.pending.push_back(CommandKind::SetStock { shape: box_shape(), pos: [0.0, 0.0, 0.0], yaw_deg });
    state.drain_actions();
}

/// The active setup's stock rotation, when a stock landed at all.
fn stock_rot(state: &State) -> Option<[f64; 4]> {
    let e = camcraft_app::setup::stock_entity(&state.world, None)?;
    camcraft_app::model::transform_of(&state.world, &e).map(|l| l.rot)
}

/// SHOULD-FIX 2: a NaN yaw is refused by name, not answered with an
/// unrotated stock that still says "stock set".
#[test]
fn a_non_finite_yaw_refuses_the_stock_and_sets_nothing() {
    for bad in NOT_FINITE {
        let mut state = State::new();
        set_stock(&mut state, bad);
        assert!(state.status.contains(VERB) && state.status.contains(LAW), "{bad}: {}", state.status);
        assert!(stock_rot(&state).is_none(), "{bad}: no stock landed");
        assert!(!state.history.is_dirty() && !state.history.can_undo(), "{bad}: nothing reached the history");
    }
}

/// The control beside it: a finite yaw still lands and really turns the
/// stock - so the test above fails for the guard and not because the
/// command is broken.
#[test]
fn a_finite_yaw_still_sets_the_stock_turned() {
    let mut state = State::new();
    set_stock(&mut state, 90.0);
    assert_eq!(*state.status, "stock set", "{}", state.status);
    assert!(state.history.is_dirty(), "one undoable step");
    let rot = stock_rot(&state).expect("the stock landed");
    // The stock's local +X comes out along world +Y: the yaw was applied.
    let x = camcraft_app::geometry::quat_rotate_point(rot, Point3::new(1.0, 0.0, 0.0));
    assert!(
        [x.x, x.y - 1.0, x.z].iter().all(|v| v.abs() < 1e-12),
        "turned 90 about Z, not left upright: {x:?}"
    );
}

/// Owner, 23 Dec: a lathe's proposed bar has 25 mm to clamp at the chuck side,
/// as a value of the Stock group. A bar that somebody stated without it reads
/// 0, so an edit of its other field adds nothing.
#[test]
fn a_lathes_bar_reads_its_margin_and_its_length_to_clamp() {
    use camcraft_app::commands::{ImportModel, LoadMachine};
    use camcraft_app::geometry::{Mesh, cube};
    use camcraft_app::stock_fit::{FitKind, fit_command};
    let mut state = State::new();
    let part = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 40.0));
    state.history.execute(&state.world, ImportModel::from_mesh("part", Mesh::from_facets(part.facets.to_vec())));
    let lathe = camcraft_app::machine::Machine { model: "L".into(), kind: Some("lathe".into()), ..Default::default() };
    state.history.execute(&state.world, LoadMachine::new(&state.world, "l.mch".into(), Some(lathe)).expect("lathe"));
    state.history.execute(&state.world, camcraft_app::stock_proposal::propose(&state.world, 2.0).expect("a bar"));
    let read = |state: &mut State| {
        state.doc_version += 1;
        state.sync_setup_ui();
        (state.stock_ui.fit_margin, state.stock_ui.fit_clamp, state.stock_ui.fixed)
    };
    assert_eq!(read(&mut state), (2.0, 25.0, false), "the room around the model, no fixed size");
    let (stated, _) = fit_command(&state.world, FitKind::Cylinder(3.0)).expect("fits");
    state.history.execute(&state.world, stated);
    assert_eq!(read(&mut state), (3.0, 0.0, false), "a stated bar stays as it is");
}
