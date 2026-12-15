//! #6131: the Model page's grouped Detect holes. A plate with through,
//! counterbored, and tapped holes lists one group per `(diameter, hole_type)`;
//! one action creates one Drill, Tap, or Thread operation per group, and one
//! Undo removes them all.
//!
//! Gate map (#6131): covers ui::state (state_holes), ui::egui_app
//! (model_holes_page), app::operation::hole_groups.

use std::f64::consts::TAU;

use camcraft_app::commands::{AddTool, ImportModel};
use camcraft_app::drilling::{CycleChoice, HoleType};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{HoleOpKind, OpParams};
use camcraft_app::tools::catalog;
use camcraft_app::units::Unit;

use crate::egui_app::model_holes_row_text;
use crate::state::{CommandKind, State};

fn ring_walls(pts: &[(f64, f64)], z0: f64, z1: f64) -> Vec<Triangle> {
    let mut tris = Vec::with_capacity(pts.len() * 2);
    for i in 0..pts.len() {
        let (x0, y0) = pts[i];
        let (x1, y1) = pts[(i + 1) % pts.len()];
        let a = Point3::new(x0, y0, z0);
        let b = Point3::new(x1, y1, z0);
        let c = Point3::new(x1, y1, z1);
        let d = Point3::new(x0, y0, z1);
        tris.push(Triangle::new(a, b, c));
        tris.push(Triangle::new(a, c, d));
    }
    tris
}

fn circle_cw(cx: f64, cy: f64, r: f64, segs: usize) -> Vec<(f64, f64)> {
    (0..segs)
        .map(|i| {
            let a = -TAU * (i as f64) / (segs as f64);
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

fn plate_state() -> State {
    let mut tris = ring_walls(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0)], 0.0, 10.0);
    for cy in [20.0, 60.0] {
        tris.extend(ring_walls(&circle_cw(20.0, cy, 3.0, 24), 0.0, 10.0));
        tris.extend(ring_walls(&circle_cw(50.0, cy, 3.3, 24), 0.0, 6.0));
        tris.extend(ring_walls(&circle_cw(50.0, cy, 5.5, 24), 6.0, 10.0));
        tris.extend(ring_walls(&circle_cw(80.0, cy, 2.5, 24), 0.0, 10.0));
    }
    let mut state = State::new();
    let mesh = Mesh { facets: tris.into(), solids: Default::default() };
    state.history.execute(&state.world, ImportModel::from_mesh("plate", mesh));
    for name in ["DR-0600", "DR-0660", "TAP-M6"] {
        let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        state.history.execute(&state.world, AddTool::new(&state.world, name, t).expect("add tool"));
    }
    state.doc_version += 1;
    state
}

fn ops(state: &State) -> Vec<String> {
    model::named_entities(&state.world)
        .into_iter()
        .filter(|(_, e)| model::is_operation(&state.world, e))
        .map(|(n, _)| n)
        .collect()
}

#[test]
fn detect_groups_holes_and_creates_one_operation_per_group_in_one_undo_step() {
    let mut state = plate_state();
    assert!(state.hole_scan_for("plate").is_none());

    state.detect_model_holes("plate");
    let groups = state.hole_scan_for("plate").expect("groups").to_vec();
    assert_eq!(groups.len(), 3, "{groups:#?}");
    assert_eq!(groups[0].hole_type, HoleType::Tapped);
    assert_eq!(groups[1].hole_type, HoleType::Through);
    assert_eq!(groups[2].hole_type, HoleType::Counterbored);

    let row0 = model_holes_row_text(0, &groups[0], HoleOpKind::Tap, Unit::Millimeters);
    assert!(row0.contains("5.00") && row0.contains("tapped") && row0.contains("Tap"), "{row0}");
    let row1 = model_holes_row_text(1, &groups[1], HoleOpKind::Drill, Unit::Millimeters);
    assert!(row1.contains("6.00") && row1.contains("through") && row1.contains("Drill"), "{row1}");

    state.create_all_hole_groups("plate");
    state.drain_actions();

    let created = ops(&state);
    assert_eq!(created.len(), 3, "{created:?} ({})", state.status);
    let tap_count = created
        .iter()
        .filter(|name| {
            let e = model::find_by_name(&state.world, name).expect("op");
            matches!(
                model::operation_of(&state.world, &e).expect("op").params,
                OpParams::Drill { cycle: CycleChoice::Tap, .. }
            )
        })
        .count();
    assert_eq!(tap_count, 1, "one Tap operation for the tapped group");

    // One undo removes all three operations.
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    assert!(ops(&state).is_empty(), "one undo removes every group op");
}
