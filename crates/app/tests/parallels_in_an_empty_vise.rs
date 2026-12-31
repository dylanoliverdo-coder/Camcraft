//! Parallels with a bar that is drawn in a jaw of a vise with no stock in it hold the post
//! (#10057). On the machine that bar stands against the jaw, nearer to the cut than it is
//! drawn, and the cutter goes into it. Each bar is read on its own: a bar that touches the jaw,
//! or that stands clear of its steel, gives no hold. Here too: a pair in the bed under the
//! floor of a vise (#10061, `bed`). It stands on the floor there, higher than it is drawn.
//! Provenance: our own fixtures over plain vise practice; the job is that of the review of
//! #10053.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip, app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, InsertAccessory, InsertVise, SetStock, VisePlacement};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_axis_angle, transform_point};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Finding, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise::{self, ViseParams, ViseStyle};
use camcraft_app::vise_grip;
use camcraft_app::world::new_world;

#[path = "parallels_in_an_empty_vise/bed.rs"]
mod bed;

const CENTRED: &str = "125 mm self-centering";
const ADVICE: &str = "stand the parallels between the jaws, along them";
const BED: &str = "the bed of the vise";
const BED_ADVICE: &str = "lift the parallels out of the bed of the vise";
/// Two bars of 20 x 10 x 20 with 24 between them: 44 over both, as the opening of the vise.
const PAIR: Accessory = Accessory::Parallels { height: 20.0, thickness: 10.0, length: 20.0, spacing: 24.0 };
/// Over a bar where it can stand, clear of it where the pair is drawn 11 mm in the jaw; and far
/// from it.
const NEAR: (f64, f64) = (63.5, 17.0);
const AWAY: (f64, f64) = (-40.0, 0.0);

fn spot(x: f64, y: f64, z: f64, deg: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: quat_from_axis_angle(2, deg.to_radians()) }
}

fn sized(opening: f64) -> ViseParams {
    vise::size(CENTRED).expect(CENTRED).half_open().with_opening(opening)
}

/// A pair with bars of 20 x `thickness` x 20.
fn pair(thickness: f64, spacing: f64) -> Accessory {
    Accessory::Parallels { height: 20.0, thickness, length: 20.0, spacing }
}

struct Job {
    world: World,
    h: History,
    /// The vise with no stock in it.
    empty: String,
}

impl Job {
    /// The stock, 15 high with its lowest face at `low`, and nothing else.
    fn bare(dx: f64, low: f64) -> Self {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy: 44.0, dz: 15.0 }, spot(0.0, 0.0, low, 0.0)).expect("stock"));
        Job { world, h, empty: String::new() }
    }

    /// The stock with its lowest face at Z8, on a block in a vise at the origin.
    fn new(dx: f64) -> Self {
        let mut j = Self::bare(dx, 8.0);
        j.vise(&sized(44.0), Location::default());
        j.insert(&Accessory::Block { length: 40.0, width: 40.0, height: 8.0 }, Location::default());
        j
    }

    fn vise(&mut self, p: &ViseParams, at: Location) -> String {
        let cmd = InsertVise::new(&self.world, p, None, VisePlacement::At(at)).expect("vise");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn insert(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, None, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn holds(&self) -> Vec<Finding> {
        seat_check::findings(&self.world).into_iter().filter(|f| f.level == Level::Hold).collect()
    }

    /// The post of a 6 mm hole through the stock at `x`, `y`.
    fn hole(&mut self, (x, y): (f64, f64)) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(83.0),
            retract_z: Some(Height::fixed(27.0)),
            top_z: Height::fixed(23.0),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: 23.0, floor_z: 8.0, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }

    /// One hold, on the empty vise: the pair `name` stands `deep` in `whose`, said one time.
    fn held(&self, name: &str, deep: f64, whose: &str, case: &str) -> Finding {
        let mut holds = self.holds();
        let words = format!("the parallels '{name}' stand {deep:.3} mm in {whose}");
        assert!(holds.len() == 1 && holds[0].fixture == self.empty && holds[0].what.contains(&words), "{case}: {words}: {holds:?}");
        let f = holds.remove(0);
        assert_eq!(f.what.matches(&format!("'{name}'")).count(), 1, "{case}: {f:?}");
        assert_eq!(f.refusal.as_deref(), Some(if whose == BED { BED_ADVICE } else { ADVICE }), "{case}");
        assert!(!f.seats() && f.hang.is_none(), "{case}: {f:?}");
        f
    }

    /// Held as [`Self::held`], and the post of the hole at `at` says so.
    fn does_not_post(&mut self, name: &str, deep: f64, whose: &str, at: (f64, f64), case: &str) {
        let f = self.held(name, deep, whose, case);
        let why = self.hole(at).expect_err(case);
        assert!(why.contains(&f.what), "{case}: {why}");
    }

    /// No hold, and the hole at `at` posts.
    fn posts(&mut self, at: (f64, f64), case: &str) {
        assert!(self.holds().is_empty(), "{case}: {:?}", self.holds());
        let program = self.hole(at).unwrap_or_else(|why| panic!("{case}: refused: {why}"));
        assert!(program.contains("M30"), "{case}");
    }

    /// No hold, and the hole at `at` is refused: the cutter goes into a bar.
    fn strikes(&mut self, at: (f64, f64), case: &str) {
        assert!(self.holds().is_empty(), "{case}: {:?}", self.holds());
        let why = self.hole(at).expect_err(case);
        assert!(why.contains("strikes a fixture"), "{case}: {why}");
    }
}

