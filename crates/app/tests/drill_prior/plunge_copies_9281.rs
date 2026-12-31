//! #9281: a rapid at a copy of a pattern folder. The path is judged one time, so a rapid straight down, and the cutter on a
//! lateral one, are clear only when they are clear of the stock at each enabled copy.
//! Provenance: our own synthetic fixtures.

use camcraft_app::commands::{CreatePatternFolder, ImportModel, SetPatternInstanceEnabled, SetStock};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::{Location, PatternKind, PatternOrder};

use super::*;

/// The block of 100 x 40 x 30, in Setup1 or carried into Setup2.
fn block_in(setup: &str) -> Doc {
    let mut d = Doc::new(30.0, None);
    d.activate(setup);
    let w = &d.world;
    let short = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let long = Tool { flute_len: 60.0, ..short.clone() };
    let tap = Tool { flute_len: 60.0, ..catalog_tool("TAP-M6") };
    for (name, tool) in [("Drill", short), ("LongDrill", long), ("Tap", tap)] {
        d.history.execute(w, AddTool::new(w, name, tool).expect("tool"));
    }
    d
}

/// Two holes at X `x` left and right, at Y `y`. The R plane is at Z12.
fn holes(x: f64, y: f64, hop: f64) -> OpParams {
    let mut p = drill(y, hop, 3.0);
    if let OpParams::Drill { holes, .. } = &mut p {
        holes.iter_mut().zip([-x, x]).for_each(|(h, x)| h.xy.x = x);
    }
    p
}

/// A slot along X from Z30 to Z10, `width` wide about Y `y`.
fn slot(y: f64, width: f64) -> OpParams {
    let mut p = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, .. } = &mut p {
        (*a, *b, *w) = (Point2::new(-45.0, y), Point2::new(45.0, y), width);
    }
    p
}

fn part() -> SrcRef {
    SrcRef::Entity("part".into())
}

const BACK: [f64; 3] = [0.0, -1.0, 0.0];

fn put_in_folder(d: &mut Doc, members: &[&str], (dir, count, spacing): ([f64; 3], u32, f64), order: PatternOrder, off: &[u32]) {
    let w = &d.world;
    let names: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
    d.history.execute(w, CreatePatternFolder::new(w, &PatternKind::Linear { dir, count, spacing }, order, &names).expect("folder"));
    let key = folder_of_member(w, members[0]).expect("a folder").0;
    for n in off {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, *n, false).expect("copy"));
    }
    members.iter().for_each(|m| d.generate(m));
}

/// What holds the post: the rapids of `op` that are named for the cutter, and for the shank or the holder.
fn named(d: &Doc, op: &str) -> (usize, usize) {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, op).expect("op")).expect("path");
    let cutter = tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count();
    let stack = tp.warnings.iter().filter(|w| matches!(w, Warning::ShankHit { .. })).count();
    let posted = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
    assert_eq!(cutter + stack > 0, posted.is_err(), "{:?} {posted:?}", tp.warnings);
    let said = tp.path.notes.iter().any(|n| n.starts_with("copy ") && n.contains(" of the pattern folder: a rapid "));
    assert!(cutter == 0 || said, "a cutter is named with its copy: {:?} {:?}", tp.warnings, tp.path.notes);
    assert!(!said || cutter + stack > 0, "{:?}", tp.path.notes);
    (cutter, stack)
}

fn one(setup: &str, tool: &str, op: OpParams, by: ([f64; 3], u32, f64), off: &[u32]) -> (usize, usize) {
    let mut d = block_in(setup);
    d.add("Op", tool, part(), op);
    put_in_folder(&mut d, &["Op"], by, PatternOrder::ByTool, off);
    named(&d, "Op")
}

