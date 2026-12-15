//! #5933: orbit frames with many operations' toolpaths on show. Fifteen
//! generated paths of about 1 100 moves each (about 16 500 moves, the
//! size of the report's job) and a large model mesh beside fig8. Each
//! measured frame turns the camera, then runs the shell's frame order:
//! the queue, the scene and its upload gate, the UI pass. Debug asserts
//! counts, never times; the times print (`--nocapture`, release for real
//! numbers).
//! Gate map: ui::egui_app, ui::path_overlay, ui::overlay_parts.
//! Provenance: our own frame-cost law over our own shell; no vendor
//! material consulted.

use std::time::{Duration, Instant};

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::OpType;
use camcraft_app::schema::Toolpath;

use super::frame_cost_probe::{create, fig8, run};
use super::*;
use crate::frame_cost::{self, Cost};

/// Operations of the report's job.
const OPS: usize = 15;
/// Moves per operation: 15 x 1 100 = 16 500, the report's "about 16 000".
const MOVES: usize = 1_100;
/// Orbit frames measured per state, after the warm-up frames.
const N: u32 = 8;
/// Grid cells per side of the large model: 2 x 300 x 300 = 180 000
/// triangles, a dense imported part.
const CELLS: usize = 300;

/// A wavy plate of `CELLS` x `CELLS` quads beside the seed, a mesh the
/// size a many-face STEP import tessellates to.
fn plate() -> Vec<Triangle> {
    let p = |i: usize, j: usize| {
        let (x, y) = (i as f64 * 0.5, j as f64 * 0.5);
        Point3::new(-250.0 + x, y, 5.0 + (x * 0.3).sin() + (y * 0.2).cos())
    };
    let mut t = Vec::with_capacity(2 * CELLS * CELLS);
    for i in 0..CELLS {
        for j in 0..CELLS {
            t.push(Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)));
            t.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1)));
        }
    }
    t
}

pub(super) fn op_name(i: usize) -> String {
    format!("Orbit face {i}")
}

/// The large plate beside fig8.
pub(super) fn add_plate(h: &mut Harness<'static, ShellUi>) {
    run(h, |st| {
        st.history.execute(&st.world, ImportModel::from_mesh("plate", Mesh::from_facets(plate())));
    });
}

/// Fifteen generated Face paths, each repeated layer by layer to
/// [`MOVES`] moves, all shown, nothing selected.
pub(super) fn add_ops(h: &mut Harness<'static, ShellUi>) {
    for i in 0..OPS {
        let name = op_name(i);
        create(h, &name, OpType::Face, Vec::new());
        run(h, |st| st.pending.push_back(CommandKind::GenerateOperation(name.clone())));
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, &name).expect("op");
        let tp = model::toolpath_of(&st.world, &e).unwrap_or_else(|| panic!("{name} generates: {}", st.status));
        assert!(!tp.path.moves.is_empty(), "{name} has moves");
        let mut path = tp.path.clone();
        let layer = path.moves.clone();
        while path.moves.len() < MOVES {
            path.moves.extend_from_slice(&layer);
        }
        path.moves.truncate(MOVES);
        e.entity_view(&st.world).set(Toolpath::new(path, tp.warnings.clone()));
    }
    run(h, |st| {
        st.show_all_paths = true;
        st.pending.push_back(CommandKind::Select(None));
    });
}

/// What N orbit frames cost.
pub(super) struct Orbit {
    pub costs: Vec<Cost>,
    /// `commands`, `scene` (collect + upload gate + the old gate's
    /// digest), `ui` wall time.
    pub phases: [Duration; 3],
    /// Path line builds over the N frames.
    pub line_builds: u64,
    /// Frames whose upload gate saw a changed scene.
    pub uploads: u32,
    /// Feature digests (facet walks of the geometry signature) and body
    /// bound walks over the N frames.
    pub digests: u64,
    pub bound_walks: u64,
}

