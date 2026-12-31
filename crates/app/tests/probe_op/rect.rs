//! #6144 acceptance: the Probe operation's rectangular boss (web) and
//! rectangular pocket (slot) modes. Two opposite touches on each axis
//! with a size, inward for a boss and outward from the centre for a
//! pocket; a zero size skips its axis. The stylus laws judge the touches
//! as they judge every other mode, the Tormach post writes the centre
//! and the size (#6143's size record), a post that reads no size sets the
//! centre, and the size files with the op (an older file without it still
//! loads).
//!
//! Provenance: general touch-probe practice (a width is the distance of
//! opposite touches); our own fixtures.
//!
//! Gate map (M4.4): covers motion::probing (RectBoss, RectPocket),
//! app::operation (probe_op), app::posting, app::project (probe DTO).

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::probing::{probe_cycle, ProbeDir, ProbeMode, ProbeParams};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::probe_tool;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::{posting, project};

const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");

fn cycle(mode: ProbeMode, size: [f64; 2]) -> ProbeParams {
    ProbeParams {
        mode,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: Point3::new(30.0, 30.0, 20.0),
        radius: 0.0,
        size,
        ball_diameter: 4.0,
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        clearance_z: 50.0,
    }
}

fn measures(t: &camcraft_app::cl::Toolpath) -> Vec<Point3> {
    t.probes.iter().filter(|p| p.measure.is_some()).map(|p| t.moves[p.index].to).collect()
}

fn close(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

#[test]
fn rect_modes_lay_down_two_opposite_touches_on_each_axis() {
    let (r, z) = (2.0, 17.0 - 2.0); // ball radius; the tip at depth 3 under Z 20
    // A 20 x 12 boss: the ball trips a radius outside each wall.
    let t = probe_cycle(&cycle(ProbeMode::RectBoss, [20.0, 12.0])).expect("rect boss");
    let want = [
        Point3::new(40.0 + r, 30.0, z),
        Point3::new(20.0 - r, 30.0, z),
        Point3::new(30.0, 36.0 + r, z),
        Point3::new(30.0, 24.0 - r, z),
    ];
    let m = measures(&t);
    assert_eq!(m.len(), 4, "{m:?}");
    for (k, w) in want.iter().enumerate() {
        assert!(close(m[k], *w), "boss touch {k}: {:?} != {w:?}", m[k]);
    }
    assert_eq!(t.probes.len(), 8, "each touch seeks then measures");
    assert!(t.probes.iter().all(|p| p.is_sane(&t.moves)));
    // The stylus never descends inside the boss outline.
    for mv in &t.moves {
        let inside = (mv.to.x - 30.0).abs() < 10.0 + r - 1e-9 && (mv.to.y - 30.0).abs() < 6.0 + r - 1e-9;
        assert!(mv.to.z >= 49.0 || !inside, "inside the boss at {:?}", mv.to);
    }

    // A 20 x 12 pocket: the ball trips a radius inside each wall.
    let t = probe_cycle(&cycle(ProbeMode::RectPocket, [20.0, 12.0])).expect("rect pocket");
    let want = [
        Point3::new(40.0 - r, 30.0, z),
        Point3::new(20.0 + r, 30.0, z),
        Point3::new(30.0, 36.0 - r, z),
        Point3::new(30.0, 24.0 + r, z),
    ];
    let m = measures(&t);
    for (k, w) in want.iter().enumerate() {
        assert!(close(m[k], *w), "pocket touch {k}: {:?} != {w:?}", m[k]);
    }
    // Entered once at its centre, as a bore: below the safe plane the
    // stylus stays inside the pocket and never rapids.
    for mv in t.moves.iter().filter(|mv| mv.to.z < 49.0) {
        assert!((mv.to.x - 30.0).abs() <= 10.0 - r + 1e-9 && (mv.to.y - 30.0).abs() <= 6.0 - r + 1e-9, "{:?}", mv.to);
        assert_ne!(mv.kind, MoveKind::Rapid, "no rapid below the safe plane: {:?}", mv.to);
    }

    // A slot probed across its width in Y only: two touches.
    let t = probe_cycle(&cycle(ProbeMode::RectPocket, [0.0, 12.0])).expect("slot");
    let m = measures(&t);
    assert_eq!(m.len(), 2, "{m:?}");
    assert!(close(m[0], Point3::new(30.0, 36.0 - r, z)) && close(m[1], Point3::new(30.0, 24.0 + r, z)), "{m:?}");
}

#[test]
fn degenerate_rectangles_are_refused_by_name() {
    let refused = |mode, size: [f64; 2]| probe_cycle(&cycle(mode, size)).expect_err("refused").to_string();
    for mode in [ProbeMode::RectBoss, ProbeMode::RectPocket] {
        assert!(refused(mode, [0.0, 0.0]).contains("needs a size in X or in Y"), "{mode:?}");
        assert!(refused(mode, [-5.0, 10.0]).contains("must not be negative"), "{mode:?}");
        assert!(refused(mode, [f64::NAN, 10.0]).contains("finite"), "{mode:?}");
    }
    // A 6 mm slot leaves no room for the 4 mm ball and its 1 mm back-off.
    let e = refused(ProbeMode::RectPocket, [20.0, 6.0]);
    assert!(e.contains("6.000 mm wide in Y") && e.contains("stylus ball"), "{e}");
    // A web of the same width is probed from outside: no such limit.
    assert!(probe_cycle(&cycle(ProbeMode::RectBoss, [20.0, 6.0])).is_ok());
}

/// A 40 x 40 x 20 stock box and the probe; the op probes the box itself
/// as a rectangular boss of `size`, its target the top centre.
fn rect_world(size: [f64; 2]) -> (World, History, OpParams) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, "PROBE-4", probe_tool(4.0, 30.0)).expect("tool"));
    let b = model::stock_world_aabb(&world).expect("stock box");
    let params = OpParams::Probe {
        clearance_z: Height::of(HeightReference::TopOfStock, 15.0),
        mode: ProbeMode::RectBoss,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [(b.min.x + b.max.x) * 0.5, (b.min.y + b.max.y) * 0.5, b.max.z],
        radius: 0.0,
        size,
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: Some(0),
        tolerance: 0.5,
    };
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PROBE-4", SrcRef::Stock, params.clone()).expect("create"));
    (world, h, params)
}

