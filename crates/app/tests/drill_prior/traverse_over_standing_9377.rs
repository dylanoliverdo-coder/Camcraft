//! #9377 with #9445: the block that only another folder shows, where a later setup in the same hold declares a stock of another size.
//! The block has the size of the one that stands, and the first traverse goes over it.
//! Provenance: our own synthetic fixtures, specced from the row of the review of #9445 in the issue.
//!
//! Gate map (#9377): covers app::operation (blocks_beside, rapid_clip, round_top), app::rest (others, behind_clip).

use camcraft_app::commands::{CreateSetup, SetStock};
use camcraft_app::setup_stock::{StockSource, effective, effective_stock_aabb};

use super::*;

/// The model of the own stock of Setup3 is an imported box.
#[derive(Clone, Copy, PartialEq)]
enum Own {
    Box,
    Model,
}

/// Setup1 has the block 100 x 40 x 30, and "Slot" there in a folder along Y- with 3 copies 20.001 apart. Copy 2 is off, and copy 3 has a
/// block of its own. Setup3 is in the same hold with its own stock of `size`.
fn doc(size: [f64; 3], own: Own, copy_3: bool) -> Doc {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    assert_eq!(effective(w, "Setup3"), Some(StockSource::Own), "the default in the same hold");
    let mut d = slot_on(d, &PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: 20.001 });
    slot_copy(&mut d, 2, false);
    if !copy_3 {
        slot_copy(&mut d, 3, false);
    }
    d.activate("Setup3");
    let shape = match own {
        Own::Box => StockShape::Box { dx: size[0], dy: size[1], dz: size[2] },
        Own::Model => {
            let [x, y, z] = [size[0] * 0.5, size[1] * 0.5, size[2]];
            let blank = camcraft_app::geometry::cube(Point3::new(-x, -y, 0.0), Point3::new(x, y, z));
            let w = &d.world;
            d.history.execute(w, ImportModel::from_mesh("blank", blank));
            StockShape::FromModel { source: "blank".into() }
        }
    };
    let w = &d.world;
    d.history.execute(w, SetStock::new(w, shape, Location::default()).expect("stock"));
    let b = effective_stock_aabb(&d.world, Some("Setup3")).expect("the stock");
    assert!((b.max.z - size[2]).abs() < 1e-6, "{b:?}");
    d
}

/// "Drill1" in Setup3 at Y0, over the own stock. Its own path is clear of the second block.
fn drill_at(d: &mut Doc, top: f64, clearance: f64, xs: Option<[f64; 2]>) {
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let w = &d.world;
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, top + 2.0, 3.0);
    if let OpParams::Drill { clearance_z, top_z, holes, .. } = &mut params {
        (*clearance_z, *top_z) = (Height::fixed(clearance), Height::fixed(top));
        holes.iter_mut().for_each(|hole| (hole.entry_z, hole.floor_z) = (top, top - 2.0));
        holes.iter_mut().zip(xs.into_iter().flatten()).for_each(|(hole, x)| hole.xy.x = x);
    }
    d.add("Drill1", "Drill", SrcRef::Stock, params);
}

fn drill_in_setup3(d: &mut Doc, top: f64, clearance: f64) {
    drill_at(d, top, clearance, None);
}

/// The holes are past the end of the blocks at X50, so no copy of the drill goes near one but on the first traverse.
fn drill_past_the_end(d: &mut Doc, top: f64, clearance: f64) {
    drill_at(d, top, clearance, Some([70.0, 85.0]));
}

