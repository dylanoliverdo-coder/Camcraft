//! #9674: a block whose footprint stands in the steel of a plain vise jaw
//! holds the post, and the text names the block. A block wholly inside the
//! opening gives no finding, also when it is turned across the jaws. The
//! table rows of the issue are held for both built-in vises, on both sides;
//! the row with no stock over it is read for its place before anything
//! drops it, and it says nothing of how high the part lies (#9536).
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory, app::vise_grip,
//! app::posting.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, InsertAccessory, InsertVise, SeatFixture, SetStock, VisePlacement,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{self, Level, Step};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise;
use camcraft_app::world::new_world;

const FIXED: &str = "6 in";
const CENTRED: &str = "125 mm self-centering";
/// The stock: 60 x 44 x 15 on Z0, and the opening of the vise is its 44 mm.
const TALL: f64 = 15.0;
/// The floor of the vise stands this far under the stock: a block of this
/// height stands on the floor and carries the stock.
const UNDER: f64 = 15.0;

struct Job {
    world: World,
    h: History,
    vise: String,
}

/// The stock in a plain vise of `size`: no soft jaws, the opening is the
/// 44 mm of the stock, and the frame stands 15 under the stock, at its
/// fixed jaw for FIXED and at its middle for CENTRED.
fn job(size: &str) -> Job {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::ZERO, ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: TALL }, at).expect("stock"));
    let p = vise::size(size).expect(size).half_open().with_opening(44.0);
    // The frame of a vise with a fixed jaw is at that jaw.
    let y = if size == FIXED { 22.0 } else { 0.0 };
    let mut j = Job { world, h, vise: String::new() };
    let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(j.spot(0.0, y, 0.0, 0.0))).expect("vise");
    j.vise = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    j
}

impl Job {
    /// `x` along the jaws from the middle of the stock, `y` across them,
    /// `up` over the floor of the vise, turned by `deg`.
    fn spot(&self, x: f64, y: f64, up: f64, deg: f64) -> Location {
        let z = up - UNDER;
        let half = 0.5 * deg.to_radians();
        Location { pos: Point3::new(x, y, z), rot: [0.0, 0.0, half.sin(), half.cos()] }
    }

    /// A block of `length` x `width` on the floor of the vise, as high as
    /// the stock stands over the floor.
    fn block(&mut self, length: f64, width: f64, at: Location) -> String {
        self.block_h(length, width, UNDER, at)
    }

    /// A block of `length` x `width` x `height` on the floor of the vise.
    fn block_h(&mut self, length: f64, width: f64, height: f64, at: Location) -> String {
        let what = Accessory::Block { length, width, height };
        let cmd = InsertAccessory::new(&self.world, &what, None, AccessoryPlacement::At(at)).expect("accessory");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn found(&self) -> Vec<(Level, String)> {
        seat_check::findings(&self.world).into_iter().map(|f| (f.level, f.what)).collect()
    }

    /// What the post says of a 6 mm through hole at `x`, `y` over the stock.
    fn hole(&mut self, x: f64, y: f64) -> Result<String, String> {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR-0600", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            // #9721 probe: the clearance stands above the top of any fixture
            // component, also of a block that lies above the jaw top, so the
            // post answers for the seat check alone and not for a rapid that
            // starts under the fixture top.
            clearance_z: Height::fixed(TALL + 45.0),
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
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR-0600", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }
}

/// The job of the issue: the block stands 16 mm in the steel of one jaw,
/// and the hole goes where the block is not. The post is held, and the
/// text names the block and the depth.
#[test]
fn a_block_in_a_plain_vise_jaw_holds_the_post() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size);
        let block = j.block(30.0, 50.0, j.spot(0.0, 13.0, 0.0, 0.0));
        let found = j.found();
        assert!(
            found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&block) && what.contains("16.000 mm in a jaw")),
            "{size}: {found:?}"
        );
        let why = j.hole(22.0, 0.0).expect_err("{size}: the post went through with the block in a jaw");
        assert!(why.contains(&block) && why.contains("in a jaw"), "{size}: {why}");
    }
}

