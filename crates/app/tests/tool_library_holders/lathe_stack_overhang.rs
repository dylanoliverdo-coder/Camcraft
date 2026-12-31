//! #3643: a boring bar at its stated overhang in a VDI sleeve (the
//! distance from the bore's nose face to the cutting point), through the
//! document commands, the project file, a `.camtools` file and MCP.
//! Pinned: the Turning record and the lathe body are the tools-crate
//! resolver's with the sleeve at its true distance from the tip, and undo
//! restores the bare tool; a bad overhang is refused by name and changes
//! nothing; operations go Stale when the overhang moves the bands; a
//! stack with an overhang saves and opens again byte for byte, and a file
//! with a bad one is refused by the tool's name; a stack that opened
//! before this change opens with the file's records (the loader is no
//! stricter for old files); the MCP view reports the overhang; a retype
//! of a tool whose stack states an overhang away from Turning is refused
//! by name (the file would not open again).
//! Provenance: our own tests over our own commands and format.

use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock, SetToolAssembly};
use camcraft_app::machine::Machine;
use camcraft_app::mcp::Server;
use camcraft_app::model;
use camcraft_app::operation::{OpStatus, SrcRef, status_of};
use camcraft_app::project::{component_to_dto, tool_to_json};
use camcraft_app::schema::{AssemblyLink, DocumentComponent, Location, ToolAssembly, ToolBody};
use camcraft_app::tool_assembly::{assembly_of, components};
use camcraft_app::tool_body::{BodyFrame, body_of};
use camcraft_app::tool_library::export_tool_library;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::world::new_world;
use camcraft_tools::lathe_assembly::{LatheNode, LatheStation, resolve_lathe};
use camcraft_tools::tool_assembly::{AssemblyNode, Mount};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use super::lathe_stack::{A, facing, insert, on, reopen, revolve, turning, upsert};
use super::lathe_stack_sleeve::{BAR, SLEEVE, axial, bar, links, shop, sleeve};
use super::{call, import};

/// The sleeve stack with the bar's overhang `p`.
fn overhung(p: f64) -> Vec<AssemblyLink> {
    let mut l = links();
    l[1].mount = Some(Mount { projection_mm: Some(p), ..on(0).expect("mount") });
    l
}

type Snap = (Vec<DocumentComponent>, Tool, Option<ToolBody>, Option<ToolAssembly>);

fn snap(w: &World) -> Snap {
    let e = model::find_by_name(w, A).expect("tool");
    (components(w), model::tool_of(w, &e).expect("a tool"), body_of(w, &e), assembly_of(w, &e))
}

fn bands(w: &World) -> (f64, [f64; 3]) {
    let e = model::find_by_name(w, A).expect("tool");
    match body_of(w, &e).map(|b| b.frame) {
        Some(BodyFrame::Lathe { place, clearance, .. }) => (clearance.z_hi(), place.tip),
        other => panic!("a lathe body: {other:?}"),
    }
}

/// The shop with `A` on the stack `l`, applied.
fn assembled(l: Vec<AssemblyLink>) -> (World, History) {
    let (w, mut h) = shop(sleeve(axial()));
    h.execute(&w, SetToolAssembly::new(&w, A, l).expect("assembled"));
    (w, h)
}

/// Plan test 8: `SetToolAssembly` lands the resolver's placement and
/// bands for an overhang of 171 mm (the tip at -230.2, the sleeve 230.2
/// mm from it); undo restores the bare tool.
#[test]
fn a_bar_with_a_stated_overhang_equals_the_tools_crate_result() {
    let (w, mut h) = shop(sleeve(axial()));
    let e = model::find_by_name(&w, A).expect("tool");
    let bare = (model::tool_of(&w, &e).expect("a tool"), body_of(&w, &e));
    h.execute(&w, SetToolAssembly::new(&w, A, overhung(171.0)).expect("an overhung bar is assembled"));
    let rows = [sleeve(axial()), bar(), insert("CNMG120408")];
    let mounts = overhung(171.0).into_iter().map(|l| l.mount);
    let nodes: Vec<LatheNode> = rows
        .into_iter()
        .zip(mounts)
        .map(|(r, mount)| LatheNode { node: AssemblyNode { component: r.component, geometry: r.geometry, mount }, body: r.lathe_body })
        .collect();
    let r = resolve_lathe(&nodes, LatheStation::AXIAL_SHANK, None).expect("resolved");
    let body = body_of(&w, &e).expect("a lathe body");
    let BodyFrame::Lathe { place, clearance, .. } = &body.frame else { panic!("a lathe-frame body") };
    assert_eq!(*place, r.placement);
    let want = r.clearance.expect("bands");
    assert_eq!(clearance.words().collect::<Vec<_>>(), want.words().collect::<Vec<_>>(), "the same clearance bands");
    let (z_hi, tip) = bands(&w);
    assert!((z_hi - 230.2).abs() < 1e-6 && (tip[2] + 230.2).abs() < 1e-9, "{z_hi} {tip:?}");
    assert!(h.undo(&w));
    assert_eq!((model::tool_of(&w, &e).expect("a tool"), body_of(&w, &e)), bare, "undo restores the bare tool");
}

