//! #9164: a setup with "Its own stock" in the hold of the setup before it. What
//! that setup left stands round the new block, and the first move to the start
//! point has to go over it.
//! Gate map: covers app::operation::first_traverse_live and app::operation::standing_top.
//! Provenance: our own blocks, our own numbers.

use super::{CreateOperation, CreateSetup, GenerateOperation, Height, HeightReference, History, OpParams, OpStatus, SrcRef, add_tool, box_stock, model, new_world, status};
use camcraft_app::commands::{ActivateSetup, AlignPartToSetup, EditOperationParams, SetSetupMachine, SetSetupStockSource, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::posting::{self, builtin_post_text};
use camcraft_app::setup_stock::{StockSource, effective, incoming};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

/// Setup1: a block of `first`, faced to `face`. Setup2: the same hold, a block
/// of its own (`own`), and one operation with its clearance `over` above the
/// top of that block.
#[derive(Clone, Copy)]
pub(super) struct Job {
    pub(super) first: [f64; 3],
    pub(super) face: f64,
    pub(super) own: [f64; 3],
    pub(super) over: f64,
}

/// The job of the issue.
pub(super) const ISSUE: Job = Job { first: [60.0, 60.0, 60.0], face: 58.0, own: [40.0, 40.0, 15.0], over: 10.0 };

pub(super) fn above(dz: f64) -> Height {
    Height::of(HeightReference::TopOfStock, dz)
}

pub(super) fn face(clearance: Height, cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: clearance, cut_z: Height::fixed(cut_z), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    }
}

pub(super) fn drill(over: f64, top: f64) -> OpParams {
    let hole = Hole { xy: Point2::new(-15.0, 0.0), radius: 2.0, entry_z: top, floor_z: top - 2.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: above(over), retract_z: Some(above(4.0)),
        top_z: above(0.0), bottom_z: None, cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 180.0, plunge_feed: 180.0,
        holes: vec![hole], cross: Vec::new(), picks: Default::default(), deep_peck: None,
    }
}

pub(super) fn generate(world: &World, h: &mut History, name: &str) {
    h.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}")));
}

impl Job {
    /// The two setups, with Face1 generated and Setup2 active.
    pub(super) fn setups(&self) -> (World, History) {
        let (world, mut h) = (new_world(), History::default());
        add_tool(&world, &mut h, "EM-0400-2FL");
        add_tool(&world, &mut h, "DR-0400");
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        let [dx, dy, dz] = self.first;
        box_stock(&world, &mut h, dx, dy, dz);
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(above(25.0), self.face)).expect("face"));
        generate(&world, &mut h, "Face1");
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        if effective(&world, "Setup2") != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("its own stock"));
        }
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        let [dx, dy, dz] = self.own;
        box_stock(&world, &mut h, dx, dy, dz);
        (world, h)
    }

    /// The setups, and the drill of the issue in Setup2.
    pub(super) fn drilled(&self) -> (World, History) {
        let (world, mut h) = self.setups();
        h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, drill(self.over, self.own[2])).expect("drill"));
        generate(&world, &mut h, "Drill2");
        (world, h)
    }
}

pub(super) fn post(world: &World) -> Result<String, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("camcraft-9164-{}-{n}.nc", std::process::id()));
    let out = posting::post_script(world, &file, builtin_post_text("Fanuc").expect("fanuc")).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&file);
    out.map(|p| p.program)
}

/// If `why` names the height `top`: as the first-traverse law writes it, or as
/// the path law of #9175 does, which comes first where both hold the post.
pub(super) fn names_top(why: &str, top: f64) -> bool {
    why.contains(&format!("{top:.2}")) || why.contains(&format!("leaves standing to Z{top} beside"))
}

/// The post is held for `op`, and the text has the height that stands. The
/// first-traverse law has its own finding of that height too, also where the
/// refusal shows the one of the path law.
pub(super) fn held_at(world: &World, op: &str, top: f64) -> Result<(), String> {
    let own = low_tops(world, op);
    if !own.iter().any(|t| (t - top).abs() < 1e-6) {
        return Err(format!("{op}: no first-traverse finding of {top}: {own:?}"));
    }
    match post(world) {
        Ok(text) => Err(format!("{op} posts under stock at {top}:\n{text}")),
        Err(why) if why.contains(op) && names_top(&why, top) => Ok(()),
        Err(why) => Err(format!("{op}: held, but not by the height {top}: {why}")),
    }
}