/// A block turned 45 degrees: its corners reach past the jaw faces, and
/// the reading follows the footprint of the block, not its middle.
#[test]
fn a_turned_block_in_a_plain_vise_jaw_is_read_by_its_footprint() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size);
        let block = j.block(40.0, 40.0, j.spot(0.0, 0.0, 0.0, 45.0));
        let found = j.found();
        assert!(
            found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&block) && what.contains("in a jaw")),
            "{size}: {found:?}"
        );
    }
}

/// The right place: a block wholly inside the opening gives no finding,
/// also when it is turned, and a hole beside it posts.
#[test]
fn a_block_inside_the_opening_is_no_finding() {
    for size in [FIXED, CENTRED] {
        for (length, width, deg) in [(30.0, 8.0, 0.0), (30.0, 8.0, 90.0)] {
            let case = format!("{size}, {length} x {width} at {deg}");
            let mut j = job(size);
            j.block(length, width, j.spot(0.0, 0.0, 0.0, deg));
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
            if deg == 0.0 {
                let posted = j.hole(0.0, 15.5).unwrap_or_else(|e| panic!("{case}: the post refused clear of the block: {e}"));
                assert!(posted.contains("M30"), "{case}");
            }
        }
    }
}

/// Every row of the table in the issue, for the two vises and on both
/// sides: the stock stands on an 8 x 8 block at the middle, and the row
/// block (30 x 8) stands at `y` across the jaws. The faces of both vises
/// stand at the same place, so a row gives the same depth on both. The row
/// at Y30 has no stock over it: its place is read before anything drops it
/// (#9674), and no row gives a finding of the height of the part.
///
/// #9721: the depth reading is the overlap of the footprint with the finite
/// jaw band, clamped to it. The row at Y30 spans 26 to 34 and the band starts
/// at 22, so it stands 8 mm in - not the 12 mm of the unclamped far-edge
/// reading, which measured past the back of the jaw.
#[test]
fn the_table_rows_of_the_issue_hold_for_both_vises() {
    // (y across the jaws, depth in a jaw in mm; None = no finding)
    let rows = [(18.0, None), (20.0, Some(2.0)), (21.9, Some(3.9)), (22.1, Some(4.1)), (24.0, Some(6.0)), (30.0, Some(8.0)), (-24.0, Some(6.0))];
    for size in [FIXED, CENTRED] {
        for (y, deep) in rows {
            let case = format!("{size}, row block at Y{y}");
            let mut j = job(size);
            j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
            let row = j.block(30.0, 8.0, j.spot(0.0, y, 0.0, 0.0));
            let found = j.found();
            match deep {
                None => assert!(found.is_empty(), "{case}: {found:?}"),
                Some(d) => {
                    let word = format!("{:.3} mm in a jaw", d);
                    assert!(
                        found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&row) && what.contains(&word)),
                        "{case}: {found:?}"
                    );
                    // The row says nothing of how high the part lies (#9536).
                    assert!(
                        !found.iter().any(|(_, what)| what.contains("starts") || what.contains("reaches")),
                        "{case}: {found:?}"
                    );
                }
            }
        }
    }
}

/// A block that is only kept for the check of its place does not say how
/// high the part lies (#9536): a taller block in the jaw steel holds the
/// post, and the part keeps its own height reading. The depth is the clamped
/// finite-band overlap (#9721): 8 mm, as in the table row at Y30.
#[test]
fn a_taller_block_in_a_jaw_says_nothing_of_the_height() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        let tall = j.block_h(30.0, 8.0, 25.0, j.spot(0.0, 30.0, 0.0, 0.0));
        let found = j.found();
        assert!(
            found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&tall) && what.contains("8.000 mm in a jaw")),
            "{size}: {found:?}"
        );
        assert!(
            !found.iter().any(|(_, what)| what.contains("starts") || what.contains("reaches")),
            "{size}: {found:?}"
        );
    }
}

