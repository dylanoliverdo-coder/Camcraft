//! Present the findings that held the post, without re-running its gate.
//! Provenance: our own post engine findings and verify warnings (#5490, #5859).

use camcraft_app::{model, operation, posting::Refusal, verify::Warning};
use flecs_ecs::prelude::World;

pub(super) const FLUTE_FIX: &str = "Use a tool with a longer flute.";

#[derive(Clone, Debug)]
pub(super) struct Summary {
    pub(super) cause: Option<String>,
    /// The way out of the cause: the Issues causes' remedy (UI flow), else
    /// main's flute fix.
    pub(super) ways_out: Option<String>,
    pub(super) findings: Vec<String>,
}

/// The summary of the findings that held the post (#5859): the findings are
/// data, and no text of the reason is read. `None` keeps the whole reason on
/// show: no finding names a move, or the reason already gives its warnings
/// in groups.
pub(super) fn from_refusal(world: &World, refusal: &Refusal) -> Option<Summary> {
    if refusal.lists_groups() {
        return None;
    }
    let mut rows = Vec::<Row<'_>>::new();
    let mut cause = None;
    let mut ways_out = None;
    let mut has_moves = false;
    for finding in &refusal.findings {
        let line = finding.text.as_str();
        let Some((operation, warning)) = operation::finding_of(finding) else {
            rows.push(Row::Raw(line));
            continue;
        };
        let Some((key, at)) = move_key(warning) else {
            rows.push(Row::Raw(line));
            continue;
        };
        has_moves = true;
        // #9729: a turn that a machine can make either way round has its own row and way out.
        let turn = on_a_turn(world, operation, &warning);
        if cause.is_none()
            && matches!(
                key,
                Warning::ShankHit { .. }
                    | Warning::HolderHit { .. }
                    | Warning::SweepHit { .. }
                    | Warning::ShankEnclosure { .. }
            )
            && let Some((first_short, flute_mm, depth_mm)) = short_flute(world, operation)
            && at >= first_short
        {
            cause = Some(format!(
                "{operation}: the {flute_mm} mm flute is too short for a cut {depth_mm} mm below the stock top."
            ));
            ways_out = Some(FLUTE_FIX.to_owned());
            // The UI flow's words (Issues causes): the contact is the cause,
            // the flutes a fact beside it, and the remedy its way out.
            if let Some(entity) = model::find_by_name(world, operation) {
                let flute = Warning::FluteShort { at: first_short, flute_mm, depth_mm };
                let groups = crate::egui_app::issues_card::causes::group(&[warning, flute], if turn { &[0] } else { &[] }, &crate::egui_app::issues_card::causes::Named::of(world, &entity), camcraft_app::units::of(world));
                if let Some((group, sentence)) = crate::egui_app::issues_card::causes::lead(&groups) {
                    cause = Some(format!("{operation}: {sentence}."));
                    let mut out = group.remedy.chars();
                    if let Some(first) = out.next() {
                        ways_out = Some(format!("{}{}.", first.to_uppercase(), out.as_str()));
                    }
                }
            }
        }
        if let Some(moves) = rows.iter_mut().find_map(|row| match row {
            Row::Moves {
                operation: other_operation,
                key: other,
                turn: other_turn,
                moves,
                ..
            } if *other_operation == operation && *other == key && *other_turn == turn => Some(moves),
            _ => None,
        }) {
            moves.push(at);
        } else {
            rows.push(Row::Moves {
                operation,
                key,
                turn,
                first_line: line,
                moves: vec![at],
            });
        }
    }
    let mut findings: Vec<String> = rows.into_iter().map(Row::label).collect();
    if let Some(last) = findings.last_mut() {
        last.push_str(&refusal.hint);
    }
    has_moves.then_some(Summary { cause, ways_out, findings })
}

/// Whether the finding is on a rapid that a machine can turn either way round. It is read
/// from the path of the operation that the finding names, as [`short_flute`].
fn on_a_turn(world: &World, operation: &str, warning: &Warning) -> bool {
    matches!(warning, Warning::ShankHit { part: false, .. })
        && model::find_by_name(world, operation)
            .and_then(|e| model::with_toolpath(world, &e, |tp| operation::on_a_two_way_turn(warning, &tp.path)))
            .unwrap_or(false)
}

