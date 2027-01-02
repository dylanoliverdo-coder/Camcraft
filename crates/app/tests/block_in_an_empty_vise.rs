//! A block that is drawn in a jaw of a vise with no stock in it holds the post (#10009). On
//! the machine it stands against the jaw, nearer to the cut than it is drawn, and the cutter
//! goes into it. A block that touches the jaw, or stands on the floor between the jaws, gives
//! no hold.
//! Provenance: our own fixtures over plain vise practice; the jobs are those of the reviews of
//! #9721.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip, app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{
    AccessoryPlacement, ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, InsertAccessory, InsertVise, SetSetupStockSource,
    SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle, transform_point};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams, ViseStyle};
use camcraft_app::world::new_world;

#[path = "block_in_an_empty_vise/soft_jaw_alone.rs"]
mod soft_jaw_alone;

const CENTRED: &str = "125 mm self-centering";
const STRIKES: &str = "strikes a fixture";
const ADVICE: &str = "stand the block between the jaws";

fn spot(x: f64, y: f64, z: f64, deg: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: quat_from_axis_angle(2, deg.to_radians()) }
}

fn sized(size: &str, opening: f64) -> ViseParams {
    vise::size(size).expect(size).half_open().with_opening(opening)
}

struct Job {
    world: World,
    h: History,
    /// The lowest face of the stock, and its top.
    low: f64,
    top: f64,
    /// The vise with the block in its jaw: the one with no stock in it, where there are two.
    empty: String,
    /// The setup of the fixtures, where the document declares one.
    setup: Option<&'static str>,
}

impl Job {
    /// The stock `[dx, dy, dz]` with the middle of its lowest face at `at`.
    fn new([dx, dy, dz]: [f64; 3], at: Location) -> Self {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, at).expect("stock"));
        Job { world, h, low: at.pos.z, top: at.pos.z + dz, empty: String::new(), setup: None }
    }

    fn vise(&mut self, p: &ViseParams, at: Location) -> String {
        let cmd = InsertVise::new(&self.world, p, self.setup, VisePlacement::At(at)).expect("vise");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn insert(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, self.setup, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn block(&mut self, [length, width, height]: [f64; 3], at: Location) -> String {
        self.insert(&Accessory::Block { length, width, height }, at)
    }

    fn holds(&self) -> Vec<Finding> {
        seat_check::findings(&self.world).into_iter().filter(|f| f.level == Level::Hold).collect()
    }

    /// The post of a 6 mm hole through the stock at `x`, `y`.
    fn hole(&mut self, x: f64, y: f64) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(self.top + 60.0),
            retract_z: Some(Height::fixed(self.top + 4.0)),
            top_z: Height::fixed(self.top),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: self.top, floor_z: self.low, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }

    /// One hold, on the empty vise: the block `name` stands `deep` in `whose`.
    fn held(&self, name: &str, deep: f64, whose: &str, case: &str) -> Finding {
        let mut holds = self.holds();
        let words = format!("the block '{name}' stands {deep:.3} mm in {whose}");
        assert!(holds.len() == 1 && holds[0].fixture == self.empty && holds[0].what.contains(&words), "{case}: {words}: {holds:?}");
        let f = holds.remove(0);
        assert_eq!(f.refusal.as_deref(), Some(ADVICE), "{case}");
        assert!(!f.seats() && f.hang.is_none(), "{case}: {f:?}");
        f
    }

    /// Held as [`Self::held`], and the post of the hole at `x`, `y` says so.
    fn does_not_post(&mut self, name: &str, deep: f64, whose: &str, (x, y): (f64, f64), case: &str) {
        let f = self.held(name, deep, whose, case);
        let why = self.hole(x, y).expect_err(case);
        assert!(why.contains(&f.what), "{case}: {why}");
    }

    /// No hold, and the hole at `x`, `y` posts.
    fn posts(&mut self, (x, y): (f64, f64), case: &str) {
        assert!(self.holds().is_empty(), "{case}: {:?}", self.holds());
        let program = self.hole(x, y).unwrap_or_else(|why| panic!("{case}: refused: {why}"));
        assert!(program.contains("M30"), "{case}");
    }

    /// No hold, and the hole at `x`, `y` is refused: the cutter goes into the block.
    fn strikes(&mut self, (x, y): (f64, f64), case: &str) {
        assert!(self.holds().is_empty(), "{case}: {:?}", self.holds());
        let why = self.hole(x, y).expect_err(case);
        assert!(why.contains(STRIKES), "{case}: {why}");
    }
}

