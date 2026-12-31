//! Provenance: original floor-evidence reading of a recognised Z hole's low end, from our own mesh model, for #7032.
//!
//! A downward Z hole whose wall ends above the mesh's bottom plane is
//! not through by the mill law. That alone does not prove a floor: the
//! bore can open into air locally (an open gap between two hinge eyes)
//! while the solid goes on lower elsewhere. Recognition keeps such a
//! hole on its blind depth, the side that never drills past the wall,
//! and this reading says whether the floor is seen or only assumed.

use super::hole::Hole;
use super::mouth::caps;
use super::recognize::Found;
use crate::geometry::Triangle;

/// What the mesh proves about the low end of a recognised Z hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloorState {
    /// The wall reaches the mesh's bottom plane: an open exit.
    Through,
    /// A floor or a drill point closes the low end of the bore.
    Confirmed,
    /// The low end opens into air above the mesh's bottom plane, or the
    /// record cannot be read. No floor is seen, and no clearance past
    /// the wall end is proven: a later feature can stand on the axis.
    /// Treat it as "not confirmed": never as a floor, never as through.
    Unresolved,
}

impl FloorState {
    /// Canonical lowercase label for JSON and MCP.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Through => "through",
            Self::Confirmed => "confirmed",
            Self::Unresolved => "unresolved",
        }
    }
}

/// Read the floor of one recognised (downward Z) hole against the mesh
/// it came from. A through hole stays through. A blind record is
/// `Confirmed` only when the floor evidence of [`caps`] closes its low
/// end; everything else - a local exit into air, a non-finite record -
/// is `Unresolved`. The reading never turns a blind record through.
#[must_use]
pub fn floor_state(tris: &[Triangle], hole: &Hole) -> FloorState {
    if !hole.is_usable() {
        return FloorState::Unresolved;
    }
    if hole.through {
        return FloorState::Through;
    }
    let f = Found {
        cu: hole.xy.x,
        cv: hole.xy.y,
        rad: hole.radius,
        smin: hole.floor_z,
        smax: hole.entry_z,
        through: false,
    };
    if caps(tris, (2, 0, 1), f).0 {
        FloorState::Confirmed
    } else {
        FloorState::Unresolved
    }
}
