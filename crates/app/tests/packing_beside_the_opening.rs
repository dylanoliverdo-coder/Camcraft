//! #9721 review of the rework, the pins of the coordinator's decision on the
//! two reviews of this branch: the T-shaped stock with packing on the jaw
//! top, on the bed behind the jaw, and with a support on each jaw, on both
//! vises, with the offered seat pressed; a touch at the end and at the top at
//! many heights, none of them held; 0.1 mm in is still held; and the control:
//! a packing that really stands in the deep jaw is refused by its true
//! reason. A block carries the part in the vise only where it stands in the
//! opening between the jaws and the stock stands over its footprint.
//! Provenance: our own fixtures over plain vise practice (machine-tool
//! handbooks); no vendor material consulted.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip,
//! app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, ImportModel, InsertAccessory, InsertVise, SeatFixture, SetStock,
    VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise;
use camcraft_app::world::new_world;

const FIXED: &str = "6 in";
const CENTRED: &str = "125 mm self-centering";
/// The floor of the vise stands this far under the part, as in
/// `block_in_plain_vise.rs`: the repro of the review puts the vise at Z-15.
const UNDER: f64 = 15.0;
/// The T of the decision: the stem 44 wide (the opening of the vise) from the
/// vise floor to 10 over the jaw top, the flange 140 wide and 13 over the
/// stem, the part resting on the vise floor - no right block.
const FLANGE_UP: f64 = 13.0;
const FLANGE_HALF: f64 = 70.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

struct Job {
    world: World,
    h: History,
    vise: String,
    /// The top of the part, in world Z: the drill starts above it.
    top: f64,
    /// The bottom the probe hole drills to, in world Z.
    floor: f64,
    /// The top of the part and of every fixture component: the clearance stands above it.
    ceil: f64,
}

impl Job {
    /// `x` along the jaws from the middle of the part, `y` across them,
    /// `up` over the floor of the vise.
    fn spot(&self, x: f64, y: f64, up: f64) -> Location {
        Location { pos: p(x, y, up - UNDER), rot: [0.0, 0.0, 0.0, 1.0] }
    }

    fn block(&mut self, length: f64, width: f64, height: f64, at: Location) -> String {
        let what = Accessory::Block { length, width, height };
        let cmd = InsertAccessory::new(&self.world, &what, None, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn found(&self) -> Vec<(Level, String)> {
        seat_check::findings(&self.world).into_iter().map(|f| (f.level, f.what)).collect()
    }

    /// The offered seat is pressed on this job: it must be refused, for the
    /// part stands at its stock already. A job with a false hold would offer
    /// a seat that lifts the vise into the stock (#9721 review of the rework).
    fn press_seat(&self, case: &str) {
        let seat = SeatFixture::new(&self.world, &self.vise);
        assert!(seat.is_err(), "{case}: the seat was offered for a job that stands at its stock already");
    }

    /// What the post says of a 6 mm hole at `x`, `y` through the stock: the
    /// stock of the touch job and of the deep-jaw control, so the hole stays
    /// within the drill's reach. The clearance stands above the top of the
    /// stock and of any fixture component, and the hole crosses no block in
    /// plan, so the post answers for the seat check alone (the probe law of
    /// `block_in_plain_vise.rs`). The T rows do not drill: their single T
    /// model is the part the document judges, so a hole in it is a cut below
    /// the model - a gouge the post refuses on `main` as here, by the stock
    /// sim's own law, which the seat fix does not touch. Those rows pin the
    /// seat alone.
    fn through(&mut self, x: f64, y: f64) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR-0600", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(self.ceil + 15.0),
            retract_z: Some(Height::fixed(self.top + 4.0)),
            top_z: Height::fixed(self.top),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: self.top, floor_z: self.floor, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR-0600", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The T of the decision on one vise: the stem 44 wide from the vise floor to
/// 10 over the jaw top, the flange 140 wide over it, the part resting on the
/// vise floor. The rows add their blocks with [`Job::block`].
fn tjob(size: &str) -> Job {
    let world = new_world();
    let mut h = History::default();
    let jaw_height = vise::size(size).expect(size).jaw_height;
    let stem_top = -UNDER + jaw_height + 10.0;
    let top = stem_top + FLANGE_UP;
    let mut facets: Vec<Triangle> = cube(p(-30.0, -22.0, -UNDER), p(30.0, 22.0, stem_top)).facets.to_vec();
    facets.extend(cube(p(-30.0, -FLANGE_HALF, stem_top), p(30.0, FLANGE_HALF, top)).facets.iter());
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    let at = Location { pos: Point3::ZERO, ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "part".into() }, at).expect("stock"));
    let vp = vise::size(size).expect(size).half_open().with_opening(44.0);
    // The frame of a vise with a fixed jaw is at that jaw; a self-centering
    // vise stands at the middle of the part, as `block_in_plain_vise.rs`
    // places them.
    let y = if size == FIXED { 22.0 } else { 0.0 };
    // The T rows do not drill: the single T model is the part this document
    // judges, so a hole in it is a gouge the post refuses on `main` as here.
    // The seat pins read the findings and the offered seat, not the post.
    let mut j = Job { world, h, vise: String::new(), top, floor: stem_top, ceil: top };
    let cmd = InsertVise::new(&j.world, &vp, None, VisePlacement::At(j.spot(0.0, y, 0.0))).expect("vise");
    j.vise = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    j
}

/// The job of the review's touch repro: the box stock 60 x 44 x 15 on the
/// bottom block 8 x 8 x 15 on the vise floor of the vise at Z `z`, and the
/// touch block 30 x 8 x 15 whose bottom stands exactly on the jaw top. The
/// end block, when `end_over` gives it, stands at the end of the vise with
/// `end_over` of its length over the end of the vise.
fn touch_job(size: &str, z: f64, end_over: Option<f64>) -> Job {
    let world = new_world();
    let mut h = History::default();
    let vp = vise::size(size).expect(size).half_open().with_opening(44.0);
    let at = Location { pos: p(0.0, 0.0, z + 15.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: 15.0 }, at).expect("stock"));
    // The frame of a vise with a fixed jaw is at that jaw.
    let y = if size == FIXED { 22.0 } else { 0.0 };
    // The clearance stands above the touch block too: its top is at
    // z + jaw_height + 15, over the stock top for the 6 in vise.
    let ceil = (z + 30.0).max(z + vp.jaw_height + 15.0);
    let mut j = Job { world, h, vise: String::new(), top: z + 30.0, floor: z + 15.0, ceil };
    let cmd = InsertVise::new(&j.world, &vp, None, VisePlacement::At(Location { pos: p(0.0, y, z), ..Default::default() })).expect("vise");
    j.vise = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    // The bottom block: on the vise floor, under the stock, and it carries.
    j.block(8.0, 8.0, 15.0, Location { pos: p(0.0, 0.0, z), ..Default::default() });
    // The touch block at the top: its bottom exactly on the jaw top.
    j.block(30.0, 8.0, 15.0, Location { pos: p(0.0, 30.0, z + vp.jaw_height), ..Default::default() });
    if let Some(over) = end_over {
        j.block(30.0, 8.0, 15.0, Location { pos: p(0.5 * vp.width + 15.0 - over, 30.0, z), ..Default::default() });
    }
    j
}

