//! #9884: a new milling operation whose feeds nobody gave runs the feed that its tool
//! states, and plunges at a quarter of it. It follows another tool and another material. A
//! typed feed and the feeds of a saved project keep their numbers.
//!
//! Gate map (M4.4): covers app::open_feeds, app::commands (CreateOperation,
//! EditOperationLinks, SetWorkMaterial, ChangeOperationKind), app::mcp (add_operation,
//! set_tool, edit_operation), app::project (the key `open_feeds`).
//! Provenance: our own tests over our own command model, from the branch `wip/9884-tank-mk-tests` of
//! the same issue (commit cae5f235d6), with the names and the F10 rule of this one.

use camcraft_app::commands::{AddTool, ChangeOperationKind, CreateOperation, GenerateOperation, History, SetStock, SetWorkMaterial, WithOpenFeeds};
use camcraft_app::mcp::Server;
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::{self, KindInfo, OpType, SrcRef};
use camcraft_app::schema::{Operation, ToolDef};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting, project};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

const STEEL: CuttingRow = CuttingRow::plain(Some(WorkMaterial::MildSteel), 3100.0, 410.0);
const BRASS: CuttingRow = CuttingRow::plain(Some(WorkMaterial::Brass), 8200.0, 2500.0);

/// The kinds that the measurement of the issue names, and the other milling kinds.
const MILLS: [&str; 30] = [
    "Face", "2D Contour", "2D Pocket", "2D Adaptive", "2D Offset", "Slot", "Trochoidal slot", "Slot Undercut", "Trace", "Engrave",
    "V-Carve", "2D Chamfer", "Circular", "Bore", "3D Pocket", "3D Finish", "Deburr", "Multi-Axis Deburr", "Multi-Axis Rough",
    "5-Axis Contour", "5-Axis Parallel", "5-Axis Flow", "Swarf", "Advanced Swarf", "Multi-Axis Contour", "Rotary Contour",
    "Rotary Parallel", "Rotary Offset", "Rotary Flow", "Rotary Guided",
];

fn mill(feed: f64) -> Tool {
    let (_, tool) = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog entry");
    Tool { feed, cutting: Vec::new(), ..tool }
}

fn tabled(feed: f64) -> Tool {
    Tool { cutting: vec![STEEL, BRASS], ..mill(feed) }
}

fn runs(w: &World, name: &str) -> (f64, f64) {
    let op = model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("operation");
    pair(&op.params).expect("a milling kind")
}

fn marks(w: &World, name: &str) -> OpenFeeds {
    open_feeds::of(w, &model::find_by_name(w, name).expect("operation"))
}

/// A stocked document with the tool `T`, and a new Face `Op` on it, as each door makes it.
fn doc(tool: &Tool, material: Option<WorkMaterial>) -> (World, History) {
    let (w, mut h) = (new_world(), History::default());
    if material.is_some() {
        h.execute(&w, SetWorkMaterial::new(&w, material).expect("material"));
    }
    h.execute(&w, AddTool::new(&w, "T", tool.clone()).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let t = model::find_by_name(&w, "T").and_then(|e| model::tool_of(&w, &e)).expect("tool");
    let mut p = operation::seed_params(OpType::Face.ordinal());
    operation::seed_for_tool(&w, &mut p, &t);
    h.execute(&w, WithOpenFeeds::new(CreateOperation::new(&w, "Op", "T", SrcRef::Stock, p).expect("operation"), "Op", OpenFeeds::BOTH));
    (w, h)
}

fn posted(w: &World, what: &str) -> String {
    let path = std::env::temp_dir().join(format!("cc9884-{}-{what}.nc", std::process::id()));
    posting::post_setup(w, &path).expect("posts");
    let nc = std::fs::read_to_string(&path).expect("nc");
    let _ = std::fs::remove_file(&path);
    nc
}

/// The feed words of a program, each one time.
fn f_words(nc: &str) -> Vec<String> {
    let mut words: Vec<String> = nc
        .split_whitespace()
        .filter(|t| t.strip_prefix('F').is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit())))
        .map(str::to_owned)
        .collect();
    words.sort_unstable();
    words.dedup();
    words
}

