//! #7637: what goes into My tools comes back the same. A component id is
//! unique in one document only, so two jobs can hold `arbor-1` with two gauge
//! lengths. Pinned: both tools keep their own arbor, body, cutter and stack,
//! whichever row stands first; a tool that the strict reader refuses does not
//! stop the save of a different one. Provenance: our own tests over our own
//! store and commands.

use std::path::PathBuf;

use camcraft_app::commands::{AddTool, EditDocumentComponent, History, ImportTools, SetToolAssembly, SetToolBody, SetToolCutter, UpsertDocumentComponent};
use camcraft_app::my_tools as store;
use camcraft_app::schema::DocumentComponent;
use camcraft_app::tool_assembly::{self as ta, components};
use camcraft_app::tool_library::{LibraryTool, export_tool_library, parse_tool_library};
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::world::new_world;
use camcraft_tools::component::{ComponentKind, ToolComponent};
use camcraft_tools::component_geometry::{ComponentBody, ComponentGeometry};
use camcraft_tools::spun::SpunPoint;
use flecs_ecs::prelude::World;

use super::super::assembly_cmds::{INSERT, code, fly, insert, link, on};
use super::super::{DRAWN, MESH, cat, source};

const ARBOR: &str = "arbor-1";

/// A library file of its own for one test; the folder goes with the value.
struct Shelf(PathBuf);

impl Shelf {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft_my_tools_whole_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn path(&self) -> PathBuf {
        store::library_path(&self.0)
    }

    fn tools(&self) -> Vec<LibraryTool> {
        store::load(&self.path()).expect("My tools reads")
    }

    fn tool(&self, name: &str) -> LibraryTool {
        self.tools().into_iter().find(|t| t.name == name).unwrap_or_else(|| panic!("My tools holds '{name}'"))
    }
}

