//! #9140: a block that a setup in the middle of the carry declares is not
//! carried on, so the post is held by name.
//!
//! Provenance: the job of the issue, our own synthetic fixtures; no vendor
//! material.
//!
//! Gate map (#9140): covers app::setup_stock_between, app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, SetSetupStockSource};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{OpStatus, SrcRef, carried_problems, status_of};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::{model, posting};

use super::declared_gaps_9139::{full, holder_hits, jobs};
use super::declared_over_9073::{Doc, block, disc, disc_at, posts, refused};

/// A new setup, active, after `before`, that takes the stock of `before`.
pub(super) fn takes(d: &mut Doc, name: &str, before: &str) {
    let w = &d.world;
    d.history.execute(w, CreateSetup::new(w, Some(name), Some(before)).expect("setup"));
    d.history.execute(w, SetSetupStockSource::new(w, name, StockSource::FromPrevious).expect("carry"));
    d.activate(name);
}

/// The post of the active setup is held for the block of `mid`.
pub(super) fn held(what: &str, d: &Doc, mid: &str) {
    let lines = carried_problems(&d.world);
    assert!(lines.iter().any(|l| l.contains(&format!("setup '{mid}' declares a stock that"))), "{what}: {lines:?}");
    let refusal = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")).expect_err(what);
    assert!(refusal.contains("that material is not carried into"), "{what}: {refusal}");
}

fn not_held(what: &str, d: &Doc) {
    assert_eq!(carried_problems(&d.world), Vec::<String>::new(), "{what}");
}

/// The job of #9140: 10 mm, then 30 mm declared, then a setup that takes it.
/// The setups with operations do not change the answer.
#[test]
fn a_block_that_a_middle_setup_declares_holds_the_post_of_the_next_one() {
    for (op1, op2) in [(false, false), (true, false), (false, true)] {
        for late in [false, true] {
            let what = format!("op in Setup1 {op1}, in Setup2 {op2}, declared late {late}");
            let mut d = Doc::new(10.0, (!late).then(|| block(100.0, 30.0)));
            for (setup, wanted) in [("Setup1", op1), ("Setup2", op2)] {
                if wanted {
                    d.activate(setup);
                    d.add(&format!("In{setup}"), "Short", SrcRef::Stock, disc(34.0));
                }
            }
            d.activate("Setup2");
            takes(&mut d, "Setup3", "Setup2");
            d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
            if late {
                not_held(&what, &d);
                d.activate("Setup2");
                d.declare(block(100.0, 30.0));
                if op2 {
                    // #9073: its own path reads Stale, and that holds the post first.
                    assert!(!d.fresh("InSetup2"), "{what}");
                    d.generate("InSetup2");
                }
                d.activate("Setup3");
                if op2 {
                    d.generate("Disc");
                }
                assert!(d.fresh("Disc"), "{what}: the document is read, not the stamp");
            }
            held(&what, &d, "Setup2");
        }
    }
}

/// With an equal block, a lower one and none in the middle, nothing is lost.
#[test]
fn a_middle_block_inside_the_carried_stock_holds_nothing() {
    for declared in [None, Some(10.0), Some(8.0)] {
        let mut d = Doc::new(10.0, declared.map(|dz| block(100.0, dz)));
        takes(&mut d, "Setup3", "Setup2");
        d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
        not_held(&format!("declared {declared:?}"), &d);
        posts(&format!("declared {declared:?}"), &d);
    }
}

/// The larger block is found from a turned setup and through more setups.
#[test]
fn a_middle_block_is_found_through_a_turn_and_through_more_setups() {
    let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
    takes(&mut d, "Setup3", "Setup2");
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, "Setup3", [180.0, 0.0, 0.0]).expect("flip"));
    d.add("Disc", "Short", SrcRef::Stock, disc(34.0));
    held("a flip", &d, "Setup2");

    let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
    takes(&mut d, "Setup3", "Setup2");
    takes(&mut d, "Setup4", "Setup3");
    d.add("Disc", "Short", SrcRef::Stock, disc(34.0));
    held("two setups with no operation", &d, "Setup2");
}