/// The document after `edit` of its project file.
fn through_a_file(w: &World, what: &str, edit: impl Fn(String) -> String) -> World {
    let path = std::env::temp_dir().join(format!("cc9884-{}-{what}.camproj", std::process::id()));
    project::save(w, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("the file");
    std::fs::write(&path, edit(text)).expect("the edit");
    let back = new_world();
    project::load(&back, &path).expect("load");
    let _ = std::fs::remove_file(&path);
    back
}

#[test]
fn each_milling_kind_runs_the_feed_of_its_tool_in_each_case() {
    let found: Vec<&str> =
        (0..KindInfo::ALL.len()).filter(|k| open_feeds::takes(&operation::seed_params(*k))).map(|k| KindInfo::ALL[k].label).collect();
    for label in MILLS {
        assert!(found.contains(&label), "{label} is a milling kind: {found:?}");
    }
    assert_eq!(found.len(), MILLS.len(), "each milling kind is named here: {found:?}");
    let cases = [
        ("no material", None, mill(600.0), (600.0, 150.0)),
        ("the row of the material", Some(WorkMaterial::MildSteel), tabled(600.0), (410.0, 102.0)),
        ("a row above the start value", Some(WorkMaterial::Brass), tabled(600.0), (2500.0, 300.0)),
        ("no row for the material", Some(WorkMaterial::Plastics), tabled(600.0), (600.0, 150.0)),
        ("a tool faster than the start value", None, mill(2500.0), (1200.0, 300.0)),
        ("a feed under 10", None, mill(9.9), (1200.0, 300.0)),
        ("a feed of 10", None, mill(10.0), (10.0, 2.0)),
    ];
    for (what, material, tool, want) in cases {
        let (w, _h) = doc(&tool, material);
        let op = model::find_by_name(&w, "Op").and_then(|e| model::stored_operation_of(&w, &e)).expect("operation");
        let t = model::find_by_name(&w, "T").and_then(|e| model::tool_of(&w, &e)).expect("tool");
        for label in &found {
            let kind = KindInfo::ALL.iter().position(|k| k.label == *label).expect("kind");
            let mut params = operation::seed_params(kind);
            operation::seed_for_tool(&w, &mut params, &t);
            let ran = open_feeds::running(&w, Operation { params: params.clone(), ..op.clone() }, OpenFeeds::BOTH);
            // A Slot Undercut stores no row, so it runs the start value at most.
            let want = if *label == "Face" && what == "a feed under 10" { (9.9, 2.0) } else { want }; // #9636
            let want = if *label == "Slot Undercut" { (f64::min(want.0, 1200.0), want.1) } else { want };
            assert_eq!(pair(&ran.params), Some(want), "{label}: {what}");
            let given = open_feeds::running(&w, Operation { params: params.clone(), ..op.clone() }, OpenFeeds::default());
            assert_eq!(given.params, params, "{label}: {what}: given feeds are not touched");
        }
    }
}

#[test]
fn a_new_operation_posts_the_feed_of_its_tool() {
    for (what, material, want) in [
        ("none", None, ["F150.", "F600."]),
        ("steel", Some(WorkMaterial::MildSteel), ["F102.", "F410."]),
        ("plastics", Some(WorkMaterial::Plastics), ["F150.", "F600."]),
    ] {
        let (w, mut h) = doc(&tabled(600.0), material);
        h.execute(&w, GenerateOperation::new(&w, "Op").expect("generate"));
        assert_eq!(f_words(&posted(&w, what)), want, "{what}");
    }
}

/// An agent at the MCP door, with a stock, and the tools T of F600, SLOW of F200, FAST of F900,
/// QUICK of F2500 and ROWS of F600 with a row for mild steel and one for brass.
struct Agent {
    server: Server,
    id: i64,
}

impl Agent {
    fn new() -> Self {
        let mut a = Self { server: Server::new(), id: 0 };
        let tools = [("T", mill(600.0)), ("SLOW", mill(200.0)), ("FAST", mill(900.0)), ("QUICK", mill(2500.0)), ("ROWS", tabled(600.0))];
        for (name, tool) in tools {
            a.call("add_tool", json!({ "name": name, "definition": project::tool_to_json(&tool), "holder": "none" }));
        }
        a.call("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
        a
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": self.id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let r = self.server.handle(&msg).expect("a response")["result"].clone();
        assert_ne!(r["isError"], json!(true), "{name}: {r}");
        r["structuredContent"].clone()
    }

    fn add(&mut self, params: Value) -> (f64, f64) {
        self.call("add_operation", json!({ "kind": "Face", "tool": "T", "name": "Op", "params": params }));
        self.feeds()
    }

    fn tool(&mut self, tool: &str) -> (f64, f64) {
        self.call("set_tool", json!({ "operation": "Op", "tool": tool }));
        self.feeds()
    }

    fn material(&mut self, material: &str) -> (f64, f64) {
        self.call("set_stock_material", json!({ "material": material }));
        self.feeds()
    }

    fn undo(&mut self) -> (f64, f64) {
        self.call("undo", json!({}));
        self.feeds()
    }

    fn feeds(&mut self) -> (f64, f64) {
        let job = self.call("get_job", json!({}));
        let face = &job["operations"][0]["params"]["face"];
        (face["feed"].as_f64().expect("a feed"), face["plunge_feed"].as_f64().expect("a plunge feed"))
    }
}

#[test]
fn a_feed_that_nobody_typed_follows_the_tool_and_the_material() {
    let mut a = Agent::new();
    assert_eq!(a.add(json!({})), (600.0, 150.0));
    assert_eq!(a.tool("SLOW"), (200.0, 50.0), "a slower tool");
    assert_eq!(a.undo(), (600.0, 150.0), "undo");
    assert_eq!(a.tool("FAST"), (900.0, 225.0), "a faster tool");
    assert_eq!(a.tool("QUICK"), (1200.0, 300.0), "the start value is the limit");
    assert_eq!(a.tool("ROWS"), (600.0, 150.0));
    assert_eq!(a.material("mild_steel"), (410.0, 102.0), "the row of the material");
    assert_eq!(a.undo(), (600.0, 150.0), "undo of the material");
    assert_eq!(a.material("brass"), (2500.0, 300.0), "a row can be above the start value");
    // The one kind that keeps the higher feed of the row then is a Face (#9636); the others: `start_feed`.
    assert_eq!(a.tool("QUICK"), (2500.0, 300.0), "a Face runs the stored feed of the row");
    assert_eq!(a.tool("SLOW"), (200.0, 50.0));
}

#[test]
fn a_typed_feed_stays() {
    // 1200 and 300 are the start values: they are typed here, and stay.
    for (params, want) in [
        (json!({ "feed": 1200.0, "plunge_feed": 300.0 }), (1200.0, 300.0)),
        (json!({ "feed": 777.0, "plunge_feed": 222.0 }), (777.0, 222.0)),
    ] {
        let mut a = Agent::new();
        assert_eq!(a.add(params.clone()), want, "{params}");
        assert_eq!(a.tool("SLOW"), want, "{params}: a slower tool");
        assert_eq!(a.tool("FAST"), want, "{params}: a faster tool");
        let mut a = Agent::new();
        assert_eq!(a.add(json!({})), (600.0, 150.0));
        a.call("edit_operation", json!({ "name": "Op", "params": params.clone() }));
        assert_eq!(a.tool("SLOW"), want, "{params}: typed later");
    }
    // Each of the two on its own.
    let mut a = Agent::new();
    assert_eq!(a.add(json!({ "feed": 777.0 })), (777.0, 150.0));
    assert_eq!(a.tool("SLOW"), (777.0, 50.0));
    let mut a = Agent::new();
    assert_eq!(a.add(json!({ "plunge_feed": 111.0 })), (600.0, 111.0));
    assert_eq!(a.tool("SLOW"), (200.0, 111.0));
}

#[test]
fn a_change_of_kind_keeps_the_marks_while_the_new_kind_mills() {
    let (w, mut h) = doc(&mill(600.0), None);
    h.execute(&w, ChangeOperationKind::new(&w, "Op", OpType::Pocket.ordinal()).expect("a pocket"));
    assert_eq!((marks(&w, "Op"), runs(&w, "Op")), (OpenFeeds::BOTH, (600.0, 150.0)));
    assert!(h.undo(&w));
    assert_eq!((marks(&w, "Op"), runs(&w, "Op")), (OpenFeeds::BOTH, (600.0, 150.0)));
    assert!(!open_feeds::takes(&operation::seed_params(OpType::Drill.ordinal())), "a drill has its own rule");
}

/// The file has the marks. One of before this rule has none: it keeps F1200 and F300.
#[test]
fn a_saved_project_keeps_its_feeds() {
    let (w, _h) = doc(&mill(600.0), None);
    let back = through_a_file(&w, "new", |text| text);
    assert_eq!((marks(&back, "Op"), runs(&back, "Op")), (OpenFeeds::BOTH, (600.0, 150.0)));

    let old = through_a_file(&w, "old", |text| {
        assert_eq!(text.matches("\"open_feeds\"").count(), 1);
        text.replace("\"open_feeds\"", "\"a_key_that_nobody_reads\"")
    });
    assert_eq!((marks(&old, "Op"), runs(&old, "Op")), (OpenFeeds::default(), (1200.0, 300.0)));
    History::default().execute(&old, GenerateOperation::new(&old, "Op").expect("generate"));
    assert_eq!(f_words(&posted(&old, "saved")), ["F1200.", "F300."]);
}

/// A tool without a usable feed can come from a file. The operation runs the start values, and
/// says why.
#[test]
fn an_operation_says_that_its_tool_states_no_feed() {
    let (w, _h) = doc(&mill(601.0), None);
    assert_eq!(advice(&w), None);
    let e = model::find_by_name(&w, "T").expect("tool");
    let tool = Tool { feed: 0.0, ..model::tool_of(&w, &e).expect("tool") };
    e.entity_view(&w).set(ToolDef { tool, number: None });
    assert_eq!(runs(&w, "Op"), (1200.0, 300.0));
    let said = advice(&w).expect("the words");
    assert!(said.contains("tool T states no feed") && said.contains("F1200"), "{said}");
}

fn advice(w: &World) -> Option<String> {
    camcraft_app::chip_pair::warning_texts(w, None).into_iter().find(|t| t.contains("states no feed"))
}

/// The list of the operations, and what is in the program, need no feed. So they look up no tool and no material,
/// however many operations have open feeds: a page asks for them many times in a frame. The rows are the ones
/// that a reading with the feeds that run gives.
#[test]
fn the_order_of_the_operations_reads_no_tool() {
    let (w, mut h) = doc(&tabled(600.0), Some(WorkMaterial::MildSteel));
    let scans = |w: &World| {
        let start = model::name_scans();
        let order = camcraft_app::setup::operation_order(w);
        let program = camcraft_app::active_program::membership(w);
        let rows = camcraft_app::program_entry::sequence(w);
        assert_eq!((program.active.len(), rows.len()), (order.len(), order.len()));
        (order.len(), model::name_scans() - start)
    };
    let (one, few) = scans(&w);
    for i in 0..20 {
        let made = CreateOperation::new(&w, &format!("More{i}"), "T", SrcRef::Stock, operation::seed_params(OpType::Contour.ordinal())).expect("operation");
        h.execute(&w, WithOpenFeeds::new(made, &format!("More{i}"), OpenFeeds::BOTH));
    }
    let (many, now) = scans(&w);
    assert_eq!((many, now), (one + 20, few), "20 more operations with open feeds look up no more names");
    for (name, e) in camcraft_app::setup::operation_order(&w) {
        let (runs, stored) = (model::operation_of(&w, &e).expect("runs"), model::stored_operation_of(&w, &e).expect("stored"));
        assert_eq!((runs.setup, runs.suppressed), (stored.setup, stored.suppressed), "{name}");
    }
}

/// Each operation with an open feed reads its tool and the material of its stock. In the window that is one look for
/// each revision of the document, and a write by whichever way starts the next one.
#[test]
fn the_tool_of_an_open_feed_is_looked_up_one_time_for_a_revision() {
    let (w, mut h) = doc(&tabled(600.0), Some(WorkMaterial::MildSteel));
    let read = || {
        let (all, _frame) = (camcraft_app::setup::operation_order(&w), camcraft_app::looked_up::frame());
        let start = model::name_scans();
        all.iter().for_each(|(_, e)| assert!(model::operation_of(&w, e).is_some()));
        model::name_scans() - start
    };
    assert!(read() > 0 && read() > 0, "with no revision each read is a new one");
    let _ = camcraft_app::operation::display_revision(&w);
    assert_eq!((read() > 0, read()), (true, 0), "one look, and none while nothing changed");
    // A command, and a write past the commands.
    h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::Plastics)).expect("material"));
    assert!(read() > 0 && read() == 0);
    let fresh = runs(&w, "Op");
    let frame = camcraft_app::looked_up::frame();
    assert_eq!(runs(&w, "Op"), fresh);
    model::find_by_name(&w, "T").expect("tool").entity_view(&w).set(ToolDef { tool: mill(200.0), number: None });
    assert_eq!(runs(&w, "Op"), (200.0, 50.0));
    // Another document of the same steps has its own answer.
    let (other, _h) = doc(&mill(90.0), None);
    let _ = camcraft_app::operation::display_revision(&other);
    assert_eq!((runs(&other, "Op"), runs(&w, "Op"), runs(&other, "Op")), ((90.0, 22.0), (200.0, 50.0), (90.0, 22.0)));
    drop(frame);
    // Outside a frame each reading looks, also right after one of the same document.
    let one = || {
        let start = model::name_scans();
        assert_eq!(runs(&w, "Op"), (200.0, 50.0));
        model::name_scans() - start
    };
    let kept = {
        let _frame = camcraft_app::looked_up::frame();
        (one(), one()).1
    };
    assert!(one() > kept);
    // Two documents at the same revision, with another material each.
    let [(a, _ha), (b, _hb)] = [WorkMaterial::MildSteel, WorkMaterial::Plastics].map(|m| doc(&tabled(600.0), Some(m)));
    assert_eq!(camcraft_app::operation::display_revision(&a), camcraft_app::operation::display_revision(&b));
    let read = || (runs(&a, "Op"), runs(&b, "Op"), runs(&a, "Op"));
    let fresh = read();
    assert_ne!(fresh.0, fresh.1);
    let _frame = camcraft_app::looked_up::frame();
    assert_eq!(read(), fresh);
}

