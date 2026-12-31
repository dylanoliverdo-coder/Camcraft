//! #9636, #9884: a face to size that is changed to another kind. It stores the numbers of before, and
//! keeps the marks where that kind can have them: it runs at most the feed of its tool. Each test runs
//! beside a twin whose feeds are given, 1200 and 300, which is the operation of before.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds, app::commands (ChangeOperationKind).

use camcraft_app::commands::{AddTool, ChangeOperationKind, ChangeTool, CreateOperation, EditOperationParams, FaceToSize, FaceToSizeSpec, GenerateOperation, History, SetStock};
use camcraft_app::model;
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::{Height, HeightReference, KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const BOTH: OpenFeeds = OpenFeeds { feed: true, plunge_feed: true };

fn tool(feed: f64) -> Tool {
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    Tool { rpm: 2000.0, feed, cutting: Vec::new(), ..tool }
}

/// A face to size on T of F400, without feeds or with 1200 and 300.
fn face(given: bool) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, AddTool::new(&world, "T", tool(400.0)).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let (feed, plunge) = if given { (Some(1200.0), Some(300.0)) } else { (None, None) };
    let spec = FaceToSizeSpec::new(Some("F".into()), "T".into(), None, 20.0, 19.0, 0.5, 6.0, true, feed, plunge);
    h.execute(&world, FaceToSize::new(&world, &spec).expect("face"));
    (world, h)
}

/// The operation as it is stored and as it runs, and its marks.
fn op(world: &World) -> (Operation, Operation, OpenFeeds) {
    let e = model::find_by_name(world, "F").expect("F");
    (model::stored_operation_of(world, &e).expect("F"), model::operation_of(world, &e).expect("F"), open_feeds::of(world, &e))
}

fn kind(want: fn(&OpParams) -> bool) -> usize {
    (0..KindInfo::ALL.len()).find(|i| want(&seed_params(*i))).expect("the kind")
}

/// The two documents store one operation. The twin runs what it stores, and so does a kind without the
/// marks. One with the marks (`marked`) runs `runs`.
fn same(both: &[(World, History); 2], marked: bool, runs: (f64, f64), what: &str) {
    let [ours, twin] = [op(&both[0].0), op(&both[1].0)];
    assert_eq!((&ours.0, &twin.0, twin.2), (&twin.0, &twin.1, OpenFeeds::default()), "{what}");
    if marked {
        assert_eq!((ours.2, pair(&ours.0.params), pair(&ours.1.params)), (BOTH, Some((1200.0, 300.0)), Some(runs)), "{what}");
    } else {
        assert_eq!((ours.2, &ours.0), (OpenFeeds::default(), &ours.1), "{what}: what is stored runs");
    }
}

#[test]
fn each_other_kind_stores_the_numbers_of_before_and_keeps_the_marks() {
    let mut kinds = std::collections::BTreeSet::new();
    let back = kind(|p| matches!(p, OpParams::Face { .. }));
    for (i, info) in KindInfo::ALL.iter().enumerate() {
        let what = info.label;
        let mut both = [face(false), face(true)];
        let before = op(&both[0].0);
        assert_eq!((before.2, pair(&before.1.params)), (BOTH, Some((400.0, 100.0))));
        let [ours, twin] = [&both[0].0, &both[1].0].map(|w| ChangeOperationKind::new(w, "F", i).map_err(|e| e.to_string()));
        assert_eq!(ours.as_ref().err(), twin.as_ref().err(), "{what}: the same refusal");
        let (Ok(ours), Ok(twin)) = (ours, twin) else { continue };
        kinds.insert(info.label);
        both[0].1.execute(&both[0].0, ours);
        both[1].1.execute(&both[1].0, twin);
        let marked = open_feeds::takes(&seed_params(i));
        same(&both, marked, (400.0, 100.0), what);
        let made = op(&both[0].0);
        // A lower tool, and the way back to a Face, are as they were.
        for (w, h) in &mut both {
            h.execute(w, ChangeTool::new(w, "T", tool(60.0)).expect("edit"));
        }
        same(&both, marked, (60.0, 15.0), &format!("{what}: another feed of the tool"));
        let [ours, twin] = [&both[0].0, &both[1].0].map(|w| ChangeOperationKind::new(w, "F", back).map_err(|e| e.to_string()));
        if let (Ok(ours), Ok(twin)) = (ours, twin) {
            both[0].1.execute(&both[0].0, ours);
            both[1].1.execute(&both[1].0, twin);
            same(&both, marked, (60.0, 15.0), &format!("{what}: a Face again"));
            assert!(both.iter_mut().all(|(w, h)| h.undo(w)));
        }
        let (w, h) = &mut both[0];
        assert!(h.undo(w) && h.undo(w));
        assert_eq!(op(w), before, "{what}: undo gives the marks back");
        assert!(h.redo(w));
        assert_eq!(op(w), made, "{what}: redo");
    }
    println!("{} kinds: {kinds:?}", kinds.len());
    assert!(kinds.len() > 5 && kinds.contains("2D Pocket"), "{kinds:?}");
}

/// A pocket whose feeds were given with it posts the program of the twin, also after an edit of its feed.
#[test]
fn a_pocket_posts_the_program_of_before() {
    let pocket = kind(|p| matches!(p, OpParams::Pocket { .. }));
    for edited in [false, true] {
        let [ours, twin] = [false, true].map(|given| {
            let (w, mut h) = face(given);
            h.execute(&w, ChangeOperationKind::new(&w, "F", pocket).expect("kind"));
            let mut params = op(&w).0.params;
            let OpParams::Pocket { feed, top_z, bottom_z, .. } = &mut params else { panic!("a pocket") };
            // There is no model: the heights of a pocket are from the stock.
            (*top_z, *bottom_z) = (Height::of(HeightReference::TopOfStock, 0.0), Height::of(HeightReference::TopOfStock, -1.0));
            if edited {
                *feed = 600.0;
            }
            h.execute(&w, EditOperationParams::new(&w, "F", params).expect("edit"));
            h.execute(&w, ChangeTool::new(&w, "T", tool(80.0)).expect("edit"));
            h.execute(&w, GenerateOperation::new(&w, "F").expect("path"));
            camcraft_app::posting::post_setup_unwritten(&w).expect("post").program
        });
        assert_eq!(ours, twin, "edited: {edited}");
        assert!(ours.contains(if edited { "F600" } else { "F1200" }) && ours.contains("F300"), "{ours}");
    }
}

/// A mark never stands on a kind whose feed is the one that its tool states, whoever sets it: a file
/// or a command.
#[test]
fn a_drill_takes_no_mark() {
    let (w, mut h) = (new_world(), History::default());
    let drill = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
    h.execute(&w, AddTool::new(&w, "D", drill).expect("tool"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 80.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let params = seed_params(kind(|p| matches!(p, OpParams::Drill { .. })));
    h.execute(&w, CreateOperation::new(&w, "F", "D", SrcRef::Stock, params).expect("drill"));
    let e = model::find_by_name(&w, "F").expect("F");
    open_feeds::set(&w, &e, BOTH);
    assert_eq!(op(&w).2, OpenFeeds::default());
}
