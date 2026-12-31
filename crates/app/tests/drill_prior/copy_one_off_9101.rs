//! #9101: a pattern folder with copy 1 switched off. The post writes the
//! members at the other copies only, so their cut at copy 1 is not in the
//! program. An operation after the folder must not read it as air: its rapid
//! through the uncut wall is named and the post refuses the job. With copy 1
//! on, with the folder suppressed, and for a reader in the same folder, the
//! cut counts as before.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40 x 30
//! block); no vendor material.
//!
//! Gate map (#9101): covers app::pattern_folder (off_their_place), app::rest
//! (ahead, stale, drills_ahead, across), app::held_stock, app::fixture_carried,
//! app::stock_sim (carry, plan), app::setup_stock (incoming), app::setup_sheet (taken),
//! app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    ActivateSetup, AddTool, CreateOperation, CreatePatternFolder, CreateSetup, EditPatternFolder, GenerateOperation, History,
    ImportModel, MarkOperationReviewed, PatternEdit, SetPatternInstanceEnabled, SetSetupStockSource, SetStock, TagFixture,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::fixture_carried::carried_fixture_problems;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{held_stock, model, posting, rest, setup_sheet, setup_stock};
use flecs_ecs::prelude::World;

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

/// A channel along Y at `x`, from Y 0 out over the edge at Y 20, down to Z 10.
fn slot(x: f64, width: f64) -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR,
        a: Point2::new(x, 0.0),
        b: Point2::new(x, 20.0),
        width,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: None,
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 4.0,
        stepover: 2.4,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

