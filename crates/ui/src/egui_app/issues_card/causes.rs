//! The causes of a refused or reviewed operation (flow design 2.7): the
//! findings of its path, grouped by cause, each group with one sentence in
//! shop words, a count, the remedy, and the field that fixes it. The Issues
//! row leads with the sentence of the first cause; its opened details list
//! each group with "Show move". The findings are the operation's own
//! (`first_traverse_entity_warnings_cached`), the ones the post hold reads,
//! and they are saved with the toolpath, so a re-opened project has the same
//! rows. This module only words them: whether a finding stops the post is
//! `Warning::blocks_post`, never a rule here.
//! Provenance: our own words over our own verify laws; no HSMWorks material.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use camcraft_app::model;
use camcraft_app::operation::{first_traverse_entity_warnings_cached, on_a_two_way_turn};
use camcraft_app::units::Unit;
use camcraft_app::verify::Warning;
use camcraft_app::world::Entity;

use crate::state::State;

#[path = "causes_way_up.rs"]
mod way_up;
#[path = "causes_words.rs"]
mod words;
use words::{BODY, FLUTES, Said, at_least, at_most, said, said_on_a_turn};
pub(crate) use words::Named;
#[cfg(test)]
use words::length;

/// The key of the clearance plane.
pub(crate) const CLEARANCE_FIELD: &str = "Clearance Z";
/// The key of the operation's Tool row, as a refusal's field key.
pub(crate) const TOOL_FIELD: &str = "Tool";
/// The key of the Stepdown row.
pub(crate) const STEPDOWN_FIELD: &str = "Stepdown";

/// The findings of one cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Group {
    /// The cause, one sentence without the operation's name and full stop.
    pub(crate) sentence: String,
    /// What the user can do about it; may be empty.
    pub(crate) remedy: Cow<'static, str>,
    /// The field of the operation page that fixes it, when it is a parameter.
    pub(crate) field: Option<&'static str>,
    pub(crate) count: usize,
    /// The move of the worst finding (the first one, when they weigh the same).
    pub(crate) first: usize,
    /// The findings stop the post.
    pub(crate) stops: bool,
    /// The cause's name (`Said::kind`).
    kind: &'static str,
}

impl Group {
    /// "on 92 moves": how many moves have the finding. `None` for a finding
    /// about the whole path, which the check writes once.
    pub(crate) fn on_moves(&self) -> Option<String> {
        match self.count {
            1 if WHOLE_PATH.contains(&self.kind) => None,
            1 => Some("on 1 move".to_owned()),
            n => Some(format!("on {n} moves")),
        }
    }

    /// Whether the cause has a move of its own that the camera can show.
    pub(crate) fn shows_move(&self) -> bool {
        has_move(self.kind)
    }

    /// One line of the opened row and of the whole reason: the cause and
    /// its count.
    pub(crate) fn line(&self) -> String {
        match self.on_moves() {
            Some(count) => format!("{}, {count}", self.sentence),
            None => self.sentence.clone(),
        }
    }
}

/// The kinds that a check writes once for the path, at the first move that
/// it concerns: "on 1 move" would be false.
const WHOLE_PATH: [&str; 11] = [
    "flute short", "envelope", "envelope rest", "envelope unjudged", "rest unjudged", "fallback adaptive", "fallback start",
    "entry advice", "entry stand-in", "entry dive", "plunge stock",
];

/// Whether a cause of this kind has a move of its own to show: a finding that
/// is written once for the whole path, and a probe search, has none.
pub(crate) fn has_move(kind: &str) -> bool {
    !WHOLE_PATH.contains(&kind) && kind != "probe search"
}

/// Two findings of one cause as one: the worse one, and for a finish that
/// misses the model the largest number of each side.
fn worst(a: &Warning, b: &Warning, heavier: bool) -> Warning {
    let mut w = if heavier { *b } else { *a };
    if let (Warning::Envelope { gouge_mm, rest_mm, .. }, Warning::Envelope { gouge_mm: ga, rest_mm: ra, .. }, Warning::Envelope { gouge_mm: gb, rest_mm: rb, .. }) = (&mut w, a, b) {
        *gouge_mm = ga.max(*gb);
        *rest_mm = ra.max(*rb);
    }
    w
}