/// The job of the issue: the empty vise is beside the one with the stock, with its jaw faces at
/// Y22 and Y-22. `soft`: these are the faces of two soft jaws in it.
fn two_vises(soft: bool) -> Job {
    let mut j = Job::new(130.0);
    j.empty = j.vise(&sized(if soft { 84.0 } else { 44.0 }), spot(128.5, 0.0, 0.0, 0.0));
    if soft {
        for (y, deg) in [(22.0, 0.0), (-22.0, 180.0)] {
            j.insert(&Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() }, spot(128.5, y, 0.0, deg));
        }
    }
    j
}

fn jaw_word(soft: bool) -> &'static str {
    if soft { "the soft jaw '" } else { "a jaw" }
}

/// Against the jaws the drill strikes a bar. Drawn in a jaw the same pair is clear of the drill
/// in the model only.
fn does_not_post_in_a_jaw(soft: bool) {
    for side in [1.0, -1.0] {
        let near = (NEAR.0, side * NEAR.1);
        let mut j = two_vises(soft);
        j.insert(&PAIR, spot(75.5, 0.0, 0.0, 0.0));
        j.strikes(near, &format!("side {side}, against the jaws"));
        for into in [0.5, 11.0] {
            let mut j = two_vises(soft);
            let name = j.insert(&PAIR, spot(75.5, side * into, 0.0, 0.0));
            j.does_not_post(&name, into, jaw_word(soft), near, &format!("side {side}, {into} in the jaw"));
        }
    }
}

#[test]
fn a_pair_in_the_jaw_of_the_empty_vise_does_not_post() {
    does_not_post_in_a_jaw(false);
}

#[test]
fn a_pair_in_a_soft_jaw_of_the_empty_vise_does_not_post() {
    does_not_post_in_a_jaw(true);
}

/// The two bars are in the steel of one jaw, with nothing of the pair over the opening.
#[test]
fn a_pair_that_is_wholly_in_one_jaw_does_not_post() {
    for side in [1.0, -1.0] {
        let mut j = two_vises(false);
        let name = j.insert(&pair(5.0, 10.0), spot(75.5, side * 33.0, 0.0, 0.0));
        // The far side of the outer bar is at Y43, and the face of the jaw at Y22.
        j.does_not_post(&name, 21.0, "a jaw", (NEAR.0, side * NEAR.1), &format!("side {side}"));
    }
}

/// A pair that is too wide for the opening has a bar in each jaw: the deeper one is said.
#[test]
fn a_pair_with_a_bar_in_each_jaw_says_the_deeper_one() {
    for soft in [false, true] {
        for side in [1.0, -1.0] {
            let mut j = two_vises(soft);
            let name = j.insert(&pair(10.0, 30.0), spot(75.5, side, 0.0, 0.0));
            j.held(&name, 4.0, jaw_word(soft), &format!("soft jaws {soft}, side {side}"));
        }
    }
}

/// Where the bars can stand they give no hold: along the jaws or across them, on the floor, on
/// the top of the jaws, and with a bar behind each jaw.
#[test]
fn a_pair_that_is_clear_of_the_jaws_posts() {
    let p = sized(44.0);
    let rows = [
        ("against the jaws", PAIR, spot(75.5, 0.0, 0.0, 0.0)),
        ("a touch", PAIR, spot(75.5, 0.01, 0.0, 0.0)),
        ("short bars across", pair(5.0, 10.0), spot(80.0, 0.0, 0.0, 90.0)),
        ("on the jaws", PAIR, spot(110.0, 11.0, p.jaw_height, 0.0)),
        ("behind the jaws", pair(5.0, 44.0 + 2.0 * p.jaw_body_depth), spot(110.0, 0.0, 0.0, 0.0)),
    ];
    for (case, what, at) in rows {
        let mut j = two_vises(false);
        j.insert(&what, at);
        j.posts(AWAY, case);
    }
}