/// The job of the issue: the holes of copy 1 are in front of the block, and those of copy 2 in the middle of it.
#[test]
fn a_drill_that_goes_down_into_the_block_at_a_copy_is_held() {
    for setup in ["Setup1", "Setup2"] {
        let at = |x: f64, y: f64, off: &[u32]| one(setup, "Drill", holes(x, y, 31.0), (BACK, 2, 30.0), off);
        assert_eq!(at(30.0, 31.0, &[]), (2, 0), "{setup}: both copies on");
        let mut d = block_in(setup);
        d.add("Op", "Drill", part(), holes(30.0, 31.0, 31.0));
        put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
        let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
        assert!(tp.path.notes.iter().any(|n| n.starts_with("copy 2 of the pattern folder: ")), "{setup}: {:?}", tp.path.notes);
        assert_eq!(at(30.0, 31.0, &[1]), (2, 0), "{setup}: only copy 2 on");
        assert_eq!(at(30.0, 31.0, &[2]), (0, 0), "{setup}: only copy 1 on");
        assert_eq!(at(30.0, 54.0, &[]), (0, 2), "{setup}: only the holder is over the block, 6 mm");
        assert_eq!(at(30.0, 61.0, &[]), (0, 0), "{setup}: copy 2 is 1 mm in front of the block");
    }
}

/// A copy more never clears a job. Copy 4 of the first row has a block of its own from Y-80 to Y-40, and copy 1 goes down in it at
/// Y-71. Copy 3 at Y-40 could share that block, or not.
#[test]
fn a_copy_more_never_ends_a_hold() {
    let all: [&[u32]; 8] = [&[2, 3, 4], &[3, 4], &[2, 4], &[2, 3], &[4], &[3], &[2], &[]];
    let on = |off: &[u32]| (2..=4).filter(|n| !off.contains(n)).collect::<Vec<u32>>();
    for (dir, y) in [(BACK, -71.0), ([0.0, 1.0, 0.0], 71.0), (BACK, 31.0), (BACK, -50.0)] {
        let held: Vec<bool> = all.iter().map(|off| one("Setup1", "Drill", holes(30.0, y, 31.0), (dir, 4, 20.001), off) != (0, 0)).collect();
        for (i, a) in all.iter().enumerate() {
            for (j, b) in all.iter().enumerate().filter(|(_, b)| on(a).iter().all(|n| on(b).contains(n))) {
                assert!(!held[i] || held[j], "Y{y}: held with copies 1 and {:?}, and not with 1 and {:?}", on(a), on(b));
            }
        }
        if y.abs() == 71.0 {
            assert!(!held[0] && held[3] && held[6], "Y{y}: copy 4 has a block there, also when copy 3 is on: {held:?}");
        }
    }
}

/// The holes of copy 2 are beside the two ends of the block, and the way from one to the other goes through it at Z12.
#[test]
fn a_cutter_that_hops_through_the_block_at_a_copy_is_held() {
    let at = |y: f64, hop: f64| one("Setup1", "LongDrill", holes(62.0, y, hop), (BACK, 2, 30.0), &[]);
    assert_eq!(at(31.0, 12.0), (1, 0), "the hop goes through the block");
    assert_eq!(at(31.0, 31.0), (0, 0), "the hop goes over it");
    assert_eq!(at(54.0, 12.0), (0, 0), "the hop goes along the front, 1 mm clear");
}

/// The same with the cutter alone in the block: at Z19 the holder starts at Z31. The rapids down are beside the ends, in air.
#[test]
fn a_cutter_that_hops_under_a_clear_holder_at_a_copy_is_held() {
    let at = |hop: f64, off: &[u32]| {
        let mut d = block_in("Setup1");
        let w = &d.world;
        let slim = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
        d.history.execute(w, AddTool::new(w, "Slim", slim).expect("tool"));
        d.add("Op", "Slim", part(), holes(61.0, 29.5, hop));
        put_in_folder(&mut d, &["Op"], (BACK, 2, 41.0), PatternOrder::ByTool, off);
        named(&d, "Op")
    };
    assert_eq!(at(19.0, &[]).0, 1, "11 mm under the top");
    assert_eq!(at(31.0, &[]).0, 0, "over the block");
    assert_eq!(at(19.0, &[2]), (0, 0), "only copy 1 on");
}

