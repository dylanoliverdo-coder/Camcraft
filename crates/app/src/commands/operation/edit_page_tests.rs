//! One command for the edits of an operation page: all of them, or none.
//! Provenance: our own tests; no vendor material.
//!
//! Gate map (#9203): covers app::commands::operation::edit_page (new: which refusal it names).

use super::*;
use crate::commands::{AddTool, CreateOperation, History, ImportModel, SetStock};
use crate::operation::{OpType, seed_params};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::catalog;
use crate::world::new_world;

const SMALL: &str = "EM-0400-2FL";
const LARGE: &str = "EM-1000-4FL";

fn slotted(width: f64) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 20.0 }, Location::default()).expect("stock"));
    for name in [SMALL, LARGE] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let made = CreateOperation::new(&world, "Slot1", SMALL, SrcRef::Stock, slot(width)).expect("a slot");
    history.execute(&world, made);
    (world, history)
}

fn slot(w: f64) -> OpParams {
    let mut params = seed_params(OpType::Slot.ordinal());
    if let OpParams::Slot { width, .. } = &mut params {
        *width = w;
    }
    params
}

fn live(world: &World) -> Operation {
    model::find_by_name(world, "Slot1").and_then(|e| model::operation_of(world, &e)).expect("Slot1")
}

/// The wide tool does not fit the old slot and the wide slot needs no old
/// tool: together they pass, in one undo step, with the numbers of the page.
#[test]
fn a_tool_and_the_width_that_it_needs_land_together() {
    let (world, mut history) = slotted(6.0);
    let before = live(&world);
    let mut params = slot(12.0);
    if let OpParams::Slot { feed, .. } = &mut params {
        *feed = 321.0;
    }
    let edit = PageEdit { tool: Some(LARGE.into()), params: Some(params.clone()), coolant: Some(CoolantMode::Mist), ..PageEdit::default() };
    let tool_only = PageEdit { tool: Some(LARGE.into()), ..PageEdit::default() };
    assert!(EditOperationPage::new(&world, "Slot1", &tool_only).is_err(), "a 10 mm cutter in a 6 mm slot");
    assert_eq!(live(&world), before, "a refused edit leaves the operation as it was");
    let command = EditOperationPage::new(&world, "Slot1", &edit).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(live(&world), before, "a check writes nothing");
    let steps = history.done_len();
    history.execute(&world, command);
    let after = live(&world);
    assert_eq!((after.tool.as_str(), after.coolant), (LARGE, CoolantMode::Mist));
    assert_eq!(after.params, params, "the page's feed, not the tool's own");
    assert_eq!(history.done_len(), steps + 1);
    assert!(history.undo(&world));
    assert_eq!(live(&world), before);
}

/// The coolant and the speed cut nothing else: the path stays current.
#[test]
fn a_coolant_or_a_speed_keeps_the_stamp_and_a_parameter_drops_it() {
    let (world, _) = slotted(6.0);
    let e = model::find_by_name(&world, "Slot1").expect("Slot1");
    let stamp = crate::operation::op_stamp(&world, &live(&world), "Slot1");
    e.entity_view(&world).set(Operation { stamp, ..live(&world) });
    let next = |edit: PageEdit| EditOperationPage::new(&world, "Slot1", &edit).unwrap_or_else(|e| panic!("{e}")).next;
    assert!(next(PageEdit { coolant: Some(CoolantMode::Mist), ..PageEdit::default() }).stamp.is_some());
    assert!(next(PageEdit { spindle_rpm: Some(Some(4000.0)), ..PageEdit::default() }).stamp.is_some());
    assert!(next(PageEdit { params: Some(slot(7.0)), ..PageEdit::default() }).stamp.is_none());
}

