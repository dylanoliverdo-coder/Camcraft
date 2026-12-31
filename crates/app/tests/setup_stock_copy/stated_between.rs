//! #9217: a setup states a block that is larger than the stock that is there,
//! in the same hold. The simulation only clips, so the block is in no later
//! setup, and a later setup with a small stock of its own posted a rapid beside
//! it. The post is held by name.
//!
//! Provenance: the job of the issue, our own synthetic fixtures; no vendor
//! material.
//!
//! Gate map (#9217): covers app::setup_stock_stated, app::posting,
//! app::stock_sim (route).

use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Triangle};

use super::*;

#[path = "stated_carried.rs"]
mod stated_carried;
#[path = "stated_laid_bar.rs"]
mod stated_laid_bar;
#[path = "stated_mesh.rs"]
mod stated_mesh;
#[path = "stated_old_copy.rs"]
mod stated_old_copy;

const DRILL: &str = "DR-0600";

struct Job {
    world: World,
    h: History,
}

fn sized(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

impl Job {
    /// Setup1 with the block `first`, and no operation.
    fn new(first: StockShape) -> Self {
        let world = new_world();
        let mut h = History::default();
        let part = cube(Point3::new(-8.0, -8.0, 0.0), Point3::new(8.0, 8.0, 5.0));
        h.execute(&world, ImportModel::from_mesh("part", part));
        h.execute(&world, SetStock::new(&world, first, Location::default()).expect("stock"));
        for name in [TOOL, DRILL] {
            let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
            h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
        }
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        Self { world, h }
    }

    /// The next setup, on its own stock `shape` with its bottom at Z `z`.
    fn own(&mut self, name: &str, before: &str, shape: StockShape, z: f64) {
        self.h.execute(&self.world, CreateSetup::new(&self.world, Some(name), Some(before)).expect("setup"));
        assert_eq!(setup_stock::effective(&self.world, name), Some(StockSource::Own), "the same hold");
        set_stock(&self.world, &mut self.h, name, shape, z);
    }

    fn face(&mut self, setup: &str, name: &str, cut: f64) {
        face_from(&self.world, &mut self.h, setup, name, cut, 80.0);
    }

    /// A Drill at X0 Y0 from `top`, with its clearance 1.5 mm over it.
    fn drill(&mut self, setup: &str, name: &str, top: f64) {
        self.h.execute(&self.world, ActivateSetup::new(&self.world, Some(setup)).expect("activate"));
        let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 3.0, entry_z: top, floor_z: top - 4.0, through: false, stepped: false };
        let params = OpParams::Drill {
            clearance_z: Height::fixed(top + 1.5),
            retract_z: None,
            top_z: Height::fixed(top),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 300.0,
            plunge_feed: 90.0,
            holes: vec![hole],
            cross: vec![],
            break_through: None,
            break_through_from: Default::default(),
            picks: Default::default(),
            deep_peck: None,
        };
        let op = CreateOperation::new(&self.world, name, DRILL, SrcRef::Entity("part".into()), params).expect("drill");
        self.h.execute(&self.world, op);
    }

    /// The lines of this clause.
    fn lines(&self) -> Vec<String> {
        posting::verification_report(&self.world).problems.into_iter().filter(|p| p.contains("the simulation does not have that material")).collect()
    }

    fn post(&mut self) -> Result<(), String> {
        self.h.execute(&self.world, RegenerateProgram::new(&self.world));
        posting::post_setup_unwritten(&self.world).map(|_| ()).map_err(|e| format!("{e:?}"))
    }
}

/// The job of the issue: `first` faced in Setup1, `second` stated in Setup2,
/// `third` stated in Setup3 with a Drill 1.5 mm over its top (12 mm).
fn job(first: StockShape, cut: bool, second: StockShape, z: f64, face: Option<f64>, third: StockShape) -> Job {
    let mut j = Job::new(first);
    if cut {
        j.face("Setup1", "Face1", 28.0);
    }
    j.own("Setup2", "Setup1", second, z);
    if let Some(cut) = face {
        j.face("Setup2", "Face2", cut);
    }
    j.own("Setup3", "Setup2", third, 0.0);
    j.drill("Setup3", "Drill3", 12.0);
    j
}

