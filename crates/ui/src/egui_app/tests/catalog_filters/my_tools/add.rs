//! #7637: "Add to document" for a tool of My tools, through the window. A
//! copy of a shipped tool lands as the shipped tool does (the speed of the
//! machine, its default holder), with and without a material of the document; a stored holder and
//! a typed speed stay; a component id or a name that the document has for
//! something else gets a number, and nothing of the document changes.
//! Provenance: our own tests over our own store; no HSMWorks material
//! involved.

use camcraft_app::commands::{EditDocumentComponent, SetWorkMaterial};
use camcraft_app::component_geometry::{ComponentBody, ComponentGeometry};
use camcraft_app::machine::Machine;
use camcraft_app::schema::ToolBody;
use camcraft_app::spun::SpunPoint;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::{testkit, tool_assembly as ta};

use super::super::super::tool_library_components::{A, B, shop};
use super::*;

pub(super) const FAST: &str = "EM-0300-2FL";
pub(super) const DEFAULT_HOLDER: &str = "BT30 ER20";

/// The definition and the holder body of a document tool.
pub(super) fn landed(h: &H, name: &str) -> (Tool, Option<ToolBody>) {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, name).unwrap_or_else(|| panic!("the document has {name}: {}", h.state().state.status));
    (model::tool_of(w, &e).expect("a tool"), tool_body::body_of(w, &e))
}

/// A mill with a top speed of 6000 and a default holder.
pub(super) fn slow_mill(h: &mut H) {
    let m = Machine { model: "Slow mill".into(), vendor: "Test".into(), spindle_min: Some(100.0), spindle_max: Some(6000.0), default_holder: Some(DEFAULT_HOLDER.into()), ..Machine::default() };
    testkit::machine(&h.state().state.world, "slow.mch", Some(&m));
    h.state_mut().state.doc_version += 1;
    h.run_steps(2);
}

pub(super) fn status(h: &H) -> String {
    h.state().state.status.to_string()
}

pub(super) fn run(h: &mut H, kind: CommandKind) {
    h.state_mut().state.pending.push_back(kind);
    h.run_steps(4);
}

/// The own tool `name` through the button of the Library page.
fn add_own(h: &mut H, dir: &std::path::Path, name: &str) {
    open(h, dir, ToolSource::Catalog);
    segment(h, MY_TOOLS);
    select(h, &format!("mine:{name}"));
    click_window_button(h, list::ADD);
    h.run_steps(3);
    take_copy(h);
}

/// A tool whose name the document has for another one is compared first: take
/// the one of the library.
fn take_copy(h: &mut H) {
    if h.state().state.tool_library.as_ref().is_some_and(|v| v.choice.is_some()) {
        h.get_by_role_and_label(Role::Button, "Add library tool").click();
        h.run_steps(4);
    }
}

fn shut(h: &H) -> bool {
    library_window(h).get_by_role_and_label(Role::Button, list::ADD).accesskit_node().is_disabled()
}