/// The T rows of the decision, pinned with the findings and the offered seat
/// pressed on every row: no block at all (the control); a packing on the jaw
/// top of each vise, its bottom exactly on the jaw top and its top under the
/// flange; a packing on the bed clear behind the jaw of the self-centering
/// vise - its band ends at Y-47 and the packing stands at Y-63 to -53, its
/// top under the flange; and a support on each jaw under the flange. Every
/// one offers no seat: the flange stands over the block, but the block does
/// not reach the opening between the jaws, so it does not carry the part and
/// never sets the floor, the height steps or the seat.
///
/// The rows pin the seat alone, not a post. The single T model is the part
/// this document judges, so a drilling through it is a cut below the model:
/// the post refuses it as a gouge, by the stock sim's own law, which the
/// seat fix does not touch - the same refusal on `main` and here. A job that
/// posts over T-shaped stock is the touch job's Box-stock document below (a
/// stock with no model gives no gouge check, #8772), and the deep-jaw
/// control pins the refusal by the seat check's true reason.
#[test]
fn the_t_rows_of_the_decision_offer_no_seat() {
    for size in [FIXED, CENTRED] {
        let case = format!("{size}, no block");
        let j = tjob(size);
        assert!(j.found().is_empty(), "{case}: {:?}", j.found());
        j.press_seat(&case);
    }
    for size in [FIXED, CENTRED] {
        let jaw_height = vise::size(size).expect(size).jaw_height;
        let case = format!("{size}, packing on the jaw top");
        let mut j = tjob(size);
        j.block(12.0, 10.0, 10.0, j.spot(0.0, 34.0, jaw_height));
        assert!(j.found().is_empty(), "{case}: {:?}", j.found());
        j.press_seat(&case);
    }
    let case = "125 mm self-centering, packing on the bed behind the jaw";
    let mut j = tjob(CENTRED);
    j.block(12.0, 10.0, 30.0, j.spot(0.0, -58.0, 0.0));
    assert!(j.found().is_empty(), "{case}: {:?}", j.found());
    j.press_seat(case);
    for size in [FIXED, CENTRED] {
        let jaw_height = vise::size(size).expect(size).jaw_height;
        let case = format!("{size}, a support on each jaw");
        let mut j = tjob(size);
        j.block(30.0, 8.0, 10.0, j.spot(0.0, 36.0, jaw_height));
        j.block(30.0, 8.0, 10.0, j.spot(0.0, -36.0, jaw_height));
        assert!(j.found().is_empty(), "{case}: {:?}", j.found());
        j.press_seat(&case);
    }
}

