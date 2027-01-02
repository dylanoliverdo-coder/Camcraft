//! #9636: 300 random chains through the doors that move a feed. The same commands run a second
//! time on a twin whose feeds are given, 1200 and 300: that operation has no mark, so it is the
//! one of before. The stored numbers of the face to size are those of the twin after each step,
//! and it runs the lower one of them and the feed of the tool. So does each new operation, at most 1200 without a row (#9884).
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds, app::commands (RenameTool, EditOperationParams).

use camcraft_app::commands::{
    ActivateSetup, AddTool, ApplyCuttingData, ChangeTool, Command, CreateSetup, EditOperationLinks, EditOperationParams, FaceToSize, FaceToSizeSpec, History,
    ImportMode, ImportTools, RenameTool, SetOperationSetup, SetSetupStockSource, SetStock, SetStockMaterial, SetWorkMaterial,
};
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::model;
use camcraft_app::schema::{Location, Operation};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::open_feeds::{self, OpenFeeds, cap, pair, plunge_of};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::CUTTER;

/// A small generator of numbers, the same in each run.
struct Dice(u64);

impl Dice {
    fn of(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

const MATERIALS: [WorkMaterial; 5] =
    [WorkMaterial::MildSteel, WorkMaterial::Brass, WorkMaterial::Stainless304, WorkMaterial::Aluminium6061, WorkMaterial::GreyCastIron];

fn stock_tool() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == CUTTER).map(|(_, t)| t).expect("catalog")
}

/// A tool with a row for some of the materials.
fn random_tool(dice: &mut Dice) -> Tool {
    let mut feed = || 2.0 * (10 + dice.of(700)) as f64;
    let general = feed();
    let mut cutting = vec![CuttingRow::plain(None, 4000.0, general)];
    for m in MATERIALS {
        let f = feed();
        if !(f as usize).is_multiple_of(3) {
            cutting.push(CuttingRow::plain(Some(m), 2000.0, f));
        }
    }
    Tool { rpm: 4000.0, feed: general, cutting, ..stock_tool() }
}

/// The operation as it runs, with its marks. What is kept of its tool is what the document says, at each step.
fn op(world: &World, name: &str) -> (Operation, OpenFeeds) {
    let (_, e) = (camcraft_app::operation::display_revision(world), model::find_by_name(world, name).expect("the operation"));
    let (read, _frame) = (model::operation_of(world, &e), camcraft_app::looked_up::frame());
    let kept = model::operation_of(world, &e);
    assert_eq!(kept, read, "{name}: an old number of the tool");
    (kept.expect("an operation"), open_feeds::of(world, &e))
}

fn feeds_of(world: &World, name: &str) -> (f64, f64) {
    pair(&op(world, name).0.params).expect("the feeds")
}

/// The stored feeds.
fn stored(world: &World) -> (f64, f64) {
    pair(&model::find_by_name(world, "F").and_then(|e| model::stored_operation_of(world, &e)).expect("an operation").params).expect("the feeds")
}

fn feeds(world: &World) -> (f64, f64) {
    pair(&op(world, "F").0.params).expect("the feeds")
}

fn library(name: &str, tool: &Tool) -> LibraryTool {
    LibraryTool { name: name.into(), tool: tool.clone(), body: None, number: None, renumber_on_clash: true, cutter: None, assembly: None }
}

type Made = Result<Box<dyn Command>, String>;
type Make = Box<dyn Fn(&World) -> Made>;

/// A command that a chain made, for the history.
struct Any(Box<dyn Command>);

impl Command for Any {
    fn apply(&self, world: &World) {
        self.0.apply(world);
    }
    fn invert(&self, world: &World) {
        self.0.invert(world);
    }
    fn undo_refusal(&self) -> Option<&'static str> {
        self.0.undo_refusal()
    }
}

fn boxed<C: Command + 'static>(c: Result<C, camcraft_app::commands::CommandError>) -> Made {
    c.map(|c| Box::new(c) as Box<dyn Command>).map_err(|e| e.to_string())
}

