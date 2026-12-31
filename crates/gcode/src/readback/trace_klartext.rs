//! The trace of a HEIDENHAIN Klartext program for read-back: the unit of `BEGIN PGM`, the `M140 MB MAX` retract as a machine-frame rapid, the cycle that a `CYCL CALL` or `M99` calls, and the axes that a path block states.
//! Provenance: clean-room, from the HEIDENHAIN iTNC 530 conversational user's manual 533 190-22 (BEGIN PGM units, M140 retract in the tool axis, CYCL DEF / CYCL CALL / M99, the L, C, CR and CT path blocks with absolute X, Y, Z and incremental IX, IY, IZ), as summarized in docs/research/heidenhain/; CamCraft's own read-back contract (plan of #5761).

use camcraft_cl::cl::MoveKind;

use super::flatten::Unit;
use super::trace::{ReadMove, Trace};
use crate::types::ParsedProgram;

/// The motion code of a Klartext cycle: the base plus the cycle number (`CYCL DEF 200` is 20_200).
/// The RS-274 motion codes stay below 1_000, so the two ranges never meet.
pub(crate) const KLARTEXT_CYCLE_BASE: u16 = 20_000;

/// The motion code of Klartext cycle `n`.
pub(crate) const fn klartext_cycle_code(n: u16) -> u16 {
    KLARTEXT_CYCLE_BASE.saturating_add(n)
}

/// The cycle number of a Klartext motion code, or `None` for an RS-274 code.
pub(crate) const fn klartext_cycle_of(code: u16) -> Option<u16> {
    if code > KLARTEXT_CYCLE_BASE { Some(code - KLARTEXT_CYCLE_BASE) } else { None }
}

/// The trace of a Klartext program `prog`, whose source text is split into `lines` (index 0 is line 1).
///
/// - A rapid on an `M140 MB MAX` line is a machine-frame rapid: it goes to the end of the traverse range
///   of the tool axis, a machine position. The Z that the reader gives it is the caller's
///   assumption, so no rule judges it, and the next move has an unknown start.
/// - A move on a `CYCL CALL` or `M99` line has the motion code of the last `CYCL DEF` of a
///   machining cycle (200, 203, 205, 206, 207); every other move has code 0 (judged by its motion
///   only).
/// - The unit is the unit word of the `BEGIN PGM` line.
pub(crate) fn trace_klartext(prog: &ParsedProgram, lines: &[&str]) -> Trace {
    let mut moves = Vec::new();
    let mut after_machine = true;
    let mut scanned = 0usize;
    let mut cycle: Option<u16> = None;
    for (sec, s) in prog.sections.iter().enumerate() {
        for (idx, m) in s.toolpath.moves.iter().enumerate() {
            let line = s.move_lines.get(idx).copied().unwrap_or(0);
            while scanned < line.min(lines.len()) {
                if let Some(n) = lines.get(scanned).and_then(|l| cycle_def(l)) {
                    cycle = Some(n);
                }
                scanned = scanned.saturating_add(1);
            }
            let src = line.checked_sub(1).and_then(|i| lines.get(i)).copied().unwrap_or("");
            let machine_frame = m.kind == MoveKind::Rapid && klartext_machine_frame(src);
            let motion = match cycle {
                Some(n) if calls_cycle(src) => klartext_cycle_code(n),
                _ => 0,
            };
            moves.push(ReadMove { sec, idx, line, machine_frame, start_unknown: after_machine, motion });
            after_machine = machine_frame;
        }
    }
    let unit = lines.iter().enumerate().find_map(|(i, l)| {
        let t = tokens(l);
        let begin = t.windows(2).any(|w| w.first() == Some(&"BEGIN") && w.get(1) == Some(&"PGM"));
        if !begin {
            return None;
        }
        match t.last() {
            Some(&"MM") => Some((Unit::Millimeters, i.saturating_add(1))),
            Some(&"INCH") => Some((Unit::Inches, i.saturating_add(1))),
            _ => None,
        }
    });
    Trace { moves, unit, klartext: true }
}

/// The words of a Klartext source line: the block number and the `;` comment left out.
pub(crate) fn tokens(src: &str) -> Vec<&str> {
    let code = src.split(';').next().unwrap_or("");
    let mut t: Vec<&str> = code.split_whitespace().collect();
    if t.first().is_some_and(|w| w.bytes().all(|c| c.is_ascii_digit())) {
        t.remove(0);
    }
    t
}