/// Plan test 9: a bad overhang is refused by name with the tool, the bar
/// and the sleeve, and nothing lands.
#[test]
fn a_bad_overhang_is_refused_by_name_and_changes_nothing() {
    let (w, _h) = shop(sleeve(axial()));
    let t = model::find_by_name(&w, A).expect("tool");
    let bare = model::tool_of(&w, &t).expect("a tool");
    for (p, part) in [(-5.0, "more than 0 mm"), (250.0, "no shank in the bore"), (140.0, "past the bore stop")] {
        let Err(e) = SetToolAssembly::new(&w, A, overhung(p)) else { panic!("the overhang {p} was assembled") };
        let e = e.to_string();
        assert!(e.contains(A) && e.contains("'S25 bar'") && e.contains("'VDI40 sleeve'") && e.contains(part), "{e}");
    }
    assert!(assembly_of(&w, &t).is_none() && body_of(&w, &t).is_none(), "nothing landed");
    assert_eq!(model::tool_of(&w, &t).expect("a tool"), bare, "the tool record is unchanged");
}

/// A lathe, a bar model, the stack `l` (rows with or without bodies) on
/// `A` and a generated Facing operation.
fn op_shop(l: Vec<AssemblyLink>, bodies: bool) -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    let stock = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 40.0 };
    h.execute(&w, SetStock::new(&w, stock, Location::default()).expect("stock"));
    let lathe = Machine { model: "Bench lathe".into(), kind: Some("lathe".into()), spindle_max: Some(6000.0), ..Default::default() };
    h.execute(&w, LoadMachine::new(&w, "lathe.mch".into(), Some(lathe)).expect("lathe"));
    let model = [(0.0, -16.0), (6.0, -16.0), (6.0, 2.0), (5.0, 2.0), (5.0, 16.0), (0.0, 16.0)];
    h.execute(&w, ImportModel::from_mesh("bar", revolve(&model, 16)));
    for row in [sleeve(axial()), bar(), insert("CNMG120408")] {
        upsert(&w, &mut h, if bodies { row } else { DocumentComponent { lathe_body: None, ..row } });
    }
    h.execute(&w, AddTool::new(&w, A, turning()).expect("tool"));
    h.execute(&w, SetToolAssembly::new(&w, A, l).expect("assembly"));
    h.execute(&w, CreateOperation::new(&w, "Face", A, SrcRef::Entity("bar".into()), facing()).expect("op"));
    h.execute(&w, GenerateOperation::new(&w, "Face").expect("generate"));
    (w, h)
}

fn op_status(w: &World) -> OpStatus {
    status_of(w, &model::find_by_name(w, "Face").expect("op"))
}

/// Plan test 16: with bodies, a new overhang moves the bands and the
/// operation goes Stale (the tool-body digest); with no bodies there are
/// no bands, and the operation keeps its status.
#[test]
fn operations_go_stale_when_the_overhang_changes_with_bodies_and_not_without() {
    for bodies in [true, false] {
        let (w, mut h) = op_shop(overhung(171.0), bodies);
        assert_ne!(op_status(&w), OpStatus::Stale, "generated after the assembly");
        h.execute(&w, SetToolAssembly::new(&w, A, overhung(181.0)).expect("a new overhang"));
        assert_eq!(op_status(&w) == OpStatus::Stale, bodies, "bodies {bodies}: {:?}", op_status(&w));
    }
}

/// Plan test 10: a stack with an overhang saves and opens again with the
/// same rows, record, body and stack, byte for byte on the next save.
#[test]
fn a_stack_with_a_bar_overhang_reopens_identically() {
    let (w, _h) = assembled(overhung(171.0));
    let text = camcraft_app::project::save_text(&w).expect("save");
    let w2 = reopen(&text);
    assert_eq!(snap(&w2), snap(&w));
    assert_eq!(camcraft_app::project::save_text(&w2).expect("save"), text, "save -> open -> save is byte-stable");
}

/// The project text of `w` edited by `f`.
fn edited(w: &World, f: impl Fn(&mut Value)) -> String {
    let mut v: Value = serde_json::from_str(&camcraft_app::project::save_text(w).expect("save")).expect("json");
    f(&mut v);
    v.to_string()
}

