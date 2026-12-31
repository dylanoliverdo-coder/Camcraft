//! #10187: a Multi-Axis Contour whose Retract is under the stock top. Its path opens with a
//! rapid of no length at the Retract height, and the post sends the way down to it from the
//! clearance height, at rapid. Verify must name that rapid and the post must refuse, where the
//! tool meets stock. With Retract over the stock, or with the way down in air, the job posts.
//!
//! Provenance: our own synthetic fixture (the block and the part of the issue); no vendor material.
//!
//! Gate map (#10187): covers sim::verify (posted_start, rapids, rapid_stack_lean), app::operation (first_traverse, generate), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupStockSource, SetStock, SetStockSourceOnly};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;

use super::low_hop_beside_9001::{long_mill, slot};

const TOP: f64 = 40.0;
const STOCK_TOP: f64 = 44.0;
const CLEARANCE: f64 = 60.0;
/// The radius of the ball and the length of its flutes.
const R: f64 = 3.0;
const FLUTE: f64 = 15.0;
/// Half the width of a channel that the leaning tool goes into free, and of one whose wall it meets.
const WIDE: f64 = 16.0;
const NARROW: f64 = 8.0;
/// The floor of the channel.
const FLOOR: f64 = 40.5;

/// The air that the first rapid can find under the stock top.
#[derive(Clone, Copy, Debug, Default)]
struct Air {
    /// Half the width of the channel.
    half: f64,
    /// The raw stock has a channel along X.
    channel: bool,
    /// A slot of the same setup, with a tool of its own, cut the channel.
    slot: bool,
    /// The contour is in a second setup, which takes the stock of the first one.
    carried: bool,
    /// The edge is the ridge of a [`roof`]: its normal is up, so the tool stands upright.
    upright: bool,
}

/// The block with a channel along X, `w` to each side.
fn channelled(w: f64) -> Mesh {
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, STOCK_TOP), (w, STOCK_TOP), (w, FLOOR), (-w, FLOOR), (-w, STOCK_TOP), (-20.0, STOCK_TOP)];
    let p = |x: f64, i: usize| Point3::new(x, ring[i % 8].0, ring[i % 8].1);
    let mut t: Vec<Triangle> = (0..8).flat_map(|i| [Triangle::new(p(-20.0, i), p(-20.0, i + 1), p(20.0, i + 1)), Triangle::new(p(-20.0, i), p(20.0, i + 1), p(20.0, i))]).collect();
    for [a, b, c] in [[0, 1, 4], [0, 4, 5], [1, 2, 3], [1, 3, 4], [0, 5, 6], [0, 6, 7]] {
        t.extend([Triangle::new(p(20.0, a), p(20.0, b), p(20.0, c)), Triangle::new(p(-20.0, a), p(-20.0, c), p(-20.0, b))]);
    }
    Mesh::from_facets(t)
}

/// A part with a ridge along X at Y 0, with the same slope to each side.
fn roof() -> Mesh {
    let ring = [(-5.0, 0.0), (5.0, 0.0), (5.0, TOP - 5.0), (0.0, TOP), (-5.0, TOP - 5.0)];
    let p = |x: f64, i: usize| Point3::new(x, ring[i % 5].0, ring[i % 5].1);
    let mut t: Vec<Triangle> = (0..5).flat_map(|i| [Triangle::new(p(-12.0, i), p(-12.0, i + 1), p(12.0, i + 1)), Triangle::new(p(-12.0, i), p(12.0, i + 1), p(12.0, i))]).collect();
    for [a, b, c] in [[0, 1, 2], [0, 2, 4], [2, 3, 4]] {
        t.extend([Triangle::new(p(12.0, a), p(12.0, b), p(12.0, c)), Triangle::new(p(-12.0, a), p(-12.0, c), p(-12.0, b))]);
    }
    Mesh::from_facets(t)
}

/// What a job gives: its moves, the rapids that verify names for the stock, and the program.
struct Job {
    moves: Vec<Move>,
    named: Vec<usize>,
    posted: Result<String, String>,
}

impl Job {
    fn held_at_the_first_rapid(&self) -> bool {
        self.named.contains(&0) && self.posted.is_err()
    }
}

fn contour(retract: f64) -> OpParams {
    OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(CLEARANCE),
        retract_z: Some(Height::fixed(retract)),
        top_z: Height::fixed(TOP + 1.0),
        bottom_z: Height::fixed(TOP - 1.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 75.0,
        shank_avoid: false,
        picks: Default::default(),
    }
}

