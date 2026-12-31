//! Cutting time by operation and the program's totals (#7222): the one
//! per-operation law ([`crate::op_time`], the tool list's time law)
//! gathered over the program that posts, with the tool changes listed
//! apart. MCP (`get_job`, `post`), the program summary (`cam.report`)
//! and the setup sheet all read this one answer.
//! Provenance: our own design; time = distance / rate is machine-tool
//! handbook arithmetic. No vendor material consulted.
//!
//! - **One law.** Each operation's numbers are [`op_time::estimate`],
//!   the same numbers as `get_job`'s `est_*` keys. Nothing here walks a
//!   move.
//! - **The program that posts.** The walk is
//!   [`active_program::active`]: program order, without the suppressed
//!   operations.
//! - **No time, not zero.** An operation that is not current (never
//!   generated, stale, failed or blocked) has no time. It is listed in
//!   [`ProgramTime::not_current`] and left out of the totals.
//! - **Tool changes apart.** The tool list's transition law (a load is a
//!   change; the same tool on the next operation is not) over the same
//!   walk, each at [`TOOL_CHANGE_S`]. No machine file states a change
//!   time, so the allowance stands for every machine.
//! - **Reader only.** Nothing here writes the world.

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use crate::op_time::{self, OpTime};
use crate::tool_list::{RAPID_MM_S, TOOL_CHANGE_S};
use crate::{active_program, model, setup};

/// One operation of the program with its time, if it has one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpCut {
    /// The operation's entity name (`get_job`'s `key`).
    pub key: String,
    /// The operation's label (`get_job`'s `name`).
    pub name: String,
    /// The tool's name; empty for an operation that mounts no tool.
    pub tool: String,
    /// The estimate; `None` for an operation that is not current.
    pub time: Option<OpTime>,
}

/// The program's (or one setup's) time, by operation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProgramTime {
    /// The operations, in program order.
    pub ops: Vec<OpCut>,
    /// Times a tool enters the spindle.
    pub tool_changes: usize,
}

/// What the estimate counts, in one line.
#[must_use]
pub fn counted() -> String {
    format!(
        "Counted: feed and plunge moves at their programmed feed (held to the machine file's rotary axis rate \
         when a rotary turns), drill-cycle dwells (in the cutting time), rapids at {:.0} mm/min, and {:.0} s \
         for each tool change.",
        RAPID_MM_S * 60.0,
        TOOL_CHANGE_S
    )
}

/// What the estimate does not count, in one line.
pub const NOT_COUNTED: &str = "Not counted: acceleration and deceleration, spindle start and speed changes, \
     dwells and stops outside a drill cycle, and the moves between operations. The machine file's own \
     rapid rates are not read.";

impl ProgramTime {
    fn sum(&self, f: impl Fn(&OpTime) -> f64) -> f64 {
        // A fold from +0.0: an empty f64 `sum` is -0.0.
        finite(self.ops.iter().filter_map(|o| o.time.as_ref()).map(f).fold(0.0, |a, v| a + v))
    }

    /// Cutting time (feed and plunge moves, drill-cycle dwells), s.
    #[must_use]
    pub fn cut_s(&self) -> f64 {
        self.sum(|t| t.cut_s)
    }

    /// Rapid time, s.
    #[must_use]
    pub fn rapid_s(&self) -> f64 {
        self.sum(|t| t.rapid_s)
    }

    /// The drill-cycle dwells, s: a part of [`Self::cut_s`].
    #[must_use]
    pub fn dwell_s(&self) -> f64 {
        self.sum(|t| t.dwell_s)
    }

    /// Feed (cutting) length, mm.
    #[must_use]
    pub fn feed_mm(&self) -> f64 {
        self.sum(|t| t.cut_mm)
    }

    /// Rapid length, mm.
    #[must_use]
    pub fn rapid_mm(&self) -> f64 {
        self.sum(|t| t.rapid_mm)
    }

    /// The tool changes' time, s.
    #[must_use]
    pub fn tool_change_s(&self) -> f64 {
        finite(self.tool_changes as f64 * TOOL_CHANGE_S)
    }

    /// Cutting, rapid and tool-change time, s.
    #[must_use]
    pub fn total_s(&self) -> f64 {
        finite(self.cut_s() + self.rapid_s() + self.tool_change_s())
    }

