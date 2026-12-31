//! The Trace's edge follow (#6509) through the application: a picked
//! model edge is ridden at its own height less the control point height,
//! offset by the control point radius to the stated side; a side into the
//! part is a gouge under the keep law (no mark credit); the record saves
//! under v100 and reads back byte for byte; a planar Trace keeps its file
//! version.
//!
//! Provenance: our own fixtures (a 40 x 40 brick, a 30 mm round boss);
//! no vendor material.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetOperationGeometry, SetStock,
};
use camcraft_app::geometry::{Point3, cube, cylinder, feature};
use camcraft_app::model;
use camcraft_app::operation::{self, EdgeFollow, EdgeFollowSide, FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const MILL: &str = "EM-0600-4FL";
const EPS: f64 = 1e-6;

/// A 40 x 40 brick, z 0..10, in a 60 x 60 x 12 box stock, with a 6 mm end mill.
fn brick() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    // A box stock round the brick: the brick stays the judged part.
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    (world, h)
}

/// The brick's top edge at y = -20 (z 10), its own open chain.
fn front_top_edge(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "plate").expect("model");
    let f = model::features_of(world, &e).expect("features");
    let c = feature::chains(&f)
        .into_iter()
        .find(|c| {
            let p = feature::chain_points(&f, c);
            !c.closed && p.len() >= 2 && p.iter().all(|q| (q[2] - 10.0).abs() < EPS && (q[1] + 20.0).abs() < EPS)
        })
        .expect("the front top edge is its own open chain");
    vec![GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) }]
}

fn trace(edge: Option<EdgeFollow>) -> OpParams {
    OpParams::Trace {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 10.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        tilt: None,
        picks: Default::default(),
        edge,
    }
}

fn follow(side: EdgeFollowSide) -> EdgeFollow {
    EdgeFollow { radial: 5.0, depth: 2.0, side, keep: None }
}

/// A Trace named T1 on the brick's front top edge.
fn traced(world: &World, h: &mut History, edge: Option<EdgeFollow>) {
    h.execute(world, CreateOperation::new(world, "T1", MILL, SrcRef::Entity("plate".into()), trace(edge)).expect("create"));
    h.execute(world, SetOperationGeometry::new(world, "T1", front_top_edge(world)).expect("pick"));
}

fn generate(world: &World) -> Result<(Toolpath, Vec<Warning>), String> {
    let op = model::find_by_name(world, "T1").and_then(|e| model::operation_of(world, &e)).expect("op");
    operation::generate(world, &op, "T1").map_err(|e| e.to_string())
}

/// Generate T1 through the command; its cached warnings (the verdicts).
fn judged(world: &World, h: &mut History) -> Vec<Warning> {
    h.execute(world, GenerateOperation::new(world, "T1").expect("generate"));
    let e = model::find_by_name(world, "T1").expect("op");
    model::toolpath_of(world, &e).expect("cached path").warnings.clone()
}

/// Whether the setup posts; nothing is written when it is refused.
fn posts(world: &World, tag: &str) -> bool {
    let out = std::env::temp_dir().join(format!("camcraft-edge-follow-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let ok = posting::post_setup(world, &out).is_ok();
    assert_eq!(ok, out.exists(), "{tag}: a refused post writes nothing");
    let _ = std::fs::remove_file(&out);
    ok
}

fn feeds(t: &Toolpath) -> Vec<Point3> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to).collect()
}

fn gouges(w: &[Warning]) -> usize {
    w.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count()
}

#[test]
fn the_edge_is_ridden_at_the_radius_and_under_its_height_and_a_side_into_the_part_gouges() {
    let mut ys = Vec::new();
    for side in [EdgeFollowSide::Left, EdgeFollowSide::Right] {
        let (world, mut h) = brick();
        traced(&world, &mut h, Some(follow(side)));
        let (path, _) = generate(&world).unwrap_or_else(|e| panic!("{side:?}: {e}"));
        let warnings = judged(&world, &mut h);
        let f = feeds(&path);
        assert!(!f.is_empty(), "{side:?}: no feed");
        let y = f[0].y;
        for p in &f {
            assert!(((p.y + 20.0).abs() - 5.0).abs() < 1e-3, "{side:?}: the axis is 5 mm from the edge: {p:?}");
            assert!((p.y - y).abs() < 1e-3, "{side:?}: one side only: {p:?}");
            assert!((p.z - 8.0).abs() < 1e-3, "{side:?}: the tip rides 2 mm under the edge: {p:?}");
            assert!(p.x.abs() <= 20.0 + 1e-3, "{side:?}: within the edge's length: {p:?}");
        }
        let outside = y < -20.0;
        if outside {
            assert_eq!(gouges(&warnings), 0, "{side:?}: off the part: {warnings:?}");
            assert!(posts(&world, "outside"), "{side:?}: a ride off the part posts");
        } else {
            assert!(gouges(&warnings) > 0, "{side:?}: a cut into the part is a gouge, not a mark: {warnings:?}");
            assert!(!posts(&world, "inside"), "{side:?}: the gouge blocks the post");
        }
        ys.push(y);
    }
    assert!(ys[0] * ys[1] > 0.0 && (ys[0] - ys[1]).abs() > 9.0, "left and right stand on the two sides: {ys:?}");
}