impl Drop for Shelf {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The arbor `id` with the gauge length `len`.
fn arbor(id: &str, len: f64) -> (ToolComponent, ComponentGeometry) {
    let p = SpunPoint::line;
    let body = ComponentBody::new(vec![p(0.0, 0.0), p(0.0, 25.0), p(len, 25.0), p(len, 0.0)], -len).expect("body");
    let kind = ComponentKind::AdaptiveItem { mcs: code("BT40"), csw: code("CYL 20") };
    (ToolComponent::new(id, "Arbor", kind).expect("arbor"), ComponentGeometry::axial("CSW", len, Some(body)).expect("geometry"))
}

/// A job with one tool on the arbor `arbor-1` of the gauge length `len`, which
/// is the first or the last row of the component table.
fn job(tool: &str, len: f64, arbor_first: bool) -> (World, History) {
    let (w, mut h) = (new_world(), History::default());
    let mut rows = vec![arbor(ARBOR, len), fly("fly-25", 12.5), insert("CCMT09T304")];
    if !arbor_first {
        rows.rotate_left(1);
    }
    for (c, g) in rows {
        h.execute(&w, UpsertDocumentComponent::new(&w, c, g).expect("row"));
    }
    let blank = Tool { kind: ToolKind::BullNose, diameter: 20.0, corner_r: 0.2, flute_len: 5.0, shank_d: 20.0, ..cat("EM-1200-2FL") };
    h.execute(&w, AddTool::new(&w, tool, blank).expect("tool"));
    let stack = vec![link(ARBOR, None), link("fly-25", on(0, None)), link(INSERT, on(1, Some("CSW1")))];
    h.execute(&w, SetToolAssembly::new(&w, tool, stack).expect("stack"));
    (w, h)
}

/// The tool as its document states it.
fn stated(w: &World, name: &str) -> LibraryTool {
    let all = parse_tool_library(&export_tool_library(w).expect("export")).expect("reads");
    all.into_iter().find(|t| t.name == name).expect("the tool")
}

/// The rows that the stack of `t` names, in the order of the stack.
fn rows(t: &LibraryTool) -> Vec<DocumentComponent> {
    let a = t.assembly.as_ref().expect("a stack");
    a.stack.0.iter().map(|l| a.rows.iter().find(|(_, r)| r.component.id() == l.component).expect("the row").1.clone()).collect()
}

/// The gauge length of the arbor that the stack names, and the one that the
/// tool gets when its stack is resolved again (the next edit does that).
fn gauges(t: &LibraryTool) -> (f64, f64) {
    let r = rows(t);
    let a = t.assembly.as_ref().expect("a stack");
    let again = ta::derive(&t.name, &t.tool, &a.stack.0, &r).expect("resolves");
    (-r[0].geometry.port("CSW").expect("the port").origin()[2], again.gauge_len)
}

/// Everything of a tool but its number and the ids of its rows.
fn assert_whole(was: &LibraryTool, now: &LibraryTool) {
    let n = &was.name;
    assert_eq!(was.tool, now.tool, "{n}: the record");
    assert_eq!(was.body, now.body, "{n}: the holder body");
    assert_eq!(was.cutter, now.cutter, "{n}: the drawn cutter");
    assert_eq!(was.assembly.is_some(), now.assembly.is_some(), "{n}: the stack");
    if was.assembly.is_none() {
        return;
    }
    let mounts = |t: &LibraryTool| t.assembly.iter().flat_map(|a| a.stack.0.iter().map(|l| l.mount.clone())).collect::<Vec<_>>();
    assert_eq!(mounts(was), mounts(now), "{n}: how the parts sit");
    let content = |t: &LibraryTool| {
        let part = |r: DocumentComponent| (r.component.name().to_owned(), r.component.kind().clone(), r.geometry, r.milling, r.running, r.lathe_body, r.mesh);
        rows(t).into_iter().map(part).collect::<Vec<_>>()
    };
    assert_eq!(content(was), content(now), "{n}: the content of its rows");
}

/// Two jobs with the id `arbor-1` for two arbors: both tools stay whole, in
/// each order of the save and of the rows.
#[test]
fn two_jobs_with_one_component_id_keep_their_own_arbor() {
    let mut seen = Vec::new();
    for (first, second) in [(true, false), (false, true), (true, true)] {
        let shelf = Shelf::new(&format!("two_{first}_{second}"));
        let (one, _h1) = job("Long", 90.0, first);
        let (two, _h2) = job("Short", 50.0, second);
        for (w, name) in [(&one, "Long"), (&two, "Short")] {
            store::add_from(w, name, &shelf.path()).expect("saved");
        }
        let (long, short) = (shelf.tool("Long"), shelf.tool("Short"));
        let was = (gauges(&stated(&one, "Long")), gauges(&stated(&two, "Short")));
        seen.push(((first, second), was, (gauges(&long), gauges(&short)), (long, short), (stated(&one, "Long"), stated(&two, "Short"))));
    }
    let short: Vec<_> = seen.iter().map(|(order, was, now, ..)| (order, was, now)).collect();
    assert!(seen.iter().all(|(_, was, now, ..)| was == now), "(order, (Long, Short) before, (Long, Short) after), each (row, resolved again): {short:#?}");
    for (_, _, _, now, was) in &seen {
        assert_whole(&was.0, &now.0);
        assert_whole(&was.1, &now.1);
    }
}

/// #7153: a thread mill of a machine's tool table has no pitch, and the strict
/// reader refuses it. That is no reason to refuse the end mill beside it.
#[test]
fn a_tool_that_the_reader_refuses_does_not_stop_the_save_of_a_different_tool() {
    let shelf = Shelf::new("pitch");
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, AddTool::new(&w, "Mill", cat("EM-0600-4FL")).expect("tool"));
    let thread = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == ToolKind::ThreadMill).expect("a thread mill").1;
    let bare = LibraryTool::bare("Thread", Tool { pitch: 0.0, ..thread });
    h.execute(&w, ImportTools::new(&w, vec![bare]).expect("a table lands it"));
    let whole = parse_tool_library(&export_tool_library(&w).expect("export"));
    assert!(whole.is_err_and(|why| why.contains("Thread")), "the reader refuses the thread mill");
    assert_eq!(store::add_from(&w, "Mill", &shelf.path()).as_deref(), Ok("Mill"));
    let before = std::fs::read(shelf.path()).expect("the file");
    assert!(store::add_from(&w, "Thread", &shelf.path()).is_err_and(|why| why.contains("'Thread'")), "the tool itself is refused by name");
    assert_eq!(std::fs::read(shelf.path()).expect("the file"), before, "and nothing is written");
}