/// One step of a chain, with its name; it is made on each of the two worlds.
fn step(dice: &mut Dice, on: &mut &'static str, setup: &mut &'static str) -> (String, Make) {
    let to = MATERIALS[dice.of(5)];
    let new = random_tool(dice);
    let tool = *on;
    match dice.of(15) {
        0..=2 => (format!("stock {to:?}"), Box::new(move |w| boxed(SetStockMaterial::new(w, Some(to))))),
        3 => ("stock as the document".into(), Box::new(|w| boxed(SetStockMaterial::new(w, None)))),
        4 => (format!("document {to:?}"), Box::new(move |w| boxed(SetWorkMaterial::new(w, Some(to))))),
        5 => ("edit".into(), Box::new(move |w| boxed(ChangeTool::new(w, tool, new.clone())))),
        6 => {
            *on = if tool == "A" { "B" } else { "A" };
            let next = *on;
            (format!("tool {next}"), Box::new(move |w| boxed(EditOperationLinks::new(w, "F", Some(next), None))))
        }
        7 => ("import update".into(), Box::new(move |w| boxed(ImportTools::with_mode(w, vec![library(tool, &new)], ImportMode::Update)))),
        8 => {
            let other = random_tool(dice);
            ("import replace".into(), Box::new(move |w| boxed(ImportTools::with_mode(w, vec![library("A", &new), library("B", &other)], ImportMode::Replace))))
        }
        9 => {
            *setup = if *setup == "ONE" { "SECOND" } else { "ONE" };
            let next = *setup;
            (format!("setup {next}"), Box::new(move |w| boxed(SetOperationSetup::new(w, "F", Some(next)))))
        }
        10 => {
            let next = ["ONE", "SECOND"][dice.of(2)];
            (format!("work in {next}"), Box::new(move |w| boxed(ActivateSetup::new(w, Some(next)))))
        }
        11 => {
            let source = [StockSource::Own, StockSource::FromPrevious][dice.of(2)];
            (format!("source {source:?}"), Box::new(move |w| boxed(SetSetupStockSource::new(w, "ONE", source))))
        }
        12 => { let at = dice.of(2); (format!("order {at}"), Box::new(move |w| boxed(ReorderSetup::new(w, "ONE", at)))) }
        13 => ("block".into(), Box::new(|w| boxed(SetStock::new(w, StockShape::Box { dx: 90.0, dy: 70.0, dz: 20.0 }, Location::default())))),
        _ => ("suggestion".into(), Box::new(|w| boxed(ApplyCuttingData::new(w, "F")))),
    }
}

#[test]
fn the_stored_feeds_are_those_of_before_and_the_lower_one_runs() {
    chains(9696, None);
}

/// #9696: the same for a new operation of another kind, made as the window makes it.
#[test]
fn the_same_for_a_new_pocket_and_a_new_contour() {
    chains(9497, Some("2D Pocket"));
    chains(4979, Some("2D Contour"));
}

