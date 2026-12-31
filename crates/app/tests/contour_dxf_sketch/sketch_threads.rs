//! #6729: closed sketch chains cut the same on 1 and N part threads.
//! Gate map: app::operation (contour_sketch), camcraft_motion::machining2d (contour_parts), camcraft_motion::parallel.
//! Provenance: synthetic CIRCLE entities in a temp DXF, and this suite's own fixtures.

use std::f64::consts::TAU;

use camcraft_app::cl::Move;
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::CARRIED_STOCK_NOTE;
use camcraft_app::schema::Operation;

use super::*;

type Cut = (Vec<Move>, Vec<String>);

/// The pool of `n` threads the test runs in, so the result does not hang
/// on the machine's core count.
fn pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().expect("pool")
}

/// Run `f` on a pool of 1 thread and on a pool of 4, and check that both give the same result.
fn same_on_1_and_n<T: PartialEq + std::fmt::Debug + Send>(f: impl Fn() -> T + Sync) -> T {
    let serial = pool(1).install(&f);
    let threaded = pool(4).install(&f);
    assert_eq!(serial, threaded, "1 and 4 part threads must give the same result");
    serial
}

/// A 300 x 200 mm outline (not picked) with one CIRCLE per `(x, y, radius)`.
fn ring_dxf(circles: &[(f64, f64, f64)]) -> String {
    let mut text = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
         0\nLWPOLYLINE\n8\nframe\n90\n4\n70\n1\n10\n0\n20\n0\n10\n300\n20\n0\n10\n300\n20\n200\n10\n0\n20\n200\n"
        .to_owned();
    for (x, y, r) in circles {
        text.push_str(&format!("0\nCIRCLE\n8\nholes\n10\n{x}\n20\n{y}\n40\n{r}\n"));
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text
}

fn ring_world(tag: &str, circles: &[(f64, f64, f64)]) -> (PathBuf, World, History) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 };
    run(&world, &mut history, SetStock::new(&world, shape, Location::default()), "sheet stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    run(&world, &mut history, AddTool::new(&world, TOOL, tool), "tool");
    let path = write_dxf(&dir, "rings.dxf", &ring_dxf(circles));
    run(&world, &mut history, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "import rings");
    (dir, world, history)
}

/// The closed circle chains of the `rings` sketch, with their lengths. The outline is skipped.
fn ring_chains(world: &World) -> Vec<(ChainId, f64)> {
    let (_, sk) = sketch::find(world, "rings").expect("rings sketch");
    sk.data
        .chains()
        .all()
        .filter(|c| (c.length() - 1000.0).abs() > 1e-3)
        .map(|c| (c.id(), c.length()))
        .collect()
}

/// The circle chain of radius `r`. The radii of one world must differ.
fn chain_of_radius(world: &World, r: f64) -> ChainId {
    ring_chains(world)
        .into_iter()
        .find(|(_, len)| (len - TAU * r).abs() < 1e-3)
        .unwrap_or_else(|| panic!("no circle of radius {r}"))
        .0
}

fn default_lead() -> Lead {
    match operation::seed_params(OpType::Contour.ordinal()) {
        OpParams::Contour { lead, .. } => lead,
        _ => panic!("the Contour seed has a lead"),
    }
}

