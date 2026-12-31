//! The post gate's reading of a rapid through the joint angles that the
//! post writes (#9876), for the rotary kinds.
//!
//! Generation reads each rapid on the letters of the pose law
//! (`rotary_law`). On a machine whose A is the outer rotary of the pair,
//! a post that solves the chain writes other angles, with A in
//! (-180, 180]. A rapid over that seam turns A back through the bar. The
//! machine and the post are not inputs of the cached path, so this is
//! judged here, at the post, against the machine that is mounted now: a
//! path made before the machine was chosen is judged too, and no stamp
//! moves.
//!
//! Provenance: our own wiring of `verify::rapid_turn_hit` (its sources
//! are cited there); no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::machine::tilt_chain::JointTrack;
use crate::model;
use crate::post::dialect::solves_joints;
use crate::schema::Operation;
use crate::verify;

use super::avoid::ScriptOf;
use super::rotary_law;
use super::stock_top_law;

/// The gate's problems and, for each, the operation that it names, in
/// the shape of `GateReport::add_named`.
pub(crate) type Named = (Vec<String>, Vec<(usize, Vec<String>)>);

/// Each operation of the program with a rapid that strikes the work on
/// the turn that its mounted post writes. The turn to the first pose
/// comes first (#9914, `rotary_first_law`).
#[must_use]
pub(crate) fn problems(world: &World) -> Named {
    both(world, None)
}

/// The same for a post script that is given at the post (`script`, by the
/// setup that an operation declares). An operation whose mounted post
/// solves the joints is judged by [`problems`] already.
#[must_use]
pub(crate) fn script_problems(world: &World, script: &ScriptOf<'_>) -> Vec<String> {
    both(world, Some(script)).0
}

fn both(world: &World, script: Option<&ScriptOf<'_>>) -> Named {
    let mut out = super::rotary_first_law::judge(world, script);
    let (whys, ops) = judge(world, script);
    let before = out.0.len();
    out.0.extend(whys);
    out.1.extend(ops.into_iter().map(|(at, names)| (at + before, names)));
    out
}

fn judge(world: &World, script: Option<&ScriptOf<'_>>) -> Named {
    let mut out = Named::default();
    // A program that cannot be listed is refused by the clause that lists it.
    for (name, e) in crate::posting::program_ops(world).unwrap_or_default() {
        let (Some(op), Some(tp)) = (model::operation_of(world, &e), model::toolpath_of(world, &e)) else { continue };
        if rotary_law::rotary_tolerance(&op.params).is_none() {
            continue;
        }
        let Some(joints) = joints_of(world, &op, &tp.path) else { continue };
        if !verify::turns_off_the_letters(&tp.path, &joints) {
            continue;
        }
        // A mounted post that cannot be read is refused by its own name;
        // here it takes the strict reading.
        let mounted = crate::posting::script_of(&crate::setup_mount::post_of(world, op.setup.as_deref())).map_or(true, |(_, text)| solves_joints(&text));
        let judged = match script {
            None => mounted,
            Some(f) => !mounted && f(op.setup.as_deref()).is_none_or(|text| solves_joints(&text)),
        };
        if !judged {
            continue;
        }
        if let Some(why) = problem(world, &name, &op, &tp.path, &joints) {
            out.1.push((out.0.len(), vec![name]));
            out.0.push(why);
        }
    }
    out
}

/// The joints [A, B] that the mounted machine holds after each move, for
/// a machine whose A is the outer rotary; None for each other machine
/// (its letters are its joints) and for a pose that has no solution (the
/// machine check refuses it by name).
fn joints_of(world: &World, op: &Operation, path: &Toolpath) -> Option<Vec<Option<[f64; 2]>>> {
    let machine = crate::machine::of_setup(world, op.setup.as_deref()).1?;
    let mut track = JointTrack::new(&machine);
    if !track.a_outer() {
        return None;
    }
    path.moves
        .iter()
        .map(|mv| match track.step(mv).or_else(|| track.step_upright(mv)) {
            None => Some(None),
            Some(step) => step.ok().map(|s| Some([s.joints[0], s.joints[1]])),
        })
        .collect()
}

fn problem(world: &World, name: &str, op: &Operation, path: &Toolpath, joints: &[Option<[f64; 2]>]) -> Option<String> {
    let refused = |why: &str| Some(format!("{name}: the turns of its rapids on this machine cannot be judged: {why}"));
    let job = match super::collect_job(world, op, name) {
        Ok(job) => job,
        Err(e) => return refused(&e.to_string()),
    };
    let tolerance = rotary_law::rotary_tolerance(&op.params)?;
    let part = &job.material.facets;
    let Some(ax) = rotary_law::axis_or_fit(job.rotary_axis.0.as_ref(), part) else {
        return refused("its axis cannot be read");
    };
    let geom = job.tool.geom();
    let holder = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck.clone());
    let cutter = verify::Cutter::of(&job.tool).with_body(&geom, &holder);
    let law = rotary_law::law_of(tolerance, job.material.excess);
    // The true round of a declared bar, as Generate gives it to `rotary_into` (#9852).
    let stock = job.stock_facets.as_deref();
    let round = stock_top_law::round_bar(job.analytic_stock, stock_top_law::kerf_stock(stock, &job.src, part));
    match verify::rapid_turn_hit(path, joints, &ax, (stock, round), part, &cutter, &law) {
        Ok(None) => None,
        Ok(Some(t)) => {
            let what = if t.part { "part" } else { "stock" };
            Some(format!(
                "{name}: move {}: the rapid turns the rotaries from A{} B{} to A{} B{} ({:.3} deg of A), and the tool goes through the {what} on that turn - \
                 cut the side at A180 in a second setup with the part turned over",
                t.at + 1,
                t.from[0],
                t.from[1],
                t.to[0],
                t.to[1],
                (t.to[0] - t.from[0]).abs(),
            ))
        }
        Err(why) => refused(why),
    }
}

#[cfg(test)]
#[path = "rotary_turn_law_tests.rs"]
mod tests;
