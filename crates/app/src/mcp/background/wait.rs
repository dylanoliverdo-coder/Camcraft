//! #9465: `verify` and `post` sent behind a running `generate` say to wait
//! for its answer, where the freshness walk said "generate it first".
//!
//! Provenance: our own server text; no HSMWorks material.

use serde_json::Value;

use super::wire::tool_call_id;
use super::{answer, tool_err, OpStatus, Server};
use crate::model;

impl Server {
    /// The refusal of a `verify` or `post` line, when the program lacks the
    /// current path of the operation that runs. A cancelled or stopped run
    /// has no answer to wait for, a suppressed operation is not in the
    /// program, and a regenerate of a current path leaves it judgeable:
    /// those calls are answered as before.
    pub(super) fn refuse_while_unfinished(&self, msg: &Value) -> Option<String> {
        for tool in ["verify", "post"] {
            let Some(id) = tool_call_id(msg, tool) else { continue };
            let name = self.unfinished_running()?;
            let why = format!("{tool}: refused while generate runs ({name}) - wait for the answer of generate before {tool}; {name} has no current toolpath yet");
            return Some(answer(&id, tool_err(&why)).to_string());
        }
        None
    }

    fn unfinished_running(&self) -> Option<String> {
        if !self.generating() {
            return None;
        }
        let name = self.running_name()?;
        let world = self.env.session.world();
        let entity = model::find_by_name(world, &name)?;
        (!crate::active_program::is_suppressed(world, &entity) && crate::operation::status_of(world, &entity) != OpStatus::Ok).then_some(name)
    }
}
