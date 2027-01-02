//! What the steep ramp chord refused, or posted with no dive, does not post
//! with a dive because of the 3 degree ramp (#10184, review of #10221).
//!
//! A tool that is not centre-cutting plunges at a pass start inside a level
//! where an earlier cut cleared its core only, and a note names it (#3885).
//! Before #10184 a Ramp with no angle went down on one steep chord, and in
//! some of those jobs that chord was refused at another place, so the dive
//! was never posted. The ramp at the default angle gets in there. So a path
//! with such a dive is planned once more with that chord: where that run is
//! refused, or holds no such dive, the operation is refused. Where it holds
//! one too, the path stands with its note (#10393). A path with no such dive
//! is never asked.
//!
//! The law is a mark of the thread: the ladder plans on its caller's thread,
//! no part of it runs on the pool (`crate::parallel`), and [`held`] is never
//! inside another one.
//!
//! Provenance: this crate's own entry laws (`descent`, `reentry`); no
//! vendor material.

use std::cell::Cell;

use super::descent::Ask;
use super::descent_ramp::LOOK_FIRST;
use super::level_ctx::LevelCtx;
use super::params::{Entry3D, Pocket3DParams};
use super::reentry::CORE_DIVE;

use crate::approach::CENTER_CUT_REFUSAL;
use crate::cl::Toolpath;
use crate::machining2d::GenError;

thread_local! {
    /// Does this thread plan with the one steep chord? Only inside [`held`].
    static CHORD: Cell<bool> = const { Cell::new(false) };
}

/// The chord's law for this thread while it lives.
struct ChordLaw;

impl ChordLaw {
    fn on() -> Self {
        CHORD.set(true);
        ChordLaw
    }
}

impl Drop for ChordLaw {
    fn drop(&mut self) {
        CHORD.set(false);
    }
}

/// Is this the run that only asks what the steep chord did?
pub(super) fn chord_law() -> bool {
    CHORD.get()
}

/// Does `a` go down on that chord: a Ramp with no angle of its own, in the
/// run that asks?
pub(super) fn steep_chord(lvl: &LevelCtx, a: &Ask) -> bool {
    chord_law() && a.arm == Entry3D::Ramp && !a.transition && !lvl.p.links.approach.ramp_zigs()
}

/// The result of `run`, or a refusal where its [`CORE_DIVE`] is new: the
/// steep chord was refused there, or posted without one.
/// A lifted shell holds its own refusals (`descent_ramp::chord_fed`).
pub(super) fn held<T>(
    p: &Pocket3DParams,
    shell: bool,
    run: impl Fn() -> Result<T, GenError>,
    path: impl Fn(&T) -> &Toolpath,
) -> Result<T, GenError> {
    let got = run()?;
    let ap = &p.links.approach;
    let dives = |t: &T| path(t).notes.iter().any(|n| n == CORE_DIVE);
    let asked = !shell && !ap.center_cutting && p.entry == Entry3D::Ramp && !ap.ramp_zigs();
    if !asked || !dives(&got) {
        return Ok(got);
    }
    let before = {
        let _law = ChordLaw::on();
        run()
    };
    match before {
        Ok(old) if dives(&old) => Ok(got),
        Err(GenError::Cancelled) => Err(GenError::Cancelled),
        _ => Err(GenError::Invalid(format!(
            "{CENTER_CUT_REFUSAL} - a pass start inside the level has no room for a helix or ramp, and a plunge there \
             takes stock beside its cleared core; pick a centre-cutting tool. {LOOK_FIRST}"
        ))
        .with_ghost(path(&got))),
    }
}
