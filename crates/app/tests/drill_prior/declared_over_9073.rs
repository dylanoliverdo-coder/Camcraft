//! #9073: Setup2 takes the 10 mm block of Setup1 and declares a 30 mm one. A
//! disc beside the declared block feeds with its holder over the edge, under
//! the declared top: the holder goes through material that is declared, and
//! the grid of the program ahead started at Z10 and read it as cut away.
//! Verify must name it and the post must refuse it. A disc clear of the block,
//! and one beside an edge that this setup cut down, post.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40
//! block); no vendor material.
//!
//! Gate map (#9073): covers app::rest (declared_over, staged),
//! app::operation (carried_stock, stamp_9073), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::links::{Link, Links};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{DECLARED_OVER_NOTED, Height, OpParams, OpStatus, SrcRef, status_of};
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting, rest};
use flecs_ecs::prelude::World;

/// The disc of the issue: radius 6 about X0, `y`, from Z11 to Z8. The 6 mm
/// cutter's path has a radius of 3, and the 20 mm holder starts 12 mm over
/// the tip.
pub(super) fn disc(y: f64) -> OpParams {
    disc_at(0.0, y)
}

pub(super) fn disc_at(x: f64, y: f64) -> OpParams {
    OpParams::Circular {
        pass_start: Default::default(),
        links: Links { level: Link::Retract, ..Links::PLANAR },
        center: Point2::new(x, y),
        radius: 6.0,
        vault: false,
        stepover: 1.5,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(12.0)),
        top_z: Height::fixed(11.0),
        bottom_z: Height::fixed(8.0),
        stepdown: 1.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        tilt: None,
        picks: Default::default(),
    }
}

