//! #7037: the post hold of the document as it stands, run in full with
//! nothing written - what a press of Post would do now. The Post dialog
//! reads its verdict from this one function, so the dialog and the post
//! cannot disagree: it is the post's own path (`post_mounts` for one
//! program, `post_per_op` for one file per operation) with the write
//! step left out, never a copy of part of the gate.
//! Provenance: our own code; no HSMWorks material involved.

use super::super::mounts::post_mounts_with;
use super::per_op_by_setup;
use flecs_ecs::prelude::World;
use std::path::Path;

/// The line of an Agie Wire EDM job after its checks passed: its controller
/// files and its job name are checked only when the job is written.
pub const AGIE_NOT_RUN: &str = "Agie Wire EDM job: its controller files and job name are checked when the job is written";

/// The hold of the document's program, posted as one program
/// (`per_op` false) or as one file per operation (`per_op` true), with
/// the document's own posts and options. `Ok(not_judged)`: the post lets
/// the program through, and `not_judged` is a check that did not run
/// (never a pass). `Err`: the post refuses, in the post's own words.
/// Nothing is written and nothing in `world` changes.
pub fn post_hold(world: &World, per_op: bool) -> Result<Option<String>, String> {
    post_hold_in(world, per_op, Path::new("."))
}

/// [`post_hold`] with the folder that the per-operation names are made in
/// (never written to). A test gives it an empty folder and checks that it
/// stays empty.
pub fn post_hold_in(world: &World, per_op: bool, dir: &Path) -> Result<Option<String>, String> {
    if per_op {
        let files = per_op_by_setup(world, dir, "program", None, super::PerOpMode::Hold)?;
        return Ok(files.into_iter().find_map(|f| f.posted.not_judged));
    }
    // A one-mount Agie job posts through its own writer: run its checks
    // (every one but the controller files and the job name), write nothing.
    if agie_one_mount(world) {
        super::super::agie::gate(world)?;
        return Ok(Some(AGIE_NOT_RUN.to_owned()));
    }
    let files = post_mounts_with(world, Path::new("program.nc"), false, None, None)?;
    Ok(files.into_iter().find_map(|f| f.posted.not_judged))
}

/// The document posts as one native Agie job (one mount, One program). The
/// hold and the post job (#7054) both ask here.
pub(super) fn agie_one_mount(world: &World) -> bool {
    let mounts = super::super::setup_change::split(world, crate::setup_mount::program_mounts(world, true));
    matches!(mounts.as_slice(), [only] if super::super::agie::is_native(&only.post))
        && !crate::setup_post_options::in_force(world).per_op
}
