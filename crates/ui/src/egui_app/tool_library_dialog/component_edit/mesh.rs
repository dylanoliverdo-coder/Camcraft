//! #3643: the component editor's mesh body group - the stored mesh record
//! of the row (file name and frames, read-only), the judge (spindle or
//! lathe), the frames an STL or OBJ file is placed by, and "Body from
//! file…". The picked file lands only as one undoable `SetComponentMesh`
//! (`State::set_component_mesh_from`); a refusal shows on the editor's
//! error line by name. No command clears a mesh body yet, so the group
//! has no remove action (an edit of the body drops the record).
//! Provenance: our own editor over our own component command; no HSMWorks
//! material involved.

use egui::{RichText, Ui};

use camcraft_app::commands::MeshJudge;
use camcraft_app::frame::Frame;
use camcraft_app::schema::DocumentComponent;

use super::super::super::layout::{Look, Seg, drag_row, kit_segments, prop_row, readout, small_button, text_row};
use crate::egui_app::fields::numeric::{Field, UNBOUNDED};
use crate::state::{MeshFrameDraft, State};

pub(crate) const PICK: &str = "Body from file…";
pub(crate) const JUDGE: &str = "Body judge";
pub(crate) const SOURCE: &str = "Mesh file";
pub(crate) const ADD_FRAME: &str = "Add frame";
pub(crate) const SPINDLE: &str = "Spindle";
pub(crate) const LATHE: &str = "Lathe";

/// The accessible name of one number of frame `n` (1-based).
pub(crate) fn field_name(n: usize, what: &str, axis: &str) -> String {
    format!("Frame {n} {what} {axis}")
}

pub(crate) fn name_label(n: usize) -> String {
    format!("Frame {n} name")
}

pub(crate) fn remove_label(n: usize) -> String {
    format!("Remove frame {n}")
}

fn v3(v: [f64; 3]) -> String {
    format!("({:.3}, {:.3}, {:.3})", v[0], v[1], v[2])
}

fn stored_line(name: &str, f: &Frame) -> String {
    format!("{name}: origin {} · Z {} · X {}", v3(f.origin()), v3(f.z()), v3(f.x()))
}

/// Three numbers of one vector in a row named `label`; each number has
/// its own accessible name (`field_name`).
fn vector_row(ui: &mut Ui, n: usize, what: &str, unit: &str, v: &mut [f64; 3]) {
    prop_row(ui, &format!("Frame {n} {what}{unit}"), |ui| {
        // Left to right (#5962): X, Y, Z, each axis letter before its number.
        for (k, axis) in [(0, "X"), (1, "Y"), (2, "Z")] {
            let field = Field { max_decimals: Some(4), ..Field::new(0.1) };
            ui.label(axis);
            let r = drag_row(ui, &mut v[k], UNBOUNDED, field);
            let name = field_name(n, what, axis);
            r.ctx.accesskit_node_builder(r.id, |node| node.set_label(name));
        }
    });
}

pub(crate) fn draw(ui: &mut Ui, state: &mut State, row: &DocumentComponent) {
    let mut d = state.mesh_draft(row);
    ui.add_space(4.0);
    ui.label(RichText::new("MESH BODY").small().weak());
    match &row.mesh {
        Some(m) => {
            prop_row(ui, SOURCE, |ui| readout(ui, m.source.as_str()));
            if m.frames.is_empty() {
                ui.weak("Placed by the frames of the STEP file.");
            }
            for (name, f) in &m.frames {
                ui.weak(stored_line(name, f));
            }
        }
        None => {
            prop_row(ui, SOURCE, |ui| readout(ui, "none"));
        }
    }
    prop_row(ui, JUDGE, |ui| {
        let opts = [Seg::new(MeshJudge::Spindle, SPINDLE), Seg::new(MeshJudge::Lathe, LATHE)];
        kit_segments(ui, JUDGE, &mut d.judge, &opts, Look::Fill)
    });
    ui.weak("Frames of an STL or OBJ file (mm, in the file's coordinates): the mounting frame MCS, each port CSW…, and CIP if any. A STEP file uses its own frames.");
    let mut remove = None;
    for (i, f) in d.frames.iter_mut().enumerate() {
        let n = i + 1;
        text_row(ui, &name_label(n), &mut f.name, &format!("component_mesh_frame_{n}"), 120.0);
        vector_row(ui, n, "origin", " (mm)", &mut f.origin);
        vector_row(ui, n, "Z axis", "", &mut f.z);
        vector_row(ui, n, "X axis", "", &mut f.x);
        if small_button(ui, remove_label(n)).clicked() {
            remove = Some(i);
        }
    }
    if let Some(i) = remove {
        d.frames.remove(i);
    }
    let mut pick = false;
    ui.horizontal_wrapped(|ui| {
        if small_button(ui, ADD_FRAME).clicked() {
            let next = if d.frames.is_empty() { "MCS".to_owned() } else { format!("CSW{}", d.frames.len()) };
            d.frames.push(MeshFrameDraft::named(&next));
        }
        pick = crate::browser_files::button(
            ui,
            state.in_browser(crate::browser_files::NEEDS_PICKER),
            PICK,
            "read a STEP, STL or OBJ file as this component's body; each tool built from it follows (one undo step)",
        );
    });
    state.set_mesh_draft(d);
    if pick {
        state.component_mesh_dialog();
    }
}
