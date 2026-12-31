//! #9001: a low hop beside a stock that Setup2 takes from Setup1. The setup is
//! judged with the box round that stock, and a round, a stepped model or a
//! turned box does not fill the corners of its box. A holder that goes through
//! such an empty corner is in air and posts. A holder that goes through the
//! stock itself, or through a block that Setup2 declares, holds the post. Where
//! the shape is not proved, the box stands.
//!
//! The other laws read the box too, for the cutter and for the holder at a hole.
//! So each hole here has its holder clear of the box, and each hop its cutter:
//! the holder on the hop alone is in question.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9001): covers app::operation (rapid_stack, job), app::rest
//! (declared_past), sim::verify (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, AlignPartToSetup, DeleteEntity};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::declared_between_9140::{held, takes};
use super::declared_gaps_9139::{ROUND, from_step, full, round};
use super::declared_over_9073::{Doc, disc_at};
use super::low_hop_beside_9001::{catalog_tool, drill};

type Hole = (f64, f64);

// #9212: the same at each copy of a pattern folder.
#[path = "low_hop_copies_9212.rs"]
mod copies;
// #9212: copies on a stock that an earlier setup cut.
#[path = "cut_carry_copies_9212.rs"]
mod cut_carry;
// #9258: the middle of a side of the round's mesh.
#[path = "low_hop_round_9258.rs"]
mod round_side;
// #9350: a stock that does not stand square to the tool.
#[path = "low_hop_leaning_9350.rs"]
mod leaning;
// #9360: the cutter along a stock that does not stand square to the tool.
#[path = "cutter_leaning_9360.rs"]
mod cutter_leaning;
// #9590: the cutter past a sharp corner of a leaning, turned block.
#[path = "corner_rapid_9590.rs"]
mod corner_rapid;
#[path = "trim_edited_9281.rs"]
mod trim_edited;
// #9281: each rapid of the whole tool at each copy.
#[path = "plunge_copies_9281.rs"]
mod plunges;
// #9347: a plunge of a tool that does not cut at its centre, at each copy.
#[path = "plunge_center_9347.rs"]
mod plunge_center;
// #9342: the shank and the holder on a feed, at each copy.
#[path = "feed_copies_9342.rs"]
mod feeds;

/// In front of the round: the holder is `deep` mm in it at the middle of the hop.
fn front(deep: f64) -> [Hole; 2] {
    [(-61.0, 60.0 - deep), (61.0, 60.0 - deep)]
}

/// Past the corner X50 Y50 of the box, and past the opposite one of X50 Y-50 with
/// `side` -1. The holder reaches 5.7 mm into the corner, and it stays 15 mm
/// clear of a round of 100 mm.
fn corner(side: f64) -> [Hole; 2] {
    [(63.0, 43.07 * side), (43.07, 63.0 * side)]
}

/// Drills `holes` in Setup2 with a hop at Z12: the 20 mm holder starts at Z24.
/// The findings, the hop, and what the post says. The drill reads the part: on
/// the Stock it has no outline, and each low rapid is named for its cutter.
fn hop(d: &mut Doc, holes: [Hole; 2]) -> (Vec<Warning>, usize, Result<(), String>) {
    hop_from(d, holes, 12.0, 55.0)
}

/// The same with the hop at Z`low`, and the first and the last rapid at Z`clearance`. The holder starts 12 mm over the hop.
fn hop_from(d: &mut Doc, holes: [Hole; 2], low: f64, clearance: f64) -> (Vec<Warning>, usize, Result<(), String>) {
    let w = &d.world;
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, low, 3.0);
    if let OpParams::Drill { holes: at, clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(clearance);
        for (hole, (x, y)) in at.iter_mut().zip(holes) {
            hole.xy = Point2::new(x, y);
        }
    }
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| {
        m.kind == MoveKind::Rapid && m.from.z.min(m.to.z) == low && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 20.0
    };
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid at Retract");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// The hop alone is named, and the post refuses it.
fn refused(what: &str, mut d: Doc, holes: [Hole; 2]) {
    is_refused(what, hop(&mut d, holes));
}

fn is_refused(what: &str, (warns, link, posted): (Vec<Warning>, usize, Result<(), String>)) {
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }], "{what}");
    assert!(posted.is_err_and(|e| e.contains(&format!("shank/holder at move {link}"))), "{what}");
}

