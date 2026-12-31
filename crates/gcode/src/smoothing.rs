//! Corner smoothing words (#9044): `G187` of a Haas and `G5.1` of a FANUC. They move no axis; each is kept as an event, and as a path-control statement.
//! Provenance: the Haas mill G-code list (G187, group 00: P1 to P3 the smoothness, E the maximum corner rounding, alone the default); the FANUC words as `assets/posts/fanuc.cps` and `doosan-dnm.cps` write them (`G5.1 Q1 R<1-10>`, `G5.1 Q0`); the refusals are CamCraft's own design.

use camcraft_geometry::geometry::units::from_display;

use crate::domain::check_len;
use crate::interp::Interpreter;
use crate::lexer::{ParsedLine, Word};
use crate::types::{GcodeError, PathControlMode, PathToleranceEvent};

/// The corner smoothing word that a control has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SmoothingWord {
    /// No word is read: `G187` and `G5.1` are refused.
    #[default]
    None,
    /// `G187 P<1-3> E<max corner rounding>`, each word optional (Haas).
    G187,
    /// `G5.1 Q1 R<1-10>` (`R` optional) and `G5.1 Q0` (FANUC).
    G5p1,
}

/// One corner smoothing statement of the program, on its 1-based line. It moves no axis.
#[derive(Clone, Debug, PartialEq)]
pub struct SmoothingEvent {
    pub line: usize,
    /// The block as written, for example `G187 P3 E0.01`.
    pub block: String,
    /// The maximum corner rounding that the block states (mm). `None`: it states none, and
    /// the control uses a value that the program does not show.
    pub tolerance_mm: Option<f64>,
}

/// A smoothing block as decoded: its text and its `E` value in program units.
#[derive(Clone, Debug, PartialEq)]
pub struct SmoothingBlock {
    text: String,
    tolerance: Option<f64>,
}

/// Read `parsed` as a smoothing block of the control, or `None` when it has no such word.
///
/// The block must hold the smoothing words only: `P`, `Q` and `R` have other meanings beside a
/// motion or a cycle code, and the reader does not guess which code owns them.
pub fn smoothing_block(parsed: &ParsedLine, control: SmoothingWord) -> Result<Option<SmoothingBlock>, GcodeError> {
    let code = match control {
        SmoothingWord::None => return Ok(None),
        SmoothingWord::G187 => (187, None),
        SmoothingWord::G5p1 => (5, Some(1)),
    };
    let is_code = |w: &Word| w.letter == 'G' && w.code.as_ref().is_some_and(|c| (c.major, c.minor) == code);
    let Some(at) = parsed.words.iter().position(is_code) else { return Ok(None) };
    let text = parsed.words.iter().map(|w| w.raw.as_str()).collect::<Vec<_>>().join(" ");
    let refuse = |reason: String| GcodeError::UnsupportedCode { line: parsed.line, code: text.clone(), reason };

    let (mut p, mut q, mut r, mut e) = (None, None, None, None);
    for (i, w) in parsed.words.iter().enumerate() {
        if i == at {
            continue;
        }
        let slot = match (control, w.letter) {
            (SmoothingWord::G187, 'P') => &mut p,
            (SmoothingWord::G187, 'E') => &mut e,
            (SmoothingWord::G5p1, 'Q') => &mut q,
            (SmoothingWord::G5p1, 'R') => &mut r,
            _ => return Err(refuse(format!("{} is not read beside a corner smoothing code; write the smoothing on its own block", w.raw))),
        };
        if slot.replace(w.value).is_some() {
            return Err(refuse(format!("duplicate '{}' word on block", w.letter)));
        }
    }
    match control {
        SmoothingWord::G5p1 => check_g5p1(q, r).map_err(refuse)?,
        _ => check_g187(p, e).map_err(refuse)?,
    }
    Ok(Some(SmoothingBlock { text, tolerance: e }))
}

fn check_g187(p: Option<f64>, e: Option<f64>) -> Result<(), String> {
    if p.is_some_and(|p| ![1.0, 2.0, 3.0].contains(&p)) {
        return Err("G187 takes P1 (rough), P2 (medium) or P3 (finish)".to_owned());
    }
    if e.is_some_and(|e| e < 0.0) {
        return Err("the G187 E word (maximum corner rounding) must be non-negative".to_owned());
    }
    Ok(())
}

fn check_g5p1(q: Option<f64>, r: Option<f64>) -> Result<(), String> {
    // Q2 and Q3 are other functions: the control then fits its own curve through the points.
    let on = match q {
        Some(1.0) => true,
        Some(0.0) => false,
        Some(_) => return Err("only G5.1 Q1 and G5.1 Q0 are read; another Q can change the path itself".to_owned()),
        None => return Err("G5.1 needs a Q word (Q1 on, Q0 off)".to_owned()),
    };
    match r {
        None => Ok(()),
        Some(_) if !on => Err("the R word is only valid with G5.1 Q1".to_owned()),
        Some(r) if r.fract() == 0.0 && (1.0..=10.0).contains(&r) => Ok(()),
        Some(_) => Err("the G5.1 Q1 level is R1 to R10".to_owned()),
    }
}

impl Interpreter<'_> {
    /// Keep a smoothing block as an event and as the path-control statement from here on.
    ///
    /// Exact stop (`G61`) stays in force until the program ends it: a smoothing word does not
    /// cancel it. A `G64` after the smoothing word states its own tolerance or none.
    pub(crate) fn apply_smoothing(&mut self, line: usize, s: &SmoothingBlock) -> Result<(), GcodeError> {
        let tolerance_mm = match s.tolerance {
            // Adding zero makes `E-0` a plain zero.
            Some(e) => Some(check_len(line, "G187 E corner rounding", from_display(e, self.require_unit(line)?) + 0.0)?),
            None => None,
        };
        self.smoothing.push(SmoothingEvent { line, block: s.text.clone(), tolerance_mm });
        if self.modal.path_control != PathControlMode::ExactStop {
            self.modal.path_control = PathControlMode::Continuous { tolerance_mm };
            self.path_tolerances.push(PathToleranceEvent { line, mode: self.modal.path_control });
        }
        Ok(())
    }
}
