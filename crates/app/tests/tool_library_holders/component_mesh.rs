//! #3643: a document component's body from a mesh file, through the
//! undoable `SetComponentMesh` and its MCP tool. Pinned: an STL spindle
//! holder with stored frames lands in the row and re-derives both tools
//! of the #3644 shop in one undo step; the judged holder body is never
//! narrower than the mesh over the mesh's length; undo and redo are
//! exact; the mesh record saves and opens again byte for byte, an edit of
//! the body drops it, and a library save refuses it; an STL lathe holder
//! gives the clearance of the same holder as boxes; every degenerate
//! file, bad frame and stack that cannot take the body is refused by
//! name and changes nothing. Provenance: our own tests over our own
//! commands and format.

use camcraft_app::commands::{ComponentMeshFile, EditDocumentComponent, MeshJudge, SetComponentMesh};
use camcraft_app::component_library::LibraryComponent;
use camcraft_app::model;
use camcraft_app::tool_assembly::{component, components};
use camcraft_app::tool_body::{BodyFrame, body_of, judged};
use camcraft_tools::frame::Frame;
use camcraft_tools::lathe_assembly::{LatheNode, LatheStation, resolve_lathe};
use camcraft_tools::mesh_file::Tri;
use camcraft_tools::tool_assembly::AssemblyNode;
use flecs_ecs::prelude::World;
use serde_json::json;

use super::assembly_cmds::{self as spindle, A, B};
use super::lathe_stack::{self as lathe, HOLDER_M};

const HOLDER: &str = "bt40-cyl20";

fn ascii_stl(tris: &[Tri]) -> String {
    let mut stl = String::from("solid body\n");
    for t in tris {
        stl.push_str("facet normal 0 0 0\nouter loop\n");
        for p in t {
            stl.push_str(&format!("vertex {} {} {}\n", p[0], p[1], p[2]));
        }
        stl.push_str("endloop\nendfacet\n");
    }
    stl.push_str("endsolid body\n");
    stl
}

/// A closed `n`-sided prism about Z, its corners at radius `r`, from
/// `z0` up to `z1`.
fn prism(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Tri> {
    let at = |j: usize, z: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        [r * th.cos(), r * th.sin(), z]
    };
    let mut tris = Vec::new();
    for j in 0..n {
        let (a0, a1, b0, b1) = (at(j, z0), at(j + 1, z0), at(j, z1), at(j + 1, z1));
        tris.push([a0, a1, b1]);
        tris.push([a0, b1, b0]);
        tris.push([[0.0, 0.0, z0], a1, a0]);
        tris.push([[0.0, 0.0, z1], b0, b1]);
    }
    tris
}

fn file(tag: &str, ext: &str, text: &str) -> String {
    static NEXT_FILE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = NEXT_FILE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("camcraft-component-mesh-{}-{serial}-{tag}.{ext}", std::process::id()));
    std::fs::write(&p, text).expect("write the mesh file");
    p.display().to_string()
}

#[test]
fn repeated_mesh_tags_keep_independent_files() {
    let first = file("isolation", "stl", "first fixture");
    let second = file("isolation", "stl", "second fixture");

    assert_ne!(first, second, "each mesh fixture needs its own path");
    assert_eq!(std::fs::read_to_string(&first).expect("read first fixture"), "first fixture");
    assert_eq!(std::fs::read_to_string(&second).expect("read second fixture"), "second fixture");

    std::fs::remove_file(first).expect("remove first fixture");
    std::fs::remove_file(second).expect("remove second fixture");
}

fn read(path: &str) -> ComponentMeshFile {
    ComponentMeshFile::read(std::path::Path::new(path)).expect("read the mesh file")
}

fn mcs() -> (String, Frame) {
    ("MCS".into(), Frame::IDENTITY)
}

/// The held holder's own port, so the stack mounts as before.
fn csw(w: &World) -> (String, Frame) {
    component(w, HOLDER).expect("holder").geometry.ports()[0].clone()
}

/// A Ø60 prism over the holder's 50 mm, where the drawn body is Ø50.
fn wide_holder(w: &World) -> (ComponentMeshFile, Vec<(String, Frame)>) {
    (read(&file("wide", "stl", &ascii_stl(&prism(24, 30.0, -50.0, 0.0)))), vec![mcs(), csw(w)])
}

/// The length (mm) over which the judged holder body of `tool` is at
/// least `r` in radius, and its largest radius.
fn reach(w: &World, tool: &str, r: f64) -> (f64, f64) {
    let e = model::find_by_name(w, tool).expect("tool");
    let (_, profile) = judged(w, &e, model::tool_of(w, &e).expect("a tool")).expect("judged");
    let bands = profile.expect("a holder body").bands().to_vec();
    let len = bands.iter().filter(|b| b.r >= r - 1e-9).map(|b| b.len).sum();
    (len, bands.iter().map(|b| b.r).fold(0.0, f64::max))
}

