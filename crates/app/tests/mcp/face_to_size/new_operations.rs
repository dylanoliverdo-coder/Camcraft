//! #9696, #9884: a new milling operation without given feeds. It stores the numbers that a new operation
//! always had, and runs at most the feed of its tool for the material in force. The twin has the
//! same feeds given: it is the operation of before.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds, app::mcp (add_operation, add_quick_op), app::project (the version of
//! the open feeds), app::cut_recipe.

use camcraft_app::commands::{AddTool, ChangeOperationKind, CreateOperation, EditOperationParams, History, SetStock, SetStockMaterial, WithOpenFeeds};
use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::project::{self, OPEN_FEEDS_PROJECT_VERSION};
use camcraft_app::schema::{Operation, ToolDef};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::model;
use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use super::chain::{in_mild_steel, posted, to};
use super::feed_doors::file;
use super::CUTTER;

pub(super) const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);

fn kinds() -> Vec<(&'static str, Value)> {
    let depth = json!({ "bottom_z": { "reference": "top_of_stock", "offset": -3.0 }, "top_z": { "reference": "top_of_stock", "offset": 0.0 } });
    let slot = json!({ "a": [-20.0, 0.0], "b": [20.0, 0.0], "width": 12.0, "bottom_z": depth["bottom_z"], "top_z": depth["top_z"] });
    let face = json!({ "cut_z": { "reference": "top_of_stock", "offset": -1.0 } });
    vec![("Face", face), ("2D Contour", depth.clone()), ("2D Adaptive", depth.clone()), ("Slot", slot), ("2D Pocket", depth)]
}

/// The chain of the issue, posted: mild steel F150, brass (the tool has no row for it), stainless F80.
#[test]
fn the_feed_and_the_plunge_feed_follow_over_a_material_without_a_row() {
    for (kind, params) in kinds() {
        let mut c = in_mild_steel();
        c.ok("add_operation", json!({ "kind": kind, "tool": CUTTER, "source": "stock", "name": "OP", "params": params }));
        // An adaptive cut goes in on a helix, at the cutting feed.
        let words = |of: [&str; 3]| of.into_iter().filter(|w| kind != "2D Adaptive" || !["F37.", "F20."].contains(w)).map(str::to_owned).collect::<Vec<_>>();
        // In each order: a pocket goes in on a helix first.
        let sorted = |mut words: Vec<String>| { words.sort(); words };
        assert_eq!(sorted(posted(&mut c, "new-steel")), words(["F150.", "F37.", "S2000"]), "{kind}");
        to(&mut c, "brass");
        to(&mut c, "stainless_304");
        assert_eq!(sorted(posted(&mut c, "new-stainless")), words(["F20.", "F80.", "S1500"]), "{kind}");
    }
}

/// A feed that the caller names is given, each one alone; the other one still is not.
#[test]
fn a_named_feed_is_given_and_no_material_moves_it() {
    for (kind, params) in kinds() {
        for (feeds, want) in [(json!({ "feed": 333.0 }), (333.0, 20.0)), (json!({ "plunge_feed": 44.0 }), (80.0, 44.0)), (json!({ "feed": 333.0, "plunge_feed": 44.0 }), (333.0, 44.0))] {
            let mut c = in_mild_steel();
            let mut params = params.clone();
            params.as_object_mut().expect("fields").extend(feeds.as_object().expect("feeds").clone());
            c.ok("add_operation", json!({ "kind": kind, "tool": CUTTER, "source": "stock", "name": "OP", "params": params }));
            to(&mut c, "stainless_304");
            let op = c.ops()[0]["params"].as_object().and_then(|p| p.values().next()).cloned().expect("fields");
            assert_eq!((op["feed"].as_f64(), op["plunge_feed"].as_f64()), (Some(want.0), Some(want.1)), "{kind} {feeds}");
        }
    }
}