const FIRST: StockShape = StockShape::Box { dx: 20.0, dy: 20.0, dz: 30.0 };
const LARGE: StockShape = StockShape::Box { dx: 80.0, dy: 80.0, dz: 61.0 };
const SMALL: StockShape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 };

/// Rows A and B of the issue: Setup2 with a Face, and with no operation.
#[test]
fn a_stated_block_round_a_later_own_block_holds_the_post() {
    for face in [Some(59.0), None] {
        let mut j = job(FIRST, true, LARGE, 0.0, face, SMALL);
        let why = j.post().expect_err("the block of Setup2 stands round the block of Setup3");
        assert!(why.contains("setup 'Setup2' states its own stock"), "{face:?}: {why}");
        let lines = j.lines();
        assert_eq!(lines.len(), 1, "{face:?}: {lines:?}");
        assert!(lines[0].contains("30 mm in +X") && lines[0].contains("31 mm in +Z") && lines[0].contains("'Setup3'"), "{lines:?}");

        // Each way out that the text names.
        set_stock(&j.world, &mut j.h, "Setup2", FIRST, 0.0);
        assert_eq!(j.lines(), Vec::<String>::new(), "{face:?}: Setup2 states what is there");
        assert!(j.h.undo(&j.world));
        assert_eq!(j.lines().len(), 1, "{face:?}: undo");
        set_stock(&j.world, &mut j.h, "Setup1", LARGE, 0.0);
        assert_eq!(j.lines(), Vec::<String>::new(), "{face:?}: Setup1 has the full block");
        assert!(j.h.undo(&j.world));
        set_stock(&j.world, &mut j.h, "Setup3", LARGE, 0.0);
        assert_eq!(j.lines(), Vec::<String>::new(), "{face:?}: Setup3 covers it");
    }
}

/// A block that is larger at one place only, a bar, and a model.
#[test]
fn each_way_to_stand_past_the_stock_is_read() {
    let wide = sized(80.0, 80.0, 30.0);
    for (what, first, second, z, third, held) in [
        ("one side only", FIRST, sized(80.0, 20.0, 30.0), 0.0, SMALL, true),
        ("the top only, round the later block", wide.clone(), LARGE, 0.0, SMALL, true),
        ("the top only, over the later block", sized(60.0, 60.0, 30.0), sized(60.0, 60.0, 61.0), 0.0, SMALL, false),
        ("the bottom, under the later block", sized(60.0, 60.0, 30.0), sized(60.0, 60.0, 40.0), -10.0, SMALL, true),
        ("a bar with the bounds of the block", StockShape::Cylinder { diameter: 80.0, height: 30.0 }, wide.clone(), 0.0, SMALL, true),
        ("a later bar inside the block", FIRST, sized(60.0, 60.0, 30.0), 0.0, StockShape::Cylinder { diameter: 60.0, height: 12.0 }, true),
        ("the block that is there", wide.clone(), wide.clone(), 0.0, SMALL, false),
        ("a smaller block", wide, sized(40.0, 40.0, 30.0), 0.0, sized(30.0, 30.0, 12.0), false),
        ("a later block that covers it", FIRST, sized(80.0, 80.0, 30.0), 0.0, sized(80.0, 80.0, 12.0), false),
    ] {
        let j = job(first, true, second, z, None, third);
        assert_eq!(j.lines().len(), usize::from(held), "{what}: {:?}", j.lines());
    }
}

/// The program starts on the block of Setup2 when nothing cuts before it.
#[test]
fn a_program_that_starts_on_the_stated_block_is_not_held() {
    let mut j = job(FIRST, false, LARGE, 0.0, Some(59.0), SMALL);
    assert_eq!(j.lines(), Vec::<String>::new());

    // A touch probe in Setup1 cuts nothing, so it does not start the program.
    let tool = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("tool");
    j.h.execute(&j.world, AddTool::new(&j.world, "PRB-0400", tool).expect("add tool"));
    j.h.execute(&j.world, SetSetupProbeWorkOffset::new(&j.world, Some("Setup1"), true).expect("probe"));
    assert!(camcraft_app::model::find_by_name(&j.world, "ProbeWCS1").is_some());
    assert_eq!(j.lines(), Vec::<String>::new(), "a probe before it");
}

