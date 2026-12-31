//! #9001: two holes in front of a block, each before a well that is open at
//! the block's edge. The hole-to-hole rapid rides at Z12 beside the wall that
//! stands between the wells, 18 mm under its top: the tip is outside the
//! stock, and a holder or a wide shank over the edge goes through the wall.
//! Verify must name it and the post must refuse it. A narrow stack, a hop over
//! the stock, a stack clear of the block and a wall that an operation ahead
//! cut down all post.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40 x 30
//! block); no vendor material.
//!
//! Gate map (#9001): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;

/// The stack over the 8 mm flute: (shank diameter, shank length, holder diameter).
pub(super) type Stack = (f64, f64, f64);
/// The findings of the drill, its hole-to-hole rapid, and what the post says.
type Found = (Vec<Warning>, usize, Result<(), String>);
pub(super) const HOLDER: Stack = (6.0, 4.0, 20.0);
const SHANK: Stack = (12.0, 30.0, 12.0);
const NARROW: Stack = (6.0, 30.0, 6.0);

/// The two wells, and the wall between them.
pub(super) const WELLS: [(&str, f64, f64); 2] = [("Slot1", -30.0, 26.0), ("Slot2", 30.0, 26.0)];
const WALL: (&str, f64, f64) = ("Slot3", 0.0, 40.0);

pub(super) fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

/// The 6 mm mill of the cuts ahead: 30 mm of flute and a shank as thin as the
/// cutter, so that its own stack stays clear of the 20 mm deep walls (#9000).
pub(super) fn long_mill() -> Tool {
    Tool { flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, ..catalog_tool("EM-0600-4FL") }
}

/// A channel along Y at `x`, from Y 0 out over the edge at Y 20, down to Z 10.
pub(super) fn slot(x: f64, width: f64) -> OpParams {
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

pub(super) fn drill(y: f64, hop: f64, radius: f64) -> OpParams {
    let hole = |x: f64| Hole { xy: Point2::new(x, y), radius, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    OpParams::Drill {
        clearance_z: Height::fixed(55.0),
        retract_z: Some(Height::fixed(hop)),
        top_z: Height::fixed(12.0),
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

/// A disc of radius 6 over the place of the wall, that hops from level to level at Z 12.
fn disc() -> OpParams {
    OpParams::Circular {
        pass_start: Default::default(),
        links: camcraft_app::links::Links { level: camcraft_app::links::Link::Retract, ..camcraft_app::links::Links::PLANAR },
        center: Point2::new(0.0, 14.0),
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
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        tilt: None,
        picks: Default::default(),
    }
}

/// One job: the block's X length, the slots ahead of the drill, the cutter
/// diameter of the drill and of the mill ahead, the drill's stack, the holes'
/// Y and the hop's height.
struct Job<'a> {
    dx: f64,
    ahead: &'a [(&'static str, f64, f64)],
    cutter: f64,
    stack: Stack,
    y: f64,
    hop: f64,
    /// The recorded chord of the part.
    chord: Option<f64>,
}

fn run(job: &Job) -> Found {
    let (shank_d, shank_len, holder_d) = job.stack;
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: job.dx, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let shaped = Tool { diameter: job.cutter, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let mill = if job.cutter > 6.0 { catalog_tool("EM-1200-2FL") } else { long_mill() };
    for (name, tool) in [("Mill", mill), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let half = job.dx / 2.0;
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-half, -20.0, 0.0), Point3::new(half, 20.0, 6.0))).with_fidelity(job.chord));
    let mut add = |name: &str, tool: &str, src: SrcRef, params: OpParams| {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    for &(name, x, width) in job.ahead {
        add(name, "Mill", SrcRef::Stock, slot(x, width));
    }
    add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(job.y, job.hop, job.cutter / 2.0));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    let m = &tp.path.moves[link];
    assert_eq!(m.from.z.min(m.to.z), job.hop, "the hop rides at Retract");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

