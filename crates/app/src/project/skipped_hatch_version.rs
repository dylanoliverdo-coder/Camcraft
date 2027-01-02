//! The conditional project file step of the HATCH boundaries of a DXF profile (#10168).
//! Own design note: the conditional-step pattern of `max_chip_load_version.rs`.

use super::file::PROJECT_VERSION;
use super::open_feeds_version::OPEN_FEEDS_PROJECT_VERSION;
use super::EntityDto;

/// Conditional: a DXF profile keeps the boundary of a HATCH that import skipped. An older reader
/// drops the key without a word, and side Auto then cuts a hole of that outline on its outside. It
/// must refuse the file by its version instead. v117 is not on main: an open PR has it.
pub const SKIPPED_HATCH_PROJECT_VERSION: u32 = 118;
const _: () = assert!(
    SKIPPED_HATCH_PROJECT_VERSION > OPEN_FEEDS_PROJECT_VERSION,
    "the step of the skipped hatches must stand above every other conditional step"
);

/// The newer of `prev` and this step: the last link of `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if SKIPPED_HATCH_PROJECT_VERSION > prev { SKIPPED_HATCH_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step), or this step when a
/// profile needs it.
pub(super) fn written(below: u32, entities: &[EntityDto]) -> u32 {
    let needs = entities.iter().filter_map(|e| e.sketch.as_ref()).any(|s| !s.hatches.is_empty());
    if needs { below.max(SKIPPED_HATCH_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the key reads natively.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == SKIPPED_HATCH_PROJECT_VERSION && SKIPPED_HATCH_PROJECT_VERSION > PROJECT_VERSION { PROJECT_VERSION } else { version }
}

// This is not the next ladder number (see `max_chip_load_version.rs`).
const _: () = assert!(
    PROJECT_VERSION == 88,
    "the step of the skipped hatches reads as the v88 shape: map it again when PROJECT_VERSION moves"
);