fn chains(seed: u64, kind: Option<&str>) {
    let mut dice = Dice(seed);
    let (mut steps, mut lower) = (0, 0);
    // Slips: the feed that the tool gives went above 1200 and came back, on an open feed.
    let mut slips = 0;
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    for chain in 0..300 {
        let (world, twin) = (new_world(), new_world());
        let (mut h, mut before_h) = (History::default(), History::default());
        let given = (dice.of(4) == 0 && kind.is_none()).then(|| (2 * (20 + dice.of(300)) + 1) as f64);
        let spec = |feed, plunge| FaceToSizeSpec::new(Some("F".into()), "A".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, feed, plunge);
        let (ours, before) = (spec(given, None), spec(Some(given.unwrap_or(1200.0)), Some(300.0)));
        let tools = [random_tool(&mut dice), random_tool(&mut dice)];
        let mut both = |make: &dyn Fn(&World, bool) -> Made| {
            let (a, b) = (make(&world, true), make(&twin, false));
            let (Ok(a), Ok(b)) = (a, b) else { return false };
            h.execute(&world, Any(a));
            before_h.execute(&twin, Any(b));
            true
        };
        for (name, t) in ["A", "B"].into_iter().zip(&tools) {
            assert!(both(&|w, _| boxed(AddTool::new(w, name, t.clone()))));
        }
        for name in ["SECOND", "ONE"] {
            assert!(both(&|w, _| boxed(CreateSetup::new(w, Some(name), None))));
            assert!(both(&|w, _| boxed(ActivateSetup::new(w, Some(name)))));
            assert!(both(&|w, _| boxed(SetStock::new(w, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Location::default()))));
        }
        assert!(both(&|w, ours_| match kind {
            None => boxed(FaceToSize::new(w, if ours_ { &ours } else { &before })),
            Some(kind) => super::new_operations::by_the_window(w, kind, if ours_ { OpenFeeds::BOTH } else { OpenFeeds::default() }),
        }));
        let mut said = format!("chain {chain}, given {given:?}");
        let (mut on, mut setup) = ("A", "ONE");
        let mut above = false;
        let mut states = vec![(feeds(&world), stored(&world), op(&world, "F").1)];
        for _ in 0..8 {
            let (was_on, was_setup) = (on, setup);
            let (what, make) = step(&mut dice, &mut on, &mut setup);
            if !both(&|w, _| make(w)) {
                (on, setup) = (was_on, was_setup);
                continue;
            }
            said += &format!("; {what}");
            steps += 1;
            *seen.entry(what.split(' ').next().unwrap_or_default().to_owned()).or_default() += 1;
            let ((o, open), (feed, plunge), before) = (op(&world, "F"), feeds(&world), stored(&twin));
            assert_eq!(op(&twin, "F").1, OpenFeeds::default(), "the twin has no mark");
            assert_eq!((stored(&world), feeds(&twin)), (before, before), "{said}: the numbers of before");
            let tool = model::find_by_name(&world, on).and_then(|e| model::tool_of(&world, &e)).expect("tool");
            let stock = camcraft_app::stock_material::in_force(&world, o.setup.as_deref());
            let its = cap(&tool, stock).expect("a feed");
            slips += usize::from(above && its <= 1200.0 && open.feed);
            above = its > 1200.0;
            let row = kind.is_none() || tool.cutting.iter().any(|r| r.material.is_some() && r.material == stock);
            let its = if row { its } else { its.min(1200.0) };
            let runs = if open.feed { before.0.min(its) } else { before.0 };
            assert!(open.plunge_feed, "{said}: nobody gave the plunge feed");
            assert_eq!((feed, plunge), (runs, before.1.min(plunge_of(runs.min(its)))), "{said}");
            lower += usize::from(feed < before.0);
            states.push(((feed, plunge), stored(&world), open));
        }
        let end = states.last().cloned();
        for want in states.iter().rev().skip(1) {
            assert!(h.undo(&world) && (feeds(&world), stored(&world), op(&world, "F").1) == *want, "{said}: undo");
        }
        while h.redo(&world) {}
        assert_eq!(Some((feeds(&world), stored(&world), op(&world, "F").1)), end, "{said}: redo");
    }
    assert!(steps > 1500 && lower > 500 && slips > 50 && seen.len() == 11, "{steps} {lower} {seen:?}");
}

/// A new name of the tool keeps what is remembered.
#[test]
fn another_name_of_the_tool_keeps_the_marks() {
    let world = new_world();
    let mut h = History::default();
    let t = |feed| Tool { rpm: 2000.0, feed, cutting: Vec::new(), ..stock_tool() };
    h.execute(&world, AddTool::new(&world, "T", t(400.0)).expect("tool"));
    let spec = FaceToSizeSpec::new(Some("F".into()), "T".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, Some(90.0));
    h.execute(&world, FaceToSize::new(&world, &spec).expect("face"));
    h.execute(&world, RenameTool::new(&world, "T", "MILL").expect("name"));
    assert_eq!((feeds(&world), op(&world, "F").1), ((400.0, 90.0), OpenFeeds { feed: true, plunge_feed: false }));
    h.execute(&world, ChangeTool::new(&world, "MILL", t(500.0)).expect("edit"));
    assert_eq!(feeds(&world), (500.0, 90.0));
}

