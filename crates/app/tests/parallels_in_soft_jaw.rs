//! #9470: a pair of parallels whose bar stands in a soft jaw holds the post,
//! and the text names the pair and the jaw. A pair between the soft jaws, or
//! beside a short one, gives no finding.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip,
//! app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, ConfirmHang, CreateOperation, GenerateOperation, History, InsertAccessory, InsertVise, MoveFixture,
    SeatFixture, SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise;
use camcraft_app::world::new_world;

#[path = "parallels_in_soft_jaw/own_bars.rs"]
mod own_bars;
#[path = "parallels_in_soft_jaw/room_and_spare.rs"]
mod room_and_spare;
#[path = "parallels_in_soft_jaw/spare_pair.rs"]
mod spare_pair;

const FIXED: &str = "6 in";
const CENTRED: &str = "125 mm self-centering";
/// The stock: 60 x 44 x 15 on Z0, on parallels of 15.
const TALL: f64 = 15.0;
const UNDER: f64 = 15.0;
const HALF: f64 = 22.0;
/// Each soft jaw: 20 thick, as high as the parallels and 10 mm of the part.
const THICK: f64 = 20.0;

/// What a job has that is not the same in each test.
#[derive(Clone, Default)]
struct Setup {
    /// Cut into each soft jaw.
    nest: Option<Nest>,
    /// How far the soft jaws stand over the floor of the vise.
    up: f64,
    /// All of the job turned by 90 degrees round Z.
    quarter: bool,
    /// The soft jaw on the +y side, and the one on the -y side, face the other
    /// way: a plain jaw is the same steel then.
    back: [bool; 2],
    /// How far the part stands in the nest of each soft jaw.
    pocket: f64,
    /// How far the soft jaws are drawn into the jaws of the vise.
    sunk: f64,
    /// Where the middle of the soft jaws stands along the jaws of the vise.
    x: f64,
    /// How much longer than 60 mm the stock is, along the jaws.
    longer: f64,
    /// How far the soft jaws are turned out of line, in degrees.
    turn: f64,
}

struct Job {
    world: World,
    h: History,
    vise: String,
    quarter: bool,
}

/// The stock between two soft jaws of `width`, on the floor of a vise.
fn job(size: &str, width: f64) -> Job {
    job_of(size, width, Setup::default())
}

fn job_of(size: &str, width: f64, set: Setup) -> Job {
    let world = new_world();
    let mut h = History::default();
    let long = 60.0 + set.longer;
    let (dx, dy) = if set.quarter { (2.0 * HALF, long) } else { (long, 2.0 * HALF) };
    let at = Location { pos: Point3::ZERO, ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: TALL }, at).expect("stock"));
    let opening = 2.0 * (HALF + THICK);
    let p = vise::size(size).expect(size).half_open().with_opening(opening);
    let mut j = Job { world, h, vise: String::new(), quarter: set.quarter };
    // The frame of a vise with a fixed jaw is at that jaw.
    let y = if size == FIXED { 0.5 * opening } else { 0.0 };
    let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(j.spot(0.0, y, 0.0, 0.0))).expect("vise");
    j.vise = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let thickness = THICK + set.pocket;
    for (side, deg, back) in [(1.0, 0.0, set.back[0]), (-1.0, 180.0, set.back[1])] {
        let spec = JawSpec { nest: set.nest.clone(), ..Default::default() };
        let soft = Accessory::SoftJaw { width, height: UNDER + 10.0, thickness, spec };
        let face = HALF - set.pocket + set.sunk;
        let (y, deg) = if back { (face + thickness, deg + 180.0) } else { (face, deg) };
        let at = j.spot(set.x, side * y, set.up, deg + set.turn);
        j.insert(&soft, at);
    }
    j
}

impl Job {
    /// `x` along the jaws from the middle of the stock, `y` across them, `up`
    /// over the floor of the vise, turned by `deg`.
    fn spot(&self, x: f64, y: f64, up: f64, deg: f64) -> Location {
        let z = up - UNDER;
        let (pos, deg) = if self.quarter { (Point3::new(-y, x, z), deg + 90.0) } else { (Point3::new(x, y, z), deg) };
        let half = 0.5 * deg.to_radians();
        Location { pos, rot: [0.0, 0.0, half.sin(), half.cos()] }
    }

