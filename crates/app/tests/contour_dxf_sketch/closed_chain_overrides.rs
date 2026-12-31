//! #6761: the per-chain overrides of a 2D Contour on picked closed sketch
//! chains. A per-chain Reverse flips that chain's cut direction (#6847,
//! moved here from the suite root). The Boundary settings read each
//! chain's own side. An Inside chain and an Outside chain
//! of one operation, with Tool containment On, both put the tool centre on
//! their drawn line. Without the per-chain side the Inside chain's ring
//! moves two tool radii into the hole.
//! Gate map: covers app::operation (contour_sketch, boundary, boundary_ctx).
//! Provenance: the suite's own plate DXF and the Boundary containment law.

use super::*;
use camcraft_app::operation::{AreaControls, Containment};
use camcraft_app::schema::Operation;

/// The R8 hole of the plate: x, y, radius.
const BIG: (f64, f64, f64) = (25.0, 55.0, 8.0);
/// The R6 hole of the plate: x, y, radius.
const SMALL: (f64, f64, f64) = (95.0, 55.0, 6.0);
/// Slack for a cut point against a drawn circle: arc fit and chord tolerance.
const TOL: f64 = 0.02;

/// The (min, max) distance from `(cx, cy)` of the ends of the arc feeds
/// around it (the ring, not the straight move in from the plunge), and
/// how many there are.
fn ring(path: &camcraft_app::cl::Toolpath, (cx, cy, _): (f64, f64, f64), slack: f64) -> (f64, f64, usize) {
    let d: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter(|m| m.arc.is_some_and(|a| (a.center.x - cx).hypot(a.center.y - cy) < slack))
        .flat_map(|m| [m.from, m.to])
        .map(|p| (p.x - cx).hypot(p.y - cy))
        .collect();
    let lo = d.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = d.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (lo, hi, d.len())
}

#[test]
fn per_chain_reverse_flips_cut_direction_of_closed_chain() {
    let (_dir, world, mut history) = sheet_world("per_chain_reverse");
    let ids = plate_ids(&world);
    let picks = vec![
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.big_circle) },
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.small_circle) },
    ];
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = vec![
            ChainOverride {
                entity: "plate".into(),
                chain: ids.big_circle,
                side: Some(ChainSide::Outside),
                reverse: false,
            },
            ChainOverride {
                entity: "plate".into(),
                chain: ids.small_circle,
                side: Some(ChainSide::Inside),
                reverse: true,
            },
        ];
    }
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Selection(picks), params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "gen");
    let op_e = model::find_by_name(&world, "Cut").expect("op");
    let cache = model::toolpath_of(&world, &op_e).expect("cache");
    let big_ccw = cache.path.moves.iter().find_map(|m| {
        m.arc.filter(|a| a.center.x < 40.0).map(|a| a.ccw)
    }).expect("big_circle arc");
    let small_ccw = cache.path.moves.iter().find_map(|m| {
        m.arc.filter(|a| a.center.x > 40.0).map(|a| a.ccw)
    }).expect("small_circle arc");
    assert!(!big_ccw, "Outside climb closed circle without reverse must cut CW");
    assert!(!small_ccw, "Inside climb closed circle with reverse=true must flip to CW");
}

#[test]
fn boundary_containment_reads_each_closed_chains_own_side() {
    let (_dir, world, _history) = sheet_world("chain_boundary_side");
    let ids = plate_ids(&world);
    let picks = vec![
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.big_circle) },
        GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.small_circle) },
    ];
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = vec![
            ChainOverride { entity: "plate".into(), chain: ids.big_circle, side: Some(ChainSide::Inside), reverse: false },
            ChainOverride { entity: "plate".into(), chain: ids.small_circle, side: Some(ChainSide::Outside), reverse: false },
        ];
    }
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Selection(picks),
        params,
        stamp: None,
        setup: None,
        area: AreaControls { containment: Some(Containment::On), ..Default::default() },
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let (path, _) = operation::generate(&world, &op, "Cut").unwrap_or_else(|e| panic!("generate: {e}"));
    // Containment On: the tool centre rides the drawn line of each chain,
    // the Inside hole and the Outside hole alike. A law that read the
    // Inside chain as Outside would put its ring at R8 - 2 x 2 = R4.
    for (name, hole) in [("Inside R8", BIG), ("Outside R6", SMALL)] {
        let (lo, hi, n) = ring(&path, hole, TOL);
        assert!(n > 0, "{name}: no ring arc around the chain centre");
        assert!(
            (lo - hole.2).abs() < TOL && (hi - hole.2).abs() < TOL,
            "{name}: Containment On must put the tool centre on the drawn circle R{}, got R{lo:.4}..R{hi:.4}",
            hole.2
        );
    }
}