/// A 2D Contour on `chains` in the given order, every chain set to Inside, cut down to `bottom`.
fn ring_op(chains: &[ChainId], lead: Lead, bottom: f64) -> Operation {
    let mut params = stock_contour_params();
    if let OpParams::Contour { side, lead: l, bottom_z, stepdown, chain_overrides, .. } = &mut params {
        *side = Side::Inside;
        *l = lead;
        *bottom_z = Height::of(HeightReference::TopOfStock, bottom);
        *stepdown = 2.0;
        *chain_overrides = chains
            .iter()
            .map(|c| ChainOverride { entity: "rings".into(), chain: *c, side: Some(ChainSide::Inside), reverse: false })
            .collect();
    }
    Operation {
        tool: TOOL.into(),
        src: SrcRef::Selection(
            chains.iter().map(|c| GeoSel { entity: "rings".into(), feature: FeatureSel::SketchChain(*c) }).collect(),
        ),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// The moves and notes of one generation, or its refusal text.
fn cut(world: &World, op: &Operation) -> Result<Cut, String> {
    operation::generate(world, op, "Rings").map(|(p, _)| (p.moves, p.notes)).map_err(|e| e.to_string())
}

/// Build a fresh world with all `circles`, pick the circles of `radii` in that order, and generate.
fn cut_radii(tag: &str, circles: &[(f64, f64, f64)], radii: &[f64]) -> Result<Cut, String> {
    let (dir, world, _history) = ring_world(tag, circles);
    let chains: Vec<ChainId> = radii.iter().map(|r| chain_of_radius(&world, *r)).collect();
    let out = cut(&world, &ring_op(&chains, default_lead(), -6.0));
    std::fs::remove_dir_all(dir).expect("remove fixture");
    out
}

#[test]
fn closed_chains_cut_the_same_on_1_and_n_threads() {
    let circles = [(50.0, 50.0, 10.0), (120.0, 50.0, 17.5), (190.0, 50.0, 25.0), (50.0, 150.0, 17.5), (120.0, 150.0, 10.0)];
    let cut_all = || {
        let (dir, world, _history) = ring_world("thr-a", &circles);
        let ids: Vec<ChainId> = ring_chains(&world).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids.len(), 5, "five closed circles");
        let out = cut(&world, &ring_op(&ids, default_lead(), -6.0));
        std::fs::remove_dir_all(dir).expect("remove fixture");
        out
    };
    let (moves, _notes) = same_on_1_and_n(cut_all).expect("the five circles cut");
    assert!(!moves.is_empty(), "the circles give a toolpath");
    let mut levels: Vec<i64> = moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .map(|m| (m.to.z * 1000.0).round() as i64)
        .collect();
    levels.sort_unstable();
    levels.dedup();
    assert!(levels.len() >= 2, "at least two depth levels: {levels:?}");
}

#[test]
fn the_refusal_is_the_first_failing_chain_in_order_on_1_and_n_threads() {
    // Good, too small (first failure), good, too small (second failure), good.
    // Every bore below the tool radius gives one text, "the bore is narrower
    // than the tool". Probed on this build: no circle gives a second, different
    // refusal, so this test cannot tell the first failure from the second by text.
    // The order of the chains is checked by the path test above and by the mutation check.
    let circles = [
        (40.0, 100.0, 10.0),
        (90.0, 100.0, 1.5),
        (140.0, 100.0, 12.5),
        (190.0, 100.0, 1.0),
        (240.0, 100.0, 15.0),
    ];
    let f = || {
        (
            cut_radii("thr-b", &circles, &[10.0, 1.5, 12.5, 1.0, 15.0]),
            cut_radii("thr-b", &circles, &[1.5]),
            cut_radii("thr-b", &circles, &[1.0]),
        )
    };
    let (all, first_only, second_only) = same_on_1_and_n(f);
    assert!(first_only.is_err(), "the first small circle refuses alone: {first_only:?}");
    assert!(second_only.is_err(), "the second small circle refuses alone: {second_only:?}");
    assert_eq!(all, first_only, "the refusal must be the one of the first failing chain");
}

#[test]
fn a_do_not_touch_skip_in_the_middle_cuts_the_same_on_1_and_n_threads() {
    let circles = [(50.0, 100.0, 10.0), (150.0, 100.0, 11.0), (250.0, 100.0, 12.0)];
    let f = || {
        let (dir, world, mut history) = ring_world("thr-c", &circles);
        // A guard box over the middle circle (radius 11) blocks it on every level.
        history.execute(&world, ImportModel::from_mesh("guard", cube(Point3::new(134.0, 84.0, 0.0), Point3::new(166.0, 116.0, 10.0))));
        let guard = model::find_by_name(&world, "guard").expect("guard");
        let picks: Vec<GeoSel> = model::features_of(&world, &guard)
            .expect("guard faces")
            .faces
            .iter()
            .map(|face| GeoSel { entity: "guard".into(), feature: FeatureSel::Face(face.id) })
            .collect();
        let ids = vec![chain_of_radius(&world, 10.0), chain_of_radius(&world, 11.0), chain_of_radius(&world, 12.0)];
        let mut op = ring_op(&ids, default_lead(), -6.0);
        op.area.do_not_touch = operation::DoNotTouch { clearance: 0.5, picks };
        let out = cut(&world, &op);
        std::fs::remove_dir_all(dir).expect("remove fixture");
        out
    };
    let (moves, notes) = same_on_1_and_n(f).expect("the two free circles cut");
    assert!(!moves.is_empty(), "the free circles give a toolpath");
    assert!(
        notes.iter().any(|n| n.contains("skipped blocked sketch chain")),
        "the blocked middle chain is skipped by name: {notes:?}"
    );
}

#[test]
fn a_carried_top_rerun_cuts_the_same_on_1_and_n_threads() {
    let circles = [(50.0, 100.0, 10.0), (150.0, 100.0, 11.0), (250.0, 100.0, 12.0)];
    let f = || {
        let (dir, world, _history) = ring_world("thr-d", &circles);
        let ids = vec![chain_of_radius(&world, 10.0), chain_of_radius(&world, 11.0), chain_of_radius(&world, 12.0)];
        let mut op = ring_op(&ids, default_lead(), -8.0);
        // Top sits 4 mm under the stock top, so material stands over the cut plane.
        if let OpParams::Contour { top_z, .. } = &mut op.params {
            *top_z = Height::of(HeightReference::TopOfStock, -4.0);
        }
        let out = cut(&world, &op);
        std::fs::remove_dir_all(dir).expect("remove fixture");
        out
    };
    let (moves, notes) = same_on_1_and_n(f).expect("the three circles cut");
    assert!(!moves.is_empty(), "the circles give a toolpath");
    assert!(
        notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE)),
        "the carried top must rerun the chains: {notes:?}"
    );
}

