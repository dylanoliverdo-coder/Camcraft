//! #9631: a new turning operation feeds what its insert states for one
//! turn. A new Facing took the fixed start values (1200 and 300 mm/min),
//! and the lathe posts divided them by the speed of the insert: F0.6 where
//! it states 0.15. Each turning kind is made here as a new operation on a
//! shipped example (its geometry and heights, no feed named), and the F
//! words are read in the text of Tormach Lathe and of Fanuc Lathe.
//!
//! Gate map (M4.4): covers app::turn_feed (the start feeds, the note),
//! app::operation::seed (seed_for_tool), app::commands
//! (CreateOperation::with_params_patch, EditOperationLinks,
//! SetWorkMaterial, PasteOperation), app::chip_pair (the note at the gate).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, DeleteOperation, EditOperationLinks, EditOperationParams, GenerateOperation, History, PasteOperation, SetStockMaterial, SetUnits,
    SetWorkMaterial,
};
use camcraft_app::cutting_turn;
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::model;
use camcraft_app::operation::{seed_for_tool, seed_params, OpParams};
use camcraft_app::post::{cnc, engine};
use camcraft_app::schema::Operation;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, TurningData, WorkMaterial};
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, posting, project, setup, turn_feed};

pub(super) const FANUC: &str = include_str!("../../../../assets/posts/fanuc-lathe.cps");
pub(super) const TORMACH: &str = include_str!("../../../../assets/posts/tormach-lathe.cps");

/// Each turning kind: its shipped example and the operation there.
pub(super) const KINDS: [(&str, &str); 12] = [
    ("cone-thread", "facing"),
    ("cone-thread", "profile_rough"),
    ("cone-thread", "profile_finish"),
    ("groove-part-off", "groove_rough"),
    ("groove-part-off", "groove_finish"),
    ("groove-part-off", "part"),
    ("contour-finishes", "chamfering"),
    ("contour-finishes", "multi_pass_turning"),
    ("taper-finish", "taper_turning"),
    ("bushing", "form_turning"),
    ("bushing", "boring_turning"),
    ("cone-thread", "threading"),
];

pub(super) fn machine(spindle_max: f64) -> Machine {
    Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(spindle_max),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    }
}

/// The kind word and the fields of `op`'s parameters, as the file writes them.
fn fields(op: &Operation) -> (String, Value) {
    let all = project::params_to_json(&op.params);
    let (kind, v) = all.as_object().and_then(|m| m.iter().next()).expect("a tagged kind");
    (kind.clone(), v.clone())
}

pub(super) fn op_named(world: &World, name: &str) -> Operation {
    model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).expect("operation")
}

/// The example up to its operation of `kind`, and that operation (taken out).
pub(super) fn example(case: &str, kind: &str) -> (World, History, Operation) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../examples/catalog/turning/{case}/{case}.camproj"));
    let world = new_world();
    project::open(&world, &std::fs::read_to_string(path).expect("example")).expect("opens");
    let ops: Vec<String> = setup::operation_order(&world).into_iter().map(|(n, _)| n).collect();
    let at = ops.iter().position(|n| fields(&op_named(&world, n)).0 == kind).unwrap_or_else(|| panic!("{case} has a {kind}"));
    let op = op_named(&world, &ops[at]);
    let mut h = History::default();
    for name in ops[at..].iter().rev() {
        h.execute(&world, DeleteOperation::new(&world, name).expect("delete"));
    }
    (world, h, op)
}

/// The tool of `op`, as `change` states it, in the document as INS.
pub(super) fn with_insert(world: &World, h: &mut History, op: &Operation, change: impl FnOnce(&mut Tool)) -> Tool {
    let mut tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)).expect("its tool");
    tool.cutting.clear();
    change(&mut tool);
    h.execute(world, AddTool::new(world, "INS", tool.clone()).expect("insert"));
    tool
}

/// A new operation NEW of the kind of `op` with INS: the start values, and
/// `op`'s own fields over them but for the feeds. The road of MCP
/// `add_operation` and of the ribbon.
pub(super) fn new_like(world: &World, h: &mut History, op: &Operation, tool: &Tool, more: &Value) {
    let mut params = seed_params(op.params.kind().ordinal());
    seed_for_tool(world, &mut params, tool);
    create(world, h, op, params, more).expect("create");
    h.execute(world, GenerateOperation::new(world, "NEW").expect("generate"));
}