/// The two jobs of the issue: the simulation holds stock at 58 and at 49.
#[test]
fn a_drill_under_the_stock_that_stands_round_its_block_does_not_post() {
    let second = Job { first: [80.0, 80.0, 50.0], face: 49.0, own: [60.0, 60.0, 20.0], over: 10.0 };
    for job in [ISSUE, second] {
        let (world, _h) = job.drilled();
        let sim = incoming(&world, "Setup2").expect("the simulation").max[2];
        assert!((sim - job.face).abs() < 1e-6, "the simulation holds {sim}");
        held_at(&world, "Drill2", job.face).unwrap_or_else(|why| panic!("{why}"));
    }
}

/// A clearance over the stock that stands is the correction. The hole is the
/// same one.
#[test]
fn a_clearance_over_the_standing_stock_posts() {
    let (world, mut h) = ISSUE.drilled();
    assert!(post(&world).is_err());
    h.execute(&world, EditOperationParams::new(&world, "Drill2", drill(45.0, 15.0)).expect("a higher clearance"));
    generate(&world, &mut h, "Drill2");
    let text = post(&world).expect("the clearance of 60 is over the stock of 58");
    assert!(text.contains("G43 H02 Z60."), "{text}");
    assert!(text.contains("X-15. Y0. Z13."), "the hole of the issue: {text}");
}

/// A Face in Setup2 is held as the Drill is.
#[test]
fn a_face_under_the_standing_stock_does_not_post() {
    let (world, mut h) = ISSUE.setups();
    h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, face(above(10.0), 14.0)).expect("face"));
    generate(&world, &mut h, "Face2");
    held_at(&world, "Face2", 58.0).unwrap_or_else(|why| panic!("{why}"));
}

/// The controls: where no stock stands over the own block, nothing is held. The
/// own block is as large as the first one, or higher than what stands.
#[test]
fn an_own_block_that_nothing_stands_over_posts_as_before() {
    let rows = [
        Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [60.0, 60.0, 20.0], over: 10.0 },
        Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [40.0, 40.0, 25.0], over: 10.0 },
        // The rim of 19.5 stands over the block of 15, and under the clearance.
        Job { first: [60.0, 60.0, 20.0], face: 19.5, own: [40.0, 40.0, 15.0], over: 10.0 },
    ];
    for job in rows {
        let (world, _h) = job.drilled();
        assert!(post(&world).is_ok(), "own block {:?}: {:?}", job.own, post(&world));
    }
}

/// A turned setup with its own stock starts on a new block: the stock of Setup1
/// is not there.
#[test]
fn a_new_block_in_another_hold_reads_nothing_of_the_setup_before_it() {
    let (world, mut h) = ISSUE.setups();
    let part = camcraft_app::geometry::cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 5.0));
    h.execute(&world, camcraft_app::commands::ImportModel::from_mesh("part", part));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
    if effective(&world, "Setup2") != Some(StockSource::Own) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("its own stock"));
    }
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, drill(10.0, 15.0)).expect("drill"));
    generate(&world, &mut h, "Drill2");
    let e = model::find_by_name(&world, "Drill2").expect("the drill");
    let low = camcraft_app::operation::first_traverse_entity_warnings(&world, &e);
    assert!(!low.iter().any(|w| matches!(w, camcraft_app::verify::Warning::FirstTraverseLow { .. })), "{low:?}");
}

/// The cut before it changes after the drill was generated. The path of the
/// drill does not depend on it, so the live read has to see it.
#[test]
fn a_change_of_the_cut_before_it_is_read_with_no_new_path() {
    let job = Job { first: [60.0, 60.0, 60.0], face: 20.0, own: [40.0, 40.0, 15.0], over: 10.0 };
    let (world, mut h) = job.setups();
    h.execute(&world, EditOperationParams::new(&world, "Face1", face(above(25.0), 58.0)).expect("a shallow face"));
    generate(&world, &mut h, "Face1");
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, drill(45.0, 15.0)).expect("drill"));
    generate(&world, &mut h, "Drill2");
    assert!(post(&world).is_ok(), "a clearance of 60: {:?}", post(&world));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 70.0 }, Default::default()).expect("a higher block"));
    h.execute(&world, EditOperationParams::new(&world, "Face1", face(above(25.0), 68.0)).expect("a higher face"));
    generate(&world, &mut h, "Face1");
    assert_eq!(status(&world, "Drill2"), OpStatus::Ok, "the path stays");
    held_at(&world, "Drill2", 68.0).unwrap_or_else(|why| panic!("{why}"));
}