/// Warm up, then measure N frames that each turn the camera a little.
pub(super) fn orbit(h: &mut Harness<'static, ShellUi>) -> Orbit {
    h.run_steps(3);
    let mut gate = crate::egui_app::scene_gate::SceneGate::default();
    let warm = world::collect(&h.state().state);
    let _ = gate.changed(&warm);
    drop(warm);
    let before = h.state().state.frame_cache.paths.line_builds();
    let (digests0, bounds0) = (model::feature_digests(), h.state().state.frame_cache.extents.walks());
    let mut phases = [Duration::ZERO; 3];
    let mut uploads = 0;
    let ((), costs) = frame_cost::record(|| {
        for _ in 0..N {
            let t0 = Instant::now();
            h.state_mut().state.cam.orbit(4.0, 1.5);
            h.state_mut().state.drain_actions();
            let t1 = Instant::now();
            let scene = frame_cost::time("scene/collect", || world::collect(&h.state().state));
            if frame_cost::time("scene/gate", || gate.changed(&scene)) {
                uploads += 1;
            }
            // The gate before #5933: the content digest on every frame.
            frame_cost::time("old gate: scene/digest", || std::hint::black_box(scene.digest()));
            frame_cost::time("scene/drop", || drop(scene));
            let t2 = Instant::now();
            h.step();
            let t3 = Instant::now();
            for (k, d) in [t1 - t0, t2 - t1, t3 - t2].into_iter().enumerate() {
                phases[k] += d;
            }
        }
    });
    let line_builds = h.state().state.frame_cache.paths.line_builds() - before;
    let digests = model::feature_digests() - digests0;
    let bound_walks = h.state().state.frame_cache.extents.walks() - bounds0;
    Orbit { costs, phases, line_builds, uploads, digests, bound_walks }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0 / f64::from(N)
}

pub(super) fn report(what: &str, o: &Orbit) {
    println!(
        "== {what}: commands {:.2} ms, scene {:.2} ms, ui {:.2} ms per frame; {} line builds, {} uploads, {} feature digests, {} bound walks per {N} frames",
        ms(o.phases[0]),
        ms(o.phases[1]),
        ms(o.phases[2]),
        o.line_builds,
        o.uploads,
        o.digests,
        o.bound_walks
    );
    let mut costs = o.costs.clone();
    costs.sort_by_key(|c| std::cmp::Reverse(c.total));
    for c in costs.iter().take(24) {
        println!("   {:<40} {:>9.3} ms  {:>5.1}x", c.name, ms(c.total), f64::from(c.count) / f64::from(N));
    }
}

/// #5933: an orbit frame builds no path line and uploads nothing, with
/// fifteen paths shown on a large part. The times print.
#[test]
fn orbit_frames_with_many_paths_name_their_costs() {
    let mut h = fig8();
    run(&mut h, |st| st.pending.push_back(CommandKind::Select(None)));
    let bare = orbit(&mut h);
    report("fig8 and the seed, orbit", &bare);
    add_plate(&mut h);
    let plate = orbit(&mut h);
    report("+ the large plate, orbit", &plate);
    probe_calls(&h.state().state);
    add_ops(&mut h);
    let shown = orbit(&mut h);
    report("+ 15 paths shown, orbit", &shown);
    run(&mut h, |st| st.show_all_paths = false);
    let hidden = orbit(&mut h);
    report("paths hidden, orbit", &hidden);
    for (what, o) in [("bare", &bare), ("plate", &plate), ("shown", &shown), ("hidden", &hidden)] {
        assert_eq!(o.line_builds, 0, "{what}: an orbit frame builds no path line");
        assert_eq!(o.uploads, 0, "{what}: an orbit frame uploads no scene buffer");
        assert_eq!(o.bound_walks, 0, "{what}: an orbit frame walks no body's triangles");
    }
}

/// Single calls the UI pass makes per operation, timed beside the plate.
fn probe_calls(st: &State) {
    const K: u32 = 50;
    let op = model::find_by_name(&st.world, "Contour1").expect("seed op");
    let plate = model::find_by_name(&st.world, "plate").expect("plate");
    let t = Instant::now();
    for _ in 0..K {
        std::hint::black_box(camcraft_app::operation::status_of(&st.world, &op));
    }
    let status = t.elapsed();
    let d0 = model::feature_digests();
    let t = Instant::now();
    for _ in 0..K {
        std::hint::black_box(model::geometry_signature(&st.world, &plate));
    }
    let sig = t.elapsed();
    println!(
        "== single calls: status_of {:.3} ms, geometry_signature(plate) {:.3} ms ({} feature digests in {K} calls)",
        status.as_secs_f64() * 1000.0 / f64::from(K),
        sig.as_secs_f64() * 1000.0 / f64::from(K),
        model::feature_digests() - d0
    );
}
