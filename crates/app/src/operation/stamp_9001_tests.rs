//! Pins of the salts of `stamp_9001`: which paths read Stale one time, and which keep their stamp. Our own synthetic blocks.

use super::*;
use crate::commands::{AddTool, History, SetStock};
use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
use crate::schema::Location;
use crate::stock::StockShape;

/// A 30 mm block and an 8 mm end mill with a flute of `flute` mm and a
/// 10 mm shank.
fn world(flute: f64) -> World {
    world_with(flute, 10.0, 40.0)
}

fn world_with(flute: f64, shank_d: f64, shank_len: f64) -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
    h.execute(&world, AddTool::new(&world, "EM8", crate::tools::Tool { flute_len: flute, shank_d, shank_len, ..mill }).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
    world
}

/// Whether the salt moves the stamp of `p` on the stock.
fn salted(world: &World, p: &OpParams) -> bool {
    salted_on(world, &SrcRef::Stock, p)
}

fn salted_on(world: &World, src: &SrcRef, p: &OpParams) -> bool {
    let stamp = |before: bool| {
        SKIP_RAPID_STACK_SALT.with(|c| c.set(before));
        let s = current_stamp(world, "EM8", src, p, "Op", None).expect("digest");
        SKIP_RAPID_STACK_SALT.with(|c| c.set(false));
        s
    };
    stamp(true) != stamp(false)
}

fn drill(clearance: f64, hop: Option<f64>) -> OpParams {
    let mut p = seed_params(OpType::Drill.ordinal());
    if let OpParams::Drill { clearance_z, retract_z, top_z, .. } = &mut p {
        (*clearance_z, *retract_z, *top_z) = (Height::fixed(clearance), hop.map(Height::fixed), Height::fixed(5.0));
    }
    p
}

fn face(cut: f64, lean: Option<Tilt>) -> OpParams {
    let mut p = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { cut_z, clearance_z, tilt, .. } = &mut p {
        (*cut_z, *clearance_z, *tilt) = (Height::fixed(cut), Height::fixed(50.0), lean);
    }
    p
}

#[test]
fn only_an_op_whose_stack_can_ride_under_the_stock_top_reads_stale() {
    let w = world(19.0);
    assert!(salted(&w, &drill(50.0, Some(10.0))), "the shank starts at Z29: stale");
    assert!(!salted(&w, &drill(50.0, Some(11.0))), "the shank starts at the top: kept");
    assert!(!salted(&w, &drill(50.0, None)), "no hop: kept");
    assert!(salted(&w, &drill(10.0, None)), "a Clearance in the stock: stale");
    assert!(salted(&w, &face(10.0, None)), "a cut deeper than the flutes: stale");
    assert!(!salted(&w, &face(11.0, None)), "a cut as deep as the flutes: kept");
}

/// A shank no wider than the cutter is under the cutter's own reading: the
/// holder over it decides, as in the law.
#[test]
fn a_shank_as_thin_as_the_cutter_leaves_the_holder_to_decide() {
    let thin = |shank_len: f64| world_with(5.0, 8.0, shank_len);
    assert!(salted(&thin(14.0), &face(10.0, None)), "the holder starts at Z29: stale");
    assert!(!salted(&thin(15.0), &face(10.0, None)), "the holder starts at the top: kept");
    assert!(salted(&world_with(5.0, 8.1, 40.0), &face(10.0, None)), "a wider shank at Z15: stale");
}

/// A fine bore's shift is a rapid at the bottom of the hole: a Retract over
/// the stock, or none, says nothing about it.
#[test]
fn a_fine_bore_reads_stale_at_each_retract() {
    let w = world(19.0);
    for hop in [None, Some(10.0), Some(31.0)] {
        let mut p = drill(50.0, hop);
        if let OpParams::Drill { cycle, .. } = &mut p {
            *cycle = crate::drilling::CycleChoice::FineBore { shift_x_um: 0, shift_y_um: -300 };
        }
        assert!(salted(&w, &p), "Retract {hop:?}: stale");
    }
    assert!(!salted(&w, &drill(50.0, Some(31.0))), "a plain drill there: kept");
}

