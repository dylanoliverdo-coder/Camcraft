//! The Issues rows of the fixtures that the gate judges by their bounding
//! box (#6185): the Browser row says only "box only", and the reason is
//! here, once. A fixture with a closed mesh is no issue.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    let states = state.fixture_mesh_states();
    let mut boxed: Vec<_> = states
        .iter()
        .filter(|(_, m)| matches!(m, camcraft_app::fixture_view::MeshState::BoxOnly(_)))
        .collect();
    boxed.sort_by(|a, b| a.0.cmp(b.0));
    for (name, mesh) in boxed {
        let cause = format!("{name} is {}.", mesh.detail());
        out.push(IssueRow { level: Level::Note, cause, fix: Fix::ShowFixture(name.clone()), op: None, say: Default::default() });
    }
}