/// The stock tops of the live first-traverse findings of `op`.
pub(super) fn low_tops(world: &World, op: &str) -> Vec<f64> {
    let e = model::find_by_name(world, op).expect("the operation");
    let found = camcraft_app::operation::first_traverse_entity_warnings(world, &e);
    found
        .iter()
        .filter_map(|w| match w {
            camcraft_app::verify::Warning::FirstTraverseLow { top_mm, fixture: false, .. } => Some(*top_mm),
            _ => None,
        })
        .collect()
}

fn tilted(params: OpParams, a_deg: f64) -> OpParams {
    let mut params = params;
    if let OpParams::Face { tilt, .. } = &mut params {
        *tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0, 0.0, 0.0] });
    }
    params
}

/// The generation says nothing of it, so a path from before this law has no
/// finding in its file. The live read holds it with no new generation.
#[test]
fn the_live_read_holds_a_path_whose_own_findings_do_not_have_it() {
    let (world, _h) = ISSUE.drilled();
    let e = model::find_by_name(&world, "Drill2").expect("the drill");
    let kept = model::toolpath_of(&world, &e).expect("a path").warnings;
    assert!(!kept.iter().any(|w| matches!(w, camcraft_app::verify::Warning::FirstTraverseLow { .. })), "{kept:?}");
    assert_eq!(status(&world, "Drill2"), OpStatus::Ok);
    assert_eq!(low_tops(&world, "Drill2"), vec![58.0]);
}

/// The simulation refuses a tilted cut before the clip, so the height after it
/// is not known. The law then reads the uncut block of Setup1.
#[test]
fn a_program_that_the_simulation_refuses_reads_the_uncut_block() {
    let (world, mut h) = ISSUE.drilled();
    h.execute(&world, EditOperationParams::new(&world, "Face1", tilted(face(Height::fixed(90.0), 58.0), 15.0)).expect("a tilted face"));
    generate(&world, &mut h, "Face1");
    assert!(incoming(&world, "Setup2").is_err(), "the simulation refuses the tilted cut");
    assert_eq!(low_tops(&world, "Drill2"), vec![60.0]);
}

/// A 3+2 plane reads the standing stock along its own tool axis: the corner at
/// Y -30 or 30, Z 58 is at 58 cos 15 + 30 sin 15 = 63.8.
#[test]
fn a_tilted_plane_reads_the_standing_stock_along_its_axis() {
    for (clearance, held) in [(40.0, true), (62.0, true), (66.0, false)] {
        let (world, mut h) = ISSUE.setups();
        h.execute(&world, CreateOperation::new(&world, "Face2", "EM-0400-2FL", SrcRef::Stock, tilted(face(Height::fixed(clearance), 14.0), 15.0)).expect("a tilted face"));
        generate(&world, &mut h, "Face2");
        let tops = low_tops(&world, "Face2");
        assert_eq!(!tops.is_empty(), held, "clearance {clearance}: {tops:?}");
        assert!(tops.iter().all(|t| (63.7..64.8).contains(t)), "clearance {clearance}: {tops:?}");
    }
}

/// Nothing crosses to another machine: the block is the one of Setup2.
#[test]
fn another_machine_starts_on_its_own_block() {
    let (world, mut h) = ISSUE.setups();
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("another machine"));
    h.execute(&world, CreateOperation::new(&world, "Drill2", "DR-0400", SrcRef::Stock, drill(10.0, 15.0)).expect("drill"));
    generate(&world, &mut h, "Drill2");
    let e = model::find_by_name(&world, "Drill2").expect("the drill");
    let low = camcraft_app::operation::first_traverse_entity_warnings(&world, &e);
    assert!(!low.iter().any(|w| matches!(w, camcraft_app::verify::Warning::FirstTraverseLow { fixture: false, .. })), "{low:?}");
}