    fn insert(&mut self, what: &Accessory, at: Location) -> String {
        let cmd = InsertAccessory::new(&self.world, what, None, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    /// Two bars of 5 mm on the floor of the vise, `wide` over all, at `y`
    /// across the jaws.
    fn pair(&mut self, wide: f64, y: f64) -> String {
        self.pair_at(wide, 60.0, self.spot(0.0, y, 0.0, 0.0))
    }

    fn pair_at(&mut self, wide: f64, length: f64, at: Location) -> String {
        self.insert(&Accessory::Parallels { height: UNDER, thickness: 5.0, length, spacing: wide - 10.0 }, at)
    }

    fn found(&self) -> Vec<(Level, String)> {
        seat_check::findings(&self.world).into_iter().map(|f| (f.level, f.what)).collect()
    }

    /// The one hold, in words.
    fn hold(&self) -> String {
        let mut found = self.found();
        assert!(found.len() == 1 && found[0].0 == Level::Hold, "one hold: {found:?}");
        found.remove(0).1
    }

    /// What the post says of a 6 mm through hole at `y` across the jaws.
    fn hole(&mut self, y: f64) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR-0600", tool).expect("tool"));
        let at = self.spot(0.0, y, UNDER, 0.0).pos;
        let xy = Point2::new(at.x, at.y);
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(TALL + 30.0),
            retract_z: Some(Height::fixed(TALL + 4.0)),
            top_z: Height::fixed(TALL),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy, radius: 3.0, entry_z: TALL, floor_z: 0.0, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR-0600", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The job of the issue: the drawn bar is 22 mm in the soft jaw, and the hole
/// goes where the real one stands.
#[test]
fn a_pair_in_a_soft_jaw_holds_the_post() {
    for (size, quarter) in [(FIXED, false), (CENTRED, false), (FIXED, true), (CENTRED, true)] {
        for side in [1.0, -1.0] {
            let case = format!("{size}, side {side}, turned {quarter}");
            let mut j = job_of(size, 100.0, Setup { quarter, ..Default::default() });
            let pair = j.pair(44.0, side * 21.999);
            let said = j.hold();
            assert!(said.contains(&pair) && said.contains("21.999 mm in the soft jaw"), "{case}: {said}");
            let why = j.hole(-side * 15.5).expect_err("the post went through");
            assert!(why.contains(&pair) && why.contains("in the soft jaw"), "{case}: {why}");
        }
    }
}

/// The right place: no finding. A hole in the middle posts, one in a bar does not.
#[test]
fn a_pair_between_the_soft_jaws_is_no_finding() {
    for (size, quarter) in [(FIXED, false), (CENTRED, false), (FIXED, true), (CENTRED, true)] {
        let set = Setup { quarter, ..Default::default() };
        for (wide, y) in [(44.0, 0.0), (34.0, 0.0), (34.0, 5.0), (34.0, -5.0)] {
            let case = format!("{size}, {wide} at {y}, turned {quarter}");
            let mut j = job_of(size, 100.0, set.clone());
            j.pair(wide, y);
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
            assert!(j.hole(0.0).expect("clear of the pair").contains("M30"), "{case}");
        }
        let mut j = job_of(size, 100.0, set);
        j.pair(44.0, 0.0);
        let why = j.hole(15.5).expect_err("the hole is in a bar");
        assert!(why.contains("strikes a fixture"), "{size}: {why}");
    }
}

/// The hold starts at the tolerance, on each side.
#[test]
fn the_hold_starts_at_the_face_of_the_soft_jaw() {
    for size in [FIXED, CENTRED] {
        for (y, held) in [(5.01, false), (-5.01, false), (5.03, true), (-5.03, true), (5.05, true), (-5.05, true), (6.0, true), (-6.0, true)] {
            let mut j = job(size, 100.0);
            j.pair(34.0, y);
            assert_eq!(!j.found().is_empty(), held, "{size}, a pair of 34 at {y}: {:?}", j.found());
        }
    }
}

/// Bars across the jaws carry nothing in the way that the checks read them.
#[test]
fn a_pair_that_runs_across_the_soft_jaws_is_held() {
    let mut j = job(CENTRED, 100.0);
    let pair = j.pair_at(40.0, 40.0, j.spot(0.0, 0.0, 0.0, 90.0));
    let said = j.hold();
    assert!(said.contains(&pair) && said.contains("do not run along its jaws"), "{said}");
    assert!(j.hole(0.0).is_err(), "the post went through");
}

/// A short soft jaw stops nothing beside it: there the vise's own jaw does.
#[test]
fn a_pair_beside_a_short_soft_jaw_is_read_against_the_vise() {
    for (y, held) in [(0.0, false), (15.0, false), (-15.0, false), (30.0, true), (-30.0, true)] {
        let mut j = job(CENTRED, 40.0);
        j.pair(44.0, 0.0);
        let short = j.pair_at(34.0, 20.0, j.spot(40.0, y, 0.0, 0.0));
        if held {
            let said = j.hold();
            assert!(said.contains(&short) && said.contains("5.000 mm in a jaw"), "at {y}: {said}");
        } else {
            assert!(j.found().is_empty(), "at {y}: {:?}", j.found());
        }
    }
}

/// Soft jaws that stand over the top of the pair do not meet it. Those that
/// reach 1 mm below that top do.
#[test]
fn a_soft_jaw_over_the_pair_does_not_meet_it() {
    for (up, meets) in [(UNDER, false), (UNDER - 1.0, true)] {
        let mut j = job_of(CENTRED, 100.0, Setup { up, ..Default::default() });
        let pair = j.pair(44.0, 10.0);
        let found = j.found();
        let named = found.iter().any(|f| f.1.contains(&pair) && f.1.contains("10.000 mm in the soft jaw"));
        assert_eq!(named, meets, "{up} over the floor: {found:?}");
    }
}

/// A nest is cut from the top, so a bar on the floor of the vise still meets
/// the steel under it.
#[test]
fn a_pair_in_a_jaw_with_a_nest_is_held() {
    let nest = Nest { shape: NestShape::Circle { diameter: 20.0, centre: [0.0, 0.0] }, depth: 5.0, clearance: 0.0 };
    let mut j = job_of(CENTRED, 100.0, Setup { nest: Some(nest), ..Default::default() });
    let pair = j.pair(44.0, 10.0);
    let found = j.found();
    let named = |f: &(Level, String)| f.0 == Level::Hold && f.1.contains(&pair) && f.1.contains("10.000 mm in the soft jaw");
    assert!(found.iter().any(named), "{found:?}");
}

/// A gap under the part and a pair in a soft jaw: the word that the part
/// hangs does not cover it, and the seat does not move the pair by itself.
#[test]
fn no_word_and_no_seat_covers_a_pair_in_a_soft_jaw() {
    let mut j = job(CENTRED, 100.0);
    let pair = j.pair(44.0, 21.999);
    // The vise and the pair, 2 mm lower.
    for (name, y) in [(j.vise.clone(), 0.0), (pair, 21.999)] {
        let down = MoveFixture::locating(&j.world, &name, j.spot(0.0, y, -2.0, 0.0)).expect("down");
        j.h.execute(&j.world, down);
    }
    let said = j.hold();
    assert!(said.contains("in the soft jaw"), "{said}");
    assert!(seat_check::findings(&j.world).iter().all(|f| f.hang.is_none()), "a word is offered");
    assert!(ConfirmHang::new(&j.world, &j.vise).is_err(), "the word was taken");
    let why = SeatFixture::new(&j.world, &j.vise).err().expect("the seat went through").to_string();
    assert!(why.contains("stand the parallels between the jaws"), "{why}");
}

/// A plain soft jaw that faces the other way is the same steel, so the pair is
/// read against the same face.
#[test]
fn a_soft_jaw_that_faces_the_other_way_is_the_same_steel() {
    for size in [FIXED, CENTRED] {
        for back in [[true, false], [false, true], [true, true]] {
            let set = Setup { back, ..Default::default() };
            let mut j = job_of(size, 100.0, set.clone());
            j.pair(44.0, 0.0);
            assert!(j.found().is_empty(), "{size}, {back:?}: {:?}", j.found());
            assert!(j.hole(0.0).expect("clear of the pair").contains("M30"), "{size}, {back:?}");
            for y in [19.999, 10.0, -10.0, -19.999] {
                let case = format!("{size}, {back:?}, pair at {y}");
                let mut j = job_of(size, 100.0, set.clone());
                let pair = j.pair(44.0, y);
                let said = j.hold();
                assert!(said.contains(&pair) && said.contains(&format!("{:.3} mm in the soft jaw", y.abs())), "{case}: {said}");
                assert!(j.hole(-15.5 * y.signum()).is_err(), "{case}: the post went through");
            }
        }
    }
}

/// A pocket over 62 mm of the jaw, `pocket` deep, down to `depth` from its top.
fn pocket(pocket: f64, depth: f64) -> Setup {
    let loops = vec![vec![[-31.0, -1.0], [31.0, -1.0], [31.0, pocket], [-31.0, pocket]]];
    Setup { nest: Some(Nest { shape: NestShape::Outline { loops }, depth, clearance: 0.0 }), pocket, ..Default::default() }
}

/// A nest that is cut through has no steel under the part: a bar has room up to
/// its wall, and only over its length.
#[test]
fn a_pair_has_the_room_of_a_nest_that_is_cut_through() {
    let through = UNDER + 10.0;
    for size in [FIXED, CENTRED] {
        for (deep, wide) in [(5.0, 44.0), (5.0, 38.0), (5.0, 34.5), (10.0, 44.0)] {
            let mut j = job_of(size, 100.0, pocket(deep, through));
            j.pair(wide, 0.0);
            assert!(j.found().is_empty(), "{size}, {deep} deep, {wide}: {:?}", j.found());
            assert!(j.hole(0.0).expect("clear of the pair").contains("M30"), "{size}, {deep} deep, {wide}");
        }
        // Past the back of the pocket, past its end, over its floor, and in one that faces away.
        for (set, length, y, says) in [
            (pocket(5.0, through), 60.0, 1.0, "1.000 mm in the soft jaw"),
            (pocket(5.0, through), 60.0, -1.0, "1.000 mm in the soft jaw"),
            (pocket(5.0, through), 64.0, 0.0, "5.000 mm in the soft jaw"),
            (pocket(5.0, through - 1.0), 60.0, 0.0, "5.000 mm in the soft jaw"),
            // The nest opens to the vise, not to the part.
            (Setup { back: [true, true], ..pocket(5.0, through) }, 60.0, 0.0, "5.000 mm in the soft jaw"),
        ] {
            let mut j = job_of(size, 100.0, set);
            let pair = j.pair_at(44.0, length, j.spot(0.0, y, 0.0, 0.0));
            let found = j.found();
            assert!(found.iter().any(|f| f.0 == Level::Hold && f.1.contains(&pair) && f.1.contains(says)), "{size}, {says}: {found:?}");
            assert!(j.hole(0.0).is_err(), "{size}, {says}: the post went through");
        }
    }
}

/// Soft jaws that are wider than the vise: a pair beyond the end of the vise's
/// jaws is in them, and one beyond the soft jaws is not.
#[test]
fn a_pair_beyond_the_vise_is_read_in_a_wide_soft_jaw() {
    for size in [FIXED, CENTRED] {
        for (x, held) in [(90.0, true), (95.0, true), (154.0, true), (156.0, false)] {
            for side in [1.0, -1.0] {
                let mut j = job(size, 250.0);
                j.pair(44.0, 0.0);
                let far = j.pair_at(44.0, 60.0, j.spot(side * x, side * 15.0, 0.0, 0.0));
                let found = j.found();
                let named = found.iter().any(|f| f.0 == Level::Hold && f.1.contains(&far) && f.1.contains("15.000 mm in the soft jaw"));
                assert_eq!(named, held, "{size}, a pair at {x} on side {side}: {found:?}");
                assert!(held || found.is_empty(), "{size}, a pair at {x} on side {side}: {found:?}");
            }
        }
    }
}

/// The real soft jaw stands against the vise's jaw. One that is drawn into it
/// has its face where its thickness ends.
#[test]
fn a_soft_jaw_that_is_drawn_too_deep_does_not_give_room() {
    for (size, y, held) in [(FIXED, 0.0, false), (CENTRED, 0.0, false), (FIXED, 1.0, true), (CENTRED, -1.0, true)] {
        let mut j = job_of(size, 100.0, Setup { sunk: 5.0, ..Default::default() });
        j.pair(44.0, y);
        let found = j.found();
        let named = found.iter().any(|f| f.0 == Level::Hold && f.1.contains("1.000 mm in the soft jaw"));
        assert_eq!(named, held, "{size}, a pair at {y}: {found:?}");
    }
}

/// A pair that is wider than the room cannot be moved right: the advice says how
/// wide it can be.
#[test]
fn the_advice_for_a_wide_pair_names_the_room() {
    for (wide, y, narrower) in [(84.0, 0.0, true), (44.0, 10.0, false)] {
        let mut j = job(CENTRED, 100.0);
        j.pair(wide, y);
        let why = SeatFixture::new(&j.world, &j.vise).err().expect("the seat went through").to_string();
        assert!(why.contains("stand the parallels between the jaws, along them"), "{why}");
        assert_eq!(why.contains("a narrower pair, at most 44.000 mm over both bars"), narrower, "{wide}: {why}");
    }
}
