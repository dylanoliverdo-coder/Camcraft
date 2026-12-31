//! #2832: Face (staged), Trace, Engrave and Trochoidal Slot carry the
//! equal-steps ladder of #2012 in their `picks` value (`LadderPicks`) -
//! they have no `links` object to hold it. Off (the default, and every
//! earlier file) is the remainder ladder; on, the stepdown goes through
//! `machining2d::equal_stepdown` and the level law is the same one.
//!
//! Each kind is pinned on a depth its stepdown does not divide: the
//! levels of both modes, no level under the stated bottom, no step over
//! the stated stepdown; then undo, the project file key, the stamp and
//! the MCP `edit_operation` field.
//!
//! Provenance: our own fixtures (an 80 x 60 x 20 box stock, a 6 mm end
//! mill); dividing a depth into equal passes is general machining
//! practice.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::machining2d::TrochoidReturn;
use camcraft_app::mcp::Server;
use camcraft_app::operation::{self, Height, LadderPicks, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use flecs_ecs::prelude::World;
use serde_json::json;

use super::mcp;

const TOOL: &str = "EM-0600-4FL";
const KINDS: [&str; 4] = ["Face", "Trace", "Engrave", "Trochoidal slot"];

/// The kind's operation from `top` down to `bottom` by `stepdown`.
fn op(kind: &str, top: f64, bottom: f64, stepdown: f64, equal: bool) -> OpParams {
    let (clearance_z, top_z, bottom_z) = (Height::fixed(30.0), Height::fixed(top), Height::fixed(bottom));
    match kind {
        "Face" => OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 4.0,
            clearance_z,
            cut_z: bottom_z,
            top_z: Some(top_z),
            stepdown: Some(stepdown),
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: LadderPicks { equal_steps: equal, ..Default::default() },
        },
        "Trace" => OpParams::Trace {
            clearance_z,
            retract_z: None,
            top_z,
            bottom_z,
            stepdown,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            tilt: None,
            picks: LadderPicks { equal_steps: equal, ..Default::default() },
            edge: None,
        },
        "Engrave" => OpParams::Engrave {
            clearance_z,
            retract_z: None,
            top_z,
            bottom_z,
            stepdown,
            feed: 800.0,
            plunge_feed: 200.0,
            climb: true,
            tilt: None,
            picks: LadderPicks { equal_steps: equal, ..Default::default() },
        },
        // The lifted return rides the retract plane, over every level.
        _ => OpParams::TrochoidalSlot {
            a: Point2::new(-15.0, 0.0),
            b: Point2::new(15.0, 0.0),
            width: 10.0,
            loop_width: None,
            step: 0.8,
            max_engagement: 90.0,
            ret: TrochoidReturn::Retract,
            smoothing: 0.5,
            stock_to_leave: 0.0,
            clearance_z,
            retract_z: Some(Height::fixed(22.0)),
            top_z,
            bottom_z,
            stepdown,
            feed: 800.0,
            return_feed: 2000.0,
            plunge_feed: 200.0,
            climb: true,
            picks: LadderPicks { equal_steps: equal, ..Default::default() },
        },
    }
}

/// An 80 x 60 x 20 box stock (z 0..20) and the 6 mm end mill.
fn job() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    (world, h)
}

fn generated(params: OpParams) -> Toolpath {
    let (world, mut h) = job();
    h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Stock, params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
    let e = model::find_by_name(&world, "Op1").expect("op");
    model::toolpath_of(&world, &e).expect("cached path").path
}

/// The cut levels: the Z of each cutting move that keeps its Z, at or
/// under `top`, highest first.
fn levels(t: &Toolpath, top: f64) -> Vec<f64> {
    let mut zs: Vec<f64> = t
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && (m.from.z - m.to.z).abs() < 1e-9 && m.to.z <= top + 1e-6)
        .map(|m| m.to.z)
        .collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    zs
}

fn near(got: &[f64], want: &[f64]) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6)
}

/// The safety floor of both modes: nothing under `bottom` anywhere in
/// the path, the first bite (from the material's top) and every step
/// between levels at most `stepdown`, and the last level at `bottom`.
fn within_the_stated_numbers(kind: &str, t: &Toolpath, zs: &[f64], material_top: f64, bottom: f64, stepdown: f64) {
    let lowest = t.moves.iter().map(|m| m.to.z.min(m.from.z)).fold(f64::INFINITY, f64::min);
    assert!(lowest >= bottom - 1e-9, "{kind}: a move goes under the bottom {bottom}: {lowest}");
    let mut above = material_top;
    for z in zs {
        assert!(above - z <= stepdown + 1e-9, "{kind}: a step of {} is over the stepdown {stepdown}: {zs:?}", above - z);
        above = *z;
    }
    assert!(zs.last().is_some_and(|z| (z - bottom).abs() < 1e-9), "{kind}: the ladder ends at the bottom: {zs:?}");
}