/// The ids of the rows in the file, each once, in the order of the tools.
fn ids(shelf: &Shelf) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in shelf.tools().iter().filter(|t| t.assembly.is_some()).flat_map(rows) {
        if !out.iter().any(|id| id == r.component.id()) {
            out.push(r.component.id().to_owned());
        }
    }
    out
}

/// The second arbor has an id of its own, an equal part is shared, a third job
/// finds its arbor again, and a row that no tool uses goes with its tool.
#[test]
fn an_equal_part_is_shared_and_an_unused_one_goes_with_its_tool() {
    let shelf = Shelf::new("shared");
    let (one, _h1) = job("Long", 90.0, true);
    let (two, _h2) = job("Short", 50.0, true);
    let (three, _h3) = job("Again", 50.0, false);
    store::add_from(&one, "Long", &shelf.path()).expect("saved");
    assert_eq!(ids(&shelf), [ARBOR, "fly-25", INSERT]);
    store::add_from(&two, "Short", &shelf.path()).expect("saved");
    assert_eq!(ids(&shelf), [ARBOR, "fly-25", INSERT, "arbor-1 (2)"], "one row for each different part");
    store::add_from(&three, "Again", &shelf.path()).expect("saved");
    assert_eq!(ids(&shelf).len(), 4, "the arbor of 50 mm is there already: {:?}", ids(&shelf));
    // Duplicate on the Library page puts a tool of the file in again.
    let copy = store::add(shelf.tool("Short"), &shelf.path()).expect("copied");
    assert_eq!((copy.as_str(), ids(&shelf).len()), ("Short (2)", 4));
    assert_whole(&stated(&two, "Short"), &shelf.tool("Short (2)"));
    let was = [stated(&two, "Short"), stated(&three, "Again")];
    store::remove(&shelf.path(), "Long").expect("removed");
    assert_eq!(ids(&shelf).iter().filter(|id| id.starts_with(ARBOR)).collect::<Vec<_>>(), ["arbor-1 (2)"], "the arbor of 90 mm went with its tool");
    for t in &was {
        assert_whole(t, &shelf.tool(&t.name));
    }
    // The id is free again: it means what the next job says.
    store::add_from(&one, "Long", &shelf.path()).expect("saved again");
    assert_whole(&stated(&one, "Long"), &shelf.tool("Long"));
    for t in &was {
        assert_whole(t, &shelf.tool(&t.name));
    }
}

/// Two parts of one stack with one id family and one shape stay two parts, also
/// where the document has only one of them.
#[test]
fn two_parts_of_one_stack_never_become_one() {
    let (w, _h) = job("Pair", 60.0, true);
    let mut pair = stated(&w, "Pair");
    let (c, g) = arbor("arbor-1 (2)", 60.0);
    pair.assembly.as_mut().expect("a stack").rows.push((9, DocumentComponent::new(c, g)));
    let (landed, notes) = store::for_document(&w, pair).expect("fits");
    let mut found: Vec<String> = landed.assembly.expect("a stack").rows.iter().map(|(_, r)| r.component.id().to_owned()).collect();
    found.sort();
    assert_eq!(found, [ARBOR, "arbor-1 (2)", "fly-25", INSERT]);
    assert!(notes.is_empty(), "{notes:?}");
}