/// A copy that nobody edited is not the user's word: Setup1 was made smaller
/// after Setup2 was made from it.
#[test]
fn an_unedited_copy_that_is_larger_is_not_held() {
    let mut j = Job::new(LARGE);
    j.face("Setup1", "Face1", 28.0);
    j.h.execute(&j.world, CreateSetup::new(&j.world, Some("Setup2"), Some("Setup1")).expect("setup"));
    j.face("Setup2", "Face2", 59.0);
    j.own("Setup3", "Setup2", SMALL, 0.0);
    j.drill("Setup3", "Drill3", 12.0);
    set_stock(&j.world, &mut j.h, "Setup1", FIRST, 0.0);
    assert!(!setup_stock::has_declared_stock(&j.world, Some("Setup2")));
    assert_eq!(j.lines(), Vec::<String>::new());
    // The same block, stated.
    set_stock(&j.world, &mut j.h, "Setup2", LARGE, 0.0);
    assert_eq!(j.lines().len(), 1, "{:?}", j.lines());
}

/// A setup in a different hold takes a new block: the piece before it is gone.
#[test]
fn a_new_block_in_a_different_hold_is_not_held() {
    let mut j = job(FIRST, true, LARGE, 0.0, Some(59.0), SMALL);
    let flip = |j: &mut Job, s: &str| {
        j.h.execute(&j.world, AlignPartToSetup::preset(&j.world, s, AlignPreset::FlipX).expect("flip"));
        j.h.execute(&j.world, SetSetupStockSource::new(&j.world, s, StockSource::Own).expect("own"));
    };
    flip(&mut j, "Setup3");
    assert_eq!(j.lines(), Vec::<String>::new(), "Setup3 is in a different hold");
    flip(&mut j, "Setup2");
    assert_eq!(j.lines(), Vec::<String>::new(), "Setup2 and Setup3 hold a different piece");
}

/// Setup3 covers the block and states it again, and Setup4 does not cover it:
/// the two setups must change, so each has a line.
#[test]
fn a_covered_block_is_still_missing_in_the_setup_after_it() {
    let mut j = job(FIRST, true, LARGE, 0.0, None, LARGE);
    assert_eq!(j.lines(), Vec::<String>::new());
    j.own("Setup4", "Setup3", SMALL, 0.0);
    j.drill("Setup4", "Drill4", 12.0);
    let lines = j.lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    for (line, stated) in lines.iter().zip(["setup 'Setup2' states", "setup 'Setup3' states"]) {
        assert!(line.contains(stated) && line.contains("'Setup4'"), "{line}");
    }
}

/// A setup that takes what Setup2 leaves is planned on the whole block of
/// Setup2, so its own path refuses the rapid: this clause adds no line.
#[test]
fn a_setup_that_takes_the_stated_block_is_judged_on_it() {
    let mut j = job(FIRST, true, LARGE, 0.0, Some(59.0), SMALL);
    j.h.execute(&j.world, SetSetupStockSource::new(&j.world, "Setup3", StockSource::FromPrevious).expect("carry"));
    let why = j.post().expect_err("the Drill starts 45 mm under the top of the block of Setup2");
    assert!(why.contains("Drill3"), "{why}");
    assert_eq!(j.lines(), Vec::<String>::new());
}

/// The setup after the small block takes what is there, and the small block has
/// no operation: the setup stands on the small block, not on the one of Setup2.
#[test]
fn a_setup_that_takes_a_later_small_block_is_held() {
    for face in [Some(59.0), None] {
        for (third, held) in [(SMALL, true), (LARGE, false)] {
            let mut j = Job::new(FIRST);
            j.face("Setup1", "Face1", 28.0);
            j.own("Setup2", "Setup1", LARGE, 0.0);
            if let Some(cut) = face {
                j.face("Setup2", "Face2", cut);
            }
            j.own("Setup3", "Setup2", third, 0.0);
            j.h.execute(&j.world, CreateSetup::new(&j.world, Some("Setup4"), Some("Setup3")).expect("setup"));
            j.h.execute(&j.world, SetSetupStockSource::new(&j.world, "Setup4", StockSource::FromPrevious).expect("carry"));
            j.drill("Setup4", "Drill4", 12.0);
            let posted = j.post();
            let lines = j.lines();
            assert_eq!(lines.len(), usize::from(held), "{face:?}, held {held}: {lines:?}, post {posted:?}");
            if held {
                assert!(posted.is_err(), "{face:?}");
                assert!(["'Setup2'", "'Setup3'", "'Setup4'"].iter().all(|s| lines[0].contains(s)), "{lines:?}");
            }
        }
    }
}