/// Top Z is the stock top (20): 9 mm of depth, a 5 mm stepdown. The
/// remainder ladder steps 5 then 4, the equal ladder 4.5 twice.
#[test]
fn each_kind_cuts_the_levels_of_its_mode() {
    for kind in KINDS {
        let rem = generated(op(kind, 20.0, 11.0, 5.0, false));
        let rem_zs = levels(&rem, 20.0);
        within_the_stated_numbers(kind, &rem, &rem_zs, 20.0, 11.0, 5.0);
        assert!(near(&rem_zs, &[15.0, 11.0]), "{kind}: the remainder ladder: {rem_zs:?}");

        let eq = generated(op(kind, 20.0, 11.0, 5.0, true));
        let eq_zs = levels(&eq, 20.0);
        within_the_stated_numbers(kind, &eq, &eq_zs, 20.0, 11.0, 5.0);
        assert!(near(&eq_zs, &[15.5, 11.0]), "{kind}: the equal ladder: {eq_zs:?}");
    }
}

/// Top Z 2 mm under the stock top (#2004 keeps the level at Top Z): 7 mm
/// of depth, a 3 mm stepdown. The remainder ladder steps 3, 3, 1; the
/// equal ladder 7/3 three times - the same count, and the first bite
/// stays the 2 mm of stock over Top Z.
#[test]
fn each_kind_keeps_the_level_at_top_z_under_stock_in_both_modes() {
    for kind in KINDS {
        let rem = generated(op(kind, 18.0, 11.0, 3.0, false));
        let rem_zs = levels(&rem, 18.0);
        within_the_stated_numbers(kind, &rem, &rem_zs, 20.0, 11.0, 3.0);
        assert!(near(&rem_zs, &[18.0, 15.0, 12.0, 11.0]), "{kind}: the remainder ladder: {rem_zs:?}");

        let eq = generated(op(kind, 18.0, 11.0, 3.0, true));
        let eq_zs = levels(&eq, 18.0);
        let step = 7.0 / 3.0;
        within_the_stated_numbers(kind, &eq, &eq_zs, 20.0, 11.0, 3.0);
        assert!(near(&eq_zs, &[18.0, 18.0 - step, 18.0 - 2.0 * step, 11.0]), "{kind}: the equal ladder: {eq_zs:?}");
    }
}

/// A depth the stepdown divides is the same ladder in both modes, and a
/// Face that is not staged cuts its one level whatever the flag says.
#[test]
fn an_even_depth_and_an_unstaged_face_read_the_same_in_both_modes() {
    for kind in KINDS {
        let rem = levels(&generated(op(kind, 20.0, 10.0, 5.0, false)), 20.0);
        let eq = levels(&generated(op(kind, 20.0, 10.0, 5.0, true)), 20.0);
        assert!(near(&rem, &[15.0, 10.0]) && near(&eq, &rem), "{kind}: {rem:?} {eq:?}");
    }
    let one_level = |equal: bool| {
        let mut p = op("Face", 20.0, 11.0, 5.0, equal);
        if let OpParams::Face { top_z, stepdown, .. } = &mut p {
            (*top_z, *stepdown) = (None, None);
        }
        levels(&generated(p), 20.0)
    };
    assert!(near(&one_level(false), &[11.0]) && near(&one_level(true), &[11.0]));
}

fn mode_of(world: &World) -> bool {
    let e = model::find_by_name(world, "Op1").expect("op");
    model::operation_of(world, &e).expect("op").params.equal_steps()
}

#[test]
fn edit_sets_equal_steps_and_undo_restores_the_remainder_ladder() {
    for kind in KINDS {
        let (world, mut h) = job();
        h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Stock, op(kind, 20.0, 11.0, 5.0, false)).expect("create"));
        assert!(!mode_of(&world), "{kind}: the default is the remainder ladder");
        h.execute(&world, EditOperationParams::new(&world, "Op1", op(kind, 20.0, 11.0, 5.0, true)).expect("edit"));
        assert!(mode_of(&world), "{kind}: the edit sets it");
        h.undo(&world);
        assert!(!mode_of(&world), "{kind}: undo restores the remainder ladder");
        h.redo(&world);
        assert!(mode_of(&world), "{kind}: redo sets it again");
    }
}

