//! Passive M codes (#4723): caller-listed machine M codes that move no axis, kept as events at their line.
//! Provenance: M-word rules of RS-274/NGC (NISTIR 6556) and ISO 6983; the option and its refusals are CamCraft's own design.

use crate::block::DecodedBlock;
use crate::interp::Interpreter;
use crate::lexer::CodeNum;
use crate::types::{GcodeError, ParseOptions, PassiveMEvent};

/// The M codes that `block_codes::apply_m` reads itself, with what each one does.
const READ_M_CODES: [(u16, &str); 13] = [
    (0, "program stop"),
    (1, "optional stop"),
    (2, "program end"),
    (3, "spindle clockwise"),
    (4, "spindle counterclockwise"),
    (5, "spindle stop"),
    (6, "tool change"),
    (7, "mist coolant"),
    (8, "flood coolant"),
    (9, "coolant off"),
    (30, "program end and rewind"),
    (88, "through-spindle coolant on"),
    (89, "through-spindle coolant off"),
];

/// The subprogram codes that `block_codes::apply_m` refuses by name.
const SUBPROGRAM_M_CODES: [u16; 2] = [98, 99];

/// Refuse a listed passive code that the parser reads itself, or a subprogram code.
pub fn check_passive_m(options: &ParseOptions) -> Result<(), GcodeError> {
    for (i, &code) in options.passive_m.iter().enumerate() {
        let message = if let Some((_, what)) = READ_M_CODES.iter().find(|(c, _)| *c == code) {
            format!("M{code} ({what}) is read by the parser; it cannot be passive")
        } else if SUBPROGRAM_M_CODES.contains(&code) {
            format!("M{code} is a subprogram code; the parser does not run subprograms, so it cannot be passive")
        } else {
            continue;
        };
        return Err(GcodeError::InvalidOptions {
            field: format!("passive_m[{i}]"),
            message,
        });
    }
    Ok(())
}

/// Keep a listed passive code on the block, or refuse an M code that the parser does not know.
pub fn apply_passive_m(
    line: usize,
    b: &mut DecodedBlock,
    c: &CodeNum,
    passive: &[u16],
) -> Result<(), GcodeError> {
    let listed = u16::try_from(c.major)
        .ok()
        .filter(|m| c.minor.is_none() && passive.contains(m));
    let Some(code) = listed else {
        return Err(GcodeError::UnsupportedCode {
            line,
            code: c.label('M'),
            reason: "M-code is not known in 3-axis ISO mode; if it moves no axis, \
                     add it to the passive_m parse option (--passive-m)"
                .to_string(),
        });
    };
    if b.passive_m.contains(&code) {
        return Err(GcodeError::InvalidModal {
            line,
            message: format!("duplicate M{code} on block"),
        });
    }
    b.passive_m.push(code);
    Ok(())
}

impl Interpreter<'_> {
    /// Keep each listed passive M code of the block as an event. It moves nothing. Refused while cutter
    /// compensation holds moves ([`Self::refuse_while_held`]).
    pub(crate) fn record_passive_m(&mut self, b: &DecodedBlock) -> Result<(), GcodeError> {
        if let Some(m) = b.passive_m.first() {
            self.refuse_while_held(b.line, &format!("a passive M code (M{m})"))?;
        }
        let after_move = self.current.builder.moves_len().checked_sub(1);
        for &code in &b.passive_m {
            self.passive_m.push(PassiveMEvent {
                line: b.line,
                code,
                section: self.current.index,
                after_move,
            });
        }
        Ok(())
    }
}
