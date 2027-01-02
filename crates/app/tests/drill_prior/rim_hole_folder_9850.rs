//! The pattern-folder rows of #9850 (split from `rim_hole_rows_9850.rs`,
//! review 6567953595 blocker 3): the folder-note rows, the per-place rows of
//! review 6564841833 and the uncut-metal refusal. The harness is
//! `rim_hole_program_9850.rs`; the issue table and the limits of the credit
//! are `rim_hole_dive_9337.rs`.
//!
//! Provenance: the review's own rows; our own synthetic fixture; no vendor
//! material.
//!
//! Gate map (#9850): covers app::operation (drill_reach, drill_top,
//! drill_prior), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::drilling::R_PLANE_ON_HOLE_TOP_NOTE;
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use flecs_ecs::prelude::World;

use super::rim_hole_dive_9337::{FLOOR, R_PLANE};
use super::rim_hole_program_9850::{expect_row, program, Ahead, Second};

/// The review's folder-note rows (#9850, P3b P3c): the credit stands only
/// when EVERY place of the folder shows its carrying hole. One place
/// without a hole blocks the credit for the whole row, so the read stays
/// the grid's and the note names the grid's true floor - not one covered
/// place's floor credited for the whole folder.
#[test]
fn the_folder_note_names_the_true_floor_for_every_place() {
    // P3b: Face to Z10, a 10 mm hole at X10 to Z0, then a 6 mm cycle at
    // the centre in a folder of 2 along +X: one copy (at X10) stands in
    // the hole, the other (at X0) does not - the read stays Z10 and the
    // note names it.
    let world = program(
        Ahead::Face(10.0),
        Some((10.0, Point2::new(10.0, 0.0), 0.0)),
        Second {
            dia: 6.0,
            at: Point2::new(0.0, 0.0),
            entry: 10.0,
            floor: FLOOR,
            r: 10.0,
            tap: None,
            places: 2,
            spacing: 10.0,
            dir: [1.0, 0.0, 0.0],
        },
    )
    .expect("the cycle posts: the R plane sits on the grid's read");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).expect("path");
    let note = tp
        .path
        .notes
        .iter()
        .find(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE))
        .expect("the R plane sits on the hole top: the note fires");
    assert!(
        note.contains("top Z 10.000"),
        "the note must tell the grid's true floor (Z10.000), not one place's hole floor: {note}"
    );

    // P3c: Face to Z20, a 10 mm hole at the centre to Z10, then a 6 mm
    // cycle at the centre in a folder of 2 along +X at R Z20: place 1
    // shows the hole at its Z10 floor, place 2 does not - the read stays
    // Z20 and the note names it, not Z10.
    let world = program(
        Ahead::Face(20.0),
        Some((10.0, Point2::new(0.0, 0.0), 10.0)),
        Second {
            dia: 6.0,
            at: Point2::new(0.0, 0.0),
            entry: 20.0,
            floor: FLOOR,
            r: 20.0,
            tap: None,
            places: 2,
            spacing: 10.0,
            dir: [1.0, 0.0, 0.0],
        },
    )
    .expect("the cycle posts: the R plane sits on the grid's read");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).expect("path");
    let note = tp
        .path
        .notes
        .iter()
        .find(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE))
        .expect("the R plane sits on the hole top: the note fires");
    assert!(
        note.contains("top Z 20.000"),
        "the note must tell the grid's true floor (Z20.000), not one place's hole floor (Z10.000): {note}"
    );
}