/// The first move, the flute and the depth of the operation's flute reading.
/// It is advisory, so it is not among the findings that held the post: it is
/// read from the operation that a finding names by its key.
fn short_flute(world: &World, operation: &str) -> Option<(usize, f64, f64)> {
    let entity = model::find_by_name(world, operation)?;
    model::with_toolpath(world, &entity, |path| {
        path.warnings.iter().find_map(|warning| match *warning {
            Warning::FluteShort { at, flute_mm, depth_mm }
                if flute_mm.is_finite() && flute_mm > 0.0 && depth_mm.is_finite() && depth_mm > flute_mm =>
            {
                Some((at, flute_mm, depth_mm))
            }
            _ => None,
        })
    })?
}

enum Row<'a> {
    Raw(&'a str),
    Moves {
        operation: &'a str,
        key: Warning,
        turn: bool,
        first_line: &'a str,
        moves: Vec<usize>,
    },
}

// Compare the complete typed diagnostic with only the move index removed.
// A crossing names a pair, and unjudged rest does not locate a move.
// #6716: a ShankHit's spot and shortfall also leave the key - they name
// where the first strike landed, measurements of the finding, not its
// identity; moves of one cause group together though each names its own
// spot (the rotary law convicts nearly every move of a flute-reach graze).
fn move_key(mut warning: Warning) -> Option<(Warning, usize)> {
    let at = match &mut warning {
        Warning::Gouge { at }
        | Warning::StockChamferGouge { at }
        | Warning::StockDeburrGouge { at }
        | Warning::ThreadBreakThroughGouge { at }
        | Warning::ShankEnclosure { at, .. }
        | Warning::HolderHit { at, .. }
        | Warning::SweepHit { at, .. }
        | Warning::RapidInStock { at }
        | Warning::RapidNotJudged { at }
        | Warning::SectionUnjudged { at, .. }
        | Warning::RapidInPart { at }
        | Warning::FirstTraverseLow { at, .. }
        | Warning::FirstTraverseUnderTable { at, .. }
        | Warning::HeadTurnHit { at, .. }
        | Warning::FixtureHit { at, .. }
        | Warning::NonFinite { at }
        | Warning::Envelope { at, .. }
        | Warning::AvoidHit { at, .. }
        | Warning::TiltedRetract { at, .. }
        | Warning::NoseInStock { at, .. }
        | Warning::UndercutLift { at } => std::mem::take(at),
        Warning::ShankHit { at, point, short_mm, .. } => {
            *point = None;
            *short_mm = 0.0;
            std::mem::take(at)
        }
        _ => return None,
    };
    Some((warning, at))
}

impl Row<'_> {
    fn label(self) -> String {
        let (operation, key, turn, first_line, mut moves) = match self {
            Self::Raw(line) => return line.to_owned(),
            Self::Moves {
                operation,
                key,
                turn,
                first_line,
                moves,
            } => (operation, key, turn, first_line, moves),
        };
        if moves.len() == 1 {
            return first_line.to_owned();
        }
        let findings = moves.len();
        moves.sort_unstable();
        moves.dedup();
        let count = moves.len();
        let ranges = move_ranges(&moves);
        let plural = if count == 1 { "move" } else { "moves" };
        let count = if findings == count {
            format!("{count} {plural}")
        } else {
            format!("{count} {plural}, {findings} findings")
        };
        let location = format!("{plural} {ranges}");
        if let Warning::ShankHit { part, .. } = key {
            let material = if part {
                "the part or an island"
            } else {
                "uncut stock"
            };
            let why = if turn { format!(" - {}", operation::TWO_WAY_TURN) } else { String::new() };
            format!("{operation}: shank/holder collides with {material} on {location} ({count}){why}")
        } else {
            format!("{first_line} — {location} ({count})")
        }
    }
}

fn move_ranges(moves: &[usize]) -> String {
    let mut ranges = Vec::new();
    for run in moves.chunk_by(|a, b| a.checked_add(1) == Some(*b)) {
        let start = run[0];
        let end = run[run.len() - 1];
        ranges.push(if start == end {
            start.to_string()
        } else {
            format!("{start}-{end}")
        });
    }
    ranges.join(", ")
}

#[cfg(test)]
mod tests;