/// #9721: the whole contact class at the boundaries of the vise, from the
/// pre-check of the PR (comment 8162215992), on both built-in vises and both
/// signs: a block that straddles the back face of a jaw is named for the 2 mm
/// it stands in; a rotated block that reaches the jaw from its end is named;
/// a rotated block clear of the entire vise mesh is not; a block above the jaw
/// top, with no stock over it, is not. Each row must agree on the named hold
/// and on the post.
#[test]
fn probe9721_geometry_boundaries() {
    let mut failures = Vec::new();
    for size in [FIXED, CENTRED] {
        let p = vise::size(size).expect(size).half_open().with_opening(44.0);
        for sign in [-1.0, 1.0] {
            let x = sign * (0.5 * p.width + 10.0);
            let y = sign * (22.0 + p.jaw_body_depth + 2.0);
            for (case,l,w,x,y,up,deg,should_hold) in [
                ("back_overlap",30.0,8.0,0.0,y,0.0,0.0,true),
                ("rotated_end_overlap",8.0,80.0,x,24.0,0.0,90.0,true),
                ("rotated_clear_end",30.0,8.0,x,24.0,0.0,90.0,false),
                ("above_jaw",30.0,8.0,0.0,30.0,p.jaw_height+1.0,0.0,false),
            ] {
                let mut j = job(size);
                j.block(8.0,8.0,j.spot(0.0,0.0,0.0,0.0));
                let block = j.block(l,w,j.spot(x,y,up,deg));
                let found = j.found();
                let posted = j.hole(22.0,0.0);
                let named = found.iter().any(|(level,what)| *level == Level::Hold && what.contains(&block));
                let row = format!("{case} {size}: width={} depth={} jawheight={} at=({x},{y},{up},{deg}) expected_hold={should_hold} named_hold={named} found={found:?} post={:?}",p.width,p.jaw_body_depth,p.jaw_height,posted.as_ref().map(|s|s.contains("M30")));
                println!("{row}");
                if named != should_hold || posted.is_err() != should_hold { failures.push(row); }
            }
        }
    }
    assert!(failures.is_empty(),"geometry boundary mismatch: {failures:#?}");
}

/// #9721 review, BLOCKER 1: a low block that carries stock is not dropped by
/// the height gate: the seat refuses the job by number, and the text names
/// the block. The rows of the review: a block 15, 20 or 50 mm under the
/// stock, on both vises.
#[test]
fn a_low_block_under_the_stock_holds_the_post() {
    for size in [FIXED, CENTRED] {
        for up in [-15.0, -20.0, -50.0] {
            let mut j = job(size);
            j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
            let low = j.block(8.0, 8.0, j.spot(20.0, 0.0, up, 0.0));
            let found = j.found();
            assert!(found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&low)), "{size} at {up}: {found:?}, post {:?}", j.hole(20.0, 0.0));
        }
    }
}

/// The rows of BLOCKER 1 by number, as main reads them: the block 15, 20 or
/// 50 mm under the stock holds the post with its distance in the text. A block
/// 75 mm under still reaches into the bed and is held for that; main said
/// nothing. A block 95 mm under is wholly out of the vise and says nothing.
#[test]
fn the_low_block_rows_match_main_by_number() {
    for size in [FIXED, CENTRED] {
        for (up, mm) in [(-15.0, "15.000"), (-20.0, "20.000"), (-50.0, "50.000")] {
            let case = format!("{size} at {up}");
            let mut j = job(size);
            j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
            let low = j.block(8.0, 8.0, j.spot(20.0, 0.0, up, 0.0));
            let found = j.found();
            let text = format!("the block '{low}' is {mm} mm off its floor");
            assert!(found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&text)), "{case}: {found:?}");
        }
        let mut j = job(size);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        let low = j.block(8.0, 8.0, j.spot(20.0, 0.0, -75.0, 0.0));
        let text = format!("the block '{low}' stands {} mm in the bed of the vise", if size == FIXED { "13.025" } else { "9.000" });
        let found = j.found();
        assert!(found.len() == 1 && found[0].0 == Level::Hold && found[0].1.contains(&text), "{size} at -75: {found:?}");
        let mut j = job(size);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        j.block(8.0, 8.0, j.spot(20.0, 0.0, -95.0, 0.0));
        assert!(j.found().is_empty(), "{size} at -95: {:?}", j.found());
    }
}

