//! The estimated time of one operation (#6108): the tool list's own law
//! (`tool_list::tally`, handbook time = distance / rate) applied to one
//! operation's cached path. Provenance: our own design; no vendor material.
//!
//! - **One law.** [`cached`] is the tally the tool list adds into its
//!   rows, so a tool row is the sum of its operations plus the per-load
//!   tool-change allowance ([`crate::tool_list::TOOL_CHANGE_S`]), which
//!   belongs to a load of the tool, not to any one operation.
//! - **No time, not zero.** [`estimate`] answers only for a current
//!   operation: a cached path, status Ok and no tool-gate problem. A
//!   never-generated, stale, failed or blocked operation has none.
//! - **Reader only.** Nothing here writes the world.

use flecs_ecs::prelude::{Entity, World};
use serde_json::{json, Value};

use crate::machine::Machine;
use crate::model;
use crate::operation::{self, OpStatus};

/// Note emitted when a cutting move turns a rotary axis whose rate is
/// not stated in the machine file (#9099).
pub const ROTARY_RATE_MISSING_NOTE: &str =
    "Rotary axis rate is not stated in the machine file; rotary turn time is not counted.";

/// One operation's estimate: travel in mm, time in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpTime {
    /// Cutting travel (feed and plunge moves), mm.
    pub cut_mm: f64,
    /// Rapid travel, mm.
    pub rapid_mm: f64,
    /// Cutting time (feed and plunge moves, cycle dwells), seconds.
    pub cut_s: f64,
    /// Rapid time (air), seconds.
    pub rapid_s: f64,
    /// The drill-cycle dwells, seconds: a part of `cut_s` (#7222).
    pub dwell_s: f64,
    /// True when at least one cutting move turns a rotary axis whose rate
    /// is not stated in the machine file (#9099).
    pub rotary_rate_missing: bool,
}

impl OpTime {
    /// The operation's whole estimate, seconds; never NaN or infinite.
    #[must_use]
    pub fn secs(&self) -> f64 {
        finite(self.cut_s + self.rapid_s)
    }
}

/// The tally of the operation's cached path, whatever its freshness
/// (the tool list's law: a stale cached path still counts in its row).
/// Memoised on the path's digest ([`crate::op_time_memo`]), so a
/// per-frame caller walks each path's moves once, not once a frame.
#[must_use]
pub fn cached(world: &World, e: &Entity) -> Option<OpTime> {
    let setup = model::stored_operation_of(world, e).and_then(|op| op.setup);
    crate::setup_mount::with_machine_of(world, setup.as_deref(), |machine| {
        let digest = crate::tool_list::rotary::machine_rotary_digest(machine);
        model::with_toolpath(world, e, |tp| crate::op_time_memo::of(tp, digest, |tp| tally(tp, machine)))
    })
}

/// The walk itself: every move and cycle of one path.
fn tally(tp: &crate::schema::Toolpath, machine: Option<&Machine>) -> OpTime {
    let t = crate::tool_list::tally_with_machine(&tp.path.moves, &tp.path.cycles, machine);
    // #7222: the dwells `tally` adds into `cut_s`, by its own filter
    // (a fold from +0.0: an empty f64 `sum` is -0.0).
    let dwell_s = tp.path.cycles.iter().map(|c| c.dwell).filter(|d| d.is_finite() && *d > 0.0).fold(0.0, |a, d| a + d);
    OpTime {
        cut_mm: finite(t.cut_mm),
        rapid_mm: finite(t.rapid_mm),
        cut_s: finite(t.cut_s),
        rapid_s: finite(t.rapid_s),
        dwell_s: finite(dwell_s),
        rotary_rate_missing: t.rotary_rate_missing,
    }
}

/// The estimate a person or an agent is shown: only for a current
/// operation; `None` (not zero) otherwise.
#[must_use]
pub fn estimate(world: &World, e: &Entity) -> Option<OpTime> {
    if operation::status_of(world, e) != OpStatus::Ok || operation::tool_gate::tool_problem_of(world, e).is_some() {
        return None;
    }
    cached(world, e)
}

/// Seconds as a clock: "0:48", "12:05", "1:02:03"; "n/a" for a value
/// that is not a finite non-negative number of seconds.
#[must_use]
pub fn clock(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 || secs >= 1.0e12 {
        return "n/a".to_owned();
    }
    // In range by the guard above: a whole count of seconds.
    let total = secs.round() as u64;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// An MCP operation row with the estimate added (#6108): `est_s`,
/// `est_cut_s` and `est_rapid_s` in seconds, `est_dwell_s` (a part of
/// `est_cut_s`), `est_feed_mm` and `est_rapid_mm` (#7222), or no key at
/// all for an operation that is not current.
pub(crate) fn with_json(mut v: Value, world: &World, e: &Entity) -> Value {
    if let Some(t) = estimate(world, e) {
        v["est_s"] = json!(t.secs());
        v["est_cut_s"] = json!(t.cut_s);
        v["est_rapid_s"] = json!(t.rapid_s);
        v["est_dwell_s"] = json!(t.dwell_s);
        v["est_feed_mm"] = json!(t.cut_mm);
        v["est_rapid_mm"] = json!(t.rapid_mm);
        if t.rotary_rate_missing {
            v["est_note"] = json!(ROTARY_RATE_MISSING_NOTE);
        }
    }
    v
}

/// A sum that would overflow reads as the largest finite double.
fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { f64::MAX }
}

#[cfg(test)]
mod tests {
    use super::{cached, clock};
    use crate::cl::{Move, MoveKind, Toolpath as ClPath};
    use crate::geometry::Point3;
    use flecs_ecs::prelude::IdOperations;
    use crate::op_time_memo::walks;
    use crate::schema::Toolpath;

    /// A one-move path at `feed`, of a length no other test uses.
    fn path(feed: f64) -> Toolpath {
        let mv = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(61.1, 0.0, 0.0), Some(feed));
        Toolpath::new(ClPath { moves: vec![mv], ..Default::default() }, Vec::new())
    }

    #[test]
    fn the_estimate_walks_a_path_once_not_once_a_frame() {
        let world = crate::world::new_world();
        let e = world.entity().set(path(611.0)).id();
        // The memo is process-global, shared with every other test: this
        // relies on the entry of this path not being evicted between two
        // reads, which takes 512 other new paths in this window.
        let before = walks();
        let first = cached(&world, &e);
        assert_eq!(walks(), before + 1, "the first read walks the path");
        for _ in 0..5 {
            assert_eq!(cached(&world, &e), first, "a later frame reads the same estimate");
        }
        assert_eq!(walks(), before + 1, "a later frame does not walk the path again");
        let t = first.unwrap_or_default();
        assert!((t.cut_s - 6.0).abs() < 1e-9, "61.1 mm at 611 mm/min is 6 s: {t:?}");
        // A regenerated (different) path is walked anew, and reads its own time.
        world.entity_from_id(e).set(path(305.4));
        let regen = cached(&world, &e).unwrap_or_default();
        assert_eq!(walks(), before + 2, "a new path is walked once");
        assert!(regen.cut_s > t.cut_s, "half the feed takes longer: {regen:?}");
    }

    #[test]
    fn clock_reads_minutes_and_hours() {
        assert_eq!(clock(48.0), "0:48");
        assert_eq!(clock(725.4), "12:05");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(f64::NAN), "n/a");
        assert_eq!(clock(-1.0), "n/a");
    }
}
