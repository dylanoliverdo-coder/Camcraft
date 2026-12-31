//! The text of the post gate for the hits of [`super::op_hits_at`]: which
//! fixtures strike (#339), and if only the other way round of a turning
//! table does (#9841).
//!
//! Provenance: our own replay of the workholding laws, one fixture at a
//! time; no vendor material consulted.

use std::collections::HashMap;

use flecs_ecs::prelude::World;

use super::{hits_by_way, single_fixture_hits};
use crate::cl::Toolpath as ClPath;
use crate::fixture::{self, FixtureBox, MeshedFixture};
use crate::operation;
use crate::schema::Operation;
use crate::verify::Warning;

/// Name the fixtures that reproduce each warning reported by the live gate.
/// The setup selects the steel, which can come from a pattern folder. `joints`
/// is that of the gate that found the hits ([`super::op_hits_by`]).
pub(crate) fn live_messages(
    world: &World,
    (op_entity, op): (Option<&flecs_ecs::prelude::Entity>, &Operation),
    path: &ClPath,
    (setup, joints): (Option<&str>, bool),
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
    meshes: &[MeshedFixture],
    hits: &[Warning],
) -> Vec<String> {
    let mut by_move: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, hit) in hits.iter().enumerate() {
        if let Warning::FixtureHit { at, .. } = hit {
            by_move.entry(*at).or_default().push(i);
        }
    }
    if by_move.is_empty() {
        return hits.iter().map(ToString::to_string).collect();
    }

    let mut names = vec![Vec::new(); hits.len()];
    let mut saw_move = vec![false; hits.len()];
    let mut replayed = 0;
    let mut expected_turning = turning.iter();
    let mut expected_fixed = fixed.iter();
    fixture::for_each_workholding_box(world, setup, |name, b, is_fixed| {
        let checked = if is_fixed { expected_fixed.next() } else { expected_turning.next() };
        if checked != Some(&b) {
            return;
        }
        // The full walk reads duplicate boxes and duplicate owners as boxes.
        // A singleton replay must use the same mesh eligibility.
        let twins = turning.iter().chain(fixed).filter(|other| **other == b).count();
        let mut owners = meshes.iter().filter(|f| f.aabb == b);
        let mesh = match (twins, owners.next(), owners.next()) {
            (1, Some(mesh), None) => Some(mesh),
            _ => None,
        };
        let Ok(single) = single_fixture_hits(world, op_entity, op, path, (&b, is_fixed), mesh, joints) else {
            return;
        };
        replayed += 1;
        for found in single {
            let Warning::FixtureHit { at, .. } = found else { continue };
            if let Some(indices) = by_move.get(&at) {
                for &i in indices {
                    saw_move[i] = true;
                    if hits[i] == found && names[i].last().map(String::as_str) != Some(name) {
                        names[i].push(name.to_owned());
                    }
                }
            }
        }
    });
    // #9841: the posted program does not go where such a strike is, so the text says so.
    let other_way = match hits_by_way(world, op_entity, op, path, (turning, fixed), meshes, joints) {
        Ok((_, other)) if !other.is_empty() => crate::fixture_table_head::other_way_note(world, op).map(|note| (other, note)),
        _ => None,
    };
    let picks = operation::fixture_pick_links(world, op, path);
    let can_be_joint = replayed > 1 && replayed == turning.len() + fixed.len();
    hits.iter()
        .zip(names.into_iter().zip(saw_move))
        .map(|(hit, (names, saw_move))| match hit {
            Warning::FixtureHit { at, .. } => {
                let hole = crate::verify::clearance::hole_for_move(path, *at);
                let mut message = hit_message(hit, &names, can_be_joint, saw_move, hole);
                if let Some((_, note)) = other_way.as_ref().filter(|(other, _)| other.contains(hit)) {
                    message.push_str(note);
                }
                match picks.as_ref().and_then(|links| links.role(*at)) {
                    Some(role) => format!("{} {} point: {message}", op.params.kind().info().label, role.word()),
                    None => message,
                }
            }
            _ => hit.to_string(),
        })
        .collect()
}

fn hit_message(hit: &Warning, names: &[String], can_be_joint: bool, saw_move: bool, hole: Option<usize>) -> String {
    let suffix = match hole {
        Some(h) => format!(", hole {h}"),
        None => String::new(),
    };
    if !names.is_empty() {
        format!("{hit} ({}{suffix})", names.join(", "))
    } else if can_be_joint && !saw_move {
        format!("{hit} (joint hit from two or more fixtures{suffix})")
    } else {
        format!("{hit} (fixture unknown{suffix})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify::FixturePart;

    #[test]
    fn only_a_complete_replay_without_a_singleton_hit_can_report_joint_attribution() {
        let hit = Warning::FixtureHit { at: 3, fixture_part: FixturePart::Holder };
        assert!(hit_message(&hit, &[], true, false, None).ends_with("(joint hit from two or more fixtures)"));
        assert!(hit_message(&hit, &[], false, false, None).ends_with("(fixture unknown)"));
        assert!(hit_message(&hit, &[], true, true, None).ends_with("(fixture unknown)"));
    }
}
