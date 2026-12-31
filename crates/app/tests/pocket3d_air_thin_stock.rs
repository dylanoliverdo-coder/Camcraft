//! #5681: the Adaptive 3D Pocket enters a level by a plunge "in the air"
//! only where the tool's disc is clear of the real stock. The stock's
//! sliced footprint (16 Z samples) misses a thin feature that stands
//! between two slices - a flange, a skirt - and a face mill went down
//! through it with no plunge law. The air proof reads the stock's whole
//! silhouette instead, so such an entry takes the tool's own entry law
//! (a ramp or helix, or the named refusal of the plunge law).
//!
//! Gate map (#5681): covers app::operation (generate's Pocket3D arm,
//! air_stock), motion::machining3d (hsm, ladder, descent).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, Mesh, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use camcraft_app::machining3d::{Entry3D, AIR_ENTRY};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// The catalog's 10 mm end mill, marked not centre-cutting: a face mill.
const TOOL: &str = "EM-1000-4FL";
const FM: &str = "FM";
const R: f64 = 5.0;

/// A thin stock feature: the box `[x0, x1] x [y0, y1]` from `z0` to `z1`.
#[derive(Clone, Copy)]
struct Thin {
    x: (f64, f64),
    y: (f64, f64),
    z: (f64, f64),
}

/// One case: the part's half side and top, the stock body's half side and
/// top, the thin feature on it (or none), and the op's levels.
#[derive(Clone, Copy)]
struct Case {
    half: f64,
    part_top: f64,
    stock_top: f64,
    /// The op's top: the first level is one stepdown under it.
    op_top: f64,
    thin: Option<Thin>,
    stepdown: f64,
    leave: f64,
}

/// mkinney's probe on #5681: a 40 x 40 stock body to Z 60 with a 1 mm
/// flange at Z 30..31 out to Y -35 (the side where the levels start).
/// The op starts at Z 40 (levels Z 30 and Z 20) to keep the suite quick;
/// the probe's levels Z 50 and Z 40 stand over the flange and prove
/// nothing about it.
fn flange(on: bool) -> Case {
    let thin = Thin { x: (-20.0, 20.0), y: (-35.0, 20.0), z: (30.0, 31.0) };
    Case { half: 20.0, part_top: 20.0, stock_top: 60.0, op_top: 40.0, thin: on.then_some(thin), stepdown: 10.0, leave: 0.0 }
}

/// LiamJDL's probe on #5681: a 30 x 30 column to Z 26 with a 1 mm skirt
/// 60 x 60 at Z 20.6..21.6 all round it.
fn skirt(on: bool) -> Case {
    let thin = Thin { x: (-30.0, 30.0), y: (-30.0, 30.0), z: (20.6, 21.6) };
    Case { half: 15.0, part_top: 20.0, stock_top: 26.0, op_top: 26.0, thin: on.then_some(thin), stepdown: 3.0, leave: 0.3 }
}

/// The part under a stock copied from one body (the column plus the thin
/// feature), and the face mill.
fn world(c: Case) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let hf = c.half;
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-hf, -hf, 0.0), Point3::new(hf, hf, c.part_top))));
    let mut f = cube(Point3::new(-hf, -hf, 0.0), Point3::new(hf, hf, c.stock_top)).facets.to_vec();
    if let Some(t) = c.thin {
        f.extend(cube(Point3::new(t.x.0, t.y.0, t.z.0), Point3::new(t.x.1, t.y.1, t.z.1)).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(f)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, FM, Tool { center_cutting: false, ..t }).expect("tool"));
    (world, h)
}