#[test]
fn a_quick_op_is_a_new_operation_too() {
    let mut c = in_mild_steel();
    let shape = json!({ "shape": "rectangle", "width": 30.0, "height": 20.0 });
    for (name, params) in [("OPEN", json!({})), ("GIVEN", json!({ "feed": 333.0 }))] {
        c.ok("add_quick_op", json!({ "recipe": shape, "tool": CUTTER, "operation": name, "depth": 2.0, "params": params }));
    }
    let doc: Value = serde_json::from_str(&file(&mut c, "quick")).expect("json");
    let mark = |name: &str| doc["entities"].as_array().expect("entities").iter().find(|e| e["name"] == name).expect(name)["operation"]["open_feeds"].clone();
    assert_eq!((mark("OPEN"), mark("GIVEN")), (json!({ "feed": true, "plunge_feed": true }), json!({ "plunge_feed": true })));
}

pub(super) fn tool(rpm: f64, feed: f64, rows: &[(f64, f64)]) -> Tool {
    let cutting = rows.iter().map(|(s, f)| CuttingRow::plain(STEEL, *s, *f)).collect();
    let base = catalog().into_iter().find(|(n, _)| *n == CUTTER).map(|(_, t)| t).expect("tool");
    Tool { rpm, feed, flutes: Some(4), tool_material: Some(ToolMaterial::Carbide), cutting, ..base }
}

pub(super) struct Doc {
    pub(super) w: World,
    pub(super) h: History,
}

impl Doc {
    pub(super) fn new(tool: Tool, material: Option<WorkMaterial>) -> Self {
        let mut d = Self { w: new_world(), h: History::default() };
        // No command takes a tool without a feed: only an old project has one.
        let usable = if tool.feed.is_finite() && tool.feed > 0.0 { tool.clone() } else { Tool { feed: 1.0, ..tool.clone() } };
        d.h.execute(&d.w, AddTool::new(&d.w, "T", usable).expect("tool"));
        model::find_by_name(&d.w, "T").expect("T").entity_view(&d.w).get::<&mut ToolDef>(|t| t.tool = tool);
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        if material.is_some() {
            d.h.execute(&d.w, SetStockMaterial::new(&d.w, material).expect("material"));
        }
        d
    }

    pub(super) fn tool(&self) -> Tool {
        model::find_by_name(&self.w, "T").and_then(|e| model::tool_of(&self.w, &e)).expect("tool")
    }

    /// A new operation of the kind `kind`, as the window makes it. `None`: not with this tool and source.
    pub(super) fn add(&mut self, kind: usize) -> Option<OpParams> {
        let mut p = seed_params(kind);
        seed_for_tool(&self.w, &mut p, &self.tool());
        let made = CreateOperation::new(&self.w, "Op", "T", SrcRef::Stock, p.clone()).ok()?;
        self.h.execute(&self.w, WithOpenFeeds::new(made, "Op", OpenFeeds::BOTH));
        Some(p)
    }

    pub(super) fn op(&self) -> (Operation, Operation, OpenFeeds) {
        let e = model::find_by_name(&self.w, "Op").expect("Op");
        (model::stored_operation_of(&self.w, &e).expect("Op"), model::operation_of(&self.w, &e).expect("Op"), open_feeds::of(&self.w, &e))
    }
}

pub(super) fn index(label: &str) -> usize {
    KindInfo::ALL.iter().position(|k| k.label == label).unwrap_or_else(|| panic!("no {label}"))
}

/// The operation `F` of the kind `label` on the tool A: nobody gave its feeds, or the numbers of
/// before without a mark.
pub(super) fn by_the_window(w: &World, label: &str, open: OpenFeeds) -> Result<Box<dyn camcraft_app::commands::Command>, String> {
    let mut p = seed_params(index(label));
    let tool = model::find_by_name(w, "A").and_then(|e| model::tool_of(w, &e)).expect("A");
    seed_for_tool(w, &mut p, &tool);
    let made = CreateOperation::new(w, "F", "A", SrcRef::Stock, p).map_err(|e| e.to_string())?;
    Ok(Box::new(WithOpenFeeds::new(made, "F", open)))
}