/// A channel 40 mm wide over the edge at Y20, from Z30 down to Z10.
pub(super) fn channel() -> OpParams {
    OpParams::Slot {
        links: Links::PLANAR,
        a: Point2::new(0.0, 0.0),
        b: Point2::new(0.0, 20.0),
        width: 40.0,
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
        entry: Entry3D::Plunge,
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

pub(super) fn probe() -> OpParams {
    OpParams::Probe {
        clearance_z: Height::fixed(55.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [40.0, 0.0, 30.0],
        radius: 0.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 2.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: None,
        tolerance: 0.5,
    }
}

pub(super) fn block(dx: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy: 40.0, dz }
}

pub(super) struct Doc {
    pub(super) world: World,
    pub(super) history: History,
}

impl Doc {
    /// Setup1 with a block of `carried` mm, and Setup2, active, that takes
    /// its stock and declares `declared`.
    pub(super) fn new(carried: f64, declared: Option<StockShape>) -> Self {
        let mut d = Self::carrying(None, block(100.0, carried), Default::default());
        if let Some(shape) = declared {
            d.declare(shape);
        }
        d
    }

    /// Setup1 with `stock` at `at`, after the import of the model "blank", and
    /// Setup2, active, that takes its stock and declares none.
    pub(super) fn carrying(blank: Option<Mesh>, stock: StockShape, at: Location) -> Self {
        let mut d = Self { world: camcraft_app::world::new_world(), history: History::default() };
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup1"), None).expect("Setup1"));
        if let Some(mesh) = blank {
            d.history.execute(w, ImportModel::from_mesh("blank", mesh));
        }
        d.history.execute(w, SetStock::new(w, stock, at).expect("stock"));
        d.history.execute(w, CreateSetup::new(w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        d.history.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::FromPrevious).expect("carry"));
        d.history.execute(w, ActivateSetup::new(w, Some("Setup2")).expect("activate"));
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        let short = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 20.0, holder_len: 25.0, ..mill.clone() };
        // Long enough for the walls of the channel, 20 mm deep.
        let long = Tool { flute_len: 30.0, ..mill };
        for (name, tool) in [("Mill", long), ("Short", short)] {
            d.history.execute(w, AddTool::new(w, name, tool).expect("tool"));
        }
        let part = cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0));
        d.history.execute(w, ImportModel::from_mesh("part", part));
        d
    }

    pub(super) fn activate(&mut self, setup: &str) {
        let w = &self.world;
        self.history.execute(w, ActivateSetup::new(w, Some(setup)).expect("activate"));
    }

    pub(super) fn declare(&mut self, shape: StockShape) {
        self.declare_at(shape, Point3::ZERO);
    }

    pub(super) fn declare_at(&mut self, shape: StockShape, pos: Point3) {
        let w = &self.world;
        let at = Location { pos, ..Default::default() };
        self.history.execute(w, SetStock::new(w, shape, at).expect("declared"));
    }

    pub(super) fn add(&mut self, name: &str, tool: &str, src: SrcRef, params: OpParams) {
        let w = &self.world;
        self.history.execute(w, CreateOperation::new(w, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        self.generate(name);
    }

    pub(super) fn generate(&mut self, name: &str) {
        let w = &self.world;
        self.history.execute(w, GenerateOperation::new(w, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }

    pub(super) fn fresh(&self, name: &str) -> bool {
        let e = model::find_by_name(&self.world, name).expect("op");
        matches!(status_of(&self.world, &e), OpStatus::Ok)
    }

    /// Whether a feed of the disc is named for its holder, all its findings,
    /// and what the post says.
    pub(super) fn verdict(&self) -> (bool, Vec<Warning>, Result<(), String>) {
        let tp = model::toolpath_of(&self.world, &model::find_by_name(&self.world, "Disc").expect("op")).expect("path");
        let feed = |w: &Warning| {
            matches!(w, Warning::ShankHit { at, .. } if tp.path.moves.get(*at).is_some_and(|m| m.kind != camcraft_app::cl::MoveKind::Rapid))
        };
        let posted = posting::post_setup_unwritten(&self.world).map(|_| ()).map_err(|e| format!("{e:?}"));
        (tp.warnings.iter().any(feed), tp.warnings.clone(), posted)
    }
}

pub(super) fn sources() -> [SrcRef; 2] {
    [SrcRef::Stock, SrcRef::Entity("part".into())]
}

pub(super) fn refused(what: &str, d: &Doc) {
    let (feed, warns, posted) = d.verdict();
    assert!(feed, "{what}: a feed must be named: {warns:?}");
    let refusal = posted.expect_err(what);
    assert!(refusal.contains("shank/holder at move"), "{what}: {refusal}");
}

pub(super) fn posts(what: &str, d: &Doc) {
    let (_, warns, posted) = d.verdict();
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

/// The two jobs of the issue.
#[test]
fn a_feed_with_the_holder_in_a_block_declared_over_the_carried_stock_holds_the_post() {
    for src in sources() {
        for y in [30.5, 28.0] {
            let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
            d.add("Disc", "Short", src.clone(), disc(y));
            refused(&format!("{src:?} at Y{y}"), &d);
        }
    }
}

#[test]
fn a_disc_clear_of_the_declared_block_posts() {
    for src in sources() {
        let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
        d.add("Disc", "Short", src.clone(), disc(34.0));
        posts(&format!("{src:?}"), &d);
    }
}

/// The rule reads only a taller declared block: with none, an equal one and a
/// lower one, the carried 30 mm block answers, as before.
#[test]
fn a_declared_block_that_is_not_taller_changes_nothing() {
    for declared in [None, Some(30.0), Some(10.0)] {
        for (y, clear) in [(28.0, false), (34.0, true)] {
            let mut d = Doc::new(30.0, declared.map(|dz| block(100.0, dz)));
            d.add("Disc", "Short", SrcRef::Stock, disc(y));
            let what = format!("declared {declared:?} at Y{y}");
            if !clear {
                refused(&what, &d);
                continue;
            }
            // The rapid law names the descent beside a carried 30 mm block
            // with or without this rule: a refusal, and not of the holder.
            let (_, warns, _) = d.verdict();
            assert!(!warns.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{what}: {warns:?}");
        }
    }
}

/// Inside the declared block the first descent is a rapid to the declared top
/// and a feed from there (the retract plane at Z12 is 18 mm under it), and the
/// holder that follows the feed down holds the post.
#[test]
fn a_descent_inside_the_declared_block_feeds_from_the_declared_top() {
    for src in sources() {
        let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
        d.add("Disc", "Short", src.clone(), disc(5.0));
        let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Disc").expect("op")).expect("path");
        let first_feed = tp.path.moves.iter().position(|m| m.kind != camcraft_app::cl::MoveKind::Rapid).expect("a feed");
        let low = tp.path.moves[..first_feed].iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!(low >= 30.0, "{src:?}: a rapid ends at Z{low}, in the declared block");
        refused(&format!("{src:?} at Y5"), &d);
    }
}

/// What this setup cut from the declared block is air: the edge that a channel
/// ahead took down to Z10 does not hold the holder.
#[test]
fn an_edge_that_this_setup_cut_down_is_air_for_the_holder() {
    let mut d = Doc::new(10.0, Some(block(100.0, 30.0)));
    d.add("Channel", "Mill", SrcRef::Stock, channel());
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    posts("a channel ahead", &d);
}

/// An operation on the Stock reads the declared block too: raising it over the
/// carried top reads Stale, and the new verdict refuses the post.
#[test]
fn raising_the_declared_block_over_the_carried_stock_reads_stale() {
    for src in sources() {
        let mut d = Doc::new(10.0, Some(block(100.0, 10.0)));
        d.add("Disc", "Short", src.clone(), disc(28.0));
        posts(&format!("{src:?}: 10 over 10"), &d);
        d.declare(block(100.0, 30.0));
        assert!(!d.fresh("Disc"), "{src:?}: the declared block is judged: stale");
        d.generate("Disc");
        refused(&format!("{src:?}: 30 over 10"), &d);
        d.declare(block(100.0, 40.0));
        assert!(!d.fresh("Disc"), "{src:?}: a different taller block: stale");
    }
}

/// An operation ahead that cuts nothing (a probe) has no atom. The rest mask
/// of a 3D Pocket under a taller declared block leaves it out, as the carried
/// grid does, and does not refuse the job.
#[test]
fn a_probe_ahead_does_not_refuse_the_rest_mask_of_the_declared_block() {
    for declared in [10.0, 30.0] {
        let mut d = Doc::new(10.0, Some(block(100.0, declared)));
        let w = &d.world;
        d.history.execute(w, AddTool::new(w, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("probe"));
        d.history.execute(w, CreateOperation::new(w, "Probe", "PROBE-4", SrcRef::Stock, probe()).expect("probe op"));
        d.add("Channel", "Mill", SrcRef::Stock, channel());
        d.add("Rough", "Mill", SrcRef::Entity("part".into()), super::pocket(6.0));
        assert!(d.fresh("Rough"), "declared {declared}: the pocket generates");
        let staged = rest::stage_prior(&d.world, "Rough", Some("Setup2"), 3.0).expect("staged");
        let mask = staged.simulate().expect("cut").grid.expect("a mask");
        assert_eq!(mask.stock_z, declared, "declared {declared}");
        assert_eq!(mask.top_at(mask.col(Point2::new(0.0, 15.0)).expect("on the grid")), 10.0, "the channel still cuts");
    }
}

/// The path says why a cut of an earlier setup is not air: with the block of
/// Setup2 a hair taller than the carried one, the edge that Setup1 cut down
/// holds the holder, and the note names the two setups and the height. The disc
/// hops with its holder over each block: a hop under the top of a wall that an
/// earlier setup cut down is refused by the rapid law of #9001 (its known limit).
#[test]
fn a_taller_declared_block_is_named_on_the_path() {
    let notes = |declared: Option<f64>| {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        d.add("Edge", "Mill", SrcRef::Stock, channel());
        d.activate("Setup2");
        if let Some(dz) = declared {
            d.declare(block(100.0, dz));
        }
        let mut high = disc(28.0);
        if let OpParams::Circular { retract_z, .. } = &mut high {
            *retract_z = Some(Height::fixed(20.0));
        }
        d.add("Disc", "Short", SrcRef::Stock, high);
        let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Disc").expect("op")).expect("path");
        let said: Vec<String> = tp.path.notes.iter().filter(|n| n.starts_with(DECLARED_OVER_NOTED)).cloned().collect();
        (said, d)
    };
    for same in [None, Some(30.0)] {
        let (said, d) = notes(same);
        assert_eq!(said, Vec::<String>::new(), "declared {same:?}");
        posts(&format!("declared {same:?}"), &d);
    }
    for (dz, over) in [(30.0005, "0.0005 mm"), (31.0, "1.0000 mm")] {
        let (said, d) = notes(Some(dz));
        assert_eq!(said.len(), 1, "declared {dz}: {said:?}");
        for text in ["'Setup1'", "'Setup2'", over] {
            assert!(said[0].contains(text), "declared {dz}: {text}: {}", said[0]);
        }
        refused(&format!("declared {dz}"), &d);
    }
}

/// Both grids of the program ahead, verify's and the rest mask's: the declared
/// block at its top, this setup's cuts in it, and beside a shorter declared
/// block the carried one, uncut.
#[test]
fn both_grids_start_at_the_declared_top() {
    let mut d = Doc::new(10.0, Some(block(60.0, 30.0)));
    d.add("Channel", "Mill", SrcRef::Stock, channel());
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    let plan = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan");
    let left = plan.simulate().expect("left");
    let own = plan.simulate_setup_sure().expect("sure");
    let mask = rest::stage_prior(&d.world, "Disc", Some("Setup2"), 3.0).expect("staged").simulate().expect("cut").grid.expect("a mask");
    let top = |g: &camcraft_app::stock_sim::Dexel, x: f64, y: f64| g.top_at(g.col(Point2::new(x, y)).expect("on the grid"));
    for (what, grid) in [("left", &left), ("mask", &mask)] {
        assert_eq!(grid.stock_z, 30.0, "{what}");
        assert_eq!(top(grid, 25.0, 0.0), 30.0, "{what}: declared and uncut");
        assert_eq!(top(grid, 0.0, 15.0), 10.0, "{what}: the channel");
        assert_eq!(top(grid, 45.0, 0.0), 10.0, "{what}: beside the declared block");
    }
    assert_eq!((own.stock_z, top(&own, 25.0, 0.0), top(&own, 0.0, 15.0)), (30.0, 30.0, 10.0), "sure");
}
