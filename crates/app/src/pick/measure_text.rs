//! The Measure tool's words (#5176): one reading, or the pair between two,
//! as the plain lines the viewport panel shows and the MCP `measure` tool
//! returns - so the person and the agent read the same text. Lengths are
//! in the document's unit; each reading ends with the tolerance its body's
//! records state, or says that none is stated.
//!
//! Provenance: our own wording; no vendor material.

use flecs_ecs::prelude::World;

use super::{Frame, Measured, Reading, Tolerance, in_frame, pair, wcs_of};
use crate::units::{self, Unit};

/// Above this Z spread (mm) a face is not level: its height is a range.
const LEVEL_MM: f64 = 1e-9;

/// A length as shown (no "-0.000": a negative that rounds to zero is zero).
fn num(u: Unit, mm: f64) -> String {
    let s = units::len(mm, u, 3);
    match s.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_owned(),
        _ => s,
    }
}

fn len(u: Unit, mm: f64) -> String {
    format!("{} {}", num(u, mm), u.suffix())
}

fn xyz(u: Unit, p: [f64; 3]) -> String {
    format!("X {} Y {} Z {} {}", num(u, p[0]), num(u, p[1]), num(u, p[2]), u.suffix())
}

fn dir(v: [f64; 3]) -> String {
    format!("({:.4}, {:.4}, {:.4})", v[0], v[1], v[2])
}

fn area(u: Unit, mm2: f64) -> String {
    let a = units::to_display(units::to_display(mm2, u), u);
    format!("area {a:.3} {}", u.area_suffix())
}

/// The frame's name, as the lines say it.
#[must_use]
pub fn frame_word(frame: Frame) -> &'static str {
    match frame {
        Frame::Wcs => "WCS",
        Frame::World => "world",
    }
}

/// What a tolerance says, next to the numbers.
#[must_use]
pub fn tolerance_line(world: &World, t: Tolerance) -> String {
    match t {
        Tolerance::Mm(mm) => format!("+/- {} (mesh tolerance)", len(units::of(world), mm)),
        Tolerance::AsGiven => "reads the mesh as given (tolerance not stated)".to_owned(),
        Tolerance::Unknown => "fidelity not known - re-import the model for a stated tolerance".to_owned(),
    }
}

/// The notes on the frame itself: a WCS reading with no work offset
/// placed, and a part reading through the setup's part alignment.
#[must_use]
pub fn frame_notes(world: &World, frame: Frame) -> Vec<String> {
    let mut out = Vec::new();
    if frame == Frame::Wcs && wcs_of(world).is_none() {
        out.push(super::NO_WCS.to_owned());
    }
    if super::part_aligned(world) {
        out.push("world includes the active setup's part alignment (list_features reads the part as modelled)".to_owned());
    }
    out
}

/// A face's height line in one frame: one Z when it is level, else its
/// Z range and its centroid's Z.
fn height(u: Unit, m: &Measured) -> Option<String> {
    let (lo, hi) = m.z_range()?;
    let word = frame_word(m.frame);
    if hi - lo <= LEVEL_MM {
        return Some(format!("height Z {} ({word})", len(u, hi)));
    }
    Some(format!("Z {} to {}, centroid Z {} ({word})", num(u, lo), len(u, hi), len(u, m.anchor()[2])))
}

/// The lines of one reading `m` (read in world), shown in `frame`. A face
/// also gives its height in the other frame.
#[must_use]
pub fn lines(world: &World, frame: Frame, m: &Measured) -> Vec<String> {
    let u = units::of(world);
    let f = in_frame(world, frame, m);
    let word = frame_word(frame);
    let mut out = Vec::new();
    match &f.reading {
        Reading::Plane { normal, outward, area: a, .. } => {
            out.push(format!("{}: flat face", f.label));
            out.extend(height(u, &f));
            let other = if frame == Frame::Wcs { Frame::World } else { Frame::Wcs };
            out.extend(height(u, &in_frame(world, other, m)));
            out.push(area(u, *a));
            let side = if *outward { "" } else { " - which side is outside is not known" };
            out.push(format!("normal {} ({word}){side}", dir(*normal)));
        }
        Reading::Wall { centre, axis, diameter, depth, area: a } => {
            out.push(format!("{}: cylinder wall", f.label));
            out.push(format!("diameter {}", len(u, *diameter)));
            out.push(format!("depth {}", len(u, *depth)));
            out.push(format!("axis {} through {} ({word})", dir(*axis), xyz(u, *centre)));
            out.push(area(u, *a));
        }
        Reading::Surface { area: a, .. } => {
            out.push(format!("{}: curved face, not one cylinder - no diameter", f.label));
            out.extend(height(u, &f));
            out.push(area(u, *a));
        }
        Reading::Circle { centre, axis, diameter, closed } => {
            let what = if *closed { "circle" } else { "arc" };
            out.push(format!("{}: {what}", f.label));
            out.push(format!("diameter {}", len(u, *diameter)));
            out.push(format!("centre {} ({word})", xyz(u, *centre)));
            out.push(format!("axis {}", dir(*axis)));
        }
        Reading::Edge { start, end, length, closed } => {
            out.push(format!("{}: edge", f.label));
            out.push(format!("length {}", len(u, *length)));
            if *closed {
                out.push(format!("closed loop through {} ({word})", xyz(u, *start)));
            } else {
                out.push(format!("from {} to {} ({word})", xyz(u, *start), xyz(u, *end)));
            }
        }
        Reading::Point { at } => {
            out.push(format!("{}: point", f.label));
            out.push(format!("{} ({word})", xyz(u, *at)));
        }
    }
    out.push(tolerance_line(world, f.tolerance));
    out
}

/// The lines between two readings (read in world), shown in `frame`.
#[must_use]
pub fn pair_lines(world: &World, frame: Frame, a: &Measured, b: &Measured) -> Vec<String> {
    let u = units::of(world);
    let p = pair(&in_frame(world, frame, a), &in_frame(world, frame, b));
    let d = p.delta;
    let mut out = vec![
        format!(
            "dX {} dY {} dZ {} {} ({})",
            num(u, d[0]),
            num(u, d[1]),
            num(u, d[2]),
            u.suffix(),
            frame_word(frame)
        ),
        format!("distance {}", len(u, p.distance)),
    ];
    if let Some(g) = p.gap {
        out.push(format!("gap {} (parallel faces)", len(u, g)));
    }
    out.push(tolerance_line(world, p.tolerance));
    out
}