/// The place of the empty vise changes nothing: turned, tilted and upside down it has the same
/// answers, with plain jaws and with soft jaws.
#[test]
fn a_turned_or_a_tilted_vise_has_the_same_rule_for_a_pair() {
    for (axis, deg) in [(2, 0.0), (2, 30.0), (2, 90.0), (0, 0.5), (0, 20.0), (1, 35.0), (0, 180.0_f64)] {
        for soft in [false, true] {
            for (into, under) in [(0.0, 0.0), (0.5, 0.0), (11.0, 0.0), (0.0, 5.0)] {
                let case = format!("{deg} about {axis}, soft jaws {soft}, {into} in the jaw, {under} in the bed");
                let mut j = Job::new(60.0);
                let at = Location { pos: Point3::new(500.0, 40.0, 10.0), rot: quat_from_axis_angle(axis, deg.to_radians()) };
                // `x` along the jaws and `y` across them from the middle of that vise, `z` over its floor.
                let on = |x: f64, y: f64, z: f64| Location { pos: transform_point(Point3::new(x, y, z), at.pos, at.rot), rot: at.rot };
                j.empty = j.vise(&sized(if soft { 84.0 } else { 44.0 }), at);
                if soft {
                    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
                    j.insert(&jaw, on(0.0, 22.0, 0.0));
                }
                let name = j.insert(&PAIR, on(-53.0, into, -under));
                if under > 0.0 {
                    j.held(&name, under, BED, &case);
                } else if into == 0.0 {
                    assert!(j.holds().is_empty(), "{case}: {:?}", j.holds());
                } else {
                    j.held(&name, into, jaw_word(soft), &case);
                }
            }
        }
    }
}

/// Under the step of a grip jaw the steel comes nearer to the middle: a pair that is clear of
/// the jaw above the step stands in it.
#[test]
fn a_pair_under_the_grip_step_is_held() {
    let mut p = sized(50.0);
    let ViseStyle::SelfCentering(sc) = &mut p.style else { panic!("a self-centering vise") };
    (sc.grip_depth, sc.grip_width) = (3.0, 3.0);
    // The frame of the vise is on the step; its floor is at Z0.
    let step = p.jaw_height - vise_grip::jaw_reach(&p);
    // The faces under the step are at Y22 and Y-22.
    let low = Accessory::Parallels { height: step - 1.0, thickness: 10.0, length: 20.0, spacing: 24.0 };
    for into in [0.0, 2.0] {
        let mut j = Job::new(130.0);
        j.empty = j.vise(&p, spot(128.5, 0.0, step, 0.0));
        let name = j.insert(&low, spot(75.5, into, 0.0, 0.0));
        if into == 0.0 {
            assert!(j.holds().is_empty(), "{:?}", j.holds());
        } else {
            j.held(&name, into, "a jaw", "under the step");
        }
    }
}

/// A pair and a block in one jaw: one hold names the two.
#[test]
fn a_pair_and_a_block_in_the_jaw_are_named_in_one_hold() {
    let mut j = two_vises(false);
    let bars = j.insert(&PAIR, spot(75.5, 11.0, 0.0, 0.0));
    let block = j.insert(&Accessory::Block { length: 20.0, width: 20.0, height: 20.0 }, spot(110.0, 15.0, 0.0, 0.0));
    let holds = j.holds();
    assert!(holds.len() == 1 && holds[0].fixture == j.empty, "{holds:?}");
    for words in [format!("the parallels '{bars}' stand 11.000 mm in a jaw"), format!("the block '{block}' stands 3.000 mm in a jaw")] {
        assert!(holds[0].what.contains(&words), "{words}: {holds:?}");
    }
    assert!(j.hole(NEAR).is_err());
}

/// A vise that holds the stock names its pair one time, and its seat still moves the pair out
/// of the jaw.
#[test]
fn the_vise_that_holds_the_stock_names_the_pair_one_time() {
    for side in [1.0, -1.0] {
        let mut j = Job::bare(60.0, 10.0);
        j.empty = j.vise(&sized(44.0), Location::default());
        let low = Accessory::Parallels { height: 10.0, thickness: 10.0, length: 20.0, spacing: 24.0 };
        let name = j.insert(&low, spot(0.0, side * 3.0, 0.0, 0.0));
        let holds = j.holds();
        let words = format!("the parallels '{name}' stand 3.000 mm in a jaw");
        assert!(holds.len() == 1 && holds[0].what.contains(&words) && holds[0].seats(), "{holds:?}");
        assert_eq!(holds[0].what.matches(&format!("'{name}'")).count(), 1, "{holds:?}");
    }
}

/// The same with soft jaws at the stock: they are read on a path of their own.
#[test]
fn the_soft_jaws_that_hold_the_stock_name_the_pair_one_time() {
    for side in [1.0, -1.0] {
        let mut j = Job::bare(60.0, 10.0);
        j.empty = j.vise(&sized(84.0), Location::default());
        for (y, deg) in [(22.0, 0.0), (-22.0, 180.0)] {
            j.insert(&Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() }, spot(0.0, y, 0.0, deg));
        }
        let low = Accessory::Parallels { height: 10.0, thickness: 10.0, length: 20.0, spacing: 24.0 };
        let name = j.insert(&low, spot(0.0, side * 3.0, 0.0, 0.0));
        j.held(&name, 3.0, jaw_word(true), &format!("side {side}"));
    }
}
