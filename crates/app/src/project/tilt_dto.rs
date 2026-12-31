//! The file mirror of a 3+2 tilt. Split out of `params.rs` (#6509
//! review, the 400-line law).
//!
//! Provenance: our own design notes (M5.1 stage B); no vendor material
//! consulted.

use serde::{Deserialize, Serialize};

use crate::operation::Tilt;

/// The file mirror of `operation::Tilt` (M5.1 stage B): plain f64
/// letters and anchor - serde's shortest-representation floats parse
/// back to the same bits, so a round trip needs no lattice (unlike
/// the normalized axis vectors the CL stream stores).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct TiltDto {
    /// Missing in old projects: keep their original in-plane coordinates.
    #[serde(default)]
    pub basis_version: u8,
    pub a_deg: f64,
    pub b_deg: f64,
    pub origin: [f64; 3],
}

impl From<Tilt> for TiltDto {
    fn from(t: Tilt) -> Self {
        TiltDto {
            basis_version: t.basis_version,
            a_deg: t.a_deg,
            b_deg: t.b_deg,
            origin: t.origin,
        }
    }
}

impl From<TiltDto> for Tilt {
    fn from(d: TiltDto) -> Self {
        Tilt {
            basis_version: d.basis_version,
            a_deg: d.a_deg,
            b_deg: d.b_deg,
            origin: d.origin,
        }
    }
}