fn entity_mut<'a>(v: &'a mut Value, name: &str) -> &'a mut Value {
    v["entities"].as_array_mut().and_then(|e| e.iter_mut().find(|e| e["name"] == json!(name))).expect("entity")
}

/// Plan test 18: a stop-seated sleeve stack (no overhang) opens with the
/// same rows, record, body and stack, byte for byte on the next save: the
/// loader gives the spindle check the same input as before for it.
#[test]
fn a_stack_that_opens_today_opens_identically() {
    let (w, _h) = assembled(links());
    let text = camcraft_app::project::save_text(&w).expect("save");
    assert!(!text.contains("projection_mm"), "no overhang on file");
    let w2 = reopen(&text);
    assert_eq!(snap(&w2), snap(&w));
    assert_eq!(camcraft_app::project::save_text(&w2).expect("save"), text, "save -> open -> save is byte-stable");
    let (z_hi, _) = bands(&w2);
    assert!((z_hi - 210.2).abs() < 1e-6, "the bar on the stop, as before: {z_hi}");
}

/// Plan test 11: a file whose sleeve states no bore stop (the lathe
/// resolver refuses that stack today) still opens, with the file's
/// record and body: the loader is strict only for a stack with an
/// overhang.
#[test]
fn a_lathe_stack_that_opened_before_still_opens() {
    let (w, _h) = assembled(links());
    let text = edited(&w, |v| {
        let rows = v["components"].as_array_mut().expect("rows");
        let row = rows.iter_mut().find(|r| r["id"] == json!(SLEEVE)).expect("sleeve row");
        row["geometry"].as_object_mut().expect("geometry").remove("stops").expect("the sleeve's stop");
    });
    let w2 = reopen(&text);
    let (a, b) = (snap(&w2), snap(&w));
    assert_eq!((&a.1, &a.2, &a.3), (&b.1, &b.2, &b.3), "the file's record, body and stack");
    let row = a.0.iter().find(|r| r.component.id() == SLEEVE).expect("sleeve row");
    assert_eq!(row.geometry.stop("CSW"), None, "the file's sleeve, with no stop");
}

/// Plan test 12: a hand-edited file with a bad bar overhang is refused by
/// the tool's name, and no row lands.
#[test]
fn a_file_with_a_bad_bar_overhang_is_refused_by_the_tool_name() {
    let (w, _h) = assembled(overhung(171.0));
    for p in [json!(-5.0), json!(400.0)] {
        let text = edited(&w, |v| entity_mut(v, A)["tool"]["assembly"][1]["mount"]["projection_mm"] = p.clone());
        let w2 = new_world();
        let Err(e) = camcraft_app::project::open(&w2, &text) else { panic!("a bad overhang opened: {p}") };
        let e = e.to_string();
        assert!(e.contains(A) && e.contains("'S25 bar'") && e.contains("overhang"), "{e}");
        assert!(components(&w2).is_empty(), "no row landed");
    }
}

/// Plan test 17: a `.camtools` export of the overhung stack imports with
/// the same rows, record, body and stack; a hand-edited bad overhang and a
/// lathe-held grooving tool with a bar overhang are refused by name.
#[test]
fn a_bar_overhang_survives_a_camtools_round_trip() {
    let (w, _h) = assembled(overhung(171.0));
    let text = export_tool_library(&w).expect("export");
    let w2 = new_world();
    let mut h2 = History::default();
    import(&w2, &mut h2, &text, true).expect("import");
    assert_eq!(snap(&w2), snap(&w), "the rows, the record, the body and the stack");
    assert_eq!(export_tool_library(&w2).expect("export"), text, "export -> import -> export is byte-stable");

    let edit = |f: &dyn Fn(&mut Value)| {
        let mut v: Value = serde_json::from_str(&text).expect("json");
        let tools = v["tools"].as_array_mut().expect("tools");
        f(tools.iter_mut().find(|t| t["name"] == json!(A)).expect("tool row"));
        let w3 = new_world();
        let mut h3 = History::default();
        let Err(e) = import(&w3, &mut h3, &v.to_string(), true) else { panic!("a bad overhang imported") };
        assert!(components(&w3).is_empty() && model::find_by_name(&w3, A).is_none(), "nothing landed");
        e
    };
    let e = edit(&|t| t["definition"]["assembly"][1]["mount"]["projection_mm"] = json!(-5.0));
    assert!(e.contains(A) && e.contains("'S25 bar'") && e.contains("more than 0 mm"), "{e}");
    let groove = catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == ToolKind::Groove).expect("a grooving tool");
    let groove_def = tool_to_json(&groove);
    let e = edit(&|t| {
        let assembly = t["definition"]["assembly"].clone();
        t["definition"] = groove_def.clone();
        t["definition"]["assembly"] = assembly;
    });
    assert!(e.contains(A) && e.contains("not resolved yet"), "{e}");
}

