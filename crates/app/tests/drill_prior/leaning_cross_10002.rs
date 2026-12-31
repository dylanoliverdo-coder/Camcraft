//! #10002: a Multi-Axis Contour on the four top edges of a thin plate in two halves.
//! The ball leans 45 degrees to +Y on two edges and 45 degrees to -Y on the other two,
//! 4 mm under the stock top. With a low Retract the links go back over the strip that the
//! cuts before them left: the last one leans to -Y where only a cut that leaned to +Y was.
//! The metal on its -Y side stands there. Verify must name both links and the turn between them, and the post must
//! refuse. With Retract over the stock the same job posts.
//!
//! Provenance: our own synthetic fixture (two plates of 0.4 mm that stand past a
//! 40 x 40 x 44 block at each end); no vendor material.
//!
//! Gate map (#10002): covers sim::verify (rapids, rest, rapids_posed), app::posting (the gate).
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

/// The top of the plates; the stock stands to Z 44.
const TOP: f64 = 40.0;
const STOCK_TOP: f64 = 44.0;
/// Half the width of a plate.
const HALF: f64 = 0.2;
/// The radius of the ball.
const R: f64 = 3.0;
/// The section where the metal is read: over the half at X -30 to X -0.1.
const X: f64 = -10.0;

/// How deep the point `p` (y, z) is in a ball tool with its tip at `t` and its axis `a`,
/// in a section square to X. The cuts and the links here run along X.
fn depth(p: (f64, f64), t: (f64, f64), a: (f64, f64)) -> f64 {
    let (vy, vz) = (p.0 - t.0 - a.0 * R, p.1 - t.1 - a.1 * R);
    let s = (vy * a.0 + vz * a.1).max(0.0);
    R - (vy - s * a.0).hypot(vz - s * a.1)
}

/// The tip (y, z) and the axis (y, z) of `m` where it goes through [`X`].
fn at_section(m: &Move) -> Option<((f64, f64), (f64, f64))> {
    let a = m.axis?;
    ((m.from.x < X) != (m.to.x < X)).then(|| {
        let t = (X - m.from.x) / (m.to.x - m.from.x);
        ((m.from.y + t * (m.to.y - m.from.y), m.from.z + t * (m.to.z - m.from.z)), (a[1], a[2]))
    })
}

/// The most metal that rapid `i` meets in the section, less every cut before it, on a
/// grid of 0.05 mm. It reads no code of the laws.
fn metal(moves: &[Move], i: usize) -> f64 {
    let Some((t, a)) = at_section(&moves[i]) else { return 0.0 };
    let cuts: Vec<_> = moves[..i].iter().filter(|m| m.kind != MoveKind::Rapid).filter_map(at_section).collect();
    let mut worst = 0.0_f64;
    for iy in -200..=200 {
        for iz in 0..=80 {
            let p = (f64::from(iy) * 0.05, TOP + f64::from(iz) * 0.05);
            if p.1 <= STOCK_TOP && cuts.iter().all(|&(t, a)| depth(p, t, a) <= 0.0) {
                worst = worst.max(depth(p, t, a));
            }
        }
    }
    worst
}

/// What the contour with its links at Z 42 finds under them: a channel along X, wide enough
/// that the links are in air.
#[derive(Clone, Copy, Debug, Default)]
struct Air {
    /// The raw stock has it, 28 mm wide.
    channel: bool,
    /// A slot in the first setup cut it, 24 mm wide.
    slot: bool,
    /// The contour is in a second setup, which takes the stock of the first one.
    carried: bool,
    /// One more leaning contour, over the stock, is ahead of it.
    lean_ahead: bool,
}

/// The block with a channel along X from Y -14 to 14, down to Z 40.5.
fn channelled() -> Mesh {
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, STOCK_TOP), (14.0, STOCK_TOP), (14.0, 40.5), (-14.0, 40.5), (-14.0, STOCK_TOP), (-20.0, STOCK_TOP)];
    let p = |x: f64, i: usize| Point3::new(x, ring[i % 8].0, ring[i % 8].1);
    let mut t: Vec<Triangle> = (0..8).flat_map(|i| [Triangle::new(p(-20.0, i), p(-20.0, i + 1), p(20.0, i + 1)), Triangle::new(p(-20.0, i), p(20.0, i + 1), p(20.0, i))]).collect();
    for [a, b, c] in [[0, 1, 4], [0, 4, 5], [1, 2, 3], [1, 3, 4], [0, 5, 6], [0, 6, 7]] {
        t.extend([Triangle::new(p(20.0, a), p(20.0, b), p(20.0, c)), Triangle::new(p(-20.0, a), p(-20.0, c), p(-20.0, b))]);
    }
    Mesh::from_facets(t)
}

/// The job with its links at `retract`: the moves, the rapids that verify names for the
/// stock, and what the post says.
fn job(retract: f64) -> (Vec<Move>, Vec<usize>, Result<(), String>) {
    job_in(retract, Air::default())
}