/// The job of the issue: the contour on the top edge at Y 5, or on the ridge.
fn job(retract: f64, air: Air) -> Job {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    let stock = if air.channel {
        h.execute(&world, ImportModel::from_mesh("blank", channelled(air.half)));
        StockShape::FromModel { source: "blank".into() }
    } else {
        StockShape::Box { dx: 40.0, dy: 40.0, dz: STOCK_TOP }
    };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    if air.channel {
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    }
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("ball"));
    let (part, y) = if air.upright { (roof(), 0.0) } else { (cube(Point3::new(-12.0, -5.0, 0.0), Point3::new(12.0, 5.0, TOP)), 5.0) };
    h.execute(&world, ImportModel::from_mesh("part", part));
    let f = model::features_of(&world, &model::find_by_name(&world, "part").expect("part")).expect("features");
    let on = |p: &[f64; 3]| (p[2] - TOP).abs() < 1e-6 && (p[1] - y).abs() < 1e-6;
    let edge = feature::chains(&f).into_iter().find(|c| {
        let pts = feature::chain_points(&f, c);
        pts.len() >= 2 && pts.iter().all(on)
    });
    let edge = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(edge.expect("the top edge").id) };
    if air.slot {
        let mill = Tool { diameter: 2.0 * air.half, shank_d: 2.0 * air.half, ..long_mill() };
        h.execute(&world, AddTool::new(&world, "Mill", mill).expect("mill"));
        let mut params = slot(0.0, 2.0 * air.half);
        let OpParams::Slot { a, b, top_z, bottom_z, clearance_z, .. } = &mut params else { panic!("a slot") };
        (*a, *b) = (Point2::new(-45.0, 0.0), Point2::new(45.0, 0.0));
        (*top_z, *bottom_z, *clearance_z) = (Height::fixed(STOCK_TOP), Height::fixed(FLOOR), Height::fixed(CLEARANCE));
        h.execute(&world, CreateOperation::new(&world, "Slot", "Mill", SrcRef::Stock, params).expect("slot"));
        h.execute(&world, GenerateOperation::new(&world, "Slot").expect("slot path"));
    }
    if air.carried {
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    }
    h.execute(&world, CreateOperation::new(&world, "Edge", "Ball", SrcRef::Selection(vec![edge]), contour(retract)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Edge").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Edge").expect("op")).expect("path");
    let named = tp.warnings.iter().filter_map(|w| match *w {
        Warning::RapidInStock { at } | Warning::ShankHit { at, .. } => Some(at),
        _ => None,
    });
    let posted = posting::post_setup_unwritten(&world).map(|p| format!("{p:?}")).map_err(|e| format!("{e:?}"));
    Job { moves: tp.path.moves.clone(), named: named.collect(), posted }
}

/// How deep the point `p` is in the ball tool with its tip at `t` and its axis `a`: the ball
/// and the flutes over it, a capsule.
fn inside(p: [f64; 3], t: [f64; 3], a: [f64; 3]) -> f64 {
    let v = [0, 1, 2].map(|k| p[k] - t[k] - a[k] * R);
    let along = (0..3).map(|k| v[k] * a[k]).sum::<f64>().clamp(0.0, FLUTE - R);
    R - (0..3).map(|k| (v[k] - a[k] * along).powi(2)).sum::<f64>().sqrt()
}

/// The most stock that the tool has in it on the way that the post sends for the first move:
/// from [`CLEARANCE`] down to the end of the move. It is the depth of the deepest point of the
/// stock, on a grid of 0.1 mm in the section square to X. It reads no code of the laws.
fn depth_of_the_way_down(first: &Move, metal: impl Fn(f64, f64) -> bool) -> f64 {
    let a = first.axis.unwrap_or([0.0, 0.0, 1.0]);
    let stops = ((CLEARANCE - first.to.z) / 0.5).ceil();
    let mut worst = 0.0_f64;
    for s in 0..=stops as i32 {
        let z = CLEARANCE + (first.to.z - CLEARANCE) * f64::from(s) / stops;
        let t = [first.to.x, first.to.y, z];
        for iy in -200..=200 {
            for iz in 300..=440 {
                let (y, z) = (f64::from(iy) * 0.1, f64::from(iz) * 0.1);
                if metal(y, z) {
                    worst = worst.max(inside([first.to.x, y, z], t, a));
                }
            }
        }
    }
    worst
}

fn block(y: f64, z: f64) -> bool {
    y.abs() <= 20.0 && z <= STOCK_TOP
}

