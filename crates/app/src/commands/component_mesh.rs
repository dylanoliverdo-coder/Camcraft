//! #3643: a document tool component's body from a mesh file (STEP, STL
//! or OBJ). `camcraft_tools::mesh_body` reads the file and places it by
//! its mounting frame (the file's own ISO 13399 frames, or the frames the
//! user stores for an STL or OBJ). The body lands as a spindle body (a
//! revolved outline in the row's geometry, never smaller than the
//! facets) or as a lathe body (the facets), through
//! `EditDocumentComponent`: every tool built from the component is
//! derived again in the same undo step, and an edit that one of them
//! cannot take is refused whole. A holder's spindle body is never
//! smaller than the steel it clamps (#4390, `holder_steel`). Our own
//! command over our own mesh reader; no vendor file was read or consulted.
//!
//! The law: the file is read and judged when the command is made. Each
//! refusal names the component and the reason (an empty, corrupt,
//! degenerate or over-budget file, a missing or doubled mounting frame);
//! nothing enters the history then.

use std::io::Read;
use std::path::Path;

use flecs_ecs::prelude::World;

use camcraft_tools::component::ADAPTIVE_PORT;
use camcraft_tools::component_geometry::ComponentGeometry;
use camcraft_tools::frame::Frame;
use camcraft_tools::lathe_assembly::LatheBody;
use camcraft_tools::mesh_body::{MeshBody, MeshFormat};
use camcraft_tools::mesh_file::MAX_BODY_FILE_BYTES;

use crate::commands::{Command, CommandError, EditDocumentComponent};
use crate::schema::{ComponentMesh, DocumentComponent};
use crate::tool_assembly as ta;

/// Which judge the body is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshJudge {
    /// A revolved body in the component's geometry (a milling holder).
    Spindle,
    /// Facets in the component's lathe body (a turning holder).
    Lathe,
}

/// The bytes of a mesh file, with its name (for display) and format.
#[derive(Clone, Debug)]
pub struct ComponentMeshFile {
    pub source: String,
    pub format: MeshFormat,
    pub bytes: Vec<u8>,
}

impl ComponentMeshFile {
    /// The file at `path`. Refused by name: an extension that is not
    /// STEP, STL or OBJ, a file that cannot be read, and a file over the
    /// byte budget of one component body (checked before it is read).
    pub fn read(path: &Path) -> Result<Self, String> {
        let shown = path.display();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        let format = MeshFormat::from_extension(ext)
            .ok_or_else(|| format!("'{shown}' is not a STEP, STL or OBJ file (by its extension)"))?;
        let file = std::fs::File::open(path).map_err(|e| format!("cannot read '{shown}': {e}"))?;
        let cap = u64::try_from(MAX_BODY_FILE_BYTES).unwrap_or(u64::MAX);
        let too_big = || format!("'{shown}' has more than the {MAX_BODY_FILE_BYTES} bytes of a component body");
        if file.metadata().map_err(|e| format!("cannot read '{shown}': {e}"))?.len() > cap {
            return Err(too_big());
        }
        let mut bytes = Vec::new();
        file.take(cap.saturating_add(1)).read_to_end(&mut bytes).map_err(|e| format!("cannot read '{shown}': {e}"))?;
        if bytes.len() > MAX_BODY_FILE_BYTES {
            return Err(too_big());
        }
        let source = path.file_name().map_or_else(|| shown.to_string(), |n| n.to_string_lossy().into_owned());
        Ok(Self { source, format, bytes })
    }
}

/// The mesh record of `held` when its body stays `geometry` and
/// `lathe_body`; none when an edit replaced the body it names.
pub(crate) fn kept(held: &DocumentComponent, geometry: &ComponentGeometry, lathe_body: Option<&LatheBody>) -> Option<ComponentMesh> {
    let same = held.geometry == *geometry && held.lathe_body.as_ref() == lathe_body;
    if same { held.mesh.clone() } else { None }
}

/// Set a document component's body from a mesh file, in one undo step.
pub struct SetComponentMesh(EditDocumentComponent);

impl SetComponentMesh {
    /// Read `file` with the stored `frames` (in place of the file's own,
    /// when given) and land it on component `id` as `judge` says. The
    /// row's bore stops stay on the ports of the same name. Refused by
    /// name: an id the document does not hold, a frame with no name or a
    /// name given twice, each mesh body refusal, a bore stop whose port
    /// the mesh does not have, and each [`EditDocumentComponent`] refusal.
    pub fn new(
        world: &World,
        id: &str,
        file: &ComponentMeshFile,
        frames: Vec<(String, Frame)>,
        judge: MeshJudge,
    ) -> Result<Self, CommandError> {
        let id = id.trim();
        let Some(held) = ta::component(world, id) else {
            return Err(CommandError::Invalid(format!("the document holds no tool component '{id}'")));
        };
        let refused = |why: String| CommandError::Invalid(format!("the mesh body of tool component '{id}' is refused: {why}"));
        let mut stored: Vec<(String, Frame)> = Vec::with_capacity(frames.len());
        for (name, f) in frames {
            let name = name.trim().to_ascii_uppercase();
            if name.is_empty() {
                return Err(refused("a stored frame has no name".to_owned()));
            }
            if stored.iter().any(|(n, _)| *n == name) {
                return Err(refused(format!("the frame '{name}' is given twice")));
            }
            stored.push((name, f));
        }
        let mut body = MeshBody::read(file.format, &file.bytes).map_err(|e| refused(e.to_string()))?;
        if !stored.is_empty() {
            body = body.with_frames(stored.clone()).map_err(|e| refused(e.to_string()))?;
        }
        let (mut geometry, lathe_body) = match judge {
            MeshJudge::Spindle => {
                let g = body.spindle_geometry().map_err(|e| refused(e.to_string()))?;
                // #4390: a holder's body is never smaller than the steel it
                // clamps, from its nose face to its gauge line.
                g.holder_steel(held.component.kind(), ADAPTIVE_PORT).map_err(|e| refused(e.to_string()))?;
                (g, None)
            }
            MeshJudge::Lathe => {
                let (g, b) = body.lathe_geometry().map_err(|e| refused(e.to_string()))?;
                (g, Some(b))
            }
        };
        for (port, _) in held.geometry.ports() {
            let Some(depth) = held.geometry.stop(port) else { continue };
            if !geometry.ports().iter().any(|(p, _)| p == port) {
                return Err(refused(format!("the mesh has no port '{port}' for the row's bore stop")));
            }
            geometry = geometry.with_stop(port, depth).map_err(|e| refused(e.to_string()))?;
        }
        let row = DocumentComponent {
            geometry,
            lathe_body,
            mesh: Some(ComponentMesh { source: file.source.clone(), frames: stored }),
            ..held
        };
        EditDocumentComponent::with_row(world, row).map(Self)
    }

    /// The tools whose records this command changes (sorted).
    #[must_use]
    pub fn updated_tools(&self) -> Vec<String> {
        self.0.updated_tools()
    }
}

impl Command for SetComponentMesh {
    fn apply(&self, world: &World) {
        self.0.apply(world);
    }

    fn invert(&self, world: &World) {
        self.0.invert(world);
    }
}
