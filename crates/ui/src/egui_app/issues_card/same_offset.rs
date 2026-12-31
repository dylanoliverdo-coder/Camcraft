//! #6385: the warning row for two setups that post the same work offset.
//! A name does not move the part, so a flipped second setup on the same
//! offset is easy to miss. One shared offset can be right, so the row is a
//! warning (`Level::Review`): it blocks neither Generate nor the post. The
//! rows are built inside the per-revision cache of `setup_refusals`, so a
//! still frame computes nothing again.
//! Provenance: our own code over `camcraft_app::{setup, setup_offsets}`;
//! no HSMWorks material.

use camcraft_app::{setup, setup_offsets};
use flecs_ecs::prelude::World;

use super::rows::{Fix, IssueRow, Level};

/// "work offset G54" when the post names the offset, else "work offset 1":
/// a post that names no offsets (datum numbers) never gets the words twice.
fn phrase(w: &World, setup: Option<&str>, n: u32) -> String {
    phrase_in(&setup_offsets::work_offset_names(w, setup), n)
}

/// [`phrase`] within a table already read.
pub(crate) fn phrase_in(table: &camcraft_app::post::work_offset::WorkOffsets, n: u32) -> String {
    let named = usize::try_from(n)
        .ok()
        .and_then(|n| n.checked_sub(1))
        .and_then(|i| table.names.get(i))
        .filter(|s| !s.is_empty());
    match named {
        Some(word) => format!("work offset {word}"),
        None => format!("work offset {n}"),
    }
}

/// The rows of the setups that share a work offset: one row for each
/// shared offset, naming each setup that posts it.
pub(crate) fn rows(w: &World) -> Vec<IssueRow> {
    let names = setup::names(w);
    let mut slots: Vec<(usize, Vec<&str>)> = Vec::new();
    for name in &names {
        let slot = setup::wcs_slot(w, Some(name));
        match slots.iter_mut().find(|(s, _)| *s == slot) {
            Some((_, group)) => group.push(name),
            None => slots.push((slot, vec![name])),
        }
    }
    slots
        .into_iter()
        .filter(|(_, group)| group.len() > 1)
        .map(|(slot, group)| {
            let n = u32::try_from(slot).unwrap_or(u32::MAX).saturating_add(1);
            let offset = phrase(w, group.first().copied(), n);
            let list = match group.split_last() {
                Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
                None => String::new(),
            };
            let cause = format!(
                "{list} both post {offset}. A setup name does not move the part: check that they share one zero."
            );
            // The later setup is the one to change; its offset picker is on its WCS page.
            IssueRow { level: Level::Review, cause, fix: Fix::ChooseOffset(group.last().copied().unwrap_or_default().to_owned()), op: None, say: Default::default() }
        })
        .collect()
}
