//! The tool length compensation of `camcraft-sim check` (#9518). Each check reads a Z of the
//! program as the place of the tip. That is true while the `G43 H<n>` of the called tool is
//! active. It is true also after `G28`, `G30` and `G53`, which state the gauge line (`gauge`).
//!
//! A called tool that goes to another Z with the compensation off, or with the H of another
//! number, is named here by NC line as not judged. The control does not add the length of
//! that tool there, and the run does not know where the tip is. A machine that sets the
//! length with no word of the program is stated (`--length-comp machine`): then such a Z is
//! the place of the tip, and a note says so.
//!
//! Provenance: RS-274/NGC (NISTIR 6556) for `G43`, `G49` and the H word: the H number does
//! not have to be the number of the tool, and H0 is the register with no length. Which
//! posts write no `G43 H` is from our own `assets/posts`.

use super::frames::unturned;
use super::program::{Program, Section};
use super::report::Report;

const CHECK: &str = "tool length";

/// The most runs of lines that are named one by one. The rest is named in one finding.
const SHOWN: usize = 8;

/// The dialects whose posts write no `G43 H`: the machine sets the tool length.
const MACHINE_DIALECTS: [&str; 3] = ["grblhal", "tinyg", "carvera"];

/// How the machine gets the length of a tool (`--length-comp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthComp {
    /// The program turns the compensation on with `G43 H<n>`: the control has a tool table.
    Program,
    /// The machine sets the length with no word of the program: a tool setter, a sender that
    /// measures each tool, or a work Z that is set with each tool.
    Machine,
}

impl LengthComp {
    /// The value of `--length-comp`.
    ///
    /// # Errors
    /// A word that is not `program` or `machine`.
    pub fn from_name(name: &str) -> Result<Self, String> {
        match name.trim() {
            "program" => Ok(Self::Program),
            "machine" => Ok(Self::Machine),
            other => Err(format!("--length-comp needs program or machine, not {other:?}")),
        }
    }

    /// The reading of a dialect with no `--length-comp`.
    #[must_use]
    pub fn of_dialect(dialect: &str) -> Self {
        if MACHINE_DIALECTS.contains(&dialect) { Self::Machine } else { Self::Program }
    }
}

/// The compensation that is active for the called tool of a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comp {
    /// `G43 H<n>` with the number of the tool.
    Own,
    Off,
    /// `G43 H<n>` with another number.
    Other(u32),
}

/// The called tool of `s` and its compensation. `None`: no tool is called.
fn comp_of(s: &Section) -> Option<(u32, Comp)> {
    let tool = s.tool?;
    let comp = match s.length_offset {
        // H0 holds no length: `G43 H0` adds nothing.
        None | Some(0) => Comp::Off,
        Some(h) if h == tool => Comp::Own,
        Some(h) => Comp::Other(h),
    };
    Some((tool, comp))
}

/// The NC lines of `s` that send the tool to a Z of the program: the line has a Z word or the Z
/// slide moves, and the end is not a place of the gauge line, which needs no compensation.
/// The two ends of a move are sufficient for an arc in a vertical plane (`G18`, `G19`) also.
/// The reader splits such an arc at the top and at the bottom of its circle
/// (`PathBuilder::push_arc_in`), and each piece has the line of the block.
fn z_lines(s: &Section) -> impl Iterator<Item = usize> + '_ {
    s.moves.iter().zip(&s.gauge).zip(&s.z_word).zip(&s.lines).filter_map(|(((mv, gauge), word), line)| {
        // At an A index the moves are in the part frame, where Z is not the Z of the slide.
        let at = unturned(mv);
        (!gauge[1] && (*word || at.from.z != at.to.z)).then_some(*line)
    })
}

/// One tool with one compensation that is not its own, and the lines that send it to a Z.
struct Run {
    tool: u32,
    comp: Comp,
    first: usize,
    last: usize,
}

/// `line 8` or `lines 8-12`: the form that the report reads the lines of a finding from.
fn span(first: usize, last: usize) -> String {
    if first == last { format!("line {first}") } else { format!("lines {first}-{last}") }
}

impl Run {
    fn finding(&self) -> String {
        let (lines, t) = (span(self.first, self.last), self.tool);
        match self.comp {
            Comp::Other(h) => format!(
                "{lines}: T{t} goes to a Z of the program with G43 H{h} active: the run does not know the length that the register H{h} holds, \
                 and it reads the Z as the place of the tip of T{t}"
            ),
            _ => format!(
                "{lines}: T{t} goes to a Z of the program with the tool length compensation off (no G43 H{t} is active): the control does not add \
                 the length of the tool there, and the run reads the Z as the place of the tip (--length-comp machine states a machine that sets the length with no G43 H)"
            ),
        }
    }
}

/// The runs of `program`, in order. The sections of one tool with one compensation that follow
/// each other are one run: a spindle word or a work offset between them does not start a new one.
fn runs(program: &Program) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    // The tool and the compensation of the section before, and whether a run is open for them.
    let (mut before, mut open) = (None, false);
    for s in &program.sections {
        let now = comp_of(s);
        if now != before {
            (before, open) = (now, false);
        }
        let Some((tool, comp)) = now.filter(|(_, c)| *c != Comp::Own) else { continue };
        for line in z_lines(s) {
            match out.last_mut().filter(|_| open) {
                // A subprogram can put a later move on an earlier line.
                Some(run) => (run.first, run.last) = (run.first.min(line), run.last.max(line)),
                None => {
                    out.push(Run { tool, comp, first: line, last: line });
                    open = true;
                }
            }
        }
    }
    out
}

/// Name each run of lines where the Z of a called tool is not known to be the place of its tip.
/// `stated` is `--length-comp`. With none, `dialect` gives the reading.
pub fn check(program: &Program, stated: Option<LengthComp>, dialect: &str, report: &mut Report) {
    let mut runs = runs(program);
    if stated.unwrap_or_else(|| LengthComp::of_dialect(dialect)) == LengthComp::Machine {
        if let Some(run) = runs.iter().find(|run| run.comp == Comp::Off) {
            let source = match stated {
                Some(_) => "--length-comp machine".to_owned(),
                None => format!("the default of the {dialect} dialect; --length-comp program states a tool table"),
            };
            report.note(&format!(
                "tool length: the machine sets the length of each tool ({source}): a Z with no G43 H active is read as the place of the tip, from line {} on",
                run.first
            ));
        }
        runs.retain(|run| run.comp != Comp::Off);
    }
    for run in runs.iter().take(SHOWN) {
        report.not_judged(CHECK, &run.finding());
    }
    let more = runs.iter().skip(SHOWN);
    if let (Some(first), Some(last)) = (more.clone().map(|run| run.first).min(), more.clone().map(|run| run.last).max()) {
        let n = more.count();
        let runs_of = if n == 1 { "run" } else { "runs" };
        report.not_judged(CHECK, &format!("{}: {n} more {runs_of} of lines of this kind (the compensation off, or the H of another number)", span(first, last)));
    }
}