/// `params` as the rectangle `mode` of `size`.
fn as_rect(params: &OpParams, to: ProbeMode, of: [f64; 2]) -> OpParams {
    let mut p = params.clone();
    if let OpParams::Probe { mode, size, .. } = &mut p {
        (*mode, *size) = (to, of);
    }
    p
}

/// Review of 16af2ff0b: a rectangle the cycle refuses is refused when the
/// operation is made or edited, in the cycle's own words - with the
/// mounted 4 mm ball and the 1 mm back-off - and never first at Generate.
#[test]
fn the_command_doors_refuse_a_degenerate_rectangle_by_name() {
    use ProbeMode::{RectBoss, RectPocket};
    let (world, mut h, params) = rect_world([40.0, 40.0]);
    let cases = [
        (RectBoss, [0.0, 0.0], "needs a size in X or in Y"),
        (RectPocket, [0.0, 0.0], "needs a size in X or in Y"),
        (RectBoss, [-5.0, 10.0], "a rectangular size must not be negative"),
        (RectPocket, [20.0, 6.0], "a pocket 6.000 mm wide in Y has no room for a 4.000 mm stylus ball"),
        (RectPocket, [6.0, 0.0], "a pocket 6.000 mm wide in X has no room for a 4.000 mm stylus ball"),
    ];
    for (mode, size, name) in cases {
        let bad = as_rect(&params, mode, size);
        let made = CreateOperation::new(&world, "Probe2", "PROBE-4", SrcRef::Stock, bad.clone()).err().map(|e| e.to_string());
        assert!(made.as_deref().is_some_and(|e| e.contains(name)), "create {mode:?} {size:?}: {made:?}");
        let edited = EditOperationParams::new(&world, "Probe1", bad).err().map(|e| e.to_string());
        assert!(edited.as_deref().is_some_and(|e| e.contains(name)), "edit {mode:?} {size:?}: {edited:?}");
    }
    // The doors stay open for what the cycle takes: a web of the slot's
    // width (probed from outside), a slot with room, one axis skipped.
    for (mode, size) in [(RectBoss, [20.0, 6.0]), (RectPocket, [20.0, 12.0]), (RectPocket, [0.0, 6.5])] {
        let good = as_rect(&params, mode, size);
        assert!(CreateOperation::new(&world, "Probe2", "PROBE-4", SrcRef::Stock, good.clone()).is_ok(), "create {mode:?} {size:?}");
        h.execute(&world, EditOperationParams::new(&world, "Probe1", good.clone()).expect("edit"));
        let e = model::find_by_name(&world, "Probe1").expect("op");
        assert_eq!(model::operation_of(&world, &e).expect("op").params, good);
    }
}

