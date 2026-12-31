//! The copies of a pattern folder that do not have what is cut ahead of the first place (#9212): the words of the refusal, of the
//! note and of the stale path.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use super::across::chain_of;
use super::copies::{Credited, Placing, credited, turns_after};

/// The copies of an operation that do not have all that is cut ahead of its own place.
pub struct CopyGap {
    /// The copy and what it does not have.
    pub what: String,
    /// What to do about it.
    pub advice: String,
    /// The cut counts as not there.
    pub dropped: bool,
}

/// The only copy that is not cut as the first one by the operations ahead; none when there are more.
fn only_gap(world: &World, name: &str, setup: Option<&str>, p: &Placing) -> Option<u32> {
    let chain = chain_of(world, name, setup, false).ok()?;
    let turns = turns_after(&chain);
    let each = chain.segments.iter().zip(&turns).flat_map(|(s, t)| s.ops.iter().filter(|a| a.cut).flat_map(move |a| p.lacking(a, t).take(2)));
    let gaps: HashSet<u32> = each.collect();
    gaps.iter().next().copied().filter(|_| gaps.len() == 1)
}

/// The folder of `name`, the first copy that does not have all that is cut ahead, and the operation whose cut it has not in
/// the same way.
fn first_gap(world: &World, name: &str, setup: Option<&str>) -> Option<(Placing, u32, String)> {
    let p = Placing::of(world, name)?;
    let chain = chain_of(world, name, setup, false).ok()?;
    let turns = turns_after(&chain);
    let (n, ahead) = chain.segments.iter().zip(&turns).find_map(|(s, t)| s.ops.iter().filter(|a| a.cut).find_map(|a| Some((p.lacks(a, t)?, a.name.clone()))))?;
    Some((p, n, ahead))
}

fn label(world: &World, key: &str) -> String {
    crate::model::find_by_name(world, key).map_or_else(|| key.to_owned(), |e| crate::model::operation_label(world, key, &e))
}

/// Why a path that counts on such a cut is out of date.
pub(super) fn stale(world: &World, name: &str, setup: Option<&str>) -> Option<String> {
    let (p, n, ahead) = first_gap(world, name, setup)?;
    Some(format!("it is read at each copy of pattern folder '{}', and copy {n} does not have what operation '{}' ahead of it cuts at the first one - regenerate the program in order", label(world, &p.folder), label(world, &ahead)))
}

/// The gap of `name`, for its refusal and its note.
#[must_use]
pub fn copy_gap(world: &World, name: &str, setup: Option<&str>) -> Option<CopyGap> {
    let (p, n, ahead) = first_gap(world, name, setup)?;
    let dropped = matches!(credited(world, name, setup, false), Ok(Credited::Whole(_)) | Err(_));
    let (folder, ahead) = (label(world, &p.folder), label(world, &ahead));
    let (what, advice) = if dropped {
        (format!("copy {n} of pattern folder '{folder}' does not have what '{ahead}' cuts at the first one, so that does not count"), format!("put '{ahead}' in the folder too, or cut each copy"))
    } else {
        let copies = p.own.len();
        let what = match super::pilots::copy_without_hole(world, name, setup, &p) {
            Some(n) => format!("copy {n} of pattern folder '{folder}' has no hole there"),
            None if copies == 1 => format!("copy {n} of pattern folder '{folder}' is not cut as the first place"),
            None => {
                let which = only_gap(world, name, setup, &p).map_or_else(|| format!("one of the {copies} copies"), |n| format!("copy {n}"));
                format!("{which} of pattern folder '{folder}' is not cut as the first one")
            }
        };
        (what, "the holes and the stock ahead count only where each copy has them".to_owned())
    };
    Some(CopyGap { what, advice, dropped })
}
