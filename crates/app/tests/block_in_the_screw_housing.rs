//! A block that is drawn in the screw housing of a vise holds the post (#10034, the audit of
//! #9721). No block can stand in that steel: on the machine it stands on the housing or
//! beside it, at another place than the program knows. A block that only touches the housing,
//! or stands no more than a film in it, posts the same program. Each built-in vise with a
//! housing, turned by 0, 90 and 180 degrees.
//! Provenance: our own fixtures over plain vise practice and the profile of `vise::mesh`.
//! Gate map: covers app::seat_check, app::accessory, app::vise, app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, InsertAccessory, InsertVise, SetStock, VisePlacement};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle, quat_mul, quat_rotate_point};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams, ViseStyle};
use camcraft_app::world::new_world;

/// The stock: 44 x 44 x 15 on Z0, 15 over the floor of the vise, on a block in the middle.
const TALL: f64 = 15.0;
const UNDER: f64 = 15.0;
const HALF: f64 = 22.0;

struct Job {
    world: World,
    h: History,
    vise: String,
    p: ViseParams,
    /// The vise turned about Z, in degrees.
    turn: f64,
}

/// Every built-in vise that has a screw housing.
fn housed() -> Vec<&'static str> {
    let sizes: Vec<_> = vise::presets().filter(|s| s.housing_length > 0.0 && s.housing_height > 0.0).map(|s| s.label).collect();
    assert!(sizes.len() >= 10, "the built-in vises with a housing: {sizes:?}");
    sizes
}

/// The vise `size` round the stock, turned by `turn` degrees about Z through the middle of the
/// stock, on a block of 8 x 8 x 15 in the middle.
fn job(size: &str, turn: f64) -> Job {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 2.0 * HALF, dy: 2.0 * HALF, dz: TALL }, Location::default()).expect("stock"));
    let p = vise::size(size).expect(size).half_open().with_opening(2.0 * HALF);
    assert!(matches!(p.style, ViseStyle::Standard), "{size}");
    let rot = quat_from_axis_angle(2, turn.to_radians());
    let at = Location { pos: quat_rotate_point(rot, Point3::new(0.0, HALF, -UNDER)), rot };
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(at)).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let mut j = Job { world, h, vise, p, turn };
    j.block([8.0, 8.0, UNDER], Location { pos: Point3::new(0.0, 0.0, -UNDER), ..Default::default() });
    j
}