/// The machining cycles that a `CYCL CALL` or `M99` calls, as the Klartext reader reads them.
/// `CYCL DEF 247` (preset), `9.x` (dwell) and `32.x` (tolerance) are their own forms: they do
/// not replace the cycle that the next call runs.
const CALLED_CYCLES: [u16; 5] = [200, 203, 205, 206, 207];

/// The number of a `CYCL DEF n` block of a machining cycle in [`CALLED_CYCLES`].
fn cycle_def(src: &str) -> Option<u16> {
    let t = tokens(src);
    let at = t.windows(2).position(|w| w.first() == Some(&"CYCL") && w.get(1) == Some(&"DEF"))?;
    let n = t.get(at.saturating_add(2))?.parse::<u16>().ok()?;
    CALLED_CYCLES.contains(&n).then_some(n)
}

/// The line calls the active cycle: `CYCL CALL` or an `M99` word.
fn calls_cycle(src: &str) -> bool {
    let t = tokens(src);
    t.windows(2).any(|w| w.first() == Some(&"CYCL") && w.get(1) == Some(&"CALL")) || t.contains(&"M99")
}

/// The line has `M140 MB MAX`: a retract to the end of the tool-axis traverse range. `M140 MB <d>`
/// retracts by a stated distance in the work frame and is an ordinary rapid.
pub(crate) fn klartext_machine_frame(src: &str) -> bool {
    let t = tokens(src);
    t.windows(3).any(|w| w == ["M140", "MB", "MAX"])
}

/// The axes a Klartext line states as absolute program values: the `X`, `Y` and `Z` words of an
/// `L`, `C`, `CR` or `CT` path block. Incremental words (`IX`) and polar blocks (`LP`, `CP`) state
/// none: their end is known only from a known start or pole. Every other block (`CC`, `TOOL CALL`
/// with its tool axis `Z`, `BLK FORM`, cycle parameters) moves no axis to a stated value.
pub(crate) fn klartext_written_axes(src: &str) -> [bool; 3] {
    let t = tokens(src);
    let mut out = [false; 3];
    if !matches!(t.first(), Some(&("L" | "C" | "CR" | "CT"))) {
        return out;
    }
    for w in t.iter().skip(1) {
        let mut c = w.chars();
        let (Some(letter), Some(next)) = (c.next(), c.next()) else { continue };
        let value = next.is_ascii_digit() || matches!(next, '+' | '-' | '.' | 'Q');
        if let (true, Some(a)) = (value, ['X', 'Y', 'Z'].iter().position(|&l| l == letter))
            && let Some(slot) = out.get_mut(a)
        {
            *slot = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klartext_words_name_axes_cycles_and_retracts() {
        assert_eq!(klartext_written_axes("12 L X+10 Y-2.5 R0 FMAX"), [true, true, false]);
        assert_eq!(klartext_written_axes("13 L Z+5 R0 FMAX M99"), [false, false, true]);
        assert_eq!(klartext_written_axes("14 L M140 MB MAX"), [false, false, false]);
        assert_eq!(klartext_written_axes("15 TOOL CALL 1 Z S3000"), [false, false, false]);
        assert_eq!(klartext_written_axes("16 CC X+1 Y+2"), [false, false, false]);
        assert_eq!(klartext_written_axes("17 L IX+1 Z-1 F100 ; X+9"), [false, false, true]);
        assert_eq!(klartext_written_axes("18 CP IPA+360 IZ-1 DR+"), [false, false, false]);
        assert_eq!(cycle_def("20 CYCL DEF 200 DRILLING ~"), Some(200));
        assert_eq!(cycle_def("21 CYCL DEF 9.0 DWELL TIME"), None);
        assert_eq!(cycle_def("22 CYCL DEF 32.1 T0.01"), None);
        assert_eq!(cycle_def("22 CYCL DEF 247 DATUM SETTING ~"), None);
        assert_eq!(cycle_def("22 CYCL DEF 205 UNIVERSAL PECKING ~"), Some(205));
        assert_eq!(cycle_def("22 CYCL DEF 201 REAMING ~"), None);
        assert!(calls_cycle("23 CYCL CALL"));
        assert!(calls_cycle("24 L X+1 Y+1 R0 FMAX M99"));
        assert!(!calls_cycle("25 L X+1 ; CYCL CALL"));
        assert!(klartext_machine_frame("26 L M140 MB MAX"));
        assert!(!klartext_machine_frame("27 L Z+100 R0 FMAX ; M140 MB MAX"));
        assert!(!klartext_machine_frame("28 L M140 MB 50"));
        assert_eq!(klartext_cycle_of(klartext_cycle_code(207)), Some(207));
        assert_eq!(klartext_cycle_of(811), None);
    }
}