/// #2832: the edge follow's ladder is its depth under the edge. 5 mm in
/// 2 mm stepdowns rides 2, 4 and 5 under the edge (z 10); with equal
/// steps the same three passes ride 5/3 apart. Neither goes under the
/// depth, and no step is over the stepdown.
#[test]
fn the_edge_follow_passes_read_the_ladder_mode() {
    let passes = |equal: bool| {
        let (world, mut h) = brick();
        let mut p = trace(Some(EdgeFollow { depth: 5.0, ..follow(EdgeFollowSide::Left) }));
        if let OpParams::Trace { stepdown, picks, .. } = &mut p {
            (*stepdown, picks.equal_steps) = (2.0, equal);
        }
        h.execute(&world, CreateOperation::new(&world, "T1", MILL, SrcRef::Entity("plate".into()), p).expect("create"));
        h.execute(&world, SetOperationGeometry::new(&world, "T1", front_top_edge(&world)).expect("pick"));
        let (path, _) = generate(&world).unwrap_or_else(|e| panic!("equal {equal}: {e}"));
        let mut zs: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9).map(|m| m.to.z).collect();
        zs.sort_by(|a, b| b.total_cmp(a));
        zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        let lowest = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!(lowest >= 5.0 - 1e-9, "equal {equal}: nothing under the depth: {lowest}");
        let mut above = 10.0;
        for z in &zs {
            assert!(above - z <= 2.0 + 1e-9, "equal {equal}: a step over the stepdown: {zs:?}");
            above = *z;
        }
        zs
    };
    let near = |got: &[f64], want: [f64; 3]| got.len() == 3 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6);
    let (rem, eq) = (passes(false), passes(true));
    assert!(near(&rem, [8.0, 6.0, 5.0]), "the remainder ladder: {rem:?}");
    assert!(near(&eq, [10.0 - 5.0 / 3.0, 10.0 - 10.0 / 3.0, 5.0]), "the equal ladder: {eq:?}");
}

#[test]
fn a_closed_side_on_an_open_edge_is_refused_by_name() {
    let (world, mut h) = brick();
    traced(&world, &mut h, Some(follow(EdgeFollowSide::Outside)));
    let why = generate(&world).expect_err("an open edge has no outside");
    assert!(why.contains("open chain"), "{why}");
}

#[test]
fn the_record_saves_under_a_version_an_older_reader_refuses() {
    let (world, mut h) = brick();
    traced(&world, &mut h, None);
    let plain: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
    assert_ne!(plain["version"], serde_json::json!(project::EDGE_FOLLOW_PROJECT_VERSION), "a planar Trace keeps its version");
    assert!(!plain.to_string().contains("\"edge\""));

    let (world, mut h) = brick();
    let mut e = follow(EdgeFollowSide::Left);
    e.keep = Some([[-10.0, -20.0], [10.0, -20.0]]);
    traced(&world, &mut h, Some(e));
    let text = project::save_text(&world).expect("save");
    let file: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(file["version"], serde_json::json!(project::EDGE_FOLLOW_PROJECT_VERSION));
    const { assert!(project::EDGE_FOLLOW_PROJECT_VERSION > project::WCS_FROM_PIVOT_PROJECT_VERSION) };
    const { assert!(project::EDGE_FOLLOW_PROJECT_VERSION > project::SHARED_GEOMETRY_PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= project::EDGE_FOLLOW_PROJECT_VERSION) };
    let back = new_world();
    project::open(&back, &text).expect("the file reloads");
    let op = model::find_by_name(&back, "T1").and_then(|x| model::operation_of(&back, &x)).expect("op");
    match op.params {
        OpParams::Trace { edge, .. } => assert_eq!(edge, Some(e)),
        other => panic!("not a trace: {other:?}"),
    }
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-stable");
}