fn adaptive(c: Case, entry: Entry3D) -> OpParams {
    OpParams::Pocket3D {
        pass_start: PassStart::Outside,
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: c.leave,
        clearance_z: Height::fixed(c.stock_top + 20.0),
        retract_z: None,
        top_z: Height::fixed(c.op_top),
        bottom_z: Height::fixed(c.part_top),
        stepdown: c.stepdown,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// The op's path and its verify findings, or its refusal.
fn generated(world: &World, h: &mut History, params: OpParams) -> Result<(Toolpath, Vec<String>), String> {
    h.execute(world, CreateOperation::new(world, "Rough", FM, SrcRef::Entity("part".into()), params).expect("op"));
    let g = GenerateOperation::new(world, "Rough").map_err(|e| e.to_string())?;
    h.execute(world, g);
    let e = model::find_by_name(world, "Rough").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    Ok((tp.path.clone(), tp.warnings.iter().map(|w| format!("{w:?}")).collect()))
}

/// The distance from `(x, y)` to the box `t` in XY (0 inside).
fn dist(t: &Thin, x: f64, y: f64) -> f64 {
    let dx = (t.x.0 - x).max(x - t.x.1).max(0.0);
    let dy = (t.y.0 - y).max(y - t.y.1).max(0.0);
    dx.hypot(dy)
}

/// The axial descents (a rapid or a plunge straight down) that go under
/// the thin feature's top with the tool's disc over it, before any move
/// has cut under that top: each goes down onto uncut metal with no ramp.
fn descents_onto_uncut(path: &Toolpath, t: &Thin) -> Vec<(f64, f64, f64)> {
    let top = t.z.1;
    let mut hits = Vec::new();
    for m in &path.moves {
        let under = m.to.z < top - 1e-6;
        let axial_down = m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z - 1e-6;
        if under && axial_down && m.kind != MoveKind::Feed {
            if dist(t, m.to.x, m.to.y) < R - 1e-6 {
                hits.push((m.to.x, m.to.y, m.to.z));
            }
        } else if under && m.kind == MoveKind::Feed {
            break; // metal under the top is cut from here on
        }
    }
    hits
}

/// Both probes of #5681 (the skirt with the helix entry too): no level is
/// entered by an axial descent onto the uncut thin feature. The face mill
/// takes its own entry law there (named), or the op is refused by name,
/// and the post gate's thin-stock law finds nothing to hold.
#[test]
fn an_adaptive_air_entry_never_goes_down_through_a_thin_stock_feature() {
    let cases = [("flange", flange(true), Entry3D::Plunge), ("skirt", skirt(true), Entry3D::Plunge), ("skirt", skirt(true), Entry3D::Helix)];
    let mut bad = Vec::new();
    for (what, c, entry) in cases {
        let (w, mut h) = world(c);
        let Some(t) = c.thin else { continue };
        match generated(&w, &mut h, adaptive(c, entry)) {
            Err(e) => assert!(!e.is_empty(), "{what} {entry:?}: a refusal says why"),
            Ok((path, warns)) => {
                let hits = descents_onto_uncut(&path, &t);
                if !hits.is_empty() {
                    bad.push(format!("{what} {entry:?}: axial descents onto the uncut {what}: {hits:?}"));
                }
                assert!(path.moves.iter().any(|m| m.to.z < t.z.1 - 1e-6), "{what} {entry:?}: the op cuts under the {what}");
                // The post gate's thin-stock law (d4) finds nothing.
                let held: Vec<_> = warns.iter().filter(|w| w.contains("CenterCutPlunge") || w.contains("RapidInStock")).collect();
                assert!(held.is_empty(), "{what} {entry:?}: {held:?}");
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The same stock bodies without the thin feature: the levels are still
/// entered from the air beside the stock (the proof is not a blanket
/// refusal of the air entry).
#[test]
fn without_the_thin_feature_the_air_entry_stays() {
    for (what, c) in [("flange", flange(false)), ("skirt", skirt(false))] {
        let (w, mut h) = world(c);
        let (path, _) = generated(&w, &mut h, adaptive(c, Entry3D::Plunge)).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(path.notes.iter().any(|n| n == AIR_ENTRY), "{what}: the level is entered from the air: {:?}", path.notes);
    }
}
