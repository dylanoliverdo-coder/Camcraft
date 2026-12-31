//! #9199: Setup1 cuts a slot through the whole length of a box. Setup2 takes that
//! stock turned side-on, so the slot is open from the top to the bottom, and
//! declares a box with the same top and the same sides that goes 20 mm deeper.
//! A disc goes down in the slot, and its holder goes into the declared material
//! under the carried bottom: verify must name it and the post must refuse it.
//! With a block that is not deeper, nothing is there, and the job posts.
//! A channel that lies on its side has the same fault between its two legs.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor
//! material.
//!
//! Gate map (#9199): covers app::rest (declared_past, declared_over, staged),
//! app::operation (carried_stock, stamp_9073), app::setup_stock_between,
//! app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AlignPartToSetup, SetStockSourceOnly};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::links::Links;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::rest::{self, DeclaredReach};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::declared_between_9140::{held, takes};
use super::declared_gaps_9139::{extruded, notes, reach, stepped};
use super::declared_over_9073::{Doc, channel, disc_at, posts, refused};

/// The slot of Setup1: the whole length in Y, `wide` mm at X0, from Z30 to `floor`.
fn slot(wide: f64, floor: f64) -> OpParams {
    let mut p = channel();
    if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut p {
        (*a, *b, *width) = (Point2::new(0.0, -20.0), Point2::new(0.0, 20.0), wide);
        *bottom_z = Height::fixed(floor);
    }
    p
}

/// The disc of Setup2, from `top` down to `bottom`. The holder starts 12 mm over
/// the tip and reaches 13 mm from the centre.
fn deep_disc(y: f64, top: f64, bottom: f64) -> OpParams {
    let mut p = disc_at(0.0, y);
    if let OpParams::Circular { links, clearance_z, retract_z, top_z, bottom_z, .. } = &mut p {
        *links = Links::PLANAR;
        *clearance_z = Height::fixed(top + 25.0);
        *retract_z = Some(Height::fixed(top + 2.0));
        (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(bottom));
    }
    p
}

/// Setup1 with the slot, and Setup2, active, that takes the box side-on: it is
/// Y -3 to 27 and Z -17 to 23 there, and the slot is Y 7 to 27.
pub(super) fn side_on(wide: Option<f64>) -> Doc {
    let mut d = Doc::new(30.0, None);
    if let Some(wide) = wide {
        d.activate("Setup1");
        d.add("Long", "Mill", SrcRef::Stock, slot(wide, 10.0));
        d.activate("Setup2");
    }
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [-90.0, 0.0, 0.0]).expect("turn"));
    d
}

/// The box that Setup2 declares: that of the carried stock, `deeper` mm deeper.
fn declare(d: &mut Doc, deeper: f64) {
    d.declare_at(StockShape::Box { dx: 100.0, dy: 30.0, dz: 40.0 + deeper }, Point3::new(0.0, 12.0, -17.0 - deeper));
}

pub(super) fn disc(d: &mut Doc) {
    d.add("Disc", "Short", SrcRef::Stock, deep_disc(21.0, 23.0, -32.0));
}

/// The job of the issue. A path that was made before the deeper block was
/// declared posts, reads Stale one time, and is then refused.
#[test]
fn a_holder_in_declared_material_under_the_carried_bottom_holds_the_post() {
    let mut d = side_on(Some(40.0));
    declare(&mut d, 0.0);
    disc(&mut d);
    assert_eq!(reach(&d, "Setup2"), None, "the same box: nothing is read");
    posts("the same box", &d);
    assert_eq!(notes(&d), Vec::<String>::new());

    declare(&mut d, 20.0);
    assert!(!d.fresh("Disc"), "a deeper box: stale");
    d.generate("Disc");
    assert!(d.fresh("Disc"), "stale one time only");
    assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps));
    refused("a deeper box", &d);
    let said = notes(&d);
    assert!(said.len() == 1 && said[0].contains("'Setup1'") && said[0].contains("'Setup2'"), "{said:?}");
}

