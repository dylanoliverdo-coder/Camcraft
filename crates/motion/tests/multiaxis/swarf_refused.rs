//! #6232 shared helper: the swarf path a law is read on when the swept
//! flank guard (`stamp_between`) refused it by name. One copy for the
//! `multiaxis` suite and for `pivot5d` (which reads it by path).
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (swarf, the
//! refusal of stamp_between).
//! Provenance: our own test helper; no vendor material consulted.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::machining2d::GenError;

/// The text of the between-ends refusal (`stamp_between`).
pub(crate) const BETWEEN: &str = "between its move ends";

/// The posted path, or (where the swept flank guard refused it by name)
/// the path it refused, read from the refusal's ghost: the laws of the
/// stamp and the links are read on it all the same (#6232). Any other
/// refusal fails.
pub(crate) fn posted_or_refused(got: Result<Toolpath, GenError>) -> Toolpath {
    match got {
        Ok(path) => path,
        Err(GenError::Ghosted { msg, ghost, .. }) if msg.contains(BETWEEN) => {
            assert!(!ghost.truncated(), "the refused path is whole");
            Toolpath::new(ghost.moves().to_vec())
        }
        Err(e) => panic!("swarf refused for a reason other than the swept flank: {e:?}"),
    }
}