/// #9049: the law reads the tip lower by the excess of a coarse model, of
/// the source or of the stock. A stack level with the top is then in
/// question, and one that is over it by more than the excess is not.
#[test]
fn a_stack_level_with_the_top_of_a_coarse_model_reads_stale() {
    use crate::commands::ImportModel;
    use crate::geometry::cube;
    use crate::operation::material::{judged_excess, judged_material};
    use crate::operation::{FeatureSel, GeoSel};
    let w = world(19.0);
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
    let boss = SrcRef::Entity("boss".into());
    let pick = SrcRef::Selection(vec![GeoSel { entity: "boss".into(), feature: FeatureSel::Chain(7) }]);
    let coarse = |name: &str, chord: Option<f64>| {
        let entity = crate::model::find_by_name(&w, name).expect("entity");
        crate::model_fidelity::set(&w, &entity, chord);
        // Generation's own number, for each source.
        for src in [&SrcRef::Stock, &boss, &pick] {
            let judged = judged_material(&w, None, src).expect("material").excess;
            assert!((judged_excess(&w, None, src) - judged).abs() < 1e-12, "{src:?}");
        }
    };
    let stock = crate::setup::stock_entity_name(&w, None);
    let (level, over) = (face(11.0, None), face(11.02, None));
    assert!(!salted_on(&w, &boss, &level), "full fidelity: kept");
    coarse("boss", Some(0.015));
    assert!(judged_excess(&w, None, &pick) > 0.0, "a pick on a coarse model reads its excess");
    assert!(salted_on(&w, &boss, &level), "a coarse source: stale");
    assert!(!salted_on(&w, &boss, &over), "0.02 mm over the top: kept");
    assert!(!salted(&w, &level), "the stock is exact: kept");
    coarse("boss", None);
    coarse(&stock, Some(0.015));
    assert!(salted_on(&w, &boss, &level), "a coarse stock under an exact source: stale");
    assert!(salted(&w, &level), "a coarse stock: stale");
}

/// A vouch or a fresh import clears the mark of a model of unknown fidelity
/// and moves no input of the path. So the mark must not move the stamp: not
/// of the source, of a pick, or of the stock, and not beside a stock whose
/// own chord is known.
#[test]
fn a_cleared_mark_of_unknown_fidelity_moves_no_stamp() {
    use crate::commands::ImportModel;
    use crate::geometry::cube;
    use crate::model_fidelity::{UNKNOWN_MM, set};
    use crate::operation::{FeatureSel, GeoSel};
    let w = world(19.0);
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
    let find = |name: &str| crate::model::find_by_name(&w, name).expect("entity");
    let (boss, stock) = (find("boss"), find(&crate::setup::stock_entity_name(&w, None)));
    let pick = SrcRef::Selection(vec![GeoSel { entity: "boss".into(), feature: FeatureSel::Chain(7) }]);
    for src in [SrcRef::Stock, SrcRef::Entity("boss".into()), pick] {
        for (marked, cleared) in [(None, None), (Some(0.015), Some(0.015)), (Some(UNKNOWN_MM), None)] {
            for (cut, stale) in [(10.0, true), (11.0, cleared.is_some()), (11.02, false)] {
                let p = face(cut, None);
                let stamp = || current_stamp(&w, "EM8", &src, &p, "Op", None).expect("digest");
                set(&w, &boss, Some(UNKNOWN_MM));
                set(&w, &stock, marked);
                let before = stamp();
                assert_eq!(salted_on(&w, &src, &p), stale, "marked: {src:?}, stock {marked:?}, cut {cut}");
                set(&w, &boss, None);
                set(&w, &stock, cleared);
                assert_eq!(before, stamp(), "{src:?}, stock {marked:?}, cut {cut}");
                assert_eq!(salted_on(&w, &src, &p), stale, "cleared: {src:?}, stock {marked:?}, cut {cut}");
            }
        }
    }
}

