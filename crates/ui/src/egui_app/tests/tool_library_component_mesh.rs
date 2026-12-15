//! #3643: the component editor's "Body from file…". Pinned: the picked
//! STL lands with the typed frames and judge as ONE `SetComponentMesh`,
//! the row's mesh record shows read-only, and undo restores the row; a
//! refusal of the file, of a frame or of the command shows its text by
//! name in the window and changes nothing; every input of the group has
//! its own accessible name, and Add frame, Remove frame and the judge
//! edit the window's draft only.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use std::path::PathBuf;

use camcraft_app::commands::MeshJudge;
use camcraft_app::schema::DocumentComponent;
use camcraft_app::tool_assembly as ta;
use egui::accesskit::Role;

use super::tool_library_components::{A, B, done, lib_dir, open_library, shell, shop, shows, undo};
use super::tool_library_editor::{H, click_window_button, library_window};
use super::*;
use crate::egui_app::tool_library_dialog::component_edit::{self, mesh};
use crate::state::{ErrorScope, MeshFrameDraft};

const HOLDER: &str = "bt40-cyl20";

type Tri = [[f64; 3]; 3];

/// A closed `n`-sided prism about Z, corners at radius `r`, `z0` to `z1`.
fn prism(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Tri> {
    let at = |j: usize, z: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        [r * th.cos(), r * th.sin(), z]
    };
    let mut tris = Vec::new();
    for j in 0..n {
        let (a0, a1, b0, b1) = (at(j, z0), at(j + 1, z0), at(j, z1), at(j + 1, z1));
        tris.extend([[a0, a1, b1], [a0, b1, b0], [[0.0, 0.0, z0], a1, a0], [[0.0, 0.0, z1], b0, b1]]);
    }
    tris
}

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

fn mesh_file(tag: &str, ext: &str, text: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft-3643-ui-{}-{tag}.{ext}", std::process::id()));
    if let Err(e) = std::fs::write(&p, text) {
        panic!("write {}: {e}", p.display());
    }
    p
}

/// A Ø60 holder prism over the holder's 50 mm.
fn wide_stl(tag: &str) -> PathBuf {
    mesh_file(tag, "stl", &ascii_stl(&prism(24, 30.0, -50.0, 0.0)))
}

fn row(h: &H) -> DocumentComponent {
    ta::component(&h.state().state.world, HOLDER).unwrap_or_else(|| panic!("{HOLDER} is in the document"))
}

/// The #3644 shop with the holder open in the component editor.
fn editor(test: &str) -> H {
    let dir = lib_dir(test);
    let mut h = shell(&dir);
    shop(&mut h, true);
    open_library(&mut h);
    component_edit::open(&mut h.state_mut().state, HOLDER);
    h.run_steps(3);
    h
}

/// The mounting frame on the file's axes and the holder's own port.
fn holder_frames(h: &H) -> Vec<MeshFrameDraft> {
    let (port, f) = row(h).geometry.ports()[0].clone();
    vec![MeshFrameDraft::named("MCS"), MeshFrameDraft::of(&port, &f)]
}

fn set_frames(h: &mut H, frames: Vec<MeshFrameDraft>) {
    let held = row(h);
    let st = &mut h.state_mut().state;
    let mut d = st.mesh_draft(&held);
    d.frames = frames;
    st.set_mesh_draft(d);
}

/// The picker's answer: what "Body from file…" does with a picked path.
fn picked(h: &mut H, path: &std::path::Path) {
    h.state_mut().state.set_component_mesh_from(path);
    h.run_steps(3);
}

fn refusal(h: &H) -> String {
    h.state().state.error_for(ErrorScope::Tool).map(str::to_owned).unwrap_or_default()
}

