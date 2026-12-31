//! A strap that is drawn inside the block of Setup2, after Setup1 cut its own part lower. With the own
//! stock picked another part lies there, and its block is whole: the post is held, as for one setup alone.
//! Provenance: our own tests.

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel, MarkOperationReviewed, TagFixture};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::fixture_in_work::{CUT_STOCK_WHY, FIXTURE_IN_WORK, judge};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::{setup_stock, tools::catalog};

use super::doc::*;

/// A hole in `setup`, far from a strap at Z12 to Z18 in the edge of its block.
fn strapped(mut d: Doc, setup: usize) -> Doc {
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0400").expect("a drill").1;
    d.h.execute(&d.w, AddTool::new(&d.w, "D", drill).expect("tool"));
    d.on(setup);
    let over = |dz: f64| Height::of(HeightReference::TopOfStock, dz);
    let hole = OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: over(20.0), retract_z: Some(over(5.0)), top_z: over(0.0), bottom_z: None,
        cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 120.0, plunge_feed: 120.0, cross: Vec::new(), picks: Default::default(), deep_peck: None,
        holes: vec![Hole { xy: Point2::new(-5.0, 0.0), radius: 2.0, entry_z: 20.0, floor_z: 16.0, through: false, stepped: false }],
    };
    d.h.execute(&d.w, CreateOperation::new(&d.w, "Hole", "D", SrcRef::Stock, hole).expect("a hole"));
    d.h.execute(&d.w, ImportModel::from_mesh("strap", cube(Point3::new(22.0, -5.0, 12.0), Point3::new(60.0, 5.0, 18.0))));
    d.h.execute(&d.w, TagFixture::new(&d.w, "strap", Some(&name(setup))).expect("a strap"));
    // #10060: the tag asks each operation with the strap in its stock. The user confirms, and the gate is read.
    for (op, _) in camcraft_app::setup::operation_order(&d.w) {
        if let Ok(review) = MarkOperationReviewed::new(&d.w, &op) {
            d.h.execute(&d.w, review);
        }
    }
    d
}

/// Setup1 is cut to Z10, and Setup2 has an equal block.
fn job(pick: bool) -> Doc {
    let mut d = Doc::blocks(&[STEEL, STEEL]);
    d.face_to(1, Some(10.0));
    if pick {
        d.own(2);
    }
    strapped(d, 2)
}

#[test]
fn a_strap_in_the_whole_block_of_another_part_does_not_post() {
    // One setup alone: held, with no word of another setup.
    let alone = judge(&strapped(Doc::blocks(&[STEEL]), 1).w).problems;
    assert!(alone.len() == 1 && alone[0].contains(FIXTURE_IN_WORK) && !alone[0].contains("leaves behind"), "{alone:?}");
    let mut d = job(true);
    let lines = judge(&d.w).problems;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("fixture 'strap' is drawn inside the stock 'Setup2/Stock'"), "{}", lines[0]);
    assert!(lines[0].ends_with("; if it is the part of 'Setup1', let 'Setup2' take what 'Setup1' leaves behind"), "{}", lines[0]);
    assert!(d.program().is_err_and(|why| why.contains(&lines[0])));
    // The way out for the same part.
    d.takes(2);
    assert!(judge(&d.w).problems.is_empty() && d.program().is_ok(), "{:?}", d.program());
}

/// Without a pick it is as before: the strap can stand where Setup1 cut, and the gate says that nobody judged it.
#[test]
fn without_a_pick_the_strap_is_not_judged() {
    let d = job(false);
    assert!(setup_stock::stored(&d.w, "Setup2").is_none());
    let said = judge(&d.w);
    assert!(said.problems.is_empty() && said.not_judged.is_some_and(|line| line.contains(CUT_STOCK_WHY)));
    assert!(d.program().is_ok());
    // Nothing is cut in Setup1: the block of Setup2 is whole, and the line has no way out that says else.
    let mut d = job(true);
    d.suppress(1, true);
    let lines = judge(&d.w).problems;
    assert!(lines.len() == 1 && !lines[0].contains("leaves behind"), "{lines:?}");
}

/// Setup2 is empty, its own stock is picked, and the strap is in Setup3: that whole block lies there.
#[test]
fn a_pick_in_an_empty_setup_before_the_strap_counts() {
    for (pick, cut) in [(true, false), (false, false), (true, true)] {
        let mut d = Doc::blocks(&[STEEL, STEEL, STEEL]);
        d.face_to(1, Some(10.0));
        if pick {
            d.own(2);
        }
        if cut {
            d.face_to(2, Some(11.0));
        }
        let mut d = strapped(d, 3);
        let lines = judge(&d.w).problems;
        // A cut in Setup2 can have made the place for the strap, as without a pick.
        assert_eq!(lines.len(), usize::from(pick && !cut), "{lines:?}");
        assert_eq!(d.program().is_ok(), lines.is_empty());
        if let Some(line) = lines.first() {
            assert!(line.ends_with("let 'Setup2' take what 'Setup1' leaves behind"), "{line}");
            d.takes(2);
            assert!(judge(&d.w).problems.is_empty() && d.program().is_ok());
        }
    }
}

/// In another hold the own stock is a new block, and the line has no word of the part of Setup1: it is not
/// in that hold.
#[test]
fn a_pick_in_another_hold_has_no_part_to_take_over() {
    let mut d = Doc::blocks(&[STEEL, STEEL]);
    d.part();
    d.turned(2);
    d.own(2);
    d.face_to(1, Some(10.0));
    let lines = judge(&strapped(d, 2).w).problems;
    assert!(lines.len() == 1 && lines[0].contains("the stock 'Setup2/Stock'") && !lines[0].contains("leaves behind"), "{lines:?}");
}

/// The strap is in the finished part too: another stock does not end that, so the line does not say it.
#[test]
fn a_strap_in_the_finished_part_has_no_other_stock_as_its_way_out() {
    let mut d = job(true);
    d.h.execute(&d.w, ImportModel::from_mesh("core", cube(Point3::new(22.0, -4.0, 0.0), Point3::new(26.0, 4.0, 16.0))));
    let lines = judge(&d.w).problems;
    assert!(lines.len() == 1 && lines[0].contains("the part 'core' and the stock 'Setup2/Stock'") && !lines[0].contains("leaves behind"), "{lines:?}");
    d.takes(2);
    assert!(judge(&d.w).problems.iter().any(|line| line.contains("the part 'core'")));
}
