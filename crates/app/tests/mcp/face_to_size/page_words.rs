//! The words of the feeds page: which values an operation runs for the material of its stock, the warning
//! where its tool has none, and "Use suggestion", which writes one operation and no tool.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::operation::recipe, app::stock_one_piece (beside), app::commands (ApplyCuttingData::own).

use camcraft_app::commands::{AddTool, ApplyCuttingData, EditOperationParams, History, SetStock, SetStockMaterial};
use camcraft_app::open_feeds::{OpenFeeds, pair};
use camcraft_app::operation::recipe;
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{posting, project};
use serde_json::json;

use super::new_operations::{Doc, STEEL, index, tool};

fn line(d: &Doc) -> String {
    let (_, op, open) = d.op();
    recipe::line(&d.w, &op, open, &d.tool())
}

/// The quiet line says where the feed comes from, and nothing of a feed that somebody gave.
#[test]
fn the_line_says_where_the_feed_comes_from() {
    for (feed, rows, material, want) in [
        (400.0, &[][..], None, "The stock has no material \u{b7} general values of the tool"),
        (400.0, &[(2000.0, 150.0)][..], STEEL, "Mild steel \u{b7} values from the tool"),
        (400.0, &[][..], STEEL, "Mild steel \u{b7} general values of the tool"),
        (3000.0, &[][..], STEEL, "Mild steel \u{b7} start values, the tool gives F3000"),
    ] {
        let mut d = Doc::new(tool(4000.0, feed, rows), material);
        d.add(index("2D Pocket")).expect("pocket");
        assert_eq!(line(&d), want);
        let p = d.op().1.params;
        d.h.execute(&d.w, EditOperationParams::new(&d.w, "Op", p).expect("given"));
        assert_eq!(line(&d), want.split(" \u{b7} ").next().unwrap_or_default());
    }
}

/// "Use suggestion": one undo step on this operation, and the tool stays. Later nothing moves it.
#[test]
fn use_suggestion_is_for_this_operation_alone() {
    let mut d = Doc::new(tool(4000.0, 400.0, &[]), STEEL);
    d.add(index("2D Pocket")).expect("pocket");
    let (was, before) = (project::save_text(&d.w).expect("save"), d.tool());
    let missing = recipe::missing(&d.w, "Op", &d.op().1, &d.tool()).expect("a warning");
    assert_eq!((missing.head.as_str(), missing.remedy), ("T has no values for mild steel", recipe::Remedy::UseSuggestion));
    let s = camcraft_app::cutting::suggest(&d.w, "Op").expect("a suggestion");
    assert_eq!(missing.rest, format!("It runs S4000 F400. Suggested: S{:.0} F{:.0}.", s.rpm, s.feed));
    d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("use"));
    let (_, op, open) = d.op();
    let runs = |op: &Operation, t: &Tool| (posting::posted_rpm_in(&d.w, op, t), pair(&op.params).expect("feeds").0);
    assert_eq!((runs(&op, &d.tool()), open), ((s.rpm, s.feed), OpenFeeds { feed: false, plunge_feed: true }));
    assert_eq!(d.tool(), before);
    assert_eq!(recipe::missing(&d.w, "Op", &op, &d.tool()), None, "it runs the suggestion");
    let again = ApplyCuttingData::own(&d.w, "Op").err().expect("a second time changes nothing").to_string();
    assert!(again.contains("Op already runs the suggestion"), "{again}");
    d.h.execute(&d.w, SetStockMaterial::new(&d.w, Some(WorkMaterial::Stainless304)).expect("material"));
    assert_eq!(runs(&d.op().1, &d.tool()), (s.rpm, s.feed), "it is given");
    assert!(d.h.undo(&d.w) && d.h.undo(&d.w));
    assert_eq!(project::save_text(&d.w).expect("save"), was, "one undo step");
    // A Drill takes its feed from its tool.
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    let mut d = Doc::new(Tool { tool_material: Some(ToolMaterial::Hss), ..drill }, STEEL);
    d.add(index("Drill")).expect("drill");
    let why = ApplyCuttingData::own(&d.w, "Op").err().expect("not for a Drill").to_string();
    assert!(why.contains("takes its speed and feed from its tool"), "{why}");
}