/// With no slot the uncut stock names the holder. With a slot that is open under
/// a part of the holder only, its wall does.
#[test]
fn a_column_that_is_not_cut_through_under_the_whole_holder_is_refused_too() {
    for wide in [None, Some(16.0)] {
        let mut d = side_on(wide);
        declare(&mut d, 20.0);
        disc(&mut d);
        refused(&format!("a slot of {wide:?}"), &d);
    }
}

/// An operation ahead in Setup2 cuts the declared material under the carried
/// bottom. The holder is clear where that cut is wide enough for it, and it is
/// named where the cut is narrower than the holder.
#[test]
fn an_own_cut_under_the_carried_bottom_is_air_for_the_holder() {
    for (wide, clear) in [(40.0, true), (14.0, false)] {
        let mut d = side_on(Some(40.0));
        declare(&mut d, 20.0);
        let mut own = slot(wide, -33.0);
        if let OpParams::Slot { a, b, top_z, .. } = &mut own {
            (*a, *b) = (Point2::new(0.0, 0.0), Point2::new(0.0, 40.0));
            *top_z = Height::fixed(23.0);
        }
        d.add("Own", "Mill", SrcRef::Stock, own);
        disc(&mut d);
        // The post is not read: only the holder of the disc is the question.
        let (feed, warns, _) = d.verdict();
        assert_eq!(feed, !clear, "an own cut of {wide} mm: {warns:?}");
    }
}

/// The slot is air down to the carried bottom and material under it, in the two
/// grids of the program ahead. The uncut part keeps its top.
#[test]
fn the_slot_is_air_down_to_the_carried_bottom_only() {
    for (deeper, in_slot) in [(0.0, f64::NEG_INFINITY), (20.0, -17.0)] {
        let mut d = side_on(Some(40.0));
        declare(&mut d, deeper);
        disc(&mut d);
        let left = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan").simulate().expect("left");
        let mask = rest::stage_prior(&d.world, "Disc", Some("Setup2"), 3.0).expect("staged").simulate().expect("cut").grid.expect("a mask");
        for (what, grid) in [("left", &left), ("mask", &mask)] {
            let top = |x: f64, y: f64| grid.top_at(grid.col(Point2::new(x, y)).expect("on the grid"));
            let near = |a: f64, b: f64| a == b || (a - b).abs() < 1e-6;
            assert!(near(top(0.0, 17.0), in_slot), "{what}, {deeper} mm deeper: {}", top(0.0, 17.0));
            assert!(near(top(40.0, 17.0), 23.0), "{what}, {deeper} mm deeper: {}", top(40.0, 17.0));
        }
    }
}

/// With no turn: Setup1 cuts 5 mm past the bottom of its box. That cut was in
/// air, and the block that Setup2 declares there is not cut. The grid is read,
/// not the post: the part of the fixture stands in the slot.
#[test]
fn a_cut_past_the_carried_bottom_does_not_cut_the_deeper_block() {
    for (deeper, in_slot) in [(0.0, -5.0), (20.0, 0.0)] {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        d.add("Long", "Mill", SrcRef::Stock, slot(40.0, -5.0));
        d.activate("Setup2");
        d.declare_at(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 + deeper }, Point3::new(0.0, 0.0, -deeper));
        d.add("Disc", "Short", SrcRef::Stock, disc_at(0.0, 34.0));
        let left = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan").simulate().expect("left");
        let top = |x: f64| left.top_at(left.col(Point2::new(x, 0.0)).expect("on the grid"));
        assert_eq!([top(0.0), top(40.0)], [in_slot, 30.0], "{deeper} mm deeper");
    }
}

/// The stepped model upside down: it is empty under its high side. A middle block
/// that fills that part is not carried on, so the post is held by name.
#[test]
fn a_middle_block_under_a_carried_model_holds_the_post() {
    let over = |p: Point3| Point3::new(p.x, p.y, 30.0 - p.z);
    let mesh = Mesh::from_facets(stepped().facets.iter().map(|f| Triangle::new(over(f.a), over(f.c), over(f.b))).collect());
    let mut d = Doc::carrying(Some(mesh), StockShape::FromModel { source: "blank".into() }, Location::default());
    d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
    takes(&mut d, "Setup3", "Setup2");
    d.add("Disc", "Short", SrcRef::Stock, disc_at(0.0, 34.0));
    held("a block under the step", &d, "Setup2");
}

