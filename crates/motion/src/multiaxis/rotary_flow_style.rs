//! The Rotary Flow intra-band link style (#5084), moved out of
//! `rotary_flow.rs` without a change (#6762, to keep that file from
//! growing past the 400-line law when the pass lead landed).
//!
//! Provenance: our own code (#5084, #5584).

/// The intra-band link style (#5084), an additive enum in the
/// GapLink shape: the default is the link every pre-spiral file ran,
/// so no version step-up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RotaryLinkStyle {
    /// Retract onto the hop cylinder, index, plunge back in - the
    /// link every Rotary Flow program rode before #5084.
    #[default]
    Lift,
    /// One curve in the cut: on a full band the continuous spiral
    /// (#5584), on an open pair the surface-riding lap+link ramp. A
    /// seam the ramp cannot certify falls back to the Lift hop, and
    /// the notes say so.
    Spiral,
    /// The #5084 lap+link ramp kept selectable (#5584): every pass
    /// rides the band and the seam ramp (or hop) carries pass k to
    /// pass k + 1, even on a full band.
    SpiralLap,
}
