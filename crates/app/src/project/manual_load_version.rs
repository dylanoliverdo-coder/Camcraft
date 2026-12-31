//! The conditional project file step of the manual-load tool (#7127). Own
//! design note: the conditional-step pattern of `file.rs` and
//! `op_spindle_version.rs`.

use super::file::PROJECT_VERSION;
use super::op_spindle_version::OP_SPINDLE_RPM_PROJECT_VERSION;

/// v102 (#7127), conditional: a tool states `manual_load` (it is loaded by
/// hand, never by the changer). An older reader accepts v88 to v91 and v93
/// to v101 and ignores the unknown key: it would drop the mark and post a
/// changer call (`T99 M6`) for a wired probe. It must refuse the file by
/// its version instead. Files without a manual-load tool keep the version
/// they had. A v102 file has the current PROJECT_VERSION shape plus the
/// key, and may also hold the v89 to v91 and v93 to v101 records. The step
/// stands above v101 (#5172's per-operation spindle speed, itself above
/// every earlier conditional step), so each reader of an earlier step
/// refuses it.
pub const MANUAL_LOAD_PROJECT_VERSION: u32 = 102;
const _: () = assert!(
    MANUAL_LOAD_PROJECT_VERSION > OP_SPINDLE_RPM_PROJECT_VERSION,
    "the manual-load tool step of #7127 must stand above every other conditional step"
);

/// The newer of `prev` and the v102 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if MANUAL_LOAD_PROJECT_VERSION > prev { MANUAL_LOAD_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step),
/// or v102 when a tool is loaded by hand.
pub(super) fn written(below: u32, holds_manual_load: bool) -> u32 {
    if holds_manual_load { below.max(MANUAL_LOAD_PROJECT_VERSION) } else { below }
}

/// The version a loaded file reads as: the v102 step adds `manual_load` to
/// the current project shape, so it reads natively. Such a file may also
/// hold the earlier conditional records, which the DTOs read natively too.
/// Each other version passes through.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == MANUAL_LOAD_PROJECT_VERSION && MANUAL_LOAD_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// v102 is not the next ladder number either. If PROJECT_VERSION moves, a v102
// file (the v88 shape plus the key) would read as the new version and skip
// its migrations. Stop the build so that a person maps v102 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v102 (#7127) reads as the v88 shape: map the manual-load tool step again when PROJECT_VERSION moves"
);