fn posts(what: &str, mut d: Doc, holes: [Hole; 2]) {
    let (warns, _, posted) = hop(&mut d, holes);
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

fn declaring(mut d: Doc, shape: StockShape) -> Doc {
    d.declare(shape);
    d
}

/// The holder is 0.5 mm in the round. The cutter is in air, so no other law
/// names the hop.
#[test]
fn a_holder_through_the_carried_round_holds_the_post() {
    refused("no declared block", round(), front(0.5));
    refused("a declared block that is narrower", declaring(round(), full(100.0, 60.0, 30.0)), front(0.5));
    refused("the same round declared", declaring(round(), ROUND), front(0.5));
}

#[test]
fn a_holder_through_the_empty_corner_of_the_box_posts() {
    posts("no declared block", round(), corner(1.0));
    posts("a declared block that is narrower", declaring(round(), full(100.0, 60.0, 30.0)), corner(1.0));
    posts("the same round declared", declaring(round(), ROUND), corner(1.0));
}

/// A block that Setup2 declares in that corner is material.
#[test]
fn a_holder_through_a_block_declared_in_the_empty_corner_holds_the_post() {
    refused("a declared block over the corner", declaring(round(), full(100.0, 100.0, 30.0)), corner(1.0));
}

/// Setup3 takes the round through Setup2, and only Setup2 declares the block in
/// the corner. This law reads the round and what Setup3 declares, so the hop has
/// no finding. The hold of #9140 stops the post, also when Setup3 declares a
/// block that does not reach the corner.
#[test]
fn a_corner_that_only_a_middle_setup_declares_is_held_by_the_carry() {
    for third in [None, Some(full(100.0, 60.0, 30.0))] {
        let what = format!("Setup3 declares {third:?}");
        let mut d = declaring(round(), full(100.0, 100.0, 30.0));
        takes(&mut d, "Setup3", "Setup2");
        if let Some(shape) = third {
            d.declare(shape);
        }
        let (warns, _, _) = hop(&mut d, corner(1.0));
        assert_eq!(warns, vec![], "{what}");
        held(&what, &d, "Setup2");
    }
    let mut d = round();
    takes(&mut d, "Setup3", "Setup2");
    posts("no block in the middle", d, corner(1.0));
}

/// An operation ahead in Setup2 gives a grid that starts as the full box. The
/// clear hop still posts, and the strike is still named.
#[test]
fn an_operation_ahead_in_the_setup_changes_neither() {
    let cut = || {
        let mut d = round();
        d.add("Ahead", "Mill", SrcRef::Stock, super::declared_over_9073::channel());
        d
    };
    posts("clear", cut(), corner(1.0));
    refused("a strike", cut(), front(0.5));
}

/// A box of 100 x 40 turned by 45 degrees leaves the four corners of its bounds
/// empty, and a corner of it stands at the front.
#[test]
fn a_turned_box_is_read_as_it_stands() {
    let doc = || {
        let mut d = Doc::new(30.0, None);
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 45.0]).expect("turn"));
        d
    };
    for side in [1.0, -1.0] {
        posts("an empty corner", doc(), corner(side));
    }
    refused("the front", doc(), front(5.0));
}

/// The low half of a stepped model is 10 mm high, 14 mm under the holder. With
/// its source model gone the mesh error of the stock is not known: nothing
/// proves that half low, and the hop keeps the finding of the box.
#[test]
fn a_stock_of_unknown_shape_keeps_the_finding_of_its_box() {
    let past = |x: f64| [(63.0 * x, 15.0), (40.0 * x, 33.0)];
    let from_step = || declaring(from_step(), full(100.0, 40.0, 10.0));
    posts("over the low half", from_step(), past(1.0));
    // The model is a part of the setup too, so its own law also names this hop.
    let (warns, link, _) = hop(&mut from_step(), past(-1.0));
    assert!(warns.contains(&Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }), "through the high half: {warns:?}");
    let mut d = from_step();
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "blank").expect("delete"));
    let (warns, link, posted) = hop(&mut d, past(1.0));
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }]);
    assert!(posted.is_err());
}

/// The verdict reads the shape, so an edit that keeps the bounds of the stock in
/// Setup1 makes the path Stale: the corner that was empty is material now.
#[test]
fn a_new_shape_in_the_same_bounds_reads_stale() {
    let mut d = declaring(round(), full(100.0, 60.0, 30.0));
    let (warns, _, _) = hop(&mut d, corner(1.0));
    assert_eq!(warns, vec![], "the round");
    assert!(d.fresh("Drill1"));
    d.activate("Setup1");
    d.declare(full(100.0, 100.0, 30.0));
    d.activate("Setup2");
    assert!(!d.fresh("Drill1"), "the corner is material now");
    d.generate("Drill1");
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    assert!(tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{:?}", tp.warnings);
}

/// A 3+2 plane reads the round in its own frame. Seen from the side, the round
/// is 50 mm deep at its middle and falls off to its ends. A disc beside the end
/// hops at Z16, and its holder starts at Z28. At X50 it goes through the round.
/// At X60 it goes through the box only: the round there is less than 27 mm deep.
#[test]
fn a_low_hop_in_a_tilted_plane_is_read_against_the_round() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let mid = lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 15.0));
    // A finding counts the moves of the plane's own path, where an arc is one
    // move: there the three hops from level to level are 10 moves apart. The
    // feeds are named for the box, with or without this law.
    let hops_named = |x: f64| {
        let mut d = declaring(round(), full(100.0, 40.0, 30.0));
        let mut params = disc_at(x, mid.y);
        if let OpParams::Circular { tilt, retract_z, .. } = &mut params {
            (*tilt, *retract_z) = (Some(lean), Some(Height::fixed(16.0)));
        }
        d.add("Disc", "Short", SrcRef::Stock, params);
        let warns = d.verdict().1;
        [10, 20, 30].map(|at| warns.contains(&Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }))
    };
    assert_eq!(hops_named(50.0), [true; 3], "the holder goes through the round");
    assert_eq!(hops_named(60.0), [false; 3], "the holder is over the round");
}
