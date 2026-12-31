//! The scoped salt of #9269: the helix of a Circular vault ring started on the
//! floor above, over stock that stood more than one stepdown over that floor:
//! the steep last turn of the helix above, or the core of a ring that entered
//! without a helix. It cut up to 3.3 mm with a 1.5 mm stepdown under
//! `OpStatus::Ok`. A cache made before reads Stale once.
//!
//! Scope: each vault. A tool that is not centre-cutting flies a helix in place
//! of each other entry, and the parameters do not say which tool it is, so the
//! entry is not read. Pass start Auto is in the scope: since #9237 its rings
//! have the certificate that this rule reads. The flat disk keeps its path and
//! its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9231
//! pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;

/// Whether #9269 can change the path of this operation.
fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Circular { vault: true, .. })
}

/// Write the #9269 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"circular-vault-helix-high-floor-9269");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9269): digest as a document saved before the salt did.
    static SKIP_9269: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9269.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel};
    use crate::geometry::{Point3, cube};
    use crate::machining2d::PassStart;
    use crate::machining3d::Entry3D;
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn circular(dome: bool, start: PassStart, e: Entry3D, transition: Option<Entry3D>) -> OpParams {
        let mut p = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { vault, pass_start, entry, links, .. } = &mut p {
            (*vault, *pass_start, *entry, links.transition) = (dome, start, e, transition);
        }
        p
    }

    /// The operation's own stamp moves with the salt, and only in its scope.
    #[test]
    fn a_vault_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9269.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9269.set(false);
                s
            };
            digest(true) != digest(false)
        };
        let helix = Some(Entry3D::Helix);
        for start in [PassStart::Auto, PassStart::Outside, PassStart::Inside] {
            for e in [Entry3D::Helix, Entry3D::Arc, Entry3D::Plunge, Entry3D::Ramp] {
                for t in [None, helix] {
                    assert!(stale(&circular(true, start, e, t)), "{start:?}, {e:?} then {t:?}");
                }
            }
            assert!(!stale(&circular(false, start, Entry3D::Helix, helix)), "{start:?}: the flat disk");
        }
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}