/// Drawn, meshed and stand-in holders, a drawn cutter and a stack in one file:
/// the save compares each tool, so a tool that would change stops it.
#[test]
fn each_kind_of_tool_stays_whole_beside_the_others() {
    let shelf = Shelf::new("kinds");
    let (w, mut h) = source();
    let tool = cat("EM-0800-4FL");
    h.execute(&w, AddTool::new(&w, "Neck", tool.clone()).expect("tool"));
    let neck = camcraft_tools::cutter_fit::necked(&tool, camcraft_tools::cutter_fit::Neck { d: 7.0, len: 6.0 }).expect("neck");
    h.execute(&w, SetToolCutter::new(&w, "Neck", Some(neck)).expect("cutter"));
    h.execute(&w, SetToolBody::library(&w, "Neck", "BT40 ER32", None, Some(40.0)).expect("holder"));
    let (lathe, _l) = super::super::lathe_stack::lathe_shop();
    let (stack, _s) = job("Stack", 70.0, true);
    let docs = [(&w, vec![DRAWN, MESH, "Eight", "Neck"]), (&stack, vec!["Stack"])];
    let mut was: Vec<LibraryTool> = docs.iter().flat_map(|(w, names)| names.iter().map(|n| stated(w, n))).collect();
    was.extend(parse_tool_library(&export_tool_library(&lathe).expect("export")).expect("reads"));
    assert!(was.iter().filter(|t| t.assembly.is_some()).count() > 1 && was.iter().any(|t| t.cutter.is_some()));
    for t in &was {
        store::add(t.clone(), &shelf.path()).unwrap_or_else(|why| panic!("{}: {why}", t.name));
    }
    for t in &was {
        assert_whole(t, &shelf.tool(&t.name));
    }
}

/// Each shipped tool goes in and comes back the same.
#[test]
fn each_shipped_tool_can_be_saved() {
    let shelf = Shelf::new("shipped");
    let mut refused = Vec::new();
    for (name, tool) in camcraft_app::tools::catalog() {
        let _ = std::fs::remove_file(shelf.path());
        match store::add_tool(name, tool.clone(), &shelf.path()) {
            Ok(_) => assert_eq!(shelf.tool(name).tool, tool),
            Err(why) => refused.push(why),
        }
    }
    assert!(refused.is_empty(), "{refused:#?}");
}

/// The way back into the job that the tool came from: its arbor is found again
/// by its content, so the document gets no twin row, and it knows its tool.
#[test]
fn a_tool_comes_home_to_its_own_arbor() {
    let shelf = Shelf::new("home");
    let (one, _h1) = job("Long", 90.0, true);
    let (two, _h2) = job("Short", 50.0, true);
    store::add_from(&one, "Long", &shelf.path()).expect("saved");
    store::add_from(&two, "Short", &shelf.path()).expect("saved");
    let short = shelf.tool("Short");
    assert_eq!(rows(&short)[0].component.id(), "arbor-1 (2)");
    let (home, notes) = store::for_document(&two, short.clone()).expect("fits");
    assert_eq!((rows(&home)[0].component.id(), notes.len()), (ARBOR, 0), "{notes:?}");
    assert!(store::is_in(&two, &short), "the document has this very tool");
    // In the other job the id `arbor-1` is the long one.
    let (away, notes) = store::for_document(&one, short.clone()).expect("fits");
    assert_eq!(rows(&away)[0].component.id(), "arbor-1 (2)");
    assert!(notes.is_empty(), "the id is free there: {notes:?}");
    assert_whole(&stated(&two, "Short"), &away);
    // A changed tool of the same name is not the same tool.
    let (c, g) = arbor(ARBOR, 55.0);
    let mut h = History::default();
    h.execute(&two, EditDocumentComponent::new(&two, c, g).expect("edit"));
    assert!(!store::is_in(&two, &short));
    let (_, notes) = store::for_document(&two, shelf.tool("Long")).expect("fits");
    assert!(notes.iter().any(|n| n.contains("'arbor-1 (2)'")), "{notes:?}");
}

/// A built-in part that is not the built-in one any more does not keep an id
/// that says so.
#[test]
fn a_changed_built_in_part_gets_the_id_of_a_user_copy() {
    let shelf = Shelf::new("builtin");
    let of = |len: f64| {
        let (w, _h) = job("T", len, true);
        let mut t = stated(&w, "T");
        let a = t.assembly.as_mut().expect("a stack");
        let (c, _) = arbor("builtin:holder:Arbor", len);
        a.stack.0[0].component = c.id().to_owned();
        a.rows.iter_mut().find(|(_, r)| r.component.id() == ARBOR).expect("the row").1.component = c;
        t
    };
    for len in [90.0, 50.0, 60.0] {
        store::add(of(len), &shelf.path()).expect("saved");
    }
    let arbors: Vec<String> = shelf.tools().iter().map(|t| rows(t)[0].component.id().to_owned()).collect();
    assert_eq!(arbors, ["builtin:holder:Arbor", "user:holder:Arbor", "user:holder:Arbor (2)"]);
    for (name, len) in [("T", 90.0), ("T (2)", 50.0), ("T (3)", 60.0)] {
        assert_whole(&of(len), &LibraryTool { name: "T".into(), ..shelf.tool(name) });
    }
}