/// #8185: under DEBUGGING V2 PATHS, a 2D Contour of a DXF sketch with one
/// per-chain override row is refused by the name of the overrides, never
/// planned with the row dropped (the plumbing at `v2/contour.rs`
/// `chain_overrides: !chain_overrides.is_empty()`); without the row the
/// same job gets the generic sketch refusal, so the row alone picks the text.
#[test]
fn v2_refuses_the_overrides_of_a_dxf_sketch_by_name() {
    use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (_dir, world, _history) = sheet_world("v2_sketch_override");
    let ids = plate_ids(&world);
    let op = |rows: Vec<ChainOverride>| {
        let mut params = stock_contour_params();
        if let OpParams::Contour { chain_overrides, .. } = &mut params {
            *chain_overrides = rows;
        }
        Operation {
            tool: TOOL.into(),
            src: SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.big_circle) }]),
            params,
            stamp: None,
            setup: None,
            area: AreaControls::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false,
            spindle_rpm: None,
        }
    };
    let row = ChainOverride { entity: "plate".into(), chain: ids.big_circle, side: Some(ChainSide::Outside), reverse: false };
    set_planner_choice(&world, true);
    let Err(why) = operation::generate(&world, &op(vec![row]), "Cut") else { panic!("V2 plans a DXF sketch with an override row") };
    let why = why.to_string();
    assert!(why.contains("does not plan the per-chain overrides of a DXF sketch yet") && why.contains("DEBUGGING V2 PATHS"), "{why}");
    let Err(plain) = operation::generate(&world, &op(Vec::new()), "Cut") else { panic!("V2 plans a DXF sketch source") };
    let plain = plain.to_string();
    assert!(plain.contains("does not plan a DXF sketch source yet") && !plain.contains("per-chain overrides"), "{plain}");
}

#[test]
fn an_inside_chain_row_on_an_outside_op_never_ramps_across_the_plate() {
    // #8469 / #8496 review: the plate's outer chain set to Inside on an op
    // whose side is Outside goes through the bore side. With a Helix entry
    // and a Ramp transition, main's lower levels fed one straight ramp
    // 116 mm across the uncut plate; they now zig-zag on the cut path.
    let (_dir, world, mut history) = sheet_world("chain_inside_ramp_transition");
    let ids = plate_ids(&world);
    let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.outer) }];
    let mut params = stock_contour_params();
    if let OpParams::Contour { side, entry, links, lead, bottom_z, chain_overrides, .. } = &mut params {
        *side = Side::Outside;
        *entry = camcraft_app::machining3d::Entry3D::Helix;
        *lead = Lead::Perpendicular { length: 3.0 };
        *bottom_z = Height::of(HeightReference::TopOfStock, -8.0);
        links.transition = Some(camcraft_app::machining3d::Entry3D::Ramp);
        links.ramp_angle = 15.0;
        links.approach.ramp_angle = 0.0;
        links.approach.overlap = 2.0;
        *chain_overrides = vec![ChainOverride { entity: "plate".into(), chain: ids.outer, side: Some(ChainSide::Inside), reverse: false }];
    }
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Selection(picks), params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "gen");
    let op_e = model::find_by_name(&world, "Cut").expect("op");
    assert_eq!(operation::status_of(&world, &op_e), OpStatus::Ok);
    let cache = model::toolpath_of(&world, &op_e).expect("cache");
    let longest = cache
        .path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-9 && m.arc.is_none())
        .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
        .fold(0.0_f64, f64::max);
    // Clearance is 10 over the stock top, the bottom 8 under it.
    let (lo, hi) = cache.path.moves.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), m| (lo.min(m.to.z), hi.max(m.to.z)));
    assert!(hi - lo > 17.9, "the path must reach the bottom level, {lo:.3} under clearance {hi:.3}");
    assert!(longest < 10.0, "a descending straight feed runs {longest:.2} mm across the plate");
}