#[test]
fn a_copy_of_a_shipped_tool_lands_as_the_shipped_tool_does() {
    for material in [None, Some(WorkMaterial::ALL[0])] {
        let dir = folder("same-way");
        let mut h = shell_harness();
        h.run_steps(2);
        slow_mill(&mut h);
        if material.is_some() {
            let s = &mut h.state_mut().state;
            let set = SetWorkMaterial::new(&s.world, material).expect("material");
            s.history.execute(&s.world, set);
            s.doc_version += 1;
        }
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == FAST).expect("shipped").1;
        assert!(tool.rpm > 6000.0, "the shipped speed {} is over the limit of the machine", tool.rpm);
        run(&mut h, CommandKind::AddCatalogTool { name: FAST.into(), tool });
        let shipped = landed(&h, FAST);
        let said = status(&h);
        assert!(shipped.0.rpm <= 6000.0 && shipped.1.as_ref().is_some_and(|b| b.machine_default), "{said}");
        run(&mut h, CommandKind::Undo);
        open(&mut h, &dir, ToolSource::Catalog);
        select(&mut h, FAST);
        click_window_button(&mut h, item_actions::DUPLICATE);
        add_own(&mut h, &dir, FAST);
        let own = landed(&h, FAST);
        assert_eq!((own.0.rpm, own.0.feed), (shipped.0.rpm, shipped.0.feed), "{material:?}: the same speed by both ways");
        assert_eq!(own, shipped, "{material:?}: the same tool and holder by both ways");
        assert!(status(&h).contains(DEFAULT_HOLDER) && status(&h).contains("machine default"), "the holder is said: {}", status(&h));
        assert!(said.contains("catalog speed 15000 rpm held to the Slow mill's 6000"), "{said}");
        assert!(status(&h).contains("saved speed 15000 rpm held to the Slow mill's 6000"), "the speed is said: {}", status(&h));
        assert!(shut(&h), "the document has this very tool now");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_stored_holder_and_a_typed_speed_stay() {
    let dir = folder("stored");
    let mut h = shell_harness();
    h.run_steps(2);
    let name = seeded_in_holder(&mut h);
    let mut tool = landed(&h, &name).0;
    (tool.rpm, tool.feed) = (4321.0, 321.0);
    run(&mut h, CommandKind::ChangeTool { name: name.clone(), tool });
    assert_eq!(landed(&h, &name).0.rpm, 4321.0, "{}", status(&h));
    let was = landed(&h, &name);
    store::add_from(&h.state().state.world, &name, &store::library_path(&dir)).expect("saved");
    run(&mut h, CommandKind::DeleteTool(name.clone()));
    slow_mill(&mut h);
    assert_ne!(HOLDER, DEFAULT_HOLDER);
    add_own(&mut h, &dir, &name);
    assert_eq!(landed(&h, &name), was, "{}", status(&h));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_own_tool_with_a_taken_name_goes_in_under_a_number_and_says_so() {
    const NAME: &str = "EM-0800-4FL";
    let dir = folder("taken");
    let mut h = shell_harness();
    h.run_steps(2);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == NAME).expect("shipped").1;
    store::add_tool(NAME, tool.clone(), &store::library_path(&dir)).expect("saved");
    run(&mut h, CommandKind::AddTool { name: NAME.into(), tool: Tool { flute_len: tool.flute_len + 3.0, ..tool.clone() } });
    let document = landed(&h, NAME);
    open(&mut h, &dir, ToolSource::Catalog);
    select(&mut h, NAME);
    assert!(!shut(&h), "the shipped tool is another one than that of the document: the two are compared");
    segment(&mut h, MY_TOOLS);
    select(&mut h, &format!("mine:{NAME}"));
    assert!(!shut(&h), "the document has another tool of this name");
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, list::ADD);
    h.run_steps(3);
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.choice.is_some()), "both are shown first");
    take_copy(&mut h);
    let second = format!("{NAME} (2)");
    assert_eq!(landed(&h, &second).0.flute_len, tool.flute_len);
    assert_eq!(landed(&h, NAME), document, "the tool of the document stays");
    assert!(status(&h).contains("imported 1 tool"), "{}", status(&h));
    assert_eq!(h.state().state.history.done_len(), done + 1, "one undo step");
    // Now the document's own tool of that name becomes the same one.
    run(&mut h, CommandKind::ChangeTool { name: NAME.into(), tool });
    assert!(shut(&h), "the document has this very tool");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The comparison shows the tool as it would land: a saved speed over the limit
