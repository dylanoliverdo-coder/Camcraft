//! #9214: the carried stock is a stepped model. Setup1 cuts its high side down
//! at the edge, Setup2 declares the full box over the low side, and Setup3 sees
//! the part turned 90 degrees about Y. The declared material is then under the
//! part that was cut away, and the holder of a disc goes into it: the post must
//! be held. With nothing declared nothing is there, and the job posts.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor
//! material.
//!
//! Gate map (#9214): covers app::rest (declared_past, declared_over, staged),
//! app::setup_stock_between, app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AlignPartToSetup, SetStockSourceOnly};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::declared_between_9140::{held, takes};
use super::declared_gaps_9139::stepped;
use super::declared_over_9073::{Doc, channel, disc_at, posts, refused};

const FULL: StockShape = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };

/// Setup1 with the stepped model, or with the full box, and its slot: Y5 to Y20
/// over the high side, from Z30 down to Z10. Setup2 is active.
fn from_step(full: bool) -> Doc {
    let mut d = if full {
        Doc::new(30.0, None)
    } else {
        Doc::carrying(Some(stepped()), StockShape::FromModel { source: "blank".into() }, Location::default())
    };
    d.activate("Setup1");
    if !full {
        // The model is the raw stock, and not the finished part.
        let w = &d.world;
        d.history.execute(w, SetStockSourceOnly::new(w, true).expect("raw stock"));
    }
    let mut slot = channel();
    if let OpParams::Slot { a, b, width, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(-55.0, 14.0), Point2::new(5.0, 14.0), 18.0);
    }
    d.add("High", "Mill", SrcRef::Stock, slot);
    d.activate("Setup2");
    d
}

/// Setup3 turned side-on about the centre of the models, `cz` over Z0: X is the
/// old Z less `cz`, and Z is `cz` less the old X. The disc is in the old Z27, and
/// its holder starts 18 mm under the top of the declared material. It hops with
/// the holder over the whole stock: a lower hop, over the wall that Setup1 cut
/// down, is refused by the rapid law of #9001 (its known limit).
fn turned_disc(d: &mut Doc, cz: f64, own: bool) {
    takes(d, "Setup3", "Setup2");
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, "Setup3", [0.0, 90.0, 0.0]).expect("turn"));
    if own {
        d.declare_at(StockShape::Box { dx: 30.0, dy: 40.0, dz: 100.0 }, Point3::new(15.0 - cz, 0.0, cz - 50.0));
    }
    let mut p = disc_at(27.0 - cz, 28.0);
    if let OpParams::Circular { clearance_z, retract_z, top_z, bottom_z, .. } = &mut p {
        (*clearance_z, *retract_z) = (Height::fixed(cz + 65.0), Some(Height::fixed(cz + 65.0)));
        (*top_z, *bottom_z) = (Height::fixed(cz - 27.0), Height::fixed(cz - 30.0));
    }
    d.add("Disc", "Short", SrcRef::Stock, p);
}

/// Setup3 declares nothing: the block of the middle setup is held by name.
#[test]
fn a_middle_block_under_the_cut_side_of_a_step_holds_the_post() {
    let mut d = from_step(false);
    d.declare(FULL);
    turned_disc(&mut d, 15.0, false);
    held("Setup3 declares nothing", &d, "Setup2");
}

/// Setup3 declares the block too: it is judged there, and the holder is named.
#[test]
fn a_holder_in_a_block_under_the_cut_side_of_a_step_holds_the_post() {
    let mut d = from_step(false);
    d.declare(FULL);
    turned_disc(&mut d, 15.0, true);
    refused("Setup3 declares the block too", &d);
}

/// The low side is empty when no setup declares a block.
#[test]
fn a_disc_over_the_low_side_of_a_step_posts() {
    let mut d = from_step(false);
    turned_disc(&mut d, 15.0, false);
    posts("nothing is declared", &d);
}

/// The same disc where Setup1 carries the full box: the geometry is a real hit.
#[test]
fn a_holder_in_the_carried_full_box_holds_the_post() {
    let mut d = from_step(true);
    // With no blank the turn is about the centre of the part, 6 mm high.
    turned_disc(&mut d, 3.0, false);
    refused("the full box is carried", &d);
}