/// NEW from the start values `params`, with `op`'s own fields but for the feeds.
fn create(world: &World, h: &mut History, op: &Operation, params: OpParams, more: &Value) -> Result<(), CommandError> {
    let mut patch = fields(op).1;
    let map = patch.as_object_mut().expect("fields");
    map.remove("feed");
    map.remove("plunge_feed");
    map.extend(more.as_object().expect("more fields").clone());
    h.execute(world, CreateOperation::with_params_patch(world, "NEW", "INS", op.src.clone(), params, Some(&patch))?);
    Ok(())
}

/// The section of NEW, the last one, in the text of a lathe post.
pub(super) fn section(world: &World, cps: &str, machine: &Machine) -> String {
    section_with(world, cps, machine, None)
}

/// [`section`] with the feed mode of the post.
pub(super) fn section_with(world: &World, cps: &str, machine: &Machine, feed_mode: Option<&str>) -> String {
    let out = run(world, cps, machine, feed_mode);
    let at = out.program.rfind("G96 ").or_else(|| out.program.rfind("G97 S")).unwrap_or_else(|| panic!("{:?} {}", out.warnings, out.program));
    out.program[at..].to_owned()
}

/// The document through a lathe script, with its refusals.
pub(super) fn run(world: &World, cps: &str, machine: &Machine, feed_mode: Option<&str>) -> engine::PostOutput {
    let records = posting::stream_records(world).expect("each operation has a path");
    let machine = posting::machine_value_for(&("lathe.mch".into(), Some(machine.clone())));
    let mut options = posting::program_options(world);
    if let Some(mode) = feed_mode {
        options["feedMode"] = json!(mode);
    }
    // What the Doosan post asks of its control; the other posts do not read these.
    let (units, step) = if options["Units"] == json!("inch") { ("inch", "0.0001in") } else { ("mm", "0.001mm") };
    for (key, value) in [
        ("gcodeSystem", "A"), ("machineUnits", units), ("dpiMode", "0"), ("leastInputIncrement", step), ("tWordDigits", "4"),
        ("spindlePWord", "none"), ("extendedOffsets", "0"), ("rigidTapOption", "disabled"), ("g76Format", "two-block"),
    ] {
        options[key] = json!(value);
    }
    engine::run_with(cps, &machine, &cnc::serialize(&records), &options).expect("posts")
}

