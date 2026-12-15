//! Pure-Rust RS-274/NGC and ISO 6983 3-axis milling G-code parser into `cl::Toolpath` sections, and the read-back of a posted program against the plan of its CL path.
//! Provenance: clean-room implementation from public RS-274/NGC (NISTIR 6556) and ISO 6983 standards, plus CamCraft's own CL/post contracts (`crates/cl`, `assets/posts/*.cps`).

mod arc;
mod block;
mod block_codes;
mod comp;
// #4784: the stated D reading of a simulated program.
mod comp_reading;
mod comp_offset;
mod cycle;
mod cycle_expand;
mod dialect;
mod domain;
mod error;
mod frame;
// #5091: an indexed A axis.
mod index_a;
mod interp;
mod klartext;
mod lexer;
mod motion;
mod offset_data;
mod section;
mod tooling;
mod passive_m;
pub mod readback;
pub mod types;

pub use klartext::{parse_klartext, parse_klartext_with, KlartextOptions};
pub use comp::CutterRadii;
pub use comp_reading::{check_span_tools, DReading};
pub use domain::{MAX_ABS_MM, MAX_DWELL_S, MAX_FEED_MM_MIN};
pub use types::{
    ArcCenterMode, CoolantState, CycleReturnMode, CycleType, Dialect, DistanceMode, DwellEvent, IndexedA,
    DwellUnit, FeedMode, GcodeError, IndexTurn, LineMap, ModalState, MotionMode, MoveLine, ParseOptions,
    ParsedProgram, ParsedSection, PassiveMEvent, PathControlMode, PathToleranceEvent, ProgramEnd, ReferencePositions, SpindleDir,
    StopEvent, StopKind, WorkOffset,
};

/// Parse an RS-274/NGC or ISO 6983 3-axis milling program with default options.
///
/// # Errors
/// Returns a line-numbered [`GcodeError`] if the program uses unsupported words/codes,
/// omits unit mode (`G20`/`G21`) before motion coordinates, or violates arc/cycle rules.
pub fn parse(program: &str) -> Result<ParsedProgram, GcodeError> {
    parse_with(program, &ParseOptions::default())
}

/// Parse an RS-274/NGC or ISO 6983 3-axis milling program with caller dialect and reference positions.
///
/// # Errors
/// Returns a line-numbered [`GcodeError`] on syntax, modal, unit, reference, arc, or cycle failures.
pub fn parse_with(program: &str, options: &ParseOptions) -> Result<ParsedProgram, GcodeError> {
    interp::interpret(program, options)
}

/// Parse with a cumulative move budget across all sections. Canned cycles are
/// charged by their expansion estimate before execution. Held cutter-compensation
/// moves also count while they are being buffered.
///
/// # Errors
/// Returns a line-numbered error if parsing fails or a block exceeds the move budget.
pub fn parse_with_move_limit(
    program: &str,
    options: &ParseOptions,
    max_moves: usize,
) -> Result<ParsedProgram, GcodeError> {
    interp::interpret_bounded(program, options, max_moves)
}