/// #5172 over #6509: an edge-follow record (v100) and a per-operation
/// spindle override save as v101, read both back byte for byte, and say
/// v100 again when the override is cleared.
#[test]
fn the_record_and_a_spindle_override_save_as_v101_and_clearing_the_override_returns_to_v100() {
    const { assert!(project::OP_SPINDLE_RPM_PROJECT_VERSION > project::EDGE_FOLLOW_PROJECT_VERSION) };
    let (world, mut h) = brick();
    let e = follow(EdgeFollowSide::Left);
    traced(&world, &mut h, Some(e));
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "T1", Some(5200.0)).expect("override"));
    let text = project::save_text(&world).expect("save");
    let file: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(file["version"], serde_json::json!(project::OP_SPINDLE_RPM_PROJECT_VERSION), "the override steps above v100");
    let back = new_world();
    project::open(&back, &text).expect("the v101 file reloads");
    let op = model::find_by_name(&back, "T1").and_then(|x| model::operation_of(&back, &x)).expect("op");
    assert_eq!(op.spindle_rpm, Some(5200.0));
    match op.params {
        OpParams::Trace { edge, .. } => assert_eq!(edge, Some(e)),
        other => panic!("not a trace: {other:?}"),
    }
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-stable");
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "T1", None).expect("clear"));
    let cleared: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("save cleared")).expect("json");
    assert_eq!(cleared["version"], serde_json::json!(project::EDGE_FOLLOW_PROJECT_VERSION), "the record alone is v100");
}

/// A 30 mm round boss, z 0..10, whose top rim is one closed chain, picked
/// as the Trace's geometry.
fn boss_rim_traced(side: EdgeFollowSide) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cylinder(30.0, 10.0, 64)));
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    let e = model::find_by_name(&world, "plate").expect("model");
    let f = model::features_of(&world, &e).expect("features");
    let c = feature::chains(&f)
        .into_iter()
        .find(|c| c.closed && feature::chain_points(&f, c).iter().all(|q| (q[2] - 10.0).abs() < EPS))
        .expect("the top rim is one closed chain");
    h.execute(&world, CreateOperation::new(&world, "T1", MILL, SrcRef::Entity("plate".into()), trace(Some(follow(side)))).expect("create"));
    h.execute(&world, SetOperationGeometry::new(&world, "T1", vec![GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) }]).expect("pick"));
    (world, h)
}

/// #6509: a picked closed chain arrives without its closing point; it is
/// still read as a loop, so outside and inside are taken and ridden.
#[test]
fn a_picked_closed_chain_takes_outside_and_inside() {
    for (side, r) in [(EdgeFollowSide::Outside, 20.0), (EdgeFollowSide::Inside, 10.0)] {
        let (world, mut h) = boss_rim_traced(side);
        let (path, _) = generate(&world).unwrap_or_else(|e| panic!("{side:?}: {e}"));
        let f = feeds(&path);
        assert!(f.len() >= 32, "{side:?}: the whole rim is ridden: {} feeds", f.len());
        for p in &f {
            let d = p.x.hypot(p.y);
            assert!((d - r).abs() < 0.2, "{side:?}: the axis is 5 mm off the rim: {p:?} at {d}");
            assert!((p.z - 8.0).abs() < 1e-3, "{side:?}: the tip rides 2 mm under the rim: {p:?}");
        }
        if side == EdgeFollowSide::Outside {
            assert_eq!(gouges(&judged(&world, &mut h)), 0, "outside the boss is off the part");
        }
    }
    let (world, _h) = boss_rim_traced(EdgeFollowSide::Left);
    let why = generate(&world).expect_err("a loop has no left");
    assert!(why.contains("closed loop"), "{why}");
}

