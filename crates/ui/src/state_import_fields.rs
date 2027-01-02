//! The model-import state of [`super::State`] (#6166): the in-flight worker's
//! receiver, the file and clock of the live import, the queue behind it, the
//! stop and drain flags and the last failed import (#5955). It was a run of
//! loose fields of `State`; the behaviour is unchanged. Provenance: our own
//! code, moved from `state.rs`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc;

use camcraft_app::clock::Instant;
use camcraft_app::commands::{CommandError, ImportModel};

use crate::egui_app::import_failure::ImportFailure;

use super::import_ui::ImportWorker;

#[derive(Default)]
pub(super) struct ImportState {
    /// Receiver for the in-flight import worker (None when idle). The worker
    /// runs `ImportModel::new` off-thread and sends the finished command back.
    pub(super) rx: Option<mpsc::Receiver<Result<ImportModel, CommandError>>>,
    /// Path currently being imported on the worker; drives the status text.
    pub(super) file: Option<PathBuf>,
    /// Wall-clock start of the live import, for an elapsed-seconds readout.
    pub(super) started: Option<Instant>,
    /// #10067: the serial of the status that this import wrote last. The
    /// elapsed text is written only while no other line came after it.
    pub(super) told: Option<u64>,
    /// Imports queued while one is already running (drained FIFO on finish).
    pub(super) queue: VecDeque<PathBuf>,
    /// #5955: the running import's stop flag (Cancel sets it) and its
    /// worker's "ended" flag.
    pub(super) stop: Option<ImportWorker>,
    /// #5955: the "ended" flag of a cancelled import's worker that has not
    /// stopped yet. No new import starts while it runs: one worker at most.
    pub(super) draining: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// #5955: the last failed import, `Some` until an import lands or the
    /// document is switched. Its row stands in the Issues card. #6166: it
    /// moved here from `State`; read and write it through the `import_failure`
    /// accessors on `State`.
    pub(super) failure: Option<ImportFailure>,
}