/// Plan test 13: `set_tool_assembly` returns the view with the lathe
/// block and the stated seat, `get_tool_assembly` agrees, and a bad
/// overhang is refused by name with the stack unchanged.
#[test]
fn the_mcp_tools_set_and_read_a_bar_overhang() {
    let mut s = Server::new();
    s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }));
    let mut id = 0;
    let mut go = |name: &str, args: Value| {
        id += 1;
        call(&mut s, id, name, args)
    };
    for row in [sleeve(axial()), bar(), insert("CNMG120408")] {
        let (err, r) = go("upsert_tool_component", json!({ "component": component_to_dto(&row) }));
        assert!(!err, "{r}");
    }
    let (err, r) = go("add_tool", json!({ "name": A, "definition": tool_to_json(&turning()), "holder": "none" }));
    assert!(!err, "{r}");
    let links = |p: f64| {
        json!([
            { "component": SLEEVE },
            { "component": BAR, "mount": { "parent": 0, "projection_mm": p } },
            { "component": "cnmg", "mount": { "parent": 1 } },
        ])
    };
    let (err, set) = go("set_tool_assembly", json!({ "tool": A, "links": links(171.0) }));
    assert!(!err, "{set}");
    let seat = &set["lathe"]["seats"][0];
    assert_eq!((&seat["component"], &seat["holder"], &seat["stated"]), (&json!(BAR), &json!(SLEEVE), &json!(true)), "{set}");
    assert!((seat["overhang_mm"].as_f64().expect("overhang") - 171.0).abs() < 1e-9, "{set}");
    assert!((seat["in_bore_mm"].as_f64().expect("in bore") - 30.0).abs() < 1e-9, "{set}");
    let warns = seat["warnings"].as_array().expect("long overhang and short grip warn");
    assert!(warns.iter().any(|w| w.as_str().is_some_and(|s| s.contains("overhang"))), "{warns:?}");
    assert!(warns.iter().any(|w| w.as_str().is_some_and(|s| s.contains("grip"))), "{warns:?}");
    assert!((set["lathe"]["tip"][2].as_f64().expect("tip") + 230.2).abs() < 1e-9, "{set}");
    assert_eq!((&set["lathe"]["orientation"], &set["gauge_len"], &set["holder_body"]), (&json!(3), &json!(0.0), &json!(true)));
    let (err, get) = go("get_tool_assembly", json!({ "tool": A }));
    assert!(!err && get == set, "{get}");
    let (err, e) = go("set_tool_assembly", json!({ "tool": A, "links": links(-5.0) }));
    let e = e.as_str().unwrap_or_default().to_owned();
    assert!(err && e.contains(A) && e.contains("'S25 bar'") && e.contains("more than 0 mm"), "{e}");
    let (err, again) = go("get_tool_assembly", json!({ "tool": A }));
    assert!(!err && again == set, "the stack is unchanged: {again}");
}

/// Review blocker of head a3778a27: a Turning tool whose stack states a
/// bar overhang cannot be retyped to a grooving, threading, form or
/// boring tool (the saved file would not open again); each retype is
/// refused by name and nothing changes. The same retype of a stop-seated
/// stack still lands, saves and opens.
#[test]
fn a_retype_away_from_turning_with_a_bar_overhang_is_refused_by_name() {
    let (w, h) = assembled(overhung(171.0));
    let kind_of = |k: ToolKind| catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == k).expect("a catalog tool");
    let before = snap(&w);
    let steps = h.done_len();
    for k in [ToolKind::Groove, ToolKind::Thread, ToolKind::Form, ToolKind::Bore] {
        let Err(e) = ChangeTool::new(&w, A, kind_of(k)) else { panic!("{k:?}: the retype was accepted") };
        let e = e.to_string();
        assert!(e.contains(A) && e.contains("overhang of a bar in a bore") && e.contains("turning tool"), "{k:?}: {e}");
        assert_eq!(snap(&w), before, "{k:?}: nothing changed");
        assert_eq!(h.done_len(), steps, "{k:?}: no history step");
    }
    let text = camcraft_app::project::save_text(&w).expect("save");
    assert_eq!(snap(&reopen(&text)), before, "the file still opens");

    let (w, mut h) = assembled(links());
    h.execute(&w, ChangeTool::new(&w, A, kind_of(ToolKind::Groove)).expect("a stop-seated stack retypes as before"));
    let text = camcraft_app::project::save_text(&w).expect("save");
    assert_eq!(snap(&reopen(&text)), snap(&w), "and saves and opens");
}
