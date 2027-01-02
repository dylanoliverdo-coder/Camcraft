//! The later review rows of #9850: the five jobs the probe found clear, the
//! pre-read rows, the review's upright rim rows and the lying-bar rows. The
//! pattern-folder rows live in `rim_hole_folder_9850.rs` (the split of
//! review 6567953595 blocker 3). The harness is `rim_hole_program_9850.rs`;
//! the issue table and the limits of the credit are `rim_hole_dive_9337.rs`.
//!
//! Provenance: the review's own rows; our own synthetic fixture; no vendor
//! material.
//!
//! Gate map (#9850): covers app::operation (drill_reach, drill_top,
//! drill_prior), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::geo2d::Point2;
use flecs_ecs::prelude::World;

use super::rim_hole_dive_9337::{spot, DEEPS, DEG, FLOOR, R_PLANE, STOCK_TOP};
use super::rim_hole_program_9850::{expect_row, lying_program, program, second_at, Ahead, Second};

/// The five jobs the probe found clear on `main` and refused on this head,
/// plus the control in the same table. Stock 100 x 30. The faced holes
/// start on the faced top (Z20) and their R plane is Z21. The rim job has
/// no Face: R is Z32, over the stock top, so nothing stands over it.
#[test]
fn the_probe_clear_jobs_are_not_refused() {
    let o = Point2::new(0.0, 0.0);
    let faced = 20.0;
    let r = 21.0;
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "drill 6.8 then drill 10, same centre, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.8, o, 0.0)),
                second_at(10.0, o, faced, r, None, 1),
            ),
            "posts",
        ),
        (
            "drill 6.8 then tap M8, same centre, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.8, o, 0.0)),
                second_at(8.0, o, faced, r, Some("TAP-M8"), 1),
            ),
            "generates",
        ),
        (
            "drill 6 at X0 then drill 6 at X5, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.0, o, 0.0)),
                second_at(6.0, Point2::new(5.0, 0.0), faced, r, None, 1),
            ),
            "posts",
        ),
        (
            "drill 6 at X-20 then drill 6 at X10 in a folder of 2, after a Face",
            program(
                Ahead::Face(faced),
                Some((6.0, Point2::new(-20.0, 0.0), 0.0)),
                // The folder's two places are X-20 and X10: the cycle starts
                // at the pilot's place and steps 30 mm along +X.
                Second {
                    dia: 6.0,
                    at: Point2::new(-20.0, 0.0),
                    entry: faced,
                    floor: FLOOR,
                    r,
                    tap: None,
                    places: 2,
                    spacing: 30.0,
                    dir: [1.0, 0.0, 0.0],
                },
            ),
            "generates",
        ),
        (
            "rim, drill 5.9 then drill 6, R over the stock top",
            program(
                Ahead::Raw,
                Some((5.9, spot(DEEPS[0]), 0.0)),
                second_at(6.0, spot(DEEPS[0]), STOCK_TOP, 32.0, None, 1),
            ),
            "posts",
        ),
        (
            "control, no Face: drill 6.8 then drill 10 with R21",
            program(
                Ahead::Raw,
                Some((6.8, o, 0.0)),
                second_at(10.0, o, STOCK_TOP, r, None, 1),
            ),
            "refused",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the probe's jobs:\n{}", wrong.join("\n"));
}

/// Rows 1 to 6 of the pre-read (comment 8195349583). Round 100 x 30, holes
/// at the centre unless a row names another place. A cut ahead that leaves
/// the disc in air is credited; the two controls keep metal over R.
#[test]
fn the_pre_read_rows_credit_a_cut_ahead() {
    let o = Point2::new(0.0, 0.0);
    let face = 28.0;
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "Face to Z28, drill 5, drill 6 with R Z29",
            program(
                Ahead::Face(face),
                Some((5.0, o, 0.0)),
                second_at(6.0, o, face, 29.0, None, 1),
            ),
            "posts",
        ),
        (
            "Face to Z28, drill 5, tap M6 with R Z29",
            program(
                Ahead::Face(face),
                Some((5.0, o, 0.0)),
                second_at(6.0, o, face, 29.0, Some("TAP-M6"), 1),
            ),
            "generates",
        ),
        (
            "Pocket to Z20, drill 5, drill 6 with R Z22",
            program(
                Ahead::Pocket(20.0),
                Some((5.0, o, 0.0)),
                second_at(6.0, o, 20.0, 22.0, None, 1),
            ),
            "posts",
        ),
        (
            "Face to Z28, a 6 mm hole 5 mm beside the centre, drill 6 at the centre with R Z29",
            program(
                Ahead::Face(face),
                Some((6.0, Point2::new(5.0, 0.0), 0.0)),
                second_at(6.0, o, face, 29.0, None, 1),
            ),
            "posts",
        ),
        (
            "control: drill 5 then drill 6 with R Z29, no Face",
            program(
                Ahead::Raw,
                Some((5.0, o, 0.0)),
                second_at(6.0, o, STOCK_TOP, 29.0, None, 1),
            ),
            "refused",
        ),
        (
            "control: Face to Z28, then the 5.9 mm rim limit",
            program(
                Ahead::Face(face),
                Some((5.9, spot(DEEPS[0]), 0.0)),
                second_at(6.0, spot(DEEPS[0]), R_PLANE, R_PLANE, None, 1),
            ),
            "refused",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the pre-read rows:\n{}", wrong.join("\n"));
}