/// Each kind that takes the tool: it stores what it always stored, and a kind with the marks runs
/// the lower one. The others are as before.
#[test]
fn each_kind_stores_what_it_stored_and_runs_the_lower_one() {
    let mut with = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate() {
        let mut d = Doc::new(tool(4000.0, 400.0, &[]), None);
        let Some(p) = d.add(i) else { continue };
        let (stored, runs, open) = d.op();
        assert_eq!(pair(&stored.params), pair(&p), "{}", info.label);
        if open_feeds::takes(&p) {
            assert_eq!((pair(&p), pair(&runs.params), open), (Some((1200.0, 300.0)), Some((400.0, 100.0)), OpenFeeds::BOTH), "{}", info.label);
            with.push(info.label);
        } else {
            assert_eq!((&stored, open), (&runs, OpenFeeds::default()), "{}", info.label);
        }
    }
    println!("with the marks: {with:?}");
    assert!(with.len() >= 12 && ["Face", "2D Pocket", "2D Contour", "2D Adaptive"].iter().all(|k| with.contains(k)), "{with:?}");
    for not in ["Drill", "Thread", "Probe", "Facing"] {
        assert!(!open_feeds::takes(&seed_params(index(not))), "{not}");
    }
}

fn version(w: &World) -> u64 {
    let doc: Value = serde_json::from_str(&project::save_text(w).expect("save")).expect("json");
    doc["version"].as_u64().expect("version")
}

/// An older build reads the mark on a Face only: a file with one on another kind has its own version.
#[test]
fn only_a_file_that_needs_it_has_the_new_version() {
    let step = u64::from(OPEN_FEEDS_PROJECT_VERSION);
    assert_eq!(step, 116, "the number that no released build reads");
    for (kind, given, needs) in [("Face", false, false), ("2D Pocket", false, true), ("2D Pocket", true, false), ("Drill", false, false)] {
        let mut base = tool(4000.0, 400.0, &[]);
        if kind == "Drill" {
            base = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
        }
        let mut d = Doc::new(base, None);
        let before = version(&d.w);
        d.add(index(kind)).expect(kind);
        if given {
            let p = d.op().1.params;
            d.h.execute(&d.w, EditOperationParams::new(&d.w, "Op", p).expect("given"));
        }
        assert_eq!(version(&d.w), if needs { step } else { before }, "{kind}, given {given}");
        let (text, was) = (project::save_text(&d.w).expect("save"), d.op());
        let w = new_world();
        project::open(&w, &text).expect("open");
        let again = Doc { w, h: History::default() };
        assert_eq!((again.op(), project::save_text(&again.w).expect("save")), (was, text), "{kind}: opened");
        let row = CutRecipe::capture(&d.w, "Op", "R").expect("recipe");
        let lib = cut_recipe::to_text(std::slice::from_ref(&row)).expect("library");
        let doc: Value = serde_json::from_str(&lib).expect("json");
        assert_eq!(doc["version"], json!(if needs { 4 } else { 1 }), "{kind}, given {given}");
        assert_eq!(cut_recipe::parse(&lib).expect("read"), [row]);
    }
}

/// Another kind keeps the marks where it can have them, there and back, and undo gives each state.
#[test]
fn another_kind_keeps_the_feed_of_the_tool() {
    let mut d = Doc::new(tool(4000.0, 400.0, &[]), None);
    d.add(index("2D Pocket")).expect("pocket");
    let was = d.op();
    for kind in ["2D Contour", "Face", "2D Pocket"] {
        d.h.execute(&d.w, ChangeOperationKind::new(&d.w, "Op", index(kind)).expect(kind));
        let (stored, runs, open) = d.op();
        assert_eq!((pair(&stored.params), pair(&runs.params), open), (Some((1200.0, 300.0)), Some((400.0, 100.0)), OpenFeeds::BOTH), "{kind}");
    }
    assert!(d.h.undo(&d.w) && d.h.undo(&d.w) && d.h.undo(&d.w));
    assert_eq!(d.op(), was);
}
