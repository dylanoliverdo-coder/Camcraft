//! The active program (#5855): which operations of the document are in
//! the program that posts, in which order, and which of them rely on a
//! cut that is not in it. The post, the script's `verify` and the MCP
//! `verify` tool all read this one answer, so they judge the same
//! program: a suppressed operation (#110) is in the document and not in
//! the program, whatever its status.
//!
//! Provenance: our own design notes (issue #5855; the order law of
//! `setup::operation_order` and the rest dependency of `rest.rs`); no
//! vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::operation::{self, OpStatus};

/// Operations by name, in program order.
pub type OpList = Vec<(String, Entity)>;

/// The refusal of a document that holds no operation.
pub const NO_OPERATIONS: &str = "no operations to post";

/// The refusal of a document whose operations are all suppressed.
pub const ALL_SUPPRESSED: &str = "no operations to post: every operation is suppressed";

/// The document's operations in program order (setup rank, then the
/// position in the setup), split by membership of the program.
#[derive(Debug, Default)]
pub struct Membership {
    /// The operations the program holds: what is judged and posted.
    pub active: OpList,
    /// The suppressed operations: in the document, not in the program.
    pub suppressed: OpList,
}

impl Membership {
    /// Why there is no program to judge or post, when there is none.
    #[must_use]
    pub fn refusal(&self) -> Option<&'static str> {
        match (self.active.is_empty(), self.suppressed.is_empty()) {
            (false, _) => None,
            (true, true) => Some(NO_OPERATIONS),
            (true, false) => Some(ALL_SUPPRESSED),
        }
    }

    /// Is every operation of the program generated and current? The
    /// status of a suppressed operation is not read.
    #[must_use]
    pub fn is_fresh(&self, world: &World) -> bool {
        self.active.iter().all(|(_, e)| operation::status_of(world, e) == OpStatus::Ok)
    }
}

/// Is this operation suppressed, so out of the program? An entity that
/// is no operation is not.
#[must_use]
pub fn is_suppressed(world: &World, entity: &Entity) -> bool {
    model::stored_operation_of(world, entity).is_some_and(|op| op.suppressed)
}

/// The document's operations, split by membership of the program.
#[must_use]
pub fn membership(world: &World) -> Membership {
    let mut out = Membership::default();
    for row in crate::setup::operation_order(world) {
        if is_suppressed(world, &row.1) {
            out.suppressed.push(row);
        } else {
            out.active.push(row);
        }
    }
    out
}

/// The operations of the program, in program order.
#[must_use]
pub fn active(world: &World) -> OpList {
    membership(world).active
}

/// An operation of the program that was generated against the cut of a
/// suppressed operation ahead of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The operation of the program.
    pub name: String,
    /// The suppressed operation whose cut it assumed.
    pub gone: String,
}

/// One row per (operation of the program, suppressed cut ahead of it)
/// pair, in program order. A tilted operation reads the body that is
/// carried into its setup (#319) and no cut of its own setup, so it is
/// named for the cuts of the setups before only (#9143) - except an
/// operation whose #9441 reading holds back on the program ahead in
/// its own setup (`operation::reads_ahead_of_own_setup`, PR #9475
/// blocker): its verdict reads that program, and suppressing the
/// program does not move the stamp, so the gate names it here instead.
/// A suppressed operation that cut nothing is not named.
#[must_use]
pub fn suppressed_dependencies(world: &World) -> Vec<Dependency> {
    let mut out = Vec::new();
    for (name, e) in active(world) {
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        let setup = op.setup.as_deref();
        let reads_the_program_ahead = operation::reads_prior(&op.params)
            || operation::reads_ahead_of_own_setup(world, &op.tool, setup, &op.params);
        let gone = if reads_the_program_ahead {
            crate::rest::suppressed_cuts_ahead(world, &name, setup)
        } else {
            crate::rest::suppressed_cuts_carried_in(world, &name, setup)
        };
        for gone in gone {
            out.push(Dependency { name: name.clone(), gone });
        }
    }
    out
}