/// The control of the fix: a packing that really stands in the deep jaw of
/// the 6 in vise (its band reaches Y-98.2 and the packing stands at Y-63
/// to -53, 10 mm in) is held by its true reason, and the post is refused
/// with it. The fix silences the false holds beside the opening only, never
/// a true one.
#[test]
fn a_packing_in_the_deep_jaw_is_refused_with_its_true_reason() {
    let mut j = tjob(FIXED);
    let packing = j.block(12.0, 10.0, 15.0, j.spot(0.0, -58.0, 0.0));
    let found = j.found();
    let hold = found.iter().find(|(l, _)| *l == Level::Hold).unwrap_or_else(|| panic!("the post was not held: {found:?}"));
    assert!(hold.1.contains(&packing) && hold.1.contains("10.000 mm in a jaw"), "{hold:?}");
    let why = j.through(22.0, 0.0).expect_err("the post went through with the packing in the deep jaw");
    assert!(why.contains(&packing) && why.contains("in a jaw"), "{why}");
}

/// A touch within the tolerance is not steel in steel, on each of the three
/// axes (#9721 review of the rework, BLOCKER 1): a block whose bottom lies
/// exactly on the jaw top, at 100 heights of the vise (the step is inexact
/// in binary, so the heights round every way the repro's probe found), is
/// held in none of them; a block whose end lies exactly at, or 0.01 mm over,
/// the end of the vise is held in none of them; and 0.1 mm in is steel and
/// is still held with its true depth. The repro's own heights post: Z84,
/// where 84 + 44.45 rounds to the exact touch, and Z-15.
#[test]
fn a_touch_at_the_top_and_at_the_end_is_not_steel_in_steel() {
    for size in [FIXED, CENTRED] {
        for i in 0..100 {
            let z = -50.0 + 2.7 * i as f64;
            let case = format!("{size}, touch at Z{z}");
            let j = touch_job(size, z, Some(0.0));
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
        }
    }
    for size in [FIXED, CENTRED] {
        for z in [84.0, -15.0] {
            let case = format!("{size}, the touch job posts at Z{z}");
            let mut j = touch_job(size, z, Some(0.0));
            let posted = j.through(22.0, 0.0).unwrap_or_else(|e| panic!("{case}: the post was held: {e}"));
            assert!(posted.contains("M30"), "{case}");
        }
        let case = format!("{size}, 0.01 mm over the end of the vise");
        let j = touch_job(size, -15.0, Some(0.01));
        assert!(j.found().is_empty(), "{case}: {:?}", j.found());
        let mut j = touch_job(size, -15.0, None);
        let end = j.block(30.0, 8.0, 15.0, Location { pos: p(0.5 * vise::size(size).expect(size).width + 15.0 - 0.1, 30.0, -15.0), ..Default::default() });
        let found = j.found();
        let hold = found.iter().find(|(l, _)| *l == Level::Hold).unwrap_or_else(|| panic!("{size}: the post was not held: {found:?}"));
        assert!(hold.1.contains(&end) && hold.1.contains("8.000 mm in a jaw"), "{hold:?}");
        let why = j.through(22.0, 0.0).expect_err("the post went through with the end block 0.1 mm in the jaw");
        assert!(why.contains(&end) && why.contains("in a jaw"), "{why}");
    }
}

/// A touch at the face of the opening and at the end of the vise is not contact either
/// (#9721, comment 8193583165): packing on the jaw top that goes 0.01 mm over the opening
/// does not carry the T, and a support on the table that goes 0.01 mm over the end of the
/// vise is not in it. Both jobs post on `main`.
#[test]
fn a_touch_at_the_opening_and_at_the_end_of_the_vise_carries_nothing() {
    for size in [FIXED, CENTRED] {
        let v = vise::size(size).expect(size);
        for over in [0.0, 0.01] {
            let case = format!("{size}, packing {over} over the opening");
            let mut j = tjob(size);
            j.block(12.0, 10.0, 10.0, j.spot(0.0, 27.0 - over, v.jaw_height));
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
            j.press_seat(&case);

            // A long bar on the block in the vise, and a support beside the vise.
            let case = format!("{size}, a support {over} over the end of the vise");
            let world = new_world();
            let mut h = History::default();
            let at = Location { pos: Point3::ZERO, ..Default::default() };
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 44.0, dz: 15.0 }, at).expect("stock"));
            let y = if size == FIXED { 22.0 } else { 0.0 };
            let mut j = Job { world, h, vise: String::new(), top: 15.0, floor: 0.0, ceil: 15.0 };
            let cmd = InsertVise::new(&j.world, &v.half_open().with_opening(44.0), None, VisePlacement::At(j.spot(0.0, y, 0.0))).expect("vise");
            j.vise = cmd.name().to_owned();
            j.h.execute(&j.world, cmd);
            j.block(8.0, 8.0, UNDER, j.spot(0.0, 0.0, 0.0));
            j.block(30.0, 30.0, v.base_height + UNDER, j.spot(0.5 * v.width + 15.0 - over, 0.0, -v.base_height));
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
        }
    }
}
