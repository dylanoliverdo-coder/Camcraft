//! #7409: the radial stock to leave of Rotary Parallel, Rotary Flow and
//! Rotary Guided, end to end through the document: the edit command,
//! the generate arm, the guards and verify. Pinned on the rotary
//! suite's turned bar (`common::rotary_bar`):
//! - the allowance is held: every ball the stream places (tip plus
//!   `R` along the pose, swept between moves) stays at least `R + s`
//!   off the part mesh (Flow and Guided to a micron, Parallel within
//!   its chord budget), and the passes still
//!   ride the offset skin (most cut moves within a tolerance of it);
//! - verify judges the program clean against the part grown by the
//!   allowance (its note reads the context the generator built), and
//!   the op is fresh;
//! - 0 is the program it was after an edit away and back (the kernels'
//!   own zero pins are in camcraft-motion's `leave` tests);
//! - a negative value is refused by name at the command.
//!
//! Gate map (#7409): covers app::operation, app::commands, sim::verify, sim::stock_sim, motion::multiaxis.
//!
//! Provenance: our own fixtures and engines; nothing from vendor binaries.

mod common;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{EditOperationParams, GenerateOperation, History};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, OpStatus};
use camcraft_app::stock_sim::dist_seg_tri;
use common::rotary_bar::{params, world_for, Kind, R};
use flecs_ecs::prelude::World;

/// The allowance the pins leave, mm.
const LEAVE: f64 = 0.5;
/// The fixture's tolerance (every rotary kind's in `params`).
const TOL: f64 = 0.1;

fn with_leave(kind: Kind, s: f64) -> OpParams {
    let mut p = params(kind);
    match &mut p {
        OpParams::RotaryParallel { stock_to_leave, .. }
        | OpParams::RotaryFlow { stock_to_leave, .. }
        | OpParams::RotaryGuided { stock_to_leave, .. } => *stock_to_leave = s,
        _ => unreachable!("a rotary ball kind"),
    }
    p
}

/// Edits the op's allowance to `s` and regenerates it.
fn edit(world: &World, kind: Kind, s: f64) {
    let mut h = History::default();
    h.execute(world, EditOperationParams::new(world, "OP", with_leave(kind, s)).expect("edit"));
    h.execute(world, GenerateOperation::new(world, "OP").expect("generate"));
}

fn cache(world: &World) -> camcraft_app::schema::Toolpath {
    model::find_by_name(world, "OP").and_then(|e| model::toolpath_of(world, &e)).expect("cached")
}

fn part(world: &World) -> Vec<Triangle> {
    let e = model::find_by_name(world, "bar").expect("bar");
    model::world_facets(world, &e).expect("the bar's facets")
}

fn centre(p: Point3, a: Option<[f64; 3]>) -> Point3 {
    let a = a.unwrap_or([0.0, 0.0, 1.0]);
    Point3::new(p.x + R * a[0], p.y + R * a[1], p.z + R * a[2])
}

/// The nearest the ball centre comes to the part over each cut move:
/// the segment between the centres at its two ends (the pose of the
/// move before at its start), to the exact mesh.
fn centre_gaps(moves: &[Move], part: &[Triangle]) -> Vec<f64> {
    let mut held = moves.first().and_then(|m| m.axis);
    let mut out = Vec::new();
    for m in moves {
        assert!(m.arc.is_none(), "the rotary ball kinds state straight moves here");
        let (c0, c1) = (centre(m.from, held), centre(m.to, m.axis));
        held = m.axis.or(held);
        if m.kind == MoveKind::Rapid {
            continue;
        }
        out.push(part.iter().map(|t| dist_seg_tri(c0, c1, t)).fold(f64::INFINITY, f64::min));
    }
    out
}

fn status(world: &World) -> OpStatus {
    let e = model::find_by_name(world, "OP").expect("op");
    operation::status_of(world, &e)
}

