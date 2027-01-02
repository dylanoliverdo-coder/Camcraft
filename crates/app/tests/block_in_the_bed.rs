//! A block that is drawn in the bed of a vise holds the post, with plain jaws, with one
//! soft jaw and with two (#9674, the audit of #9721). On the machine it stands on the floor,
//! higher than it is drawn, and the cutter goes into it. A block that stands on the floor, at
//! the side of the vise or under it, gives no finding. Here too: each soft jaw is read by its
//! own range along the vise.
//! Provenance: our own fixtures over plain vise practice; the job that posted is the one of
//! the audit.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip, app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, ImportModel, InsertAccessory, InsertVise, MoveFixture, SeatFixture,
    SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube, quat_from_axis_angle};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams, ViseStyle};
use camcraft_app::world::new_world;

#[path = "block_in_the_bed/real_shape.rs"]
mod real_shape;

const FIXED: &str = "6 in";
const CENTRED: &str = "125 mm self-centering";
/// The part and its stock: 60 x 44 x 15 on Z0, 15 over the floor of the vise.
const TALL: f64 = 15.0;
const UNDER: f64 = 15.0;
const HALF: f64 = 22.0;
const THICK: f64 = 20.0;

struct Job {
    world: World,
    h: History,
    vise: String,
    p: ViseParams,
}

/// `x` along the jaws and `y` across them from the middle of the stock, `up` over the floor of
/// the vise, turned by `deg`.
fn spot(x: f64, y: f64, up: f64, deg: f64) -> Location {
    Location { pos: Point3::new(x, y, up - UNDER), rot: quat_from_axis_angle(2, deg.to_radians()) }
}

/// The stock in a vise with soft jaws of `width` on the sides `soft`, on a block of
/// 8 x 8 x 15 in the middle.
fn job(size: &str, soft: &[f64], width: f64) -> Job {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 2.0 * HALF, dz: TALL }, Location::default()).expect("stock"));
    // One soft jaw takes its room on its side only.
    let face = |side: f64| side * (HALF + if soft.contains(&side) { THICK } else { 0.0 });
    let p = vise::size(size).expect(size).half_open().with_opening(face(1.0) - face(-1.0));
    // The frame of a vise with a fixed jaw is at that jaw, else in the middle.
    let y = if size == FIXED { face(1.0) } else { 0.5 * (face(1.0) + face(-1.0)) };
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(spot(0.0, y, 0.0, 0.0))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let mut j = Job { world, h, vise, p };
    for side in soft {
        let jaw = Accessory::SoftJaw { width, height: UNDER + 10.0, thickness: THICK, spec: JawSpec::default() };
        j.insert(&jaw, spot(0.0, side * HALF, 0.0, if *side > 0.0 { 0.0 } else { 180.0 }));
    }
    j.block([8.0, 8.0, UNDER], spot(0.0, 0.0, 0.0, 0.0));
    j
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

    fn found(&self) -> Vec<Finding> {
        seat_check::findings(&self.world)
    }

    /// The hold on the block `name`, `deep` in the bed: it is there, and the only finding.
    fn in_the_bed(&self, name: &str, deep: f64, case: &str) -> Finding {
        let mut found = self.found();
        let words = format!("the block '{name}' stands {deep:.3} mm in the bed of the vise");
        assert!(found.len() == 1 && found[0].level == Level::Hold && found[0].what.contains(&words), "{case}: {words}: {found:?}");
        found.remove(0)
    }

    /// `deep` in the bed, or no finding at all.
    fn is(&self, name: &str, deep: Option<f64>, case: &str) {
        match deep {
            Some(deep) => drop(self.in_the_bed(name, deep, case)),
            None => self.clear(case),
        }
    }

    fn clear(&self, case: &str) {
        assert!(self.found().is_empty(), "{case}: {:?}", self.found());
    }

    /// The post of a 4 mm end mill round the part, with its tip `tip` over the vise floor.
    fn post(&mut self, tip: f64) -> Result<String, String> {
        // The part comes with its contour: a hole is no cut into a box without a model.
        let part = cube(Point3::new(-30.0, -HALF, 0.0), Point3::new(30.0, HALF, TALL));
        self.h.execute(&self.world, ImportModel::from_mesh("part", part));
        let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "EM", tool).expect("tool"));
        let params = OpParams::Contour {
            floor_stock: 0.0,
            stock_to_leave: 0.0,
            clearance_z: Height::fixed(TALL + 60.0),
            retract_z: Height::fixed(TALL + 50.0),
            top_z: Height::fixed(TALL),
            bottom_z: Height::fixed(tip - UNDER),
            stepdown: 2.0,
            feed: 300.0,
            plunge_feed: 100.0,
            climb: true,
            side: Side::Auto,
            lead: Lead::None,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 5.0,
            tab_height: 1.0,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            links: camcraft_app::links::Links::PLANAR,
            chain_overrides: Vec::new(),
            finish: None,
            finish_feed: None,
            picks: Default::default(),
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Round", "EM", SrcRef::Entity("part".into()), params).expect("contour"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Round").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }

    /// The post of a 6 mm hole through the part, clear of each jaw.
    fn hole(&mut self) -> Result<String, String> {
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
            holes: vec![Hole { xy: Point2::new(0.0, 15.5), radius: 3.0, entry_z: TALL, floor_z: 0.0, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }

    /// The program is written: the post has no other reason to refuse this job.
    fn posts(&mut self, case: &str) {
        let program = self.hole().unwrap_or_else(|why| panic!("{case}: refused: {why}"));
        assert!(program.contains("M30"), "{case}");
    }
}

/// The soft jaws of each kind of job: none, one, two.
const JAWS: [&[f64]; 3] = [&[], &[1.0], &[1.0, -1.0]];

/// The job of the audit. On the floor the cutter strikes the second block. Drawn in the bed
/// the same block is under the cutter in the model only, and the post is held.
#[test]
fn the_job_of_the_audit_does_not_post_with_the_block_in_the_bed() {
    for size in [FIXED, CENTRED] {
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            for deep in [0.0, 0.5, 5.0, 24.0] {
                let case = format!("{size}, {sx} {sy}, {deep} in the bed");
                let mut j = job(size, &[1.0, -1.0], 100.0);
                let block = j.block([40.0, 6.0, 30.0], spot(sx * 49.26, sy * 13.26, -deep, sx * sy * 45.0));
                j.is(&block, (deep > 0.0).then_some(deep), &case);
                let why = j.post(28.0).expect_err(&case);
                assert!(why.contains(if deep > 0.0 { "in the bed of the vise" } else { "strikes a fixture" }), "{case}: {why}");
            }
        }
    }
}

