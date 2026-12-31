//! #9809: what Setup1 cut from the block, and what a later setup declares, as the proof of one part at a second place: holes, a narrower own
//! stock, the uncut block again, a whole bottom, and a reamed hole.
//! Provenance: our own synthetic fixtures, specced from the jobs of the reviews.
//!
//! Gate map (#9809): covers app::rest (one_part, on_the_table, copies, cut_reading), app::operation (rapid_copies).

use super::*;

/// Setup1 has a block 40 wide with four holes, and the setup after it declares one of 20 at the same place. By the declared stock a second
/// part stands 30 beside the first one. The document says the two things, so the cuts before it never free the place: not with holes
/// through the block, and not in a third setup that carries the narrow stock on.
#[test]
fn holes_before_a_narrower_own_stock_free_no_place() {
    for floor in [None, Some(10.0), Some(-3.0)] {
        for own_copy in [false, true] {
            for third in [false, true] {
                let mut d = block(false, StockSource::Own);
                if let Some(floor) = floor {
                    d.activate("Setup1");
                    let mut holes = drill(0.0, 35.0, 3.0);
                    if let OpParams::Drill { holes: at, top_z, .. } = &mut holes {
                        *top_z = Height::fixed(35.0);
                        *at = [(-42.0, -14.0), (42.0, -14.0), (-42.0, 14.0), (42.0, 14.0)].iter().map(|(x, y)| camcraft_app::drilling::Hole { xy: Point2::new(*x, *y), radius: 3.0, entry_z: 30.0, floor_z: floor, through: floor < 0.0, stepped: false }).collect();
                    }
                    let w = &d.world;
                    d.history.execute(w, AddTool::new(w, "Long", Tool { diameter: 6.0, flute_len: 60.0, ..catalog_tool("DR-0600") }).expect("tool"));
                    d.add("Holes", "Long", SrcRef::Entity("part".into()), holes);
                    d.activate("Setup2");
                }
                d.declare(StockShape::Box { dx: 100.0, dy: 20.0, dz: 30.0 });
                if third {
                    d.add("Top", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
                    let w = &d.world;
                    d.history.execute(w, CreateSetup::new(w, Some("Setup3"), None).expect("Setup3"));
                    stock_from(&mut d, "Setup3", StockSource::FromPrevious);
                    d.activate("Setup3");
                }
                let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
                if own_copy {
                    folder_of(&mut d, "Drill1", 2, 30.0);
                } else {
                    d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
                    folder_of(&mut d, "Slot", 2, 30.0);
                    d.generate("Slot");
                }
                d.generate("Drill1");
                let (warnings, posted) = answer(&d, "Drill1", &format!("narrower-{floor:?}-{own_copy}-{third}"));
                assert!(!warnings.is_empty() && posted.is_err(), "floor {floor:?}, its own copy: {own_copy}, a third setup: {third}: {warnings:?}, {posted:?}");
            }
        }
    }
}

/// Setup2 has an own stock and cuts the block narrow, and Setup3 declares the uncut block again. Copy 2 of its slot is 30 beside.
#[test]
fn a_third_setup_with_the_uncut_block_again_frees_no_place() {
    for narrow in [true, false] {
        let mut d = block(false, StockSource::Own);
        if narrow {
            trims(&mut d, Cut::Narrow, "Mill");
            trimmed_by(true).iter().for_each(|op| d.generate(op));
        }
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), None).expect("Setup3"));
        stock_from(&mut d, "Setup3", StockSource::Own);
        d.activate("Setup3");
        d.declare(BLOCK);
        d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
        folder_of(&mut d, "Slot", 2, 30.0);
        ["Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
        let (warnings, posted) = answer(&d, "Drill1", &format!("uncut-again-{narrow}"));
        assert_eq!((!warnings.is_empty(), posted.is_err()), (narrow, narrow), "narrow {narrow}: {warnings:?}, {posted:?}");
    }
}

