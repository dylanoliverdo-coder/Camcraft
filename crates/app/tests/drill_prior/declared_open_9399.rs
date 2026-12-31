//! #9399: a setup that takes the stock of the one before it also declares a model
//! as its stock, and that model is an open sheet with two sides: each wall is
//! there two times, one time in each direction. The walls cancel, so no check of
//! the declared stock finds the gap, and a holder fed through the block with no
//! finding. The post is held, and the line names the setup and the model.
//!
//! Provenance: the jobs of the issue, our own synthetic meshes; no vendor
//! material.
//!
//! Gate map (#9399): covers app::setup_stock_open, app::setup_stock_between
//! (passed), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{DeleteEntity, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;

use super::declared_between_9140::takes;
use super::declared_gaps_9139::{from_step, full, round};
use super::declared_over_9073::{Doc, disc_at, posts, refused, sources};
use super::declared_under_9199::{from_channel, lay};

/// The words of the finding of this clause.
const OPEN: &str = "is a model whose mesh is not closed";

/// The sides of a block, in the order of [`sheet`].
const BOTTOM: usize = 0;
const TOP: usize = 1;
const LEFT: usize = 2;
const RIGHT: usize = 3;

/// The second side of a sheet.
#[derive(Clone, Copy, PartialEq)]
enum Back {
    /// None: a sheet with one side.
    No,
    /// Each facet again, the other way round.
    Same,
    /// The same faces, the other way round and with the other diagonals.
    Other,
}

/// The block `dx` x `dy` x 30 on Z0 without the sides `gone`.
fn sheet(dx: f64, dy: f64, gone: &[usize], back: Back) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x * dx * 0.5, y * dy * 0.5, z);
    let sides = [
        [p(-1.0, -1.0, 0.0), p(-1.0, 1.0, 0.0), p(1.0, 1.0, 0.0), p(1.0, -1.0, 0.0)],
        [p(-1.0, -1.0, 30.0), p(1.0, -1.0, 30.0), p(1.0, 1.0, 30.0), p(-1.0, 1.0, 30.0)],
        [p(-1.0, 1.0, 0.0), p(-1.0, -1.0, 0.0), p(-1.0, -1.0, 30.0), p(-1.0, 1.0, 30.0)],
        [p(1.0, -1.0, 0.0), p(1.0, 1.0, 0.0), p(1.0, 1.0, 30.0), p(1.0, -1.0, 30.0)],
        [p(-1.0, -1.0, 0.0), p(1.0, -1.0, 0.0), p(1.0, -1.0, 30.0), p(-1.0, -1.0, 30.0)],
        [p(1.0, 1.0, 0.0), p(-1.0, 1.0, 0.0), p(-1.0, 1.0, 30.0), p(1.0, 1.0, 30.0)],
    ];
    let mut f = Vec::new();
    for (_, [a, b, c, d]) in sides.into_iter().enumerate().filter(|(i, _)| !gone.contains(i)) {
        super::quad(a, b, c, d, &mut f);
        match back {
            Back::No => {}
            Back::Same => f.extend([Triangle::new(a, c, b), Triangle::new(a, d, c)]),
            Back::Other => super::quad(b, a, d, c, &mut f),
        }
    }
    f
}

/// `facets` as the stock that the active setup declares. The source model is
/// deleted, so only the stock is the question.
fn declare(d: &mut Doc, facets: Vec<Triangle>) {
    let w = &d.world;
    d.history.execute(w, ImportModel::from_mesh("fill", Mesh::from_facets(facets)));
    d.history.execute(w, SetStock::new(w, StockShape::FromModel { source: "fill".into() }, Location::default()).expect("declared"));
    d.history.execute(w, DeleteEntity::new(w, "fill").expect("the source model"));
}

/// The disc at `x`, `y` with its retract plane over the declared block, so no
/// rapid of it crosses the bounds of that block.
fn high_disc(x: f64, y: f64, retract: f64) -> OpParams {
    let mut p = disc_at(x, y);
    if let OpParams::Circular { clearance_z, retract_z, .. } = &mut p {
        (*clearance_z, *retract_z) = (Height::fixed(retract + 13.0), Some(Height::fixed(retract)));
    }
    p
}

/// The findings of this clause.
fn named(d: &Doc) -> Vec<String> {
    posting::verification_report(&d.world).problems.into_iter().filter(|p| p.contains(OPEN)).collect()
}

/// The post is held, with one line of this clause for each setup of `setups`.
fn held(what: &str, d: &Doc, setups: &[&str]) {
    let lines = named(d);
    assert_eq!(lines.len(), setups.len(), "{what}: {lines:?}");
    for setup in setups {
        assert!(lines.iter().any(|l| l.contains(&format!("setup '{setup}'")) && l.contains("'fill'")), "{what}: {setup}: {lines:?}");
    }
    assert!(d.verdict().2.is_err(), "{what}: the post must be refused");
}

/// The carried stock is a round, a stepped model, and a channel that lies on its
/// side. The holder feeds through the declared block, over the empty part of it.
fn job(carried: &str, src: SrcRef, gone: &[usize], back: Back) -> Doc {
    let (mut d, dy, at, retract) = match carried {
        "a round" => (round(), 100.0, (44.0, 58.0), 32.0),
        "a stepped model" => (from_step(), 40.0, (25.0, 28.0), 32.0),
        _ => (from_channel(), 40.0, (12.0, 28.0), 67.0),
    };
    if carried == "a lying channel" {
        lay(&mut d, "Setup2");
    }
    declare(&mut d, sheet(100.0, dy, gone, back));
    let mut p = high_disc(at.0, at.1, retract);
    if carried == "a lying channel"
        && let OpParams::Circular { top_z, bottom_z, .. } = &mut p
    {
        (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(7.0));
    }
    d.add("Disc", "Short", src, p);
    d
}