#[test]
#[ignore = "probe #6729: timing, run with --release -- --ignored --nocapture"]
fn probe_closed_chain_times_on_1_and_n_threads() {
    // Nine circles: five of 35 mm and four of 50 mm, on a 3 x 3 grid.
    let circles = [
        (50.0, 40.0, 17.5), (150.0, 40.0, 17.5), (250.0, 40.0, 17.5),
        (50.0, 110.0, 17.5), (150.0, 110.0, 17.5),
        (250.0, 110.0, 25.0), (50.0, 180.0, 25.0), (150.0, 180.0, 25.0), (250.0, 180.0, 25.0),
    ];
    // One timed generation on a fresh world. It returns the time, the result and the pool size it ran in.
    fn timed_run(circles: &[(f64, f64, f64)], lead: Lead) -> (f64, Result<Cut, String>, usize) {
        let (dir, world, _history) = ring_world("thr-probe", circles);
        let ids: Vec<ChainId> = ring_chains(&world).into_iter().map(|(id, _)| id).collect();
        let op = ring_op(&ids, lead, -8.0);
        let start = std::time::Instant::now();
        let out = cut(&world, &op);
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        std::fs::remove_dir_all(dir).expect("remove fixture");
        (ms, out, rayon::current_num_threads())
    }
    let one = pool(1);
    for (lead_name, lead) in [("default", default_lead()), ("none", Lead::None)] {
        let mut kept: Vec<Result<Cut, String>> = Vec::new();
        for (threads_name, on_one) in [("1", true), ("pool", false)] {
            let mut times = Vec::new();
            let mut first: Option<Result<Cut, String>> = None;
            let mut pool_seen = 0;
            for _ in 0..5 {
                let (ms, out, n) = if on_one {
                    one.install(|| timed_run(&circles, lead))
                } else {
                    timed_run(&circles, lead)
                };
                times.push(ms);
                pool_seen = n;
                if first.is_none() {
                    first = Some(out);
                }
            }
            let mut sorted = times.clone();
            sorted.sort_by(f64::total_cmp);
            let median = sorted[sorted.len() / 2];
            let runs: Vec<String> = times.iter().map(|t| format!("{t:.1}")).collect();
            println!(
                "probe 6729 lead={lead_name} threads={threads_name} runs_ms=[{}] median_ms={median:.1} pool={pool_seen}",
                runs.join(", ")
            );
            kept.push(first.expect("five runs"));
        }
        assert_eq!(kept[0], kept[1], "lead {lead_name}: the 1-thread and pool toolpaths must be equal");
    }
}

#[test]
fn closed_chains_are_cut_in_pick_order_on_1_and_n_threads() {
    // Five circles with different radii. Picked in a scrambled order.
    let circles = [
        (40.0, 100.0, 10.0),
        (90.0, 100.0, 12.5),
        (140.0, 100.0, 15.0),
        (190.0, 100.0, 17.5),
        (240.0, 100.0, 20.0),
    ];
    let pick = [15.0, 10.0, 20.0, 12.5, 17.5];
    let f = || {
        let (dir, world, _history) = ring_world("thr-e", &circles);
        let ids: Vec<ChainId> = pick.iter().map(|r| chain_of_radius(&world, *r)).collect();
        let out = cut(&world, &ring_op(&ids, default_lead(), -6.0));
        std::fs::remove_dir_all(dir).expect("remove fixture");
        out
    };
    let (moves, _notes) = same_on_1_and_n(f).expect("the five circles cut");
    // Each feed move belongs to the circle whose centre is nearest to its end point.
    let mut visits: Vec<f64> = Vec::new();
    for m in moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let dist = |c: &(f64, f64, f64)| (c.0 - m.to.x).hypot(c.1 - m.to.y);
        let nearest = circles
            .iter()
            .min_by(|a, b| dist(a).total_cmp(&dist(b)))
            .expect("five circles");
        if visits.last() != Some(&nearest.2) {
            visits.push(nearest.2);
        }
    }
    assert_eq!(visits, pick.to_vec(), "observed visit order (radii, mm): {visits:?}");
}