/// Setup2 works on the piece of Setup1 and states no material: the line names the one that does.
#[test]
fn the_line_names_the_setup_that_states_the_material() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource};
    use camcraft_app::setup_stock::StockSource;
    let mut d = Doc { w: new_world(), h: History::default() };
    d.h.execute(&d.w, AddTool::new(&d.w, "T", tool(4000.0, 400.0, &[])).expect("tool"));
    for i in 1..=2 {
        d.h.execute(&d.w, CreateSetup::new(&d.w, None, None).expect("setup"));
        d.h.execute(&d.w, ActivateSetup::new(&d.w, Some(&format!("Setup{i}"))).expect("active"));
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    }
    d.h.execute(&d.w, SetSetupStockSource::new(&d.w, "Setup2", StockSource::FromPrevious).expect("takes over"));
    d.add(index("2D Pocket")).expect("pocket in Setup2");
    assert_eq!(line(&d), "The stock has no material \u{b7} general values of the tool");
    d.h.execute(&d.w, ActivateSetup::new(&d.w, Some("Setup1")).expect("active"));
    d.h.execute(&d.w, SetStockMaterial::new(&d.w, STEEL).expect("steel"));
    assert_eq!(line(&d), "The stock has no material. Setup1 says Mild steel for the same piece.");
    d.h.execute(&d.w, SetSetupStockSource::new(&d.w, "Setup2", StockSource::Own).expect("its own"));
    assert_eq!(line(&d), "The stock has no material \u{b7} general values of the tool");
}

/// "Use suggestion" states a speed and a cutting feed: a plunge feed that the user gave stays.
#[test]
fn use_suggestion_leaves_a_given_plunge_feed() {
    let mut d = Doc::new(tool(4000.0, 400.0, &[]), STEEL);
    d.add(index("2D Pocket")).expect("pocket");
    let given = json!({ "feed": 400.0, "plunge_feed": 3333.0, "spindle_rpm": 4000.0 });
    d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", &given).expect("given"));
    d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("use"));
    let feeds = pair(&d.op().1.params).expect("feeds");
    assert!(feeds.0 < 3333.0 && feeds.1 == 3333.0, "{feeds:?}");
}

/// The line of a feed that a row of before left: it is no start value.
#[test]
fn the_line_of_a_feed_of_before() {
    let mut d = Doc::new(tool(4000.0, 400.0, &[(2000.0, 150.0)]), STEEL);
    d.add(index("2D Pocket")).expect("pocket");
    d.h.execute(&d.w, SetStockMaterial::new(&d.w, Some(WorkMaterial::Brass)).expect("material"));
    assert_eq!((pair(&d.op().1.params), line(&d)), (Some((150.0, 37.0)), "Brass \u{b7} the feed of before, the tool gives F400".into()));
}

/// "Save in the tool" writes the row alone, so the line says how its feed gets in this operation.
#[test]
fn the_line_says_how_the_feed_of_a_new_row_gets_in() {
    let mut d = Doc::new(tool(4000.0, 400.0, &[]), STEEL);
    d.add(index("2D Pocket")).expect("pocket");
    let row = camcraft_app::cutting_rows::with_row(&d.tool(), WorkMaterial::MildSteel, 5889.0, 1413.0);
    d.h.execute(&d.w, camcraft_app::commands::ChangeTool::new(&d.w, "T", row).expect("the row"));
    assert_eq!(pair(&d.op().1.params), Some((1200.0, 300.0)));
    assert_eq!(line(&d), "Mild steel \u{b7} start values. The tool gives F1413: click \"Use suggestion\" or type the feed to run more than F1200 here");
    d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("use"));
    assert_eq!((pair(&d.op().1.params).expect("feeds").0, line(&d)), (camcraft_app::cutting::suggest(&d.w, "Op").expect("s").feed, "Mild steel".into()));
}
