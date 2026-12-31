//! Which axes of the read position are program values: at the program start and after a machine-frame move the reader's value is an assumed reference position, not a program coordinate. Also whether an unknown Z is the machine's reference height.
//! Provenance: clean-room, from RS-274/NGC (NISTIR 6556) G28/G30 reference return and G53 machine coordinates, and ISO 6983 word syntax; CamCraft's own read-back contract (plan of #5761).

use super::trace::{machine_frame_words, reference_return_words, ReadMove};
use super::trace_klartext::{klartext_machine_frame, klartext_written_axes};

const AXES: [char; 3] = ['X', 'Y', 'Z'];

/// The known axes of the read position, stepped over every source line.
///
/// At the program start an axis is unknown until a line writes it. A machine-frame move makes the
/// axes it names unknown (all of them when it names none, as a bare `G28`). A line that reads no
/// move (it writes the position the tool is at) still states its axes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Known {
    axes: [bool; 3],
    /// An unknown Z is the machine's reference height: at the program start, after a `G28`/`G30`
    /// return of Z, and after a `G53` move to a Z at or above 0. A `G53` move to a Z below 0 leaves
    /// a height that read-back cannot know.
    z_reference: bool,
    /// Some line of the program has stated Z (a Z word, or a bare reference return).
    z_stated: bool,
    /// The last 1-based line stepped over.
    done: usize,
    /// The source is HEIDENHAIN Klartext: its words are read by `trace_klartext`.
    klartext: bool,
}

impl Known {
    /// The known axes at the program start, for a program read by the RS-274 reader or (`klartext`)
    /// by the Klartext reader.
    pub fn new(klartext: bool) -> Self {
        Known { axes: [false; 3], z_reference: true, z_stated: false, done: 0, klartext }
    }
}

/// The known axes around one read move, and the axes its line writes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    pub before: [bool; 3],
    pub after: [bool; 3],
    pub written: [bool; 3],
    /// After the move, an unknown Z is the machine's reference height.
    pub z_reference: bool,
    /// Some line up to this move has stated Z.
    pub z_stated: bool,
    /// The line of a machine-frame move in this step that left a Z read-back cannot know.
    pub z_lost: Option<usize>,
}

impl Known {
    /// Step over read move `r`: first over the lines since the last step that read no move, then over
    /// the move itself (a `G28`/`G30` line is read as a work-frame leg and a machine-frame move).
    pub fn step(&mut self, r: &ReadMove, lines: &[&str]) -> Step {
        let mut z_lost = None;
        for line in self.done.saturating_add(1)..r.line {
            let src = src_line(lines, line);
            let machine = if self.klartext { klartext_machine_frame(src) } else { machine_frame_words(src) };
            if self.apply(src, machine) {
                z_lost = Some(line);
            }
        }
        self.done = self.done.max(r.line);
        let src = src_line(lines, r.line);
        let before = self.axes;
        if self.apply(src, r.machine_frame) {
            z_lost = Some(r.line);
        }
        let written = self.written(src);
        Step { before, after: self.axes, written, z_reference: self.z_reference, z_stated: self.z_stated, z_lost }
    }

    /// Apply one line; true when a machine-frame move leaves a Z read-back cannot know.
    fn apply(&mut self, src: &str, machine_frame: bool) -> bool {
        let written = self.written(src);
        if machine_frame && self.klartext {
            // `M140 MB MAX`: Z goes to the end of its traverse range, the machine's reference height.
            if let Some(z) = self.axes.get_mut(2) {
                *z = false;
            }
            self.z_stated = true;
            self.z_reference = true;
            return false;
        }
        if machine_frame {
            let any = written.iter().any(|w| *w);
            for (k, w) in self.axes.iter_mut().zip(written) {
                if w || !any {
                    *k = false;
                }
            }
            if written[2] || !any {
                self.z_stated = true;
                self.z_reference = reference_return_words(src) || z_word(src).is_some_and(|z| z >= 0.0);
                return !self.z_reference;
            }
        } else {
            for (k, w) in self.axes.iter_mut().zip(written) {
                *k |= w;
            }
            self.z_stated |= written[2];
        }
        false
    }
}

impl Known {
    /// The axes the source line states, read by the reader of the program.
    fn written(&self, src: &str) -> [bool; 3] {
        if self.klartext { klartext_written_axes(src) } else { written_axes(src) }
    }
}

/// The source line of 1-based `line`, or an empty text.
pub(crate) fn src_line<'a>(lines: &[&'a str], line: usize) -> &'a str {
    line.checked_sub(1).and_then(|i| lines.get(i)).copied().unwrap_or("")
}

/// The code of a source line without comments (`( ... )` and the rest after `;`), as characters.
fn code_chars(src: &str) -> impl Iterator<Item = char> + '_ {
    let mut depth = 0usize;
    let mut ended = false;
    src.chars().filter(move |&c| {
        if ended {
            return false;
        }
        match c {
            ';' if depth == 0 => {
                ended = true;
                false
            }
            '(' => {
                depth = depth.saturating_add(1);
                false
            }
            ')' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        }
    })
}

/// The X, Y and Z words of a source line, comments left out.
fn written_axes(src: &str) -> [bool; 3] {
    let mut out = [false; 3];
    for c in code_chars(src) {
        if let Some(slot) = AXES.iter().position(|l| l.eq_ignore_ascii_case(&c)).and_then(|a| out.get_mut(a)) {
            *slot = true;
        }
    }
    out
}

/// The value of the first `Z` word of a source line, comments left out.
fn z_word(src: &str) -> Option<f64> {
    axis_word(src, 2)
}

/// The value of the first word of axis `a` (0 X, 1 Y, 2 Z) of a source line, comments left out.
pub(crate) fn axis_word(src: &str, a: usize) -> Option<f64> {
    let letter = *AXES.get(a)?;
    let code: String = code_chars(src).filter(|c| !c.is_whitespace()).collect();
    let at = code.find(|c: char| c.eq_ignore_ascii_case(&letter))?;
    let rest = code.get(at.saturating_add(1)..)?;
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(rest.len());
    rest.get(..end)?.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_skip_comments() {
        assert_eq!(written_axes("G00 X1. (Z COMMENT) ; Y2"), [true, false, false]);
        assert_eq!(z_word("G53 G00 Z-1.5 (Z9)"), Some(-1.5));
        assert_eq!(z_word("G53 G00 Z0."), Some(0.0));
        assert_eq!(z_word("G53 G00 X0. (Z5)"), None);
    }
}
