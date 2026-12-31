//! #3643: the component editor's mesh body - the draft of the judge and
//! of the stored frames that an STL or OBJ file needs (a STEP file states
//! its own ISO 13399 frames), the "Body from file…" picker, and its
//! handler. The body lands only as one undoable `SetComponentMesh`, which
//! derives each tool built from the component again in the same undo
//! step; each refusal (of the file, of a frame, of the command) lands on
//! the Tool pane by name. #4390: the holder form's "Import model (STEP)…"
//! is the same command with a STEP file and the spindle judge.
//! Provenance: our own view state over our own component command; no
//! HSMWorks material involved.

use std::path::{Path, PathBuf};

use camcraft_app::commands::{ComponentMeshFile, MeshJudge, SetComponentMesh};
use camcraft_app::frame::Frame;
use camcraft_app::schema::DocumentComponent;

use super::{CommandKind, ErrorScope, State};

/// The files a component body is read from, lower case.
const MESH_BODY_EXTENSIONS: &[&str] = &["step", "stp", "stl", "obj"];

/// One stored frame as typed: its name and its origin, Z and X axes in
/// the file's coordinates (mm).
#[derive(Clone, Debug, PartialEq)]
pub struct MeshFrameDraft {
    pub name: String,
    pub origin: [f64; 3],
    pub z: [f64; 3],
    pub x: [f64; 3],
}

impl MeshFrameDraft {
    /// A frame named `name` on the file's own axes.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self::of(name, &Frame::IDENTITY)
    }

    #[must_use]
    pub fn of(name: &str, f: &Frame) -> Self {
        Self { name: name.to_owned(), origin: f.origin(), z: f.z(), x: f.x() }
    }
}

/// The mesh body draft of the component open in the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshDraft {
    pub id: String,
    pub judge: MeshJudge,
    pub frames: Vec<MeshFrameDraft>,
}

impl MeshDraft {
    /// The draft of `row`: its stored frames (or the one mounting frame
    /// MCS), and the lathe judge when the row holds a lathe body.
    #[must_use]
    pub fn of(row: &DocumentComponent) -> Self {
        let judge = if row.lathe_body.is_some() { MeshJudge::Lathe } else { MeshJudge::Spindle };
        let stored = row.mesh.as_ref().map(|m| m.frames.as_slice()).unwrap_or_default();
        let frames = if stored.is_empty() {
            vec![MeshFrameDraft::named("MCS")]
        } else {
            stored.iter().map(|(n, f)| MeshFrameDraft::of(n, f)).collect()
        };
        Self { id: row.component.id().to_owned(), judge, frames }
    }

    /// The checked frames, or the first frame that is not one, by name.
    /// A blank name passes: the command refuses it by name.
    pub fn frames(&self) -> Result<Vec<(String, Frame)>, String> {
        self.frames
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let frame = Frame::new(f.origin, f.z, f.x).map_err(|e| {
                    let shown = if f.name.trim().is_empty() { format!("frame {}", i + 1) } else { format!("frame '{}'", f.name.trim()) };
                    format!("{shown}: {e}")
                })?;
                Ok((f.name.clone(), frame))
            })
            .collect()
    }
}

/// What "Body from file…" asks of the document: one `SetComponentMesh`.
#[derive(Debug)]
pub struct MeshJob {
    pub id: String,
    pub path: PathBuf,
    pub frames: Vec<(String, Frame)>,
    pub judge: MeshJudge,
}

/// A STEP file (by its extension): it places itself by its own frames.
fn is_step(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("step") || e.eq_ignore_ascii_case("stp"))
}

impl State {
    /// The mesh draft of `row`: the window's own while it is for `row`,
    /// else a new one read from the row.
    pub(crate) fn mesh_draft(&self, row: &DocumentComponent) -> MeshDraft {
        let held = self.tool_library.as_ref().and_then(|v| v.component_mesh.clone());
        held.filter(|d| d.id == row.component.id()).unwrap_or_else(|| MeshDraft::of(row))
    }

    pub(crate) fn set_mesh_draft(&mut self, d: MeshDraft) {
        if let Some(v) = self.tool_library.as_mut() {
            v.component_mesh = Some(d);
        }
    }

    /// "Body from file…": pick a STEP, STL or OBJ file for the component
    /// open in the editor.
    pub(crate) fn component_mesh_dialog(&mut self) {
        if self.refuse_in_browser(crate::browser_files::NEEDS_PICKER) {
            return;
        }
        let pick = crate::file_dialog::FileDialog::new().add_filter("STEP, STL or OBJ", MESH_BODY_EXTENSIONS);
        if let Some(path) = pick.pick_file() {
            self.set_component_mesh_from(&path);
        }
    }

    /// #4390: "Import model (STEP)…" of the holder form - pick a STEP file
    /// for holder `row`.
    pub(crate) fn holder_step_dialog(&mut self, row: &DocumentComponent) {
        if self.refuse_in_browser(crate::browser_files::NEEDS_PICKER) {
            return;
        }
        if let Some(path) = crate::file_dialog::FileDialog::new().add_filter("STEP", &["step", "stp"]).pick_file() {
            self.holder_step_from(row, &path);
        }
    }

    /// Queue the STEP model `path` as holder `row`'s body: its revolved
    /// outline, placed by the file's own ISO 13399 frames (one undoable
    /// `SetComponentMesh`). A file that is no STEP file is refused by name.
    pub(crate) fn holder_step_from(&mut self, row: &DocumentComponent, path: &Path) {
        if !is_step(path) {
            self.refuse(ErrorScope::Tool, format!("holder not changed: '{}' is not a STEP file", path.display()));
            return;
        }
        self.set_mesh_draft(MeshDraft { judge: MeshJudge::Spindle, ..MeshDraft::of(row) });
        self.set_component_mesh_from(path);
    }

    /// Queue the body of `path` with the draft's judge and frames (a STEP
    /// takes none of the typed frames). A frame that is not one is
    /// refused by name and nothing is queued.
    pub(crate) fn set_component_mesh_from(&mut self, path: &Path) {
        let Some(d) = self.tool_library.as_ref().and_then(|v| v.component_mesh.clone()) else {
            return;
        };
        let frames = if is_step(path) { Ok(Vec::new()) } else { d.frames() };
        match frames {
            Ok(frames) => self.pending.push_back(CommandKind::SetComponentMesh(Box::new(MeshJob {
                id: d.id,
                path: path.to_path_buf(),
                frames,
                judge: d.judge,
            }))),
            Err(e) => self.refuse(ErrorScope::Tool, format!("mesh body not set: {e}")),
        }
    }

    /// The handler: one `SetComponentMesh`, or the refusal by name.
    pub(crate) fn run_set_component_mesh(&mut self, job: MeshJob) {
        let MeshJob { id, path, frames, judge } = job;
        let id = id.as_str();
        let out = ComponentMeshFile::read(&path).and_then(|file| {
            let cmd = SetComponentMesh::new(&self.world, id, &file, frames, judge).map_err(|e| e.to_string())?;
            Ok((file.source, cmd))
        });
        match out {
            Ok((source, cmd)) => {
                let tools = cmd.updated_tools();
                self.history.execute(&self.world, cmd);
                self.doc_version += 1;
                *self.status = if tools.is_empty() {
                    format!("tool component {id}: body from {source}")
                } else {
                    format!("tool component {id}: body from {source}; updated {}", tools.join(", "))
                };
            }
            Err(e) => self.refuse(ErrorScope::Tool, format!("mesh body not set: {e}")),
        }
    }
}