/// The row of the issue: the own stock is 10 mm lower than the block that stands. With a model as the own stock the post stops earlier,
/// at the program sim, so that row reads the finding of the path only.
#[test]
fn a_lower_own_stock_does_not_hide_the_height_of_the_second_block() {
    for (own, copy_3, clearance, hit) in [
        (Own::Box, true, 25.0, true),
        (Own::Box, false, 25.0, false),
        (Own::Box, true, 35.0, false),
        (Own::Model, true, 25.0, true),
    ] {
        let mut d = doc([100.0, 40.0, 20.0], own, copy_3);
        drill_in_setup3(&mut d, 20.0, clearance);
        let what = format!("copy 3 {copy_3}, clearance {clearance}, model {}", own == Own::Model);
        if hit {
            match own {
                Own::Box => held(&what, &d, "Drill1", 30.0),
                Own::Model => {
                    let (low, posted) = verdict(&d, "Drill1");
                    assert_eq!(low, Some(30.0), "{what}");
                    assert!(posted.is_err(), "{what}");
                }
            }
            assert_eq!(live(&d, "Drill1"), Some(30.0), "{what}: the live read");
        } else {
            posts(&what, &d, "Drill1");
        }
    }
}

/// "Drill1" goes into a folder with the row of the slot: its copy 2 is off, and its copy 3 is where the second block stands.
fn own_row(d: &mut Doc) {
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: 20.001 };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Drill1".to_owned()]).expect("folder"));
    switch_of(d, "Drill1", 2, false);
    // The slot is beside a block more than before.
    d.generate("Slot");
    d.generate("Drill1");
}

/// The row of review 6533051500: the drill has a copy of its own at the second block. That is no proof that the place is on the first
/// block. With copy 3 of the slot off, only that copy of the drill shows the block.
#[test]
fn a_copy_of_its_own_does_not_hide_the_second_block() {
    for (copy_3, clearance, hit) in [(true, 25.0, true), (false, 25.0, true), (true, 35.0, false), (false, 35.0, false)] {
        let mut d = doc([100.0, 40.0, 20.0], Own::Box, copy_3);
        drill_past_the_end(&mut d, 20.0, clearance);
        own_row(&mut d);
        let what = format!("copy 3 of the slot {copy_3}, clearance {clearance}");
        if hit {
            held(&what, &d, "Drill1", 30.0);
            assert_eq!(live(&d, "Drill1"), Some(30.0), "{what}: the live read");
        } else {
            posts(&what, &d, "Drill1");
        }
    }
}

/// The copies of the drill are 40 mm apart along the one block of 100. What Setup1 leaves of it goes over the two places. Two parts
/// that stand 110 apart are not one.
#[test]
fn a_copy_of_its_own_on_the_first_block_shows_no_block_after_a_cut() {
    for (cut_before, spacing, clearance, hit) in [(true, 40.0, 25.0, false), (false, 40.0, 25.0, false), (true, 110.0, 25.0, true)] {
        let along_x = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing };
        let mut d = doc([100.0, 40.0, 20.0], Own::Box, false);
        if !cut_before {
            let w = &d.world;
            d.history.execute(w, DeleteEntity::new(w, "Slot").expect("delete"));
        }
        drill_in_setup3(&mut d, 20.0, clearance);
        let w = &d.world;
        d.history.execute(w, CreatePatternFolder::new(w, &along_x, Default::default(), &["Drill1".to_owned()]).expect("folder"));
        if cut_before {
            d.generate("Slot");
        }
        d.generate("Drill1");
        let what = format!("a cut before {cut_before}, {spacing} apart, clearance {clearance}");
        if hit {
            held(&what, &d, "Drill1", 30.0);
        } else {
            posts(&what, &d, "Drill1");
        }
    }
}

/// A higher block in Setup1 is another verdict in Setup3.
#[test]
fn an_edit_of_the_standing_block_is_read_by_the_traverse() {
    let mut d = doc([100.0, 40.0, 20.0], Own::Box, true);
    drill_in_setup3(&mut d, 20.0, 35.0);
    assert_eq!(verdict(&d, "Drill1").0, None);
    d.activate("Setup1");
    let w = &d.world;
    d.history.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 40.0, dz: 40.0 }, Location::default()).expect("stock"));
    assert!(!d.fresh("Drill1"));
    d.generate("Slot");
    d.generate("Drill1");
    held("the higher block", &d, "Drill1", 40.0);
}