/// of the machine reads as the speed that the document gets.
#[test]
fn the_comparison_shows_the_speed_that_the_machine_gives() {
    let dir = folder("held");
    let mut h = shell_harness();
    h.run_steps(2);
    slow_mill(&mut h);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == FAST).expect("shipped").1;
    store::add_tool(FAST, tool.clone(), &store::library_path(&dir)).expect("saved");
    run(&mut h, CommandKind::AddTool { name: FAST.into(), tool: Tool { rpm: 5000.0, flute_len: tool.flute_len + 3.0, ..tool.clone() } });
    open(&mut h, &dir, ToolSource::Catalog);
    segment(&mut h, MY_TOOLS);
    select(&mut h, &format!("mine:{FAST}"));
    click_window_button(&mut h, list::ADD);
    h.run_steps(3);
    let says = |h: &H, part: &str| h.query_all_by_label_contains(part).next().is_some();
    assert!(says(&h, "saved speed 15000 rpm held to the Slow mill's 6000"), "the note says what the machine changed");
    let cells: Vec<String> = h.query_all_by_label_contains(" mm/min").filter_map(|n| n.accesskit_node().value()).filter(|l| l.starts_with("S ")).collect();
    take_copy(&mut h);
    let own = landed(&h, &format!("{FAST} (2)")).0;
    assert_eq!(own.rpm, 6000.0, "{}", status(&h));
    let landed = format!("S {} \u{b7} F {} mm/min", own.rpm, own.feed);
    assert!(cells.contains(&landed), "the table has the speed that landed, {landed}: {cells:?}");
    assert!(!cells.iter().any(|c| c.starts_with("S 15000 ")), "the stored speed does not land: {cells:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The document changed its arbor after the save: the tool of My tools comes
/// with the arbor that it was saved with, beside the one of the document.
#[test]
fn a_component_id_that_the_document_has_for_another_part_gets_a_number() {
    const ARBOR: &str = "bt40-cyl20";
    let dir = folder("arbor");
    let mut h = shell_harness();
    h.run_steps(2);
    shop(&mut h, true);
    let was = landed(&h, A);
    store::add_from(&h.state().state.world, A, &store::library_path(&dir)).expect("saved");
    let old = ta::component(&h.state().state.world, ARBOR).expect("the arbor");
    let p = SpunPoint::line;
    let body = ComponentBody::new(vec![p(0.0, 0.0), p(0.0, 25.0), p(70.0, 25.0), p(70.0, 0.0)], -70.0).expect("body");
    {
        let s = &mut h.state_mut().state;
        let longer = ComponentGeometry::axial("CSW", 70.0, Some(body)).expect("geometry");
        let edit = EditDocumentComponent::new(&s.world, old.component.clone(), longer).expect("edit");
        s.history.execute(&s.world, edit);
        s.doc_version += 1;
    }
    h.run_steps(2);
    let (document, table) = ((landed(&h, A), landed(&h, B)), ta::components(&h.state().state.world));
    assert_ne!(document.0, was, "the longer arbor moved the holder of the document's tool");
    add_own(&mut h, &dir, A);
    let second = format!("{A} (2)");
    assert_eq!(landed(&h, &second), was, "the tool as it was saved: {}", status(&h));
    let w = &h.state().state.world;
    let stack = ta::assembly_of(w, &model::find_by_name(w, &second).expect("tool")).expect("a stack");
    assert_eq!(stack.0[0].component, format!("{ARBOR} (2)"));
    assert_eq!(ta::component(w, &stack.0[0].component).map(|r| r.geometry), Some(old.geometry), "with its own arbor");
    assert_eq!((landed(&h, A), landed(&h, B)), document, "the tools of the document stay");
    assert_eq!(ta::components(w)[..table.len()], table[..], "and its rows");
    assert_eq!(ta::components(w).len(), table.len() + 1, "the shared parts are not doubled");
    assert!(status(&h).contains(&format!("'{ARBOR} (2)'")), "it is said: {}", status(&h));
    run(&mut h, CommandKind::Undo);
    assert_eq!(ta::components(&h.state().state.world), table, "one undo step");
    let _ = std::fs::remove_dir_all(&dir);
}
