//! A later setup declares a block with material that the carried stock does not have (#9139, #9199) under a pattern folder: a cut of the
//! earlier setup in that part was a cut in air, and each copy that stands there has the declared material uncut.
//! Provenance: our own synthetic jobs.

use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
use camcraft_app::rest;
use camcraft_app::setup_stock::StockSource;

use super::*;

const ROUND: StockShape = StockShape::Cylinder { diameter: 100.0, height: TOP };
const SQUARE: StockShape = StockShape::Box { dx: 100.0, dy: 100.0, dz: TOP };
const SMALL: StockShape = StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP };

fn declare(w: &World, h: &mut History, shape: &StockShape, x: f64) {
    let at = Location { pos: Point3::new(x, 0.0, 0.0), ..Location::default() };
    h.execute(w, SetStock::new(w, shape.clone(), at).expect("stock"));
}

fn row(v: [f64; 2]) -> PatternKind {
    PatternKind::Linear { dir: [v[0], v[1], 0.0], count: 2, spacing: v[0].hypot(v[1]) }
}

/// A room to Z16 in the middle `at`.
fn room(at: [f64; 2]) -> Op {
    let mut o = mill(OpType::Circular, TOP, 16.0, false);
    if let OpParams::Circular { center, .. } = &mut o.p {
        *center = Point2::new(at[0], at[1]);
    }
    o
}

/// How the first setup cuts the two rooms.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rooms {
    /// One operation in a folder.
    Folder,
    /// Two operations.
    Two,
}

/// The rooms in the first setup, and the second one, active, that takes its stock.
fn carried(stock: &StockShape, rooms: Rooms, v: [f64; 2]) -> (World, History) {
    let (w, mut h) = world(BLOCK, part());
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    declare(&w, &mut h, stock, 0.0);
    add(&w, &mut h, AHEAD, &room([0.0, 0.0])).expect("the first room");
    match rooms {
        Rooms::Folder => folder(&w, &mut h, &row(v), &[AHEAD]),
        Rooms::Two => {
            add(&w, &mut h, "A2", &room(v)).expect("the second room");
        }
    }
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    (w, h)
}

/// The Slot in the floor of the room, at both places.
fn slots(w: &World, h: &mut History, v: [f64; 2]) -> Result<Toolpath, String> {
    let mut o = mill(OpType::Slot, 16.0, 12.0, false);
    if let OpParams::Slot { retract_z, .. } = &mut o.p {
        *retract_z = Some(Height::fixed(TOP + 2.0));
    }
    add(w, h, OP, &o).expect("alone");
    folder(w, h, &row(v), &[OP]);
    generate(w, h, OP)
}

/// The tops of the two grids of the program ahead in the middle of the room.
fn tops(w: &World) -> [f64; 2] {
    let left = rest::prior_plan(w, OP, Some("Setup2"), 2.0).expect("readable").expect("a plan").simulate().expect("left");
    let mask = rest::stage_prior(w, OP, Some("Setup2"), 2.0).expect("staged").simulate().expect("cut").grid.expect("a mask");
    [&left, &mask].map(|g| g.top_at(g.col(Point2::new(0.0, 0.0)).expect("on the grid")))
}