/// The table of the issue. The closed block is refused for the holder, as
/// before. Each open one is refused, and the line names the setup and the model.
#[test]
fn an_open_sheet_that_a_continued_setup_declares_holds_the_post() {
    let mut wrong = Vec::new();
    for (carried, tube) in [("a round", [BOTTOM, TOP]), ("a stepped model", [BOTTOM, TOP]), ("a lying channel", [LEFT, RIGHT])] {
        for src in sources() {
            let closed = job(carried, src.clone(), &[], Back::No);
            refused(&format!("{carried}, {src:?}, closed"), &closed);
            assert_eq!(named(&closed), Vec::<String>::new(), "{carried}: a closed block");
            for (what, gone, back) in [
                ("two ends open, two sides", tube, Back::Same),
                ("two ends open, two sides, other diagonals", tube, Back::Other),
                ("no top and no right side, two sides, other diagonals", [TOP, RIGHT], Back::Other),
                ("two ends open, one side", tube, Back::No),
            ] {
                let d = job(carried, src.clone(), &gone, back);
                let (lines, posted) = (named(&d), d.verdict().2.is_ok());
                let right = lines.len() == 1 && lines[0].contains("setup 'Setup2' declares") && lines[0].contains("'fill'");
                if posted || !right {
                    wrong.push(format!("{carried}, {src:?}, {what}: posted {posted}, {lines:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Far from the block, a closed one posts. An open one is held there too: what
/// stands under the gap is not known. A box as the declared stock is a way out.
#[test]
fn a_disc_clear_of_the_block_posts_with_a_closed_mesh_and_with_a_box() {
    let clear = |facets: Vec<Triangle>| {
        let mut d = round();
        declare(&mut d, facets);
        d.add("Disc", "Short", SrcRef::Stock, high_disc(44.0, 90.0, 32.0));
        d
    };
    posts("a closed mesh", &clear(sheet(100.0, 100.0, &[], Back::No)));
    // Each face is there in the two directions, and none is missing.
    posts("a closed mesh with two sides", &clear(sheet(100.0, 100.0, &[], Back::Same)));
    let mut d = clear(sheet(100.0, 100.0, &[BOTTOM, TOP], Back::Same));
    held("an open mesh", &d, &["Setup2"]);
    d.declare(full(100.0, 100.0, 30.0));
    d.generate("Disc");
    assert_eq!(named(&d), Vec::<String>::new());
    posts("a box", &d);
}

/// The block of a setup between two others is compared with the carried stock by
/// its surfaces, and an open sheet has none there. It has no operation here.
#[test]
fn an_open_sheet_of_a_setup_between_two_others_holds_the_post() {
    for own in [false, true] {
        let mut d = from_step();
        declare(&mut d, sheet(100.0, 40.0, &[BOTTOM, TOP], Back::Same));
        assert_eq!(named(&d), Vec::<String>::new(), "no operation");
        takes(&mut d, "Setup3", "Setup2");
        if own {
            d.declare(full(100.0, 40.0, 30.0));
        }
        d.add("Disc", "Short", SrcRef::Stock, high_disc(25.0, 60.0, 32.0));
        held(&format!("Setup3 declares a box: {own}"), &d, &["Setup2"]);
    }
}

/// Setup3 has an unedited copy of the first stock. The simulation carries the
/// stock of Setup1 past it, so the block of Setup2 before it is lost too (#9226).
#[test]
fn an_open_sheet_before_an_unedited_copy_holds_the_post() {
    for cut_first in [true, false] {
        let mut d = from_step();
        declare(&mut d, sheet(100.0, 40.0, &[BOTTOM, TOP], Back::Same));
        takes(&mut d, "Setup3", "Setup1");
        let w = &d.world;
        d.history.execute(w, SetSetupStockSource::new(w, "Setup3", StockSource::Own).expect("own"));
        if cut_first {
            d.activate("Setup1");
            d.add("First", "Short", SrcRef::Stock, high_disc(25.0, 90.0, 32.0));
        }
        takes(&mut d, "Setup4", "Setup3");
        d.add("Disc", "Short", SrcRef::Stock, high_disc(25.0, 60.0, 32.0));
        // With no cut in Setup1, the program starts on the block of Setup3.
        held_or_clear(cut_first, &d);
    }
}

fn held_or_clear(is_held: bool, d: &Doc) {
    if is_held {
        held("the stock of Setup1 goes past the copy", d, &["Setup2"]);
    } else {
        assert_eq!(named(d), Vec::<String>::new(), "the program starts on the copy");
    }
}

/// A copy that nobody edited declares nothing, and the setup that takes its own
/// stock is named as before: one line for the one open model.
#[test]
fn an_unedited_copy_of_an_open_stock_is_not_named() {
    let open = Mesh::from_facets(sheet(100.0, 40.0, &[BOTTOM, TOP], Back::Same));
    let mut d = Doc::carrying(Some(open), StockShape::FromModel { source: "blank".into() }, Location::default());
    d.add("Disc", "Short", SrcRef::Stock, high_disc(25.0, 60.0, 32.0));
    let lines = named(&d);
    assert!(lines.len() == 1 && lines[0].contains("the stock of setup 'Setup1'"), "{lines:?}");
}