/// The tool looks along Y-, so the second block is higher along it. An own stock that is declared wider, narrower or lower does not
/// change where that block ends: at 60.002.
#[test]
fn a_tilted_tool_reads_the_second_block_with_each_own_stock() {
    for size in [[100.0, 40.0, 30.0], [100.0, 60.0, 30.0], [100.0, 79.0, 30.0], [100.0, 30.0, 30.0], [100.0, 40.0, 20.0]] {
        for copy_3 in [true, false] {
            let mut d = doc(size, Own::Box, copy_3);
            tilted_disc(&mut d, 45.0);
            let what = format!("{size:?}, copy 3 {copy_3}");
            if copy_3 {
                let top = verdict(&d, "Disc").0.unwrap_or_else(|| panic!("{what}: no finding"));
                assert!(top >= 60.002 - 1e-3 && top < 40.002 + 0.5 * size[1].max(40.0) + 1e-3, "{what}: {top}");
                assert!(verdict(&d, "Disc").1.is_err(), "{what}");
            } else {
                assert_eq!(verdict(&d, "Disc").0, None, "{what}");
            }
        }
    }
}

/// Two bars of 30 mm lie along X, each with a side of its mesh on top and to the front (#9400). The tool looks along Y-. The true round of
/// the second bar ends at 55.002, and its mesh 0.07 mm lower. Setup2 takes the uncut bar of Setup1.
/// Setup3 declares a smaller box in the same hold, and the bar still stands.
#[test]
fn a_second_round_bar_is_read_at_its_true_round() {
    use camcraft_app::geometry::{quat_from_axis_angle, quat_mul};
    let rot = quat_mul(quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2), quat_from_axis_angle(2, 5.625_f64.to_radians()));
    let at = Location { pos: Point3::new(-50.0, 0.0, 15.0), rot };
    for (setup, copy_3) in [("Setup1", true), ("Setup2", true), ("Setup3", true), ("Setup1", false), ("Setup3", false)] {
        let mut d = Doc::carrying(None, StockShape::Cylinder { diameter: 30.0, height: 100.0 }, at);
        let b = effective_stock_aabb(&d.world, Some("Setup1")).expect("the bar");
        assert!((b.max.x - 50.0).abs() < 1e-6 && b.max.z < 29.95, "it lies along X with a side on top: {b:?}");
        d = slot_on(d, &PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 3, spacing: 20.001 });
        slot_copy(&mut d, 2, false);
        if !copy_3 {
            slot_copy(&mut d, 3, false);
        }
        if setup == "Setup3" {
            let w = &d.world;
            d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
            d.activate("Setup3");
            let w = &d.world;
            d.history.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 20.0, dz: 20.0 }, Location::default()).expect("stock"));
        }
        d.activate(setup);
        tilted_disc(&mut d, 30.0);
        let (low, posted) = verdict(&d, "Disc");
        let want = copy_3.then_some(55.002);
        for (read, got) in [("generate", low), ("the post", live(&d, "Disc"))] {
            assert_eq!(got.map(|z| (z * 1e3).round() / 1e3), want, "{setup}, copy 3 {copy_3}, {read}");
        }
        assert!(!copy_3 || posted.is_err(), "{setup}");
    }
}

/// The mesh of the block that stands is lost. Its height is then not known, so Generate gives the reason, and the old path does not post.
#[test]
fn a_standing_block_that_cannot_be_read_is_refused_by_name() {
    for copy_3 in [true, false] {
        let mut d = doc([100.0, 40.0, 20.0], Own::Box, copy_3);
        drill_in_setup3(&mut d, 20.0, 35.0);
        posts("before", &d, "Drill1");
        let stock = camcraft_app::setup::stock_entity(&d.world, Some("Setup1")).expect("the stock of Setup1");
        model::set_facets(&d.world, &stock, Vec::new().into());
        let said = GenerateOperation::new(&d.world, "Drill1").map(|_| ()).map_err(|e| format!("{e:?}"));
        if copy_3 {
            let why = said.expect_err("no height");
            assert!(why.contains("the stock of an earlier setup in the same hold cannot be read"), "{why}");
            assert!(verdict(&d, "Drill1").1.is_err());
        } else {
            said.expect("no block of another folder");
        }
    }
}
