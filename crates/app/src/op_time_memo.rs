//! The memo behind [`crate::op_time::cached`] (#6108 review): an
//! operation's estimate is a pure function of its cached path, so it is
//! kept under the path's digest and a per-frame reader (the Browser row,
//! the Properties band, the Tool list) walks a path's moves once, not
//! once a frame. Provenance: our own design (a content-keyed memo, the
//! same idea as the path overlay's signature-keyed line cache); no
//! vendor material.
//!
//! - **Key.** The path's stored signature ([`Toolpath::path_sig`], every
//!   field a move carries, on the 1 um lattice the file keeps), its move
//!   count, and the dwell of each cycle (the only cycle field the tally
//!   reads). A new path or a regenerated one keys anew; an equal path in
//!   another document shares the entry, and its answer is the same.
//! - **Bounded.** At most [`CAP`] entries; the oldest leaves first, so a
//!   session of many regenerations does not grow the memo (no leak).

use std::cell::Cell;
use std::hash::Hasher;
use std::sync::{Mutex, PoisonError};

use crate::op_time::OpTime;
use crate::schema::Toolpath;

/// The most paths remembered at one time.
const CAP: usize = 512;

/// What identifies one path's tally: path signature, pose signature
/// (tool axis and C angle), move count, dwell digest, and the mounted
/// machine's rotary-rate digest (#9099).
type Key = (u64, u64, usize, u64, u64);

static MEMO: Mutex<Vec<(Key, OpTime)>> = Mutex::new(Vec::new());

thread_local! {
    /// The walks this thread did (a miss of the memo); read by tests.
    static WALKS: Cell<u64> = const { Cell::new(0) };
}

fn key(tp: &Toolpath, rotary_digest: u64) -> Key {
    let mut h = std::hash::DefaultHasher::new();
    h.write_u64(tp.path.cycles.len() as u64);
    for c in &tp.path.cycles {
        h.write_u64(c.dwell.to_bits());
    }
    (tp.path_sig(), tp.pose_sig(), tp.path.moves.len(), h.finish(), rotary_digest)
}

/// `walk(tp)`, or the answer an earlier walk of the same path gave.
pub(crate) fn of(tp: &Toolpath, rotary_digest: u64, walk: impl FnOnce(&Toolpath) -> OpTime) -> OpTime {
    let k = key(tp, rotary_digest);
    if let Some((_, t)) = MEMO.lock().unwrap_or_else(PoisonError::into_inner).iter().find(|(e, _)| *e == k) {
        return *t;
    }
    // The walk runs outside the lock: a long path does not stall another reader.
    let t = walk(tp);
    WALKS.with(|w| w.set(w.get().saturating_add(1)));
    let mut memo = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    if !memo.iter().any(|(e, _)| *e == k) {
        if memo.len() >= CAP {
            memo.remove(0);
        }
        memo.push((k, t));
    }
    t
}

/// How many walks this thread has done so far.
#[cfg(test)]
pub(crate) fn walks() -> u64 {
    WALKS.with(Cell::get)
}
