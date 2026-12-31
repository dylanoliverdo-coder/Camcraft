//! The conditional project file step of a proposed stock (flow slice 6).
//! Own design note: the conditional-step pattern of
//! `max_chip_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::thread_callouts_dto::THREAD_CALLOUT_PROJECT_VERSION;

/// Conditional: a stock is a proposal that nobody confirmed
/// (`stock_proposed`). An older reader ignores the unknown key and would
/// generate and post from the proposal as from a stated stock. It must
/// refuse the file by its version instead. A file without a proposal keeps
/// the version it had, so the step ends when the user states the stock.
pub const PROPOSED_STOCK_PROJECT_VERSION: u32 = 114;
const _: () = assert!(
    PROPOSED_STOCK_PROJECT_VERSION > THREAD_CALLOUT_PROJECT_VERSION
        && PROPOSED_STOCK_PROJECT_VERSION > super::setup_probe_wire::SETUP_PROBE_PROJECT_VERSION
        && PROPOSED_STOCK_PROJECT_VERSION > super::ramp_limit_version::RAMP_LIMIT_PROJECT_VERSION,
    "the proposed stock step must stand above every other conditional step"
);

/// The newer of `prev` and this step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if PROPOSED_STOCK_PROJECT_VERSION > prev { PROPOSED_STOCK_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step), or
/// this step when a stock is a proposal.
pub(super) fn written(below: u32, holds_proposal: bool) -> u32 {
    if holds_proposal { below.max(PROPOSED_STOCK_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: this step adds one key to the
/// current project shape, so it reads natively.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == PROPOSED_STOCK_PROJECT_VERSION && PROPOSED_STOCK_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// This is not the next ladder number (see `max_chip_load_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "the proposed stock step reads as the v88 shape: map the proposed stock step again when PROJECT_VERSION moves"
);
