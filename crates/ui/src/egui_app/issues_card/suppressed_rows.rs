//! A generated path can rely on a cut that will be left out of the program.
//! Use the same dependency law as the post gate. Provenance: CamCraft #110.

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::State;

pub(super) fn rows(state: &State) -> Vec<IssueRow> {
    use camcraft_app::active_program;
    if active_program::membership(&state.world).suppressed.is_empty() {
        return Vec::new();
    }
    active_program::suppressed_dependencies(&state.world).into_iter().map(|d| {
        // Only a path that exists was generated against anything.
        let made = camcraft_app::model::find_by_name(&state.world, &d.name)
            .is_some_and(|e| camcraft_app::operation::status_of(&state.world, &e) != camcraft_app::operation::OpStatus::Never);
        let how = if made { "was generated against the cut of" } else { "relies on the cut of" };
        let cause = format!("{} {how} suppressed {}. Unsuppress {} or suppress {} too.", d.name, d.gone, d.gone, d.name);
        IssueRow { level: Level::Failed, cause, fix: Fix::Open(d.name.clone()), op: Some(d.name), say: Say::stops() }
    }).collect()
}
