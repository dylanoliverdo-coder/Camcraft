//! Provenance: hand the checked STEP solid from the model importer to the
//! floor reader. One native thread, one model. No path or name identity.
use crate::solidcore_impl::SolidcoreKernel;
use crate::solidcore_step::StepModel;
use solidcore::topology::Brep;
use std::cell::{Cell, RefCell};

struct Pending {
    bytes: Vec<u8>,
    kernel: SolidcoreKernel,
    body: Brep,
    area_volume: (f64, f64),
}
thread_local! {
 static REQUEST:Cell<bool>=const{Cell::new(false)};
 static LAST:RefCell<Option<Pending>>=const{RefCell::new(None)};
}
/// Drop the previous model on document replacement on this MCP thread.
pub fn clear_probe() {
    LAST.take();
}

pub(super) fn eligible(model: &StepModel) -> Result<(), String> {
    if !model.sheets.is_empty() {
        return Err(format!("STEP includes {} sheet(s)", model.sheets.len()));
    }
    if model.solids.len() != 1 {
        return Err(format!("need one solid, found {}", model.solids.len()));
    }
    if model.assumed_mm.is_some() {
        return Err("assumed length unit".into());
    }
    if model.length_units_mm.is_empty() {
        return Err("STEP has no declared length unit".into());
    }
    Ok(())
}
struct Scope(bool);
impl Drop for Scope {
    fn drop(&mut self) {
        REQUEST.set(self.0);
    }
}

/// Only the MCP model-import door requests retention. A nested, failed
/// or worker-thread read simply misses and goes through normal import.
pub fn with_probe<T>(read: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    LAST.take();
    let _scope = Scope(REQUEST.replace(true));
    let result = read();
    if result.is_err() {
        LAST.take();
    }
    result
}

/// Called only after meshing succeeded. Sheets and inferred units cannot
/// establish the same numeric solid as the strict floor reader.
pub struct Loaded<'a> {
    bytes: &'a [u8],
    kernel: SolidcoreKernel,
    model: StepModel,
}
impl<'a> Loaded<'a> {
    pub fn read(
        bytes: &'a [u8],
        stop: &crate::CancelToken,
        assume_mm: Option<f64>,
    ) -> Result<Self, crate::KernelError> {
        let mut kernel = SolidcoreKernel::default();
        let model =
            crate::solidcore_step::import_step_model_assuming(&mut kernel, bytes, stop, assume_mm)?;
        Ok(Self {
            bytes,
            kernel,
            model,
        })
    }
    pub fn model(&self) -> &StepModel {
        &self.model
    }
    pub fn retain(self) {
        let Self {
            bytes,
            kernel,
            mut model,
        } = self;
        if REQUEST.get()
            && eligible(&model).is_ok()
            && let Some(solid) = model.solids.pop()
        {
            LAST.set(Some(Pending {
                bytes: bytes.to_vec(),
                kernel,
                body: solid.brep,
                area_volume: (solid.area, solid.measure.volume),
            }));
        }
    }
}
pub(super) fn take(bytes: &[u8]) -> Option<(SolidcoreKernel, Brep, (f64, f64))> {
    LAST.take()
        .filter(|v| v.bytes == bytes)
        .map(|v| (v.kernel, v.body, v.area_volume))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kernel;
    fn seed() {
        let mut kernel = SolidcoreKernel::default();
        let body = kernel.make_box([0.; 3], [1.; 3]).unwrap();
        LAST.set(Some(Pending {
            kernel,
            body,
            bytes: b"fixture".to_vec(),
            area_volume: (6., 1.),
        }));
    }
    #[test]
    fn one_use_exact_bytes_only() {
        seed();
        assert!(take(b"fixture ").is_none());
        seed();
        assert!(take(b"fixture").is_some());
        assert!(take(b"fixture").is_none());
    }
    #[test]
    fn new_document_drops_pending() {
        seed();
        clear_probe();
        assert!(take(b"fixture").is_none());
    }

    #[test]
    fn failed_import_drops_pending() {
        let x: Result<(), String> = with_probe(|| {
            seed();
            Err("test".into())
        });
        assert!(x.is_err());
        assert!(take(b"fixture").is_none());
        assert!(!REQUEST.get());
    }
}