/// Off writes no key, so a file of the default mode is the file every
/// earlier build wrote; on writes it and it reads back.
#[test]
fn the_project_file_writes_equal_steps_only_when_on_and_reads_it_back() {
    for (i, kind) in KINDS.iter().enumerate() {
        for equal in [false, true] {
            let (world, mut h) = job();
            h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Stock, op(kind, 20.0, 11.0, 5.0, equal)).expect("create"));
            let path = std::env::temp_dir().join(format!("camcraft-equal-steps-2832-{i}-{equal}-{}.camproj", std::process::id()));
            project::save(&world, &path).expect("save");
            let text = std::fs::read_to_string(&path).expect("read");
            assert_eq!(text.contains("\"equal_steps\""), equal, "{kind}: the key only when on");
            let back = new_world();
            project::load(&back, &path).expect("load");
            assert_eq!(mode_of(&back), equal, "{kind}: the mode reads back");
            project::save(&back, &path).expect("save again");
            assert_eq!(std::fs::read_to_string(&path).expect("read again"), text, "{kind}: the round trip is byte for byte");
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Drops every `equal_steps` key from a saved file: the file an earlier
/// build wrote, which never had the key.
fn strip_key(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(m) => {
            m.remove("equal_steps");
            m.values_mut().for_each(strip_key);
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(strip_key),
        _ => {}
    }
}

/// A file from before #2832 (no key) opens with the remainder ladder on
/// each kind, and cuts it.
#[test]
fn an_earlier_file_without_the_key_opens_with_the_remainder_ladder() {
    for (i, kind) in KINDS.iter().enumerate() {
        let (world, mut h) = job();
        h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Stock, op(kind, 20.0, 11.0, 5.0, true)).expect("create"));
        let path = std::env::temp_dir().join(format!("camcraft-equal-steps-2832-old-{i}-{}.camproj", std::process::id()));
        project::save(&world, &path).expect("save");
        let mut file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        strip_key(&mut file);
        std::fs::write(&path, file.to_string()).expect("write the earlier file");
        let back = new_world();
        project::load(&back, &path).expect("load");
        let _ = std::fs::remove_file(&path);
        assert!(!mode_of(&back), "{kind}: no key is the remainder ladder");
        let mut hb = History::default();
        hb.execute(&back, GenerateOperation::new(&back, "Op1").expect("generate"));
        let e = model::find_by_name(&back, "Op1").expect("op");
        let zs = levels(&model::toolpath_of(&back, &e).expect("cached path").path, 20.0);
        assert!(near(&zs, &[15.0, 11.0]), "{kind}: the remainder levels: {zs:?}");
    }
}

#[test]
fn the_stamp_tells_the_two_ladders_apart() {
    let (world, _h) = job();
    for kind in KINDS {
        let stamp = |equal: bool| operation::current_stamp(&world, TOOL, &SrcRef::Stock, &op(kind, 20.0, 11.0, 5.0, equal), "X", None);
        assert!(stamp(false).is_some(), "{kind}");
        assert_ne!(stamp(true), stamp(false), "{kind}: the mode moves every level, so it moves the stamp");
    }
}

/// The reading `ladder_stepdown` gives the generator: the kind's own flag.
#[test]
fn the_ladder_stepdown_reads_the_flag_of_each_kind() {
    for kind in KINDS {
        assert_eq!(op(kind, 20.0, 2.0, 5.0, false).ladder_stepdown(20.0, 2.0, 5.0), 5.0, "{kind}");
        assert_eq!(op(kind, 20.0, 2.0, 5.0, true).ladder_stepdown(20.0, 2.0, 5.0), 4.5, "{kind}");
    }
}

#[test]
fn mcp_edit_operation_reaches_equal_steps_on_each_kind() {
    let mut s = Server::new();
    assert!(!mcp(&mut s, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } })).0);
    assert!(!mcp(&mut s, "add_tool", json!({ "catalog": TOOL })).0);
    for kind in KINDS {
        let (err, r) = mcp(&mut s, "add_operation", json!({ "kind": kind, "tool": TOOL, "name": kind }));
        assert!(!err, "{r}");
        assert!(!r.to_string().contains("equal_steps"), "{kind}: a new operation has the remainder ladder: {r}");
        let (err, r) = mcp(&mut s, "edit_operation", json!({ "name": kind, "params": { "equal_steps": true } }));
        assert!(!err, "{kind}: the patch is taken: {r}");
        assert!(r.to_string().contains("\"equal_steps\":true"), "{kind}: the edited params carry it: {r}");
        let (err, r) = mcp(&mut s, "edit_operation", json!({ "name": kind, "params": { "equal_steps": false } }));
        assert!(!err, "{kind}: the patch back to the default is taken: {r}");
        assert!(!r.to_string().contains("\"equal_steps\":true"), "{kind}: the remainder ladder again: {r}");
        let (err, r) = mcp(&mut s, "undo", json!({}));
        assert!(!err, "{r}");
        let (err, r) = mcp(&mut s, "edit_operation", json!({ "name": kind, "params": {} }));
        assert!(!err && r.to_string().contains("\"equal_steps\":true"), "{kind}: one undo restores the edited mode: {r}");
    }
}
