//! The trace of a parsed program: for each read move its line, its section and two flags (machine-frame rapid, unknown start), and the program's unit word.
//! Provenance: clean-room, from RS-274/NGC (NISTIR 6556) and ISO 6983 word syntax: G28/G30 reference return, G53 machine coordinates, G20/G21 units.

use camcraft_cl::cl::{Move, MoveKind};

use camcraft_geometry::geometry::units::MM_PER_INCH;

use super::flatten::Unit;
use super::known::axis_word;
use crate::types::ParsedProgram;

/// One read move, without a copy of the move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReadMove {
    pub sec: usize,
    pub idx: usize,
    /// 1-based program line.
    pub line: usize,
    /// A rapid on a line with a whole `G28`, `G30` or `G53` word: judged by no rule.
    pub machine_frame: bool,
    /// The first move of the program, or the move after a machine-frame rapid: judged at its end only.
    pub start_unknown: bool,
    /// The motion-group G word in force on the move's line, as `motion_code` gives it; 0 = none.
    pub motion: u16,
}

pub(crate) struct Trace {
    pub moves: Vec<ReadMove>,
    /// The first `G20` or `G21` word of the program and its 1-based line.
    pub unit: Option<(Unit, usize)>,
    /// The program is HEIDENHAIN Klartext: its source lines are read by `trace_klartext`.
    pub klartext: bool,
}

impl Trace {
    pub fn mv<'p>(&self, prog: &'p ParsedProgram, r: &ReadMove) -> Option<&'p Move> {
        prog.sections.get(r.sec).and_then(|s| s.toolpath.moves.get(r.idx))
    }

    /// The read move cuts: it is not a rapid and not a machine-frame move.
    pub fn cuts(&self, prog: &ParsedProgram, r: &ReadMove) -> bool {
        !r.machine_frame && self.mv(prog, r).is_some_and(|m| m.kind != MoveKind::Rapid)
    }
}

/// The trace of `prog`, whose source text is split into `lines` (index 0 is line 1).
pub(crate) fn trace(prog: &ParsedProgram, lines: &[&str]) -> Trace {
    let mut moves = Vec::new();
    let mut after_machine = true;
    // One forward pass over the lines keeps the modal motion word (moves come in line order).
    let mut scanned = 0usize;
    let mut motion = 0u16;
    for (sec, s) in prog.sections.iter().enumerate() {
        for (idx, m) in s.toolpath.moves.iter().enumerate() {
            let line = s.move_lines.get(idx).copied().unwrap_or(0);
            while scanned < line.min(lines.len()) {
                if let Some(code) = lines.get(scanned).and_then(|l| last_motion_word(l)) {
                    motion = code;
                }
                scanned = scanned.saturating_add(1);
            }
            let src = line.checked_sub(1).and_then(|i| lines.get(i)).copied().unwrap_or("");
            let machine_frame = m.kind == MoveKind::Rapid && machine_frame_words(src);
            moves.push(ReadMove { sec, idx, line, machine_frame, start_unknown: after_machine, motion });
            after_machine = machine_frame;
        }
    }
    let unit = lines.iter().enumerate().find_map(|(i, l)| {
        let code = without_comments(l);
        if has_whole_g(&code, 21) {
            Some((Unit::Millimeters, i.saturating_add(1)))
        } else if has_whole_g(&code, 20) {
            Some((Unit::Inches, i.saturating_add(1)))
        } else {
            None
        }
    });
    let scale = match unit {
        Some((Unit::Inches, _)) => MM_PER_INCH,
        _ => 1.0,
    };
    intermediate_legs(&mut moves, prog, lines, scale);
    Trace { moves, unit, klartext: false }
}

/// A `G28`/`G30` line goes first to its intermediate point, a work-frame position named by the
/// line's own axis words, and then to the reference (#5763). The leg to the intermediate point is
/// judged as an ordinary rapid; only the leg to the reference is a machine-frame rapid. The reader
/// leaves out a leg of length 0, so the leg of a line read as one move is found from the words: it
/// is the leg to the intermediate point when that point is not where the move starts (in G90 the
/// named values, in G91 the start plus them). The start flags follow the change.
fn intermediate_legs(moves: &mut [ReadMove], prog: &ParsedProgram, lines: &[&str], scale: f64) {
    let mut incremental = false;
    let mut scanned = 0usize;
    for i in 0..moves.len() {
        let Some(here) = moves.get(i).copied() else { continue };
        while scanned < here.line.min(lines.len()) {
            let code = without_comments(lines.get(scanned).copied().unwrap_or(""));
            if has_whole_g(&code, 91) {
                incremental = true;
            } else if has_whole_g(&code, 90) {
                incremental = false;
            }
            scanned = scanned.saturating_add(1);
        }
        let src = here.line.checked_sub(1).and_then(|k| lines.get(k)).copied().unwrap_or("");
        if !here.machine_frame || !reference_return_words(src) {
            continue;
        }
        let same = |j: Option<usize>| j.and_then(|j| moves.get(j)).is_some_and(|m| m.line == here.line);
        let to_intermediate = if same(i.checked_add(1)) {
            true
        } else if same(i.checked_sub(1)) {
            false
        } else {
            let start = prog.sections.get(here.sec).and_then(|s| s.toolpath.moves.get(here.idx)).map(|m| m.from);
            start.is_some_and(|p| {
                let from = [p.x, p.y, p.z];
                (0..3).any(|a| {
                    axis_word(src, a).is_some_and(|v| {
                        let target = if incremental { from[a] + v * scale } else { v * scale };
                        (target - from[a]).abs() > 1e-6
                    })
                })
            })
        };
        if to_intermediate && let Some(m) = moves.get_mut(i) {
            m.machine_frame = false;
        }
    }
    let mut after_machine = true;
    for m in moves.iter_mut() {
        m.start_unknown = after_machine;
        after_machine = m.machine_frame;
    }
}