/// The clip to a low block takes the top away, and a later setup states that
/// top again. It is not larger than the block of Setup1.
#[test]
fn a_block_that_states_again_what_a_clip_took_away_holds_the_post() {
    let full = sized(80.0, 80.0, 30.0);
    for (what, low, face, last, held) in [
        ("no operation in the low block", sized(80.0, 80.0, 10.0), None, SMALL, true),
        ("a Face in the low block", sized(80.0, 80.0, 10.0), Some(9.0), SMALL, true),
        ("the last block covers the low one", sized(40.0, 40.0, 10.0), None, SMALL, false),
        ("the last block covers the stated one", sized(80.0, 80.0, 10.0), None, sized(80.0, 80.0, 12.0), false),
        ("a block between that is not lower", sized(40.0, 40.0, 30.0), None, sized(30.0, 30.0, 12.0), false),
    ] {
        let mut j = Job::new(full.clone());
        j.face("Setup1", "Face1", 28.0);
        j.own("Setup2", "Setup1", low, 0.0);
        if let Some(cut) = face {
            j.face("Setup2", "Face2", cut);
        }
        j.own("Setup3", "Setup2", full.clone(), 0.0);
        j.own("Setup4", "Setup3", last, 0.0);
        j.drill("Setup4", "Drill4", 12.0);
        let posted = j.post();
        let lines = j.lines();
        assert_eq!(lines.len(), usize::from(held), "{what}: {lines:?}, post {posted:?}");
        if held {
            assert!(posted.is_err(), "{what}");
            assert!(["'Setup2'", "'Setup3'", "'Setup4'", "20 mm"].iter().all(|s| lines[0].contains(s)), "{what}: {lines:?}");
        }
    }
}

/// A low block beside the stated one took nothing from it, and a new block in a
/// different hold is not the piece that a low block clipped.
#[test]
fn a_low_block_that_did_not_clip_the_stated_one_is_not_held() {
    for (first, pos) in [
        (sized(200.0, 80.0, 30.0), Point3::new(-80.0, 0.0, 0.0)),
        (sized(80.0, 200.0, 30.0), Point3::new(0.0, -80.0, 0.0)),
    ] {
        let mut j = Job::new(first);
        j.face("Setup1", "Face1", 28.0);
        j.own("Setup2", "Setup1", sized(40.0, 40.0, 10.0), 0.0);
        let at = Location { pos, ..Default::default() };
        j.h.execute(&j.world, SetStock::new(&j.world, sized(40.0, 40.0, 10.0), at).expect("stock"));
        j.own("Setup3", "Setup2", sized(80.0, 80.0, 30.0), 0.0);
        j.own("Setup4", "Setup3", SMALL, 0.0);
        j.drill("Setup4", "Drill4", 12.0);
        assert_eq!(j.lines(), Vec::<String>::new(), "a low block at {pos:?}");
    }

    let full = sized(80.0, 80.0, 30.0);
    let mut j = Job::new(full.clone());
    j.face("Setup1", "Face1", 28.0);
    j.own("Setup2", "Setup1", sized(80.0, 80.0, 10.0), 0.0);
    j.h.execute(&j.world, CreateSetup::new(&j.world, Some("Setup3"), Some("Setup2")).expect("setup"));
    j.h.execute(&j.world, AlignPartToSetup::preset(&j.world, "Setup3", AlignPreset::FlipX).expect("flip"));
    j.h.execute(&j.world, SetSetupStockSource::new(&j.world, "Setup3", StockSource::Own).expect("own"));
    // Seen in Setup2, these blocks stand from Z5 to Z35: over its low block.
    set_stock(&j.world, &mut j.h, "Setup3", sized(90.0, 90.0, 30.0), -30.0);
    j.own("Setup4", "Setup3", full, -30.0);
    j.own("Setup5", "Setup4", SMALL, -30.0);
    j.drill("Setup5", "Drill5", -18.0);
    assert_eq!(j.lines(), Vec::<String>::new(), "a new block in Setup3");
}

