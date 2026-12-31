//! The assembly paths of a STEP file without its geometry (#4127): the
//! Part 21 parse and the product structure only, so a file whose bodies the
//! importer refuses still says where each body belongs.
//! Provenance: our own seam over solidcore-step's public Part 21 parser and
//! `solidcore_record::step::product::read` (ISO 10303-21, -41, -44); no
//! HSMWorks material consulted.

use std::panic::{AssertUnwindSafe, catch_unwind};

use solidcore::kernel::CancelToken;
use solidcore_step::p21::{self, Progress};

use super::StepAssembly;
use crate::KernelError;
use crate::solidcore_step::{MAX_STEP_BYTES, NAME};

const OP: &str = "read_step_assembly";

struct Watch<'a>(&'a CancelToken);

impl Progress for Watch<'_> {
    fn cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
    fn progress(&self, _stage: &'static str, _done: usize, _total: usize) {}
}

fn refused(detail: String) -> KernelError {
    KernelError::InvalidInput { op: OP, detail }
}

/// Reads the assembly paths of a STEP file. No solid is read, built or
/// checked: a file that [`crate::solidcore_step::import_step`] refuses for
/// a body still gives its paths. The size bound is that of
/// [`crate::solidcore_step::read_step`]; `stop` is the time bound, checked
/// before the parse and polled by the parser (the structure read after it
/// is linear in the file and bounded by the reader). A product structure that
/// cannot be read is no error here: each body then has
/// [`super::NoAssemblyPath::Unread`].
pub fn read_step_assembly(bytes: &[u8], stop: &CancelToken) -> Result<StepAssembly, KernelError> {
    if bytes.is_empty() {
        return Err(refused("empty file".into()));
    }
    if bytes.len() > MAX_STEP_BYTES {
        return Err(refused(format!("{} bytes is past the {MAX_STEP_BYTES}-byte limit", bytes.len())));
    }
    let text = std::str::from_utf8(bytes).map_err(|e| refused(format!("not valid UTF-8 text ({e})")))?;
    let timed_out = |stage| KernelError::TimedOut { op: OP, stage };
    if stop.is_cancelled() {
        return Err(timed_out("before parsing"));
    }
    let guarded = catch_unwind(AssertUnwindSafe(|| {
        let mut ex = p21::parse_with(text, Some(&Watch(stop))).map_err(|e| match e {
            p21::Error::Cancelled => timed_out("parsing"),
            other => refused(other.to_string()),
        })?;
        // The same unit records that `read_step` reads the structure with.
        crate::step_units_guard::expand_short_names(&mut ex);
        Ok(StepAssembly::from_structure(&ex, &solidcore_record::step::product::read(&ex)))
    }));
    guarded.unwrap_or_else(|_| {
        Err(KernelError::Failed { kernel: NAME, op: OP, detail: "the reader panicked on this file".into() })
    })
}