/// The parameter door of the commands gives both feeds, whatever the numbers are, but where its
/// caller says that it edits another field.
#[test]
fn the_parameter_door_gives_the_feeds_that_it_gets() {
    let t = |feed| Tool { rpm: 2000.0, feed, cutting: Vec::new(), ..stock_tool() };
    for number in [(400.0, 100.0), (1200.0, 300.0), (210.0, 55.0)] {
        for beside in [false, true] {
            let world = new_world();
            let mut h = History::default();
            h.execute(&world, AddTool::new(&world, "T", t(400.0)).expect("tool"));
            let spec = FaceToSizeSpec::new(Some("F".into()), "T".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, None);
            h.execute(&world, FaceToSize::new(&world, &spec).expect("face"));
            let mut params = op(&world, "F").0.params;
            open_feeds::put(&mut params, number);
            let edit = EditOperationParams::new(&world, "F", params).expect("edit");
            h.execute(&world, if beside { edit.beside_the_feeds() } else { edit });
            let (want, open) = if beside { ((1200.0, 300.0), OpenFeeds { feed: true, plunge_feed: true }) } else { (number, OpenFeeds::default()) };
            assert_eq!((stored(&world), op(&world, "F").1), (want, open), "{number:?} beside {beside}");
            h.execute(&world, ChangeTool::new(&world, "T", t(80.0)).expect("tool"));
            assert_eq!(feeds(&world), if beside { (80.0, 20.0) } else { number });
            assert!(h.undo(&world) && h.undo(&world));
            assert_eq!((stored(&world), feeds(&world)), ((1200.0, 300.0), (400.0, 100.0)));
        }
    }
}

/// A page edit of the boundary or the coolant alone gives no feed.
#[test]
fn a_page_edit_beside_the_parameters_keeps_the_marks() {
    use camcraft_app::commands::{EditOperationPage, PageEdit};
    use camcraft_app::operation::{AreaControls, CoolantMode};
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "T", Tool { feed: 400.0, cutting: Vec::new(), ..stock_tool() }).expect("tool"));
    let spec = FaceToSizeSpec::new(Some("F".into()), "T".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, None);
    h.execute(&world, FaceToSize::new(&world, &spec).expect("face"));
    let area = AreaControls { offset: 1.0, ..Default::default() };
    for edit in [PageEdit { area: Some(area), ..Default::default() }, PageEdit { coolant: Some(CoolantMode::Off), ..Default::default() }] {
        h.execute(&world, EditOperationPage::new(&world, "F", &edit).expect("page"));
        assert_eq!((stored(&world), op(&world, "F").1), ((1200.0, 300.0), OpenFeeds { feed: true, plunge_feed: true }), "{edit:?}");
    }
}

/// A delete from the tree (`DeleteEntity`) gives all of it back.
#[test]
fn a_deleted_operation_comes_back_with_its_stored_feeds() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, "T", Tool { feed: 400.0, cutting: Vec::new(), ..stock_tool() }).expect("tool"));
    let spec = FaceToSizeSpec::new(Some("F".into()), "T".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, None);
    h.execute(&world, FaceToSize::new(&world, &spec).expect("face"));
    let was = (feeds(&world), stored(&world), op(&world, "F").1);
    assert_eq!((was.0, was.1), ((400.0, 100.0), (1200.0, 300.0)));
    h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, "F").expect("delete"));
    assert!(model::find_by_name(&world, "F").is_none() && h.undo(&world));
    assert_eq!((feeds(&world), stored(&world), op(&world, "F").1), was);
}

