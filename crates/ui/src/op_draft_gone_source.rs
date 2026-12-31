//! The place of a page has nothing to lie on any more: the stock is made from
//! another model, the hole is on no plate, or its plate is gone. Nothing is posted
//! at that place without a look at it.
//! Gate map: covers ui::op_draft, app::commands::turn_places.
//! Provenance: our own page law. The hole centres are by hand.

use camcraft_app::commands::turn_places::Lost;
use camcraft_app::commands::{DeleteEntity, EditOperationLinks, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::live;
use super::new_source::{A, frames, job, note, places, plate, post};
use super::turn_doors::agent;
use super::two_bodies::{go, lay, two};
use crate::state::State;

fn holes(st: &mut State, at: &[(f64, f64)]) {
    let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
    let one = holes[0];
    *holes = at.iter().map(|(x, y)| camcraft_app::drilling::Hole { xy: Point2::new(*x, *y), ..one }).collect();
    frames(st, 1);
}

fn apply(st: &mut State) {
    frames(st, 1);
    st.apply_operation_params("Cut");
    frames(st, 1);
}

fn dropped(st: &State) -> bool {
    note(st).iter().any(|n| n == Lost::NOTES[0])
}

/// The stock is made from plate A, and then from plate B, which lies at the same
/// place and has no hole at X15 Y3.
#[test]
fn a_stock_from_another_model_at_the_same_pose_waits() {
    for applied in [true, false] {
        let mut st = job(OpType::Drill, plate([(-15.0, -3.0), (10.0, 0.0)], (0.0, 0.0)));
        let made = |st: &mut State, name: &str| {
            st.execute_edit(SetStock::new(&st.world, StockShape::FromModel { source: name.into() }, Location::default()).unwrap());
            frames(st, 1);
        };
        made(&mut st, "A");
        st.op_ui.set_src(&SrcRef::Stock);
        frames(&mut st, 1);
        if applied {
            apply(&mut st);
            assert_eq!(live(&st, "Cut").src, SrcRef::Stock, "{}", *st.status);
        }
        holes(&mut st, &[(15.0, 3.0)]);
        made(&mut st, "B");
        apply(&mut st);
        assert!(dropped(&st), "{applied}: {:?} {}", note(&st), *st.status);
        let nc = post(&mut st);
        assert!(nc.starts_with("STOP"), "{applied}: {nc}");
    }
}

/// Two plates in one stock. A hole of the page is on none of them: alone, and
/// beside a hole of plate A. Plate A moves, and nothing says where the hole goes.
#[test]
fn a_hole_on_no_plate_is_lost_when_a_plate_moves() {
    for list in [vec![(0.0, 8.0)], vec![(15.0, 3.0), (0.0, 8.0)]] {
        let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
        st.op_ui.set_src(&SrcRef::Stock);
        frames(&mut st, 1);
        holes(&mut st, &list);
        go(&mut st, "A", lay((4.0, 0.0), 0));
        apply(&mut st);
        assert!(dropped(&st), "{list:?}: {:?} {}", note(&st), *st.status);
        let nc = post(&mut st);
        assert!(nc.starts_with("STOP"), "{list:?}: {nc}");
    }
}

/// Two plates in one stock, and one of them is deleted. The hole of the page is on
/// plate A: it is lost with plate A, and it stays when plate B is gone.
#[test]
fn a_hole_is_lost_with_its_plate() {
    for (gone, stays) in [("A", false), ("B", true)] {
        let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
        st.op_ui.set_src(&SrcRef::Stock);
        frames(&mut st, 1);
        apply(&mut st);
        assert_eq!(live(&st, "Cut").src, SrcRef::Stock, "{}", *st.status);
        holes(&mut st, &[(15.0, 3.0)]);
        st.execute_edit(DeleteEntity::unreferenced(&st.world, gone).unwrap());
        apply(&mut st);
        assert_eq!(dropped(&st), !stays, "{gone}: {:?} {}", note(&st), *st.status);
        let nc = post(&mut st);
        if stays {
            assert_eq!(places(&live(&st, "Cut").params), [(15.0, 3.0)], "{nc}");
            assert!(nc == "POST [(15.0, 3.0)]" || nc.starts_with("STOP"), "{nc}");
        } else {
            assert!(nc.starts_with("STOP"), "{gone}: {nc}");
        }
    }
}

/// The setup turns both plates: a list over both goes along as one. And a page
/// without a hole has nothing to lose when one plate moves.
#[test]
fn a_list_over_two_plates_turns_with_the_setup() {
    let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
    st.op_ui.set_src(&SrcRef::Stock);
    frames(&mut st, 1);
    holes(&mut st, &[(15.0, 3.0), (15.0, 43.0)]);
    let before = places(&st.op_ui.params);
    agent(&mut st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] }));
    frames(&mut st, 1);
    let after = places(&st.op_ui.params);
    assert_eq!((after.len(), after[0].1 - after[1].1), (2, before[1].1 - before[0].1), "{after:?} {}", *st.status);
    apply(&mut st);
    assert!(!dropped(&st), "{:?}", note(&st));

    let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
    st.op_ui.set_src(&SrcRef::Stock);
    frames(&mut st, 1);
    holes(&mut st, &[]);
    go(&mut st, "A", lay((4.0, 0.0), 0));
    frames(&mut st, 1);
    assert!(!st.status.contains("could not follow") && places(&st.op_ui.params).is_empty(), "{}", *st.status);
}

/// A slot in the middle of a block, farther from each edge than Generate takes a
/// start. Another door makes the Source smaller, to that block: the slot is on it.
#[test]
fn a_slot_inside_a_block_lies_on_it() {
    let mut st = two(OpType::Slot);
    let OpParams::Slot { a, b, .. } = &mut st.op_ui.params else { panic!("a slot") };
    (*a, *b) = (Point2::new(-10.0, 0.0), Point2::new(10.0, 0.0));
    frames(&mut st, 1);
    st.execute_edit(EditOperationLinks::new(&st.world, "Cut", None, Some(SrcRef::Entity("Plate".into()))).unwrap());
    apply(&mut st);
    assert_eq!(places(&live(&st, "Cut").params), [(-10.0, 0.0), (10.0, 0.0)], "{}", *st.status);
    assert!(!note(&st).iter().any(|n| Lost::NOTES.contains(&n.as_str())), "{:?}", note(&st));
}