/// Two vises side by side: the first holds the stock on a block, the second is empty, with its
/// jaw faces at Y22 and Y-22. `soft`: these are the faces of two soft jaws in it.
fn two_vises(soft: bool) -> Job {
    let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
    j.vise(&sized(CENTRED, 44.0), Location::default());
    j.block([40.0, 40.0, 8.0], Location::default());
    j.empty = j.vise(&sized(CENTRED, if soft { 84.0 } else { 44.0 }), spot(128.5, 0.0, 0.0, 0.0));
    if soft {
        for (y, deg) in [(22.0, 0.0), (-22.0, 180.0)] {
            j.insert(&Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() }, spot(128.5, y, 0.0, deg));
        }
    }
    j
}

/// The stop of [`two_vises`]: 20 x 20 x 20, `into` the jaw on the side `side`.
fn stop(j: &mut Job, side: f64, into: f64, up: f64) -> String {
    j.block([20.0, 20.0, 20.0], spot(75.5, side * (12.0 + into), up, 0.0))
}

/// Over the stop where it can stand, clear of it where it is drawn 11 mm in the jaw; and far
/// from it.
const NEAR: (f64, f64) = (63.5, 5.0);
const AWAY: (f64, f64) = (-40.0, 0.0);

/// Job 1: against the jaw the drill strikes the stop. Drawn in the jaw the same stop is clear
/// of the drill in the model only.
#[test]
fn a_stop_in_the_jaw_of_the_empty_vise_does_not_post() {
    for side in [1.0, -1.0] {
        let near = (NEAR.0, side * NEAR.1);
        let mut j = two_vises(false);
        stop(&mut j, side, 0.0, 0.0);
        j.strikes(near, &format!("side {side}, against the jaw"));
        for into in [0.5, 11.0] {
            let mut j = two_vises(false);
            let name = stop(&mut j, side, into, 0.0);
            j.does_not_post(&name, into, "a jaw", near, &format!("side {side}, {into} in the jaw"));
        }
    }
}

/// The same with two soft jaws in the empty vise.
#[test]
fn a_stop_in_a_soft_jaw_of_the_empty_vise_does_not_post() {
    for side in [1.0, -1.0] {
        let near = (NEAR.0, side * NEAR.1);
        let mut j = two_vises(true);
        stop(&mut j, side, 0.0, 0.0);
        j.strikes(near, &format!("side {side}, against the soft jaw"));
        for into in [0.5, 11.0] {
            let mut j = two_vises(true);
            let name = stop(&mut j, side, into, 0.0);
            j.does_not_post(&name, into, "the soft jaw '", near, &format!("side {side}, {into} in the soft jaw"));
        }
    }
}

/// Where the stop can stand it gives no hold: against a jaw, on the floor between the jaws, on
/// the top of a jaw and behind it.
#[test]
fn a_stop_that_is_clear_of_the_jaws_posts() {
    for soft in [false, true] {
        for (side, into) in [(1.0, 0.0), (-1.0, 0.0), (1.0, 0.01), (1.0, -12.0)] {
            let mut j = two_vises(soft);
            stop(&mut j, side, into, 0.0);
            j.posts(AWAY, &format!("soft jaws {soft}, side {side}, {into}"));
        }
    }
    let p = sized(CENTRED, 44.0);
    for (what, y, z) in [("on the top", 32.0, p.jaw_height), ("behind", 32.0 + p.jaw_body_depth, 0.0)] {
        let mut j = two_vises(false);
        j.block([20.0, 20.0, 8.0], spot(110.0, y, z, 0.0));
        j.posts(AWAY, what);
    }
}