/// #9258: a path from before the law read the true round reads Stale one
/// time on a round, and keeps its stamp on a box and over the top.
#[test]
fn a_round_reads_stale_once_more_and_a_box_does_not() {
    let round = world(19.0);
    let shape = StockShape::Cylinder { diameter: 80.0, height: 30.0 };
    History::default().execute(&round, SetStock::new(&round, shape, Location::default()).expect("stock"));
    let moved = |w: &World, p: &OpParams| {
        let stamp = |before: bool| {
            SKIP_ROUND_SALT.with(|c| c.set(before));
            let s = current_stamp(w, "EM8", &SrcRef::Stock, p, "Op", None).expect("digest");
            SKIP_ROUND_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    assert!(moved(&round, &face(10.0, None)), "a round: stale");
    assert!(!moved(&round, &face(11.0, None)), "the shank starts at the top of the round: kept");
    assert!(!moved(&world(19.0), &face(10.0, None)), "a box: kept");
}

/// #9281: an operation in no folder writes nothing for its copies, and one in a folder does.
#[test]
fn only_a_member_of_a_folder_with_copies_writes_them() {
    use crate::commands::{CreateOperation, CreatePatternFolder};
    use crate::schema::PatternKind;
    let w = world(19.0);
    let mut h = History::default();
    for name in ["In", "Out"] {
        h.execute(&w, CreateOperation::new(&w, name, "EM8", SrcRef::Stock, face(11.0, None)).expect("operation"));
    }
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 90.0 };
    h.execute(&w, CreatePatternFolder::new(&w, &kind, Default::default(), &["In".to_owned()]).expect("folder"));
    let wrote = |name: &str| {
        let mut d = std::hash::DefaultHasher::new();
        let copies = write_copies(&w, name, None, &crate::rest::places(&w, name), &mut d);
        assert_eq!(copies, d.finish() != std::hash::DefaultHasher::new().finish());
        copies
    };
    assert!(wrote("In") && !wrote("Out") && !wrote("no such operation"));
}

/// #9331: the stamps that the version before wrote for a member of a folder ("In"), and beside a block of another folder ("Out",
/// #9280), are not the ones of today, so those paths are out of date.
#[test]
fn a_path_from_before_thin_stock_was_read_is_out_of_date() {
    use crate::commands::{CreateOperation, CreatePatternFolder, GenerateOperation};
    let w = world(19.0);
    let mut h = History::default();
    for name in ["In", "Out"] {
        h.execute(&w, CreateOperation::new(&w, name, "EM8", SrcRef::Stock, face(11.0, None)).expect("operation"));
    }
    let kind = crate::schema::PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 90.0 };
    h.execute(&w, CreatePatternFolder::new(&w, &kind, Default::default(), &["In".to_owned()]).expect("folder"));
    h.execute(&w, GenerateOperation::new(&w, "In").expect("path"));
    let (own, others) = (crate::rest::places(&w, "In"), crate::rest::places_of_others(&w, "Out", None).expect("places"));
    assert_eq!(others.len(), 1, "copy 2 of the folder");
    // #9377 changed the word beside a block of another folder, and wrote the proof behind each place.
    type Word = &'static [u8];
    let words: [(_, [Word; 3], _, &[u8]); 2] = [
        ("In", [b"each-rapid-at-each-copy-9281", b"each-rapid-at-each-copy-9281", b"each-feed-at-each-copy-9342"], own, &[]),
        ("Out", [b"blocks-of-other-folders-9280", b"blocks-of-other-folders-9377", b"feeds-beside-blocks-of-other-folders-9342"], others, &[crate::rest::Proof::Uncut as u8]),
    ];
    for (name, [before, word, feeds], read, proof) in words {
        let by_hand = |salts: &[&[u8]], proof: &[u8]| {
            let mut d = std::hash::DefaultHasher::new();
            salts.iter().for_each(|s| d.write(s));
            read.iter().flatten().for_each(|v| d.write_u64(v.to_bits()));
            proof.iter().for_each(|p| d.write_u8(*p));
            crate::rest::write_ahead(&w, name, None, &mut d);
            d.finish()
        };
        let mut now = std::hash::DefaultHasher::new();
        let copies = write_copies(&w, name, None, &crate::rest::places(&w, name), &mut now);
        write_shown(&w, name, None, (&face(11.0, None), &shown(&w, name, None)), copies, &mut now);
        assert_ne!(now.finish(), by_hand(&[before], &[]), "{name}: as before");
        assert_ne!(now.finish(), by_hand(&[word, b"thin-stock-at-a-copy-9331"], proof), "{name}: before the feeds were read (#9342)");
        // A member of the folder keeps the stamp of #9342.
        let as_9342 = now.finish() == by_hand(&[before, b"thin-stock-at-a-copy-9331", feeds], &[]);
        assert_eq!(as_9342, name == "In", "{name}: the stamp of #9342");
        assert_eq!(now.finish(), by_hand(&[word, b"thin-stock-at-a-copy-9331", feeds], proof), "{name}: nothing else moved");
    }
}

