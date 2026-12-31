//! Where each body of a STEP file stands in the file's assembly (#4127):
//! the kernel's assembly paths (`camcraft_kernel::step_assembly`) as plain
//! data, so a caller can part the solids of a model by subassembly name. A
//! path names where a body belongs; it moves nothing.
//! Provenance: our own glue over camcraft-kernel's public API (the product
//! structure of ISO 10303-41/-44, read through solidcore's public reader);
//! no HSMWorks material consulted.

use super::StepError;

/// One level of an [`AssemblyPath`]: a product, and the occurrence that
/// places it in the level above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyLevel {
    /// The product's name, as the file writes it (may be empty).
    pub product: String,
    /// The occurrence's name, as the file writes it. Empty for an
    /// occurrence that the file does not name, and for the root level.
    pub instance: String,
    /// The file's entity id of the occurrence (`#id`); `None` for the root
    /// level. Two instances with the same name, or with none, differ by it.
    pub occurrence: Option<u64>,
}

/// Where one instance of a body stands: the root product first, the
/// product whose shape lists the body last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyPath {
    /// The levels, root first. Never empty.
    pub levels: Vec<AssemblyLevel>,
}

impl AssemblyPath {
    /// Whether a level of the path has `name` as its product name or as the
    /// name of its occurrence.
    pub fn names(&self, name: &str) -> bool {
        self.levels.iter().any(|l| l.product == name || (l.occurrence.is_some() && l.instance == name))
    }
}

/// One body of a STEP file (a solid or a surface model) and its assembly
/// paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyAssembly {
    /// The file's entity id of the body (`#id`).
    pub item: u64,
    /// The body's name (may be empty).
    pub name: String,
    /// One path for each instance of the body, in the order of the file's
    /// tree. `Err` is the kernel's named reason why the body has no path
    /// (it starts with `no assembly path: `): a form of assembly that is
    /// not read gives this, never a path.
    pub paths: Result<Vec<AssemblyPath>, String>,
}

impl BodyAssembly {
    /// Whether an instance of the body stands under the product or the
    /// occurrence named `name`. A body with no path stands under nothing.
    pub fn under(&self, name: &str) -> bool {
        self.paths.as_ref().is_ok_and(|paths| paths.iter().any(|p| p.names(name)))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn body(a: &camcraft_kernel::step_assembly::StepAssembly, item: u64, name: &str) -> BodyAssembly {
    let paths = a.paths(item).map_err(|e| e.to_string()).map(|paths| {
        paths
            .into_iter()
            .map(|p| AssemblyPath {
                levels: p
                    .levels
                    .into_iter()
                    .map(|l| AssemblyLevel { product: l.product, instance: l.instance, occurrence: l.occurrence })
                    .collect(),
            })
            .collect()
    });
    BodyAssembly { item, name: name.to_string(), paths }
}

/// The paths of the solids of an imported model, in the model's order.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn of_solids(import: &camcraft_kernel::solidcore_step::StepModel) -> Vec<BodyAssembly> {
    import.solids.iter().map(|s| body(&import.assembly, s.item, &s.name)).collect()
}

/// The assembly paths of every body of a STEP file, in entity id order,
/// without its geometry: nothing is built or meshed, so a file that
/// [`super::parse`] refuses for a body (one that the assembly moves or
/// places more than one time) still says where each body belongs. Only a
/// file that cannot be parsed is refused.
#[cfg(not(target_arch = "wasm32"))]
pub fn paths(data: &[u8]) -> Result<Vec<BodyAssembly>, StepError> {
    let stop = camcraft_kernel::CancelToken::new();
    let _watch = crate::kernel_import::Watchdog::start(stop.clone(), "STEP assembly read");
    let assembly = camcraft_kernel::step_assembly::read_step_assembly(data, &stop)
        .map_err(|e| StepError::Refused(super::locate::locate(data, e.to_string())))?;
    Ok(assembly.bodies().map(|(item, name)| body(&assembly, item, name)).collect())
}

/// [`paths`] in the browser build: refused by name, as [`super::parse`] is.
#[cfg(target_arch = "wasm32")]
pub fn paths(_data: &[u8]) -> Result<Vec<BodyAssembly>, StepError> {
    Err(StepError::Refused("STEP models open in the desktop app only, not in the browser build".into()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