#[test]
fn an_stl_spindle_holder_lands_in_one_undo_step_and_is_never_narrower_than_the_mesh() {
    let (w, mut h) = spindle::shop();
    let before = spindle::snapshot(&w);
    let (_, widest) = reach(&w, A, 30.0);
    assert!(widest < 30.0 - 1e-6, "the drawn holder is narrower than the mesh: {widest}");

    let (f, frames) = wide_holder(&w);
    let cmd = SetComponentMesh::new(&w, HOLDER, &f, frames, MeshJudge::Spindle).expect("mesh body");
    assert_eq!(cmd.updated_tools(), vec![A.to_owned(), B.to_owned()]);
    h.execute(&w, cmd);

    let row = component(&w, HOLDER).expect("holder");
    let mesh = row.mesh.clone().expect("a mesh record");
    assert!(mesh.source.ends_with("wide.stl"), "{}", mesh.source);
    assert_eq!(mesh.frames.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["MCS", "CSW"]);
    assert!(row.lathe_body.is_none() && row.geometry.body().is_some(), "a revolved body, no lathe body");
    // The law: the judged body is never narrower than the steel, over
    // the steel's whole length, in each tool built from the holder.
    for tool in [A, B] {
        let (len, _) = reach(&w, tool, 30.0);
        assert!(len >= 50.0 - 1e-6, "{tool}: radius 30 only over {len} mm of the 50 mm holder");
    }

    let after = spindle::snapshot(&w);
    assert!(h.undo(&w));
    assert_eq!(spindle::snapshot(&w), before, "undo is exact");
    assert!(h.redo(&w));
    assert_eq!(spindle::snapshot(&w), after, "redo is exact");
}

#[test]
fn the_mesh_record_reopens_identically_an_edit_drops_it_and_a_library_save_refuses_it() {
    let (w, mut h) = spindle::shop();
    let (f, frames) = wide_holder(&w);
    h.execute(&w, SetComponentMesh::new(&w, HOLDER, &f, frames, MeshJudge::Spindle).expect("mesh body"));

    let text = camcraft_app::project::save_text(&w).expect("save");
    let doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    let row = doc["components"].as_array().and_then(|r| r.iter().find(|c| c["id"] == HOLDER)).cloned().expect("row");
    assert!(row["mesh"]["source"].as_str().is_some_and(|s| s.ends_with("wide.stl")), "{row}");
    assert_eq!(row["mesh"]["frames"].as_array().map(Vec::len), Some(2));
    let w2 = lathe::reopen(&text);
    assert_eq!(spindle::snapshot(&w2), spindle::snapshot(&w), "the rows, records and bodies");
    assert_eq!(camcraft_app::project::save_text(&w2).expect("save"), text, "save -> open -> save is byte-stable");

    let held = component(&w, HOLDER).expect("holder");
    let Err(e) = LibraryComponent::from_row(held) else { panic!("a library holds no mesh record") };
    assert!(e.contains(HOLDER) && e.contains("mesh record"), "{e}");

    // A hand edit of the body: the record no longer names the body.
    let (c, g) = spindle::holder();
    h.execute(&w, EditDocumentComponent::new(&w, c, g).expect("edit"));
    assert_eq!(component(&w, HOLDER).expect("holder").mesh, None);
    // A corrupt record refuses the file by name.
    let bad = text.replacen("\"source\":", "\"source\":\"\",\"was\":", 1);
    let w3 = camcraft_app::world::new_world();
    assert!(camcraft_app::project::open(&w3, &bad).is_err(), "an unknown key in the mesh record");
}