/// The BLOCKER of review 6564841833, rows 1 to 4: a 6 mm drill in a linear
/// folder along X, a 6 mm hole ahead that no place of the folder uses. The
/// old folder-level rule refused the whole row; each place asks its own
/// question now (its own disc in air, or its own padded read at or under R),
/// so the row posts as `main` posts it. Row 4 is the control: the same
/// folder without the hole ahead.
#[test]
fn a_folder_with_a_place_in_air_posts_what_main_posts() {
    let o = Point2::new(0.0, 0.0);
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "row 1: Face to Z20, 6 mm hole at X0, folder X60 and X30 at R Z21",
            program(
                Ahead::Face(20.0),
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(60.0, 0.0),
                    entry: 20.0,
                    floor: FLOOR,
                    r: 21.0,
                    tap: None,
                    places: 2,
                    spacing: 30.0,
                    dir: [-1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
        (
            "row 2: the same with a third place at X0",
            program(
                Ahead::Face(20.0),
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(60.0, 0.0),
                    entry: 20.0,
                    floor: FLOOR,
                    r: 21.0,
                    tap: None,
                    places: 3,
                    spacing: 30.0,
                    dir: [-1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
        (
            "row 3: Face to Z20, 6 mm hole at X0, folder X54 and X34 at R Z21",
            program(
                Ahead::Face(20.0),
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(54.0, 0.0),
                    entry: 20.0,
                    floor: FLOOR,
                    r: 21.0,
                    tap: None,
                    places: 2,
                    spacing: 20.0,
                    dir: [-1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
        (
            "row 4 control: the row 1 folder without the hole ahead",
            program(
                Ahead::Face(20.0),
                None,
                Second {
                    dia: 6.0,
                    at: Point2::new(60.0, 0.0),
                    entry: 20.0,
                    floor: FLOOR,
                    r: 21.0,
                    tap: None,
                    places: 2,
                    spacing: 30.0,
                    dir: [-1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(
        wrong.is_empty(),
        "the BLOCKER rows of review 6564841833:\n{}",
        wrong.join("\n")
    );
}

/// The BLOCKER of review 6564841833, row 5: no Face, R Z12, and every place
/// of the folder stands in air ahead of the 6 mm hole. The old rule refused
/// the whole row; each place's own disc is outside the round now, so the row
/// posts under the low R.
#[test]
fn a_folder_wholly_in_air_posts_under_a_low_r() {
    let o = Point2::new(0.0, 0.0);
    let rows: Vec<(&str, Result<World, String>, &str)> = vec![
        (
            "row 5 at X53.05: no Face, 6 mm hole at X0, folder X53.05 and X63.05 at R Z12",
            program(
                Ahead::Raw,
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(53.05, 0.0),
                    entry: R_PLANE,
                    floor: FLOOR,
                    r: R_PLANE,
                    tap: None,
                    places: 2,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
        (
            "row 5 at X53.2",
            program(
                Ahead::Raw,
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(53.2, 0.0),
                    entry: R_PLANE,
                    floor: FLOOR,
                    r: R_PLANE,
                    tap: None,
                    places: 2,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
        (
            "row 5 at X53.5",
            program(
                Ahead::Raw,
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(53.5, 0.0),
                    entry: R_PLANE,
                    floor: FLOOR,
                    r: R_PLANE,
                    tap: None,
                    places: 2,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
        (
            "row 5 at X54",
            program(
                Ahead::Raw,
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(54.0, 0.0),
                    entry: R_PLANE,
                    floor: FLOOR,
                    r: R_PLANE,
                    tap: None,
                    places: 2,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
        (
            "row 5 at X60",
            program(
                Ahead::Raw,
                Some((6.0, o, 0.0)),
                Second {
                    dia: 6.0,
                    at: Point2::new(60.0, 0.0),
                    entry: R_PLANE,
                    floor: FLOOR,
                    r: R_PLANE,
                    tap: None,
                    places: 2,
                    spacing: 10.0,
                    dir: [1.0, 0.0, 0.0],
                },
            ),
            "posts",
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(name, res, kind)| expect_row(name, res, kind))
        .collect();
    assert!(
        wrong.is_empty(),
        "the row 5 of review 6564841833:\n{}",
        wrong.join("\n")
    );
}

/// The opposite row of the SHOULD-FIX of review 6564841833 (the comment on
/// `disc_clears_round`): a place on uncut metal with no hole still refuses
/// the row. The folder at X60 and X52.95 on raw stock at R Z12: place 1
/// stands in air, place 2 stands on uncut metal (its padded read is over R)
/// and the 6 mm hole at X0 covers no disc of it.
#[test]
fn a_folder_place_on_uncut_metal_still_refuses() {
    let o = Point2::new(0.0, 0.0);
    let res = program(
        Ahead::Raw,
        Some((6.0, o, 0.0)),
        Second {
            dia: 6.0,
            at: Point2::new(60.0, 0.0),
            entry: R_PLANE,
            floor: FLOOR,
            r: R_PLANE,
            tap: None,
            places: 2,
            spacing: 7.05,
            dir: [-1.0, 0.0, 0.0],
        },
    );
    let wrong = expect_row(
        "SHOULD-FIX opposite: raw stock, folder X60 and X52.95 at R Z12",
        res,
        "refused",
    );
    assert!(wrong.is_none(), "{}", wrong.unwrap_or_default());
}
