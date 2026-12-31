//! Mesh file importers (STL, OBJ, STEP, Solidcraft `.sc`/`.solidcraft`). Public API: `load_model` / `parse_*`.
//!
//! The facet/vertex caps below are enforced before anything large is
//! allocated. STL (M5.3 E) streams from the file - the size law runs off
//! `metadata` before the facet buffer exists; OBJ and STEP stay buffered,
//! their parsers wanting the whole text in hand. STEP is read by the
//! solidcore kernel (#917, `camcraft_geometry::step`).

#[cfg(not(target_arch = "wasm32"))]
pub mod cadmpeg;
mod mesh_outward;
pub mod native;
pub mod obj;
pub mod step;
pub mod step_budget;
pub mod step_csys;
pub mod step_depth;
mod step_outward;
#[cfg(not(target_arch = "wasm32"))]
mod sourced;
pub mod stl;

#[cfg(not(target_arch = "wasm32"))]
pub use sourced::load_model_open_sourced;

use std::path::{Path, PathBuf};

use crate::geometry::Mesh;
use crate::units::Unit;

/// The facet cap and the OBJ vertex cap (#3639: they are with the mesh
/// readers, in `camcraft-geometry`). A 30M-facet binary STL is ~1.5 GiB of
/// disk, under the file cap below.
pub use camcraft_geometry::mesh_read::{MAX_FACETS, MAX_VERTICES};
/// Cap on the size of any file we are willing to read into memory
/// (buffered formats) or declare from disk (the STL streaming law's
/// pre-allocation check).
pub const MAX_FILE_BYTES: u64 = 4 << 30;

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("file is empty")]
    Empty,
    #[error("model exceeds the import limit")]
    TooLarge,
    #[error("corrupt STL: {0}")]
    Stl(String),
    #[error("corrupt OBJ: {0}")]
    Obj(String),
    #[error("corrupt STEP: {0}")]
    Step(String),
    /// #5792: the STEP file was read, and the mesher refused a body of it
    /// (a bound of the mesher, a tolerance it cannot hold, a mesh that does
    /// not close). The reason names the body and what to change. Not a
    /// fault that the reader found in the file.
    #[error("STEP model not meshed: {0}")]
    StepNotMeshed(String),
    /// #1874: the STEP file states no length unit and the caller stated
    /// none. The model is never read in a guessed unit: the caller states
    /// millimetres or inches and imports it again.
    #[error("the STEP file states no length unit - state the unit (mm or in) to import it; the model is never read in a guessed unit")]
    StepUnitsMissing,
    /// A Solidcraft design that the kernel reader or the machining mesh
    /// refused (#1456), with its own reason.
    #[error("Solidcraft design refused: {0}")]
    Solidcraft(String),
    #[error("imported mesh contains non-finite coordinates")]
    NonFinite,
    #[error("mesh may have nested or overlapping shells; inward winding may describe a cavity, so automatic orientation is ambiguous; re-export as separate non-overlapping solids")]
    AmbiguousShells,
    #[error("unsupported file type: {0}")]
    Unsupported(String),
}