/// A stop beside the stock, clear of each jaw: on the floor and 0.01 mm under it, it is right;
/// deeper it is held, with plain jaws and with soft ones. One that is wholly in the bed too.
#[test]
fn a_stop_in_the_bed_is_held_with_each_kind_of_jaws() {
    for size in [FIXED, CENTRED] {
        for soft in JAWS {
            for (up, deep) in [(0.0, None), (-0.01, None), (-0.1, Some(0.1)), (-0.5, Some(0.5)), (-5.0, Some(5.0)), (-24.0, Some(15.0))] {
                for deg in [0.0, 30.0, 90.0] {
                    let case = format!("{size}, {} soft jaws, {up} over the floor, turned {deg}", soft.len());
                    let mut j = job(size, soft, 100.0);
                    let stop = j.block([10.0, 8.0, 15.0], spot(48.0, 0.0, up, deg));
                    match deep {
                        None => {
                            j.clear(&case);
                            j.posts(&case);
                        }
                        Some(deep) => {
                            let hold = j.in_the_bed(&stop, deep, &case);
                            assert_eq!(hold.refusal.as_deref(), Some("lift the block out of the bed of the vise"), "{case}");
                            assert!(!hold.seats() && hold.hang.is_none(), "{case}: {hold:?}");
                            assert!(j.hole().expect_err(&case).contains(&stop), "{case}");
                        }
                    }
                }
            }
        }
    }
}

