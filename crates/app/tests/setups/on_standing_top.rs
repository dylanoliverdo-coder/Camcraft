//! #9272: a first rapid at the exact height of the stock that an earlier setup
//! left standing slides on that stock, and the rounded number can go under it.
//! Gate map: covers app::operation::on_standing_top and app::operation::first_traverse_live.
//! Provenance: our own blocks, our own numbers.

use super::own_block_in_standing_stock::{ISSUE, Job, above, drill, face, generate, held_at, low_tops, post};
use super::standing_stock_gaps::{drill_in, next};
use super::{CreateOperation, Height, OpParams, SrcRef, add_tool, model};
use camcraft_app::commands::{EditOperationParams, SetSetupProbeWorkOffset, SetSetupWorkOffset};
use camcraft_app::operation::Tilt;
use camcraft_app::setup_stock::StockSource;

/// The stock of 58 stands round the own block of 15. The last digit of an inch
/// program rounds by up to 0.00127 mm, so a height that is less than that over
/// the top is held as well. The step that the text asks for posts.
#[test]
fn a_drill_on_the_standing_stock_does_not_post() {
    let (world, mut h) = ISSUE.drilled();
    for (z, held) in [(58.0, true), (58.001, true), (58.0013, true), (58.01, false), (60.0, false)] {
        h.execute(&world, EditOperationParams::new(&world, "Drill2", drill(z - 15.0, 15.0)).expect("the clearance"));
        generate(&world, &mut h, "Drill2");
        if held {
            held_at(&world, "Drill2", 58.0).unwrap_or_else(|why| panic!("clearance {z}: {why}"));
        } else {
            assert_eq!(low_tops(&world, "Drill2"), Vec::<f64>::new(), "clearance {z}");
            post(&world).unwrap_or_else(|why| panic!("clearance {z}: {why}"));
        }
    }
}

/// The first move of the issue is the one of "Probe work offset", at a fixed
/// clearance.
#[test]
fn a_probe_of_the_work_offset_on_the_standing_stock_is_held() {
    let (world, mut h) = ISSUE.setups();
    add_tool(&world, &mut h, "PRB-0400");
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(2)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let params = model::operation_of(&world, &e).expect("the probe").params;
    for (z, held) in [(58.0, true), (58.01, false)] {
        let mut p = params.clone();
        let OpParams::Probe { clearance_z, .. } = &mut p else { panic!("a probe: {p:?}") };
        *clearance_z = Height::fixed(z);
        h.execute(&world, EditOperationParams::new(&world, "ProbeWCS1", p).expect("the clearance"));
        generate(&world, &mut h, "ProbeWCS1");
        let expected = if held { vec![58.0] } else { Vec::new() };
        assert_eq!(low_tops(&world, "ProbeWCS1"), expected, "clearance {z}");
    }
}

/// Setup2 takes what Setup1 leaves: the same stock stands there.
#[test]
fn a_setup_that_carries_the_stock_is_held_on_it() {
    for (z, held) in [(58.0, true), (58.01, false)] {
        let (world, mut h) = ISSUE.setups();
        next(&world, &mut h, "Setup2", "Setup3", StockSource::FromPrevious);
        drill_in(&world, &mut h, "Drill3", z - 15.0);
        let expected = if held { vec![58.0] } else { Vec::new() };
        assert_eq!(low_tops(&world, "Drill3"), expected, "clearance {z}");
    }
}

/// The stock of the first setup reaches the top of the own block, and nothing
/// stands round it. The material inside the block is standing stock too, so a
/// start on that top is held, and the step over it is not.
#[test]
fn a_start_on_an_own_block_that_the_old_stock_fills_is_held() {
    for side in [60.0, 80.0] {
        for (over, held) in [(0.0, true), (0.01, false)] {
            let job = Job { first: [60.0, 60.0, 30.0], face: 25.0, own: [side, side, 25.0], over: 0.0 };
            let (world, mut h) = job.setups();
            h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face(above(over), 24.0)).expect("face"));
            generate(&world, &mut h, "Face2");
            let expected = if held { vec![25.0] } else { Vec::new() };
            assert_eq!(low_tops(&world, "Face2"), expected, "a block of {side}, {over} over its top");
        }
    }
}

/// The controls. The own block is higher than the stock of 19.5 before it, or
/// there is no setup before it: a start on its top is judged as before.
#[test]
fn a_start_on_the_own_block_is_judged_as_before() {
    let job = Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [40.0, 40.0, 25.0], over: 0.0 };
    let (world, mut h) = job.setups();
    h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face(above(0.0), 24.0)).expect("face"));
    h.execute(&world, EditOperationParams::new(&world, "Face1", face(above(0.0), 19.5)).expect("a face from the top"));
    for op in ["Face1", "Face2"] {
        generate(&world, &mut h, op);
        assert_eq!(low_tops(&world, op), Vec::<f64>::new(), "{op}");
    }
}

/// A 3+2 plane reads the same step along its own tool axis.
#[test]
fn a_tilted_plane_on_the_standing_stock_is_held() {
    let tops = |clearance: f64| {
        let (world, mut h) = ISSUE.setups();
        let mut p = face(Height::fixed(clearance), 14.0);
        let OpParams::Face { tilt, .. } = &mut p else { panic!("a face") };
        *tilt = Some(Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
        h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, p).expect("a tilted face"));
        generate(&world, &mut h, "Face2");
        low_tops(&world, "Face2")
    };
    let top = tops(40.0)[0];
    assert!((63.7..64.8).contains(&top), "{top}");
    let on = tops(top);
    assert!(on.len() == 1 && (on[0] - top).abs() < 1e-9, "on the top of {top}: {on:?}");
    assert_eq!(tops(top + 0.01), Vec::<f64>::new(), "a step over it");
}
