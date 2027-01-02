//! #9884: the start feed of a new milling operation. The four cases of the issue (no material, a row for
//! the material, no row for it, a tool with no usable feed) by the MCP door and by the door of the window,
//! and what the operation says where its tool states no feed that can be used.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds (finding), app::chip_pair, app::mcp (add_operation).

use camcraft_app::commands::{AddTool, ChangeTool, EditOperationLinks, EditOperationParams, GenerateOperation, LoadMachine};
use camcraft_app::machine::Machine;
use camcraft_app::mcp::{LiveGate, LiveOptions, answer_live_with};
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::{KindInfo, seed_params};
use camcraft_app::schema::ToolDef;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{chip_pair, cutting, model, posting, project};
use flecs_ecs::core::EntityViewGet;
use serde_json::json;

use super::new_operations::{Doc, STEEL, index, tool};

/// A name, the material of the stock, the feed of the tool, and the feeds that run.
type Case = (&'static str, Option<WorkMaterial>, f64, (f64, f64));

const CASES: [Case; 6] = [
    ("no material", None, 600.0, (600.0, 150.0)),
    ("a row for the material", STEEL, 600.0, (410.0, 102.0)),
    ("no row for the material", Some(WorkMaterial::Brass), 600.0, (600.0, 150.0)),
    ("a tool without a feed", None, 0.0, (1200.0, 300.0)),
    ("a tool with a feed that is no number", None, f64::NAN, (1200.0, 300.0)),
    ("a tool with a high feed", None, 2500.0, (1200.0, 300.0)),
];

/// A tool that the kind `label` takes, with the feed `feed` and a row of F410 for mild steel.
fn for_kind(label: &str, feed: f64) -> Tool {
    let own = tool(4000.0, feed, &[(4000.0, 410.0)]);
    let shape = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect(name);
    let of = match label {
        "Slot Undercut" => catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == camcraft_app::tools::ToolKind::TSlot).expect("a T-slot cutter"),
        "2D Chamfer" | "V-Carve" | "Engrave" | "Deburr" | "Multi-Axis Deburr" => shape("CM-0600-90"),
        _ => return own,
    };
    Tool { rpm: own.rpm, feed: own.feed, cutting: own.cutting, tool_material: own.tool_material, ..of }
}

/// A row can give more than the start value, and it leaves that number stored. A tool without a row for the
/// material gives 1200 at most then, and the operation says the truth where a tool states no feed. A given
/// feed, and an operation without the mark (a file of before), are not touched.
#[test]
fn only_a_row_of_the_material_gives_more_than_the_start_value() {
    let brass = |feed: f64| Tool { cutting: vec![CuttingRow::plain(Some(WorkMaterial::Brass), 4000.0, 2500.0)], ..tool(4000.0, feed, &[]) };
    let high = |label: &str| {
        let mut d = Doc::new(brass(600.0), Some(WorkMaterial::Brass));
        d.add(index(label)).expect("an operation");
        assert_eq!((pair(&d.op().0.params), pair(&d.op().1.params)), (Some((2500.0, 300.0)), Some((2500.0, 300.0))), "{label}: the row");
        d
    };
    let mount = |d: &mut Doc, feed: f64| {
        d.h.execute(&d.w, AddTool::new(&d.w, "N", tool(4000.0, feed.max(1.0), &[])).expect("tool"));
        d.h.execute(&d.w, EditOperationLinks::new(&d.w, "Op", Some("N"), None).expect("another tool"));
        model::find_by_name(&d.w, "N").expect("N").entity_view(&d.w).get::<&mut ToolDef>(|t| t.tool.feed = feed);
    };
    let note = |d: &Doc| chip_pair::warning_texts(&d.w, None).into_iter().find(|t| t.contains("states no feed"));
    for (label, feed, want, says) in [
        ("2D Pocket", 2500.0, (1200.0, 300.0), None),
        ("2D Pocket", 600.0, (600.0, 150.0), None),
        ("2D Pocket", 0.0, (1200.0, 300.0), Some("so the start values run: F1200, and F300 to plunge")),
        // A Face stays as #9636 has it.
        ("Face", 2500.0, (2500.0, 300.0), None),
        ("Face", 0.0, (2500.0, 300.0), Some("so the stored values run: F2500, and F300 to plunge")),
    ] {
        let mut d = high(label);
        mount(&mut d, feed);
        assert_eq!((pair(&d.op().0.params), pair(&d.op().1.params)), (Some((2500.0, 300.0)), Some(want)), "{label} F{feed}");
        assert_eq!(note(&d).is_some(), says.is_some(), "{label} F{feed}");
        assert!(says.is_none_or(|s| note(&d).is_some_and(|n| n.contains(s))), "{label} F{feed}: {:?}", note(&d));
    }
    // A given feed, with each tool.
    for feed in [2500.0, 600.0, 0.0] {
        let mut d = high("2D Pocket");
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "feed": 3000.0, "plunge_feed": 500.0 })).expect("given"));
        mount(&mut d, feed);
        assert_eq!((pair(&d.op().1.params), d.op().2), (Some((3000.0, 500.0)), OpenFeeds::default()), "given, F{feed}");
    }
    // An operation of a file of before has no mark.
    let mut d = high("2D Pocket");
    let e = model::find_by_name(&d.w, "Op").expect("Op");
    open_feeds::set(&d.w, &e, OpenFeeds::default());
    mount(&mut d, 2500.0);
    let w = new_world();
    project::open(&w, &project::save_text(&d.w).expect("save")).expect("open");
    let e = model::find_by_name(&w, "Op").expect("Op");
    assert_eq!(model::operation_of(&w, &e).and_then(|op| pair(&op.params)), Some((2500.0, 300.0)), "a file of before");
}