/// The F words of `text`, in order, each value one time.
pub(super) fn f_words(text: &str) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for v in text.split_whitespace().filter_map(|w| w.strip_prefix('F')?.parse().ok()) {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

pub(super) fn stated(rpm: f64, per_turn: f64) -> impl FnOnce(&mut Tool) {
    move |t| {
        t.rpm = rpm;
        t.feed = per_turn * rpm;
        t.turning = Some(TurningData { vc: 150.0, feed_per_rev: per_turn, max_rpm: Some(3000.0) });
    }
}

#[test]
fn each_new_turning_kind_posts_the_feed_per_turn_of_its_insert() {
    let mut wrong = Vec::new();
    for (case, kind) in KINDS {
        for rpm in [1000.0, 2000.0] {
            let (world, mut h, op) = example(case, kind);
            let tool = with_insert(&world, &mut h, &op, stated(rpm, 0.15));
            new_like(&world, &mut h, &op, &tool, &json!({}));
            // A blade and a gauge go into the work at the plunge feed; a thread has its lead, 1.5.
            let (tormach, fanuc): (&[f64], &[f64]) = match kind {
                "groove_rough" | "groove_finish" | "part" | "form_turning" => (&[0.075], &[0.075]),
                "threading" => (&[0.075], &[0.075, 1.5]),
                _ => (&[0.075, 0.15], &[0.075, 0.15]),
            };
            for (what, cps, want) in [("Tormach Lathe", TORMACH, tormach), ("Fanuc Lathe", FANUC, fanuc)] {
                let f = f_words(&section(&world, cps, &machine(12000.0)));
                println!("{kind} | S{rpm} | {what} | {f:?}");
                if f != want {
                    wrong.push(format!("{kind}, S{rpm}, {what}: F {f:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "each insert states 0.15:\n{}", wrong.join("\n"));
}

/// A new Facing with INS as `change` states it: the document and the tool.
pub(super) fn facing(more: &Value, change: impl FnOnce(&mut Tool)) -> (World, History, Operation) {
    let (world, mut h, op) = example("cone-thread", "facing");
    let tool = with_insert(&world, &mut h, &op, change);
    new_like(&world, &mut h, &op, &tool, more);
    (world, h, op)
}

/// The F words of NEW, which the two posts write alike.
fn posted(world: &World, spindle_max: f64) -> Vec<f64> {
    let [t, f] = [TORMACH, FANUC].map(|cps| f_words(&section(world, cps, &machine(spindle_max))));
    assert_eq!(t, f, "Tormach and Fanuc");
    t
}

pub(super) fn feeds(world: &World) -> (f64, f64) {
    cutting_turn::turn_feeds_mut(&mut op_named(world, "NEW").params).map(|(f, p)| (*f, *p)).expect("turning feeds")
}

/// The notes of the gate on NEW; a note never is a refusal.
pub(super) fn notes(world: &World) -> Vec<String> {
    assert_eq!(chip_pair::problems(world), Vec::<String>::new(), "a note never holds the post");
    chip_pair::warnings(world).into_iter().filter(|w| w.op == "NEW").map(|w| w.message).collect()
}

#[test]
fn the_speed_and_its_limits_do_not_change_the_feed_per_turn() {
    for (rpm, spindle_max) in [(500.0, 12000.0), (1000.0, 12000.0), (3000.0, 12000.0), (3000.0, 800.0)] {
        let (world, _h, _) = facing(&json!({}), stated(rpm, 0.15));
        assert_eq!(posted(&world, spindle_max), [0.075, 0.15], "S{rpm} on a spindle of {spindle_max}");
        assert_eq!(notes(&world), Vec::<String>::new());
    }
}

#[test]
fn an_inch_program_has_the_same_feed_per_turn() {
    let (world, mut h, op) = example("cone-thread", "facing");
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    let tool = with_insert(&world, &mut h, &op, stated(2000.0, 0.15));
    new_like(&world, &mut h, &op, &tool, &json!({}));
    let mut inch = machine(12000.0);
    inch.units = Some("inch".into());
    // 0.15 mm = 0.0059055 in, 0.075 mm = 0.0029528 in.
    assert_eq!(f_words(&section(&world, FANUC, &inch)), [0.003, 0.0059]);
    assert_eq!(f_words(&section(&world, TORMACH, &inch)), [0.00295, 0.00591]);
    set_feeds(&world, &mut h, 330.0, 150.0);
    assert!(notes(&world)[0].contains("0.00650 in per turn at 2000 rpm, above the 0.00591 in"), "{:?}", notes(&world));
}

#[test]
fn an_insert_with_a_feed_and_a_fixed_speed_gives_that_pair() {
    for (feed, want) in [(300.0, [0.15, 0.3]), (30.0, [0.015, 0.03])] {
        let (world, _h, _) = facing(&json!({}), |t| (t.rpm, t.feed, t.turning) = (1000.0, feed, None));
        assert!(section(&world, FANUC, &machine(12000.0)).starts_with("G97 S1000"));
        assert_eq!(posted(&world, 12000.0), want);
    }
    // The turning data speak before the general feed of the tool, and nothing unusable does.
    let (world, _h, _) = facing(&json!({}), |t| {
        stated(2000.0, 0.15)(t);
        t.feed = 30.0;
    });
    assert_eq!(posted(&world, 12000.0), [0.075, 0.15]);
    let mut t = model::find_by_name(&world, "INS").and_then(|e| model::tool_of(&world, &e)).expect("INS");
    t.turning = Some(TurningData { vc: 150.0, feed_per_rev: 9.0, max_rpm: None });
    assert_eq!(turn_feed::stated(&t, None), Some(0.015));
}

#[test]
fn an_operation_with_its_own_speed_feeds_per_turn_too_and_a_typed_feed_stays() {
    let (world, _h, _) = facing(&json!({ "spindle_rpm": 500.0 }), stated(2000.0, 0.15));
    assert!(section(&world, FANUC, &machine(12000.0)).starts_with("G97 S500"));
    assert_eq!(posted(&world, 12000.0), [0.075, 0.15]);
    let (world, _h, _) = facing(&json!({ "spindle_rpm": 500.0, "feed": 20.0 }), stated(2000.0, 0.15));
    assert_eq!(posted(&world, 12000.0), [0.075, 0.04]);
}

pub(super) fn steel(rpm: f64, feed: f64) -> CuttingRow {
    CuttingRow::plain(Some(WorkMaterial::MildSteel), rpm, feed)
}

#[test]
fn a_row_of_the_material_can_lower_the_feed_and_never_raise_it() {
    for (row, want) in [(steel(1000.0, 100.0), [0.05, 0.1]), (steel(1000.0, 400.0), [0.075, 0.15])] {
        let (world, mut h, op) = example("cone-thread", "facing");
        h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("steel"));
        let tool = with_insert(&world, &mut h, &op, |t| {
            stated(2000.0, 0.15)(t);
            t.cutting = vec![CuttingRow::plain(None, 2000.0, 300.0), row];
        });
        new_like(&world, &mut h, &op, &tool, &json!({}));
        assert_eq!(posted(&world, 12000.0), want, "{row:?}");
    }
}

pub(super) fn set_feeds(world: &World, h: &mut History, feed: f64, plunge: f64) {
    let mut p = op_named(world, "NEW").params;
    if let Some((f, d)) = cutting_turn::turn_feeds_mut(&mut p) {
        (*f, *d) = (feed, plunge);
    }
    h.execute(world, EditOperationParams::new(world, "NEW", p).expect("feeds"));
}

#[test]
fn another_insert_brings_its_own_feed_and_a_typed_number_stays() {
    let (world, mut h, _) = facing(&json!({}), stated(2000.0, 0.15));
    let mut slow = model::find_by_name(&world, "INS").and_then(|e| model::tool_of(&world, &e)).expect("INS");
    stated(1000.0, 0.05)(&mut slow);
    h.execute(&world, AddTool::new(&world, "SLOW", slow).expect("second insert"));
    let swap = |h: &mut History, to: &str| h.execute(&world, EditOperationLinks::new(&world, "NEW", Some(to), None).expect("swap"));
    // The feeds of the first insert, the fixed start values of an old file, and one typed number.
    for ((feed, plunge), want) in [((300.0, 150.0), (50.0, 25.0)), ((1200.0, 300.0), (50.0, 25.0)), ((40.0, 150.0), (40.0, 25.0)), ((90.0, 10.0), (90.0, 10.0))] {
        set_feeds(&world, &mut h, feed, plunge);
        swap(&mut h, "SLOW");
        assert_eq!(feeds(&world), want, "from {feed} and {plunge}");
        assert_eq!(notes(&world).len(), usize::from(want.0 > 50.0), "0.09 is above 0.05: {:?}", notes(&world));
        assert!(h.undo(&world));
        assert_eq!(feeds(&world), (feed, plunge), "undo");
    }
    // At its own speed, 2000, the feed per turn of the other insert is another number.
    let (world, mut h, _) = facing(&json!({ "spindle_rpm": 2000.0 }), stated(1000.0, 0.15));
    let mut slow = model::find_by_name(&world, "INS").and_then(|e| model::tool_of(&world, &e)).expect("INS");
    stated(1000.0, 0.05)(&mut slow);
    h.execute(&world, AddTool::new(&world, "SLOW", slow).expect("second insert"));
    assert_eq!(feeds(&world), (300.0, 150.0));
    h.execute(&world, EditOperationLinks::new(&world, "NEW", Some("SLOW"), None).expect("swap"));
    assert_eq!(feeds(&world), (100.0, 50.0));
}

#[test]
fn another_material_keeps_the_feed_per_turn() {
    let rows = |t: &mut Tool| {
        stated(2000.0, 0.15)(t);
        t.cutting = vec![CuttingRow::plain(None, 2000.0, 300.0), steel(1000.0, 200.0)];
    };
    let low = |t: &mut Tool| {
        rows(t);
        t.cutting = vec![CuttingRow::plain(None, 2000.0, 300.0), steel(1000.0, 100.0)];
    };
    // At its own speed, 500, a row with 0.1 for one turn gives another number.
    let (world, mut h, _) = facing(&json!({ "spindle_rpm": 500.0 }), low);
    assert_eq!(feeds(&world), (75.0, 37.5));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("steel"));
    assert_eq!(feeds(&world), (50.0, 25.0));
    for (more, before, after) in [(json!({}), (300.0, 150.0), (150.0, 75.0)), (json!({ "feed": 40.0 }), (40.0, 150.0), (40.0, 75.0)), (json!({ "spindle_rpm": 2000.0 }), (300.0, 150.0), (300.0, 150.0))] {
        let (world, mut h, _) = facing(&more, rows);
        assert_eq!(feeds(&world), before, "{more}");
        h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("steel"));
        assert_eq!(feeds(&world), after, "{more}");
        assert!(h.undo(&world));
        assert_eq!(feeds(&world), before, "undo");
        h.execute(&world, SetStockMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("a steel bar"));
        assert_eq!(feeds(&world), after, "{more}, stated on the stock");
    }
}

#[test]
fn a_saved_operation_keeps_its_feeds_and_says_what_its_insert_states() {
    let (world, mut h, _) = facing(&json!({}), stated(2000.0, 0.15));
    // One step under the last digit of the program, and one over it.
    for (feed, plunge, said) in [(300.0, 150.0, None), (300.08, 150.0, None), (300.2, 150.0, Some("NEW: the feed is ")), (100.0, 400.0, Some("NEW: the plunge feed is 0.2000 mm"))] {
        set_feeds(&world, &mut h, feed, plunge);
        assert_eq!(notes(&world).first().map(|n| said.is_some_and(|s| n.starts_with(s))), said.map(|_| true), "{feed}, {plunge}: {:?}", notes(&world));
    }
    set_feeds(&world, &mut h, 1200.0, 300.0);
    h.execute(&world, GenerateOperation::new(&world, "NEW").expect("generate"));
    let path = std::env::temp_dir().join(format!("camcraft-9631-{}.camproj", std::process::id()));
    project::save(&world, &path).expect("save");
    let back = new_world();
    project::open(&back, &std::fs::read_to_string(&path).expect("read")).expect("open");
    let _ = std::fs::remove_file(&path);
    assert_eq!(feeds(&back), (1200.0, 300.0), "a saved file keeps its numbers");
    assert_eq!(posted(&back, 12000.0), [0.15, 0.6], "and its program");
    assert_eq!(
        notes(&back),
        ["NEW: the feed is 0.6000 mm per turn at 2000 rpm, above the 0.1500 mm that tool INS states - lower the feed, or state the higher feed on the tool"]
    );
    // A copy has the numbers and the note of its operation.
    let mut h = History::default();
    h.execute(&back, PasteOperation::new(&back, "COPY", op_named(&back, "NEW"), Vec::new()).expect("copy"));
    assert_eq!(chip_pair::warnings(&back).iter().filter(|w| w.op == "COPY").count(), 1);
}

#[test]
fn an_insert_without_a_feed_keeps_the_start_values_and_the_operation_says_so() {
    let (world, mut h, _) = facing(&json!({}), stated(2000.0, 0.15));
    let e = model::find_by_name(&world, "INS").expect("INS");
    let none = Tool { feed: 0.0, turning: None, ..model::tool_of(&world, &e).expect("tool") };
    assert_eq!(turn_feed::stated(&none, None), None);
    let mut p = seed_params(op_named(&world, "NEW").params.kind().ordinal());
    seed_for_tool(&world, &mut p, &none);
    assert_eq!(cutting_turn::turn_feeds_mut(&mut p).map(|(f, d)| (*f, *d)), Some((1200.0, 300.0)), "no feed is made up");
    e.entity_view(&world).set(camcraft_app::schema::ToolDef { tool: none, number: Some(1) });
    set_feeds(&world, &mut h, 1200.0, 300.0);
    assert!(notes(&world)[0].contains("states no feed per turn, so the feed of this operation is a start value"), "{:?}", notes(&world));
    set_feeds(&world, &mut h, 100.0, 50.0);
    assert_eq!(notes(&world), Vec::<String>::new(), "typed feeds are no start values");
    // Without a speed there is no feed per turn to judge.
    let still = Tool { rpm: 0.0, turning: Some(TurningData { vc: 150.0, feed_per_rev: 0.15, max_rpm: None }), ..model::tool_of(&world, &e).expect("tool") };
    e.entity_view(&world).set(camcraft_app::schema::ToolDef { tool: still, number: Some(1) });
    assert_eq!(notes(&world), Vec::<String>::new());
}
