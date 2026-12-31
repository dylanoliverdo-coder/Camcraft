//! A self-centering vise with a grip step (#9674, the second audit of #9721): the frame of
//! such a vise is on the step. The jaw goes from the floor, under the step, up to a top that
//! is only the depth of the step over it, and under the step its face is further in. A block
//! drawn in that steel holds the post, with plain jaws and with soft jaws. A stop on the floor
//! between the jaws and packing on the top of a jaw give no finding.
//! Provenance: our own fixtures over plain vise practice; the job that posted is the one of
//! the audit.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip, app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, InsertAccessory, InsertVise, SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, SelfCentering, ViseStyle};
use camcraft_app::world::new_world;

/// The part and its stock: 60 x 44 x 15 with its lowest face on Z0, the step of the jaws.
const TALL: f64 = 15.0;
const HALF: f64 = 22.0;
const THICK: f64 = 20.0;
/// The step, down from the top of the jaw and in from its face, and the floor of the vise.
const STEP: f64 = 3.0;
const FLOOR: f64 = -17.0;

struct Job {
    world: World,
    h: History,
    /// The face of a jaw over the step, and under it.
    face: f64,
    foot: f64,
}

/// The stock in the "125 mm self-centering" vise at the origin, with a grip step of 3 x 3.
/// `soft`: with two soft jaws on the step, 100 wide.
fn job(soft: bool) -> Job {
    shaped(soft, 0.0, 0.0, |sc| (sc.grip_depth, sc.grip_width) = (STEP, STEP))
}

/// As [`job`], with the frame of the vise at Z`frame`, the soft jaws from `down` under it up to
/// Z10, and the jaw shape that `shape` sets.
fn shaped(soft: bool, frame: f64, down: f64, shape: impl Fn(&mut SelfCentering)) -> Job {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 2.0 * HALF, dz: TALL }, Location::default()).expect("stock"));
    let face = HALF + if soft { THICK } else { 0.0 };
    let mut p = vise::size("125 mm self-centering").expect("the vise").half_open().with_opening(2.0 * face);
    let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("a self-centering vise") };
    shape(sc);
    h.execute(&world, InsertVise::new(&world, &p, None, VisePlacement::At(spot(0.0, 0.0, frame, 0.0))).expect("vise"));
    let mut j = Job { world, h, face, foot: face - STEP };
    if soft {
        for (side, deg) in [(1.0, 0.0), (-1.0, 180.0)] {
            let jaw = Accessory::SoftJaw { width: 100.0, height: 10.0 - frame + down, thickness: THICK, spec: JawSpec::default() };
            j.insert(&jaw, spot(0.0, side * HALF, frame - down, deg));
        }
    }
    j
}

fn spot(x: f64, y: f64, z: f64, deg: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: quat_from_axis_angle(2, deg.to_radians()) }
}