/// The source line, with its comments removed, has a whole `G28` or `G30` word (a reference return).
pub(crate) fn reference_return_words(source_line: &str) -> bool {
    let code = without_comments(source_line);
    has_whole_g(&code, 28) || has_whole_g(&code, 30)
}

/// The source line, with its comments removed, has a whole `G28`, `G30` or `G53` word.
/// A word is whole when the next character is not a digit and not a decimal point:
/// `G53` is not `G530`, `G28` is not `G28.1`, and `G053` is `G53`.
#[must_use]
pub fn machine_frame_words(source_line: &str) -> bool {
    let code = without_comments(source_line);
    [28, 30, 53].iter().any(|&n| has_whole_g(&code, n))
}

/// The code of a G word: `10 * major + first decimal digit`, plus one (`G81` is 811, `G84.2` is 843,
/// `G0` is 1). 0 means no word.
pub(crate) const fn motion_code(major: u16, minor: u16) -> u16 {
    major.saturating_mul(10).saturating_add(minor).saturating_add(1)
}

/// The text of a motion code, for a message (`843` gives `"G84.2"`, a Klartext cycle code
/// `"CYCL DEF 200"`).
pub(crate) fn motion_name(code: u16) -> String {
    if let Some(n) = super::trace_klartext::klartext_cycle_of(code) {
        return format!("CYCL DEF {n}");
    }
    let v = code.saturating_sub(1);
    if v.is_multiple_of(10) { format!("G{}", v / 10) } else { format!("G{}.{}", v / 10, v % 10) }
}

/// The motion-group words (RS-274/NGC group 1 and the canned cycles).
const MOTION: [(u16, u16); 25] = [
    (0, 0), (1, 0), (2, 0), (3, 0), (33, 0), (33, 1), (38, 2), (38, 3), (38, 4), (38, 5), (73, 0), (74, 0),
    (76, 0), (80, 0), (81, 0), (82, 0), (83, 0), (84, 0), (84, 2), (84, 3), (85, 0), (86, 0), (87, 0), (88, 0),
    (89, 0),
];

/// The last motion-group G word of one source line, comments skipped, without allocating.
fn last_motion_word(line: &str) -> Option<u16> {
    let b = line.as_bytes();
    let (mut i, mut depth, mut found) = (0usize, 0usize, None);
    while i < b.len() {
        let c = b[i];
        if c == b';' && depth == 0 {
            break;
        }
        if c == b'(' {
            depth = depth.saturating_add(1);
        } else if c == b')' {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && c.eq_ignore_ascii_case(&b'G') {
            let (mut major, mut minor, mut digits) = (0u16, 0u16, 0usize);
            let mut j = i + 1;
            while j < b.len() && b[j].is_ascii_digit() {
                major = major.saturating_mul(10).saturating_add(u16::from(b[j] - b'0'));
                digits = digits.saturating_add(1);
                j += 1;
            }
            if j < b.len() && b[j] == b'.' {
                j += 1;
                if j < b.len() && b[j].is_ascii_digit() {
                    minor = u16::from(b[j] - b'0');
                }
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if digits > 0 && MOTION.contains(&(major, minor)) {
                found = Some(motion_code(major, minor));
            }
            i = j;
            continue;
        }
        i += 1;
    }
    found
}

/// The line without `( ... )` comments and without the rest after `;`.
fn without_comments(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut depth = 0usize;
    for c in line.chars() {
        match c {
            ';' if depth == 0 => break,
            '(' => depth = depth.saturating_add(1),
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// `code` has the whole word `G<n>` (leading zeros allowed).
fn has_whole_g(code: &str, n: u32) -> bool {
    let b = code.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].eq_ignore_ascii_case(&b'G') {
            let start = i + 1;
            let mut end = start;
            while end < b.len() && b[end].is_ascii_digit() {
                end += 1;
            }
            let whole = end > start && b.get(end) != Some(&b'.');
            if whole && code.get(start..end).and_then(|d| d.parse::<u32>().ok()) == Some(n) {
                return true;
            }
            i = end.max(start);
        } else {
            i += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_are_not_words() {
        assert!(!machine_frame_words("G00 X0 (G53 IN A COMMENT)"));
        assert!(!machine_frame_words("G00 X0 ; G28"));
        assert!(machine_frame_words("g0 g053 z0"));
    }

    #[test]
    fn the_last_motion_word_of_a_line() {
        assert_eq!(last_motion_word("G99 G081 X1 Z-1 R0 F50"), Some(motion_code(81, 0)));
        assert_eq!(last_motion_word("G00 X0 (G81)"), Some(motion_code(0, 0)));
        assert_eq!(last_motion_word("G84.2 X1 ; G01"), Some(motion_code(84, 2)));
        assert_eq!(last_motion_word("G21 G90 X2"), None);
        assert_eq!(motion_name(motion_code(84, 2)), "G84.2");
        assert_eq!(motion_name(motion_code(81, 0)), "G81");
    }
}