/// A mill and a tap: the law reads the path and not the kind.
#[test]
fn a_mill_and_a_tap_are_read_as_a_drill() {
    for off in [&[][..], &[1]] {
        let (cutter, _) = one("Setup1", "Short", disc_at(0.0, 40.0), (BACK, 2, 40.0), off);
        assert!(cutter > 0, "the mill goes down in the block at copy 2, off {off:?}");
        let mut tap = holes(30.0, 31.0, 31.0);
        if let OpParams::Drill { cycle, .. } = &mut tap {
            *cycle = CycleChoice::Tap;
        }
        assert_eq!(one("Setup1", "Tap", tap, (BACK, 2, 30.0), off), (2, 0), "the tap, off {off:?}");
    }
    assert_eq!(one("Setup1", "Short", disc_at(0.0, 40.0), ([1.0, 0.0, 0.0], 2, 30.0), &[]), (0, 0), "both copies in front of the block");
}

/// Copy 2 stands where a slot took the block down: in a folder with the drill, by itself at that place, and as a copy of its own
/// folder. A slot that is narrower than the holder leaves stock for it, and one at the place of copy 1 cuts nothing at copy 2.
#[test]
fn a_copy_where_the_stock_is_cut_down_ahead_posts() {
    for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
        for (width, held) in [(26.0, false), (15.0, true)] {
            let mut d = block_in("Setup1");
            d.add("Slot", "Mill", SrcRef::Stock, slot(31.0, width));
            d.add("Op", "Drill", part(), holes(30.0, 31.0, 31.0));
            put_in_folder(&mut d, &["Slot", "Op"], (BACK, 2, 30.0), order, &[]);
            assert_eq!(named(&d, "Op").1 > 0, held, "in one folder, {order:?}, {width} wide");
        }
    }
    for (y, width, folder, held) in [(1.0, 26.0, false, false), (1.0, 15.0, false, true), (31.0, 26.0, false, true), (61.0, 26.0, true, false)] {
        let mut d = block_in("Setup1");
        d.add("Slot", "Mill", SrcRef::Stock, slot(y, width));
        if folder {
            put_in_folder(&mut d, &["Slot"], (BACK, 2, 60.0), PatternOrder::ByTool, &[]);
        }
        d.add("Op", "Drill", part(), holes(30.0, 31.0, 31.0));
        put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
        assert_eq!(named(&d, "Op") != (0, 0), held, "the slot at Y{y}, {width} wide, folder {folder}");
    }
}

/// The block from a file with two facets that are turned.
fn turned() -> Doc {
    block_from(|facets| facets.iter_mut().take(2).for_each(|t| std::mem::swap(&mut t.b, &mut t.c)))
}

