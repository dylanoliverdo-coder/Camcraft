//! The mechanical limits of `camcraft-sim check` (#3641): on a machine
//! file with a URDF model, each move is posed at its machine position
//! (work position + origin, with the gauge line one tool length over the
//! tip, #9060) and each driven joint must stay inside its
//! URDF `<limit>`. A move past a stop fails with its NC line; nothing is
//! clamped. With no known tool length the nose is at the tip or higher: a Z that a reference
//! move states is judged, a tip past a stop that a longer tool is only farther past fails, and
//! each other Z is not judged. A section at an A index is not judged. Each joint is driven by one program axis (its
//! value is the joint zero plus the sign times the axis), so along a move
//! it is extreme at an end or, on an arc, at a quarter point that the sweep
//! passes: those points are judged, exactly. The `.mch` travel stays the
//! program limit ("machine limits"); this is the stop of the steel. A machine with no URDF model has no
//! mechanical limit, and this check prints nothing.
//! Provenance: the limit law of research #2593 (report, never clamp);
//! the `<limit lower upper>` element of the public URDF XML
//! specification; the limit report is `MachineModel::limit_findings`;
//! the extreme points of a move are `camcraft_post::machine::move_extremes`.

use camcraft_post::machine::move_extremes;
use camcraft_sim::machine_model::{BodySource, LimitFinding};

use super::frames::span;
use super::gauge;
use super::inputs::MachineFile;
use super::program::Program;
use super::report::{Frame, Position, Report};
use super::urdf;

const CHECK: &str = "mechanical limits";

/// How far `f` is past its stop (mm or degrees).
fn excess(f: &LimitFinding) -> f64 {
    (f.lower - f.joint_value).max(f.joint_value - f.upper)
}

/// What the Z of a point says of the spindle nose.
#[derive(Clone, Copy, PartialEq)]
enum Nose {
    /// It is there.
    There,
    /// It is there or higher: the tip of a tool with no known length.
    Higher,
    /// Nothing: a quarter point of an arc between the two.
    Unknown,
}

/// Judge each move of each section whose origin is given against the
/// URDF stops of `m`.
pub fn check(program: &Program, m: Option<&MachineFile>, report: &mut Report) {
    let Some(u) = m.and_then(|m| m.urdf.as_ref()) else { return };
    let (mut judged, mut found, mut left_out) = (0usize, 0usize, false);
    for s in &program.sections {
        let Some((first, last)) = span(&s.lines, &s.skip) else { continue };
        let Some(o) = s.origin else {
            report.not_judged(CHECK, &format!("lines {first}-{last}: no machine position is given for G{} (--wcs)", 53 + s.offset));
            continue;
        };
        // The moves at an A index are in the part frame, not at machine places.
        if let Some(a) = s.index_a {
            left_out = true;
            report.not_judged(CHECK, &format!("lines {first}-{last}: the moves at A{a} are not judged"));
            continue;
        }
        // #9060: the Z slide carries the gauge line.
        let lift = s.lift();
        let o = [o[0], o[1], o[2] + lift.unwrap_or(0.0)];
        if lift.is_none() {
            left_out = true;
            report.not_judged(CHECK, &format!("lines {first}-{last}: {}; a tip that is not past the upper stop is not judged on Z", gauge::unknown(s.tool)));
        }
        for (((mv, line), skip), stated) in s.moves.iter().zip(&s.lines).zip(&s.skip).zip(&s.gauge) {
            if *skip {
                continue;
            }
            judged += 1;
            // The worst finding of the move: the extreme point farthest
            // past a stop. A chord stops short of an arc's bulge, so the
            // quarter points are read, not samples along the chords.
            let mut worst: Option<(LimitFinding, [f64; 3], Nose)> = None;
            for (i, p) in move_extremes(mv).into_iter().enumerate() {
                // The two ends come first, then the quarter points.
                let nose = match (lift, i, stated) {
                    (Some(_), ..) | (None, 0, [true, _]) | (None, 1, [_, true]) | (None, _, [true, true]) => Nose::There,
                    (None, 0 | 1, _) | (None, _, [false, false]) => Nose::Higher,
                    _ => Nose::Unknown,
                };
                let at = [p.x + o[0], p.y + o[1], p.z + o[2]];
                let pose = |at: [f64; 3]| {
                    let values: Vec<(&str, f64)> = u
                        .letters
                        .iter()
                        .map(|l| (l.as_str(), urdf::program_axis(l).and_then(|k| at.get(k).copied()).unwrap_or(0.0)))
                        .collect();
                    u.model.limit_findings(&values)
                };
                // The findings with the nose 1 mm higher show which stop is ahead of a longer tool.
                let (findings, higher) = match (pose(at), pose([at[0], at[1], at[2] + 1.0])) {
                    (Ok(f), Ok(h)) => (f, h),
                    (Err(e), _) | (_, Err(e)) => return report.not_judged(CHECK, &format!("line {line}: {e}")),
                };
                for f in findings {
                    let sure = urdf::program_axis(&f.axis) != Some(2)
                        || nose == Nose::There
                        || nose == Nose::Higher && higher.iter().any(|h| h.joint == f.joint && excess(h) > excess(&f));
                    if sure && worst.as_ref().is_none_or(|(w, ..)| excess(&f) > excess(w)) {
                        worst = Some((f, at, nose));
                    }
                }
            }
            if let Some((f, at, nose)) = worst {
                found += 1;
                let what = f.to_string();
                let what = what.strip_prefix("machine model: ").unwrap_or(&what);
                let tip = if nose == Nose::There { "" } else { ", the tip: the spindle nose is higher" };
                let what = format!("line {line}: {what} (at machine X{:.3} Y{:.3} Z{:.3}{tip})", at[0], at[1], at[2]);
                report.fail_at(CHECK, &what, Position { x: at[0], y: at[1], z: at[2], frame: Frame::Machine });
            }
        }
    }
    if judged > 0 && found == 0 && !left_out {
        report.pass(CHECK, &format!("{judged} moves: each driven joint stays inside its URDF <limit> ({})", BodySource::Urdf.judged_on()));
    }
}