impl Job {
    fn block(&mut self, [length, width, height]: [f64; 3], at: Location) -> String {
        let what = Accessory::Block { length, width, height };
        let cmd = InsertAccessory::new(&self.world, &what, None, AccessoryPlacement::At(at)).expect("block");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    /// A block of `sizes` with the middle of its underside at `(x, y, z)` in the frame of the
    /// vise, turned by `deg` about Z in that frame.
    fn block_in_frame(&mut self, sizes: [f64; 3], (x, y, z): (f64, f64, f64), deg: f64) -> String {
        let rot = quat_from_axis_angle(2, self.turn.to_radians());
        let frame = Location { pos: quat_rotate_point(rot, Point3::new(0.0, HALF, -UNDER)), rot };
        let q = quat_rotate_point(frame.rot, Point3::new(x, y, z));
        let pos = Point3::new(q.x + frame.pos.x, q.y + frame.pos.y, q.z + frame.pos.z);
        self.block(sizes, Location { pos, rot: quat_mul(frame.rot, quat_from_axis_angle(2, deg.to_radians())) })
    }

    /// The screw housing in the frame of the vise: along its back face (the side of the bed),
    /// its front end and its top.
    fn housing(&self) -> (f64, f64, f64) {
        let front = self.p.jaw_body_depth - self.p.length;
        (front + self.p.housing_length, front, self.p.housing_height)
    }

    fn found(&self) -> Vec<Finding> {
        seat_check::findings(&self.world)
    }

    /// The hold on the block `name`, `deep` in the housing: it is there, and the only finding.
    fn in_the_housing(&self, name: &str, deep: f64, case: &str) -> Finding {
        let mut found = self.found();
        let words = format!("the block '{name}' stands {deep:.3} mm in the screw housing of the vise");
        assert!(
            found.len() == 1 && found[0].level == Level::Hold && found[0].fixture == self.vise && found[0].what.contains(&words),
            "{case}: {words}: {found:?}"
        );
        found.remove(0)
    }

    fn clear(&self, case: &str) {
        assert!(self.found().is_empty(), "{case}: {:?}", self.found());
    }

    /// The post of a 6 mm hole through the stock, clear of each jaw.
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
            holes: vec![Hole { xy: Point2::new(12.0, 12.0), radius: 3.0, entry_z: TALL, floor_z: 0.0, through: true, stepped: false }],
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

const TURNS: [f64; 3] = [0.0, 90.0, 180.0];

/// A stop of 10 x 8 x 15 on the top of the housing, sunk into it by `sunk`: 5 mm in it is held
/// with that depth, and the post names the block. On the top, or a film in it, it posts.
#[test]
fn a_block_sunk_into_the_top_of_the_housing_is_held() {
    for size in housed() {
        for turn in TURNS {
            for (sunk, deep) in [(0.0, None), (0.01, None), (0.5, Some(0.5)), (5.0, Some(5.0))] {
                let case = format!("{size}, turned {turn}, {sunk} in the top of the housing");
                let mut j = job(size, turn);
                let (back, front, top) = j.housing();
                let stop = j.block_in_frame([10.0, 8.0, 15.0], (0.0, 0.5 * (back + front), top - sunk), 0.0);
                match deep {
                    None => {
                        j.clear(&case);
                        j.posts(&case);
                    }
                    Some(deep) => {
                        let hold = j.in_the_housing(&stop, deep, &case);
                        assert_eq!(hold.refusal.as_deref(), Some("take the block out of the screw housing of the vise"), "{case}");
                        assert!(!hold.seats() && hold.hang.is_none(), "{case}: {hold:?}");
                        let why = j.hole().expect_err(&case);
                        assert!(why.contains(&stop) && why.contains("screw housing"), "{case}: {why}");
                    }
                }
            }
        }
    }
}

/// A stop on the floor at the back face of the housing, the end of the vise where a stop
/// stands in the shop: against it, or a film in it, it posts. 5 mm in it is held with that
/// depth, also turned by 30 degrees on the floor.
#[test]
fn a_stop_at_the_back_face_of_the_housing_is_held_only_in_it() {
    for size in housed() {
        for turn in TURNS {
            for (into, deep) in [(0.0, None), (0.01, None), (5.0, Some(5.0))] {
                let case = format!("{size}, turned {turn}, {into} into the back face");
                let mut j = job(size, turn);
                let (back, _, _) = j.housing();
                let stop = j.block_in_frame([10.0, 8.0, 15.0], (0.0, back + 4.0 - into, 0.0), 0.0);
                match deep {
                    None => {
                        j.clear(&case);
                        j.posts(&case);
                    }
                    Some(deep) => {
                        drop(j.in_the_housing(&stop, deep, &case));
                        assert!(j.hole().expect_err(&case).contains(&stop), "{case}");
                    }
                }
            }
            // Turned by 30 degrees: its nearest corner is 5 mm in.
            let case = format!("{size}, turned {turn}, a turned stop 5 mm into the back face");
            let mut j = job(size, turn);
            let (back, _, _) = j.housing();
            let (sin, cos) = 30.0_f64.to_radians().sin_cos();
            let reach = 5.0 * sin + 4.0 * cos;
            let stop = j.block_in_frame([10.0, 8.0, 15.0], (0.0, back + reach - 5.0, 0.0), 30.0);
            drop(j.in_the_housing(&stop, 5.0, &case));
        }
    }
}

/// Usual stops at the end of the vise give no new finding: on the floor beside the housing, on
/// its top, and off the front end of the vise against it.
#[test]
fn usual_stops_at_the_end_of_the_vise_give_no_hold() {
    for size in housed() {
        for turn in TURNS {
            let case = format!("{size}, turned {turn}");
            let mut j = job(size, turn);
            let (back, front, top) = j.housing();
            let half = 0.5 * j.p.width;
            j.block_in_frame([10.0, 8.0, 15.0], (0.0, back + 10.0, 0.0), 0.0);
            j.block_in_frame([10.0, 8.0, 15.0], (half - 5.0, 0.5 * (back + front), top), 90.0);
            j.block_in_frame([10.0, 8.0, 15.0], (0.0, front - 4.0, 0.0), 0.0);
            j.clear(&case);
            j.posts(&case);
        }
    }
}