/// The groups of `warnings`: those that stop the post first, each part in
/// the order of the first finding. A group tells its worst finding, says "up
/// to" when the others have smaller numbers, and shows the move of the worst.
/// `turns`: the places in `warnings` of those on a rapid with a turn of 180 degrees or
/// more ([`turns_of`]).
pub(crate) fn group(warnings: &[Warning], turns: &[usize], tool: &Named, unit: Unit) -> Vec<Group> {
    struct Found {
        group: Group,
        apart: String,
        weight: f64,
        worst: Warning,
    }
    // How deep the path cuts, where the check noted that it is deeper than the
    // flutes.
    let depth = warnings.iter().filter_map(|w| if let Warning::FluteShort { depth_mm, .. } = w { Some(*depth_mm) } else { None }).reduce(f64::max);
    let mut out: Vec<Found> = Vec::new();
    for (i, w) in warnings.iter().enumerate() {
        let told = if turns.binary_search(&i).is_ok() { said_on_a_turn(tool) } else { said(w, tool, depth, unit, false) };
        let Said { kind, weight, apart, sentence, remedy, field } = told;
        let at = camcraft_app::verify::kind_and_move(w).1;
        match out.iter_mut().find(|f| f.group.kind == kind && f.apart == apart) {
            Some(f) => {
                f.group.count += 1;
                f.group.stops |= w.blocks_post();
                let heavier = weight > f.weight;
                f.worst = worst(&f.worst, w, heavier);
                if heavier {
                    (f.weight, f.group.first) = (weight, at);
                }
                if f.group.sentence != sentence {
                    f.group.sentence = said(&f.worst, tool, depth, unit, true).sentence;
                }
            }
            None => {
                let group = Group { sentence, remedy, field, count: 1, first: at, stops: w.blocks_post(), kind };
                out.push(Found { group, apart, weight, worst: *w });
            }
        }
    }
    let mut out: Vec<Group> = out.into_iter().map(|f| f.group).collect();
    // The clearance has to stand over the top of the stock and under the
    // table's limit: where those two do not meet, raising or lowering alone
    // is no remedy.
    let top = warnings.iter().filter_map(|w| if let Warning::FirstTraverseLow { top_mm, .. } = w { Some(*top_mm) } else { None }).reduce(f64::max);
    let limit = warnings.iter().filter_map(|w| if let Warning::FirstTraverseUnderTable { limit_mm, .. } = w { Some(*limit_mm) } else { None }).reduce(f64::min);
    if let (Some(top), Some(limit)) = (top, limit)
        && top > limit
    {
        let words = format!("no clearance height works: it must be over {} and under {}; lower the part or the stock", at_least(top, unit), at_most(limit, unit));
        for g in out.iter_mut().filter(|g| g.kind.starts_with("first ")) {
            g.remedy = Cow::Owned(words.clone());
        }
    }
    out.sort_by_key(|g| (!g.stops, g.kind == FLUTES));
    out
}

/// The group that the row leads with, and the sentence that says it: the one
/// that stops the post. A shank in material also says how deep the cut is
/// beside the flutes, as a fact in brackets: the contact is the cause (D33).
/// `None` when nothing but that fact was found: then there is no row.
pub(crate) fn lead(groups: &[Group]) -> Option<(&Group, Cow<'_, str>)> {
    let first = groups.first().filter(|g| g.kind != FLUTES)?;
    let flutes = groups.iter().find(|g| g.kind == FLUTES).filter(|_| BODY.iter().any(|k| first.kind.starts_with(k)));
    Some((first, match flutes {
        Some(f) => Cow::Owned(format!("{} ({})", first.sentence, f.sentence)),
        None => Cow::Borrowed(first.sentence.as_str()),
    }))
}

/// The places in `warnings` of those on a rapid of the path of `e` that a machine can turn
/// either way round (#9729), in order.
fn turns_of(state: &State, e: &Entity, warnings: &[Warning]) -> Vec<usize> {
    model::with_toolpath(&state.world, e, |tp| (0..warnings.len()).filter(|i| on_a_two_way_turn(&warnings[*i], &tp.path)).collect()).unwrap_or_default()
}

/// What the groups of one operation were built from.
struct Entry {
    warnings: Arc<Vec<Warning>>,
    turns: Vec<usize>,
    tool: Named,
    unit: Unit,
    groups: Arc<Vec<Group>>,
}

/// The groups of each refused or reviewed operation, built once for each
/// list of findings. `State` owns it (in `ChecksCache`).
#[derive(Default)]
pub(crate) struct Causes {
    by_op: Mutex<HashMap<String, Entry>>,
    #[cfg_attr(not(test), allow(dead_code))]
    built: Mutex<usize>,
}

impl Causes {
    /// How many times groups were built (the counter test reads it).
    #[cfg(test)]
    pub(crate) fn built(&self) -> usize {
        self.built.lock().map_or(0, |n| *n)
    }

    /// How many operations hold an entry (the prune test reads it).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.by_op.lock().map_or(0, |m| m.len())
    }

    /// Keep only the entries of the operations `live` answers for.
    pub(crate) fn retain(&self, live: impl Fn(&str) -> bool) {
        if let Ok(mut map) = self.by_op.lock() {
            map.retain(|name, _| live(name));
        }
    }
}

/// The groups of operation `name`, from the cache while its findings, its
/// tool and the unit of the document are the same.
pub(crate) fn groups_of(state: &State, name: &str, e: &Entity) -> Arc<Vec<Group>> {
    let warnings = first_traverse_entity_warnings_cached(&state.world, e);
    let unit = state.units();
    let tool = Named::of(&state.world, e);
    let cache = &state.checks_cache.causes;
    if let Ok(mut map) = cache.by_op.lock()
        && let Some(hit) = map.get_mut(name)
        && hit.unit == unit
        && hit.tool == tool
        && (Arc::ptr_eq(&hit.warnings, &warnings) || hit.warnings == warnings && hit.turns == turns_of(state, e, &warnings))
    {
        // An equal list from a later revision: keep it, so the next frame
        // compares one pointer.
        hit.warnings = warnings;
        return Arc::clone(&hit.groups);
    }
    let _span = crate::frame_cost::span("issues_causes");
    let turns = turns_of(state, e, &warnings);
    let groups = Arc::new(group(&warnings, &turns, &tool, unit));
    if let Ok(mut map) = cache.by_op.lock() {
        map.insert(name.to_owned(), Entry { warnings, turns, tool, unit, groups: Arc::clone(&groups) });
    }
    if let Ok(mut n) = cache.built.lock() {
        *n += 1;
    }
    groups
}

#[cfg(test)]
#[path = "causes_tests.rs"]
mod tests;