/// #9721 review, BLOCKER 2: an upside-down block carries nothing, and its
/// origin stands over the part. The seat never moves it: a Move step would
/// drive its steel 15 mm into the vise base, and the seat would make a job
/// that posts where the block was held before with it in another place. The
/// pin: no step moves the block; the seat applies to the block that is low,
/// and the hole over the upside-down block is refused, never posted.
#[test]
fn an_upside_down_block_is_not_seated() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size);
        // In its right place: on the vise floor, its top under the stock.
        let flipped = j.block_h(8.0, 8.0, UNDER, Location { pos: Point3::new(0.0, 12.0, 0.0), rot: [1.0, 0.0, 0.0, 0.0] });
        // The seat to correct: a block 2 mm off its floor under the stock,
        // under the middle of the stock so the part lies flat and the seat
        // applies to it.
        let low = j.block(10.0, 8.0, j.spot(0.0, 0.0, -2.0, 0.0));
        let found = seat_check::findings(&j.world);
        let hold = found.iter().find(|f| f.level == Level::Hold).unwrap_or_else(|| panic!("{size}: the post was not held: {found:?}"));
        assert!(hold.what.contains(&low) && hold.what.contains("2.000 mm off its floor"), "{size}: {:?}", hold.what);
        // The pin: the seat never moves a block that carries nothing.
        assert!(
            !hold.steps.iter().any(|s| matches!(s, Step::Move(name, _) if name == &flipped)),
            "{size}: the seat moves the upside-down block: {:?}", hold.steps
        );
        // The seat applies to the block that is low, and the hole over the
        // upside-down block is refused: the seat never posts a job that cuts
        // where the block really stands (#9721 review, BLOCKER 2).
        let cmd = SeatFixture::new(&j.world, &j.vise).unwrap_or_else(|e| panic!("{size}: the seat refused: {e}"));
        j.h.execute(&j.world, cmd);
        assert!(j.hole(0.0, 12.0).is_err(), "{size}: the post went through the upside-down block");
    }
}

/// #9721 review, point 5: a block that stands in a jaw steel cannot be
/// seated again - no step moves the steel out of the jaw. The refusal names
/// it, and the finding seats nothing.
#[test]
fn a_block_in_a_jaw_has_no_seat() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size);
        let block = j.block(30.0, 50.0, j.spot(0.0, 13.0, 0.0, 0.0));
        let found = seat_check::findings(&j.world);
        let hold = found.iter().find(|f| f.level == Level::Hold).unwrap_or_else(|| panic!("{size}: the post was not held: {found:?}"));
        assert!(hold.what.contains(&block) && hold.what.contains("16.000 mm in a jaw"), "{size}: {:?}", hold.what);
        assert_eq!(hold.refusal.as_deref(), Some("stand the block between the jaws"), "{size}: {:?}", hold.refusal);
        assert!(!hold.seats(), "{size}: the finding seats with the block in a jaw");
        assert!(j.hole(22.0, 0.0).is_err(), "{size}: the post went through");
    }
}