/// Two lost blocks and two later setups: each block gets its line.
#[test]
fn each_lost_block_is_named() {
    let mut j = job(FIRST, true, LARGE, 0.0, None, SMALL);
    j.own("Setup4", "Setup3", sized(80.0, 80.0, 40.0), 0.0);
    j.own("Setup5", "Setup4", SMALL, 0.0);
    j.drill("Setup5", "Drill5", 12.0);
    let lines = j.lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].contains("setup 'Setup2' states") && lines[1].contains("setup 'Setup4' states"), "{lines:?}");
}

/// A later stock that covers the outline, with its bottom over a part of the
/// material that is lost: that part is in no check of the setup.
#[test]
fn a_later_stock_that_starts_over_the_lost_material_is_held() {
    let wide = sized(80.0, 80.0, 30.0);
    let flat = sized(80.0, 80.0, 12.0);
    for (what, first, low, stated, z, held) in [
        ("a ring under it", FIRST, None, wide.clone(), 18.0, true),
        ("the ring, from the same bottom", FIRST, None, wide.clone(), 0.0, false),
        ("a higher top under it", wide.clone(), None, LARGE, 40.0, true),
        ("the top over a low block", wide.clone(), Some(10.0), wide.clone(), 18.0, true),
        ("a stock from the top of the low block", wide.clone(), Some(10.0), wide.clone(), 10.0, false),
    ] {
        let mut j = Job::new(first);
        j.face("Setup1", "Face1", 28.0);
        let mut before = "Setup1";
        if let Some(dz) = low {
            j.own("Low", before, sized(80.0, 80.0, dz), 0.0);
            before = "Low";
        }
        j.own("Setup2", before, stated, 0.0);
        j.own("Setup3", "Setup2", flat.clone(), z);
        j.drill("Setup3", "Drill3", z + 12.0);
        let lines = j.lines();
        assert_eq!(lines.len(), usize::from(held), "{what}: {lines:?}");
        assert!(lines.iter().all(|l| l.contains("starts over a part of that material")), "{what}: {lines:?}");
    }
}

/// A model that is not proved to be a full block cannot show that the stated
/// block is inside it. The volumes of bodies that overlap add up to more than
/// the block, or to exactly the block, while a gap is open.
#[test]
fn a_model_stock_is_read_by_what_it_fills() {
    let boxes = |walls: &[(f64, f64)]| -> Vec<Triangle> {
        let wall = |&(a, b): &(f64, f64)| cube(Point3::new(a, -40.0, 0.0), Point3::new(b, 40.0, 30.0)).facets.to_vec();
        walls.iter().flat_map(wall).collect()
    };
    let full = boxes(&[(-40.0, 40.0)]);
    let inward = full.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect();
    let open = full.iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.x > -40.0)).copied().collect();
    for (what, facets, held) in [
        ("a full block", full, false),
        ("a full block with its facets inward", inward, false),
        ("two walls", boxes(&[(-40.0, -10.0), (10.0, 40.0)]), true),
        ("an overlap larger than the gap", boxes(&[(-40.0, -5.0), (-35.0, -5.0), (10.0, 40.0)]), true),
        ("an overlap equal to the gap", boxes(&[(-40.0, -10.0), (-40.0, -20.0), (10.0, 40.0)]), true),
        ("the same, and each end covered one time", boxes(&[(-40.0, -5.0), (-20.0, -5.0), (10.0, 40.0)]), true),
        ("the same block two times", boxes(&[(-40.0, 40.0), (-40.0, 40.0)]), true),
        ("a block with one side open", open, true),
    ] {
        let mut j = job(sized(80.0, 80.0, 30.0), true, sized(80.0, 80.0, 30.0), 0.0, None, SMALL);
        j.h.execute(&j.world, ImportModel::from_mesh("blank", Mesh { facets: facets.into(), solids: Default::default() }));
        set_stock(&j.world, &mut j.h, "Setup1", StockShape::FromModel { source: "blank".into() }, 0.0);
        assert_eq!(j.lines().len(), usize::from(held), "{what}: {:?}", j.lines());
    }
}