/// `add_operation` of an agent gives the same numbers as the window.
#[test]
fn add_operation_gives_the_numbers_of_the_window() {
    let mut made = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate().filter(|(i, _)| open_feeds::takes(&seed_params(*i))) {
        for (case, material, feed, want) in CASES {
            let mut d = Doc::new(for_kind(info.label, feed), material);
            if d.add(i).is_none() {
                continue;
            }
            let window = d.op();
            assert!(d.h.undo(&d.w));
            let args = json!({ "kind": info.label, "tool": "T", "source": "stock", "name": "Op" });
            let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "add_operation", "arguments": args.clone() } });
            let options = LiveOptions { gate: LiveGate::allow_once("add_operation", args), ..Default::default() };
            let answer = answer_live_with(&d.w, &mut d.h, None, &request.to_string(), &options).reply.unwrap_or_default();
            assert!(!answer.contains("\"isError\":true"), "{}: {case}: {answer}", info.label);
            let agent = d.op();
            assert_eq!((pair(&agent.1.params), agent.2, pair(&agent.0.params)), (Some(want), window.2, pair(&window.0.params)), "{}: {case}", info.label);
            made.push(info.label);
        }
    }
    assert!(made.len() >= 14 * CASES.len(), "{made:?}");
}

/// The operation says that its tool states no feed that can be used, and which start values run. It
/// is a note: it holds no post. A tool with a feed, and a given feed, have no note.
#[test]
fn the_operation_says_that_its_tool_states_no_feed() {
    let note = |d: &Doc| chip_pair::warning_texts(&d.w, None).into_iter().filter(|t| t.contains("states no feed")).collect::<Vec<_>>();
    let start = "so the start values run: F1200, and F300 to plunge - state the feed of the tool";
    for (kind, feed, want) in [
        ("2D Pocket", 0.0, Some(format!("Op: tool T states no feed that can be used, {start}"))),
        ("2D Pocket", f64::INFINITY, Some(format!("Op: tool T states no feed that can be used, {start}"))),
        ("2D Pocket", 10.0, None),
        ("Face", 0.0, Some(format!("Op: tool T states no feed that can be used, {start}"))),
        ("Face", 9.9, None),
    ] {
        let mut d = Doc::new(tool(4000.0, feed, &[]), None);
        d.add(index(kind)).expect(kind);
        assert_eq!(note(&d), want.clone().into_iter().collect::<Vec<_>>(), "{kind} F{feed}");
        assert!(chip_pair::problems(&d.w).is_empty(), "{kind} F{feed}: a note holds no post");
        if want.is_some() {
            // The tool states one: the operation follows, and the note goes.
            d.h.execute(&d.w, ChangeTool::new(&d.w, "T", tool(4000.0, 400.0, &[])).expect("tool"));
            assert_eq!((pair(&d.op().1.params), note(&d).len()), (Some((400.0, 100.0)), 0), "{kind}");
            assert!(d.h.undo(&d.w));
            let given = json!({ "feed": 555.0 });
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &given).expect("given"));
            assert!(note(&d)[0].contains("so the start value runs to plunge: F300"), "{:?}", note(&d));
            let given = json!({ "plunge_feed": 55.0 });
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &given).expect("given"));
            assert_eq!((note(&d).len(), d.op().2), (0, OpenFeeds::default()), "{kind}");
        }
    }
}