/// The middle block fills the empty part of a round and of a model.
#[test]
fn a_middle_block_over_an_empty_part_holds_the_post() {
    for (what, doc, declared, (x, y)) in [jobs()[0].clone(), jobs()[1].clone()] {
        let mut d = doc();
        takes(&mut d, "Setup3", "Setup2");
        d.add("Disc", "Short", SrcRef::Stock, disc_at(x, y));
        not_held(what, &d);
        d.activate("Setup2");
        d.declare(declared);
        d.activate("Setup3");
        held(what, &d, "Setup2");
    }
}

/// A setup that declares the whole middle block itself is judged against that
/// block: the post is not held for the middle setup, and a holder in the
/// declared material is still refused. A lower block does not hold it all.
#[test]
fn a_setup_that_declares_the_middle_block_itself_is_judged_on_it() {
    let doc = |dz: f64, y: f64| {
        let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
        takes(&mut d, "Setup3", "Setup2");
        d.declare(block(100.0, dz));
        d.add("Disc", "Short", SrcRef::Stock, disc(y));
        d
    };
    for dz in [30.0, 40.0] {
        let what = format!("Setup3 declares {dz} mm");
        let d = doc(dz, 34.0);
        not_held(&what, &d);
        posts(&what, &d);
        let d = doc(dz, 28.0);
        not_held(&what, &d);
        refused(&what, &d);
    }
    held("Setup3 declares 20 mm", &doc(20.0, 34.0), "Setup2");

    // A block that is wider and not taller: the holder over its edge at Y30.
    let wide = |y: f64| {
        let mut d = Doc::new(30.0, Some(full(100.0, 60.0, 30.0)));
        takes(&mut d, "Setup3", "Setup2");
        d.declare(full(100.0, 60.0, 30.0));
        d.add("Disc", "Short", SrcRef::Stock, disc(y));
        d
    };
    let d = wide(38.0);
    not_held("a wider block", &d);
    refused("a wider block", &d);
    let d = wide(44.0);
    not_held("clear of a wider block", &d);
    assert!(!holder_hits(&d), "clear of a wider block: {:?}", d.verdict().1);
}

/// A middle block that goes under the bottom of the carried stock is held, also
/// when the later setup declares it: no rule there reads material under the
/// carried bottom, and a column that was cut through reads as air.
#[test]
fn a_middle_block_under_the_carried_bottom_is_held_when_it_is_declared_again() {
    for (under, holds) in [(0.0, false), (10.0, true)] {
        let what = format!("{under} mm under the carried bottom");
        let own = |d: &mut Doc| d.declare_at(full(100.0, 60.0, 30.0 + under), Point3::new(0.0, 0.0, -under));
        let mut d = Doc::new(30.0, None);
        own(&mut d);
        takes(&mut d, "Setup3", "Setup2");
        own(&mut d);
        d.add("Disc", "Short", SrcRef::Stock, disc(44.0));
        if holds {
            held(&what, &d, "Setup2");
        } else {
            not_held(&what, &d);
        }
    }
}

/// A setup that has its own stock takes nothing through the middle one.
#[test]
fn a_setup_with_its_own_stock_is_not_held() {
    let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
    takes(&mut d, "Setup3", "Setup2");
    let w = &d.world;
    d.history.execute(w, SetSetupStockSource::new(w, "Setup3", StockSource::Own).expect("own"));
    d.declare(block(100.0, 30.0));
    d.add("Disc", "Short", SrcRef::Stock, disc(34.0));
    not_held("an own stock", &d);
    let op = model::find_by_name(&d.world, "Disc").expect("op");
    assert_eq!(status_of(&d.world, &op), OpStatus::Ok);
}