fn jobs() -> [(&'static str, StockShape, StockShape, f64, [f64; 2]); 2] {
    [
        ("a round in a square", ROUND, SQUARE, 0.0, [40.0, 40.0]),
        ("a block in a longer one", SMALL, StockShape::Box { dx: 100.0, dy: 40.0, dz: TOP }, 30.0, [30.0, 0.0]),
    ]
}

/// Copy 2 stands where the first setup had no stock, and the first one in the room that it cut.
#[test]
fn a_copy_in_declared_material_never_goes_into_solid() {
    for (what, stock, declared, x, v) in jobs() {
        for rooms in [Rooms::Folder, Rooms::Two] {
            let (w, mut h) = carried(&stock, rooms, v);
            slots(&w, &mut h, v).unwrap_or_else(|e| panic!("{what}, {rooms:?}: nothing is declared: {e}"));
            assert_eq!(tops(&w), [16.0; 2], "{what}, {rooms:?}: nothing is declared");
            declare(&w, &mut h, &declared, x);
            assert_eq!(status(&w, OP), OpStatus::Stale, "{what}, {rooms:?}: the block is declared");
            let got = generate(&w, &mut h, OP);
            assert_eq!(tops(&w), [TOP; 2], "{what}, {rooms:?}: copy 2 is not cut");
            assert!(got.is_err() || post(&w).is_err(), "{what}, {rooms:?}: posted");
        }
    }
}

/// The same with a declared block over the carried one: only the second setup cuts it.
#[test]
fn a_taller_block_stands_at_each_copy() {
    for (what, stock, _, x, v) in jobs() {
        let (w, mut h) = carried(&stock, Rooms::Two, v);
        slots(&w, &mut h, v).unwrap_or_else(|e| panic!("{what}: {e}"));
        // Beside the first place, and over the second one only.
        declare(&w, &mut h, &StockShape::Box { dx: 20.0, dy: 20.0, dz: TOP + 5.0 }, x + v[0]);
        let far = if v[1] == 0.0 { TOP + 5.0 } else { TOP };
        let _ = generate(&w, &mut h, OP);
        assert!(tops(&w).iter().all(|z| *z >= far.min(TOP)), "{what}: {:?}", tops(&w));
        assert!(status(&w, OP) != OpStatus::Ok || post(&w).is_err(), "{what}: posted");
    }
}

/// The second setup cuts the rooms itself or starts at the top, or declares what it takes: nothing more is refused.
#[test]
fn a_good_job_over_a_declared_block_posts() {
    for (what, stock, declared, x, v) in jobs() {
        let (w, mut h) = carried(&stock, Rooms::Folder, v);
        declare(&w, &mut h, &declared, x);
        add(&w, &mut h, "Own", &room([0.0, 0.0])).expect("the own room");
        folder(&w, &mut h, &row(v), &["Own"]);
        slots(&w, &mut h, v).unwrap_or_else(|e| panic!("{what}: the own rooms: {e}"));
        assert_eq!(tops(&w), [16.0; 2], "{what}: the own rooms");

        let (w, mut h) = carried(&stock, Rooms::Folder, v);
        declare(&w, &mut h, &declared, x);
        add(&w, &mut h, OP, &mill(OpType::Circular, TOP, 12.0, false)).expect("alone");
        folder(&w, &mut h, &row(v), &[OP]);
        generate(&w, &mut h, OP).unwrap_or_else(|e| panic!("{what}: from the declared top: {e}"));
        generate(&w, &mut h, AHEAD).unwrap_or_else(|e| panic!("{what}: the rooms: {e}"));
        post(&w).unwrap_or_else(|e| panic!("{what}: from the declared top: {e}"));

        let (w, mut h) = carried(&stock, Rooms::Folder, v);
        declare(&w, &mut h, &stock, 0.0);
        slots(&w, &mut h, v).unwrap_or_else(|e| panic!("{what}: the same stock: {e}"));
        assert_eq!(tops(&w), [16.0; 2], "{what}: the same stock");
    }
}

/// A holder in the declared corner of a round is named, with the corner at both copies.
#[test]
fn a_holder_in_a_gap_at_both_copies_is_refused() {
    for (dy, declared) in [(60.0, false), (100.0, true)] {
        let (w, mut h) = world(BLOCK, part());
        h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
        declare(&w, &mut h, &StockShape::Cylinder { diameter: 100.0, height: 30.0 }, 0.0);
        h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        declare(&w, &mut h, &StockShape::Box { dx: 100.0, dy, dz: 30.0 }, 0.0);
        let mut o = Op { tool: cat("EM-0600-4FL"), ..mill(OpType::Circular, 11.0, 8.0, false) };
        if let OpParams::Circular { center, radius, retract_z, .. } = &mut o.p {
            (*center, *radius, *retract_z) = (Point2::new(44.0, 58.0), 6.0, Some(Height::fixed(32.0)));
        }
        o.src = SrcRef::Stock;
        o.tool = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..o.tool };
        add(&w, &mut h, OP, &o).expect("alone");
        folder(&w, &mut h, &row([-88.0, 0.0]), &[OP]);
        generate(&w, &mut h, OP).expect("a path");
        let warnings = model::toolpath_of(&w, &model::find_by_name(&w, OP).expect("op")).expect("a path").warnings.clone();
        let holder = warnings.iter().any(|w| matches!(w, camcraft_app::verify::Warning::ShankHit { .. }));
        assert_eq!(holder, declared, "{dy} mm wide: {warnings:?}");
        assert!(!declared || post(&w).is_err(), "posted");
    }
}

/// Setup2 has a lower block of its own in the same hold (a clip). The room of Setup1 is in a folder with its first copy off, so
/// at the first place the block stands whole, also for a reader that is in a folder.
#[test]
fn a_cut_behind_a_clip_with_its_first_copy_off_leaves_the_block() {
    for (off, reads) in [(false, 16.0), (true, 18.0)] {
        for in_folder in [false, true] {
            let (w, mut h) = carried(&SQUARE, Rooms::Folder, [30.0, 0.0]);
            if off {
                change(&w, AHEAD, |d| d.disabled_instances = vec![1]);
            }
            h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::Own).expect("a clip"));
            declare(&w, &mut h, &StockShape::Box { dx: 100.0, dy: 100.0, dz: 18.0 }, 0.0);
            h.execute(&w, AddTool::new(&w, "T", cat("EM-0400-2FL")).expect("tool"));
            let o = mill(OpType::Circular, 18.0, 12.0, false);
            h.execute(&w, CreateOperation::new(&w, OP, "T", SrcRef::Stock, o.p).expect("op"));
            if in_folder {
                folder(&w, &mut h, &row([30.0, 0.0]), &[OP]);
            }
            let grid = rest::standing_stock(&w, OP, Some("Setup2"), f64::INFINITY, camcraft_app::stock_sim::TiltRead::Exact).expect("readable");
            // None: the own block of Setup2 stands.
            let top = grid.map_or(18.0, |g| g.top_at(g.col(Point2::new(0.0, 0.0)).expect("on the grid")));
            assert_eq!(top, reads, "copy 1 off {off}, the reader in a folder {in_folder}");
        }
    }
}
