//! #9210: the copies of a pattern folder against the stock that stands beside a
//! setup's own block. The check read each operation one time, at copy 1. A copy
//! went by rapid to Z17 in stock that stands to Z58, and the program posted.
//! Gate map: covers app::operation::standing_path and app::posting::pattern.
//! Provenance: our own blocks, our own numbers (the rows of the issue).

use super::own_block_path::{OWN, TOOL, post};
use super::own_block_way::{beside, first, hold, job};
use super::{CreateOperation, Height, History, OpParams, SrcRef, catalog_tool};
use camcraft_app::commands::{AddTool, CreatePatternFolder, RegenerateProgram, SetPatternInstanceEnabled};
use camcraft_app::geo2d::Point2;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::World;

const ORDERS: [PatternOrder; 2] = [PatternOrder::ByTool, PatternOrder::ByPart];

/// A slot of one tool width along Y at `x`, from `top` to Z13.
fn slot(x: f64, clearance: f64, top: f64) -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR, a: Point2::new(x, -5.0), b: Point2::new(x, 5.0), width: 4.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(clearance), retract_z: None, top_z: Height::fixed(top), bottom_z: Height::fixed(13.0),
        stepdown: 2.0, stepover: 1.6, feed: 800.0, plunge_feed: 200.0, climb: true, entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0, blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 0.0,
        picks: Default::default(),
    }
}

/// The slot of the issue. Its clearance is under Z58, so the post holds it for
/// its first traverse also where no stock is in its own way (#9164).
fn low(x: f64) -> OpParams {
    slot(x, 18.0, 15.0)
}

/// The same slot with a clearance over all the stock: only what the tool meets
/// on its way down, or in the cut, can hold it.
pub(super) fn high(x: f64) -> OpParams {
    slot(x, 65.0, 15.0)
}