/// A check that passes at the first try writes nothing either: the operation
/// stands as it was until the command is run.
#[test]
fn a_check_that_passes_at_the_first_try_writes_nothing() {
    let (world, _) = slotted(6.0);
    let before = live(&world);
    for edit in [
        PageEdit { params: Some(slot(7.0)), ..PageEdit::default() },
        PageEdit { coolant: Some(CoolantMode::Mist), ..PageEdit::default() },
        PageEdit { tool: Some(LARGE.into()), params: Some(slot(12.0)), ..PageEdit::default() },
    ] {
        let command = EditOperationPage::new(&world, "Slot1", &edit).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(live(&world), before, "{edit:?}: the check wrote into the document");
        drop(command);
    }
}

/// #9203: a stored Parallel 3D Finish on a ball and a page that picks a flat
/// mill, the Waterline pattern and a stock to leave. The first order is
/// refused by the stored Parallel pattern; the retry is refused for the
/// drafted values (a flat mill leaves no stock). The page names the second.
#[test]
fn a_double_refusal_names_the_reason_of_the_drafted_values() {
    use crate::finishing3d::FinishPattern;
    const BALL: &str = "BN-0600";
    const FLAT: &str = "EM-0600-4FL";
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", crate::geometry::cube(crate::geometry::Point3::new(0.0, 0.0, 0.0), crate::geometry::Point3::new(20.0, 20.0, 8.0))));
    for name in [BALL, FLAT] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let mut stored = seed_params(OpType::Finish3D.ordinal());
    if let OpParams::Finish3D { pattern, stock_to_leave, .. } = &mut stored {
        (*pattern, *stock_to_leave) = (FinishPattern::Parallel, 0.0);
    }
    history.execute(&world, CreateOperation::new(&world, "F", BALL, SrcRef::Entity("part".into()), stored.clone()).expect("create"));
    let mut drafted = stored.clone();
    if let OpParams::Finish3D { pattern, stock_to_leave, stepdown, .. } = &mut drafted {
        (*pattern, *stock_to_leave, *stepdown) = (FinishPattern::Waterline, 0.3, Some(1.0));
    }
    let edit = PageEdit { tool: Some(FLAT.into()), params: Some(drafted), ..PageEdit::default() };
    let why = EditOperationPage::new(&world, "F", &edit).err().expect("a flat mill leaves no stock").to_string();
    assert!(why.contains("stock to leave") && !why.contains("Parallel pattern"), "{why}");
}

/// #9203, the other order: a stored flat mill on Waterline and a page that
/// picks the ball, the Parallel pattern and a source that is not there. The
/// retry would judge Parallel against the stored flat mill, which the page
/// has already left; the missing source is the reason that applies.
#[test]
fn a_double_refusal_keeps_the_first_reason_when_the_retry_stops_at_its_first_part() {
    use crate::finishing3d::FinishPattern;
    const BALL: &str = "BN-0600";
    const FLAT: &str = "EM-0600-4FL";
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", crate::geometry::cube(crate::geometry::Point3::new(0.0, 0.0, 0.0), crate::geometry::Point3::new(20.0, 20.0, 8.0))));
    for name in [BALL, FLAT] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let mut stored = seed_params(OpType::Finish3D.ordinal());
    if let OpParams::Finish3D { pattern, stock_to_leave, stepdown, .. } = &mut stored {
        (*pattern, *stock_to_leave, *stepdown) = (FinishPattern::Waterline, 0.0, Some(1.0));
    }
    history.execute(&world, CreateOperation::new(&world, "F", FLAT, SrcRef::Entity("part".into()), stored.clone()).expect("create"));
    let mut drafted = stored;
    if let OpParams::Finish3D { pattern, .. } = &mut drafted {
        *pattern = FinishPattern::Parallel;
    }
    let edit = PageEdit { tool: Some(BALL.into()), src: Some(SrcRef::Entity("missing-part".into())), params: Some(drafted), ..PageEdit::default() };
    let why = EditOperationPage::new(&world, "F", &edit).err().expect("the source is not there").to_string();
    assert!(why.contains("missing-part") && !why.contains("flat end mill"), "{why}");
}
