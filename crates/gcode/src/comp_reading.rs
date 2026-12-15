//! The stated reading of the `D` register for a simulated program (#4784): the caller says
//! what the control's register holds, and the cutter radii that `G41`/`G42` read follow from
//! the tool radii. Provenance: control and wear compensation as the RS-274/NGC (NISTIR 6556
//! §3.5.16) and ISO 6983 `D` register is used on controls; CamCraft's own decision
//! (`docs/decisions/4784-stated-d-reading.md`).
//!
//! The parser cannot know which reading a program was posted for. Control compensation (the
//! register holds the cutter radius, the program is the part contour) and wear compensation
//! (the program is already the cutter-centre path, the register holds a wear delta) cut the
//! same text a full radius apart. No reading is guessed: with none stated, the radii stay
//! unset and `G41`/`G42` are refused.

use crate::comp::CutterRadii;
use crate::types::{GcodeError, ParsedProgram};

/// What the `D` register `D<n>` of the program holds. In both readings `D<n>` belongs to `T<n>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DReading {
    /// Control compensation: `D<n>` holds the radius of `T<n>`; the program is the contour.
    Radius,
    /// Wear compensation: the program is the cutter-centre path; `D<n>` holds a wear delta of 0.
    Wear,
}

impl DReading {
    /// The reading named `radius` or `wear`, else `None`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim() {
            "radius" => Some(Self::Radius),
            "wear" => Some(Self::Wear),
            _ => None,
        }
    }

    /// The radii that `G41`/`G42` read for tools with these `(T number, radius mm)` entries:
    /// `D<n>` and the no-`D` radius of `T<n>` are the tool's radius ([`DReading::Radius`]) or
    /// 0 ([`DReading::Wear`]). A `D` number with no tool stays unset, and is refused.
    #[must_use]
    pub fn radii(self, tools: &[(u32, f64)]) -> CutterRadii {
        let table: Vec<(u32, f64)> = tools
            .iter()
            .map(|&(t, r)| (t, match self {
                Self::Radius => r,
                Self::Wear => 0.0,
            }))
            .collect();
        CutterRadii { d_registers: table.clone(), tool_radii: table }
    }
}

/// Refuse a compensated span whose radius is not the radius of its section's tool. Under
/// [`DReading::Radius`] this is a `D` word that names a different tool than the one cutting:
/// the parser offset the path by that other tool's radius.
///
/// # Errors
/// Returns [`GcodeError::CutterComp`] on the span's engage line.
pub fn check_span_tools(program: &ParsedProgram, tools: &[(u32, f64)]) -> Result<(), GcodeError> {
    for s in &program.sections {
        for span in &s.toolpath.comps {
            let line = s.move_lines.get(span.first).copied().unwrap_or_default();
            let refuse = |message: String| GcodeError::CutterComp { line, message };
            let t = s.tool_number.ok_or_else(|| refuse("a compensated contour is cut with no tool call (T word)".into()))?;
            let r = tools.iter().find(|(n, _)| *n == t).map(|(_, r)| *r).ok_or_else(|| refuse(format!("no radius is known for T{t}")))?;
            if (span.radius - r).abs() > 1e-9 {
                return Err(refuse(format!(
                    "the contour is offset by {} mm, but the cutting tool T{t} has radius {r} mm: under the stated reading D<n> holds the radius of T<n>, so the D word names a different tool",
                    span.radius
                )));
            }
        }
    }
    Ok(())
}