impl Job {
    fn insert(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, None, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn block(&mut self, [length, width, height]: [f64; 3], at: Location) -> String {
        self.insert(&Accessory::Block { length, width, height }, at)
    }

    /// `deep` in a jaw of the vise and the only finding, or no finding; and the post says so.
    fn is(&mut self, name: &str, deep: Option<f64>, case: &str) {
        let found: Vec<Finding> = seat_check::findings(&self.world);
        let Some(deep) = deep else {
            assert!(found.is_empty(), "{case}: {found:?}");
            let program = self.hole(0.0, 0.0).unwrap_or_else(|why| panic!("{case}: refused: {why}"));
            assert!(program.contains("M30"), "{case}");
            return;
        };
        let words = format!("the block '{name}' stands {deep:.3} mm in a jaw");
        assert!(found.len() == 1 && found[0].level == Level::Hold && found[0].what.contains(&words), "{case}: {words}: {found:?}");
        assert_eq!(found[0].refusal.as_deref(), Some("stand the block between the jaws"), "{case}");
        assert!(!found[0].seats() && found[0].hang.is_none(), "{case}: {found:?}");
        let why = self.hole(0.0, 0.0).expect_err(case);
        assert!(why.contains(&words), "{case}: {why}");
    }

    /// The post of a 6 mm hole through the part at `x`, `y`: its tip goes to Z-2.303.
    fn hole(&mut self, x: f64, y: f64) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(TALL + 60.0),
            retract_z: Some(Height::fixed(TALL + 4.0)),
            top_z: Height::fixed(TALL),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: TALL, floor_z: 0.0, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The job of the audit. Where the stop can stand, against the jaw, the drill strikes it. Drawn
/// 11 mm in the jaw the same stop is clear of the drill in the model only.
#[test]
fn the_job_of_the_audit_does_not_post_with_the_stop_in_the_jaw_under_the_step() {
    for (soft, y) in [(false, 5.0), (true, 17.0)] {
        for (deep, says) in [(0.0, "strikes a fixture"), (11.0, "stands 11.000 mm in a jaw")] {
            let case = format!("soft jaws {soft}, {deep} in the jaw");
            let mut j = job(soft);
            let stop = j.block([12.0, 20.0, 16.0], spot(36.5, j.foot - 10.0 + deep, FLOOR, 0.0));
            let named = seat_check::findings(&j.world).iter().any(|f| f.level == Level::Hold && f.what.contains(&stop));
            assert_eq!(named, deep > 0.0, "{case}");
            let why = j.hole(29.0, y).expect_err(&case);
            assert!(why.contains(says), "{case}: {why}");
        }
    }
}

/// Wholly under the step, on each side: a touch of the face is right, and each depth is named.
#[test]
fn a_block_wholly_under_the_step_is_read_on_each_side() {
    for soft in [false, true] {
        for side in [1.0, -1.0] {
            for deg in [0.0, 90.0] {
                for (into, deep) in [(0.0, None), (0.01, None), (0.5, Some(0.5)), (3.0, Some(3.0)), (8.0, Some(8.0))] {
                    let case = format!("soft jaws {soft}, side {side}, turned {deg}, {into} in");
                    let mut j = job(soft);
                    let block = j.block([8.0, 8.0, 10.0], spot(48.0, side * (j.foot - 4.0 + into), FLOOR, deg));
                    j.is(&block, deep, &case);
                }
            }
        }
    }
}

/// On the floor between the jaws nothing is in steel: low, up to the step, and past it.
#[test]
fn a_stop_on_the_floor_between_the_jaws_is_no_finding() {
    for soft in [false, true] {
        for tall in [5.0, 17.0, 25.0] {
            let mut j = job(soft);
            let stop = j.block([10.0, 30.0, tall], spot(48.0, 0.0, FLOOR, 0.0));
            j.is(&stop, None, &format!("soft jaws {soft}, {tall} high"));
        }
    }
}

/// The top of the jaw is 3 mm over the step, not 20: packing on it posts, as it does on
/// `main`. Half a millimetre lower it is in the jaw.
#[test]
fn packing_on_the_top_of_the_jaw_posts() {
    for side in [1.0, -1.0] {
        for (up, deep) in [(STEP, None), (STEP - 0.01, None), (STEP - 0.5, Some(8.0)), (0.0, Some(8.0))] {
            let mut j = job(false);
            let block = j.block([10.0, 8.0, 5.0], spot(48.0, side * (j.face + 12.0), up, 0.0));
            j.is(&block, deep, &format!("side {side}, at Z{up}"));
        }
        // With soft jaws the depth is told from the face of the soft jaw, so only its place is
        // asked here: on the top of the jaw of the vise, and in it.
        for (up, held) in [(STEP, false), (STEP - 0.5, true)] {
            let mut j = job(true);
            let block = j.block([10.0, 8.0, 5.0], spot(48.0, side * (j.face + 12.0), up, 0.0));
            let found = seat_check::findings(&j.world);
            assert_eq!(found.iter().any(|f| f.level == Level::Hold && f.what.contains(&block)), held, "soft, side {side}, at Z{up}: {found:?}");
            assert_eq!(j.hole(0.0, 0.0).is_err(), held, "soft, side {side}, at Z{up}");
        }
    }
}

/// A block that leans over the edge of the step, clear of it, has its box in the jaw and its
/// steel not. 0.9 mm further it is in the jaw.
#[test]
fn a_leaning_block_is_read_by_its_steel_under_the_step() {
    for soft in [false, true] {
        for (more, held) in [(0.0, false), (0.9, true)] {
            let mut j = job(soft);
            let rot = quat_from_axis_angle(0, (-45.0_f64).to_radians());
            let at = Location { pos: Point3::new(56.0, j.foot - 15.328 + more, -12.0), rot };
            let block = j.block([10.0, 4.0, 22.5], at);
            let found = seat_check::findings(&j.world);
            assert_eq!(found.iter().any(|f| f.level == Level::Hold && f.what.contains(&block)), held, "soft jaws {soft}, {more}: {found:?}");
            assert_eq!(j.hole(0.0, 0.0).is_err(), held, "soft jaws {soft}, {more}");
        }
    }
}

/// A block that leans over the back edge of a jaw, clear of it, posts too: its box is in the
/// jaw and its steel is not. 0.9 mm nearer it is in the jaw.
#[test]
fn a_block_that_leans_over_the_back_of_a_jaw_is_read_by_its_steel() {
    for soft in [false, true] {
        for (more, held) in [(0.0, false), (0.9, true)] {
            let mut j = job(soft);
            let rot = quat_from_axis_angle(0, 45.0_f64.to_radians());
            // The jaw is 25 deep.
            let at = Location { pos: Point3::new(56.0, j.face + 25.0 + 18.328 - more, -12.0), rot };
            let block = j.block([10.0, 4.0, 36.0], at);
            let found = seat_check::findings(&j.world);
            assert_eq!(found.iter().any(|f| f.level == Level::Hold && f.what.contains(&block)), held, "soft jaws {soft}, {more}: {found:?}");
            let post = j.hole(0.0, 0.0);
            assert_eq!(post.is_err(), held, "soft jaws {soft}, {more}: {post:?}");
        }
    }
}

/// A soft jaw that is drawn down past the step is steel there too: a block that is wholly
/// under the step stands in it, and one between the soft jaws does not.
#[test]
fn a_block_in_a_soft_jaw_under_the_step_is_held() {
    for side in [1.0, -1.0] {
        for (into, held) in [(0.0, false), (0.5, true), (9.0, true)] {
            let mut j = shaped(true, 0.0, 10.0, |sc| (sc.grip_depth, sc.grip_width) = (STEP, STEP));
            let block = j.block([10.0, 8.0, 6.0], spot(40.0, side * (HALF - 4.0 + into), -8.0, 0.0));
            let found = seat_check::findings(&j.world);
            let words = format!("the block '{block}' stands {into:.3} mm in the soft jaw");
            assert_eq!(found.iter().any(|f| f.level == Level::Hold && f.what.contains(&words)), held, "side {side}, {into} in: {found:?}");
            assert_eq!(j.hole(0.0, 0.0).is_err(), held, "side {side}, {into} in");
        }
    }
}

/// A dovetail lip, 3 high and 4 deep, is steel of the jaw over its top. Packing on the top of
/// the jaw is right behind the lip and over it, and not in it.
#[test]
fn a_block_in_the_dovetail_lip_of_a_jaw_is_held() {
    for soft in [false, true] {
        for side in [1.0, -1.0] {
            for (off, up, held) in [(4.0, 20.0, false), (3.0, 20.0, true), (3.0, 23.0, false), (3.0, 22.5, true)] {
                // The floor of the vise is 10 under the part, so the jaws end under its top.
                let mut j = shaped(soft, -10.0, 0.0, |sc| (sc.lip_height, sc.lip_depth) = (3.0, 4.0));
                j.block([8.0, 8.0, 10.0], spot(0.0, 0.0, -10.0, 0.0));
                let block = j.block([10.0, 8.0, 5.0], spot(48.0, side * (j.face + off + 4.0), up - 10.0, 0.0));
                let case = format!("soft jaws {soft}, side {side}, {off} behind the face, {up} over the floor");
                let found = seat_check::findings(&j.world);
                assert_eq!(found.iter().any(|f| f.level == Level::Hold && f.what.contains(&format!("'{block}'"))), held, "{case}: {found:?}");
                let post = j.hole(-20.0, 0.0);
                assert_eq!(post.is_err(), held, "{case}: {post:?}");
            }
        }
    }
}