#[test]
fn an_stl_lathe_holder_gives_the_clearance_of_the_same_holder_as_boxes() {
    let (w, mut h) = lathe::lathe_shop();
    let e = model::find_by_name(&w, lathe::A).expect("tool");
    let clearance = |w: &World| match body_of(w, &e).expect("a lathe body").frame {
        BodyFrame::Lathe { clearance, .. } => clearance.words().collect::<Vec<f64>>(),
        BodyFrame::Spindle { .. } => panic!("a lathe-frame body"),
    };
    let boxes = clearance(&w);

    let held = lathe::holder_m();
    let stl = ascii_stl(held.lathe_body.as_ref().expect("boxes").facets());
    let seat = held.geometry.ports()[0].clone();
    let f = read(&file("lathe", "stl", &stl));
    let cmd = SetComponentMesh::new(&w, HOLDER_M, &f, vec![mcs(), seat], MeshJudge::Lathe).expect("mesh body");
    assert_eq!(cmd.updated_tools(), vec![lathe::A.to_owned()]);
    h.execute(&w, cmd);

    let row = component(&w, HOLDER_M).expect("holder");
    assert!(row.geometry.body().is_none() && row.lathe_body.is_some(), "facets as the lathe body");
    let got = clearance(&w);
    assert!(
        got.len() == boxes.len() && got.iter().zip(&boxes).all(|(a, b)| (a - b).abs() < 1e-9),
        "the mesh gives the box clearance: {got:?} vs {boxes:?}"
    );
    // The same as the tools-crate resolver for the stored row.
    let insert = lathe::insert("CNMG120408");
    let nodes = vec![
        LatheNode { node: AssemblyNode { component: row.component, geometry: row.geometry, mount: None }, body: row.lathe_body },
        LatheNode { node: AssemblyNode { component: insert.component, geometry: insert.geometry, mount: lathe::on(0) }, body: None },
    ];
    let r = resolve_lathe(&nodes, LatheStation::RADIAL_SHANK, None).expect("resolved");
    assert_eq!(got, r.clearance.expect("bands").words().collect::<Vec<f64>>());
}

#[test]
fn bad_files_frames_and_stacks_are_refused_by_name_and_change_nothing() {
    let (w, _h) = spindle::shop();
    let before = spindle::snapshot(&w);
    let stl = ascii_stl(&prism(12, 30.0, -50.0, 0.0));
    let frames = || vec![mcs(), csw(&w)];
    let refused = |f: &ComponentMeshFile, frames: Vec<(String, Frame)>, id: &str| {
        SetComponentMesh::new(&w, id, f, frames, MeshJudge::Spindle).err().expect("refused").to_string()
    };

    let e = ComponentMeshFile::read(std::path::Path::new(&file("txt", "txt", &stl))).expect_err("by extension");
    assert!(e.contains("STEP, STL or OBJ"), "{e}");
    for (tag, text) in [("empty", ""), ("junk", "solid x\nfacet normal oops\n"), ("flat", &ascii_stl(&[[[0.0; 3]; 3]]))] {
        let e = refused(&read(&file(tag, "stl", text)), frames(), HOLDER);
        assert!(e.contains(HOLDER) && e.contains("refused"), "{tag}: {e}");
    }
    let good = read(&file("good", "stl", &stl));
    let e = refused(&good, Vec::new(), HOLDER);
    assert!(e.contains(HOLDER), "an STL with no stored frames has no mounting frame: {e}");
    let e = refused(&good, vec![mcs(), mcs()], HOLDER);
    assert!(e.contains("MCS") && e.contains("twice"), "{e}");
    let e = refused(&good, vec![(" ".into(), Frame::IDENTITY)], HOLDER);
    assert!(e.contains("no name"), "{e}");
    let e = refused(&good, frames(), "no-such");
    assert!(e.contains("no-such"), "{e}");
    // The mesh has no port for the cutter bodies to mount on: the stacks
    // cannot take it, and the refusal names the component.
    let e = refused(&good, vec![mcs()], HOLDER);
    assert!(e.contains(HOLDER), "{e}");
    assert_eq!(spindle::snapshot(&w), before, "nothing changed");
    assert_eq!(components(&w), before.0);
}

#[test]
fn the_mcp_tool_sets_the_mesh_in_one_undo_step_and_refuses_by_name() {
    let mut m = super::component_mcp::shop();
    let w_frames = spindle::holder().1.ports()[0].clone();
    let path = file("mcp", "stl", &ascii_stl(&prism(24, 30.0, -50.0, 0.0)));
    let f = |(n, fr): &(String, Frame)| json!({ "name": n, "origin": fr.origin(), "z": fr.z(), "x": fr.x() });
    let frames = json!([f(&mcs()), f(&w_frames)]);
    let out = m.ok("set_tool_component_mesh", json!({ "id": HOLDER, "path": path, "frames": frames }));
    assert_eq!(out["updated_tools"], json!([A, B]), "{out}");
    assert!(out["component"]["component"]["mesh"]["source"].as_str().is_some_and(|s| s.ends_with("mcp.stl")), "{out}");
    // A listed row restates the record: the upsert takes it unchanged.
    let listed = out["component"]["component"].clone();
    let e = m.refused("upsert_tool_component", json!({ "component": listed }));
    assert!(e.contains("already so"), "{e}");
    let e = m.refused("set_tool_component_mesh", json!({ "id": HOLDER, "path": path, "judge": "mill" }));
    assert!(e.contains("unknown judge"), "{e}");
    let e = m.refused("set_tool_component_mesh", json!({ "id": HOLDER, "path": path }));
    assert!(e.contains(HOLDER), "{e}");
    m.ok("undo", json!({}));
    let rows = m.ok("list_tool_components", json!({ "scope": "document" }));
    let held = rows["components"].as_array().and_then(|r| r.iter().find(|c| c["component"]["id"] == HOLDER)).cloned();
    assert!(held.is_some_and(|r| r["component"].get("mesh").is_none()), "undo removed the record");
}

