//! Present cached findings that the post named, without re-running its gate.
//! Provenance: our own post engine reports and cached verify warnings (#5490).

use std::collections::HashMap;

use camcraft_app::{model, setup, verify::Warning};
use flecs_ecs::prelude::World;

pub(super) const FLUTE_FIX: &str = "Use a tool with a longer flute.";

#[derive(Clone, Debug)]
pub(super) struct Summary {
    pub(super) cause: Option<String>,
    pub(super) findings: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
struct CachedFinding<'a> {
    operation: &'a str,
    warning: Warning,
    flute: Option<Warning>,
}

const WARNING_SEPARATOR: &str = "; ";

/// Cached diagnostics can themselves contain the post's separator. Match the
/// complete text at each boundary and use the post's item count to check the
/// result. Keep the raw report if two boundaries fit or the count disagrees.
fn warning_lines<'a>(
    mut remaining: &'a str,
    count: usize,
    cache: &HashMap<String, Option<CachedFinding<'_>>>,
) -> Option<Vec<&'a str>> {
    let max_parts = cache
        .keys()
        .map(|line| line.split(WARNING_SEPARATOR).count())
        .max()
        .unwrap_or(1);
    let mut lines = Vec::new();
    loop {
        let mut boundaries = remaining
            .match_indices(WARNING_SEPARATOR)
            .map(|(index, _)| index)
            .chain([remaining.len()])
            .peekable();
        let first = *boundaries.peek()?;
        let mut matches = boundaries
            .take(max_parts)
            .filter(|&end| cache.contains_key(&remaining[..end]));
        let end = matches.next().unwrap_or(first);
        if matches.next().is_some() {
            return None;
        }
        lines.push(&remaining[..end]);
        if end == remaining.len() {
            break;
        }
        remaining = &remaining[end + WARNING_SEPARATOR.len()..];
    }
    (lines.len() == count).then_some(lines)
}

pub(super) fn from_reason(world: &World, reason: &str) -> Option<Summary> {
    let (header, warnings) = reason
        .strip_prefix("post blocked - ")?
        .split_once(" warning(s): ")?;
    let count = header
        .rsplit_once(": ")
        .map_or(header, |(_, count)| count)
        .parse::<usize>()
        .ok()?;
    let operations = setup::operation_order(world);
    let mut cache = HashMap::new();
    for (name, entity) in &operations {
        let Some(warnings) = model::with_toolpath(world, entity, |path| {
            model::operation_of(world, entity).map_or_else(
                || path.warnings.clone(),
                |op| {
                    camcraft_app::operation::first_traverse_effective_warnings(
                        world,
                        name,
                        &op,
                        &path.path,
                        &path.warnings,
                    )
                },
            )
        }) else {
            continue;
        };
        let flute = warnings.iter().find(|warning| {
            matches!(warning, Warning::FluteShort { flute_mm, depth_mm, .. }
                if flute_mm.is_finite() && *flute_mm > 0.0 && depth_mm.is_finite() && depth_mm > flute_mm)
        }).copied();
        for warning in warnings.iter().filter(|warning| warning.blocks_post()) {
            let finding = CachedFinding {
                operation: name,
                warning: *warning,
                flute,
            };
            cache
                .entry(format!("{name}: {warning}"))
                .and_modify(|existing| {
                    if *existing != Some(finding) {
                        *existing = None;
                    }
                })
                .or_insert(Some(finding));
        }
    }

    let mut rows = Vec::<Row<'_>>::new();
    let mut cause = None;
    let mut has_moves = false;
    for line in warning_lines(warnings, count, &cache)? {
        let Some(finding) = cache.get(line).copied().flatten() else {
            rows.push(Row::Raw(line));
            continue;
        };
        let Some((key, at)) = move_key(finding.warning) else {
            rows.push(Row::Raw(line));
            continue;
        };
        has_moves = true;
        if cause.is_none()
            && matches!(
                key,
                Warning::ShankHit { .. }
                    | Warning::HolderHit { .. }
                    | Warning::SweepHit { .. }
                    | Warning::ShankEnclosure { .. }
            )
            && let Some(Warning::FluteShort {
                at: first_short,
                flute_mm,
                depth_mm,
            }) = finding.flute
            && at >= first_short
        {
            cause = Some(format!(
                "{}: the {flute_mm} mm flute is too short for a cut {depth_mm} mm below the stock top.",
                finding.operation
            ));
        }
        if let Some(moves) = rows.iter_mut().find_map(|row| match row {
            Row::Moves {
                operation,
                key: other,
                moves,
                ..
            } if *operation == finding.operation && *other == key => Some(moves),
            _ => None,
        }) {
            moves.push(at);
        } else {
            rows.push(Row::Moves {
                operation: finding.operation,
                key,
                first_line: line,
                moves: vec![at],
            });
        }
    }
    has_moves.then(|| Summary {
        cause,
        findings: rows.into_iter().map(Row::label).collect(),
    })
}

enum Row<'a> {
    Raw(&'a str),
    Moves {
        operation: &'a str,
        key: Warning,
        first_line: &'a str,
        moves: Vec<usize>,
    },
}

// Compare the complete typed diagnostic with only the move index removed.
// A crossing names a pair, and unjudged rest does not locate a move.
fn move_key(mut warning: Warning) -> Option<(Warning, usize)> {
    let at = match &mut warning {
        Warning::Gouge { at }
        | Warning::StockChamferGouge { at }
        | Warning::StockDeburrGouge { at }
        | Warning::ShankHit { at, .. }
        | Warning::ShankEnclosure { at, .. }
        | Warning::HolderHit { at, .. }
        | Warning::SweepHit { at, .. }
        | Warning::RapidInStock { at }
        | Warning::RapidNotJudged { at }
        | Warning::RapidInPart { at }
        | Warning::FirstTraverseLow { at, .. }
        | Warning::FirstTraverseUnderTable { at, .. }
        | Warning::FixtureHit { at, .. }
        | Warning::NonFinite { at }
        | Warning::Envelope { at, .. }
        | Warning::AvoidHit { at, .. }
        | Warning::UndercutLift { at } => std::mem::take(at),
        _ => return None,
    };
    Some((warning, at))
}

impl Row<'_> {
    fn label(self) -> String {
        let (operation, key, first_line, mut moves) = match self {
            Self::Raw(line) => return line.to_owned(),
            Self::Moves {
                operation,
                key,
                first_line,
                moves,
            } => (operation, key, first_line, moves),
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
            format!("{operation}: shank/holder collides with {material} on {location} ({count})")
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
