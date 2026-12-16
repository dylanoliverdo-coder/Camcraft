//! The verification gate's stock-sim clause: the program-level material
//! verdict, and - when the sim cannot judge - a NAMED not-judged line.
//! Provenance: our own design (the Prime Directive's "correct, or
//! visibly refused" read onto the M2.3 D gate); nothing from vendor
//! material.
//!
//! ## The law here
//!
//! The material sim (`stock_sim::simulate_document`) refuses programs
//! it cannot model - the turn family's half-plane, rotary sectors,
//! posed (tilted-tool) moves, a stock turned off the machine axes (#2177:
//! a quarter-turned box is judged), a later setup's model
//! stock, no stock at all. Before this clause that refusal was dropped
//! on the floor: the post went ahead and nothing said the material was
//! never judged. Now the refusal is ALWAYS visible - it rides the post
//! result, the status line and the G-code viewer's header as "stock
//! sim did not judge this program: <reason>".
//!
//! Whether it BLOCKS turns on the second judge. Every operation that
//! posts was generated through `operation::generate`, whose verify
//! pass (the depth-aware laws, the envelope scan, the revolved and
//! rotary verdicts) judges each path against the part and caches its
//! convictions as warnings - and any cached warning already blocks the
//! post (all but the scallop note, M13.9: a spacing's surface-quality
//! reading, shown and never binding - `Warning::blocks_post`). So a
//! fresh, stamped op with a silent cache HAS a clean
//! generator-time verdict (a convicted one blocks on its own WARN
//! records, by name), and the sim's silence alone is "unjudged at
//! program level", not "unsafe": it posts, loudly labelled. An op that
//! cannot show that verdict (no stamp, not fresh, or the op list itself
//! unreadable) has no judge at all, and then the not-judged line is a
//! blocking problem - two missing verdicts never add up to a pass. So is
//! it for a program that cuts nothing (probes or torches only) across
//! setups: its ops' verdicts judge their paths, never the stock under
//! them, so the sim was the only judge of that stock.
//!
//! One input of that verdict is not in the stamp: the parts beside an
//! op's source its part laws keep (#1607, #1621). A part moved, added or
//! un-tagged after generation leaves the op fresh, so with the sim silent
//! those parts are judged again live (`operation::kept_rejudge`, #1628):
//! a cut into one is a blocking problem naming the op and the part.
//! Where the sim judges, it judges those parts itself (a stock-source
//! chamfer's bevel is credited over none of them, #2308), and a gouge it
//! finds carries the same naming line beside its own verdict. A clean sim
//! verdict does not end it: a cut under the sim's lattice is still seen by
//! the live re-judge, which runs in that arm too (#2308).

use crate::model;
use crate::operation::{self, OpStatus};
use flecs_ecs::prelude::*;

#[path = "posting_sim_named.rs"]
mod named;

/// The prefix every not-judged line carries, said once.
pub const NOT_JUDGED: &str = "stock sim did not judge this program";

/// The stock-sim clause's two possible outputs: a blocking problem
/// (a located gouge, or a not-judged program with an op no generator
/// verdict covers), and a visible, non-blocking note or reason a
/// material verdict could not run.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SimClause {
    pub problem: Option<String>,
    pub not_judged: Option<String>,
}

/// Run the program sim and read its outcome for the gate. A void
/// raw-stock-only mark (#1094) and a verdict judged off the shipped
/// carry engine (#1168) ride the visible, non-blocking line.
#[must_use]
pub fn sim_clause(world: &World) -> SimClause {
    let mut clause = judge_clause(world);
    // #1168: a verdict the field engine judged says so, never silently.
    // #874: and a verdict read on stock turned side-on.
    let notes = [crate::stock_source::void_note(world), crate::stock_sim::carry_engine_note(), crate::stock_sim::carry::side_on_note(world)];
    for note in notes.into_iter().flatten() {
        clause.not_judged = Some(match clause.not_judged.take() {
            Some(line) => format!("{line}; note: {note}"),
            None => format!("note: {note}"),
        });
    }
    clause
}