/// Over the edge of the bed: what is over it counts, and a touch of its side does not. The
/// heights are those of the block over the bed, also when it leans.
#[test]
fn a_block_over_the_edge_of_the_bed_is_read_by_what_is_over_it() {
    for size in [FIXED, CENTRED] {
        for soft in JAWS {
            let half = 0.5 * job(size, soft, 100.0).p.width;
            for (over, deep) in [(0.0, None), (0.01, None), (0.1, Some(5.0)), (5.0, Some(5.0))] {
                let case = format!("{size}, {} soft jaws, {over} over the edge", soft.len());
                let mut j = job(size, soft, 100.0);
                let block = j.block([30.0, 8.0, 15.0], spot(half + 15.0 - over, 0.0, -5.0, 0.0));
                j.is(&block, deep, &case);
                assert_eq!(j.hole().is_err(), deep.is_some(), "{case}");
            }
        }
    }
    // Turned by 45 degrees at the corner of the bed (X62.5 Y130): its box from above goes over
    // the bed, and the block is 4 mm clear of it. 8 mm nearer it is over the corner.
    for (off, deep) in [(5.0, None), (-1.0, Some(5.0))] {
        let mut j = job(CENTRED, &[], 100.0);
        let block = j.block([40.0, 6.0, 15.0], spot(62.5 + off, 130.0 + off, -5.0, -45.0));
        j.is(&block, deep, "at the corner of the bed");
    }
    // Leaning along the vise at its end: 10 long, turned 30 degrees about Y. The end that is
    // low is clear of the vise, or it is over the bed: 5 x sin 30 is 2.5.
    for (x, deep) in [(66.5, None), (50.0, Some(2.5))] {
        let mut j = job(CENTRED, &[], 100.0);
        let rot = quat_from_axis_angle(1, 30.0_f64.to_radians());
        let block = j.block([10.0, 8.0, 15.0], Location { rot, ..spot(x, 0.0, 0.0, 0.0) });
        j.is(&block, deep, "it leans at the end of the bed");
    }
}

/// Packing: under the vise it touches the underside only; one block on the other is right on
/// the floor, and of a pair that is drawn low only the one in the bed is named.
#[test]
fn packing_is_held_only_where_it_is_in_the_bed() {
    for size in [FIXED, CENTRED] {
        for soft in JAWS {
            let case = format!("{size}, {} soft jaws", soft.len());
            let mut j = job(size, soft, 100.0);
            let base = j.p.base_height;
            j.block([40.0, 40.0, 20.0], spot(0.0, 0.0, -base - 20.0, 0.0));
            j.clear(&format!("{case}, under the vise"));
            j.posts(&format!("{case}, under the vise"));
            let block = j.block([40.0, 40.0, 20.0], spot(50.0, 0.0, -base - 15.0, 0.0));
            j.in_the_bed(&block, 5.0, &format!("{case}, 5 mm into the underside"));

            let mut j = job(size, soft, 100.0);
            j.block([10.0, 8.0, 5.0], spot(48.0, 0.0, 0.0, 0.0));
            j.block([10.0, 8.0, 5.0], spot(48.0, 0.0, 5.0, 0.0));
            j.clear(&format!("{case}, one on the other"));
            let low = j.block([10.0, 8.0, 5.0], spot(-48.0, 0.0, -5.0, 0.0));
            let high = j.block([10.0, 8.0, 5.0], spot(-48.0, 0.0, 0.0, 0.0));
            let hold = j.in_the_bed(&low, 5.0, &format!("{case}, packing in the bed"));
            assert!(!hold.what.contains(&high), "{case}: {hold:?}");
        }
    }
}

/// The block that carries the part, 5 mm in the bed of a plain vise: it is held, and the seat
/// that puts it on the floor is still offered and ends the hold. So does the seat that takes
/// a vise down from a stop, when the vise stands 4 mm too high.
#[test]
fn a_seat_that_ends_the_hold_is_still_offered() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size, &[], 100.0);
        let low = j.block([10.0, 8.0, UNDER], spot(20.0, 0.0, -5.0, 0.0));
        let hold = j.in_the_bed(&low, 5.0, size);
        assert!(hold.seats() && hold.what.contains("5.000 mm off its floor"), "{size}: {hold:?}");
        let seat = SeatFixture::new(&j.world, &j.vise).unwrap_or_else(|e| panic!("{size}: {e}"));
        j.h.execute(&j.world, seat);
        j.clear(&format!("{size}, seated"));

        let mut j = job(size, &[], 100.0);
        let stop = j.block([10.0, 8.0, 15.0], spot(48.0, 0.0, 0.0, 0.0));
        let y = if size == FIXED { HALF } else { 0.0 };
        let up = MoveFixture::new(&j.world, &j.vise, spot(0.0, y, 4.0, 0.0)).expect("the vise goes up");
        j.h.execute(&j.world, up);
        let hold = j.in_the_bed(&stop, 4.0, size);
        assert!(hold.seats(), "{size}: {hold:?}");
        let seat = SeatFixture::new(&j.world, &j.vise).unwrap_or_else(|e| panic!("{size}: {e}"));
        j.h.execute(&j.world, seat);
        j.clear(&format!("{size}, the vise is down"));
    }
}

