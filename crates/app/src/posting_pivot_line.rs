//! A tilt about a line that the WCS origin is not on (#9837): the clause
//! of the program gate that refuses it by name.
//!
//! A post with no tool tip control turns the program itself: it indexes
//! the work-turning rotary and writes the tip turned about the work
//! offset (`post::rotary_a`, and the same law in linuxcnc.cps, tormach.cps,
//! haas.cps and grblhal.cps). That program is correct only when the work
//! offset is on the rotary's line. A setup states where its origin is from
//! that line (`SetupDef::wcs_from_pivot`, #5455), and no post reads the
//! figure, so a stated distance would post a cut beside the part.
//!
//! Provenance: our own design (issue #9837). The geometry is rigid body
//! motion: a turn about a line and the same turn about a parallel line
//! `d` away differ by a shift of up to `2 d`, and a shift along the line
//! changes nothing. No vendor implementation inspected.
//!
//! The laws:
//! - **What is judged.** Each posted operation with a tilted move, whose
//!   setup states a figure, on a machine whose work-turning rotary the
//!   swing clauses judge. An upright operation keeps the rotary at 0, where
//!   the line moves no word: it posts. A setup that states no figure is
//!   refused by `posting_swing_pivot.rs`; nested rotaries by the chain
//!   clause (`fixture_turning::chain_refusal`).
//! - **What a rotary turns, not stated.** A project saved before #804 embeds
//!   a machine with no `turns_part`. The swing clauses do not judge it, but
//!   the scripts index its A all the same: here it counts as a table, and
//!   the refusal says to load the machine again.
//! - **What is exempt.** A script that declares `toolTipControl = true`
//!   (it writes G43.4), on a control that has it: there the control finds
//!   the tip, wherever the line is. A script that declares nothing is read
//!   the strict way.
//! - **The distance.** Across the line for one rotary. Two rotaries turn
//!   the work about the point where their lines meet, so there each
//!   direction counts.

use super::index_swing::{RotaryLine, Verdict, index_angle, rotary_line, verdict};
use super::swing_pivot::stated;
use crate::{machine, model, setup};
use flecs_ecs::prelude::World;

/// The name of the refusal, one for each operation.
pub const OFF_LINE: &str = "WCS origin off the rotary line";

/// The distance that still reads as on the line, mm: half of the last
/// digit that a post writes in mm.
const ON_LINE_MM: f64 = 5e-4;

/// Whether the control of `m` has tool centre point control: the rule of
/// the script's own `machine.rtcp` (`post::machine_rotary`).
fn has_rtcp(m: &machine::Machine) -> bool {
    m.controller_rtcp != Some(false) && machine::can_tilt(m)
}

/// The rotary that turns the work, as this clause reads it.
struct Turn {
    letter: String,
    /// Its line; `None` where only the distance from the pivot point counts
    /// and no angle about one line can be named.
    line: Option<[f64; 3]>,
    /// Whether the distance is from the pivot point, not across the line.
    stacked: bool,
    /// Whether the machine leaves open what the rotary turns.
    unstated: bool,
}

/// What turns the work on `m`: the rotary the swing clauses judge, or one
/// that does not state what it turns, read as a table.
fn turn_of(m: &machine::Machine) -> Option<Turn> {
    let open = m.axes.iter().find(|a| a.rotary && a.turns_part.is_none() && rotary_line(a) != RotaryLine::Vertical);
    let Some(open) = open else {
        let Verdict::Judged { letter, line, stacked, .. } = verdict(m)? else { return None };
        return Some(Turn { letter, line: Some(line), stacked, unstated: false });
    };
    let mut table = m.clone();
    for a in table.axes.iter_mut().filter(|a| a.rotary) {
        a.turns_part = a.turns_part.or(Some(true));
    }
    Some(match verdict(&table) {
        Some(Verdict::Judged { letter, line, stacked, .. }) => Turn { letter, line: Some(line), stacked, unstated: true },
        // A chain, or a line that cannot be read: each direction counts.
        _ => Turn { letter: open.name.clone(), line: None, stacked: true, unstated: true },
    })
}

/// How far the figure `v` puts the origin from `line` (a unit vector), or
/// from the pivot point when more than one rotary turns the work.
fn distance(v: [f64; 3], line: [f64; 3], stacked: bool) -> f64 {
    let along = if stacked { 0.0 } else { v[0] * line[0] + v[1] * line[1] + v[2] * line[2] };
    let across = [v[0] - along * line[0], v[1] - along * line[1], v[2] - along * line[2]];
    across[0].hypot(across[1]).hypot(across[2])
}