fn generate(world: &World, h: &mut History) -> Vec<Warning> {
    h.execute(world, GenerateOperation::new(world, "Probe1").expect("generate"));
    let e = model::find_by_name(world, "Probe1").expect("op");
    model::toolpath_of(world, &e).expect("cached").warnings
}

#[test]
fn the_stylus_laws_judge_the_rectangle_touches() {
    // The true size: the touches are tangent, clean.
    let (world, mut h, _) = rect_world([40.0, 40.0]);
    let warns = generate(&world, &mut h);
    assert!(warns.is_empty(), "tangent touches are clean: {warns:?}");
    // A nominal 10 mm under the real block: each seek drives the ball
    // through the material - the protected-move law convicts it.
    let (world, mut h, _) = rect_world([30.0, 40.0]);
    let warns = generate(&world, &mut h);
    assert!(warns.iter().any(|w| matches!(w, Warning::Gouge { .. })), "{warns:?}");
}

#[test]
fn tormach_posts_the_size_and_fanuc_posts_the_centre() {
    let (world, mut h, _) = rect_world([40.0, 40.0]);
    generate(&world, &mut h);
    let path = std::env::temp_dir().join(format!("camcraft_probe_rect_{}.nc", std::process::id()));
    let ok = posting::post_script(&world, &path, TORMACH).expect("tormach posts the rectangle");
    // #6143's size record: the sizes follow the two deviations.
    assert!(ok.program.contains("#192=[[#100-#103]-44]\n"), "40 mm + the 4 mm ball: {}", ok.program);
    assert!(ok.program.contains("(DEBUG, PROBE Y DIA ERROR #193 MM)"), "{}", ok.program);
    assert!(ok.program.contains("G10 L20 P1 X[#5420-#190] Y[#5421-#191]"), "{}", ok.program);
    let _ = std::fs::remove_file(&path);
    // A post that reads no size still sets the centre from the four touches.
    let fanuc = posting::post_script(&world, &path, FANUC).expect("fanuc posts the rectangle's centre");
    let measures = fanuc.program.lines().filter(|l| l.starts_with("G31 ") && l.ends_with(" F30.")).count();
    assert_eq!(measures, 4, "four measuring touches: {}", fanuc.program);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_size_files_with_the_op_and_an_older_file_loads_without_it() {
    let (world, _h, params) = rect_world([40.0, 30.0]);
    let path = std::env::temp_dir().join(format!("camcraft_probe_rect_rt_{}.camproj", std::process::id()));
    project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    assert!(text.contains("\"rect_boss\""), "the mode files by name");
    let world2 = new_world();
    project::load(&world2, &path).expect("load");
    let e = model::find_by_name(&world2, "Probe1").expect("op");
    assert_eq!(model::operation_of(&world2, &e).expect("op").params, params);

    // The same op from a file written before #6144: a bore, no size key.
    let mut v: serde_json::Value = serde_json::from_str(&text).expect("json");
    let probe = probe_obj(&mut v).expect("the probe params in the file");
    assert_eq!(probe.get("size"), Some(&serde_json::json!([40.0, 30.0])), "the size files");
    probe.remove("size");
    probe.insert("mode".into(), serde_json::json!("bore"));
    std::fs::write(&path, v.to_string()).expect("write old");
    let world3 = new_world();
    project::load(&world3, &path).expect("an older file loads");
    let e = model::find_by_name(&world3, "Probe1").expect("op");
    let OpParams::Probe { mode, size, .. } = model::operation_of(&world3, &e).expect("op").params else {
        panic!("a probe")
    };
    assert_eq!((mode, size), (ProbeMode::Bore, [0.0, 0.0]));
    // And a probe with no rectangle files no size key.
    project::save(&world3, &path).expect("save again");
    let mut again: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    let probe = probe_obj(&mut again).expect("the probe params in the file");
    assert!(!probe.contains_key("size"), "no size key without a rectangle: {probe:?}");
    let _ = std::fs::remove_file(&path);
}

/// The probe params object of a project file: the object that holds
/// `"mode"`, `"dir_y"` and `"tolerance"` (only the probe has the three).
fn probe_obj(v: &mut serde_json::Value) -> Option<&mut serde_json::Map<String, serde_json::Value>> {
    let here = v.as_object().is_some_and(|m| ["mode", "tolerance", "dir_y"].iter().all(|k| m.contains_key(*k)));
    if here {
        return v.as_object_mut();
    }
    match v {
        serde_json::Value::Object(m) => m.values_mut().find_map(probe_obj),
        serde_json::Value::Array(a) => a.iter_mut().find_map(probe_obj),
        _ => None,
    }
}