/// The block from a file with the facets that `spoil` leaves.
fn block_from(spoil: impl Fn(&mut Vec<Triangle>)) -> Doc {
    let mut d = block_in("Setup1");
    let mut facets = camcraft_app::geometry::cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 30.0)).facets.to_vec();
    spoil(&mut facets);
    let w = &d.world;
    d.history.execute(w, ImportModel::from_mesh("blank", Mesh::from_facets(facets)));
    d.history.execute(w, SetStock::new(w, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    d
}

/// A block with two facets that are turned, or with no top: it is no closed shell, so the box round it is read at a copy.
#[test]
fn a_stock_mesh_with_turned_facets_is_read_as_its_box() {
    let at = |y: f64| {
        let mut d = turned();
        d.add("Op", "Drill", part(), holes(30.0, y, 31.0));
        put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
        named(&d, "Op")
    };
    assert_eq!(at(61.0), (0, 0), "copy 2 is 1 mm in front of the block");
    assert_eq!(at(31.0), (2, 0), "copy 2 goes into it");
    // Without its top the mesh reads as air, or as its bottom. The box round it has the top.
    let mut d = block_from(|facets| facets.retain(|t| [t.a, t.b, t.c].iter().any(|p| p.z < 30.0)));
    d.add("Op", "Drill", part(), holes(30.0, 31.0, 31.0));
    put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
    assert_eq!(named(&d, "Op").0, 2, "a block with no top");
}

/// What the law of the holder held before this reading stays held: it runs first, and this one only adds. A mesh that is no closed
/// shell, a slot that is not the same at each copy, and more than 256 copies.
#[test]
fn a_hold_of_the_holder_law_stays() {
    let mut d = turned();
    d.add("Op", "Drill", part(), holes(30.0, 60.5, 12.0));
    put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
    assert!(named(&d, "Op").1 > 0, "0.5 mm beside a mesh with turned facets");

    let mut d = block_in("Setup1");
    d.add("Slot", "Mill", SrcRef::Stock, slot(1.0, 26.0));
    d.add("Op", "Drill", part(), holes(30.0, 31.0, 12.0));
    put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
    assert!(named(&d, "Op").1 > 0, "the slot is at copy 2 only");

    let mut d = block_in("Setup1");
    // One level and not five: the cost is the moves at 257 copies (#9506).
    let mut one_level = slot(0.0, 26.0);
    if let OpParams::Slot { stepdown, .. } = &mut one_level {
        *stepdown = 20.0;
    }
    d.add("Slot", "Mill", SrcRef::Stock, one_level);
    d.add("Op", "Drill", part(), holes(20.0, 0.0, 12.0));
    put_in_folder(&mut d, &["Slot", "Op"], ([0.0, 1.0, 0.0], 257, 0.01), PatternOrder::ByTool, &[]);
    assert!(named(&d, "Op").1 > 0, "257 copies");
}

/// A round of 100 mm that comes from Setup1, turned by half a facet: the mesh ends 0.24 mm inside of the bar on the hop. The holder is
/// 0.1 mm in the true bar at copy 2.
#[test]
fn a_holder_between_the_mesh_and_the_true_side_of_a_carried_round_is_held() {
    let at = |y: f64| {
        let mut d = block_in("Setup1");
        d.declare(StockShape::Cylinder { diameter: 100.0, height: 30.0 });
        d.activate("Setup2");
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 5.625]).expect("turned"));
        d.add("Op", "Drill", part(), holes(61.0, y, 12.0));
        put_in_folder(&mut d, &["Op"], ([0.0, 1.0, 0.0], 2, 100.0), PatternOrder::ByTool, &[1]);
        named(&d, "Op")
    };
    assert!(at(-159.9).1 > 0, "0.1 mm in the bar");
    assert_eq!(at(-161.0), (0, 0), "1 mm beside it");
}

/// The mesh of a round bar is up to 0.24 mm inside of the bar. That error is of the raw stock: a cutter goes down again at rapid in
/// the slot that it cut itself.
#[test]
fn a_cutter_goes_back_into_its_own_slot_in_a_round_bar_at_a_copy() {
    let mut d = block_in("Setup1");
    let w = &d.world;
    d.history.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: 100.0, height: 30.0 }, Location::default()).expect("bar"));
    d.add("Op", "Mill", SrcRef::Stock, slot(70.0, 26.0));
    put_in_folder(&mut d, &["Op"], (BACK, 2, 70.0), PatternOrder::ByTool, &[]);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
    let down = |m: &&camcraft_app::cl::Move| m.kind == MoveKind::Rapid && m.to.z < m.from.z && m.to.z < 30.0;
    assert!(tp.path.moves.iter().filter(down).count() > 0, "a pass starts at rapid under the top");
    assert_eq!(named(&d, "Op"), (0, 0));
}

/// The same mesh error on the other side: a 1 mm drill beside the middle of a flat of the mesh. At 0.1 mm from the flat it is 0.14 mm
/// in the true bar.
#[test]
fn a_drill_between_the_mesh_and_the_true_side_of_a_round_bar_is_held() {
    let at = |from_the_axis: f64| {
        let mut d = block_in("Setup1");
        let w = &d.world;
        d.history.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: 100.0, height: 30.0 }, Location::default()).expect("bar"));
        let thin = Tool { diameter: 1.0, flute_len: 60.0, ..catalog_tool("DR-0600") };
        d.history.execute(w, AddTool::new(w, "Thin", thin).expect("tool"));
        let (x, y) = (from_the_axis * 5.625_f64.to_radians().sin(), from_the_axis * 5.625_f64.to_radians().cos());
        d.add("Op", "Thin", part(), holes(x, y + 100.0, 31.0));
        put_in_folder(&mut d, &["Op"], (BACK, 2, 100.0), PatternOrder::ByTool, &[]);
        named(&d, "Op")
    };
    assert_eq!(at(50.36), (2, 0), "in the true bar");
    assert_eq!(at(51.0), (0, 0), "0.5 mm beside it");
}