/// The whole top of the block, down to Z 26.
fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(50.0),
        cut_z: Height::fixed(26.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A hole in each well; the rapid between them rides at Z `r`.
fn drill(r: f64) -> OpParams {
    let hole = |x: f64| Hole { xy: Point2::new(x, 12.0), radius: 3.0, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    OpParams::Drill {
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(r)),
        top_z: Height::fixed(r),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![hole(-30.0), hole(30.0)],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

struct Job {
    world: World,
    history: History,
}

impl Job {
    /// The block with its tools and the part in it, in Setup1.
    fn new() -> Self {
        let world = camcraft_app::world::new_world();
        let mut history = History::default();
        history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
        history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let narrow = Tool { flute_len: 25.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, ..catalog_tool("DR-0600") };
        for (name, tool) in [("Mill", Tool { flute_len: 25.0, ..catalog_tool("EM-0600-4FL") }), ("Drill", narrow)] {
            history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
        }
        history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
        Self { world, history }
    }

    /// The two wells, and with `wall` the slot that cuts the wall between them.
    fn wells(wall: bool) -> Self {
        let mut job = Self::new();
        for (name, x, width) in [("Slot1", -30.0, 26.0), ("Slot2", 30.0, 26.0), ("Slot3", 0.0, 40.0)] {
            if wall || name != "Slot3" {
                job.add(name, "Mill", SrcRef::Stock, slot(x, width));
            }
        }
        job
    }

    fn add(&mut self, name: &str, tool: &str, src: SrcRef, params: OpParams) {
        self.history.execute(&self.world, CreateOperation::new(&self.world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        self.generate(name);
    }

    fn generate(&mut self, name: &str) {
        self.history.execute(&self.world, GenerateOperation::new(&self.world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }

    fn drill(&mut self) {
        self.drill_from(12.0);
    }

    fn drill_from(&mut self, r: f64) {
        self.add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(r));
    }

    /// A folder of `members` with a second copy 200 mm along X. It shows a block more, so the operations ahead are out of date one time
    /// (#9299) and are made again.
    fn folder(&mut self, kind: &PatternKind, members: &[&str]) -> String {
        let members: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
        let folder = CreatePatternFolder::new(&self.world, kind, PatternOrder::ByTool, &members).expect("folder");
        let key = folder.name().to_owned();
        self.history.execute(&self.world, folder);
        let ahead = camcraft_app::setup::operation_order(&self.world).into_iter().map(|(n, _)| n).take_while(|n| !members.contains(n));
        let stale: Vec<String> = ahead.filter(|n| self.status(n).0 == OpStatus::Stale).collect();
        stale.iter().for_each(|n| self.generate(n));
        key
    }

    fn copy_one(&mut self, folder: &str, on: bool) {
        self.history.execute(&self.world, SetPatternInstanceEnabled::new(&self.world, folder, 1, on).expect("copy 1"));
    }

    /// The findings of the drill, and what the post says.
    fn read(&self) -> (Vec<Warning>, Result<(), String>) {
        let tp = model::toolpath_of(&self.world, &model::find_by_name(&self.world, "Drill1").expect("op")).expect("path");
        (tp.warnings.clone(), self.posted())
    }

    fn posted(&self) -> Result<(), String> {
        posting::post_setup_unwritten(&self.world).map(|_| ()).map_err(|e| format!("{e:?}"))
    }

    fn status(&self, name: &str) -> (OpStatus, Option<String>) {
        let e = model::find_by_name(&self.world, name).expect("op");
        (operation::status_of(&self.world, &e), operation::stale_reason(&self.world, &e))
    }

    fn posts(&self, what: &str) {
        let (warns, posted) = self.read();
        assert_eq!(warns, vec![], "{what}");
        assert!(posted.is_ok(), "{what}: {posted:?}");
    }

    /// Setup2 takes the stock that Setup1 leaves, and is the active one.
    fn setup2(&mut self) {
        self.history.execute(&self.world, CreateSetup::new(&self.world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        self.history.execute(&self.world, SetSetupStockSource::new(&self.world, "Setup2", StockSource::FromPrevious).expect("carry"));
        self.history.execute(&self.world, ActivateSetup::new(&self.world, Some("Setup2")).expect("activate"));
    }
}

const ROW: PatternKind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
const GRID: PatternKind =
    PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1: 200.0, dir2: [0.0, 1.0, 0.0], count2: 2, spacing2: 100.0 };

/// The four rows of the issue: the job where the wall is cut only at the other
/// copies is refused with the finding of the job where nothing cuts it.
#[test]
fn a_rapid_through_a_wall_that_only_the_other_copies_cut_holds_the_post() {
    let mut standing = Job::wells(false);
    standing.drill();
    let (named, posted) = standing.read();
    assert!(matches!(named[..], [Warning::RapidInStock { .. }]), "{named:?}");
    posted.expect_err("the wall stands");

    let mut cut = Job::wells(true);
    cut.drill();
    cut.posts("no folder");

    for kind in [ROW, GRID] {
        let mut on = Job::wells(true);
        on.folder(&kind, &["Slot3"]);
        on.generate("Slot3"); // #9212: the two wells are cut at their own place only.
        on.drill();
        on.posts("each copy on");

        let mut off = Job::wells(true);
        let folder = off.folder(&kind, &["Slot3"]);
        off.copy_one(&folder, false);
        off.drill();
        let (warns, posted) = off.read();
        assert_eq!(warns, named, "copy 1 off");
        posted.expect_err("copy 1 off");
    }
}

/// The path that was made while copy 1 was on does not post. It reads Stale,
/// the sentence names the folder's member, and an undo makes it current again.
#[test]
fn a_path_made_before_copy_1_was_switched_off_is_stale() {
    let mut job = Job::wells(true);
    let folder = job.folder(&ROW, &["Slot3"]);
    job.generate("Slot3");
    job.drill();
    job.posts("before");
    job.copy_one(&folder, false);
    let (status, why) = job.status("Drill1");
    assert_eq!(status, OpStatus::Stale);
    let why = why.expect("a reason");
    assert!(why.contains("'Slot3'") && why.contains("copy 1 off"), "{why}");
    job.posted().expect_err("a Stale operation");
    assert!(job.history.undo(&job.world), "undo");
    assert_eq!(job.status("Drill1").0, OpStatus::Ok);
    job.posts("after the undo");
}

/// A suppressed folder makes no copies, so its member cuts at its own place.
#[test]
fn a_member_of_a_suppressed_folder_cuts_at_its_own_place() {
    let mut job = Job::wells(true);
    let folder = job.folder(&ROW, &["Slot3"]);
    job.copy_one(&folder, false);
    let edit = PatternEdit { suppressed: Some(true), ..Default::default() };
    job.history.execute(&job.world, EditPatternFolder::new(&job.world, &folder, &edit).expect("suppress"));
    // #9299: the block of copy 2 is gone for the operations ahead too.
    for name in ["Slot1", "Slot2"] {
        job.generate(name);
    }
    job.drill();
    job.posts("suppressed folder");
}

/// The members of a folder move together: at copy 2 the drill meets the cuts
/// that the slots made at copy 2.
#[test]
fn a_reader_in_the_same_folder_still_meets_the_cut() {
    let mut job = Job::wells(true);
    job.drill();
    let folder = job.folder(&ROW, &["Slot1", "Slot2", "Slot3", "Drill1"]);
    job.copy_one(&folder, false);
    // #9281: each member is judged at each copy that is on, so all of them are out of date.
    for name in ["Slot1", "Slot2", "Slot3", "Drill1"] {
        assert_eq!(job.status(name).0, OpStatus::Stale, "{name}");
        job.generate(name);
    }
    job.posts("one folder");
}

/// A hole that only the other copies drill opens no pre-drilled entry.
#[test]
fn a_hole_of_the_other_copies_is_no_drilled_hole_here() {
    let mut job = Job::wells(true);
    job.drill();
    job.add("After", "Mill", SrcRef::Stock, slot(0.0, 20.0));
    let folder = job.folder(&ROW, &["Drill1"]);
    let holes = |job: &Job| rest::drills_ahead(&job.world, "After", None).len();
    assert_eq!(holes(&job), 1, "each copy on");
    job.copy_one(&folder, false);
    assert_eq!(holes(&job), 0, "copy 1 off");
}

/// Setup2 takes the stock of Setup1, where a Face takes the top off. With copy
/// 1 off that top stands: the drill of Setup2 reads Stale, a jaw in the top is
/// named, a vise closes on the whole block, and the sheet prints that block.
#[test]
fn a_later_setup_takes_over_the_stock_that_copy_1_did_not_cut() {
    let mut job = Job::new();
    job.add("Face1", "Mill", SrcRef::Stock, face());
    let folder = job.folder(&ROW, &["Face1"]);
    job.generate("Face1"); // #9281: a member is judged at each copy that is on.
    job.setup2();
    job.history.execute(&job.world, ImportModel::from_mesh("Jaw", cube(Point3::new(-5.0, -5.0, 26.0), Point3::new(5.0, 5.0, 29.0))));
    job.history.execute(&job.world, TagFixture::new(&job.world, "Jaw", Some("Setup2")).expect("jaw"));
    // #10060: the jaw stands in the top that Face1 cuts, so its tag asks one time.
    job.history.execute(&job.world, MarkOperationReviewed::new(&job.world, "Face1").expect("review of the tag"));
    job.drill_from(40.0);
    let top = |job: &Job| held_stock::box_to_hold(&job.world, Some("Setup2"), "the vise to").expect("held").max.z;
    let incoming = |job: &Job| setup_stock::incoming(&job.world, "Setup2").expect("incoming").max[2];
    let sheet = |job: &Job| setup_sheet::render(&job.world, Some("Setup2")).expect("sheet");
    assert_eq!(carried_fixture_problems(&job.world), Vec::<String>::new(), "the top is off");
    assert!((incoming(&job) - 26.0).abs() < 1e-6, "{}", incoming(&job));
    assert!(sheet(&job).contains("Y 40.000  Z 26.000"), "{}", sheet(&job));
    assert!((top(&job) - 26.0).abs() < 1e-6, "{}", top(&job));

    job.copy_one(&folder, false);
    job.generate("Face1");
    assert_eq!(job.status("Drill1").0, OpStatus::Stale);
    assert!((top(&job) - 30.0).abs() < 1e-6, "{}", top(&job));
    job.generate("Drill1");
    assert!((incoming(&job) - 30.0).abs() < 1e-6, "{}", incoming(&job));
    assert!(sheet(&job).contains("Y 40.000  Z 30.000"), "{}", sheet(&job));
    let said = "not in these numbers: what 'Face1' cuts at the other copies of a pattern folder";
    assert!(sheet(&job).contains(said) && !sheet(&job).contains("  incoming "), "{}", sheet(&job));
    let problems = carried_fixture_problems(&job.world);
    assert!(problems.iter().any(|p| p.contains("Jaw")), "{problems:?}");
    let refusal = job.posted().expect_err("a jaw in the stock");
    assert!(refusal.contains("Jaw"), "{refusal}");
}

/// Copy 2 cuts the same block, 60 mm beside copy 1. The incoming stock does not
/// have that cut, so the sheet names the operation and does not say only that
/// nothing cut the block. The height that a Face in no folder leaves stays.
#[test]
fn the_sheet_names_a_cut_of_copy_2_in_the_same_block() {
    let mut job = Job::new();
    job.add("Slot1", "Mill", SrcRef::Stock, slot(-30.0, 10.0));
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 };
    let folder = job.folder(&row, &["Slot1"]);
    job.generate("Slot1");
    job.setup2();
    let sheet = |job: &Job| setup_sheet::render(&job.world, Some("Setup2")).expect("sheet");
    let said = "not in these numbers: what 'Slot1' cuts at the other copies of a pattern folder";
    assert!(!sheet(&job).contains("not in these numbers"), "each copy on: {}", sheet(&job));
    job.copy_one(&folder, false);
    job.generate("Slot1");
    assert!(sheet(&job).contains(said) && sheet(&job).contains("  uncut    min"), "copy 1 off: {}", sheet(&job));

    job.history.execute(&job.world, ActivateSetup::new(&job.world, Some("Setup1")).expect("activate"));
    job.add("Face1", "Mill", SrcRef::Stock, face());
    let text = sheet(&job);
    assert!(text.contains(said) && text.contains("  incoming min") && text.contains("Y 40.000  Z 26.000"), "with a Face: {text}");
}

/// Setup2 has a higher block that the user set, so the sheet of Setup3 has no size at
/// all. Copy 2 cuts the block of Setup1: the sheet names it, and never says that
/// nothing is cut.
#[test]
fn a_sheet_with_no_size_names_the_cut_of_the_other_copies() {
    let mut job = Job::new();
    job.add("Slot1", "Mill", SrcRef::Stock, slot(-30.0, 10.0));
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 };
    let folder = job.folder(&row, &["Slot1"]);
    job.generate("Slot1");
    job.history.execute(&job.world, CreateSetup::new(&job.world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    job.history.execute(&job.world, ActivateSetup::new(&job.world, Some("Setup2")).expect("activate"));
    let high = StockShape::Box { dx: 100.0, dy: 40.0, dz: 35.0 };
    job.history.execute(&job.world, SetStock::new(&job.world, high, Default::default()).expect("stock"));
    job.history.execute(&job.world, CreateSetup::new(&job.world, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    job.history.execute(&job.world, SetSetupStockSource::new(&job.world, "Setup3", StockSource::FromPrevious).expect("carry"));
    let sheet = |job: &Job| setup_sheet::render(&job.world, Some("Setup3")).expect("sheet");
    assert!(!sheet(&job).contains("other copies"), "each copy on: {}", sheet(&job));
    job.copy_one(&folder, false);
    job.generate("Slot1");
    let text = sheet(&job);
    assert!(text.contains("incoming not known: no cut is counted, and the simulation starts on the block of 'Setup1'"), "{text}");
    assert!(text.contains("  not counted: what 'Slot1' cuts at the other copies of a pattern folder"), "{text}");
    assert!(!text.contains("nothing is cut") && !text.contains("these numbers"), "{text}");
}