/// #4390: our STEP box (20 x 20 mm, 40 mm tall) with its MCS on the top
/// face and its one port, `CSW`, on the axis at the bottom face - the
/// fixture of `camcraft_tools::mesh_body`'s own tests. Its revolved
/// envelope has a radius of 14.14 mm.
pub(super) fn step_holder_text() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/tool_csys_box_iso13399.step");
    let s = std::fs::read_to_string(path).expect("the STEP fixture").replace("\r\n", "\n");
    let swap = |s: String, a: &str, b: &str| {
        assert!(s.contains(a), "the fixture has {a}");
        s.replacen(a, b, 1)
    };
    let s = swap(s, "#211 = CARTESIAN_POINT('', (0.0, 0.0, -40.0));", "#211 = CARTESIAN_POINT('', (0.0, 0.0, 0.0));");
    let s = swap(s, "AXIS2_PLACEMENT_3D('CSW1_2',", "AXIS2_PLACEMENT_3D('CSW',");
    swap(s, "#231 = CARTESIAN_POINT('', (10.0, 0.0, -20.0));", "#231 = CARTESIAN_POINT('', (0.0, 0.0, -40.0));")
}

/// #4390: a spindle body inside the bore that the holder clamps (an r 8
/// prism on a Ø20 shrink-fit bore) is refused by name: the outline is
/// never smaller than the steel. Nothing changes.
#[test]
fn a_spindle_body_inside_the_holder_bore_is_refused_by_name() {
    let (w, h) = spindle::shop();
    let (before, n0) = (spindle::snapshot(&w), h.done_len());
    let f = read(&file("narrow", "stl", &ascii_stl(&prism(24, 8.0, -50.0, 0.0))));
    let e = SetComponentMesh::new(&w, HOLDER, &f, vec![mcs(), csw(&w)], MeshJudge::Spindle)
        .err()
        .expect("a body inside the Ø20 bore is refused")
        .to_string();
    assert!(e.contains(HOLDER) && e.contains("Ø20") && e.contains("bore"), "{e}");
    assert_eq!(spindle::snapshot(&w), before, "nothing changed");
    assert_eq!(h.done_len(), n0);
}

/// #4390: the holder form's "Import model (STEP)…" path - a STEP holder
/// lands on the holder in one undo step, and undo is exact; the same
/// model on a holder that clamps Ø32 is inside that bore and is refused
/// by name.
#[test]
fn a_step_holder_body_lands_in_one_step_and_one_inside_the_bore_is_refused() {
    use camcraft_app::commands::UpsertDocumentComponent;
    use camcraft_tools::component::{ComponentKind, ToolComponent};

    let (w, mut h) = spindle::shop();
    let before = spindle::snapshot(&w);
    let f = read(&file("box", "step", &step_holder_text()));
    let cmd = SetComponentMesh::new(&w, HOLDER, &f, Vec::new(), MeshJudge::Spindle).expect("the STEP body lands");
    assert_eq!(cmd.updated_tools(), vec![A.to_owned(), B.to_owned()]);
    let n0 = h.done_len();
    h.execute(&w, cmd);
    assert_eq!(h.done_len(), n0 + 1, "one undo step");
    let row = component(&w, HOLDER).expect("holder");
    assert!(row.mesh.as_ref().is_some_and(|m| m.source.ends_with("box.step")), "{:?}", row.mesh);
    assert!(h.undo(&w));
    assert_eq!(spindle::snapshot(&w), before, "undo is exact");

    let (_, g) = spindle::holder();
    let kind = ComponentKind::AdaptiveItem { mcs: spindle::code("BT40"), csw: spindle::code("CYL 32") };
    let wide = ToolComponent::new("bt40-cyl32", "BT40 CYL 32", kind).expect("holder");
    let up = UpsertDocumentComponent::new(&w, wide, g).expect("upsert");
    h.execute(&w, up);
    let (held, n1) = (component(&w, "bt40-cyl32"), h.done_len());
    let e = SetComponentMesh::new(&w, "bt40-cyl32", &f, Vec::new(), MeshJudge::Spindle)
        .err()
        .expect("the Ø28.3 box is inside the Ø32 bore")
        .to_string();
    assert!(e.contains("bt40-cyl32") && e.contains("Ø32") && e.contains("bore"), "{e}");
    assert_eq!(component(&w, "bt40-cyl32"), held, "nothing changed");
    assert_eq!(h.done_len(), n1);
}
