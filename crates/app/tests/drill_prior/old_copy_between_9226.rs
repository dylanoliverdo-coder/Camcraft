//! #9226: Setup2 stands on an unedited copy of an older, taller stock. The
//! simulation carries the stock of Setup1 past that copy, so a block that a
//! setup in the middle declares is compared with the stock of Setup1 too.
//!
//! Provenance: the job of the issue, our own synthetic fixtures; no vendor
//! material.
//!
//! Gate map (#9226): covers app::setup_stock_between, app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled, SetSetupStockSource};
use camcraft_app::operation::{SrcRef, carried_problems};
use camcraft_app::posting;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::setup_stock::StockSource;

use super::declared_between_9140::takes;
use super::declared_over_9073::{Doc, block, disc, posts, refused};

fn own(d: &mut Doc, setup: &str) {
    let w = &d.world;
    d.history.execute(w, SetSetupStockSource::new(w, setup, StockSource::Own).expect("own"));
}

/// Setup1 with a block that was `was` mm high when Setup2 was made, and is
/// `now` mm high. Setup2 has its own stock in the same hold, the unedited copy.
fn old_copy(was: f64, now: f64) -> Doc {
    let mut d = Doc::new(was, None);
    own(&mut d, "Setup2");
    d.activate("Setup1");
    d.declare(block(100.0, now));
    d
}

/// An operation in `setup` that is clear of each block.
fn cut_in(d: &mut Doc, setup: &str) {
    d.activate(setup);
    d.add(&format!("In{setup}"), "Short", SrcRef::Stock, disc(44.0));
}

/// Setup3 takes the stock of Setup2 and declares `third` mm, Setup4 takes the
/// stock of Setup3 and has the disc at `y`.
fn rest_of_it(d: &mut Doc, third: Option<f64>, y: f64) {
    takes(d, "Setup3", "Setup2");
    if let Some(dz) = third {
        d.declare(block(100.0, dz));
    }
    takes(d, "Setup4", "Setup3");
    d.add("Disc", "Short", SrcRef::Stock, disc(y));
}

/// The post is held one time, for the block of `mid` over the stock of `origin`.
fn held(what: &str, d: &Doc, origin: &str, mid: &str) {
    let lines = carried_problems(&d.world);
    assert_eq!(lines.len(), 1, "{what}: {lines:?}");
    assert!(lines[0].contains(&format!("the stock of setup '{origin}' through setup '{mid}'")), "{what}: {lines:?}");
    let refusal = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")).expect_err(what);
    assert!(refusal.contains("that material is not carried into"), "{what}: {refusal}");
}

fn not_held(what: &str, d: &Doc) {
    assert_eq!(carried_problems(&d.world), Vec::<String>::new(), "{what}");
}

/// Row K1 of the issue, and its control with a copy that is right.
#[test]
fn a_middle_block_as_tall_as_an_old_copy_holds_the_post() {
    let mut d = old_copy(30.0, 10.0);
    cut_in(&mut d, "Setup1");
    rest_of_it(&mut d, Some(30.0), 28.0);
    let (hit, warns, _) = d.verdict();
    assert!(!hit && warns.is_empty(), "no path check sees the block: {warns:?}");
    held("K1", &d, "Setup1", "Setup3");

    let mut d = old_copy(10.0, 10.0);
    cut_in(&mut d, "Setup1");
    rest_of_it(&mut d, Some(30.0), 28.0);
    held("a right copy", &d, "Setup2", "Setup3");
}

/// The block stands before the copy: it is passed too.
#[test]
fn a_declared_block_before_the_old_copy_holds_the_post() {
    let mut d = Doc::new(10.0, None);
    takes(&mut d, "Setup3", "Setup2");
    own(&mut d, "Setup3");
    d.activate("Setup2");
    d.declare(block(100.0, 30.0));
    cut_in(&mut d, "Setup1");
    takes(&mut d, "Setup4", "Setup3");
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    held("a block before the copy", &d, "Setup1", "Setup2");
}

/// The walk goes from cut to cut: a cut in the middle setup does not hide it.
#[test]
fn a_cut_in_the_middle_setup_does_not_hide_the_block() {
    let mut d = old_copy(30.0, 10.0);
    cut_in(&mut d, "Setup1");
    takes(&mut d, "Setup3", "Setup2");
    d.declare(block(100.0, 30.0));
    cut_in(&mut d, "Setup3");
    takes(&mut d, "Setup4", "Setup3");
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    held("a cut in Setup3", &d, "Setup1", "Setup3");
}