    /// An operation's share of the operations' time (cutting plus
    /// rapid, tool changes not in it), 0 to 1. `None` for an operation
    /// with no time; 0 when no operation takes any time.
    #[must_use]
    pub fn share(&self, op: &OpCut) -> Option<f64> {
        let t = op.time.as_ref()?;
        let all = self.cut_s() + self.rapid_s();
        Some(if all > 0.0 && all.is_finite() { (t.secs() / all).clamp(0.0, 1.0) } else { 0.0 })
    }

    /// The keys of the operations that have no time.
    #[must_use]
    pub fn not_current(&self) -> Vec<&str> {
        self.ops.iter().filter(|o| o.time.is_none()).map(|o| o.key.as_str()).collect()
    }

    /// True when at least one current operation turns a rotary axis whose
    /// rate is not stated in the machine file (#9099).
    #[must_use]
    pub fn rotary_rate_missing(&self) -> bool {
        self.ops.iter().any(|o| o.time.is_some_and(|t| t.rotary_rate_missing))
    }

    /// What the estimate does not count for this program: [`NOT_COUNTED`],
    /// plus a note when any operation turns a rotary axis with no stated
    /// rate (#9099).
    #[must_use]
    pub fn not_counted_text(&self) -> String {
        if self.rotary_rate_missing() {
            format!("{NOT_COUNTED} {}", op_time::ROTARY_RATE_MISSING_NOTE)
        } else {
            NOT_COUNTED.to_owned()
        }
    }

    /// The MCP and `cam.report` shape: times in seconds, lengths in mm.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let ops: Vec<Value> = self
            .ops
            .iter()
            .map(|o| {
                let mut v = json!({ "key": o.key, "name": o.name, "tool": o.tool });
                if let (Some(t), Some(share)) = (o.time.as_ref(), self.share(o)) {
                    v["cut_s"] = json!(t.cut_s);
                    v["rapid_s"] = json!(t.rapid_s);
                    v["dwell_s"] = json!(t.dwell_s);
                    v["feed_mm"] = json!(t.cut_mm);
                    v["rapid_mm"] = json!(t.rapid_mm);
                    v["share"] = json!(share);
                    if t.rotary_rate_missing {
                        v["note"] = json!(op_time::ROTARY_RATE_MISSING_NOTE);
                    }
                } else {
                    v["not_current"] = json!(true);
                }
                v
            })
            .collect();
        json!({
            "operations": ops,
            "not_current": self.not_current(),
            "cut_s": self.cut_s(),
            "rapid_s": self.rapid_s(),
            "dwell_s": self.dwell_s(),
            "feed_mm": self.feed_mm(),
            "rapid_mm": self.rapid_mm(),
            "tool_changes": self.tool_changes,
            "tool_change_each_s": TOOL_CHANGE_S,
            "tool_change_s": self.tool_change_s(),
            "total_s": self.total_s(),
            "counted": counted(),
            "not_counted": self.not_counted_text(),
        })
    }
}

/// The whole program that posts, setup boundaries included; tool
/// changes counted across the full program order.
#[must_use]
pub fn program(world: &World) -> ProgramTime {
    walk(world, |_| true)
}

/// One setup's slice of the program that posts (`None`: the first
/// setup, the implicit-setup law); its tool changes counted on their
/// own, as the tool list counts a setup's.
#[must_use]
pub fn for_setup(world: &World, setup_name: Option<&str>) -> ProgramTime {
    let order = setup::names(world);
    let want = setup::rank(&order, setup::effective(world, setup_name).as_deref());
    walk(world, move |declared| setup::rank(&order, declared) == want)
}

fn walk(world: &World, keep: impl Fn(Option<&str>) -> bool) -> ProgramTime {
    let mut out = ProgramTime::default();
    let mut prev_tool: Option<String> = None;
    for (key, e) in active_program::active(world) {
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        if !keep(op.setup.as_deref()) {
            continue;
        }
        let mounts = op.params.kind().info().mounts_tool();
        if mounts && prev_tool.as_deref() != Some(op.tool.as_str()) {
            out.tool_changes += 1;
        }
        if mounts {
            prev_tool = Some(op.tool.clone());
        }
        out.ops.push(OpCut {
            name: model::operation_label(world, &key, &e),
            tool: if mounts { op.tool.clone() } else { String::new() },
            time: op_time::estimate(world, &e),
            key,
        });
    }
    out
}

/// A sum that would overflow reads as the largest finite double.
fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { f64::MAX }
}

#[cfg(test)]
#[path = "program_time_tests.rs"]
mod tests;