/// #3639: a refusal of the STL or OBJ reader in `camcraft-geometry`, as the
/// same variant of the facade's error. The texts are the same.
impl From<camcraft_geometry::mesh_read::MeshReadError> for ImportError {
    fn from(error: camcraft_geometry::mesh_read::MeshReadError) -> Self {
        use camcraft_geometry::mesh_read::MeshReadError as Read;
        match error {
            Read::Io(error) => ImportError::Io(error),
            Read::Empty => ImportError::Empty,
            Read::TooLarge => ImportError::TooLarge,
            Read::Stl(reason) => ImportError::Stl(reason),
            Read::Obj(reason) => ImportError::Obj(reason),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Stl,
    Obj,
    Step,
    /// A Solidcraft design (#1456): its cached final body, meshed.
    Solidcraft,
}

/// Load a model from disk, dispatching on extension. STL (M5.3 E)
/// streams: `metadata` feeds the size law, so a 10M-facet file costs its
/// facet buffer plus one window, never the whole disk image twice over.
pub fn load_model(path: &Path) -> Result<Mesh, ImportError> {
    load_model_graded(path).map(|m| m.mesh)
}

pub fn parse_model(data: &[u8], format: Format) -> Result<Mesh, ImportError> {
    parse_model_graded(data, format).map(|m| m.mesh)
}

/// An imported mesh and how faithfully it stands for the surfaces it was
/// made from (#864).
#[derive(Debug)]
pub struct Graded {
    pub mesh: Mesh,
    /// `Some(mm)` when the mesh approximates its curved surfaces more
    /// coarsely than the importer promises ([`step::CHORD_CAP`]): the
    /// chord error it was actually made at. `None` for a mesh that met
    /// the promise, and for STL and OBJ - those files ARE the mesh, with
    /// no surface behind them to measure against.
    pub coarse_mm: Option<f64>,
    /// Only file tolerance, without budget coarsening, required the chord.
    pub file_tolerance: bool,
    /// What the importer changed or noted on the way, one line each
    /// (#1617: an STL or OBJ wound inward turned outward; #917: what the
    /// STEP reader repaired). Empty when it changed nothing.
    pub notes: Vec<String>,
    /// A model that meshes open, its hole named (#1610): the mesh has walls
    /// missing there. Only the `*_open` loaders return one; every other
    /// loader refuses such a model by name. Since #917 a STEP solid whose
    /// faces the kernel's mesher leaves out sets it, each such face named
    /// with its reason; a project that recorded one keeps it (`mesh_open`).
    pub open: Option<String>,
    /// Raw STEP text preserved for library/project persistence (#744).
    pub step_source: Option<String>,
    /// SolidCraft's name of each face of a `.sc` design's body over the
    /// facets it became (#3915); `None` for every other format, and for a
    /// design whose cache holds no names that fit.
    pub source_faces: Option<std::sync::Arc<crate::geometry::source_faces::SourceFaces>>,
    /// The B-rep faces and edges behind a STEP model's facets, in the
    /// facets' own order (#6594); `None` for every other format, and for a
    /// STEP file whose table could not be built (its note says why).
    pub brep_faces: Option<std::sync::Arc<crate::geometry::brep_faces::BrepFaces>>,
    /// The modeled threads a STEP file holds, scanned once at the import
    /// (#6374); `None` for every other format. Records only: the facets are
    /// those of the mesh whether the scan ran or not.
    pub threads: Option<std::sync::Arc<camcraft_geometry::thread_scan::ThreadScan>>,
}

impl Graded {
    /// Refuse a mesh with a hole by name: for a caller that cannot land
    /// the model incomplete.
    fn whole(self) -> Result<Self, ImportError> {
        match &self.open {
            Some(hole) => Err(open_refusal(hole)),
            None => Ok(self),
        }
    }
}

/// The refusal for a mesh with a hole, where the caller cannot land the
/// model incomplete (a fixture, a tool body, a mesh-only import).
#[must_use]
pub(crate) fn open_refusal(hole: &str) -> ImportError {
    ImportError::Step(format!("{hole} - the model would import with walls missing; re-export the model, or import an STL"))
}

/// [`load_model`], with the fidelity the import achieved.
pub fn load_model_graded(path: &Path) -> Result<Graded, ImportError> {
    load_model_graded_within(path, MAX_FACETS)
}

/// [`load_model_graded`] with a STEP model tessellated inside `budget`
/// facets (#1054; STL and OBJ are the mesh itself and ignore it).
pub fn load_model_graded_within(path: &Path, budget: usize) -> Result<Graded, ImportError> {
    load_model_open_within(path, budget)?.whole()
}

/// [`load_model_graded_within`], with a STEP closed shell that meshes open
/// kept and its hole named in [`Graded::open`] (#1610): for the model
/// import, which lands it incomplete - every operation on it refused at
/// the post by name (`mesh_open`).
pub fn load_model_open_within(path: &Path, budget: usize) -> Result<Graded, ImportError> {
    load_model_open_in(path, budget, None)
}

/// [`load_model_open_within`], with the caller's length unit for a STEP
/// file that states none (#1874; STL, OBJ and Solidcraft ignore it).
pub fn load_model_open_in(path: &Path, budget: usize, units: Option<Unit>) -> Result<Graded, ImportError> {
    let format = format_from_path(path)?;
    let meta = std::fs::metadata(path)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(ImportError::TooLarge);
    }
    if format == Format::Stl {
        let mut mesh = gate(stl::parse_file(path)?)?;
        let notes = mesh_outward::turn_outward(&mut mesh)?.into_iter().collect();
        return Ok(Graded { mesh, coarse_mm: None, file_tolerance: false, notes, open: None, step_source: None, source_faces: None, brep_faces: None, threads: None });
    }
    let data = std::fs::read(path)?;
    parse_model_open_in(&data, format, budget, units)
}

/// [`parse_model`], with the fidelity the import achieved.
pub fn parse_model_graded(data: &[u8], format: Format) -> Result<Graded, ImportError> {
    parse_model_graded_within(data, format, MAX_FACETS)
}

/// [`parse_model_graded`] with a STEP model tessellated inside `budget`
/// facets - the bytes twin of [`load_model_graded_within`] (#31).
pub fn parse_model_graded_within(data: &[u8], format: Format, budget: usize) -> Result<Graded, ImportError> {
    parse_model_open_within(data, format, budget)?.whole()
}

/// [`parse_model_graded_within`] keeping a closed shell that meshes open,
/// the bytes twin of [`load_model_open_within`] (#1610).
pub fn parse_model_open_within(data: &[u8], format: Format, budget: usize) -> Result<Graded, ImportError> {
    parse_model_open_in(data, format, budget, None)
}

/// [`parse_model_open_within`], with the caller's length unit for a STEP
/// file that states none (#1874). A STEP file that states no unit, with no
/// unit from the caller, is [`ImportError::StepUnitsMissing`].
pub fn parse_model_open_in(data: &[u8], format: Format, budget: usize, units: Option<Unit>) -> Result<Graded, ImportError> {
    let mut source_faces = None;
    let mut brep_faces = None;
    let mut threads = None;
    let (mesh, coarse_mm, notes, open, file_tolerance) = match format {
        // #1456: the machining mesh is watertight and outward, at the chord cap.
        Format::Solidcraft => {
            let (mesh, notes, faces) = camcraft_geometry::solidcraft::parse(data, budget, step::CHORD_CAP)
                .map_err(|error| match error {
                    camcraft_geometry::solidcraft::SolidcraftError::TooLarge => ImportError::TooLarge,
                    camcraft_geometry::solidcraft::SolidcraftError::Refused(reason) => ImportError::Solidcraft(reason),
                })?;
            // #3915: the facets land as parsed, so the record stays theirs.
            source_faces = faces.map(std::sync::Arc::new);
            (mesh, None, notes, None, false)
        }
        Format::Stl | Format::Obj => {
            let mut mesh = gate(match format {
                Format::Stl => stl::parse(data)?,
                _ => obj::parse(data)?,
            })?;
            let notes = mesh_outward::turn_outward(&mut mesh)?.into_iter().collect();
            (mesh, None, notes, None, false)
        }
        // #917: solidcore's machining mesh is watertight and outward; a
        // solid with faces the mesher leaves out keeps its hole named.
        Format::Step => {
            let (mesh, chord, notes, open, cause, faces, scan) =
                step::parse_with_cause_in(data, budget, units)?;
            brep_faces = faces;
            threads = scan;
            (mesh, step::coarse(chord), notes, open, cause)
        }
    };
    let step_source = (format == Format::Step)
        .then(|| std::str::from_utf8(data).ok().map(str::to_owned))
        .flatten();
    Ok(Graded { mesh: gate(mesh)?, coarse_mm, file_tolerance, notes, open, step_source, source_faces, brep_faces, threads })
}

/// Belt-and-gate: each importer checks finiteness at the parse site, and
/// nothing enters the world without passing here either.
fn gate(mesh: Mesh) -> Result<Mesh, ImportError> {
    if !mesh.all_finite() {
        return Err(ImportError::NonFinite);
    }
    Ok(mesh)
}

pub fn format_from_path(path: &Path) -> Result<Format, ImportError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "stl" => Ok(Format::Stl),
        "obj" => Ok(Format::Obj),
        "step" | "stp" => Ok(Format::Step),
        "sc" | "solidcraft" => Ok(Format::Solidcraft),
        _ => Err(ImportError::Unsupported(
            path.file_name()
                .map(PathBuf::from)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "<unknown>".to_string()),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_extension_is_an_error_not_a_panic() {
        let err = load_model(Path::new("thing.iges")).err();
        assert!(matches!(err, Some(ImportError::Unsupported(_))));
    }
}