/// #6509 review: every field of the edge-follow record moves the
/// operation's stamp, so a changed record never reads as current (or as
/// the earlier failure); a planar Trace keeps the stamp it had.
#[test]
fn each_edge_follow_field_moves_the_stamp() {
    let (world, mut h) = brick();
    traced(&world, &mut h, Some(follow(EdgeFollowSide::Right)));
    let op = model::find_by_name(&world, "T1").and_then(|e| model::operation_of(&world, &e)).expect("op");
    let stamp = |edge| operation::current_stamp(&world, MILL, &op.src, &trace(edge), "T1", None).expect("stamp");
    let base = follow(EdgeFollowSide::Right);
    let all = [
        stamp(None),
        stamp(Some(base)),
        stamp(Some(EdgeFollow { radial: 6.0, ..base })),
        stamp(Some(EdgeFollow { depth: 3.0, ..base })),
        stamp(Some(EdgeFollow { side: EdgeFollowSide::Left, ..base })),
        stamp(Some(EdgeFollow { keep: Some([[-10.0, -20.0], [10.0, -20.0]]), ..base })),
        stamp(Some(EdgeFollow { keep: Some([[-10.0, -20.0], [12.0, -20.0]]), ..base })),
    ];
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert_ne!(a, b, "each record field must move the stamp: {all:?}");
        }
    }
    assert_eq!(stamp(None), stamp(None), "the stamp is stable");
}

/// The move a part-hit warning names, if it names one.
fn hit_at(w: &Warning) -> Option<usize> {
    match w {
        Warning::Gouge { at }
        | Warning::RapidInPart { at }
        | Warning::RapidInStock { at }
        | Warning::ShankHit { at, .. }
        | Warning::SweepHit { at, .. }
        | Warning::HolderHit { at, .. } => Some(*at),
        _ => None,
    }
}

/// #6509 review (hop plane): the hop plane is checked only against the
/// picked edges. A rapid at that plane over a taller part feature between
/// two picked edges is judged like every other move, and it blocks the
/// post; a hop over the feature does not.
#[test]
fn a_hop_through_a_taller_feature_is_judged_and_blocks_the_post() {
    let run = |retract: f64| {
        let world = new_world();
        let mut h = History::default();
        // A 40 x 40 brick (z 0..10) with a 40 x 10 wall (z 10..25) across
        // its middle: the front and back top edges stand at z 10.
        let mut f: Vec<_> = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0)).facets.to_vec();
        f.extend(cube(Point3::new(-20.0, -5.0, 10.0), Point3::new(20.0, 5.0, 25.0)).facets.iter().copied());
        h.execute(&world, ImportModel::from_mesh("plate", camcraft_app::geometry::Mesh::from_facets(f)));
        let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Default::default());
        h.execute(&world, stock.expect("stock"));
        let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
        h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
        let e = model::find_by_name(&world, "plate").expect("model");
        let feats = model::features_of(&world, &e).expect("features");
        let picks: Vec<GeoSel> = feature::chains(&feats)
            .into_iter()
            .filter(|c| {
                let p = feature::chain_points(&feats, c);
                !c.closed
                    && p.len() >= 2
                    && p.iter().all(|q| (q[2] - 10.0).abs() < EPS && (q[1] - p[0][1]).abs() < EPS && (q[1].abs() - 20.0).abs() < EPS)
            })
            .map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) })
            .collect();
        assert_eq!(picks.len(), 2, "the front and back top edges");
        let mut p = trace(Some(EdgeFollow { radial: 0.0, depth: 0.0, side: EdgeFollowSide::On, keep: None }));
        if let OpParams::Trace { retract_z, clearance_z, top_z, .. } = &mut p {
            *retract_z = Some(Height::fixed(retract));
            *clearance_z = Height::fixed(40.0);
            *top_z = Height::fixed(25.0);
        }
        h.execute(&world, CreateOperation::new(&world, "T1", MILL, SrcRef::Entity("plate".into()), p).expect("create"));
        h.execute(&world, SetOperationGeometry::new(&world, "T1", picks).expect("pick"));
        let (path, _) = generate(&world).expect("generates");
        let warnings = judged(&world, &mut h);
        // The hits on a sideways rapid at the hop plane that crosses the wall.
        let crossing = warnings
            .iter()
            .filter_map(hit_at)
            .filter(|&i| {
                path.moves.get(i).is_some_and(|m| {
                    m.kind == MoveKind::Rapid
                        && (m.from.z - retract).abs() < 1e-6
                        && (m.to.z - retract).abs() < 1e-6
                        && m.from.y.min(m.to.y) < -5.0
                        && m.from.y.max(m.to.y) > 5.0
                })
            })
            .count();
        (crossing, warnings.iter().any(Warning::blocks_post), posts(&world, &format!("hop-{retract}")))
    };
    let (low_hits, low_blocks, low_posts) = run(15.0);
    assert!(low_hits > 0, "a hop at 15 mm through the 25 mm wall is a named hit");
    assert!(low_blocks && !low_posts, "the hit blocks the post");
    let (high_hits, _, _) = run(30.0);
    assert_eq!(high_hits, 0, "a hop over the wall is clear");
}