/// #10022: a material row under 10 mm/min (F5, F9.9, F1) caps an open plunge feed
/// to at most the cutting feed (at least 1 mm/min), and posts never emit `F0` in mm or inches.
#[test]
fn a_material_row_under_10_refuses_to_post_without_typed_feeds() {
    for row_feed in [5.0, 9.9, 1.0, 0.5] {
        let low_row = CuttingRow::plain(Some(WorkMaterial::MildSteel), 3100.0, row_feed);
        let t = Tool { cutting: vec![low_row], ..mill(600.0) };
        let (w, mut h) = (new_world(), History::default());
        h.execute(&w, SetWorkMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("material"));
        h.execute(&w, AddTool::new(&w, "T", t).expect("tool"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
        let tool = model::find_by_name(&w, "T").and_then(|e| model::tool_of(&w, &e)).expect("tool");
        let mut p = operation::seed_params(OpType::Pocket.ordinal());
        operation::seed_for_tool(&w, &mut p, &tool);
        if let camcraft_app::operation::OpParams::Pocket { clearance_z, top_z, bottom_z, .. } = &mut p {
            *clearance_z = camcraft_app::operation::Height::fixed(25.0);
            *top_z = camcraft_app::operation::Height::fixed(20.0);
            *bottom_z = camcraft_app::operation::Height::fixed(18.0);
        }
        h.execute(&w, WithOpenFeeds::new(CreateOperation::new(&w, "Op", "T", SrcRef::Stock, p).expect("pocket"), "Op", OpenFeeds::BOTH));

        // 0734c2fc90 on main keeps the start plunge feed (300) and refuses to
        // post when a material row states under F10 until both feeds are typed.
        let (feed, plunge) = runs(&w, "Op");
        assert_eq!(feed, row_feed, "row F{row_feed} cutting feed");
        assert_eq!(plunge, 300.0, "row F{row_feed}: start plunge feed before typing");

        h.execute(&w, GenerateOperation::new(&w, "Op").expect("generate"));
        let path = std::env::temp_dir().join(format!("cc10022-{}-{row_feed}.nc", std::process::id()));
        let err = posting::post_setup(&w, &path)
            .expect_err("row under F10 must refuse to post without typed feeds");
        let _ = std::fs::remove_file(&path);
        assert!(
            err.contains("under F10") && err.contains("type the feed and the plunge feed"),
            "row F{row_feed}: unexpected refusal: {err}"
        );
    }
}