fn judge_clause(world: &World) -> SimClause {
    // #1094: a stock source marked raw stock only, with no other model,
    // leaves nothing judged as the part - refused by name, never passed.
    if let Some(why) = crate::stock_source::nothing_judged(world) {
        return SimClause { problem: Some(why), not_judged: None };
    }
    match crate::stock_sim::simulate_for_post(world) {
        Ok((dev, inherited)) if dev.gouge_cells > 0 => {
            let u = crate::units::of(world);
            let at = dev.max_gouge_at.map_or_else(
                || "?".to_owned(),
                |q| {
                    format!(
                        " at ({}, {}, z {})",
                        crate::units::len(q.x, u, 2),
                        crate::units::len(q.y, u, 2),
                        crate::units::len(q.z, u, 2)
                    )
                },
            );
            // #2308: a part moved or added since generation names the op
            // and the part it cuts - said beside the sim's verdict, which
            // already blocks, so it never refuses a program on its own.
            // #2313: and a stock-source chamfer or deburr convicted at
            // generation names the part it breaks into, and the way out.
            // #6545: and the ops whose moves reach the worst cell, so the
            // refusal never leaves the user hunting for the cause.
            let moved = kept_moved(world)
                .or_else(|| stock_edge_named(world))
                .or_else(|| named::gouge_ops(world, dev.max_gouge_at))
                .map(|why| format!(" - {why}"))
                .unwrap_or_default();
            SimClause {
                problem: Some(format!(
                    "gouge: program cuts below the model in {} cell(s), worst {} {}{at}{}{moved}",
                    dev.gouge_cells,
                    crate::units::len(dev.max_gouge, u, 2),
                    u.suffix(),
                    crate::stock_source::gouge_hint(world, dev.max_gouge_at).unwrap_or_default() // #1094
                )),
                not_judged: inherited,
            }
        }
        // #2308: a cut too shallow for the sim's lattice (a part added
        // after generation under a stock-source chamfer, by 0.05 mm) reads
        // clean, so the kept parts are judged again live here too - once
        // every op is covered, as in the not-judged arm.
        Ok((_, inherited)) => SimClause {
            problem: if uncovered(world).is_none() { kept_moved(world) } else { None },
            not_judged: inherited,
        },
        Err(reason) => {
            let line = format!("{NOT_JUDGED}: {reason}");
            let problem = uncovered(world)
                .map(|why| format!("{line} - and {why}, so nothing judged it; refusing"))
                // Probes or torches only, across setups: no generator
                // verdict judges the stock under it, so nothing did.
                .or_else(|| {
                    cuts_nothing_across_setups(world).then(|| {
                        format!("{line} - and the operation checks do not verify the stock under probes or torches across this setup change; refusing")
                    })
                })
                // #1628: the parts beside an op's source, judged again live.
                .or_else(|| kept_moved(world).map(|why| format!("{line} - and {why}")));
            SimClause {
                problem,
                not_judged: Some(line),
            }
        }
    }
}

/// The first op the generator-time verify does NOT cover, or `None`
/// when every op carries a verdict: fresh and stamped (the stamp
/// matching the world as it stands is the proof the cache came out of
/// `generate`'s verify pass against it). A CONVICTED op is covered
/// too - its verdict exists, and its cached warnings block the post by
/// name on their own WARN records; this clause only asks whether a
/// judge spoke at all.
fn uncovered(world: &World) -> Option<String> {
    let ops = match crate::posting::program_ops(world) {
        Ok(ops) => ops,
        Err(e) => return Some(format!("no operation's generator verdict can be read ({e})")),
    };
    for (name, e) in &ops {
        let Some(op) = model::operation_of(world, e) else {
            return Some(format!("{name} lost its operation"));
        };
        if op.stamp.is_none()
            || operation::status_of(world, e) != OpStatus::Ok
            || model::toolpath_of(world, e).is_none()
        {
            return Some(format!("{name} carries no generator-time verify verdict"));
        }
    }
    None
}

/// The first program op whose cached path now cuts a part its part laws
/// keep beside its source (#1628, `operation::kept_rejudge`): those parts
/// are not stamp inputs, so with no program sim to judge them live they
/// are judged here, against the parts as they stand. Run only once every
/// op is covered (fresh, stamped, with a path); an op whose cache already
/// blocks is left to its own findings.
fn kept_moved(world: &World) -> Option<String> {
    let ops = crate::posting::program_ops(world).ok()?;
    ops.iter().find_map(|(name, e)| {
        let op = model::operation_of(world, e)?;
        let tp = model::toolpath_of(world, e)?;
        // A convicted op is refused by its own effective findings, by name.
        if operation::first_traverse_effective_warnings(world, name, &op, &tp.path, &tp.warnings)
            .iter()
            .any(crate::verify::Warning::blocks_post)
        {
            return None;
        }
        operation::kept_rejudge::moved_part_problem(world, name, &op, &tp.path)
    })
}

/// The first program op convicted of a stock-edge gouge (#2313: a
/// stock-source chamfer or deburr that breaks into a part), with the part
/// it enters named by the live judge. Said only beside the sim's own
/// gouge verdict, which already blocks.
fn stock_edge_named(world: &World) -> Option<String> {
    use crate::verify::Warning;
    let ops = crate::posting::program_ops(world).ok()?;
    ops.iter().find_map(|(name, e)| {
        let tp = model::toolpath_of(world, e)?;
        let w = tp.warnings.iter().find(|w| matches!(w, Warning::StockChamferGouge { .. } | Warning::StockDeburrGouge { .. }))?;
        let op = model::operation_of(world, e)?;
        Some(operation::kept_rejudge::stock_edge_problem(world, name, &op, &tp.path).unwrap_or_else(|| format!("{name}: {w}")))
    })
}

/// A program that cuts nothing (probes or torches only, no wire job) and runs
/// in more than one setup. The walk is the only judge of the stock under
/// such a program - its ops' generator verdicts judge their paths, not the
/// stock - so when the walk cannot cross those setups, the post refuses
/// instead of going ahead on a not-judged line.
#[must_use]
fn cuts_nothing_across_setups(world: &flecs_ecs::prelude::World) -> bool {
    if !crate::stock_sim::plan_program(world).is_ok_and(|planned| planned.is_empty()) {
        return false;
    }
    let Ok(ops) = crate::posting::program_ops(world) else { return false };
    if ops.iter().any(|(_, e)| crate::model::operation_of(world, e).is_some_and(|op| crate::stock_sim::wire::skips(&op))) {
        return false;
    }
    let setups: std::collections::BTreeSet<_> =
        ops.iter().map(|(_, e)| crate::program_entry::effective_setup(world, e)).collect();
    setups.len() > 1
}