/// The channel of [`from_channel`], in the frame of Setup1.
pub(super) fn channel_mesh() -> Mesh {
    let outline = [(-50.0, 0.0), (50.0, 0.0), (50.0, 30.0), (20.0, 30.0), (20.0, 10.0), (-20.0, 10.0), (-20.0, 30.0), (-50.0, 30.0)];
    extruded(&outline, &[[0, 1, 4], [0, 4, 5], [0, 5, 7], [5, 6, 7], [1, 2, 4], [2, 3, 4]])
}

/// Setup1 with a channel: two legs to Z30 and a floor of 10 mm between them. It
/// cuts the leg at X-50 down to Z10 at Y5 to Y20. Setup2 is active.
pub(super) fn from_channel() -> Doc {
    let mut d = Doc::carrying(Some(channel_mesh()), StockShape::FromModel { source: "blank".into() }, Location::default());
    d.activate("Setup1");
    // The model is the raw stock, and not the finished part.
    let w = &d.world;
    d.history.execute(w, SetStockSourceOnly::new(w, true).expect("raw stock"));
    let mut leg = slot(18.0, 10.0);
    if let OpParams::Slot { a, b, .. } = &mut leg {
        (*a, *b) = (Point2::new(-55.0, 14.0), Point2::new(-24.0, 14.0));
    }
    d.add("Leg", "Mill", SrcRef::Stock, leg);
    d.activate("Setup2");
    d
}

/// The active setup `name` turned side-on: X is the old Z - 15, and Z is 15 less
/// the old X. The channel lies between the legs at Z-5 to Z35. The holder of the
/// disc starts at Z19 and goes 5 mm into it.
pub(super) fn lay(d: &mut Doc, name: &str) {
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, name, [0.0, 90.0, 0.0]).expect("turn"));
}

pub(super) fn disc_beside_the_channel(d: &mut Doc) {
    let mut p = disc_at(12.0, 28.0);
    if let OpParams::Circular { clearance_z, retract_z, top_z, bottom_z, .. } = &mut p {
        (*clearance_z, *retract_z) = (Height::fixed(80.0), Some(Height::fixed(11.0)));
        (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(7.0));
    }
    d.add("Disc", "Short", SrcRef::Stock, p);
}

/// The upper leg was cut away beside the disc. A block that Setup2 declares fills
/// the channel under it, and the holder goes into that material.
#[test]
fn a_holder_in_declared_material_between_two_legs_holds_the_post() {
    let mut d = from_channel();
    lay(&mut d, "Setup2");
    disc_beside_the_channel(&mut d);
    assert!(!d.verdict().0, "nothing is declared: {:?}", d.verdict().1);
    d.declare_at(StockShape::Box { dx: 30.0, dy: 40.0, dz: 100.0 }, Point3::new(0.0, 0.0, -35.0));
    assert!(!d.fresh("Disc"), "the block is declared: stale");
    d.generate("Disc");
    refused("a block that fills the channel", &d);
}

/// The block of a middle setup fills the channel. It is held by name where the
/// next setup declares nothing, and judged where that setup declares it too.
#[test]
fn a_middle_block_in_a_carried_channel_holds_the_post() {
    for own in [false, true] {
        let mut d = from_channel();
        d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
        takes(&mut d, "Setup3", "Setup2");
        lay(&mut d, "Setup3");
        if own {
            d.declare_at(StockShape::Box { dx: 30.0, dy: 40.0, dz: 100.0 }, Point3::new(0.0, 0.0, -35.0));
        }
        disc_beside_the_channel(&mut d);
        if own {
            refused("Setup3 declares the block too", &d);
        } else {
            held("Setup3 declares nothing", &d, "Setup2");
        }
    }
}