#[test]
fn body_from_file_lands_one_set_component_mesh_and_undo_restores_the_row() {
    let mut h = editor("mesh-pick");
    assert!(library_window(&h).query_by_role_and_label(Role::Button, mesh::PICK).is_some(), "the picker button");
    assert!(shows(&h, "none"), "no mesh record yet");
    let before = row(&h);
    let steps = done(&h);
    let frames = holder_frames(&h);
    set_frames(&mut h, frames);
    picked(&mut h, &wide_stl("pick"));

    assert_eq!(refusal(&h), "", "no refusal");
    assert_eq!(done(&h), steps + 1, "the body is one undo step");
    let after = row(&h);
    let record = after.mesh.clone().unwrap_or_else(|| panic!("a mesh record"));
    assert!(record.source.ends_with("pick.stl"), "{}", record.source);
    let names: Vec<&str> = record.frames.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["MCS", "CSW"], "the typed frames are the stored frames");
    assert!(after.lathe_body.is_none() && after.geometry.body().is_some(), "the spindle judge: a revolved body");
    let status = h.state().state.status.clone();
    assert!(status.contains(A) && status.contains(B), "both tools follow: {status}");
    assert!(shows(&h, &record.source), "the record's file name shows read-only");

    undo(&mut h);
    assert_eq!(done(&h), steps);
    let back = row(&h);
    assert_eq!(back.mesh, None, "undo drops the record");
    assert!(back.geometry == before.geometry && back.lathe_body == before.lathe_body, "undo restores the body");
}

#[test]
fn a_refused_mesh_body_shows_its_text_by_name_and_changes_nothing() {
    let mut h = editor("mesh-refuse");
    let steps = done(&h);
    let file = wide_stl("refuse");

    // The command refuses: no mounting frame among the stored frames.
    let port_only = holder_frames(&h).split_off(1);
    set_frames(&mut h, port_only);
    picked(&mut h, &file);
    let e = refusal(&h);
    assert!(e.starts_with("mesh body not set: ") && e.contains(HOLDER) && e.contains("is refused"), "{e}");
    assert!(super::tool_library_assembly::reasons::row_has(&h, &e), "the refusal is an Issues row: {e}");
    assert!(!shows(&h, &e), "the window prints no reason");

    // A frame that is not one is refused before any command.
    let mut bad = holder_frames(&h);
    bad[0].z = [0.0; 3];
    set_frames(&mut h, bad);
    picked(&mut h, &file);
    let e = refusal(&h);
    assert!(e.contains("frame 'MCS'"), "{e}");

    // A file that is no mesh, by its extension.
    let frames = holder_frames(&h);
    set_frames(&mut h, frames);
    picked(&mut h, &mesh_file("refuse", "txt", "solid"));
    let e = refusal(&h);
    assert!(e.contains("is not a STEP, STL or OBJ file"), "{e}");

    assert_eq!(done(&h), steps, "nothing landed");
    assert_eq!(row(&h).mesh, None);
}

#[test]
fn every_mesh_input_has_its_own_name_and_the_draft_edits_land_nothing() {
    let mut h = editor("mesh-names");
    let steps = done(&h);
    let win = library_window(&h);
    assert_eq!(win.query_all_by_role_and_label(Role::TextInput, &mesh::name_label(1)).count(), 1, "the frame name field");
    for label in [mesh::field_name(1, "origin", "X"), mesh::field_name(1, "Z axis", "Z"), mesh::field_name(1, "X axis", "Y")] {
        assert_eq!(win.query_all_by_role_and_label(Role::SpinButton, &label).count(), 1, "one number named {label}");
    }
    for label in [mesh::PICK, mesh::ADD_FRAME, &mesh::remove_label(1)] {
        assert!(win.query_by_role_and_label(Role::Button, label).is_some(), "button {label}");
    }
    assert!(win.query_by_role_and_label(Role::RadioButton, mesh::LATHE).is_some(), "the lathe judge");

    click_window_button(&mut h, mesh::ADD_FRAME);
    let draft = h.state().state.mesh_draft(&row(&h));
    assert_eq!(draft.frames.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["MCS", "CSW1"]);
    assert!(shows(&h, &mesh::name_label(2)), "the new frame's name field");
    click_window_button(&mut h, &mesh::remove_label(1));
    let draft = h.state().state.mesh_draft(&row(&h));
    assert_eq!(draft.frames.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["CSW1"]);

    library_window(&h).get_by_role_and_label(Role::RadioButton, mesh::LATHE).click();
    h.run_steps(3);
    assert_eq!(h.state().state.mesh_draft(&row(&h)).judge, MeshJudge::Lathe);
    assert_eq!(done(&h), steps, "a draft edit is no command");
}