fn refused(what: &str, job: &Job) {
    let (warns, link, posted) = run(job);
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }], "{what}");
    let refusal = posted.expect_err(what);
    assert!(refusal.contains(&format!("shank/holder at move {link}")), "{what}: {refusal}");
}

fn posts(what: &str, job: &Job) {
    let (warns, _, posted) = run(job);
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

/// The issue's job: both wells ahead, a 6 mm drill.
fn issue(stack: Stack, y: f64, hop: f64) -> Job<'static> {
    Job { dx: 100.0, ahead: &WELLS, cutter: 6.0, stack, y, hop, chord: None }
}

#[test]
fn a_holder_or_a_shank_over_the_edge_of_the_block_holds_the_post() {
    for (name, stack) in [("holder", HOLDER), ("shank", SHANK)] {
        for y in [23.1, 24.0] {
            refused(&format!("{name} at Y{y}"), &issue(stack, y, 12.0));
        }
    }
}

#[test]
fn a_hop_that_clears_the_block_posts() {
    for (name, stack) in [("holder", HOLDER), ("shank", SHANK)] {
        posts(&format!("{name} over the stock"), &issue(stack, 24.0, 31.0));
        posts(&format!("{name} clear of the block"), &issue(stack, 30.5, 12.0));
    }
    posts("a narrow stack beside the block", &issue(NARROW, 24.0, 12.0));
}

/// The post refuses a part of unknown fidelity by name until a person vouches
/// for it, and the vouch does not judge the path again. So the path holds the
/// finding of an exact part: the hit is named, and a clear hop has none.
#[test]
fn a_part_of_unknown_fidelity_gets_the_finding_of_an_exact_one() {
    let unknown = |y: f64, hop: f64| Job { chord: Some(camcraft_app::model_fidelity::UNKNOWN_MM), ..issue(HOLDER, y, hop) };
    let (warns, link, _) = run(&unknown(24.0, 12.0));
    assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }]);
    for (y, hop) in [(24.0, 31.0), (30.5, 12.0)] {
        let (warns, _, posted) = run(&unknown(y, hop));
        assert_eq!(warns, vec![], "Y{y}, Retract Z{hop}");
        assert!(posted.is_err(), "the post still refuses the part");
    }
}

/// With nothing ahead there is no grid of the program ahead: the raw stock's
/// own solid answers.
#[test]
fn a_holder_beside_a_raw_block_holds_the_post() {
    refused("raw block", &Job { dx: 34.0, ahead: &[], ..issue(HOLDER, 24.0, 12.0) });
    posts("raw block, clear", &Job { dx: 34.0, ahead: &[], ..issue(HOLDER, 30.5, 12.0) });
}

/// The law reads the holder lower by the recorded chord of a coarse part: 0.003
/// mm over the stock top is not clear with a chord of 0.012 mm.
#[test]
fn a_known_chord_of_the_part_counts_in_the_air_under_the_holder() {
    let job = |chord: Option<f64>, hop: f64| Job { dx: 34.0, ahead: &[], chord, ..issue(HOLDER, 24.0, hop) };
    refused("chord 0.012, 0.003 mm over the top", &job(Some(0.012), 18.003));
    posts("chord 0.012, 0.02 mm over the top", &job(Some(0.012), 18.02));
    posts("exact, 0.003 mm over the top", &job(None, 18.003));
}

#[test]
fn a_wall_that_an_operation_ahead_cut_down_is_air_for_the_holder() {
    posts("wall cut down", &Job { ahead: &[WELLS[0], WELLS[1], WALL], ..issue(HOLDER, 24.0, 12.0) });
}

