//! One command can move several bodies: a model group, or a plate with its
//! riders. Each move states its changes from the document before the command, and
//! an edit holds the whole operation. So the move of a second body wrote its
//! question over the places that went along with the first one (#8952).
//! Provenance: our own command and review note laws.

use std::collections::{BTreeMap, BTreeSet};

use super::{Changes, State};
use crate::commands::CommandError;

/// Give the moves of one command the same result for each operation: the places
/// of the body that takes them along, and each note that any of them adds. A note
/// can be a refusal that no confirmation clears (`REPICK`), so none of them is
/// lost. The notes have one order, and the order of the bodies decides nothing.
pub(in crate::commands) fn join<'a>(moves: impl IntoIterator<Item = &'a mut Changes>) -> Result<(), CommandError> {
    let mut rows: Vec<_> = moves.into_iter().flat_map(|m| m.0.iter_mut()).collect();
    let mut joined: BTreeMap<String, (State, BTreeSet<String>)> = BTreeMap::new();
    for (name, before, after) in rows.iter().map(|row| &**row) {
        let (state, added) = joined.entry(name.clone()).or_insert_with(|| (before.clone(), BTreeSet::new()));
        if after.0 != before.0 {
            if state.0 != before.0 && state.0 != after.0 {
                return Err(CommandError::Invalid(format!("{name}: these places belong to more than one part")));
            }
            state.0 = after.0.clone();
        }
        added.extend(after.1.needs_review.iter().filter(|n| !before.1.needs_review.contains(n)).cloned());
    }
    for (state, added) in joined.values_mut() {
        state.1.needs_review.splice(0..0, std::mem::take(added));
    }
    for (name, _, after) in &mut rows {
        if let Some((state, _)) = joined.get(name) {
            *after = state.clone();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Changes, LOOSE, REPICK, State};
    use super::join;
    use crate::operation::{OpType, SrcRef, seed_params};
    use crate::schema::{Operation, OperationMeta};

    fn state(tool: &str, notes: &[&str]) -> State {
        let op = Operation {
            tool: tool.into(),
            src: SrcRef::Stock,
            params: seed_params(OpType::Drill.ordinal()),
            stamp: None,
            setup: None,
            area: Default::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false,
            spindle_rpm: None,
        };
        State(op, OperationMeta { needs_review: notes.iter().map(|n| (*n).to_owned()).collect(), ..Default::default() })
    }

    /// The tool stands for any change of the operation. One body gives the refusal
    /// and changes nothing, and the other one takes the places along and asks.
    #[test]
    fn a_changed_operation_keeps_the_refusal_of_the_other_body_in_each_order() {
        let old = "an older note";
        let refused = ("Cut".to_owned(), state("A", &[old]), state("A", &[REPICK, old]));
        let carried = ("Cut".to_owned(), state("A", &[old]), state("B", &[LOOSE, old]));
        for rows in [[refused.clone(), carried.clone()], [carried, refused]] {
            let mut moves = rows.map(|row| Changes(vec![row], Vec::new()));
            join(&mut moves).unwrap_or_else(|why| panic!("{why}"));
            for m in &moves {
                assert!(m.0[0].2 == state("B", &[LOOSE, REPICK, old]), "{:?}", m.0[0].2.1.needs_review);
            }
        }
    }
}