/// The review's upright rim rows (#9850, P1a P1f P1g P4c2): jobs `main`
/// posts or generates that the first rework head refused. Each clears the
/// crossing by an exact proof of the upright round (`r_plane`): the grid's
/// peak at or under R after the Face (P1a P1g), the disc-local padded read
/// at or under R (P1f), or the disc wholly outside the cylinder, in air
/// (P4c2).
#[test]
fn the_upright_rim_holes_post_what_main_posts() {
    let o = Point2::new(0.0, 0.0);
    let (s, c) = DEG.to_radians().sin_cos();
    let inward = [-c, -s, 0.0];
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "P1a: Face to Z10, 5.9 pilot at the rim spot, 6 mm drill at R Z12",
            program(
                Ahead::Face(10.0),
                Some((5.9, spot(DEEPS[0]), 0.0)),
                second_at(6.0, spot(DEEPS[0]), 10.0, R_PLANE, None, 1),
            ),
            "posts",
        ),
        (
            "P1f: Face to Z20, 5 mm pilot at X46.8, 6 mm drill at R Z21",
            program(
                Ahead::Face(20.0),
                Some((5.0, Point2::new(46.8, 0.0), 0.0)),
                second_at(6.0, Point2::new(46.8, 0.0), 20.0, 21.0, None, 1),
            ),
            "posts",
        ),
        (
            "P1g: Face to Z10, 6 mm pilot at the centre, 6 mm drill at the rim spot in a folder of 2 inward",
            program(
                Ahead::Face(10.0),
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: spot(DEEPS[0]),
                    entry: 10.0,
                    floor: FLOOR,
                    r: R_PLANE,
                    tap: None,
                    places: 2,
                    spacing: 10.0,
                    dir: inward,
                },
            ),
            "generates",
        ),
        (
            "P4c2: raw, 10 mm pilot at the rim spot to Z8, 6 mm drill outside the round at R Z12",
            program(
                Ahead::Raw,
                Some((10.0, spot(DEEPS[0]), 8.0)),
                second_at(6.0, Point2::new(7.290, 52.695), STOCK_TOP, 12.0, None, 1),
            ),
            "posts",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the review's upright rim rows:\n{}", wrong.join("\n"));
}

/// The review's lying-bar rows (#9850, P2a P2c P2d): a bar lying on its
/// side is not an upright round, so the credit and the exact proofs are
/// not its - the lying stock keeps the grid's read, and every row behaves
/// as `main` does (the prior grid, lowered by the Face, clears the R plane).
#[test]
fn the_lying_bar_keeps_the_grid_read() {
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "P2a: lying D40x60, Face to Z14, 5 mm pilot and 6 mm drill at (0, 8), R Z15",
            lying_program(
                Ahead::Face(14.0),
                Some((5.0, Point2::new(0.0, 8.0), 0.0)),
                second_at(6.0, Point2::new(0.0, 8.0), 14.0, 15.0, None, 1),
                40.0,
                60.0,
            ),
            "posts",
        ),
        (
            "P2c: lying D20x60, Face to Z6, 10.2 mm pilot at the centreline, 12 mm drill at R Z7",
            lying_program(
                Ahead::Face(6.0),
                Some((10.2, Point2::new(0.0, 0.0), 0.0)),
                Second {
                    dia: 12.0,
                    at: Point2::new(0.0, 0.0),
                    entry: 6.0,
                    floor: 0.0,
                    r: 7.0,
                    tap: None,
                    places: 1,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
                20.0,
                60.0,
            ),
            "posts",
        ),
        (
            "P2d: lying D40x60, Face to Z14, 5 mm pilot and M6 tap at (0, 8), R Z15",
            lying_program(
                Ahead::Face(14.0),
                Some((5.0, Point2::new(0.0, 8.0), 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(0.0, 8.0),
                    entry: 14.0,
                    floor: FLOOR,
                    r: 15.0,
                    tap: Some("TAP-M6"),
                    places: 1,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
                40.0,
                60.0,
            ),
            "generates",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(wrong.is_empty(), "the review's lying-bar rows:\n{}", wrong.join("\n"));
}
