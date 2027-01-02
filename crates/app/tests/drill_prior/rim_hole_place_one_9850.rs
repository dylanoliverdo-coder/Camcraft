//! The delta rows of review 6567953595 (#9850), Place 1's own proofs:
//! `P5`/`P6` refuse once Place 1's ear and air corner clear no other
//! place; `P6d`/`P6e` keep the outside-AABB controls refusing. The
//! harness is `rim_hole_delta_9850.rs`.
//!
//! Provenance: the review's own probes; our own synthetic fixture; no
//! vendor material.
//!
//! Gate map (#9850): covers app::operation (drill_reach, drill_top,
//! drill_prior), app::rest (copies, pilots, highest).
//! Lane shape: all tests here run in seconds.

use camcraft_app::geo2d::Point2;

use super::rim_hole_delta_9850::{delta_row, expect_place};
use super::rim_hole_dive_9337::{spot, R_PLANE};
use super::rim_hole_program_9850::expect_row;

/// P5 of the review: the low Z10 part ear under Place 1 (60, 0),
/// outside the round. `on_raw` on the ear's read cleared the crossing
/// for the whole folder and skipped Place 2 on uncut Z30; a Place-1-local
/// proof clears no other place.
///
/// The ear row never reaches the folder's second pass: the ear is part
/// material the drill must not cut, the alone pass posts a path the post
/// holds (Gouge at the ear), and the module law of `operation::member`
/// stands that answer - "a refusal of the first one, or a path of it that
/// the post holds, is the answer; a folder ends no refusal and no hold."
/// So the ear row is refused at the post, never posted. The no-ear
/// control refuses at Place 2 as the review's control did.
#[test]
fn a_low_ear_under_place_one_clears_no_place_on_uncut_metal() {
    let at = Point2::new(60.0, 0.0);
    let row = |ear: bool| {
        delta_row(
            ear,
            Some((6.0, at, 0.0)),
            None,
            at,
            30.0,
            R_PLANE,
            [-1.0, 0.0, 0.0],
            60.0,
            false,
        )
    };
    // The ear row: the held alone answer generates; the post refuses it.
    let world = row(true).unwrap_or_else(|e| panic!("P5a: the held alone answer generates: {e}"));
    match super::post(&world, super::FANUC, "p5a-ear-9850") {
        Err(e) => println!("P5a (ear): the post refuses the held alone answer: {e}"),
        Ok(_) => panic!("P5a: the ear row posted - the post must hold the gouging path"),
    }
    expect_place("P5b control (no ear)", row(false), 2);
}

/// P6a of the review: Place 1 at (42, 42), an empty corner of the
/// round's dexel AABB, gives `pb = Some(-inf)`; the ungated
/// `read_at_or_under` then cleared the crossing for every place. Place 2
/// at (0, 0) on uncut Z30 must refuse.
#[test]
fn an_air_corner_place_one_clears_no_interior_place() {
    let res = delta_row(
        false,
        Some((6.0, Point2::new(42.0, 42.0), 0.0)),
        None,
        Point2::new(42.0, 42.0),
        30.0,
        R_PLANE,
        [-1.0, -1.0, 0.0],
        42.0 * std::f64::consts::SQRT_2,
        false,
    );
    expect_place("P6a", res, 2);
}

/// P6b and P6c of the review: the same air corner at Place 1, with
/// Place 2 at `spot(0.05)` and the credit's limits at that place - the
/// 5.9 mm narrow pilot (limit 1) and the 10 mm pilot that stops over
/// the R plane at Z15 (limit 2). Both rows refuse at the limits even
/// though Place 1's air corner once disarmed the whole credit.
#[test]
fn an_air_corner_with_a_narrow_or_shallow_pilot_stays_refused() {
    let p = spot(0.05);
    let dir = [p.x - 42.0, p.y - 42.0, 0.0];
    let spacing = (p.x - 42.0).hypot(p.y - 42.0);
    let narrow = delta_row(
        false,
        Some((5.9, p, 0.0)),
        None,
        Point2::new(42.0, 42.0),
        30.0,
        R_PLANE,
        dir,
        spacing,
        false,
    );
    if let Some(e) = expect_row("P6b (narrow pilot)", narrow, "refused") {
        panic!("P6b: {e}");
    }
    let shallow = delta_row(
        false,
        Some((10.0, p, 15.0)),
        None,
        Point2::new(42.0, 42.0),
        30.0,
        R_PLANE,
        dir,
        spacing,
        false,
    );
    if let Some(e) = expect_row("P6c (shallow pilot)", shallow, "refused") {
        panic!("P6c: {e}");
    }
}

/// P6d and P6e, the review's controls: Place 1 at (60, 0), outside the
/// AABB, gives no air-corner read, and both rows refused at generation
/// as intended. The controls keep refusing.
///
/// P6d refuses by the R plane's alone-pass law: Place 1 stands outside
/// the round, the alone pass reads the entry fallback and refuses at the
/// generic message. The module law of `operation::member` stands that
/// refusal ("a refusal of the first one, or a path of it that the post
/// holds, is the answer"), so the folder's second pass never runs and the
/// per-place message stays unreachable for this fixture - as it is on
/// main.
#[test]
fn the_outside_aabb_controls_still_refuse() {
    let d = delta_row(
        false,
        Some((6.0, Point2::new(42.0, 42.0), 0.0)),
        None,
        Point2::new(60.0, 0.0),
        30.0,
        R_PLANE,
        [-1.0, 0.0, 0.0],
        60.0,
        false,
    );
    match d {
        Err(e) if e.contains("R plane") => {
            println!("P6d control: refused by the R plane's alone-pass law: {e}");
        }
        Err(e) => panic!("P6d: refused by another law - {e}"),
        Ok(_) => panic!("P6d: posted, but the control must refuse"),
    }
    let p = spot(0.05);
    // The direction runs from Second's own place to the spot: the y part
    // is the spot's y alone, for Second stands at (60, 0).
    let dir = [p.x - 60.0, p.y, 0.0];
    let spacing = (p.x - 60.0).hypot(p.y);
    let e = delta_row(
        false,
        Some((5.9, p, 0.0)),
        None,
        Point2::new(60.0, 0.0),
        30.0,
        R_PLANE,
        dir,
        spacing,
        false,
    );
    if let Some(w) = expect_row("P6e control", e, "refused") {
        panic!("P6e: {w}");
    }
}