/// The simulation also goes past a block that the user stated, when it is the
/// same as the old copy directly before it.
#[test]
fn the_block_of_the_old_copy_stated_again_holds_the_post() {
    let mut d = old_copy(30.0, 10.0);
    cut_in(&mut d, "Setup1");
    takes(&mut d, "Setup3", "Setup2");
    own(&mut d, "Setup3");
    d.declare(block(100.0, 30.0));
    takes(&mut d, "Setup4", "Setup3");
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    let (hit, warns, _) = d.verdict();
    assert!(!hit && warns.is_empty(), "no path check sees the block: {warns:?}");
    held("the same block stated again", &d, "Setup1", "Setup3");
    let line = carried_problems(&d.world).remove(0);
    assert!(line.contains("let 'Setup3' take what the setup before it leaves behind"), "{line}");
}

/// #9101: a member of a folder with copy 1 off does not cut at its own place, so
/// there are two lists of cuts, and each is read. Such a member is the only cut
/// in Setup1, or it is in the setup of the copy.
#[test]
fn a_member_with_copy_1_off_does_not_hide_the_block() {
    for (cuts, off) in [(&["Setup1"][..], "InSetup1"), (&["Setup1", "Setup2"], "InSetup2")] {
        let mut d = old_copy(30.0, 10.0);
        for setup in cuts {
            cut_in(&mut d, setup);
        }
        let w = &d.world;
        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
        let folder = CreatePatternFolder::new(w, &row, PatternOrder::ByTool, &[off.to_owned()]).expect("folder");
        let key = folder.name().to_owned();
        d.history.execute(w, folder);
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, 1, false).expect("copy 1"));
        // #9281: a member is judged at each copy, so its path from before the
        // folder is out of date and holds the post.
        assert!(!d.fresh(off), "copy 1 of {off} off");
        // #9431: Setup2 is in the hold of Setup1, so copy 2 of its folder shows a block to the operation of Setup1 too.
        for setup in cuts {
            let name = format!("In{setup}");
            assert!(!d.fresh(&name), "{name}: copy 1 of {off} off");
            d.generate(&name);
        }
        rest_of_it(&mut d, Some(30.0), 28.0);
        held(&format!("copy 1 of {off} off"), &d, "Setup1", "Setup3");
    }
}

/// Nothing is lost when no setup declares more than the real stock.
#[test]
fn an_old_copy_with_no_larger_block_after_it_holds_nothing() {
    for third in [None, Some(10.0), Some(8.0)] {
        let mut d = old_copy(30.0, 10.0);
        cut_in(&mut d, "Setup1");
        rest_of_it(&mut d, third, 28.0);
        not_held(&format!("Setup3 declares {third:?}"), &d);
        posts(&format!("Setup3 declares {third:?}"), &d);
    }
}

/// The simulation starts on the copy, or is clipped to it by a cut there: the
/// disc is judged on the 30 mm block, and no line is necessary.
#[test]
fn a_program_that_stands_on_the_copy_is_judged_on_it() {
    for cuts in [&[][..], &["Setup2"], &["Setup1", "Setup2"]] {
        let mut d = old_copy(30.0, 10.0);
        for setup in cuts {
            cut_in(&mut d, setup);
        }
        rest_of_it(&mut d, Some(30.0), 28.0);
        not_held(&format!("cuts in {cuts:?}"), &d);
        let (hit, warns, posted) = d.verdict();
        assert!(hit && posted.is_err(), "cuts in {cuts:?}: {warns:?}");
    }
}

/// A block that the user stated ends the walk: the disc is judged on it.
#[test]
fn a_stated_block_in_place_of_the_copy_is_judged_on_it() {
    let doc = |y: f64| {
        let mut d = old_copy(30.0, 10.0);
        d.activate("Setup2");
        d.declare(block(100.0, 30.0));
        cut_in(&mut d, "Setup1");
        rest_of_it(&mut d, Some(30.0), y);
        d
    };
    let d = doc(28.0);
    not_held("in the block", &d);
    refused("in the block", &d);
    let d = doc(34.0);
    not_held("clear of the block", &d);
    posts("clear of the block", &d);
}

/// The last setup declares the whole block itself: it is judged on that block.
#[test]
fn a_setup_that_declares_the_block_after_an_old_copy_is_judged_on_it() {
    for (y, clear) in [(28.0, false), (34.0, true)] {
        let mut d = old_copy(30.0, 10.0);
        cut_in(&mut d, "Setup1");
        takes(&mut d, "Setup3", "Setup2");
        d.declare(block(100.0, 30.0));
        takes(&mut d, "Setup4", "Setup3");
        d.declare(block(100.0, 30.0));
        d.add("Disc", "Short", SrcRef::Stock, disc(y));
        let what = format!("the disc at Y{y}");
        not_held(&what, &d);
        if clear {
            posts(&what, &d);
        } else {
            refused(&what, &d);
        }
    }
}
