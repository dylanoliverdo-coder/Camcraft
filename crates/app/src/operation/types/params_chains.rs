//! The per-chain side and direction override doors of `OpParams`
//! (Contour and Plasma Profile). Split out of `params.rs` (#6509
//! review, the 400-line law).
//!
//! Provenance: our own design notes (#1864, #6509); no vendor material
//! consulted.

use super::OpParams;

impl OpParams {
    /// Per-chain side and direction overrides for operations supporting DXF
    /// sketch chain overrides (`Contour` and `PlasmaProfile`).
    #[must_use]
    pub fn chain_overrides(&self) -> &[super::super::sel::ChainOverride] {
        match self {
            OpParams::Contour { chain_overrides, .. } => chain_overrides,
            OpParams::PlasmaProfile(op) => &op.chain_overrides,
            _ => &[],
        }
    }

    /// Mutable access to per-chain overrides on `Contour` and `PlasmaProfile`.
    pub fn chain_overrides_mut(&mut self) -> Option<&mut Vec<super::super::sel::ChainOverride>> {
        match self {
            OpParams::Contour { chain_overrides, .. } => Some(chain_overrides),
            OpParams::PlasmaProfile(op) => Some(&mut op.chain_overrides),
            _ => None,
        }
    }
}