/// The rule does not ask what the vise holds: a second vise with no stock in it and a vise that
/// is tilted are read in the same way.
#[test]
fn a_block_in_the_bed_of_a_spare_or_a_tilted_vise_is_held() {
    for tilt in [0.0, 20.0_f64] {
        for up in [0.0, -5.0] {
            let case = format!("tilted by {tilt}, {up}");
            let mut j = job(CENTRED, &[], 100.0);
            let at = Location { rot: quat_from_axis_angle(0, tilt.to_radians()), ..spot(400.0, 0.0, 0.0, 0.0) };
            let cmd = InsertVise::new(&j.world, &j.p, None, VisePlacement::At(at)).expect("the second vise");
            let spare = cmd.name().to_owned();
            j.h.execute(&j.world, cmd);
            // Along its own up axis.
            let (sin, cos) = tilt.to_radians().sin_cos();
            let mut to = at;
            (to.pos.y, to.pos.z) = (to.pos.y - up * sin, to.pos.z + up * cos);
            let block = j.block([10.0, 8.0, 15.0], to);
            let holds: Vec<Finding> = j.found().into_iter().filter(|f| f.level == Level::Hold).collect();
            if up == 0.0 {
                assert!(holds.is_empty(), "{case}: {holds:?}");
            } else {
                let words = format!("the block '{block}' stands 5.000 mm in the bed of the vise");
                assert!(holds.len() == 1 && holds[0].fixture == spare && holds[0].what == words, "{case}: {holds:?}");
                assert!(j.hole().expect_err(&case).contains(&words), "{case}");
            }
        }
    }
}

/// A grip step lifts the part off the floor: the frame of the vise is on the step, and a stop
/// on the floor under it is right.
#[test]
fn the_floor_under_a_grip_step_is_the_floor() {
    for (up, deep) in [(0.0, None), (-5.0, Some(5.0))] {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: 15.0 }, Location::default()).expect("stock"));
        let mut p = vise::size(CENTRED).expect(CENTRED).half_open().with_opening(44.0);
        let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("a self-centering vise") };
        (sc.grip_depth, sc.grip_width) = (3.0, 3.0);
        let floor = p.seat_height();
        let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(Location::default())).expect("vise");
        let vise = cmd.name().to_owned();
        h.execute(&world, cmd);
        let mut j = Job { world, h, vise, p };
        let at = Location { pos: Point3::new(48.0, 0.0, up - floor), ..Default::default() };
        let stop = j.block([10.0, 8.0, 10.0], at);
        j.is(&stop, deep, "the floor under the step");
    }
}

/// Each soft jaw is read by its own range along the vise (#9721, comments 5088469726 and
/// 8193583165): a turned block past the end of the soft jaw is clear of it, and one that
/// reaches it is held with its true depth. The last two are the jobs of the reviews that a
/// joined range held for nothing.
#[test]
fn each_soft_jaw_is_read_by_its_own_range_along_the_vise() {
    let two: &[f64] = &[1.0, -1.0];
    for (size, wide, block, x, y, deg, deep) in [
        (CENTRED, 60.0, [30.0, 8.0, 15.0], 42.0, 16.0, 45.0, None),
        (CENTRED, 60.0, [30.0, 8.0, 15.0], 28.0, 20.0, 45.0, Some("5.657")),
        (CENTRED, 100.0, [30.0, 8.0, 15.0], 57.0, 15.0, 45.0, None),
        (CENTRED, 125.0, [40.0, 6.0, 25.0], 68.758, 8.691, 45.0, None),
        (FIXED, 125.0, [25.4, 50.8, 60.0], -87.615, 9.188, 57.54, None),
    ] {
        let case = format!("{size}, soft jaws {wide}, {block:?} at {x} {y}");
        let mut j = job(size, two, wide);
        let name = j.block(block, spot(x, y, 0.0, deg));
        if let Some(deep) = deep {
            let found = j.found();
            let words = format!("the block '{name}' stands {deep} mm in the soft jaw");
            assert!(found.len() == 1 && found[0].level == Level::Hold && found[0].what.contains(&words), "{case}: {found:?}");
            assert!(j.hole().is_err(), "{case}");
        } else {
            j.clear(&case);
            j.posts(&case);
        }
    }
}