/// In the jaw and in the bed at the same time: one hold has the two.
#[test]
fn a_stop_in_the_jaw_and_in_the_bed_has_the_two_words() {
    let mut j = two_vises(false);
    let name = stop(&mut j, 1.0, 11.0, -5.0);
    let f = j.held(&name, 11.0, "a jaw", "in both");
    assert!(f.what.contains(&format!("the block '{name}' stands 5.000 mm in the bed of the vise")), "{f:?}");
    assert!(j.hole(NEAR.0, NEAR.1).is_err());
}

/// Job 2: the part lies on a block, and the vise beside it is empty.
#[test]
fn a_stop_in_each_empty_vise_beside_a_part_on_a_block_does_not_post() {
    for size in [CENTRED, "125 mm", "6 in"] {
        for into in [0.0, 11.0] {
            let case = format!("{size}, {into} in the jaw");
            let mut j = Job::new([60.0, 44.0, 15.0], Location::default());
            j.block([40.0, 40.0, 20.0], spot(0.0, 0.0, -20.0, 0.0));
            let p = sized(size, 44.0);
            // The frame of a vise with a fixed jaw is at that jaw, else in the middle.
            let y = if matches!(p.style, ViseStyle::Standard) { 22.0 } else { 0.0 };
            j.empty = j.vise(&p, spot(32.0 + 0.5 * p.width, y, -20.0, 0.0));
            let name = j.block([20.0, 20.0, 25.0], spot(41.0, 12.0 + into, -20.0, 0.0));
            if into == 0.0 {
                j.strikes((29.0, 5.0), &case);
            } else {
                j.does_not_post(&name, into, "a jaw", (29.0, 5.0), &case);
            }
        }
    }
}

/// Job 3: a long block comes out of the empty vise and goes under the part. With the grip step
/// it is wholly in the steel under the step.
#[test]
fn a_long_block_that_comes_out_of_the_empty_vise_does_not_post() {
    for step in [false, true] {
        for into in [0.0, 11.0] {
            let case = format!("grip step {step}, {into} in the jaw");
            let mut j = Job::new([110.0, 44.0, 15.0], spot(15.0, 0.0, 10.0, 0.0));
            let mut narrow = vise::size(CENTRED).expect(CENTRED).half_open();
            (narrow.width, narrow.jaw_width) = (80.0, 80.0);
            j.vise(&narrow.with_opening(44.0), Location::default());
            j.insert(&Accessory::Parallels { height: 10.0, thickness: 6.0, length: 60.0, spacing: 26.0 }, Location::default());
            let mut p = sized(CENTRED, if step { 96.0 } else { 90.0 });
            if step {
                let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("a self-centering vise") };
                (sc.grip_depth, sc.grip_width) = (3.0, 3.0);
            }
            j.empty = j.vise(&p, spot(140.0, 0.0, p.seat_height(), 0.0));
            let name = j.block([60.0, 35.0, 9.0], spot(75.0, 27.5 + into, 0.0, 0.0));
            if into == 0.0 {
                j.strikes((55.0, 17.0), &case);
            } else {
                j.does_not_post(&name, into, "a jaw", (55.0, 17.0), &case);
            }
        }
    }
}

