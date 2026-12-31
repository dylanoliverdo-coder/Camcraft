//! A member of a pattern folder is made two times (#9212): as an operation in no folder, and with the copies of its folder.
//!
//! - **The first answer stands when it is no.** A refusal of the first one, or a path of it that the post holds, is the answer. So a
//!   folder ends no refusal and no hold (`rest::alone`).
//! - **Else the second one is posted.** It can be refused or held too.
//! - Where the two paths are the same, all that is said of the first one is true of the second one, and is added.
//! - Where they are not, the copies have more stock, and the path is planned over it and judged against it by the same laws. What was said
//!   of the first path is dropped: its findings and notes name moves and heights of a path that nobody posts, and none of them holds.
//!
//! Provenance: our own design notes.

use flecs_ecs::prelude::World;

use super::generate::run_one;
use super::GenJob;
use super::job::collect_one;
use crate::cl::Toolpath;
use crate::machining2d::GenError;
use crate::schema::Operation;
use crate::verify::Warning;

/// All that a path is made from, read from the world (`job`): with the job of the operation in no folder, where its inputs are not the same data.
///
/// # Errors
/// The first refusal of the two.
pub fn collect_job(world: &World, op: &Operation, op_name: &str) -> Result<GenJob, GenError> {
    let alone = if crate::rest::same_as_alone(world, op_name, op.setup.as_deref()) {
        None
    } else {
        Some(Box::new(crate::rest::as_alone(|| collect_one(world, op, op_name))?))
    };
    Ok(GenJob { alone, ..collect_one(world, op, op_name)? })
}

/// Run a job of [`collect_job`]. It names no `World`, so it can run on a worker thread.
///
/// # Errors
/// The refusal of the operation in no folder, then the one with the copies.
pub fn run_job(mut job: GenJob) -> Result<(Toolpath, Vec<Warning>), GenError> {
    let Some(alone) = job.alone.take() else { return run_one(job) };
    let (first, found) = run_one(*alone)?;
    if held(&first, &found) {
        return Ok((first, found));
    }
    let (mut path, mut warns) = run_one(job)?;
    if path.moves == first.moves {
        let more: Vec<Warning> = found.into_iter().filter(|w| !warns.contains(w)).collect();
        warns.extend(more);
        let more: Vec<String> = first.notes.into_iter().filter(|n| !path.notes.contains(n)).collect();
        path.notes.extend(more);
    }
    Ok((path, warns))
}

/// Whether the post refuses `path` for what generation found: a finding, or the note of a cut in carried stock outside the declared one,
/// which `carried_problems` reads.
fn held(path: &Toolpath, found: &[Warning]) -> bool {
    found.iter().any(Warning::blocks_post) || path.notes.iter().any(|n| n.starts_with(super::CARRIED_OUTSIDE_DECLARED))
}
