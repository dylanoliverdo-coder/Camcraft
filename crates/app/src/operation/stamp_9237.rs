//! The scoped salt of #9237: a Circular vault with Pass start Auto opened
//! each inner ring on the outer neighbor's floor, so the core that floor
//! did not reach was cut in one feed (4.32 mm and 7.68 mm at a 2 mm
//! stepdown) under `OpStatus::Ok`. Its helix also left its own ring and cut up
//! to 5.99 mm below the bowl. A cache made before reads Stale once.
//! A flat Circular, and a vault with Pass start Inside or Outside, keep
//! their stamps: those ladders did not change.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #9163 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::PassStart;

/// Whether #9237 can change this operation's path.
pub(super) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Circular { vault: true, pass_start: PassStart::Auto, .. })
}

/// Write the #9237 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"circular-vault-auto-step-9237");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9237): digest as a document saved before the salt did.
    static SKIP_9237: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9237.with(std::cell::Cell::get)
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
    use crate::operation::{OpType, SrcRef, current_stamp, seed_params};

    const TOOL: &str = "EM-1000-4FL";

    fn circular(vault: bool, start: PassStart) -> OpParams {
        let mut p = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { vault: v, pass_start, .. } = &mut p {
            *v = vault;
            *pass_start = start;
        }
        p
    }

    /// An Auto vault saved before the salt reads Stale. The ladders that
    /// did not change keep their stamp.
    #[test]
    fn only_an_auto_vault_reads_stale_once() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0))));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
        let part = SrcRef::Entity("part".into());
        let stale = |p: &OpParams| {
            let digest = |before: bool| {
                SKIP_9237.set(before);
                let s = current_stamp(&world, TOOL, &part, p, "C", None).expect("digest").0;
                SKIP_9237.set(false);
                s
            };
            digest(true) != digest(false)
        };
        assert!(stale(&circular(true, PassStart::Auto)), "an Auto vault can hold the deep cut");
        assert!(!stale(&circular(true, PassStart::Outside)), "Outside already steps the full ladder");
        assert!(!stale(&circular(true, PassStart::Inside)), "Inside already steps the full ladder");
        assert!(!stale(&circular(false, PassStart::Auto)), "a flat Circular has no vault core");
        assert!(!stale(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }
}