/// #9342: beside a block that only another folder shows, a verdict from before did not read a feed. With no folder nothing is written.
#[test]
fn a_path_in_no_folder_beside_a_block_of_another_folder_reads_stale_once_more() {
    use crate::commands::{CreateOperation, CreatePatternFolder};
    use crate::schema::PatternKind;
    let w = world(19.0);
    let mut h = History::default();
    // A folder after "Out" shows its block with no path of its own.
    for name in ["Out", "In"] {
        h.execute(&w, CreateOperation::new(&w, name, "EM8", SrcRef::Stock, face(11.0, None)).expect("operation"));
    }
    let stamp = |others: &Shown| {
        let mut d = std::hash::DefaultHasher::new();
        write_shown(&w, "Out", None, (&face(11.0, None), others), false, &mut d);
        d.finish()
    };
    let none = std::hash::DefaultHasher::new().finish();
    assert_eq!(stamp(&shown(&w, "Out", None)), none, "no folder: kept");
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 90.0 };
    h.execute(&w, CreatePatternFolder::new(&w, &kind, Default::default(), &["In".to_owned()]).expect("folder"));
    let others = shown(&w, "Out", None);
    let mut before = std::hash::DefaultHasher::new();
    before.write(b"blocks-of-other-folders-9377");
    before.write(b"thin-stock-at-a-copy-9331");
    for (v, proof) in others.iter().flatten() {
        v.iter().for_each(|v| before.write_u64(v.to_bits()));
        before.write_u8(*proof as u8);
    }
    crate::rest::write_ahead(&w, "Out", None, &mut before);
    assert!(stamp(&others) != none && stamp(&others) != before.finish(), "stale");
}

/// #9350: a path on a stock that leans to the tool reads Stale one time. An
/// upright box or round keeps its stamp, and so does a path over the top.
#[test]
fn a_stock_that_leans_to_the_tool_reads_stale_once_more() {
    let moved = |w: &World, p: &OpParams| {
        let stamp = |before: bool| {
            SKIP_SHADOW_SALT.with(|c| c.set(before));
            let s = current_stamp(w, "EM8", &SrcRef::Stock, p, "Op", None).expect("digest");
            SKIP_SHADOW_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    };
    let with = |shape: StockShape, about_x: f64| {
        let w = world(19.0);
        let (s, c) = (about_x.to_radians() * 0.5).sin_cos();
        let at = Location { rot: [s, 0.0, 0.0, c], ..Location::default() };
        History::default().execute(&w, SetStock::new(&w, shape, at).expect("stock"));
        w
    };
    let (cube, round) = (StockShape::Box { dx: 80.0, dy: 60.0, dz: 60.0 }, StockShape::Cylinder { diameter: 60.0, height: 60.0 });
    let lean = |a_deg: f64| Some(Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] });
    let low = |tilt| face(-10.0, tilt);
    assert!(moved(&with(cube.clone(), 45.0), &low(None)), "a block on its edge: stale");
    assert!(moved(&with(cube.clone(), 10.0), &low(None)), "a block that leans: stale");
    assert!(moved(&with(round.clone(), 90.0), &low(None)), "a round that lies: stale");
    assert!(moved(&with(cube.clone(), 0.0), &low(lean(45.0))), "an upright block in a leaning plane: stale");
    assert!(!moved(&with(cube.clone(), 0.0), &low(None)), "an upright block: kept");
    assert!(!moved(&with(cube.clone(), 0.0), &low(lean(90.0))), "seen square from its side: kept");
    assert!(!moved(&with(round, 0.0), &low(None)), "an upright round: kept");
    assert!(!moved(&with(cube, 45.0), &face(60.0, None)), "over the top: kept");
}

/// #9402: a path along a tilted tool that is cut at a second place reads Stale one time more. An upright one does not.
#[test]
fn only_a_tilted_path_with_a_second_place_has_the_word_of_two_blocks_that_touch() {
    let w = world(19.0);
    let lean = |a_deg: f64| Some(Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] });
    for (tilt, copies, wrote) in [(lean(45.0), true, true), (lean(90.0), true, true), (lean(45.0), false, false), (lean(0.0), true, false), (None, true, false)] {
        let mut d = std::hash::DefaultHasher::new();
        write_shown(&w, "Op", None, (&face(0.0, tilt), &Ok(Vec::new())), copies, &mut d);
        assert_eq!(d.finish() != std::hash::DefaultHasher::new().finish(), wrote, "{tilt:?}, copies {copies}");
    }
}

/// A side plane reads the block's own height along the tool: 50 mm of
/// block over the plane at Y -25, whatever the world Z of the top.
#[test]
fn a_tilted_op_is_measured_along_its_tool() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] };
    assert!(salted(&world(19.0), &face(0.0, Some(lean))), "25 mm of block over the cut: stale");
    assert!(!salted(&world(26.0), &face(0.0, Some(lean))), "flutes longer than that: kept");
}
