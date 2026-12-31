//! #9909: the second reading of a program that has a paired tap drill.
//!
//! Provenance: our own design (`docs/decisions/9909-tap-drill-true-radius.md`)
//! over the paired allowance of #6125. No vendor material consulted.
//!
//! The first reading sweeps the drill at its true radius and credits the ring
//! that the drill cuts past a wall at D1 (`credit_tap_bores`). A credit
//! answers for a column, and not for the operation that cut it. So it would
//! also excuse a cut that the tap, the thread mill or a different operation
//! makes in that ring. The second reading asks for those cuts alone: the drill
//! goes no further than its reach (its radius less the allowance of the
//! thread), and there is no credit. A program is clean only when the two
//! readings are clean.

use super::Planned;

/// `planned` with each paired tap drill at its reach and without its credit,
/// and the least reach (the two readings must have one lattice). `None` for
/// a program that has no such drill: its one reading is the verdict.
pub(super) fn narrowed(planned: &[Planned]) -> Option<(Vec<Planned>, f64)> {
    let mut finest = f64::INFINITY;
    let mut narrow = planned.to_vec();
    for p in &mut narrow {
        let reach = p.tap_bores.iter().map(|b| b.reach).fold(f64::INFINITY, f64::min);
        if reach.is_finite() && reach > 0.0 {
            p.radius = p.radius.min(reach);
            p.tap_bores.clear();
            finest = finest.min(reach);
        }
    }
    finest.is_finite().then_some((narrow, finest))
}