/// The clause: one problem for each tilted operation whose setup states
/// its WCS origin off the rotary's line, in program order. `tip_control`
/// says whether the script that posts a setup declares tool tip control.
pub(super) fn problems(world: &World, tip_control: &dyn Fn(Option<&str>) -> bool) -> Vec<String> {
    let Ok(ops) = super::program_ops(world) else {
        return Vec::new(); // the post refuses the program by name first
    };
    let mut out = Vec::new();
    for (name, e) in ops {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let declared = op.setup.as_deref();
        let Some(v) = stated(world, declared) else { continue };
        let Some(m) = machine::of_setup(world, declared).1 else { continue };
        let Some(Turn { letter, line, stacked, unstated }) = turn_of(&m) else { continue };
        let off = distance(v, line.unwrap_or_default(), stacked);
        if off <= ON_LINE_MM {
            continue;
        }
        let Some(cache) = model::toolpath_of(world, &e) else { continue };
        if !cache.path.moves.iter().any(|mv| mv.axis.is_some_and(|a| !crate::cl::is_vertical(&a))) {
            continue;
        }
        if has_rtcp(&m) && tip_control(declared) {
            continue;
        }
        let who = setup::effective(world, declared).map_or_else(|| "the document's setup".to_owned(), |n| format!("setup {n}"));
        let from = if stacked { "the rotary pivot".to_owned() } else { format!("the {letter} centerline") };
        let tilt = line.map_or_else(String::new, |l| format!(" to {letter}{:.3}", index_angle(&cache.path, l)));
        let reload = if unstated {
            format!(". {} does not state what {letter} turns (saved by an older version): load the machine again", m.model)
        } else {
            String::new()
        };
        out.push(format!(
            "{name}: {OFF_LINE}: {who} states its WCS origin {off:.3} mm from {from} (wcs_from_pivot [{:.3}, {:.3}, \
             {:.3}]), and the operation tilts{tilt}. The post writes no tool tip control on {}: it turns \
             the program about the work offset, so the cut would be in the wrong place and the post is refused. Put \
             the WCS origin of {who} on {from}, or correct the stated figure{reload}",
            v[0],
            v[1],
            v[2],
            m.model
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::AxisLimits;

    fn rotary(name: &str, axis: [f64; 3], turns_part: Option<bool>) -> AxisLimits {
        AxisLimits { name: name.into(), rotary: true, axis: Some(axis), turns_part, ..Default::default() }
    }

    #[test]
    fn a_rotary_that_does_not_state_what_it_turns_counts_as_a_table() {
        let turn = |axes: Vec<AxisLimits>| turn_of(&machine::Machine { axes, ..Default::default() });
        let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        for (stated, unstated) in [(Some(true), false), (None, true)] {
            let t = turn(vec![rotary("A", x, stated)]).expect("a table");
            assert_eq!((t.letter.as_str(), t.line, t.stacked, t.unstated), ("A", Some(x), false, unstated));
        }
        // A head stays a head, and a level platter moves no height.
        assert!(turn(vec![rotary("B", y, Some(false))]).is_none());
        assert!(turn(vec![rotary("C", z, None)]).is_none());
        // Two level lines, or a leaning one: the distance from the point.
        assert!(turn(vec![rotary("A", x, None), rotary("B", y, Some(true))]).expect("both").stacked);
        let leaning = turn(vec![rotary("A", [1.0, 0.0, 1.0], None)]).expect("read the strict way");
        assert!(leaning.stacked && leaning.unstated && leaning.line.is_none());
    }

    #[test]
    fn only_the_distance_across_one_line_counts_and_each_direction_from_a_pivot_point() {
        let x = [1.0, 0.0, 0.0];
        assert_eq!(distance([5.0, 0.0, 0.0], x, false), 0.0);
        assert_eq!(distance([5.0, 3.0, 4.0], x, false), 5.0);
        assert_eq!(distance([5.0, 0.0, 0.0], x, true), 5.0);
        // No line that can be read: the whole figure counts.
        assert_eq!(distance([5.0, 0.0, 0.0], [0.0; 3], true), 5.0);
        // A line that is not along an axis of the document.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        assert!(distance([7.0, 7.0, 0.0], [s, s, 0.0], false) < 1e-12);
        assert!((distance([7.0, -7.0, 0.0], [s, s, 0.0], false) - 7.0 * std::f64::consts::SQRT_2).abs() < 1e-12);
    }
}