/// The allowance is held, the skin is still ridden, and verify is silent.
fn holds_the_allowance(kind: Kind) {
    let world = world_for(kind);
    edit(&world, kind, LEAVE);
    assert_eq!(status(&world), OpStatus::Ok, "{kind:?}: fresh with a {LEAVE} mm allowance");
    let c = cache(&world);
    let blocking: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "{kind:?}: a held allowance verifies silent: {blocking:?}");
    let gaps = centre_gaps(&c.path.moves, &part(&world));
    let low = gaps.iter().copied().fold(f64::INFINITY, f64::min);
    // Flow's and Guided's swept-ball guards prove `R + leave` exactly;
    // Parallel's raster drop rides the facets within its chord budget.
    let slack = if kind == Kind::Parallel { TOL / 4.0 } else { 1e-3 };
    assert!(low >= R + LEAVE - slack, "{kind:?}: the ball comes {:.4} mm off the part, inside R + leave", low - R);
    // The passes ride the offset skin, not air: most cut moves near the
    // part touch it within the tolerance.
    let near: Vec<_> = gaps.iter().filter(|g| **g < R + 3.0).collect();
    let on = near.iter().filter(|g| ***g <= R + LEAVE + TOL).count();
    assert!(near.len() > 20 && on * 2 > near.len(), "{kind:?}: {on} of {} near cut moves ride the offset skin", near.len());
    assert!(c.path.notes.iter().any(|n| n.contains("0.500 mm stock to leave")), "{kind:?}: the note states the allowance: {:?}", c.path.notes);
    // The verify context the generator built carries the allowance, and
    // law (f) took the grown part (the note reads that very context).
    assert!(
        c.path.notes.iter().any(|n| n == "verify: judged against the part grown by the 0.500 mm stock to leave"),
        "{kind:?}: verify judged the grown part: {:?}",
        c.path.notes
    );
}

#[test]
fn rotary_parallel_holds_its_radial_allowance() {
    holds_the_allowance(Kind::Parallel);
}

#[test]
fn rotary_flow_holds_its_radial_allowance() {
    holds_the_allowance(Kind::Flow);
}

#[test]
fn rotary_guided_holds_its_radial_allowance() {
    holds_the_allowance(Kind::Guided);
}

/// The bare program rides the part itself: the same measure reads the
/// allowance as the difference (the pin above is not met by air).
#[test]
fn a_zero_allowance_is_the_program_it_was() {
    for kind in [Kind::Parallel, Kind::Flow, Kind::Guided] {
        let world = world_for(kind);
        let before = cache(&world).path;
        let low = centre_gaps(&before.moves, &part(&world)).into_iter().fold(f64::INFINITY, f64::min);
        assert!(low < R + LEAVE - TOL, "{kind:?}: the bare ball rides the part ({:.4} mm off)", low - R);
        assert!(!before.notes.iter().any(|n| n.starts_with("verify: judged against the part grown")), "{kind:?}: the bare part is judged");
        edit(&world, kind, LEAVE);
        assert_ne!(cache(&world).path.moves, before.moves, "{kind:?}: the allowance moves the tips");
        edit(&world, kind, 0.0);
        let after = cache(&world).path;
        assert_eq!(after.moves, before.moves, "{kind:?}: 0 is the program it was, move for move");
        assert_eq!(after.notes, before.notes, "{kind:?}: and note for note");
    }
}

#[test]
fn a_negative_allowance_is_refused_by_name() {
    for kind in [Kind::Parallel, Kind::Flow, Kind::Guided] {
        let world = world_for(kind);
        let Err(e) = EditOperationParams::new(&world, "OP", with_leave(kind, -0.5)) else {
            panic!("{kind:?}: a negative allowance must be refused at the command");
        };
        let text = e.to_string();
        assert!(text.contains("stock_to_leave must be 0 or more"), "{kind:?}: {text}");
    }
}