/// The note and a chip load over the table stand together, and the higher factor decides: a warning up to
/// two times the limit of the table, and no post above it.
#[test]
fn the_note_stands_beside_a_chip_load_and_frees_no_post() {
    for (rpm, held) in [(2000.0, false), (1000.0, true)] {
        let mut d = Doc::new(tool(rpm, 0.0, &[]), STEEL);
        d.add(index("2D Pocket")).expect("pocket");
        let (warns, holds) = (chip_pair::warning_texts(&d.w, None), chip_pair::problems(&d.w));
        let (said, other) = if held { (holds, warns) } else { (warns, holds) };
        assert!(other.is_empty(), "S{rpm}: {other:?}");
        assert!(said.len() == 1 && said[0].contains("feed 1200 at") && said[0].contains("states no feed that can be used"), "S{rpm}: {said:?}");
    }
}

/// The power estimate reads one feed of the operation. A ramp feed that the user gave cuts at more than the
/// feed of the tool, so the estimate reads that one, and never more than the stored feed.
#[test]
fn a_check_of_one_feed_reads_the_highest_that_cuts() {
    let mut d = Doc::new(tool(4000.0, 400.0, &[]), None);
    d.add(index("2D Pocket")).expect("pocket");
    let e = model::find_by_name(&d.w, "Op").expect("Op");
    let mut reads = |ramp: Option<f64>| {
        if let Some(feed) = ramp {
            let edit = json!({ "links": { "approach": { "ramp_feed": feed } } });
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &edit).expect("ramp"));
        }
        let (_, runs, open) = d.op();
        assert_eq!((pair(&runs.params), open), (Some((400.0, 100.0)), OpenFeeds::BOTH));
        pair(&open_feeds::for_one_feed(&d.w, &e, &runs)).expect("feeds").0
    };
    assert_eq!([None, Some(200.0), Some(900.0), Some(5000.0)].map(&mut reads), [400.0, 400.0, 900.0, 1200.0]);
    // A given cutting feed is the one that is read, as before.
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "feed": 500.0 })).expect("given"));
    assert_eq!(pair(&open_feeds::for_one_feed(&d.w, &e, &d.op().1)).expect("feeds").0, 500.0);
}

/// A machine that is too weak for the stored feed, and strong enough for the feed of the tool: the post is
/// refused while a given ramp feed still cuts at the stored one, as with given feeds.
#[test]
fn a_given_ramp_feed_keeps_the_power_refusal() {
    let weak = |kw: f64| Machine { model: "Weak".into(), spindle_power: Some(kw), ..Default::default() };
    let depth = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    for (edit, refused) in [
        (json!({}), false),
        (json!({ "links": { "approach": { "ramp_feed": 1200.0 } } }), true),
        (json!({ "feed": 1200.0 }), true),
    ] {
        let mut d = Doc::new(tool(4000.0, 400.0, &[]), STEEL);
        d.add(index("2D Pocket")).expect("pocket");
        let heights = json!({ "top_z": depth(0.0), "bottom_z": depth(-2.0) });
        for patch in [heights, edit.clone()] {
            d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &patch).expect("edit"));
        }
        let kw = |feed: f64| {
            let mut p = d.op().1.params;
            open_feeds::put(&mut p, (feed, 100.0));
            cutting::power_of_rpm(&p, &d.tool(), WorkMaterial::MildSteel, 4000.0).expect("an estimate").kw
        };
        let limit = 0.5 * (kw(400.0) + kw(1200.0));
        d.h.execute(&d.w, LoadMachine::new(&d.w, "weak.mch".into(), Some(weak(limit))).expect("machine"));
        d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
        let problems = posting::verification_report(&d.w).problems.join(" / ");
        assert_eq!(problems.contains("Op: spindle power estimated"), refused, "{edit}: {problems}");
    }
}