/// The path opens with a rapid of no length: what the post sends is not in it.
fn opens_standing(j: &Job, retract: f64) {
    let m = &j.moves[0];
    assert!(m.kind == MoveKind::Rapid && m.from == m.to && m.to.z == retract, "{m:?}");
    assert!(m.axis.is_some_and(|a| a[1] > 0.7), "the tool leans 45 degrees: {m:?}");
}

#[test]
fn the_first_rapid_of_a_contour_down_into_uncut_stock_holds_the_post() {
    let j = job(42.0, Air::default());
    opens_standing(&j, 42.0);
    let depth = depth_of_the_way_down(&j.moves[0], block);
    assert!((depth - 2.88).abs() < 0.06, "the tool goes {depth:.3} mm into the stock");
    assert!(j.held_at_the_first_rapid(), "named: {:?}, posted: {}", j.named, j.posted.is_ok());
}

#[test]
fn the_same_contour_with_its_retract_over_the_stock_posts_that_way_down() {
    let j = job(47.0, Air::default());
    opens_standing(&j, 47.0);
    assert_eq!(depth_of_the_way_down(&j.moves[0], block), 0.0);
    assert_eq!(j.named, Vec::<usize>::new());
    let program = j.posted.expect("the control posts");
    // The way that the law and the sampler read: X/Y at the clearance, then down at rapid.
    let across = program.find("G00 Z60.").expect("the clearance height");
    let down = program.find("Z47. A-45.").expect("the way down");
    assert!(across < down && !program[across..down].contains("G01"), "{program}");
}

/// The channel is the raw stock's own, also in a second setup, or a slot with a tool of its own
/// cut it: the contour is then the second operation, after a tool change.
fn channels(half: f64) -> [Air; 3] {
    let raw = Air { half, channel: true, ..Air::default() };
    [raw, Air { carried: true, ..raw }, Air { half, slot: true, ..Air::default() }]
}

/// The depth of the way down in a block with that channel.
fn depth_in_channel(j: &Job, half: f64) -> f64 {
    depth_of_the_way_down(&j.moves[0], |y, z| block(y, z) && (z <= FLOOR || y.abs() >= half))
}

/// With no tilt the column law and its re-reads have the word, not the law of the leaning tool.
#[test]
fn an_upright_first_rapid_is_held_in_stock_and_posts_in_air() {
    let up = Air { upright: true, ..Air::default() };
    let mut runs = vec![(42.0, up, 20.0, true), (47.0, up, 20.0, false)];
    // The ridge in a carried stock is not here: another gate, the gouge check of the simulation, refuses that job.
    runs.extend(channels(WIDE).into_iter().filter(|a| !a.carried).map(|air| (42.0, Air { upright: true, ..air }, WIDE, false)));
    for (retract, air, half, held) in runs {
        let j = job(retract, air);
        let m = &j.moves[0];
        assert!(m.from == m.to && m.to.z == retract && m.axis.is_none_or(|a| a[2] > 1.0 - 1e-9), "{air:?}: {m:?}");
        let depth = if air.channel || air.slot { depth_in_channel(&j, half) } else { depth_of_the_way_down(m, block) };
        assert_eq!(depth > 0.0, held, "{air:?} at {retract}: {depth:.3} mm");
        assert_eq!((j.held_at_the_first_rapid(), j.posted.is_err()), (held, held), "{air:?} at {retract}: {:?} {:?}", j.named, j.posted.err());
    }
}

/// The tool ends 2 mm under the stock top, and it is in air on the whole way.
#[test]
fn a_first_rapid_down_in_an_open_channel_posts() {
    for air in channels(WIDE) {
        let j = job(42.0, air);
        opens_standing(&j, 42.0);
        assert_eq!(depth_in_channel(&j, WIDE), 0.0, "{air:?}");
        assert!(j.named.is_empty() && j.posted.is_ok(), "{air:?}: {:?} {:?}", j.named, j.posted.err());
    }
}

/// The tip is in the air of the channel, and the leaning flutes go into its wall.
#[test]
fn a_first_rapid_whose_flutes_go_into_the_wall_of_the_channel_holds_the_post() {
    for air in channels(NARROW) {
        let j = job(42.0, air);
        opens_standing(&j, 42.0);
        let depth = depth_in_channel(&j, NARROW);
        assert!(depth > 1.0, "{air:?}: {depth:.3} mm");
        assert!(j.held_at_the_first_rapid(), "{air:?}: {:?}", j.named);
    }
}