/// The whole bottom of the block stands after Setup1: nothing is cut, or two flats down to Z0.2, or the top is faced down to Z10. Setup3 stands
/// on its end, and copy 2 of its slot is 35 beside the first place and 15 over it or under it, as Setup2 sees it. The bottoms are not on one
/// level there, so after a cut a second part can stand there. The hop goes through it, or copy 2 of the drill at Y-27 goes down into it.
#[test]
fn a_whole_bottom_is_no_proof_for_a_part_on_another_level() {
    for cut in ["none", "flats", "face"] {
        for (x, copy) in [(15.0, false), (-15.0, false), (15.0, true), (-15.0, true)] {
            let mut d = block(cut == "flats", StockSource::Own);
            // The slot in the end of the block must not cut the part.
            let w = &d.world;
            d.history.execute(w, DeleteEntity::new(w, "part").expect("the model"));
            let part = camcraft_app::geometry::cube(Point3::new(-40.0, -5.0, 0.0), Point3::new(40.0, 5.0, 6.0));
            d.history.execute(w, ImportModel::from_mesh("part", part));
            for name in trimmed_by(cut == "flats") {
                floor_of(&mut d, name, 0.2);
            }
            if cut == "face" {
                d.activate("Setup1");
                d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
                d.activate("Setup2");
            }
            if copy {
                d.add("Slot", "Mill", SrcRef::Stock, slot_across(-12.0, 45.0));
                floor_of(&mut d, "Slot", 10.0);
                low_drill(&mut d, -12.0);
                folder_of(&mut d, "Drill1", 2, 15.0);
            } else {
                let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
            }
            slot_on_its_end(&mut d, [x, -35.0]);
            let what = format!("{cut}, {x} over, a copy: {copy}");
            let held = match GenerateOperation::new(&d.world, "Drill1") {
                Err(e) => {
                    assert!(copy && e.to_string().contains("is not cut as the first one"), "{what}: {e}");
                    Err(e.to_string())
                }
                Ok(made) => {
                    d.history.execute(&d.world, made);
                    // It carries what the drill leaves.
                    d.generate("Slot3");
                    let (warnings, posted) = answer(&d, "Drill1", &what.replace([' ', ',', ':'], "-"));
                    assert_eq!(warnings.is_empty(), posted.is_ok(), "{what}: {warnings:?}, {posted:?}");
                    posted
                }
            };
            assert_eq!(held.is_err(), cut != "none", "{what}: {held:?}");
        }
    }
}

/// The slot `name` goes down to `floor`.
fn floor_of(d: &mut Doc, name: &str, floor: f64) {
    let w = &d.world;
    let mut params = model::operation_of(w, &model::find_by_name(w, name).expect("op")).expect("op").params;
    if let OpParams::Slot { bottom_z, .. } = &mut params {
        *bottom_z = Height::fixed(floor);
    }
    d.history.execute(w, EditOperationParams::new(w, name, params).expect("params"));
    d.generate(name);
}

/// "Slot3" in Setup3, which carries the stock and stands on its end, and its copy 2 at `to`.
fn slot_on_its_end(d: &mut Doc, to: [f64; 2]) {
    let w = &d.world;
    d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    d.history.execute(w, camcraft_app::commands::AlignPartToSetup::angles(w, "Setup3", [0.0, 90.0, 0.0]).expect("turn"));
    stock_from(d, "Setup3", StockSource::FromPrevious);
    d.activate("Setup3");
    let b = camcraft_app::setup_stock::effective_stock_aabb(&d.world, Some("Setup3")).expect("the block");
    let (at, top) = (0.5 * (b.min.x + b.max.x), b.max.z);
    let mut slot = slot_across(0.0, 45.0);
    if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, .. } = &mut slot {
        (*a, *b, *width) = (Point2::new(at, -30.0), Point2::new(at, 30.0), 10.0);
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(top + 25.0), Height::fixed(top), Height::fixed(top - 4.0));
    }
    d.add("Slot3", "Mill", SrcRef::Stock, slot);
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [to[0], to[1], 0.0], count: 2, spacing: to[0].hypot(to[1]) };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot3".to_owned()]).expect("folder"));
    d.generate("Slot3");
}

/// One reamed hole takes a little of the block that is 40 wide, so it stays one block 30 beside, carried or not.
#[test]
fn a_reamed_hole_leaves_one_block() {
    for from in [StockSource::FromPrevious, StockSource::Own] {
        let mut d = block(false, from);
        d.activate("Setup1");
        let w = &d.world;
        d.history.execute(w, AddTool::new(w, "Ream", Tool { kind: ToolKind::Reamer, tip_angle: 90.0, tip_diameter: 5.5, diameter: 6.0, flute_len: 60.0, ..catalog_tool("DR-0600") }).expect("tool"));
        let mut hole = drill(14.0, 35.0, 3.0);
        if let OpParams::Drill { holes, top_z, .. } = &mut hole {
            *top_z = Height::fixed(35.0);
            holes.iter_mut().for_each(|h| (h.entry_z, h.floor_z) = (30.0, 10.0));
        }
        d.add("Hole", "Ream", SrcRef::Entity("part".into()), hole);
        d.activate("Setup2");
        d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        let _ = hop(&mut d, [(-61.0, -35.0), (61.0, -35.0)]);
        folder_of(&mut d, "Slot", 2, 30.0);
        ["Slot", "Drill1"].into_iter().for_each(|op| d.generate(op));
        let (warnings, posted) = answer(&d, "Drill1", &format!("reamed-{from:?}"));
        assert!(warnings.is_empty() && posted.is_ok(), "{from:?}: {warnings:?}, {posted:?}");
    }
}
