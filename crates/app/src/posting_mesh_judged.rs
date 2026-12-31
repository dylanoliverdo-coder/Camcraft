//! #8467: the mesh-judged warnings of the gate's carried-workholding
//! clause, beside the post code that reads them. One scan of
//! `fixture_carried` gives the clause's refusals and its warnings
//! together; the gate report carries every warning of the scan, and
//! each post file reads the warnings of its own setups through
//! [`texts`].
//!
//! Provenance: our own design per #321, #8432 and #8467 (the warning
//! names the recorded mesh error); the gate laws are the post's own -
//! no vendor implementation inspected.

use crate::fixture_carried::{self, MESH_JUDGED_KIND, MeshJudged};
use crate::posting::{GateProblemKind as K, GateReport, GateWarning};
use flecs_ecs::prelude::World;

/// #8467, on #321's clause: the gate's carried-workholding check from
/// one scan - the refusals join the gate where
/// `fixture_carried::carried_fixture_problems` joined them, and the
/// mesh-judged warnings ride `gate.mesh_judged` for [`texts`] and the
/// gate's warning list ([`warnings`]). One history read per post pays
/// both.
pub(crate) fn carried_clause(world: &World, gate: &mut GateReport) {
    let verdicts = fixture_carried::carried_fixture_verdicts(world);
    gate.add(K::CarriedFixture, verdicts.problems);
    gate.mesh_judged = verdicts.mesh_judged;
}

/// #8467: the mesh-judged warnings of one scan for the gate report: one
/// per fixture the real faces judged, each named with its recorded mesh
/// error. Warned, not refused.
pub(crate) fn warnings(mesh: &[MeshJudged]) -> Vec<GateWarning> {
    mesh.iter()
        .map(|m| GateWarning {
            op: m.op.clone(),
            kind: MESH_JUDGED_KIND,
            message: m.text.clone(),
        })
        .collect()
}

/// #8467: the mesh-judged warnings of `report` for the setups one post
/// file covers: each fixture the real faces judged, as text for the
/// post's warning channel. An op that names no setup is in the first
/// one - the same reading `crate::seat_check::said` takes.
pub(crate) fn texts(world: &World, report: &GateReport, setups: &[String]) -> Vec<String> {
    let first = crate::setup::first(world).unwrap_or_default();
    let here = |m: &MeshJudged| {
        setups
            .iter()
            .any(|s| *s == m.setup || (s.is_empty() && m.setup == first))
    };
    report
        .mesh_judged
        .iter()
        .filter(|m| here(m))
        .map(|m| m.text.clone())
        .collect()
}