/// Setup1 leaves 60 x 60 to Z58. Setup2 has its own block of 40 x 40 x 15 and
/// `ops`, all of them in one folder with one copy `by` further along X.
fn copied(ops: Vec<(&'static str, OpParams)>, by: f64, order: PatternOrder, off: Option<u32>) -> World {
    let members: Vec<String> = ops.iter().map(|(n, _)| (*n).to_owned()).collect();
    let world = job(vec![first(), hold(OWN, ops)]);
    let mut h = History::default();
    let kind = PatternKind::Linear { dir: [by.signum(), 0.0, 0.0], count: 2, spacing: by.abs() };
    h.execute(&world, CreatePatternFolder::new(&world, &kind, order, &members).expect("folder"));
    if let Some(n) = off {
        h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", n, false).expect("copy off"));
    }
    h.execute(&world, RegenerateProgram::new(&world));
    world
}

#[track_caller]
fn posts(world: &World) {
    assert!(beside(world).is_empty(), "{:?}", beside(world));
    post(world).expect("no stock in the way");
}

/// Rows SL0 and SL1: the operation itself, in the block and beside it.
#[test]
fn an_operation_with_no_copy_is_judged_at_its_own_place() {
    let alone = |params| job(vec![first(), hold(OWN, vec![("Long", params)])]);
    posts(&alone(high(17.0)));
    let held = beside(&alone(high(25.0)));
    assert!(held.len() == 1 && held[0].starts_with("operation Long: move ") && held[0].contains("Z58"), "{held:?}");
    assert!(beside(&alone(low(17.0))).is_empty(), "{:?}", beside(&alone(low(17.0))));
    let held = beside(&alone(low(25.0)));
    assert!(held.len() == 1 && held[0].starts_with("operation Long: move 0 rapids at Z18") && held[0].contains("Z58"), "{held:?}");
}

/// Rows PAT1 and PAT2.
#[test]
fn a_copy_beside_the_block_is_held_by_its_number() {
    for order in ORDERS {
        let held = beside(&copied(vec![("Long", low(17.0))], 8.0, order, None));
        assert!(held.len() == 1 && held[0].starts_with("operation Long copy 2 (Pattern1): ") && held[0].contains("Z58"), "{order:?}: {held:?}");
        // No other check has a reason to hold this one.
        let world = copied(vec![("Long", high(17.0))], 8.0, order, None);
        assert!(beside(&world).len() == 1, "{order:?}: {:?}", beside(&world));
        let why = post(&world).expect_err("43 mm of stock stand in the way");
        assert!(why.contains("Long copy 2 (Pattern1)") && why.contains("Z58"), "{order:?}: {why}");
    }
}

#[test]
fn a_copy_in_the_block_posts() {
    for order in ORDERS {
        // The two slots are in the block, one on each side of the casting. At X-9 the copy would cut into it (#9434).
        posts(&copied(vec![("Long", high(17.0))], -34.0, order, None));
    }
}

/// The first slot states the top of the standing stock and takes it down, at
/// copy 2 beside the block too. The second one runs in that cut.
#[test]
fn a_later_operation_in_the_cut_of_a_copy_is_not_held() {
    let ops = || vec![("Long", slot(17.0, 60.0, 58.0)), ("Long2", low(17.0))];
    // The cut of the copy at X21 begins in the block, so the link to it is free.
    for (order, by) in [(PatternOrder::ByTool, 4.0), (PatternOrder::ByPart, 4.0), (PatternOrder::ByPart, 8.0)] {
        let held = beside(&copied(ops(), by, order, None));
        assert!(held.is_empty(), "{order:?} {by}: {held:?}");
        // Without the cut of the first slot, the copy of the second one is held.
        let held = beside(&copied(ops().split_off(1), by, order, None));
        assert!(held.len() == 1 && held[0].contains("Long2 copy 2"), "{order:?} {by}: {held:?}");
    }
    // At X25 a wall of 3 mm stands between the block and that cut, and the link
    // goes through it.
    let held = beside(&copied(ops(), 8.0, PatternOrder::ByTool, None));
    assert!(held.len() == 1 && held[0].contains("Long2 copy 2 (Pattern1): the link to it rapids at Z18"), "{held:?}");
}

/// A copy that is off is not posted: it meets nothing, and it cuts nothing.
#[test]
fn a_copy_that_is_off_is_not_judged_and_takes_nothing_away() {
    for order in ORDERS {
        posts(&copied(vec![("Long", high(25.0))], -8.0, order, Some(1)));
        posts(&copied(vec![("Long", high(17.0))], 8.0, order, Some(2)));
        let held = beside(&copied(vec![("Long", high(17.0))], 8.0, order, Some(1)));
        assert!(held.len() == 1 && held[0].contains("Long copy 2"), "{order:?}: {held:?}");
    }
    // Copy 1 of the first slot would clear X25 for the slot after the folder.
    let cleared = |off| {
        let world = job(vec![first(), hold(OWN, vec![("Long", slot(25.0, 60.0, 58.0)), ("Long2", low(25.0))])]);
        let mut h = History::default();
        let kind = PatternKind::Linear { dir: [-1.0, 0.0, 0.0], count: 2, spacing: 8.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Long".to_owned()]).expect("folder"));
        h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", off, false).expect("copy off"));
        h.execute(&world, RegenerateProgram::new(&world));
        beside(&world)
    };
    assert!(cleared(2).is_empty(), "{:?}", cleared(2));
    let held = cleared(1);
    assert!(held.len() == 1 && held[0].starts_with("operation Long2: "), "{held:?}");
}

/// Each copy is outside all stock. By tool, one section cuts the two, and the
/// rapid between them goes across the stock at the clearance.
#[test]
fn the_rapid_from_one_copy_to_the_next_is_judged() {
    let held = |order| beside(&copied(vec![("Long", low(-34.0))], 68.0, order, None));
    let by_tool = held(PatternOrder::ByTool);
    assert!(by_tool.len() == 1 && by_tool[0].contains("Long copy 2 (Pattern1): the link to it rapids at Z18 into stock"), "{by_tool:?}");
    // By part, the two are two sections. The way between them is not read here:
    // the law of the first traverse holds the post (#9164).
    assert!(held(PatternOrder::ByPart).is_empty(), "{:?}", held(PatternOrder::ByPart));
    let why = post(&copied(vec![("Long", low(-34.0))], 68.0, PatternOrder::ByPart, None)).expect_err("a traverse at Z18 under Z58");
    assert!(why.contains("58"), "{why}");
    for order in ORDERS {
        posts(&copied(vec![("Long", high(-34.0))], 68.0, order, None));
    }
}

/// The cutter stays 3 mm in the block, and only one band over it is wide enough
/// to come to the stock at X20. The check must get the shank and the holder.
#[test]
fn the_shank_and_the_holder_each_meet_the_stock_beside_the_block() {
    let held = |shank_d: f64, shank_len: f64, holder_d: f64| {
        let world = job(vec![first(), hold(OWN, Vec::new())]);
        let mut h = History::default();
        let tool = Tool { flute_len: 10.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool(TOOL) };
        h.execute(&world, AddTool::new(&world, "BANDS", tool).expect("tool"));
        h.execute(&world, CreateOperation::new(&world, "Slot1", "BANDS", SrcRef::Stock, slot(15.0, 65.0, 15.0)).expect("slot"));
        h.execute(&world, RegenerateProgram::new(&world));
        beside(&world)
    };
    let (shank, holder) = (held(14.0, 60.0, 14.0), held(4.0, 20.0, 30.0));
    for held in [&shank, &holder] {
        assert!(held.len() == 1 && held[0].contains("the shank or holder meets") && held[0].contains("Z58"), "{held:?}");
    }
    // The same holder over a longer shank stays above Z58.
    assert!(held(4.0, 40.0, 30.0).is_empty(), "{:?}", held(4.0, 40.0, 30.0));
}