/// The place of the empty vise changes nothing: turned, tilted and upside down it has the same
/// answers, with plain jaws and with soft jaws.
#[test]
fn a_turned_or_a_tilted_vise_has_the_same_rule() {
    for (axis, deg) in [(2, 0.0), (2, 30.0), (2, 90.0), (0, 0.5), (0, 20.0), (1, 35.0), (0, 180.0_f64)] {
        for soft in [false, true] {
            for into in [0.0, 0.5, 11.0] {
                let case = format!("{deg} about {axis}, soft jaws {soft}, {into} in the jaw");
                let mut j = Job::new([60.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
                j.vise(&sized(CENTRED, 44.0), Location::default());
                j.block([40.0, 40.0, 8.0], Location::default());
                let at = Location { pos: Point3::new(500.0, 40.0, 10.0), rot: quat_from_axis_angle(axis, deg.to_radians()) };
                // `x` along the jaws and `y` across them from the middle of that vise.
                let on = |x: f64, y: f64| Location { pos: transform_point(Point3::new(x, y, 0.0), at.pos, at.rot), rot: at.rot };
                j.empty = j.vise(&sized(CENTRED, if soft { 84.0 } else { 44.0 }), at);
                if soft {
                    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
                    j.insert(&jaw, on(0.0, 22.0));
                }
                let name = j.block([20.0, 20.0, 20.0], on(-53.0, 12.0 + into));
                if into == 0.0 {
                    assert!(j.holds().is_empty(), "{case}: {:?}", j.holds());
                } else {
                    j.held(&name, into, if soft { "the soft jaw '" } else { "a jaw" }, &case);
                }
            }
        }
    }
}

/// A vise on its side that holds the stock is not judged for its seat, and its blocks are read
/// too (the audit of #9721, finding A). Its jaws go up along X, and the stop is under the hole.
#[test]
fn a_stop_in_the_jaw_of_a_tilted_vise_with_the_stock_does_not_post() {
    let on_its_side = |y: f64, z: f64| Location { pos: Point3::new(0.0, y, z), rot: quat_from_axis_angle(1, 90.0_f64.to_radians()) };
    for into in [0.0, 11.0] {
        let case = format!("on its side, {into} in the jaw");
        let mut j = Job::new([14.0, 50.0, 14.0], spot(15.0, 0.0, 0.0, 0.0));
        j.empty = j.vise(&sized(CENTRED, 50.0), on_its_side(0.0, -55.0));
        let name = j.block([20.0, 20.0, 14.0], on_its_side(15.0 + into, -10.5));
        if into == 0.0 {
            j.strikes((14.0, 8.0), &case);
        } else {
            j.does_not_post(&name, into, "a jaw", (14.0, 8.0), &case);
        }
    }
}

/// With no stock at all in the document no seat is judged, and the block is still held.
#[test]
fn a_block_in_a_jaw_with_no_stock_to_read_is_held() {
    for into in [0.0, 11.0] {
        let mut j = Job { world: new_world(), h: History::default(), low: 0.0, top: 0.0, empty: String::new(), setup: None };
        j.empty = j.vise(&sized(CENTRED, 44.0), Location::default());
        let name = j.block([20.0, 20.0, 20.0], spot(0.0, 12.0 + into, 0.0, 0.0));
        if into == 0.0 {
            assert!(j.holds().is_empty(), "{:?}", j.holds());
        } else {
            j.held(&name, into, "a jaw", "no stock");
        }
    }
}

/// Beside a stock that comes from the setup before, a vise that stands too low has a hold with a
/// seat that lifts it to the stock. With a block in its jaw the hold has the two, and no seat:
/// the vise would go up into the block.
#[test]
fn no_seat_is_offered_to_an_empty_vise_with_a_block_in_its_jaw() {
    for low in [5.0, 25.0] {
        for block in [false, true] {
            let case = format!("{low} under the stock, a block {block}");
            let world = new_world();
            let mut h = History::default();
            h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
            h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried"));
            h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: 15.0 }, Location::default()).expect("stock"));
            h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
            let mut j = Job { world, h, low: 0.0, top: 15.0, empty: String::new(), setup: Some("Setup2") };
            j.empty = j.vise(&sized(CENTRED, 44.0), spot(200.0, 0.0, -low, 0.0));
            if block {
                let name = j.block([20.0, 20.0, 20.0], spot(147.0, 23.0, -low, 0.0));
                let f = j.held(&name, 11.0, "a jaw", &case);
                assert!(f.what.contains("no stock stands between its jaws") && f.steps.is_empty(), "{case}: {f:?}");
            } else {
                let holds = j.holds();
                assert!(holds.len() == 1 && holds[0].seats(), "{case}: {holds:?}");
            }
        }
    }
}

/// A vise that holds the stock names its block one time, as before.
#[test]
fn the_vise_that_holds_the_stock_names_the_block_one_time() {
    for side in [1.0, -1.0] {
        let mut j = Job::new([60.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
        j.empty = j.vise(&sized(CENTRED, 44.0), Location::default());
        j.block([40.0, 40.0, 8.0], Location::default());
        let name = j.block([20.0, 20.0, 20.0], spot(48.0, side * 23.0, 0.0, 0.0));
        let f = j.held(&name, 11.0, "a jaw", "the vise with the stock");
        assert_eq!(f.what.matches(&format!("'{name}'")).count(), 1, "{f:?}");
    }
}
