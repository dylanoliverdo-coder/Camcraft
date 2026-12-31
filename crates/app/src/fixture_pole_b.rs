//! The fixture laws on a swing to or from a tool that lies along Y, as the
//! machine turns it (#9840). At A 90 and A -90 each B gives the same tool
//! axis, and the joints that the post writes decide the way of the swing
//! ([`crate::pole_swing`]). So the steel laws read the swing on that way too,
//! and not on the stated one alone.
//!
//! Provenance: our own composition of the workholding laws and the joint
//! solver of the post; no vendor source consulted.

use flecs_ecs::prelude::World;

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::Toolpath;
use crate::fixture::MeshedFixture;
use crate::fixture_struck::padded_hits;
use crate::fixture_table_head::{machine_path_of, riding_hits, same_move, standing_hits};
use crate::machine;
use crate::operation;
use crate::schema::Operation;
use crate::tools::ToolGeom;
use crate::verify::{Warning, Workholding};

/// The steel laws of the post gate on `path`: the steel of `wh`, with the
/// steel that stands still read at the table angle where the table turns
/// under a tilting head (#9778). Where the machine makes a swing to or from a
/// pose along Y on a different way than the path states, that way is read
/// too, and a strike on either one counts. `joints` says that the post writes
/// the joints of the solver ([`crate::pole_swing::JointsOf`]).
///
/// The second list has those of the hits that only the other way round of the
/// table has (#9841): no strike on the posted way is known for the move. The
/// steel that rides the part is read on the other way too (#9929).
///
/// # Errors
/// By name, when the pose of the machine cannot be read, or the pose or the turn of the
/// steel that rides the part (#9934), or a line leans out of level (#10211).
pub(crate) fn swept_hits(
    world: &World,
    op: &Operation,
    path: &Toolpath,
    tool: (&ToolGeom, &HolderStack),
    wh: &Workholding<'_>,
    (spindle, meshes, swell): (Option<(f64, f64)>, &[MeshedFixture], f64),
    joints: bool,
) -> Result<(Vec<Warning>, Vec<Warning>), String> {
    let laws = |path: &Toolpath, wh: &Workholding<'_>| padded_hits(path, tool, wh, spindle, meshes, (operation::GOUGE_TOL, swell));
    // A table that turns under a tilting head carries the part away from the
    // steel that stands still: that steel is read on its own paths, which
    // take the joints of the post at each move.
    let runs = if wh.fixed.is_empty() { None } else { machine_path_of(world, op, path)? };
    let in_part_frame = Workholding { fixed: if runs.is_some() { &[] } else { wh.fixed }, ..*wh };
    // Each hit, and if only the other way round has it.
    let mut hits: Vec<(Warning, bool)> = laws(path, &in_part_frame).into_iter().map(|w| (w, false)).collect();
    for (w, other) in runs.iter().flat_map(|runs| standing_hits(runs, tool, wh.fixed, spindle, meshes, swell)) {
        if !hits.iter().any(|(h, _)| same_move(h, &w)) {
            hits.push((w, other));
        }
    }
    let m = machine::of_setup(world, op.setup.as_deref()).1;
    let swings = m.as_ref().and_then(|m| crate::pole_swing::of(m, path, joints));
    if let Some(m) = m.as_ref().filter(|_| !wh.turning.is_empty()) {
        crate::fixture_posted_turn::readable(m, path, swings.as_ref(), joints)?;
    }
    if let Some(m) = m.as_ref().filter(|_| !wh.fixed.is_empty()) {
        crate::fixture_lean_line::standing_readable(m, path, joints)?;
    }
    if let Some((m, swings)) = m.zip(swings) {
        // The track of stacked rotaries has the joints of each move of the
        // whole path, not of the pieces: its steel is read above.
        let stacked = wh.chain.is_some_and(crate::verify::TurningChain::stacked);
        // Where the table turns, `runs` has the steel that stands still, on the
        // joints of each move. A post that writes A alone leaves a B table at
        // zero: the frame of the part is that of the machine on its own way.
        let b_stands = !joints && crate::fixture_table_head::a_head_over_b_table(&m);
        let fixed = if b_stands { wh.fixed } else { in_part_frame.fixed };
        let on_swing = Workholding { fixed: if stacked { &[] } else { fixed }, chain: wh.chain.filter(|_| !stacked), ..in_part_frame };
        for w in laws(&swings.posted.path, &on_swing) {
            // A piece of a turn reports the move of the path that it is from.
            let Warning::FixtureHit { at, fixture_part } = w else { continue };
            let Some(at) = swings.posted.source(at) else { continue };
            let w = Warning::FixtureHit { at, fixture_part };
            let mut known = false;
            for (_, other) in hits.iter_mut().filter(|(h, _)| same_move(h, &w)) {
                // The posted program strikes on this move too.
                (*other, known) = (false, true);
            }
            if !known {
                hits.push((w, false));
            }
        }
    }
    // The other ways are those of the joints of the solver: one reading for the whole path.
    for w in riding_hits(world, op, path, tool, wh.turning, (spindle, meshes, swell))? {
        if !hits.iter().any(|(h, _)| same_move(h, &w)) {
            hits.push((w, true));
        }
    }
    let other_way = hits.iter().filter(|(_, other)| *other).map(|(w, _)| *w).collect();
    Ok((hits.into_iter().map(|(w, _)| w).collect(), other_way))
}

#[cfg(test)]
#[path = "fixture_pole_b_tests.rs"]
mod tests;
