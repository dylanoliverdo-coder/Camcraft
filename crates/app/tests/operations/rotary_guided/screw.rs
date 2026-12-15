//! The steep screw on the microARC 4 (#6462 after #6461's fold note):
//! the twisted bar laid on X at 0.24 rad/mm, steered by corner 0, at
//! the scallop law's own stepover. Each twisted flat folds concavely
//! across the passes, about 2.4 mm across at mid-flat (from `k^2 a`
//! and `k`, `a` = 5.196), so:
//!
//! - a ball of radius 2.4 mm or less fits the fold: the BN-0300 (R1.5,
//!   its catalog 15000 rpm set to the microARC mill's 10000) generates
//!   with no fold note, verify holds nothing, and the program posts
//!   through the PathPilot post;
//! - the BN-0600 (R3) fits it on no mesh: the kernel names the fold
//!   and the ball radius that would fit (a note, not a refusal - #6461
//!   decision 5b), and verify's scallop reads the rest left there.
//!
//! Provenance: our own fixture (`common::twisted_bar`, 8 strips per
//! flat, 0.25 mm rows) over our own commands and the shipped machine.

use camcraft_app::commands::{ChangeTool, GenerateOperation, History, LoadMachine, SelectPost};
use camcraft_app::operation::OpParams;
use camcraft_app::schema::PostRef;
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

use super::{MICROARC, generate};
use crate::common::twisted_bar::{self, guided, screw};

/// The screw bar laid on X with `ball`, on the microARC 4, at the
/// scallop law's own stepover (the suite's 2 mm is wider than an R1.5
/// ball finishes a flat in: 0.38 mm of cusp).
fn screw_with(ball: &str) -> World {
    let mut p = guided(0.0, None);
    if let OpParams::RotaryGuided { stepover, .. } = &mut p {
        *stepover = None;
    }
    twisted_bar::world_with(ball, 0, screw, p, |w, h: &mut History| {
        h.execute(w, LoadMachine::builtin(w, MICROARC).expect("machine"));
    })
}

/// The setup's program through the PathPilot post, or its refusal.
fn post(world: &World) -> Result<String, String> {
    twisted_bar::state_pivot(world);
    let mut h = History::default();
    h.execute(world, SelectPost::new(world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    h.execute(world, GenerateOperation::new(world, "OP").expect("generate"));
    let out = std::env::temp_dir().join(format!("camcraft_guided_screw_{}.nc", std::process::id()));
    let posted = camcraft_app::posting::post_setup(world, &out).map(|p| p.program).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    posted
}

#[test]
#[ignore = "heavy lane (#6462 the screw with an R1.5 ball): 31 passes over the fine screw mesh, ~60 s debug - run with -- --ignored"]
fn a_ball_that_fits_the_screws_fold_posts_clean_on_the_microarc() {
    let world = screw_with("BN-0300");
    let mut tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0300").map(|(_, t)| t).expect("ball");
    tool.rpm = 10000.0;
    History::default().execute(&world, ChangeTool::new(&world, "BN-0300", tool).expect("the mill's top speed"));
    let (path, warns) = generate(&world).unwrap_or_else(|e| panic!("the screw generates with the BN-0300: {e}"));
    let notes = path.notes.join("\n");
    assert!(!notes.contains("folds concavely"), "an R1.5 ball fits the 2.4 mm fold: {notes}");
    let held: Vec<_> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(held.is_empty(), "verify holds the post: {held:?}");
    let nc = post(&world).unwrap_or_else(|e| panic!("the screw posts with the BN-0300: {e}"));
    assert!(nc.contains("BN-0300") && nc.lines().any(|l| l.contains("G93")), "a turning program");
}

#[test]
fn the_bn0600_on_the_screw_names_the_fold_and_the_ball_that_fits() {
    let world = screw_with("BN-0600");
    let (path, warns) = generate(&world).unwrap_or_else(|e| panic!("the screw generates with the BN-0600: {e}"));
    let notes = path.notes.join("\n");
    assert!(
        notes.contains("folds concavely across the passes tighter than the 3.000 mm ball radius")
            && notes.contains("use a ball of radius at most"),
        "the fold is named with the ball that fits: {notes}"
    );
    let rest = warns.iter().find_map(|w| match w {
        Warning::Scallop { mm, gate_mm, .. } if mm > gate_mm => Some(*mm),
        _ => None,
    });
    assert!(rest.is_some(), "verify reads the rest the fold leaves: {warns:?}");
}
