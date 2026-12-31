//! Places that are cut where they stand: the ends of a slot and the centre of a round
//! pocket. Another door gives the operation another Source under the page. The place
//! is nearer to that body than Generate takes a start, and it is still not on it.
//! Gate map: covers ui::op_draft, app::commands::turn_places.
//! Provenance: our own page law. Block A is from Y-15 to Y15 and block B from Y25 to
//! Y55, and the tool is 6 mm.

use camcraft_app::commands::turn_places::Lost;
use camcraft_app::commands::{CreateOperation, DeleteOperation, EditOperationLinks};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::{model, posting};

use super::new_source::{A, frames, job, note, plate};
use super::turn_doors::nc_points;
use super::{live, open};
use crate::state::State;

/// The slot, or the centre, at `y`.
fn stand(params: &mut OpParams, y: f64) {
    match params {
        OpParams::Slot { a, b, .. } | OpParams::TrochoidalSlot { a, b, .. } => (*a, *b) = (Point2::new(-10.0, y), Point2::new(10.0, y)),
        OpParams::Circular { center, .. } => *center = Point2::new(5.0, y),
        other => panic!("{other:?}"),
    }
}

/// "Cut" on block A at Y0, 2 mm deep in the stock over the blocks.
fn cut(kind: OpType) -> State {
    let mut st = job(OpType::Slot, plate(A, (0.0, 40.0)));
    let mut params = operation::seed_params(kind.ordinal());
    let tool = model::find_by_name(&st.world, "EM-0600-4FL").and_then(|e| model::tool_of(&st.world, &e)).unwrap();
    operation::seed_for_tool(&st.world, &mut params, &tool);
    stand(&mut params, 0.0);
    match &mut params {
        OpParams::Slot { width, top_z, bottom_z, clearance_z, .. } | OpParams::TrochoidalSlot { width, top_z, bottom_z, clearance_z, .. } => {
            *width = 10.0;
            (*top_z, *bottom_z, *clearance_z) = (Height::fixed(5.0), Height::fixed(3.0), Height::fixed(25.0));
        }
        OpParams::Circular { radius, top_z, bottom_z, clearance_z, .. } => {
            *radius = 6.0;
            (*top_z, *bottom_z, *clearance_z) = (Height::fixed(5.0), Height::fixed(3.0), Height::fixed(25.0));
        }
        other => panic!("{other:?}"),
    }
    st.execute_edit(DeleteOperation::new(&st.world, "Cut").unwrap());
    st.execute_edit(CreateOperation::new(&st.world, "Cut", "EM-0600-4FL", SrcRef::Entity("A".into()), params).unwrap());
    open(&mut st, "Cut");
    st
}

#[test]
fn what_is_cut_where_it_stands_does_not_go_to_a_near_source() {
    for kind in [OpType::Slot, OpType::TrochoidalSlot, OpType::Circular] {
        for (y, other) in [(13.5, true), (5.0, true), (13.5, false)] {
            let mut st = cut(kind);
            let stored = live(&st, "Cut").params;
            stand(&mut st.op_ui.params, y);
            frames(&mut st, 1);
            if other {
                st.execute_edit(EditOperationLinks::new(&st.world, "Cut", None, Some(SrcRef::Entity("B".into()))).unwrap());
                frames(&mut st, 1);
            }
            st.apply_operation_params("Cut");
            frames(&mut st, 1);
            st.generate_operation("Cut");
            st.settle();
            let posted = posting::post_setup_unwritten(&st.world);
            if other {
                assert!(posted.is_err() && note(&st) == [Lost::NOTES[4]], "{kind:?} Y{y}: {:?} {}", note(&st), *st.status);
                assert_eq!(live(&st, "Cut").params, stored, "{kind:?} Y{y}");
            } else {
                // Its own block: it is cut round Y13.5, as the page shows it.
                let nc = posted.unwrap_or_else(|e| panic!("{kind:?}: {e}")).program;
                let (lo, hi) = nc_points(&nc).iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
                assert!(((lo + hi) / 2.0 - y).abs() < 0.6 && note(&st).is_empty(), "{kind:?}: Y{lo} to Y{hi}, {:?}", note(&st));
            }
        }
    }
}