/// The law reads each kind of operation, not the drill alone: a disc over the
/// wall that was cut down hops under the raw stock's top, and posts.
#[test]
fn a_low_hop_of_another_kind_over_the_cut_wall_posts() {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let (shank_d, shank_len, holder_d) = HOLDER;
    let mill = long_mill();
    let short = Tool { flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..mill.clone() };
    for (name, tool) in [("Mill", mill), ("Short", short)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let cuts = [WELLS[0], WELLS[1], WALL].map(|(name, x, width)| (name, "Mill", slot(x, width)));
    for (name, tool, params) in cuts.into_iter().chain([("Disc", "Short", disc())]) {
        history.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Stock, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    }
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Disc").expect("op")).expect("path");
    let low = |m: &camcraft_app::cl::Move| {
        m.kind == MoveKind::Rapid && m.from.z.min(m.to.z) <= 12.0 && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 0.1
    };
    assert!(tp.path.moves.iter().any(low), "the levels hop at Retract");
    assert_eq!(tp.warnings, vec![]);
    let posted = posting::post_setup_unwritten(&world).map(|_| ());
    assert!(posted.is_ok(), "{posted:?}");
}

/// The drill in Setup2 after the cuts `ahead`. Setup2 declares a block of `declared`
/// mm over that of Setup1, `first` mm and cut by `before`. `Err`: why it has no path.
fn carried(
    (first, before): (f64, &[(&str, f64, f64)]),
    (declared, ahead): (f64, &[(&str, f64, f64)]),
    y: f64,
) -> Result<Found, String> {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
    use camcraft_app::setup_stock::StockSource;
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let block = |dz: f64| StockShape::Box { dx: 100.0, dy: 40.0, dz };
    let add = |history: &mut History, name: &str, tool: &str, src: SrcRef, params: OpParams| {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    history.execute(&world, SetStock::new(&world, block(first), Default::default()).expect("stock"));
    let (shank_d, shank_len, holder_d) = HOLDER;
    let shaped = Tool { diameter: 6.0, flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    for (name, tool) in [("Mill", long_mill()), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    history.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    for &(name, x, width) in before {
        add(&mut history, name, "Mill", SrcRef::Stock, slot(x, width));
    }
    history.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    history.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    history.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    history.execute(&world, SetStock::new(&world, block(declared), Default::default()).expect("declared"));
    for &(name, x, width) in ahead {
        add(&mut history, name, "Mill", SrcRef::Stock, slot(x, width));
    }
    history.execute(&world, CreateOperation::new(&world, "Drill1", "Drill", SrcRef::Entity("part".into()), drill(y, 12.0, 3.0)).expect("drill"));
    let post = || posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}"));
    let path = GenerateOperation::new(&world, "Drill1").map_err(|e| {
        assert!(post().is_err(), "a drill with no path posts");
        format!("{e:?}")
    })?;
    history.execute(&world, path);
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    Ok((tp.warnings.clone(), link, post()))
}

/// Such a setup is judged against the higher block. With a well at each hole this
/// law names the wall between them. With none the holder meets the block at the
/// hole: the drill gets no path (#9073). A holder clear of the block posts.
#[test]
fn a_wall_of_a_block_declared_over_the_carried_stock_holds_the_post() {
    let far = [("Slot1", -45.0, 8.0)];
    for (what, ahead) in [("nothing ahead", &[][..]), ("a slot far from the wall", &far)] {
        let refusal = carried((10.0, &[]), (30.0, ahead), 24.0).expect_err(what);
        assert!(refusal.contains("below the material top 30.000"), "{what}: {refusal}");
    }
    let (warns, link, posted) = carried((10.0, &[]), (30.0, &WELLS), 24.0).expect("a path");
    assert!(warns.contains(&Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }), "{warns:?}");
    assert!(posted.is_err_and(|e| e.contains("shank/holder at move")), "a well on each side");
    let (warns, _, posted) = carried((10.0, &[]), (30.0, &far), 30.5).expect("a path");
    assert_eq!(warns, vec![], "clear of the block");
    assert!(posted.is_ok(), "clear of the block: {posted:?}");
}

/// What Setup2 itself cut from the stock that it carries is air: its own grid
/// starts at the top of that stock and clears the hop over the wall. The cut in
/// Setup1 makes it a carried stock: an uncut one is a block like any other.
#[test]
fn a_wall_that_this_setup_cut_from_the_carried_stock_is_air_for_the_holder() {
    let before = [("Slot0", -46.0, 8.0)];
    let (warns, _, posted) = carried((30.0, &before), (30.0, &[WELLS[0], WELLS[1], WALL]), 24.0).expect("a path");
    assert_eq!(warns, vec![], "the wall is cut down");
    assert!(posted.is_ok(), "the wall is cut down: {posted:?}");
    let (warns, link, posted) = carried((30.0, &before), (30.0, &WELLS), 24.0).expect("a path");
    assert!(warns.contains(&Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }), "the wall stands: {warns:?}");
    assert!(posted.is_err(), "the wall stands");
}

/// A 3+2 op is read in its plane's frame: a disc beside the X edge of the
/// block, cut from the side, hops from level to level with the holder over the
/// edge, and each hop is named. Clear of the edge none is.
#[test]
fn a_low_hop_in_a_tilted_plane_is_read_against_the_block() {
    let lean = camcraft_app::operation::Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let frame = lean.frame().expect("frame");
    let mid = frame.to_local(Point3::new(0.0, 0.0, 15.0));
    let (shank_d, shank_len, holder_d) = HOLDER;
    for (x, over_the_edge) in [(30.0, true), (40.0, false)] {
        let world = camcraft_app::world::new_world();
        let mut history = History::default();
        let stock = StockShape::Box { dx: 40.0, dy: 60.0, dz: 30.0 };
        history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
        let short = Tool { flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("EM-0600-4FL") };
        history.execute(&world, AddTool::new(&world, "Short", short).expect("tool"));
        let mut params = disc();
        if let OpParams::Circular { center, tilt, .. } = &mut params {
            (*center, *tilt) = (Point2::new(x, mid.y), Some(lean));
        }
        history.execute(&world, CreateOperation::new(&world, "Disc", "Short", SrcRef::Stock, params).expect("disc"));
        history.execute(&world, GenerateOperation::new(&world, "Disc").expect("generated"));
        let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Disc").expect("op")).expect("path");
        let hop = |m: &&camcraft_app::cl::Move| {
            let (a, b) = (frame.to_local(m.from), frame.to_local(m.to));
            m.kind == MoveKind::Rapid && a.z.min(b.z) < 12.5 && (b.x - a.x).hypot(b.y - a.y) > 0.1
        };
        let hops = tp.path.moves.iter().filter(hop).count();
        assert!(hops > 0, "X{x}: the levels hop at Retract");
        let hits: Vec<usize> = tp.warnings.iter().filter_map(|w| if let Warning::ShankHit { at, .. } = *w { Some(at) } else { None }).collect();
        if !over_the_edge {
            assert_eq!(hits, Vec::<usize>::new(), "X{x}");
            continue;
        }
        // The feeds of the first level are named before the hops. A finding
        // counts the moves of the plane's own path, where an arc is one move,
        // so the hops are known by their place: the same one in each level.
        assert!(hops > 2 && hits.len() >= hops, "X{x}: {hops} hops, {hits:?}");
        let last = &hits[hits.len() - hops..];
        let level = last[1] - last[0];
        assert!(level > 1 && last.windows(2).all(|w| w[1] - w[0] == level), "X{x}: each hop is named: {hits:?}");
    }
}

/// A coarse grid of the program ahead does not reach out over the block's
/// edge: 0.5 mm of air beside it is air.
#[test]
fn a_holder_half_a_millimetre_clear_of_the_block_posts_with_large_tools() {
    posts("12 mm tools", &Job { cutter: 12.0, stack: (12.0, 4.0, 20.0), ..issue(HOLDER, 30.5, 12.0) });
}
