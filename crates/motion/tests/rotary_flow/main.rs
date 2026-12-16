//! Issue #2824, the Rotary Flow kernel: flow lines between picked
//! helical guide chains on a rotor, unwrapped about a STATED axis
//! (the #2772 seam - the axis is a parameter, never fitted), aligned
//! by the nearest whole turn, pushed out radially until the
//! closest-point oracle clears, and linked on the retract cylinders.
//!
//! A directory suite: the rotor laws (`rotor`), the swept-ball and
//! approach proofs (`sweep`), the guide laws - closed laps, the
//! band width at every knot, extreme coordinates (`guides`) - and
//! the #2829 multi-band and single-chain laws (`bands`) and the #6037
//! lateral shift laws (`shift`) and the #6600 buried-station laws on a
//! twisted part (`twisted`) and the #6762 tangential lead (`lead`)
//! share one binary and one fixture module.
//! The #6461 Rotary Guided kernel's suite (`rotary_guided`, a
//! sub-directory of this suite) joins this binary and reads the same
//! fixture.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (rotary_flow,
//! the #2824 kernel, and rotary_guided, the #6461 kernel) on this
//! crate's own fixtures.
//! Lane shape (M4.4): the default tests run in seconds; the rotor
//! envelope scan rides the heavy lane.

mod bands;
mod cut_sense;
mod fixture;
mod guides;
mod lead;
mod lobes;
mod rotary_guided;
mod rotor;
mod seams;
mod shift;
mod spiral_band;
mod spiral_rotors;
mod stock_exit;
mod sweep;
mod twisted;