/// #9733 on a plain vise: the selection asks whether the height range of the
/// block meets the vise, not where the range starts. The three rows of the
/// issue (bottoms -69, -74 and -109 mm over the vise floor) give the same
/// named hold as the row 5 mm higher, upright and upside down, on both
/// vises, and the post is refused. A block that is fully under the vise
/// still carries nothing and gives no finding.
#[test]
fn a_block_past_the_vise_base_that_reaches_the_jaw_holds_the_post() {
    // (height, bottom over the vise floor) - the three silent rows of #9733.
    for size in [FIXED, CENTRED] {
        for (height, bottom) in [(100.0, -69.0), (100.0, -74.0), (150.0, -109.0)] {
            for upside_down in [false, true] {
                let case = format!("{size}, height {height}, bottom {bottom}, upside down {upside_down}");
                let mut j = job(size);
                j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
                // Upright the origin is the bottom; upside down the origin is
                // the top, so the spot stands height higher for the same bottom.
                let up = if upside_down { bottom + height } else { bottom };
                let at = if upside_down {
                    Location { pos: j.spot(0.0, 32.0, up, 0.0).pos, rot: [1.0, 0.0, 0.0, 0.0] }
                } else {
                    j.spot(0.0, 32.0, up, 0.0)
                };
                let block = j.block_h(30.0, 8.0, height, at);
                let found = j.found();
                assert!(
                    found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&block) && what.contains("8.000 mm in a jaw")),
                    "{case}: {found:?}"
                );
                assert!(j.hole(0.0, 15.5).is_err(), "{case}: the post went through");
            }
        }
    }
    // The control: a block under the vise, against its underside, carries nothing.
    for size in [FIXED, CENTRED] {
        for upside_down in [false, true] {
            let case = format!("{size}, fully under, upside down {upside_down}");
            let mut j = job(size);
            j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
            let bottom = -vise::size(size).expect(size).base_height - 15.0;
            let up = if upside_down { bottom + 15.0 } else { bottom };
            let at = if upside_down {
                Location { pos: j.spot(0.0, 32.0, up, 0.0).pos, rot: [1.0, 0.0, 0.0, 0.0] }
            } else {
                j.spot(0.0, 32.0, up, 0.0)
            };
            j.block_h(30.0, 8.0, 15.0, at);
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
            let posted = j.hole(0.0, 15.5).unwrap_or_else(|e| panic!("{case}: the post was held: {e}"));
            assert!(posted.contains("M30"), "{case}");
        }
    }
}

/// #9721 review, SHOULD-FIX: the across span of a block is cut to the X range
/// of the vise before it is read. A 30 x 8 block turned 45 degrees, 10 mm
/// past the end of the vise: at Y15 its clipped footprint lies clear of the
/// jaw band and says nothing; at Y30 the clip leaves 3.657 mm in the jaw,
/// where the unclipped far-edge reading said 21.435.
#[test]
fn a_slanted_block_past_the_vise_end_is_cut_to_the_vise() {
    for size in [FIXED, CENTRED] {
        let p = vise::size(size).expect(size).half_open().with_opening(44.0);
        let x = 0.5 * p.width + 10.0;
        // Row 1: clear of the jaw band after the clip - no finding, and the
        // post goes through.
        let mut j = job(size);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        j.block(30.0, 8.0, j.spot(x, 15.0, 0.0, 45.0));
        assert!(j.found().is_empty(), "{size} at Y15: {:?}", j.found());
        let posted = j.hole(0.0, 15.5).unwrap_or_else(|e| panic!("{size} at Y15: the post was held: {e}"));
        assert!(posted.contains("M30"), "{size} at Y15");
        // Row 2: the clip leaves 3.657 mm in the jaw.
        let mut j = job(size);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        let block = j.block(30.0, 8.0, j.spot(x, 30.0, 0.0, 45.0));
        let found = j.found();
        assert!(
            found.iter().any(|(l, what)| *l == Level::Hold && what.contains(&block) && what.contains("3.657 mm in a jaw")),
            "{size} at Y30: {found:?}"
        );
    }
}

/// #9721 review, SHOULD-FIX: a stop that stands beside the stock is no
/// finding. A block that carries nothing says nothing of its floor.
#[test]
fn a_stop_on_a_block_beside_the_stock_is_no_finding() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size);
        j.block(8.0, 8.0, j.spot(0.0, 0.0, 0.0, 0.0));
        j.block(10.0, 8.0, j.spot(40.0, 0.0, 0.0, 0.0));
        j.block(10.0, 8.0, j.spot(40.0, 0.0, 15.0, 0.0));
        assert!(j.found().is_empty(), "{size}: {:?}", j.found());
        let posted = j.hole(0.0, 15.5).unwrap_or_else(|e| panic!("{size}: the post was held: {e}"));
        assert!(posted.contains("M30"), "{size}");
    }
}