/// The import itself never drops the second of two parts with one id: a
/// caller that puts tools of two sources together is told.
#[test]
fn an_import_of_two_parts_with_one_id_is_refused_by_the_id() {
    let (one, _h1) = job("Long", 90.0, true);
    let (two, _h2) = job("Short", 50.0, true);
    let into = new_world();
    let tools = vec![stated(&one, "Long"), stated(&two, "Short")];
    assert!(ImportTools::new(&into, tools).is_err_and(|e| e.to_string().contains("'arbor-1'")));
    let (three, _h3) = job("Same", 90.0, false);
    assert!(ImportTools::new(&into, vec![stated(&one, "Long"), stated(&three, "Same")]).is_ok(), "an equal part is shared");
    assert!(components(&into).is_empty());
}

/// A plain library file into a document that has the id for another part: it
/// is refused by the id, as the import law says, and nothing changes.
#[test]
fn a_plain_import_never_takes_the_wrong_part_in_silence() {
    let (one, _h1) = job("Long", 90.0, true);
    let (two, mut h) = job("Short", 50.0, true);
    let before = (components(&two), export_tool_library(&two).expect("export"));
    let why = super::super::import(&two, &mut h, &export_tool_library(&one).expect("export"), true).expect_err("refused");
    assert!(why.contains("tool component 'arbor-1'") && why.contains("nothing imported"), "{why}");
    assert_eq!((components(&two), export_tool_library(&two).expect("export")), before);
}

/// The save proves itself: a tool that the file would give back different is
/// refused by name, and the file stays.
#[test]
fn a_tool_that_would_come_back_different_is_not_saved() {
    let shelf = Shelf::new("proof");
    let (w, _h) = job("Long", 90.0, true);
    store::add_from(&w, "Long", &shelf.path()).expect("saved");
    let before = std::fs::read(shelf.path()).expect("the file");
    let mut other = LibraryTool { name: "Other".into(), ..stated(&w, "Long") };
    // The reader gives the body of a stack its own source word.
    other.body.as_mut().expect("a body").source = "by hand".into();
    assert!(store::add(other, &shelf.path()).is_err_and(|why| why.contains("'Other'") && why.contains("nothing is written")));
    assert_eq!(std::fs::read(shelf.path()).expect("the file"), before);
}

/// On a machine with a default holder: a stack states its own holder or none,
/// so it takes no default; a tool with another speed or holder than the machine
/// would give now is still the same tool when the document has it like that.
#[test]
fn a_stack_takes_no_default_holder_and_the_document_knows_its_tool() {
    let (w, mut h) = job("Long", 90.0, true);
    h.execute(&w, AddTool::new(&w, "Fast", cat("EM-0300-2FL")).expect("tool"));
    let mill = camcraft_app::machine::Machine { model: "Slow mill".into(), spindle_max: Some(6000.0), default_holder: Some("BT40 ER32".into()), ..Default::default() };
    h.execute(&w, camcraft_app::commands::LoadMachine::new(&w, "slow.mch".into(), Some(mill)).expect("machine"));
    let bare = LibraryTool { body: None, ..stated(&w, "Long") };
    let alone = LibraryTool { assembly: None, ..bare.clone() };
    assert!(store::for_document(&w, alone).expect("fits").0.body.is_some(), "the holder of the machine takes this shank");
    assert!(store::for_document(&w, bare).expect("fits").0.body.is_none());
    let fast = stated(&w, "Fast");
    assert!(store::is_in(&w, &fast), "as it was saved");
    let (landed, notes) = store::for_document(&w, fast.clone()).expect("fits");
    assert_eq!((landed.tool.rpm, landed.body.is_some(), notes.len()), (6000.0, true, 2), "{notes:?}");
    assert!(!store::is_in(&w, &LibraryTool { tool: Tool { feed: 1.0, ..fast.tool.clone() }, ..fast }));
}