/// #10022: second spindle-power reading (#7211) on already-cut stock. A 1 mm
/// pocket cuts first, then a 2 mm pocket on a tool of F400 with a given ramp
/// feed of 1200: the second reading must still use `for_one_feed` (1200), not
/// the lowered cutting feed (400).
#[test]
fn second_power_reading_keeps_refusal_for_given_ramp_feed() {
    let weak = |kw: f64| Machine { model: "Weak".into(), spindle_power: Some(kw), ..Default::default() };
    let depth = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    let mut d = Doc::new(tool(4000.0, 400.0, &[]), STEEL);
    d.add(index("2D Pocket")).expect("Op");
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &json!({ "top_z": depth(0.0), "bottom_z": depth(-1.0) })).expect("Op1 heights"));
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("generate Op1"));

    let op2_params = camcraft_app::operation::seed_params(index("2D Pocket"));
    let cmd = camcraft_app::commands::WithOpenFeeds::new(
        camcraft_app::commands::CreateOperation::new(&d.w, "Op2", "T", camcraft_app::operation::SrcRef::Stock, op2_params).expect("Op2"),
        "Op2",
        OpenFeeds::BOTH,
    );
    d.h.execute(&d.w, cmd);
    let heights = json!({ "top_z": depth(0.0), "bottom_z": depth(-2.0) });
    let ramp = json!({ "links": { "approach": { "ramp_feed": 1200.0 } } });
    for patch in [heights, ramp] {
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op2", &patch).expect("edit Op2"));
    }
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op2").expect("generate Op2"));
    let e2 = model::find_by_name(&d.w, "Op2").expect("Op2");
    let op2_run = model::operation_of(&d.w, &e2).expect("Op2 run");
    let cache2 = model::toolpath_of(&d.w, &e2).expect("Op2 cache");
    let params_hi = open_feeds::for_one_feed(&d.w, &e2, &op2_run);
    let nom_hi = cutting::power_of_rpm(&params_hi, &d.tool(), WorkMaterial::MildSteel, 4000.0).expect("nominal").kw;
    let bite = camcraft_app::cutting_bite::bitten(&d.w, "Op2", &op2_run, &d.tool(), &cache2.path.moves).expect("bite from Op1");
    let bit_hi = camcraft_app::cutting_bite::power_bitten(&params_hi, &d.tool(), WorkMaterial::MildSteel, 4000.0, bite).expect("bitten hi").kw;
    let bit_lo = camcraft_app::cutting_bite::power_bitten(&op2_run.params, &d.tool(), WorkMaterial::MildSteel, 4000.0, bite).expect("bitten lo").kw;
    assert!(bit_hi < nom_hi && bit_lo < bit_hi, "expected bit_lo ({bit_lo:.3}) < bit_hi ({bit_hi:.3}) < nom_hi ({nom_hi:.3})");

    let limit = 0.5 * (bit_lo + bit_hi);
    d.h.execute(&d.w, LoadMachine::new(&d.w, "weak.mch".into(), Some(weak(limit))).expect("machine"));
    let problems = posting::verification_report(&d.w).problems.join(" / ");
    assert!(
        problems.contains("Op2: spindle power estimated"),
        "expected second power reading to keep refusal for Op2 ramp feed 1200 (limit {limit:.3}, bit_lo {bit_lo:.3}, bit_hi {bit_hi:.3}), got: {problems}"
    );
}