fn job_in(retract: f64, air: Air) -> (Vec<Move>, Vec<usize>, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    let stock = if air.channel {
        h.execute(&world, ImportModel::from_mesh("blank", channelled()));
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
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
    let half = |x0: f64, x1: f64| cube(Point3::new(x0, -HALF, 0.0), Point3::new(x1, HALF, TOP)).facets;
    let plates = Mesh::from_facets([half(-30.0, -0.1), half(0.1, 30.0)].concat());
    h.execute(&world, ImportModel::from_mesh("part", plates));
    let part = model::find_by_name(&world, "part").expect("part");
    let f = model::features_of(&world, &part).expect("features");
    let edge = |(x, y): (f64, f64)| {
        let on = |p: &[f64; 3]| (p[2] - TOP).abs() < 1e-6 && (p[1] - y).abs() < 1e-6 && p[0] * x > 0.0;
        let c = feature::chains(&f).into_iter().find(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        });
        GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.expect("a top edge").id) }
    };
    let edges = [(1.0, HALF), (-1.0, HALF), (1.0, -HALF), (-1.0, -HALF)].map(edge).to_vec();
    if air.slot {
        let mill = Tool { diameter: 24.0, shank_d: 24.0, ..long_mill() };
        h.execute(&world, AddTool::new(&world, "Mill", mill).expect("tool"));
        let mut params = slot(0.0, 24.0);
        let OpParams::Slot { a, b, top_z, bottom_z, clearance_z, .. } = &mut params else { panic!("a slot") };
        (*a, *b) = (Point2::new(-40.0, 0.0), Point2::new(40.0, 0.0));
        (*top_z, *bottom_z, *clearance_z) = (Height::fixed(STOCK_TOP), Height::fixed(40.5), Height::fixed(60.0));
        h.execute(&world, CreateOperation::new(&world, "Slot", "Mill", SrcRef::Stock, params).expect("slot"));
        h.execute(&world, GenerateOperation::new(&world, "Slot").expect("slot path"));
    }
    if air.carried {
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    }
    let contour = |retract: f64| OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(60.0),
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
    };
    if air.lean_ahead {
        h.execute(&world, CreateOperation::new(&world, "Ahead", "Ball", SrcRef::Selection(edges.clone()), contour(47.0)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Ahead").expect("generate"));
    }
    h.execute(&world, CreateOperation::new(&world, "Edges", "Ball", SrcRef::Selection(edges), contour(retract)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Edges").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Edges").expect("op")).expect("path");
    let named = tp.warnings.iter().filter_map(|w| match *w {
        Warning::RapidInStock { at } => Some(at),
        _ => None,
    });
    let posted = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}"));
    (tp.path.moves.clone(), named.collect(), posted)
}

/// The two rapids that go through the section, each with its lean in Y.
fn links(moves: &[Move]) -> Vec<(usize, f64)> {
    let links = moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid);
    links.filter_map(|(i, m)| at_section(m).map(|(_, a)| (i, a.0))).collect()
}

#[test]
fn a_leaning_link_through_the_metal_beside_a_leaning_cut_holds_the_post() {
    let (moves, named, posted) = job(42.0);
    let links = links(&moves);
    let [(first, lean), (last, back)] = links[..] else { panic!("two links: {links:?}") };
    assert!(lean > 0.7 && back < -0.7, "the first link leans to +Y and the last one to -Y: {links:?}");
    let (a, b) = (metal(&moves, first), metal(&moves, last));
    assert!(a > 0.8 && b > 2.8, "the links go through metal: {a:.3} mm and {b:.3} mm");
    // The rapid after the first link turns the ball from +Y to -Y in place, 2 mm over the cut.
    let turn = first + 1;
    assert!(moves[turn].kind == MoveKind::Rapid && moves[turn].axis.is_some_and(|a| a[1] < -0.7) && moves[turn].to.z < STOCK_TOP);
    assert_eq!(named, vec![first, turn, last], "verify names both links and the turn between them");
    assert!(posted.is_err(), "the post refuses");
}

#[test]
fn the_same_job_with_its_links_over_the_stock_posts() {
    let (moves, named, posted) = job(47.0);
    let links = links(&moves);
    assert_eq!(links.len(), 2, "{links:?}");
    assert!(links.iter().all(|&(i, _)| metal(&moves, i) == 0.0), "the links are clear");
    assert_eq!((named, posted), (vec![], Ok(())));
}

/// The pre-read of PR #10055: the low links are in the air of a channel that the raw stock has,
/// or that a slot cut in the same setup. The job posts, also with a leaning operation ahead and
/// with the uncut channel carried into a second setup.
#[test]
fn a_low_link_in_the_air_of_a_channel_or_of_a_slot_ahead_posts() {
    let (channel, slot) = (Air { channel: true, ..Air::default() }, Air { slot: true, ..Air::default() });
    for air in [channel, slot, Air { lean_ahead: true, ..channel }, Air { lean_ahead: true, ..slot }, Air { carried: true, ..channel }] {
        let (_, named, posted) = job_in(42.0, air);
        assert_eq!((named, posted), (vec![], Ok(())), "{air:?}");
    }
}

/// The stock of the first setup has the channel, and a slot there cut it. The second setup has no
/// grid of that program, and the raw stock of the first one is known: it is read, not the box
/// round it.
#[test]
fn a_low_link_in_the_channel_of_a_carried_stock_posts() {
    let air = Air { channel: true, slot: true, carried: true, lean_ahead: false };
    for air in [air, Air { lean_ahead: true, ..air }] {
        let (_, named, posted) = job_in(42.0, air);
        assert_eq!((named, posted), (vec![], Ok(())), "{air:?}");
    }
}

/// The limit of that: the slot alone made the air, in the first setup. No grid proves it in the
/// second one, so the raw block stands and the post refuses. A Retract over the stock is the
/// way round.
#[test]
fn a_low_link_in_a_slot_of_an_earlier_setup_is_held_and_one_over_the_stock_posts() {
    let air = Air { slot: true, carried: true, ..Air::default() };
    let (_, named, posted) = job_in(42.0, air);
    assert!(!named.is_empty() && posted.is_err(), "held: {named:?}");
    let (_, named, posted) = job_in(47.0, air);
    assert_eq!((named, posted), (vec![], Ok(())));
}
