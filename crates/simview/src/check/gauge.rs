//! The gauge line of `camcraft-sim check` (#9060): the whole length of each
//! tool, and the moves that state where the gauge line goes, not the tip.
//!
//! A program with the tool length compensation on (`G43`) states tip
//! positions. The Z slide carries the gauge line, one tool length over the
//! tip. `G28`, `G30` and `G53` are the exception: they state the gauge line
//! (the compensation does not act on them). The reader has one point and
//! marks the ends whose Z is such a place, so [`settle`] puts the tip of such a move one length under what it states.
//! After it, each check has one rule: the gauge line is the tip plus the
//! length of the tool.
//!
//! The run reads a program as if the compensation is on at each move. Where it is not on
//! for the called tool, `length` names the lines (#9518).
//!
//! Provenance: RS-274/NGC (NISTIR 6556) for `G28`, `G30`, `G53`, `G90` and
//! `G91`; the length is the flute + shank + holder stack of #5903.

use std::collections::BTreeMap;

use camcraft_sim::cl::{ArcPlane, Move};

use super::args::ToolSpec;
use super::frames::unturned;
use super::program::Program;

/// What a finding says of a tool whose length is not known.
const NO_LENGTH: &str = "the T map states no whole length (flute=, holder=): the height of the spindle over the tip is not known";

/// Why the height of the spindle over the tip of `tool` is not known.
#[must_use]
pub fn unknown(tool: Option<u32>) -> String {
    match tool {
        Some(_) => format!("{}: {NO_LENGTH}", name(tool)),
        None => "no tool is called before these lines (no T word): the height of the spindle over the tip is not known".to_owned(),
    }
}

/// The name of the tool of a section.
#[must_use]
pub fn name(tool: Option<u32>) -> String {
    tool.map_or_else(|| "(no T word)".to_owned(), |n| format!("T{n}"))
}

/// The whole length (flute + shank + holder, mm) of a tool from the T map,
/// the stack that the fixture law reads; `None` for a tool that the map
/// does not state with a flute and a holder.
#[must_use]
pub fn length(tool: Option<u32>, tools: &BTreeMap<u32, ToolSpec>) -> Option<f64> {
    let t = tools.get(&tool?)?;
    Some(t.flute? + t.shank.map_or(0.0, |s| s.1) + t.holder?.1)
}

/// Give each section of `program` the length of its tool, and put the tip
/// one length under each Z that states the gauge line. The G-code reader
/// marks these ends (`Section::gauge`). A section with no known length, no
/// known origin or an A index keeps its moves as they are.
pub fn settle(program: &mut Program, tools: &BTreeMap<u32, ToolSpec>) {
    for s in &mut program.sections {
        s.length = length(s.tool, tools);
        let Some(down) = s.length.filter(|_| s.origin.is_some() && s.index_a.is_none()) else { continue };
        for (mv, [from, to]) in s.moves.iter_mut().zip(&s.gauge) {
            if *from {
                mv.from.z -= down;
                lower_centre(mv, down);
            }
            if *to {
                mv.to.z -= down;
            }
        }
        lower_middles(&mut s.moves, &s.gauge, &s.lines, down);
    }
}

/// The middle of a helix of one turn. The reader splits a full circle into two halves and puts the
/// middle between the two Z numbers. Where only the start states the gauge line, the middle is
/// between the two tips: half a length lower (#9309).
fn lower_middles(moves: &mut [Move], gauge: &[[bool; 2]], lines: &[usize], down: f64) {
    for i in 1..moves.len().min(gauge.len()).min(lines.len()) {
        let (before, rest) = moves.split_at_mut(i);
        let (Some(a), Some(b)) = (before.last_mut(), rest.first_mut()) else { continue };
        if gauge[i - 1] == [true, false] && gauge[i] == [false, false] && lines[i - 1] == lines[i] && halves(a, b, down) {
            a.to.z -= down / 2.0;
            b.from.z -= down / 2.0;
        }
    }
}

/// Whether `a` and `b` are the two halves of one circle in XY: one centre and one direction, with
/// the middle between the two stated heights (`a` starts `down` under its own). Cutter
/// compensation can trim the two outer ends, so they do not have to meet.
fn halves(a: &Move, b: &Move, down: f64) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() <= 1e-6;
    let (Some(p), Some(q)) = (&a.arc, &b.arc) else { return false };
    p.plane == ArcPlane::Xy && q.plane == ArcPlane::Xy && p.ccw == q.ccw && near(p.center.x, q.center.x) && near(p.center.y, q.center.y) && near(a.to.z, (a.from.z + down + b.to.z) / 2.0)
}

/// The centre of a G18 or G19 arc goes with its start: the program states it from there. The
/// second number of the centre is Z in these two planes.
fn lower_centre(mv: &mut Move, down: f64) {
    if let Some(arc) = mv.arc.as_mut().filter(|a| a.plane != ArcPlane::Xy) {
        arc.center.y -= down;
    }
}

/// The NC lines whose moves end with the spindle nose at a new Z that a reference move states, in
/// order. A move along X and Y at that height, also with another tool or in another work offset,
/// names no line. The first move of the program has no start of its own, so it counts as new.
#[must_use]
pub fn stated_lines(program: &Program) -> Vec<usize> {
    let mut out = Vec::new();
    let mut first = true;
    for s in &program.sections {
        for (((mv, [from, to]), line), skip) in s.moves.iter().zip(&s.gauge).zip(&s.lines).zip(&s.skip) {
            // At an A index the moves are in the part frame, where Z is not the Z of the slide.
            let at = unturned(mv);
            let new = first || !from || at.from.z != at.to.z;
            first = false;
            if *to && new && !skip {
                out.push(*line);
            }
        }
    }
    out.dedup();
    out
}
