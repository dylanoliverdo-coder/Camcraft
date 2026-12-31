//! #7779: 2D Contour under In control and Wear compensation on the roughed
//! round pocket, on both planners (moved out of `planner_compare.rs` to keep
//! it under 400 lines, #8185). Provenance: our own tests, specced from the
//! issue's acceptance checks.

use super::{FACETS, OP, POCKET_R, TOOL, pocket_block, pocket_job};
use camcraft_app::machining2d::Lead;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, OpParams};

/// #7779: under Wear the old planner and V2 each program one span a level,
/// engaged and cancelled on straight leads of the length asked, on the same
/// side, over the centre moves. Under In control V2 programs the part
/// contour (the wall) through the same room law; on this faceted round
/// wall the old planner refuses by name, as its seam is not on a straight
/// cut (V2 starts each lap in the middle of a straight edge).
#[test]
fn v2_contour_under_control_and_wear_programs_the_span_of_the_old_planner_form() {
    use camcraft_app::links::Compensation;
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, _h) = pocket_job(Some(TOOL), pocket_block());
    let e = model::find_by_name(&world, OP).expect("op");
    let base = model::operation_of(&world, &e).expect("operation");
    for c in [Compensation::Control, Compensation::Wear] {
        let mut op = base.clone();
        if let OpParams::Contour { lead, links, .. } = &mut op.params {
            *lead = Lead::Perpendicular { length: 4.0 };
            links.approach.compensation = c;
        }
        let mut seen = Vec::new();
        for v2 in [false, true] {
            set_planner_choice(&world, v2);
            let planned = operation::generate(&world, &op, OP);
            if c == Compensation::Control && !v2 {
                let why = planned.err().map(|e| e.to_string()).unwrap_or_default();
                assert!(why.contains("control compensation needs the ring seam on a straight run"), "{why}");
                continue;
            }
            let (path, _) = planned.unwrap_or_else(|e| panic!("{c:?}, V2 {v2}: {e}"));
            for s in &path.comps {
                assert_eq!((s.wear, s.radius), (c == Compensation::Wear, 3.0), "{c:?}, V2 {v2}");
                for m in [path.moves[s.first], path.moves[s.last]] {
                    let len = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
                    assert!(m.arc.is_none() && (len - 4.0).abs() < 1e-6, "{c:?}, V2 {v2}: a straight lead of 4 mm: {m:?}");
                }
                if c == Compensation::Control {
                    for m in &s.programmed[..s.programmed.len() - 1] {
                        let r = m.to.x.hypot(m.to.y);
                        assert!(r <= POCKET_R + 0.01 && r >= POCKET_R * (std::f64::consts::PI / FACETS as f64).cos() - 0.01, "{c:?}, V2 {v2}: on the wall: {m:?}");
                    }
                } else {
                    assert_eq!(s.programmed, path.moves[s.first..=s.last].to_vec(), "{c:?}, V2 {v2}: wear programs the centre moves");
                }
            }
            seen.push((path.comps.len(), path.comps.first().map(|s| s.side)));
        }
        assert!(seen.iter().all(|k| k.0 > 0 && *k == seen[0]), "{c:?}: one span a level on the same side: {seen:?}");
    }
}
