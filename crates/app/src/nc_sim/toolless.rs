//! Rapids before the first tool call (#7190): a post's `G53 G0 Z0` retract
//! and `G30` park ahead of the first `T.. M6`.
//! Provenance: RS-274/NGC (NISTIR 6556) G53/G30 semantics; CamCraft's own NC simulator laws.
//!
//! No tool is loaded on those lines, so there is no cutter to cut or to
//! judge. A section of rapids only is not simulated; each of its lines is a
//! `RapidNotJudged` finding, so the report says so. A toolless section with a
//! feed move still refuses the program (`NcSimError::NoTool`). The machine
//! travel does not depend on a tool: a mounted machine judges each toolless
//! rapid against its strokes ([`machine_findings`]). That check does not
//! prove a stated `G53`/`G28`/`G30` machine position (see there).

use camcraft_gcode::{ParsedProgram, ParsedSection};
use flecs_ecs::prelude::World;

use super::{frame, NcFinding, NcFindingKind, NcSimError, NcSimOptions};
use crate::cl::{MoveKind, Toolpath};
use crate::machine::{Machine, MachineCheck, SourceLocation};

/// A section with moves and no tool, whose moves are all rapids.
fn rapids_only(s: &ParsedSection) -> bool {
    s.tool_number.is_none() && s.toolpath.moves.iter().all(|m| m.kind == MoveKind::Rapid)
}

/// The sections the simulator cuts: each with moves, except toolless rapids.
pub(super) fn simulated(program: &ParsedProgram) -> impl Iterator<Item = &ParsedSection> {
    program.sections.iter().filter(|s| !s.toolpath.moves.is_empty() && !rapids_only(s))
}

/// One finding for each NC line of a toolless rapid, in line order.
pub(super) fn findings(program: &ParsedProgram) -> Vec<NcFinding> {
    let mut out: Vec<NcFinding> = Vec::new();
    for s in program.sections.iter().filter(|s| !s.toolpath.moves.is_empty() && rapids_only(s)) {
        for &line in &s.move_lines {
            if out.last().is_some_and(|f| f.line == line) {
                continue;
            }
            out.push(NcFinding {
                line,
                section: s.index,
                kind: NcFindingKind::RapidNotJudged,
                message: "rapid before any tool call (T word): no tool is loaded, so stock, part and fixture contact are not judged".into(),
            });
        }
    }
    out
}

/// The machine travel of each toolless rapid, named by NC line: a stroke
/// does not depend on the tool, so a rapid that leaves it is a `Machine`
/// finding.
///
/// This is not a proof of a `G53`, `G28` or `G30` machine position (review
/// 6370189315): like the tool sections, the check judges the work-frame
/// point (its distance from the work zero, `position - frame.origin`)
/// against the stroke, not the true machine position. A wrong
/// `work_origin_machine_mm`, `g28_machine_mm` or `g30_machine_mm` is not
/// found here; only a move that the stated values place out of the stroke is.
///
/// # Errors
/// A frame refusal or a move the frame cannot place, by NC line.
pub(super) fn machine_findings(
    world: &World,
    program: &ParsedProgram,
    opts: &NcSimOptions,
    machine: &Machine,
) -> Result<Vec<NcFinding>, NcSimError> {
    let mut out = Vec::new();
    for s in program.sections.iter().filter(|s| !s.toolpath.moves.is_empty() && rapids_only(s)) {
        let first = s.move_lines.first().copied().unwrap_or(0);
        let frame = frame::section_frame(world, opts, Some(machine), program, s)
            .map_err(|e| NcSimError::Refused(format!("line {first}: {e}")))?;
        for (m, &line) in s.toolpath.moves.iter().zip(&s.move_lines) {
            let mv = frame.move_to_world(m).map_err(|e| NcSimError::Refused(format!("line {line}: {e}")))?;
            let mut c = MachineCheck::default();
            c.check_path(machine, Some(SourceLocation::NcLine(line)), &Toolpath::new(vec![mv]), frame.origin, frame.flip, true);
            out.extend(c.problems.into_iter().map(|message| NcFinding { line, section: s.index, kind: NcFindingKind::Machine, message }));
        }
    }
    Ok(out)
}