/// Only an operation with a mark costs more to read, and an operation without one has the stamp
/// that it had: the marks are not in it, only the feeds that run.
#[test]
fn an_operation_without_a_mark_costs_no_more_and_keeps_its_stamp() {
    let world = |given: Option<f64>| {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, AddTool::new(&world, "A", random_tool(&mut Dice(1))).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
        for i in 0..200 {
            let spec = FaceToSizeSpec::new(Some(format!("F{i}")), "A".into(), None, 20.0, 19.0, 0.5, 6.0, true, given, given);
            h.execute(&world, FaceToSize::new(&world, &spec).expect("face"));
        }
        world
    };
    let time = |f: &dyn Fn()| {
        let at = std::time::Instant::now();
        (0..20).for_each(|_| f());
        at.elapsed().as_secs_f64() * 1000.0 / 20.0
    };
    let (none, all) = (world(Some(50.0)), world(None));
    let ops = |w: &World| -> Vec<_> { model::named_entities(w).into_iter().filter(|(_, e)| model::is_operation(w, e)).collect() };
    let (a, b) = (ops(&none), ops(&all));
    assert_eq!((a.len(), b.len()), (200, 200));
    let read = |w: &World, ops: &[(String, _)]| ops.iter().filter_map(|(_, e)| model::operation_of(w, e)).count();
    let plain = |w: &World, ops: &[(String, _)]| ops.iter().filter_map(|(_, e)| model::stored_operation_of(w, e)).count();
    println!(
        "COST to read 200 operations: {:.3} ms as stored, {:.3} ms as they run without a mark, {:.3} ms with marks",
        time(&|| assert_eq!(plain(&none, &a), 200)),
        time(&|| assert_eq!(read(&none, &a), 200)),
        time(&|| assert_eq!(read(&all, &b), 200)),
    );
    println!("COST of 5 reads of each in one look: {:.3} ms", time(&|| {
        let _look = open_feeds::OneLook::new();
        (0..5).for_each(|_| assert_eq!(read(&all, &b), 200));
    }));
    // The look ends with its list: the next edit of the tool is seen, and each world has its own.
    let was = feeds_of(&all, "F0");
    {
        let _look = open_feeds::OneLook::new();
        assert_eq!((feeds_of(&all, "F0"), feeds_of(&none, "F0")), (was, (50.0, 50.0)));
    }
    let mut edit = History::default();
    edit.execute(&all, ChangeTool::new(&all, "A", Tool { feed: 90.0, cutting: Vec::new(), ..stock_tool() }).expect("edit"));
    {
        let _look = open_feeds::OneLook::new();
        assert_eq!(feeds_of(&all, "F0"), (90.0, 22.0));
    }
    let other = world(None);
    {
        let _look = open_feeds::OneLook::new();
        assert_eq!((feeds_of(&all, "F0"), feeds_of(&other, "F0")), ((90.0, 22.0), was), "each world has its own tool A");
    }
    assert!(edit.undo(&all) && feeds_of(&all, "F0") == was);
    // The same feeds, given in one world and capped in the other one: one stamp.
    let runs = feeds_of(&all, "F0");
    let same = new_world();
    let mut h = History::default();
    h.execute(&same, AddTool::new(&same, "A", random_tool(&mut Dice(1))).expect("tool"));
    h.execute(&same, SetStock::new(&same, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let spec = FaceToSizeSpec::new(Some("F0".into()), "A".into(), None, 20.0, 19.0, 0.5, 6.0, true, Some(runs.0), Some(runs.1));
    h.execute(&same, FaceToSize::new(&same, &spec).expect("face"));
    let stamp = |w: &World| camcraft_app::operation::op_stamp(w, &op(w, "F0").0, "F0");
    assert!(stamp(&all).is_some() && stamp(&all) == stamp(&same), "{:?} {:?}", stamp(&all), stamp(&same));
}

/// A row, a tool or a material that changes the feed that runs makes the path stale, and undo
/// makes it current again.
#[test]
fn the_path_goes_stale_with_the_feed_that_runs() {
    use camcraft_app::commands::GenerateOperation;
    use camcraft_app::operation::{OpStatus, status_of};
    let world = new_world();
    let mut h = History::default();
    let rows = |mild| Tool { rpm: 4000.0, feed: 400.0, cutting: vec![CuttingRow::plain(None, 4000.0, 400.0), CuttingRow::plain(Some(WorkMaterial::MildSteel), 2000.0, mild)], ..stock_tool() };
    for (name, mild) in [("A", 150.0), ("B", 90.0)] {
        h.execute(&world, AddTool::new(&world, name, rows(mild)).expect("tool"));
    }
    let spec = FaceToSizeSpec::new(Some("F".into()), "A".into(), Some([80.0, 60.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, None, None);
    h.execute(&world, FaceToSize::new(&world, &spec).expect("face"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Brass)).expect("brass"));
    h.execute(&world, GenerateOperation::new(&world, "F").expect("path"));
    let status = || status_of(&world, &model::find_by_name(&world, "F").expect("F"));
    assert_eq!((status(), stored(&world), feeds(&world)), (OpStatus::Ok, (1200.0, 300.0), (400.0, 100.0)));
    let edit = Tool { feed: 390.0, cutting: vec![CuttingRow::plain(None, 4000.0, 390.0)], ..rows(150.0) };
    let doors: [Box<dyn Command>; 3] = [
        Box::new(ChangeTool::new(&world, "A", edit).expect("row")),
        Box::new(EditOperationLinks::new(&world, "F", Some("B"), None).expect("tool")),
        Box::new(SetWorkMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("material")),
    ];
    for door in doors {
        h.execute(&world, Any(door));
        assert_eq!(status(), OpStatus::Stale);
        assert!(h.undo(&world));
        assert_eq!(status(), OpStatus::Ok);
    }
}