/// The copies, and the places of the cuts ahead, are in the stamp: a path from before is out of date and the post holds it.
#[test]
fn a_folder_that_is_made_after_generate_makes_the_path_stale() {
    let mut d = block_in("Setup1");
    d.add("Slot", "Mill", SrcRef::Stock, slot(61.0, 26.0));
    d.add("Op", "Drill", part(), holes(30.0, 31.0, 31.0));
    assert!(d.fresh("Op"));
    let row = |spacing: f64| PatternKind::Linear { dir: BACK, count: 2, spacing };
    let w = &d.world;
    d.history.execute(w, CreatePatternFolder::new(w, &row(30.0), PatternOrder::ByTool, &["Op".to_owned()]).expect("folder"));
    assert!(!d.fresh("Op"), "the copies are not judged yet");
    assert!(posting::post_setup_unwritten(&d.world).is_err(), "the old path is held");
    d.generate("Op");
    assert!(d.fresh("Op") && named(&d, "Op") == (2, 0), "judged at copy 2, where nothing is cut ahead");
    let w = &d.world;
    d.history.execute(w, CreatePatternFolder::new(w, &row(60.0), PatternOrder::ByTool, &["Slot".to_owned()]).expect("folder"));
    d.generate("Slot");
    assert!(!d.fresh("Op"), "the slot has a copy at copy 2 now");
    d.generate("Op");
    assert_eq!(named(&d, "Op"), (0, 0), "copy 2 is cut down");
    let key = folder_of_member(&d.world, "Slot").expect("a folder").0;
    let w = &d.world;
    d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, 2, false).expect("copy"));
    assert!(!d.fresh("Op"), "and now it has none");
}

/// The cutter counts for each tool: a boring bar, whose shank and holder no law reads, and a drill that is thinner than the tolerance.
#[test]
fn a_boring_bar_and_a_very_thin_drill_are_read_too() {
    let mut d = block_in("Setup1");
    let w = &d.world;
    let bar = Tool { kind: camcraft_app::tools::ToolKind::Bore, diameter: 8.0, nose_radius: 0.4, ..catalog_tool("BR-1000") };
    let thin = Tool { diameter: 0.02, shank_d: 0.02, flute_len: 60.0, ..catalog_tool("DR-0600") };
    for (name, tool) in [("Bar", bar), ("Hair", thin)] {
        d.history.execute(w, AddTool::new(w, name, tool).expect("tool"));
    }
    let mut bore = holes(30.0, 31.0, 31.0);
    if let OpParams::Drill { cycle, bottom_z, holes, .. } = &mut bore {
        (*cycle, *bottom_z) = (CycleChoice::Bore, Some(Height::fixed(8.0)));
        holes.iter_mut().for_each(|h| h.radius = 4.0);
    }
    d.add("Op", "Bar", part(), bore);
    put_in_folder(&mut d, &["Op"], (BACK, 2, 30.0), PatternOrder::ByTool, &[]);
    assert_eq!(named(&d, "Op"), (2, 0), "the bar");
    d.add("Hole", "Hair", part(), holes(0.0, 60.0, 31.0));
    put_in_folder(&mut d, &["Hole"], (BACK, 2, 60.0), PatternOrder::ByTool, &[]);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Hole").expect("op")).expect("path");
    assert!(tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "the thin drill: {:?}", tp.warnings);
}

/// An operation with an index of A0 B0 is upright, and the post writes it at each copy.
#[test]
fn a_mill_with_an_index_of_zero_degrees_is_read_too() {
    let at = |tilt: Option<Tilt>| {
        let mut p = disc_at(0.0, 40.0);
        if let OpParams::Circular { tilt: t, .. } = &mut p {
            *t = tilt;
        }
        one("Setup1", "Short", p, (BACK, 2, 40.0), &[]).0
    };
    assert!(at(None) > 0 && at(Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] })) > 0);
}

#[path = "only_the_cutter_9281.rs"]
mod only_the_cutter;
// #9331: stock that is thinner than a column.
#[path = "thin_9331.rs"]
mod thin;