/// The plate's outer chain set to Inside under a block whose top is the
/// sum `1.1 + 19.05` (20.150000000000002) and a typed `clearance`:
/// the longest descending straight feed under the first level, how far
/// such a feed strays off the first level's cut path in XY, and the post's
/// verdict (`Err`: held). Each test has a `tag` of its own: tests run at the
/// same time, and a tag names one folder.
fn rounded_top_row(tag: &str, entry: camcraft_app::machining3d::Entry3D, clearance: f64) -> (f64, f64, Result<(), String>) {
    let (_dir, world, mut history) = sheet_world(tag);
    let block = StockShape::Box { dx: 300.0, dy: 240.0, dz: 19.05 };
    let at = Location { pos: camcraft_app::geometry::Point3::new(0.0, 0.0, 1.1), ..Location::default() };
    run(&world, &mut history, SetStock::new(&world, block, at), "block stock");
    let ids = plate_ids(&world);
    let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.outer) }];
    let mut params = stock_contour_params();
    if let OpParams::Contour { side, entry: e, links, lead, clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut params {
        *side = Side::Inside;
        *e = entry;
        *lead = Lead::Perpendicular { length: 3.0 };
        *clearance_z = Height::of(HeightReference::Fixed, clearance);
        *retract_z = Height::of(HeightReference::Fixed, clearance);
        *top_z = Height::of(HeightReference::Fixed, 18.0);
        *bottom_z = Height::of(HeightReference::Fixed, 10.0);
        *stepdown = 2.0;
        links.transition = Some(camcraft_app::machining3d::Entry3D::Ramp);
        links.ramp_angle = 15.0;
        links.approach.ramp_angle = 0.0;
        links.approach.overlap = 2.0;
        links.approach.plunge_height = 0.0;
    }
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Selection(picks), params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "gen");
    let op_e = model::find_by_name(&world, "Cut").expect("op");
    let cache = model::toolpath_of(&world, &op_e).expect("cache");
    let (lo, hi) = cache.path.moves.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), m| (lo.min(m.to.z), hi.max(m.to.z)));
    assert!(lo < 10.0 + 1e-6, "{entry:?}: the path must reach the bottom level 10, lowest {lo:.3}");
    assert!(hi < clearance + 1e-6, "{entry:?}: a move rises to {hi:.6}, over clearance {clearance}");
    let moves = &cache.path.moves;
    // The first level's cut path in XY: every feed at or over Z 18.
    let first: Vec<_> = moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z.min(m.to.z) > 18.0 - 1e-6).collect();
    let off = |x: f64, y: f64| {
        first.iter().map(|m| seg_dist_xy((x, y), (m.from.x, m.from.y), (m.to.x, m.to.y))).fold(f64::INFINITY, f64::min)
    };
    let (mut longest, mut worst) = (0.0_f64, 0.0_f64);
    for m in moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.to.z < m.from.z - 1e-9 && m.to.z < 18.0 - 1e-6) {
        let len = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        longest = longest.max(len);
        let n = (len / 0.5).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            worst = worst.max(off(m.from.x + t * (m.to.x - m.from.x), m.from.y + t * (m.to.y - m.from.y)));
        }
    }
    (longest, worst, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| e.to_string()))
}

#[test]
fn a_stock_top_over_clearance_by_rounding_never_ramps_across_the_plate() {
    // #8496 review round 6: the first-traverse law reads a start within
    // 1e-6 of the stock top as at it, so this post is not held for its
    // clearance. A straight chord fed 116 mm down across the plate here,
    // Z 12 to 10. Each lower level stays on the cut path.
    use camcraft_app::machining3d::Entry3D;
    for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge] {
        let (longest, off, post) = rounded_top_row("chain_inside_rounded_top", entry, 20.15);
        assert!(off < 0.02, "{entry:?}: a lower level feeds down {off:.3} mm off the cut path, across the plate (post: {post:?})");
        // A Ramp entry can keep the chord that its own first level cut.
        if entry != Entry3D::Ramp {
            assert!(longest < 10.0, "{entry:?}: a lower level feeds {longest:.2} mm straight down across the plate (post: {post:?})");
        }
    }
}

#[test]
fn a_stock_top_over_clearance_holds_the_post() {
    // #8496 review round 4 (B5): no rise that clearance caps can clear a
    // stock top over clearance, so each crossing can meet it. The post is
    // held by name.
    use camcraft_app::machining3d::Entry3D;
    for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge] {
        let (_, _, post) = rounded_top_row("chain_inside_over_clearance", entry, 19.0);
        let why = post.expect_err("a program that crosses the stock under its top must not post");
        assert!(why.contains("stock"), "{entry:?}: the hold does not name the stock: {why}");
    }
}

/// The XY distance from `p` to the segment `a`-`b`.
fn seg_dist_xy(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}
